//! Ponte com o KWin (KDE Plasma no Wayland) via scripting D-Bus (`org.kde.kwin.Scripting`).
//!
//! Quando a extensão do GNOME e o EWMH do X11 não estão disponíveis, este módulo carrega um
//! script no KWin que:
//! 1. Mantém a geometria da dock (o KWin recentraliza superfícies layer-shell após o mapa);
//! 2. Envia o estado das janelas, o foco e a tela cheia para `dev.pier.App` via D-Bus;
//! 3. Registra os atalhos globais `Ctrl+Alt+1..9`;
//! 4. Executa ativação, minimização, fechamento e leitura da posição do cursor sob demanda.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawState {
    focused: bool,
    active_uuid: Option<String>,
    cursor: Option<RawCursor>,
    windows: Vec<KwinWindow>,
}

#[derive(Deserialize)]
struct RawCursor {
    x: i32,
    y: i32,
}

struct BridgeState {
    snapshot: Option<KwinSnapshot>,
    cursor: Option<(i32, i32)>,
    uuid_to_id: HashMap<String, i64>,
    id_to_uuid: HashMap<i64, String>,
    next_id: i64,
}

static STATE: LazyLock<Mutex<BridgeState>> = LazyLock::new(|| {
    Mutex::new(BridgeState {
        snapshot: None,
        cursor: None,
        uuid_to_id: HashMap::new(),
        id_to_uuid: HashMap::new(),
        next_id: 1,
    })
});

type ChangeCallback = Box<dyn Fn() + Send + Sync>;
type ShortcutCallback = Box<dyn Fn(usize) + Send + Sync>;

static ON_CHANGE: OnceLock<ChangeCallback> = OnceLock::new();
static ON_SHORTCUT: OnceLock<ShortcutCallback> = OnceLock::new();

/// Retângulo atual da janela da dock principal, para o script do KWin reposicionar (`pierPlace`).
static PLACE_RECT: Mutex<Option<(i32, i32, u32, u32)>> = Mutex::new(None);
static SHORTCUTS_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
        drop(state);
        if let Some(cb) = ON_CHANGE.get() {
            cb();
        }
    }

    fn set_cursor(&self, x: i32, y: i32) {
        STATE.lock().unwrap().cursor = Some((x, y));
    }

    fn shortcut_app(&self, index: u32) {
        if let Some(cb) = ON_SHORTCUT.get() {
            cb(index as usize);
        }
    }
}

const KWIN_SCRIPT: &str = r#"
var PIER_PID = __PIER_PID__;
var PIER_RECT = __PIER_RECT__;
var PIER_SHORTCUTS = __PIER_SHORTCUTS__;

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

function pierReportState() {
    var active = workspace.activeWindow;
    var focused = !!active && !pierIsOwn(active);
    var activeUuid = focused && active.internalId ? String(active.internalId) : null;
    var order = workspace.stackingOrder || pierList();
    var windows = [];
    for (var i = order.length - 1; i >= 0; i--) {
        var w = order[i];
        if (!w || pierIsOwn(w) || !w.normalWindow || w.skipTaskbar) continue;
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
        windows: windows
    }));
}

// O KWin recentraliza a layer surface da dock (âncoras ignoradas após o mapa); reposicionar
// apenas as janelas da barra (título "Pier"), nunca os painéis ("Pier Panel").
function pierPlace(w) {
    if (!PIER_RECT || !w || w.pid !== PIER_PID || w.caption !== "Pier") return;
    var g = w.frameGeometry;
    if (g.x !== PIER_RECT.x || g.y !== PIER_RECT.y || g.width !== PIER_RECT.w || g.height !== PIER_RECT.h) {
        w.frameGeometry = {x: PIER_RECT.x, y: PIER_RECT.y, width: PIER_RECT.w, height: PIER_RECT.h};
    }
}

function pierWatchWindow(w) {
    if (!w) return;
    if (w.pid === PIER_PID) {
        if (w.frameGeometryChanged) {
            w.frameGeometryChanged.connect(function() { pierPlace(w); });
        }
        return;
    }
    var signals = ["captionChanged", "minimizedChanged", "fullScreenChanged", "desktopFileNameChanged", "skipTaskbarChanged"];
    for (var i = 0; i < signals.length; i++) {
        var sig = w[signals[i]];
        if (sig && typeof sig.connect === "function") {
            sig.connect(pierReportState);
        }
    }
}

workspace.windowActivated.connect(function(w) {
    pierPlace(w);
    pierReportState();
});
workspace.windowAdded.connect(function(w) {
    pierPlace(w);
    pierWatchWindow(w);
    pierReportState();
});
if (workspace.windowRemoved) {
    workspace.windowRemoved.connect(pierReportState);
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

pierList().forEach(function(w) {
    pierPlace(w);
    pierWatchWindow(w);
});
pierReportState();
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

fn write_main_script() -> Option<PathBuf> {
    let rect = *PLACE_RECT.lock().unwrap();
    let rect_js = match rect {
        Some((x, y, w, h)) => format!("{{x:{x},y:{y},width:{w},height:{h}}}"),
        None => "null".to_string(),
    };
    let shortcuts = if SHORTCUTS_ENABLED.load(std::sync::atomic::Ordering::SeqCst) { "true" } else { "false" };
    let script = KWIN_SCRIPT
        .replace("__PIER_PID__", &std::process::id().to_string())
        .replace("__PIER_RECT__", &rect_js)
        .replace("__PIER_SHORTCUTS__", shortcuts);
    let path = crate::util::data_dir().join("kwin-focus.js");
    std::fs::write(&path, script).ok()?;
    Some(path)
}

fn run_script(conn: &zbus::blocking::Connection, name: &str, path: &Path) {
    let Some(proxy) = scripting_proxy(conn) else { return };
    let loaded = proxy
        .call_method("isScriptLoaded", &(name,))
        .ok()
        .and_then(|r| r.body().deserialize::<bool>().ok())
        .unwrap_or(false);
    if loaded {
        let _ = proxy.call_method("unloadScript", &(name,));
    }
    let _ = proxy.call_method("loadScript", &(path.to_string_lossy().into_owned(), name));
    let _ = proxy.call_method("start", &());
}

fn reload_main_script() {
    serve_receiver();
    let Some(conn) = dbus::session() else { return };
    if let Some(path) = write_main_script() {
        run_script(conn, "pier-focus", &path);
    }
}

pub fn start(on_change: impl Fn() + Send + Sync + 'static, on_shortcut: impl Fn(usize) + Send + Sync + 'static) {
    let _ = ON_CHANGE.set(Box::new(on_change));
    let _ = ON_SHORTCUT.set(Box::new(on_shortcut));
    SHORTCUTS_ENABLED.store(true, std::sync::atomic::Ordering::SeqCst);
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if available() {
            reload_main_script();
        }
    });
}

/// Atualiza o retângulo da dock no script do KWin (chamado a cada layout no Wayland nativo).
pub fn place_update(x: i32, y: i32, width: u32, height: u32) {
    if !available() {
        return;
    }
    // Sem atalho por retângulo igual: cada layout reaplica as âncoras (o que recentraliza no
    // KWin), então o script precisa rodar de novo para repor a geometria, sempre.
    *PLACE_RECT.lock().unwrap() = Some((x, y, width, height));
    reload_main_script();
    // O KWin recentraliza a superfície durante o configure, depois que o script já rodou;
    // recarregar uma vez assentado repõe a geometria.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        reload_main_script();
    });
}

pub fn list_windows() -> Option<KwinSnapshot> {
    if !available() {
        return None;
    }
    STATE.lock().unwrap().snapshot.clone()
}

fn run_oneshot(name: &str, filename: &str, body: &str) {
    let Some(conn) = dbus::session() else { return };
    let path = crate::util::data_dir().join(filename);
    if std::fs::write(&path, body).is_err() {
        return;
    }
    run_script(conn, name, &path);
    if let Some(proxy) = scripting_proxy(conn) {
        let _ = proxy.call_method("unloadScript", &(name,));
    }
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
    run_oneshot("pier-action", "kwin-action.js", &script);
}

pub fn minimize(id: i64) {
    let Some(uuid) = uuid_for(id) else { return };
    let script = js_window_lookup(&uuid, "w.minimized = true;");
    run_oneshot("pier-action", "kwin-action.js", &script);
}

pub fn close(id: i64) {
    let Some(uuid) = uuid_for(id) else { return };
    let script = js_window_lookup(&uuid, "w.closeWindow();");
    run_oneshot("pier-action", "kwin-action.js", &script);
}

pub fn pointer() -> Option<(i32, i32)> {
    if !available() {
        return None;
    }
    serve_receiver();
    run_oneshot(
        "pier-cursor",
        "kwin-cursor.js",
        r#"
var c = workspace.cursorPos;
if (c) callDBus("dev.pier.App", "/dev/pier/App", "dev.pier.App", "SetCursor", Math.round(c.x), Math.round(c.y));
"#,
    );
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
}
