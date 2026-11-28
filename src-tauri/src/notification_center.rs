//! Centro de notificações: lê o JSONL alimentado pelo dunst (regra
//! `[push_to_pier]`, script `pier-notify-feed`), serve o histórico agrupado
//! por app ao painel e gerencia o mudo por app via bloco gerenciado no dunstrc.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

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
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CenterItem {
    pub id: i64,
    pub app: String,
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
pub fn notification_center() -> Result<CenterState, String> {
    ensure_feed_hook();
    let state = read_state();
    let dismissed: HashSet<i64> = state.dismissed.into_iter().collect();
    let muted: HashSet<String> = state.muted.iter().cloned().collect();
    let (groups, unread) = group_records(read_records(), &dismissed, &muted);
    let mut muted_list: Vec<String> = muted.into_iter().collect();
    muted_list.sort();
    Ok(CenterState {
        groups,
        unread,
        muted: muted_list,
    })
}

#[tauri::command]
pub fn notification_dismiss(id: i64) {
    mark_dismissed(&[id]);
    run_dunstctl(&["close", &id.to_string()]);
}

#[tauri::command]
pub fn notification_dismiss_many(ids: Vec<i64>) {
    mark_dismissed(&ids);
    for id in ids {
        run_dunstctl(&["close", &id.to_string()]);
    }
}

/// Marca ids como dispensados, mantendo o histórico limitado.
fn mark_dismissed(ids: &[i64]) {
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

#[tauri::command]
pub fn notification_clear() {
    let ids: Vec<i64> = read_records().iter().map(|r| r.id).collect();
    mark_dismissed(&ids);
    run_dunstctl(&["close-all"]);
}

#[tauri::command]
pub fn notification_mute(app: String, muted: bool) -> Result<CenterState, String> {
    let mut state = read_state();
    let app = app.trim().to_string();
    if muted {
        if !state.muted.iter().any(|a| a == &app) {
            state.muted.push(app.clone());
        }
        // O que já chegou desse app sai do centro junto com o banner.
        let current: Vec<i64> = read_records()
            .iter()
            .filter(|r| r.app == app)
            .map(|r| r.id)
            .collect();
        for id in current {
            if !state.dismissed.contains(&id) {
                state.dismissed.push(id);
            }
        }
    } else {
        state.muted.retain(|a| a != &app);
    }
    write_state(&state);
    if let Some(path) = dunstrc_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            let updated = apply_mute_block(&text, &state.muted);
            if updated != text {
                let _ = fs::write(&path, updated);
            }
            run_dunstctl(&["reload"]);
        }
    }
    notification_center()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: i64, app: &str, received: i64) -> FeedRecord {
        FeedRecord {
            id,
            app: app.to_string(),
            title: format!("t{id}"),
            body: String::new(),
            icon: String::new(),
            urgency: "NORMAL".to_string(),
            received,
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
