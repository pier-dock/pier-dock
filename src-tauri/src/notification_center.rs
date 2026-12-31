//! Centro de notificações: lê o JSONL alimentado pelo dunst (regra
//! `[push_to_pier]`, script `pier-notify-feed`), serve o histórico agrupado
//! por app ao painel e gerencia o mudo por app via bloco gerenciado no dunstrc.
//! No macOS a fonte é o banco do sistema (ver `macos`); no Windows, a Central de Notificações
//! (ver `win32`).

// No Windows as partes do dunst/D-Bus ficam sem uso.
#![cfg_attr(windows, allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::fs;
#[cfg(target_os = "linux")]
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::util::ErrStr;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod win32;

/// Linhas lidas do fim do log a cada consulta; grupos mostram até isso por app.
const READ_LINES: usize = 500;
const ITEMS_PER_GROUP: usize = 20;
/// Compacta o log quando passa disso, mantendo as últimas linhas.
const PRUNE_LINES: usize = 4000;
const KEEP_LINES: usize = 1500;

const MUTE_BEGIN: &str = "# PIER-MUTE-BEGIN (managed by PierDock, do not edit)";
const MUTE_END: &str = "# PIER-MUTE-END";
#[cfg(any(target_os = "linux", test))]
const HOOK_BEGIN: &str = "# PIER-NOTIFY-BEGIN (managed by PierDock, do not edit)";
#[cfg(any(target_os = "linux", test))]
const HOOK_END: &str = "# PIER-NOTIFY-END";

/// Script que o dunst chama a cada notificação; grava uma linha JSON no centro.
#[cfg(target_os = "linux")]
const FEED_SCRIPT: &str = r#"#!/bin/sh
# dunst `script` hook for PierDock's notification center.
out="${XDG_DATA_HOME:-$HOME/.local/share}/pier/notifications.jsonl"
mkdir -p "$(dirname "$out")" 2>/dev/null || exit 0
python3 - "$out" 2>/dev/null <<'PY' || exit 0
import json, os, sys, time
rec = {
    "id": int(os.environ.get("DUNST_ID", "0") or 0),
    "app": os.environ.get("DUNST_APP_NAME", "") or "unknown",
    "title": os.environ.get("DUNST_SUMMARY", ""),
    "body": os.environ.get("DUNST_BODY", ""),
    "icon": os.environ.get("DUNST_ICON_PATH", ""),
    "urgency": (os.environ.get("DUNST_URGENCY", "") or "NORMAL").upper(),
    "time": int(os.environ.get("DUNST_TIMESTAMP", "") or 0) or int(time.time()),
    "received": int(time.time()),
}
with open(sys.argv[1], "a", encoding="utf-8") as f:
    f.write(json.dumps(rec, ensure_ascii=False) + "\n")
PY
"#;

#[cfg(target_os = "linux")]
static HOOK_CHECKED: AtomicBool = AtomicBool::new(false);

fn store_dir() -> PathBuf {
    let dir = dirs::data_dir().unwrap_or_else(|| ".".into()).join("pier");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn feed_path() -> PathBuf {
    store_dir().join("notifications.jsonl")
}

fn state_path() -> PathBuf {
    store_dir().join("notifications-state.json")
}

fn dunstrc_path() -> Option<PathBuf> {
    dirs::config_dir().map(|c| c.join("dunst").join("dunstrc"))
}

fn dunstctl() -> String {
    for candidate in [
        format!("{}/.nix-profile/bin/dunstctl", env_home()),
        "/run/current-system/sw/bin/dunstctl".to_string(),
    ] {
        if PathBuf::from(&candidate).is_file() {
            return candidate;
        }
    }
    "dunstctl".to_string()
}

fn env_home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/home/luiz".to_string())
}

#[derive(Deserialize, Clone, Debug, Default)]
struct FeedRecord {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    app: String,
    /// Bundle id no macOS, AUMID no Windows; vazio no Linux.
    #[serde(default)]
    app_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    urgency: String,
    #[serde(default)]
    received: i64,
    /// "dunst" (hook no dunstrc) ou "dbus" (monitor do servidor nativo).
    #[serde(default)]
    source: String,
}

fn record_source(rec: &FeedRecord) -> Source {
    if rec.source == "dbus" {
        Source::Dbus
    } else {
        Source::Dunst
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CenterItem {
    pub id: i64,
    pub app: String,
    pub app_id: String,
    pub title: String,
    pub body: String,
    pub icon: String,
    pub urgency: String,
    pub received: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppGroup {
    pub app: String,
    pub icon: String,
    pub latest: i64,
    pub count: usize,
    pub muted: bool,
    pub items: Vec<CenterItem>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CenterState {
    pub groups: Vec<AppGroup>,
    pub unread: usize,
    pub muted: Vec<String>,
    /// O sistema não deixa ler: falta o Acesso Total ao Disco (macOS) ou o acesso foi negado (Windows).
    pub needs_access: bool,
}

#[derive(Deserialize, Serialize, Default)]
struct FileState {
    #[serde(default)]
    dismissed: Vec<i64>,
    #[serde(default)]
    muted: Vec<String>,
}

fn read_state() -> FileState {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_state(state: &FileState) {
    if let Ok(text) = serde_json::to_string(state) {
        let _ = fs::write(state_path(), text);
    }
}

fn parse_line(line: &str) -> Option<FeedRecord> {
    let mut rec: FeedRecord = serde_json::from_str(line).ok()?;
    if rec.app.trim().is_empty() {
        rec.app = "unknown".to_string();
    }
    Some(rec)
}

fn read_records() -> Vec<FeedRecord> {
    let text = fs::read_to_string(feed_path()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > PRUNE_LINES {
        let keep = lines[lines.len() - KEEP_LINES..].join("\n") + "\n";
        let _ = fs::write(feed_path(), keep);
    }
    lines
        .iter()
        .rev()
        .take(READ_LINES)
        .rev()
        .filter_map(|l| parse_line(l))
        .collect()
}

fn group_records(
    records: Vec<FeedRecord>,
    dismissed: &HashSet<i64>,
    muted: &HashSet<String>,
) -> (Vec<AppGroup>, usize) {
    let mut order: Vec<String> = Vec::new();
    let mut by_app: HashMap<String, Vec<FeedRecord>> = HashMap::new();
    // Mais recentes primeiro no JSONL reverso: itera do fim para o começo.
    for rec in records.into_iter().rev() {
        if dismissed.contains(&rec.id) {
            continue;
        }
        by_app.entry(rec.app.clone()).or_insert_with(|| {
            order.push(rec.app.clone());
            Vec::new()
        });
        by_app.get_mut(&rec.app).expect("app presente").push(rec);
    }
    let mut groups = Vec::new();
    let mut unread = 0;
    for app in order {
        let items: Vec<FeedRecord> = by_app.remove(&app).unwrap_or_default();
        unread += items.len();
        let latest = items.iter().map(|r| r.received).max().unwrap_or(0);
        let icon = items
            .iter()
            .find_map(|r| {
                if r.icon.trim().is_empty() {
                    None
                } else {
                    Some(r.icon.clone())
                }
            })
            .unwrap_or_default();
        let shown: Vec<CenterItem> = items
            .into_iter()
            .take(ITEMS_PER_GROUP)
            .map(|r| CenterItem {
                id: r.id,
                app: r.app,
                app_id: r.app_id,
                title: r.title,
                body: r.body,
                icon: r.icon,
                urgency: r.urgency,
                received: r.received,
            })
            .collect();
        let count = shown.len();
        groups.push(AppGroup {
            app: app.clone(),
            icon,
            latest,
            count,
            muted: muted.contains(&app),
            items: shown,
        });
    }
    // Grupos com o mais recente primeiro; silenciados por último.
    groups.sort_by(|a, b| {
        (a.muted as u8)
            .cmp(&(b.muted as u8))
            .then(b.latest.cmp(&a.latest))
    });
    (groups, unread)
}

#[cfg(target_os = "linux")]
const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Dunst,
    Dbus,
}

static BACKEND: OnceLock<Source> = OnceLock::new();
/// Serializa as leituras/escritas do arquivo de estado (comandos e monitor do D-Bus).
static STATE_LOCK: Mutex<()> = Mutex::new(());

/// Servidor de notificações em uso: o dunst (com o hook no dunstrc) ou o servidor
/// nativo do desktop, lido por um monitor do D-Bus.
fn backend() -> Source {
    *BACKEND.get_or_init(|| {
        let source = detect_source();
        match source {
            Source::Dunst => ensure_feed_hook(),
            Source::Dbus => start_monitor(),
        }
        source
    })
}

#[cfg(target_os = "linux")]
fn session_connection() -> Option<zbus::blocking::Connection> {
    zbus::blocking::Connection::session().ok()
}

#[cfg(target_os = "linux")]
fn name_owner(conn: &zbus::blocking::Connection) -> zbus::Result<String> {
    let reply = conn.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetNameOwner",
        &(NOTIFICATIONS,),
    )?;
    reply.body().deserialize()
}

#[cfg(target_os = "linux")]
fn notification_owner() -> Option<u32> {
    let conn = session_connection()?;
    let owner: String = name_owner(&conn).ok()?;
    let reply = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &(owner.as_str(),),
        )
        .ok()?;
    reply.body().deserialize().ok()
}

/// O dunst tem hook próprio (histórico persistido). Qualquer outro servidor
/// `org.freedesktop.Notifications` (GNOME Shell, Plasma, xfce4-notifyd, mako…)
/// é lido pelo monitor de D-Bus.
#[cfg(target_os = "linux")]
fn detect_source() -> Source {
    let Some(pid) = notification_owner() else {
        // Ninguém ainda: o dunst sobe sob demanda. Sem ele instalado, é o servidor do desktop que não
        // subiu (o shell do Omarchy abre junto com o Pier), e o monitor espera por ele.
        let dunst = std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("dunst").is_file()));
        return if dunst { Source::Dunst } else { Source::Dbus };
    };
    match fs::read_to_string(format!("/proc/{pid}/comm")) {
        Ok(comm) if comm.to_ascii_lowercase().contains("dunst") => Source::Dunst,
        _ => Source::Dbus,
    }
}

#[cfg(not(target_os = "linux"))]
fn detect_source() -> Source {
    Source::Dunst
}

#[cfg(not(target_os = "linux"))]
fn start_monitor() {}

#[cfg(target_os = "linux")]
static MONITOR_STARTED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
fn start_monitor() {
    if MONITOR_STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        if let Err(err) = monitor_loop() {
            eprintln!("[pier] notification monitor: {err}");
        }
    });
}

#[cfg(target_os = "linux")]
struct Draft {
    app: String,
    title: String,
    body: String,
    icon: String,
    urgency: String,
    received: i64,
}

#[cfg(target_os = "linux")]
fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
fn monitor_loop() -> Result<(), String> {
    use zbus::blocking::fdo::MonitoringProxy;
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::message::Type;
    use zbus::zvariant::OwnedValue;
    use zbus::MatchRule;

    let conn = Connection::session().map_err(|e| e.to_string())?;
    // Pelo nome do serviço, e não pela conexão de quem o tem agora: o servidor pode ainda não ter
    // subido, ou reiniciar.
    let call = MatchRule::builder()
        .msg_type(Type::MethodCall)
        .interface(NOTIFICATIONS)
        .map_err(|e| e.to_string())?
        .member("Notify")
        .map_err(|e| e.to_string())?
        .build();
    let returns = MatchRule::builder()
        .msg_type(Type::MethodReturn)
        .sender(NOTIFICATIONS)
        .map_err(|e| e.to_string())?
        .build();
    let closed = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(NOTIFICATIONS)
        .map_err(|e| e.to_string())?
        .interface(NOTIFICATIONS)
        .map_err(|e| e.to_string())?
        .member("NotificationClosed")
        .map_err(|e| e.to_string())?
        .build();
    MonitoringProxy::new(&conn)
        .map_err(|e| e.to_string())?
        .become_monitor(&[call, returns, closed], 0)
        .map_err(|e| e.to_string())?;

    let mut pending: HashMap<(String, u32), Draft> = HashMap::new();
    for msg in MessageIterator::from(&conn) {
        let Ok(msg) = msg else {
            continue;
        };
        let header = msg.header();
        match msg.message_type() {
            Type::MethodCall => {
                if header.member().map(|m| m.as_str()) != Some("Notify") {
                    continue;
                }
                let Some(sender) = header.sender().map(|s| s.to_string()) else {
                    continue;
                };
                let Ok(body) = msg.body().deserialize::<(
                    String,
                    u32,
                    String,
                    String,
                    String,
                    Vec<String>,
                    HashMap<String, OwnedValue>,
                    i32,
                )>() else {
                    continue;
                };
                let (app, replaces, app_icon, title, text, _actions, hints, _timeout) = body;
                if replaces > 0 {
                    mark_dismissed(&[replaces as i64]);
                }
                pending.insert(
                    (sender, msg.primary_header().serial_num().get()),
                    Draft {
                        app,
                        title,
                        body: text,
                        icon: icon_from_hints(&hints).unwrap_or(app_icon),
                        urgency: urgency_name(&hints),
                        received: now_secs(),
                    },
                );
            }
            Type::MethodReturn => {
                let Some(reply) = header.reply_serial() else {
                    continue;
                };
                let Some(destination) = header.destination().map(|d| d.to_string()) else {
                    continue;
                };
                let Some(draft) = pending.remove(&(destination, reply.get())) else {
                    continue;
                };
                if let Ok(id) = msg.body().deserialize::<u32>() {
                    append_dbus_record(id, draft);
                }
            }
            Type::Signal => {
                if header.member().map(|m| m.as_str()) != Some("NotificationClosed") {
                    continue;
                }
                if let Ok((id, _reason)) = msg.body().deserialize::<(u32, u32)>() {
                    mark_dismissed(&[id as i64]);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn urgency_name(hints: &HashMap<String, zbus::zvariant::OwnedValue>) -> String {
    let urgency = hints
        .get("urgency")
        .and_then(|v| v.downcast_ref::<u8>().ok())
        .unwrap_or(1);
    match urgency {
        0 => "LOW",
        2 => "CRITICAL",
        _ => "NORMAL",
    }
    .to_string()
}

#[cfg(target_os = "linux")]
fn hint_string(hints: &HashMap<String, zbus::zvariant::OwnedValue>, key: &str) -> Option<String> {
    let value = hints.get(key)?.downcast_ref::<String>().ok()?;
    (!value.is_empty()).then_some(value)
}

#[cfg(target_os = "linux")]
fn icon_from_hints(hints: &HashMap<String, zbus::zvariant::OwnedValue>) -> Option<String> {
    hint_string(hints, "image-path")
        .or_else(|| hint_string(hints, "image_path"))
        .or_else(|| image_data_path(hints))
}

/// Salva o `image-data` (RGBA/RGB de 8 bits) como PNG para o frontend exibir.
#[cfg(target_os = "linux")]
fn image_data_path(hints: &HashMap<String, zbus::zvariant::OwnedValue>) -> Option<String> {
    let owned = hints
        .get("image-data")
        .or_else(|| hints.get("image_data"))
        .or_else(|| hints.get("icon_data"))?;
    let zbus::zvariant::Value::Structure(structure) = &**owned else {
        return None;
    };
    let (width, height, rowstride, _has_alpha, bits, channels, data) =
        <(i32, i32, i32, bool, i32, i32, Vec<u8>)>::try_from(structure.try_clone().ok()?).ok()?;
    if bits != 8 || (channels != 3 && channels != 4) || width <= 0 || height <= 0 || rowstride <= 0
    {
        return None;
    }
    let (width, height, rowstride, channels) = (
        width as u32,
        height as u32,
        rowstride as usize,
        channels as usize,
    );
    if rowstride < width as usize * channels || data.len() < rowstride * height as usize {
        return None;
    }
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in data.chunks(rowstride).take(height as usize) {
        for pixel in row.chunks(channels).take(width as usize) {
            if pixel.len() < channels {
                return None;
            }
            rgba.extend_from_slice(&[
                pixel[0],
                pixel[1],
                pixel[2],
                if channels == 4 { pixel[3] } else { 255 },
            ]);
        }
    }
    let image = image::RgbaImage::from_raw(width, height, rgba)?;
    let dir = store_dir().join("notification-icons");
    fs::create_dir_all(&dir).ok()?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let path = dir.join(format!(
        "{}-{}.png",
        now_secs(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    image.save(&path).ok()?;
    Some(path.display().to_string())
}

#[cfg(target_os = "linux")]
fn append_dbus_record(id: u32, draft: Draft) {
    if read_state().muted.iter().any(|app| app == &draft.app) {
        return;
    }
    let record = serde_json::json!({
        "id": id,
        "app": draft.app,
        "title": draft.title,
        "body": draft.body,
        "icon": draft.icon,
        "urgency": draft.urgency,
        "time": draft.received,
        "received": draft.received,
        "source": "dbus",
    });
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(feed_path())
    {
        let _ = writeln!(file, "{record}");
    }
}

#[cfg(target_os = "linux")]
fn close_dbus(id: i64) {
    if let Some(conn) = session_connection() {
        let _ = conn.call_method(
            Some(NOTIFICATIONS),
            "/org/freedesktop/Notifications",
            Some(NOTIFICATIONS),
            "CloseNotification",
            &(id as u32,),
        );
    }
}

#[cfg(not(target_os = "linux"))]
fn close_dbus(_id: i64) {}

fn close_native(id: i64, source: Source) {
    match source {
        Source::Dunst => run_dunstctl(&["close", &id.to_string()]),
        Source::Dbus => close_dbus(id),
    }
}

fn source_of(id: i64, records: &[FeedRecord]) -> Source {
    records
        .iter()
        .rev()
        .find(|rec| rec.id == id)
        .map(record_source)
        .unwrap_or_else(backend)
}

/// Reescreve o bloco gerenciado de mudo no dunstrc, preservando o resto.
fn apply_mute_block(text: &str, apps: &[String]) -> String {
    let mut block = String::from(MUTE_BEGIN);
    let mut sorted = apps.to_vec();
    sorted.sort();
    sorted.dedup();
    for (i, app) in sorted.iter().enumerate() {
        let safe: String = app
            .chars()
            .map(|c| if c == '"' || c == '\\' { ' ' } else { c })
            .collect();
        block.push_str(&format!(
            "\n[app_is_muted_{i}]\n    appname = \"{safe}\"\n    skip_display = true"
        ));
    }
    block.push_str(&format!("\n{MUTE_END}"));
    if let (Some(start), Some(end)) = (text.find(MUTE_BEGIN), text.find(MUTE_END)) {
        let end_pos = end + MUTE_END.len();
        format!("{}{}{}", &text[..start], block, &text[end_pos..])
    } else {
        format!("{}\n\n{}", text.trim_end(), block)
    }
}

fn run_dunstctl(args: &[&str]) {
    let _ = Command::new(dunstctl()).args(args).output();
}

/// Insere (ou atualiza) o bloco gerenciado que liga o script ao dunst.
#[cfg(any(target_os = "linux", test))]
fn apply_hook_block(text: &str, script: &str) -> String {
    let block = format!(
        "{HOOK_BEGIN}\n[push_to_pier]\n    summary = \"*\"\n    script = {script}\n{HOOK_END}"
    );
    if let (Some(start), Some(end)) = (text.find(HOOK_BEGIN), text.find(HOOK_END)) {
        let end_pos = end + HOOK_END.len();
        format!("{}{}{}", &text[..start], block, &text[end_pos..])
    } else {
        format!("{}\n\n{}", text.trim_end(), block)
    }
}

/// Garante o hook do dunst uma vez por processo. Se o usuário já tem um script do Pier no
/// dunstrc (feito à mão ou por uma versão anterior), não mexe.
fn ensure_feed_hook() {
    #[cfg(target_os = "linux")]
    {
        if HOOK_CHECKED.swap(true, Ordering::Relaxed) {
            return;
        }
        let Some(rc) = dunstrc_path() else { return };
        let Ok(text) = fs::read_to_string(&rc) else {
            return;
        };
        if text.contains("pier-notify-feed") || text.contains("notifications.jsonl") {
            return;
        }
        let script = store_dir().join("pier-notify-feed");
        let mut script_ready = script.exists();
        if !script_ready {
            script_ready = fs::write(&script, FEED_SCRIPT).is_ok();
            if script_ready {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&script, fs::Permissions::from_mode(0o755));
            }
        }
        if !script_ready {
            return;
        }
        let updated = apply_hook_block(&text, &script.display().to_string());
        if updated != text && fs::write(&rc, updated).is_ok() {
            run_dunstctl(&["reload"]);
        }
    }
}

#[tauri::command]
pub async fn notification_center() -> Result<CenterState, String> {
    tauri::async_runtime::spawn_blocking(center_state).await.err_str()
}

#[cfg(target_os = "linux")]
fn current_records() -> Option<Vec<FeedRecord>> {
    backend();
    Some(read_records())
}

#[cfg(target_os = "macos")]
fn current_records() -> Option<Vec<FeedRecord>> {
    macos::records()
}

#[cfg(windows)]
fn current_records() -> Option<Vec<FeedRecord>> {
    win32::current()
}

fn center_state() -> CenterState {
    let records = current_records();
    let needs_access = records.is_none();
    let state = read_state();
    let dismissed: HashSet<i64> = state.dismissed.into_iter().collect();
    // O mudo do Pier não existe no macOS: quem silencia são os Ajustes do sistema.
    let muted: HashSet<String> = if cfg!(target_os = "macos") {
        HashSet::new()
    } else {
        state.muted.into_iter().collect()
    };
    let mut records = records.unwrap_or_default();
    // No Windows silenciar só esconde no Pier: o app some da lista e da contagem.
    if cfg!(windows) {
        records.retain(|r| !muted.contains(&r.app));
    }
    let (groups, unread) = group_records(records, &dismissed, &muted);
    let mut muted_list: Vec<String> = muted.into_iter().collect();
    muted_list.sort();
    CenterState {
        groups,
        unread,
        muted: muted_list,
        needs_access,
    }
}

#[tauri::command(async)]
pub fn notification_dismiss(id: i64) {
    notification_dismiss_many(vec![id]);
}

#[tauri::command(async)]
pub fn notification_dismiss_many(ids: Vec<i64>) {
    // No Windows dispensar tira da própria Central: não há o que guardar.
    #[cfg(windows)]
    return win32::dismiss(&ids);
    #[cfg(not(windows))]
    dismiss_recorded(ids)
}

#[cfg(not(windows))]
fn dismiss_recorded(ids: Vec<i64>) {
    mark_dismissed(&ids);
    if cfg!(target_os = "macos") {
        return;
    }
    let records = read_records();
    for id in ids {
        close_native(id, source_of(id, &records));
    }
}

/// Marca ids como dispensados, mantendo o histórico limitado.
fn mark_dismissed(ids: &[i64]) {
    let _guard = STATE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut state = read_state();
    for id in ids {
        if !state.dismissed.contains(id) {
            state.dismissed.push(*id);
        }
    }
    if state.dismissed.len() > 2000 {
        state.dismissed = state.dismissed[state.dismissed.len() - 2000..].to_vec();
    }
    write_state(&state);
}

#[tauri::command(async)]
pub fn notification_clear() {
    // Limpa o que a lista mostra: as dos apps silenciados continuam na Central do Windows.
    #[cfg(windows)]
    return win32::dismiss(&center_state().groups.iter().flat_map(|g| g.items.iter().map(|i| i.id)).collect::<Vec<_>>());
    #[cfg(not(windows))]
    clear_recorded()
}

#[cfg(not(windows))]
fn clear_recorded() {
    let records = current_records().unwrap_or_default();
    let ids: Vec<i64> = records.iter().map(|r| r.id).collect();
    mark_dismissed(&ids);
    if cfg!(target_os = "macos") {
        return;
    }
    let mut dunst = false;
    for rec in &records {
        match record_source(rec) {
            Source::Dunst => dunst = true,
            Source::Dbus => close_dbus(rec.id),
        }
    }
    if dunst {
        run_dunstctl(&["close-all"]);
    }
}

#[tauri::command(async)]
pub fn notification_mute(app: String, muted: bool) -> Result<CenterState, String> {
    if cfg!(target_os = "macos") {
        return Err(crate::i18n::tr("silencie pelos Ajustes do sistema", "mute it in System Settings", "Sistem Ayarları'ndan sessize alın").into());
    }
    #[cfg(not(windows))]
    let source = backend();
    let _guard = STATE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut state = read_state();
    let app = app.trim().to_string();
    if muted {
        if !state.muted.iter().any(|a| a == &app) {
            state.muted.push(app.clone());
        }
        // O que já chegou desse app sai do centro junto com o banner.
        // No Windows nada é dispensado: silenciar só esconde.
        #[cfg(not(windows))]
        let current: Vec<i64> = read_records()
            .iter()
            .filter(|r| r.app == app)
            .map(|r| r.id)
            .collect();
        #[cfg(not(windows))]
        for id in current {
            if !state.dismissed.contains(&id) {
                state.dismissed.push(id);
            }
        }
    } else {
        state.muted.retain(|a| a != &app);
    }
    write_state(&state);
    #[cfg(not(windows))]
    if source == Source::Dunst {
        if let Some(path) = dunstrc_path() {
            if let Ok(text) = fs::read_to_string(&path) {
                let updated = apply_mute_block(&text, &state.muted);
                if updated != text {
                    let _ = fs::write(&path, updated);
                }
                run_dunstctl(&["reload"]);
            }
        }
    }
    Ok(center_state())
}

#[tauri::command]
pub fn notification_app_settings(app_id: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::open_app_settings(&app_id);
    #[cfg(not(target_os = "macos"))]
    Err(format!("sem ajustes por app neste sistema: {app_id}"))
}

#[cfg(target_os = "macos")]
pub fn has_full_disk_access() -> bool {
    macos::has_access()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: i64, app: &str, received: i64) -> FeedRecord {
        FeedRecord {
            id,
            app: app.to_string(),
            app_id: String::new(),
            title: format!("t{id}"),
            body: String::new(),
            icon: String::new(),
            urgency: "NORMAL".to_string(),
            received,
            source: String::new(),
        }
    }

    #[test]
    fn groups_by_app_newest_first() {
        let records = vec![rec(1, "Mail", 10), rec(2, "Chat", 30), rec(3, "Mail", 20)];
        let (groups, unread) = group_records(records, &HashSet::new(), &HashSet::new());
        assert_eq!(unread, 3);
        assert_eq!(groups.len(), 2);
        // Chat tem o item mais recente (30): vem primeiro.
        assert_eq!(groups[0].app, "Chat");
        assert_eq!(groups[0].count, 1);
        assert_eq!(groups[1].app, "Mail");
        assert_eq!(groups[1].count, 2);
        assert_eq!(groups[1].items[0].id, 3);
    }

    #[test]
    fn dismissed_are_hidden() {
        let records = vec![rec(1, "Mail", 10), rec(2, "Mail", 20)];
        let dismissed: HashSet<i64> = [1].into_iter().collect();
        let (groups, unread) = group_records(records, &dismissed, &HashSet::new());
        assert_eq!(unread, 1);
        assert_eq!(groups[0].items[0].id, 2);
    }

    #[test]
    fn muted_sink_to_bottom() {
        let records = vec![rec(1, "Mail", 10), rec(2, "Chat", 30)];
        let muted: HashSet<String> = ["Chat".to_string()].into_iter().collect();
        let (groups, _) = group_records(records, &HashSet::new(), &muted);
        assert_eq!(groups[0].app, "Mail");
        assert!(groups[1].muted);
    }

    #[test]
    fn mute_block_round_trip() {
        let base = "[global]\n    width = 400\n\n# PIER-MUTE-BEGIN (managed by PierDock, do not edit)\n# PIER-MUTE-END\n";
        let out = apply_mute_block(base, &["Foo App".to_string()]);
        assert!(out.contains("appname = \"Foo App\""));
        assert!(out.contains("skip_display = true"));
        assert!(out.contains("[global]"));
        // Reaplicar com lista vazia limpa sem duplicar marcadores.
        let clean = apply_mute_block(&out, &[]);
        assert_eq!(clean.matches(MUTE_BEGIN).count(), 1);
        assert!(!clean.contains("appname"));
    }

    #[test]
    fn hook_block_round_trip() {
        let base = "[global]\n";
        let out = apply_hook_block(base, "/tmp/pier-notify-feed");
        assert!(out.contains("[push_to_pier]"));
        assert!(out.contains("script = /tmp/pier-notify-feed"));
        assert!(out.contains("[global]"));
        let again = apply_hook_block(&out, "/tmp/other-feed");
        assert_eq!(again.matches(HOOK_BEGIN).count(), 1);
        assert!(again.contains("script = /tmp/other-feed"));
        assert!(!again.contains("/tmp/pier-notify-feed"));
    }

    #[test]
    fn mute_block_appends_when_missing() {
        let out = apply_mute_block("[global]\n", &["Bar".to_string()]);
        assert!(out.contains(MUTE_BEGIN));
        assert!(out.contains("appname = \"Bar\""));
    }
}
