//! Ponte com o KWin (KDE Plasma no Wayland) via scripting D-Bus (`org.kde.kwin.Scripting`).
//!
//! Quando a extensão do GNOME e o EWMH do X11 não estão disponíveis, este módulo carrega um
//! script no KWin que:
//! 1. Envia o estado das janelas, o foco e a tela cheia para `dev.pier.App` via D-Bus;
//! 2. Avisa quando o cursor muda de monitor;
//! 3. Registra os atalhos globais `Ctrl+Alt+1..9`.
//!
//! Ativar, minimizar e fechar são scripts de uso único. A posição da dock não passa por aqui: o
//! KWin respeita as âncoras e margens do layer-shell.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, LazyLock, Mutex, OnceLock};
use std::time::Duration;

use serde::Deserialize;

use super::dbus;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KwinWindow {
    #[serde(skip)]
    pub id: i64,
    pub uuid: String,
    pub title: String,
    pub desktop_file: String,
    pub resource_class: String,
    pub pid: u32,
    pub minimized: bool,
    pub fullscreen: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KwinSnapshot {
    pub windows: Vec<KwinWindow>,
    pub active_id: Option<i64>,
    pub app_focused: bool,
}

/// Um monitor como o KWin o vê, em pixels lógicos `[x, y, largura, altura]`: ele inteiro e o que
/// os painéis deixam livre.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct KwinScreen {
    pub geometry: [f64; 4],
    pub area: [f64; 4],
}

/// Scripts de uso único à espera da confirmação do KWin, pelo nome.
static PENDING: LazyLock<Mutex<HashMap<String, mpsc::Sender<()>>>> = LazyLock::new(Default::default);
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(2);
/// Quanto a saída espera o KWin descarregar os scripts.
const EXIT_TIMEOUT: Duration = Duration::from_millis(500);
/// Uma carga por vez, e nenhuma no meio da descarga de saída.
static LOADING: Mutex<()> = Mutex::new(());
/// Esta execução carregou a ponte (e não é só um `--restore-taskbar`).
static STARTED: AtomicBool = AtomicBool::new(false);
const SCRIPT_PREFIX: &str = "pier-kwin-";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawState {
    focused: bool,
    active_uuid: Option<String>,
    cursor: Option<RawCursor>,
    windows: Vec<KwinWindow>,
    #[serde(default)]
    screens: Vec<KwinScreen>,
}

#[derive(Deserialize)]
struct RawCursor {
    x: i32,
    y: i32,
}

struct BridgeState {
    snapshot: Option<KwinSnapshot>,
    cursor: Option<(i32, i32)>,
    screens: Vec<KwinScreen>,
    uuid_to_id: HashMap<String, i64>,
    id_to_uuid: HashMap<i64, String>,
    next_id: i64,
}

static STATE: LazyLock<Mutex<BridgeState>> = LazyLock::new(|| {
    Mutex::new(BridgeState {
        snapshot: None,
        cursor: None,
        screens: Vec::new(),
        uuid_to_id: HashMap::new(),
        id_to_uuid: HashMap::new(),
        next_id: 1,
    })
});

type ChangeCallback = Box<dyn Fn() + Send + Sync>;
type ShortcutCallback = Box<dyn Fn(usize) + Send + Sync>;

static ON_CHANGE: OnceLock<ChangeCallback> = OnceLock::new();
static ON_SHORTCUT: OnceLock<ShortcutCallback> = OnceLock::new();

struct KwinReceiver;

#[zbus::interface(name = "dev.pier.App")]
impl KwinReceiver {
    fn set_state(&self, json: &str) {
        let Ok(raw) = serde_json::from_str::<RawState>(json) else { return };
        let mut state = STATE.lock().unwrap();
        if let Some(c) = raw.cursor {
            state.cursor = Some((c.x, c.y));
        }
        let mut windows = Vec::with_capacity(raw.windows.len());
        let mut seen = HashMap::with_capacity(raw.windows.len());
        for mut w in raw.windows {
            let id = if let Some(&id) = state.uuid_to_id.get(&w.uuid) {
                id
            } else {
                let id = state.next_id;
                state.next_id += 1;
                state.uuid_to_id.insert(w.uuid.clone(), id);
                state.id_to_uuid.insert(id, w.uuid.clone());
                id
            };
            seen.insert(w.uuid.clone(), id);
            w.id = id;
            windows.push(w);
        }
        let active_id = raw.active_uuid.as_deref().and_then(|u| seen.get(u).copied().or_else(|| state.uuid_to_id.get(u).copied()));
        state.snapshot = Some(KwinSnapshot { windows, active_id, app_focused: raw.focused });
        state.screens = raw.screens;
        drop(state);
        if let Some(cb) = ON_CHANGE.get() {
            cb();
        }
    }

    // Texto, porque o `Math.round` do KWin pode chegar como inteiro ou como double.
    fn set_cursor(&self, point: &str) {
        if let Some(cursor) = parse_point(point) {
            STATE.lock().unwrap().cursor = Some(cursor);
        }
    }

    fn script_done(&self, name: &str) {
        if let Some(done) = PENDING.lock().unwrap().remove(name) {
            let _ = done.send(());
        }
    }

    // `i32`: o `callDBus` do KWin manda os inteiros do JavaScript assim, e o zbus recusa a
    // chamada se a assinatura não for a mesma.
    fn shortcut_app(&self, index: i32) {
        if let (Some(cb), Ok(index)) = (ON_SHORTCUT.get(), usize::try_from(index)) {
            cb(index);
        }
    }
}

const KWIN_SCRIPT: &str = r#"
var PIER_PID = __PIER_PID__;
var PIER_SHORTCUTS = true;

function pierDesktopFile(w) {
    return String(w.desktopFileName || w.desktopFile || "");
}

function pierIsOwn(w) {
    return !w || w.pid === PIER_PID || pierDesktopFile(w) === "pier";
}

function pierList() {
    if (typeof workspace.windowList === "function") {
        return workspace.windowList();
    }
    return workspace.windows || [];
}

// O KWin ainda lista a janela enquanto avisa que ela saiu: sem isto o app fechado continuaria
// "aberto", e o clique nele só tentaria focar uma janela que não existe.
var pierGone = {};

function pierScreens() {
    var rect = function(r) { return [r.x, r.y, r.width, r.height]; };
    var out = [];
    var screens = workspace.screens || [];
    for (var i = 0; i < screens.length; i++) {
        var area = workspace.clientArea(KWin.MaximizeArea, screens[i], workspace.currentDesktop);
        out.push({geometry: rect(screens[i].geometry), area: rect(area)});
    }
    return out;
}

function pierReportState() {
    var active = workspace.activeWindow;
    var focused = !!active && !pierIsOwn(active) && !active.desktopWindow && !active.dock;
    var activeUuid = focused && active.internalId ? String(active.internalId) : null;
    var order = workspace.stackingOrder || pierList();
    var windows = [];
    for (var i = order.length - 1; i >= 0; i--) {
        var w = order[i];
        if (!w || pierIsOwn(w) || !w.normalWindow || w.skipTaskbar || pierGone[String(w.internalId)]) continue;
        var g = w.frameGeometry || {x: 0, y: 0, width: 0, height: 0};
        windows.push({
            uuid: String(w.internalId || ""),
            title: String(w.caption || ""),
            desktopFile: pierDesktopFile(w),
            resourceClass: String(w.resourceClass || ""),
            pid: Number(w.pid || 0),
            minimized: !!w.minimized,
            fullscreen: !!w.fullScreen,
            x: Math.round(g.x || 0),
            y: Math.round(g.y || 0),
            width: Math.round(g.width || 0),
            height: Math.round(g.height || 0)
        });
    }
    var cur = workspace.cursorPos;
    var cursor = cur ? {x: Math.round(cur.x), y: Math.round(cur.y)} : null;
    callDBus("dev.pier.App", "/dev/pier/App", "dev.pier.App", "SetState", JSON.stringify({
        focused: focused,
        activeUuid: activeUuid,
        cursor: cursor,
        windows: windows,
        screens: pierScreens()
    }));
}

function pierWatchWindow(w) {
    if (!w) return;
    if (w.pid === PIER_PID) return;
    // Um painel que muda de tamanho muda a área livre sem abrir nem fechar janela.
    if (w.dock && w.frameGeometryChanged) w.frameGeometryChanged.connect(pierReportState);
    var signals = ["captionChanged", "minimizedChanged", "fullScreenChanged", "desktopFileNameChanged", "skipTaskbarChanged"];
    for (var i = 0; i < signals.length; i++) {
        var sig = w[signals[i]];
        if (sig && typeof sig.connect === "function") {
            sig.connect(pierReportState);
        }
    }
}

workspace.windowActivated.connect(pierReportState);
workspace.windowAdded.connect(function(w) {
    pierWatchWindow(w);
    pierReportState();
});
if (workspace.windowRemoved) {
    workspace.windowRemoved.connect(function(w) {
        if (w) pierGone[String(w.internalId)] = true;
        pierReportState();
    });
}

if (PIER_SHORTCUTS && typeof registerShortcut === "function") {
    for (var idx = 0; idx < 9; idx++) {
        (function(i) {
            var num = i + 1;
            registerShortcut(
                "PierApp" + num,
                "Pier: Open or focus app " + num,
                "Ctrl+Alt+" + num,
                function() {
                    callDBus("dev.pier.App", "/dev/pier/App", "dev.pier.App", "ShortcutApp", i);
                }
            );
        })(idx);
    }
}

// O Pier só precisa saber em que monitor o cursor está: avisar a cada movimento inundaria o
// D-Bus. Sem `workspace.screens` (Plasma 5), avisa a cada quadrado de 200 px.
var pierZone = null;

function pierZoneAt(p) {
    var screens = workspace.screens || [];
    for (var i = 0; i < screens.length; i++) {
        var g = screens[i].geometry;
        if (p.x >= g.x && p.x < g.x + g.width && p.y >= g.y && p.y < g.y + g.height) {
            return String(screens[i].name);
        }
    }
    return Math.floor(p.x / 200) + ":" + Math.floor(p.y / 200);
}

function pierReportCursor() {
    var p = workspace.cursorPos;
    if (!p) return;
    var zone = pierZoneAt(p);
    if (zone === pierZone) return;
    pierZone = zone;
    callDBus("dev.pier.App", "/dev/pier/App", "dev.pier.App", "SetCursor", Math.round(p.x) + "," + Math.round(p.y));
}

if (workspace.cursorPosChanged) {
    workspace.cursorPosChanged.connect(pierReportCursor);
}
if (workspace.screensChanged) {
    workspace.screensChanged.connect(function() {
        pierZone = null;
        pierReportCursor();
    });
}

pierList().forEach(pierWatchWindow);
pierReportState();
pierReportCursor();
"#;

fn serve_receiver() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if let Some(conn) = dbus::session() {
            let _ = conn.object_server().at("/dev/pier/App", KwinReceiver);
        }
    });
}

fn scripting_proxy(conn: &zbus::blocking::Connection) -> Option<zbus::blocking::Proxy<'static>> {
    dbus::proxy(conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting")
}

pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        if super::gnome_shell::available() || super::is_x11_session() {
            return false;
        }
        let Some(conn) = dbus::session() else { return false };
        let Some(proxy) = scripting_proxy(conn) else { return false };
        proxy.call_method("isScriptLoaded", &("pier-focus",)).is_ok()
    })
}

fn parse_point(point: &str) -> Option<(i32, i32)> {
    let (x, y) = point.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

fn script_dir() -> PathBuf {
    crate::util::data_dir().join("kwin")
}

/// Nome único por carga: o KWin recusa um nome que ainda está sendo removido, e duas ações
/// seguidas não podem dividir o arquivo. O pid separa os desta execução dos que sobraram.
fn script_name(kind: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("{SCRIPT_PREFIX}{}-{}-{kind}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

fn is_stale(name: &str, pid: u32) -> bool {
    name.starts_with(SCRIPT_PREFIX) && !name.starts_with(&format!("{SCRIPT_PREFIX}{pid}-"))
}

fn unload_script(conn: &zbus::blocking::Connection, name: &str) {
    if let Some(proxy) = scripting_proxy(conn) {
        let _ = proxy.call_method("unloadScript", &(name,));
    }
}

fn load_script(conn: &zbus::blocking::Connection, name: &str, source: &str) -> Option<PathBuf> {
    let dir = script_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{name}.js"));
    let _loading = LOADING.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::write(&path, source).ok()?;
    let proxy = scripting_proxy(conn)?;
    let id: i32 = proxy.call("loadScript", &(path.to_string_lossy().into_owned(), name)).ok()?;
    if id < 0 {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    let _ = proxy.call_method("start", &());
    Some(path)
}

/// Descarrega o que um Pier que caiu deixou ativo no KWin, inclusive os nomes fixos antigos.
fn unload_stale(conn: &zbus::blocking::Connection) {
    for name in ["pier-focus", "pier-action", "pier-cursor"] {
        unload_script(conn, name);
    }
    for file in ["kwin-focus.js", "kwin-action.js", "kwin-cursor.js"] {
        let _ = std::fs::remove_file(crate::util::data_dir().join(file));
    }
    let mut files = script_files(&script_dir());
    files.retain(|(name, _)| is_stale(name, std::process::id()));
    remove_scripts(files, |name| unload_script(conn, name));
}

fn script_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".js")?.to_string();
            name.starts_with(SCRIPT_PREFIX).then_some((name, path))
        })
        .collect()
}

fn remove_scripts(files: Vec<(String, PathBuf)>, mut unload: impl FnMut(&str)) {
    for (name, path) in files {
        unload(&name);
        let _ = std::fs::remove_file(path);
    }
}

/// Roda `work` sem esperar mais que `timeout` por ele.
fn within(timeout: Duration, work: impl FnOnce() + Send + 'static) -> bool {
    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        work();
        let _ = done.send(());
    });
    finished.recv_timeout(timeout).is_ok()
}

/// Na saída, tira do KWin o script principal e as ações pendentes, de qualquer execução: no
/// `--restore-taskbar` eles são de outro processo. Sem isso os `Ctrl+Alt+N` seguiriam presos.
pub fn unload_scripts() {
    if !super::is_kde() || script_files(&script_dir()).is_empty() {
        return;
    }
    within(EXIT_TIMEOUT, || {
        let _loading = LOADING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(conn) = dbus::session() {
            remove_scripts(script_files(&script_dir()), |name| unload_script(conn, name));
        }
    });
}

/// Recarrega o script principal quando a barra nativa volta sem o Pier fechar.
pub fn resume() {
    if STARTED.load(Ordering::SeqCst) {
        // Fora da thread principal: são chamadas D-Bus bloqueantes e escrita em disco.
        std::thread::spawn(|| {
            if let Some(conn) = dbus::session() {
                load_script(conn, &script_name("main"), &main_script());
            }
        });
    }
}

fn main_script() -> String {
    KWIN_SCRIPT.replace("__PIER_PID__", &std::process::id().to_string())
}

pub fn start(on_change: impl Fn() + Send + Sync + 'static, on_shortcut: impl Fn(usize) + Send + Sync + 'static) {
    let _ = ON_CHANGE.set(Box::new(on_change));
    let _ = ON_SHORTCUT.set(Box::new(on_shortcut));
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // Fora da thread principal: são chamadas D-Bus bloqueantes e escrita em disco.
        std::thread::spawn(|| {
            if !available() {
                return;
            }
            serve_receiver();
            let Some(conn) = dbus::session() else { return };
            unload_stale(conn);
            load_script(conn, &script_name("main"), &main_script());
            STARTED.store(true, Ordering::SeqCst);
        });
    });
}

pub fn list_windows() -> Option<KwinSnapshot> {
    if !available() {
        return None;
    }
    STATE.lock().unwrap().snapshot.clone()
}

/// Vazio até o primeiro aviso do KWin.
pub fn screens() -> Vec<KwinScreen> {
    STATE.lock().unwrap().screens.clone()
}

/// O corpo seguido do aviso de que rodou.
fn oneshot_source(name: &str, body: &str) -> String {
    format!("{body}\ncallDBus(\"dev.pier.App\", \"/dev/pier/App\", \"dev.pier.App\", \"ScriptDone\", \"{name}\");\n")
}

/// O KWin lê o arquivo depois que `start` volta, e descarregar antes disso mata o script: só
/// descarrega depois da confirmação (ou do tempo esgotado). Não segura quem chamou.
fn run_oneshot(body: String) {
    std::thread::spawn(move || {
        serve_receiver();
        let Some(conn) = dbus::session() else { return };
        let name = script_name("action");
        let (done, confirmed) = mpsc::channel();
        PENDING.lock().unwrap().insert(name.clone(), done);
        if let Some(path) = load_script(conn, &name, &oneshot_source(&name, &body)) {
            let _ = confirmed.recv_timeout(SCRIPT_TIMEOUT);
            unload_script(conn, &name);
            let _ = std::fs::remove_file(path);
        }
        PENDING.lock().unwrap().remove(&name);
    });
}

fn uuid_for(id: i64) -> Option<String> {
    STATE.lock().unwrap().id_to_uuid.get(&id).cloned()
}

fn js_window_lookup(uuid: &str, action: &str) -> String {
    let quoted = serde_json::to_string(uuid).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"
var target = {quoted};
var list = (typeof workspace.windowList === "function") ? workspace.windowList() : (workspace.windows || []);
for (var i = 0; i < list.length; i++) {{
    var w = list[i];
    if (String(w.internalId || "") === target) {{
        {action}
        break;
    }}
}}
"#
    )
}

pub fn activate(id: i64) {
    let Some(uuid) = uuid_for(id) else { return };
    let script = js_window_lookup(&uuid, "if (w.minimized) w.minimized = false; workspace.activeWindow = w;");
    run_oneshot(script);
}

pub fn minimize(id: i64) {
    let Some(uuid) = uuid_for(id) else { return };
    let script = js_window_lookup(&uuid, "w.minimized = true;");
    run_oneshot(script);
}

pub fn close(id: i64) {
    let Some(uuid) = uuid_for(id) else { return };
    let script = js_window_lookup(&uuid, "w.closeWindow();");
    run_oneshot(script);
}

/// Última posição avisada pelo script, em pixels lógicos; só muda quando o cursor troca de monitor.
pub fn pointer() -> Option<(i32, i32)> {
    if !available() {
        return None;
    }
    STATE.lock().unwrap().cursor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kwin_state_and_maps_uuids_stably() {
        let json = r#"{
            "focused": true,
            "activeUuid": "{aaa-111}",
            "cursor": { "x": 120, "y": 340 },
            "windows": [
                {
                    "uuid": "{aaa-111}",
                    "title": "Konsole",
                    "desktopFile": "org.kde.konsole",
                    "resourceClass": "konsole",
                    "pid": 4242,
                    "minimized": false,
                    "fullscreen": true,
                    "x": 0, "y": 0, "width": 1920, "height": 1080
                }
            ]
        }"#;
        let receiver = KwinReceiver;
        receiver.set_state(json);
        let state = STATE.lock().unwrap();
        let snap = state.snapshot.as_ref().unwrap();
        assert!(snap.app_focused);
        assert_eq!(snap.windows.len(), 1);
        let assigned_id = snap.windows[0].id;
        assert_eq!(snap.active_id, Some(assigned_id));
        assert!(snap.windows[0].fullscreen);
        assert_eq!(state.cursor, Some((120, 340)));
        drop(state);

        receiver.set_state(json);
        let state = STATE.lock().unwrap();
        assert_eq!(state.snapshot.as_ref().unwrap().windows[0].id, assigned_id);
    }

    #[test]
    fn each_script_gets_its_own_name() {
        let (a, b) = (script_name("action"), script_name("action"));
        assert_ne!(a, b);
        let pid = std::process::id();
        assert!(!is_stale(&a, pid));
        assert!(is_stale(&a, pid + 1));
        assert!(!is_stale("kwin-focus", pid));
    }

    #[test]
    fn oneshot_confirms_after_the_action() {
        let source = oneshot_source("pier-kwin-1-2-action", "w.minimized = true;");
        let action = source.find("w.minimized").unwrap();
        assert!(action < source.find(r#""ScriptDone", "pier-kwin-1-2-action""#).unwrap());

        let (done, confirmed) = mpsc::channel();
        PENDING.lock().unwrap().insert("pier-kwin-test".into(), done);
        KwinReceiver.script_done("pier-kwin-test");
        assert!(confirmed.try_recv().is_ok());
    }

    #[test]
    fn main_script_leaves_the_dock_to_layer_shell() {
        let script = main_script();
        assert!(!script.contains("__PIER_"));
        assert!(!script.contains("frameGeometry ="));
        assert!(script.contains("cursorPosChanged.connect"));
    }

    #[test]
    fn a_removed_window_leaves_the_list_at_once() {
        let script = main_script();
        assert!(script.contains("pierGone[String(w.internalId)] = true;"));
        assert!(script.contains("|| pierGone[String(w.internalId)]) continue;"));
    }

    #[test]
    fn parses_the_cursor_point() {
        assert_eq!(parse_point("-1920,35"), Some((-1920, 35)));
        assert_eq!(parse_point("1.5,2"), None);
    }

    #[test]
    fn exit_unloads_and_removes_every_pier_script() {
        let dir = std::env::temp_dir().join(format!("pier-kwin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["pier-kwin-1-1-main.js", "pier-kwin-2-3-action.js", "other.js"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let mut unloaded = Vec::new();
        remove_scripts(script_files(&dir), |name| unloaded.push(name.to_string()));
        unloaded.sort();
        assert_eq!(unloaded, ["pier-kwin-1-1-main", "pier-kwin-2-3-action"]);
        assert!(script_files(&dir).is_empty() && dir.join("other.js").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_silent_kwin_does_not_hold_the_exit() {
        let (release, blocked) = mpsc::channel::<()>();
        assert!(!within(Duration::from_millis(20), move || _ = blocked.recv()));
        drop(release);
        assert!(within(Duration::from_secs(5), || {}));
    }

    #[test]
    fn shortcut_index_has_the_type_kwin_sends() {
        let mut xml = String::new();
        zbus::object_server::Interface::introspect_to_writer(&KwinReceiver, &mut xml, 0);
        let method = xml.split(r#"<method name="ShortcutApp">"#).nth(1).unwrap();
        assert!(method.split("</method>").next().unwrap().contains(r#"type="i""#));
    }
}
