//! Hyprland (e o Omarchy, que roda sobre ele) pelos sockets de IPC do compositor.
//!
//! O `zwlr_foreign_toplevel_manager_v1` genérico não diz em que monitor ou área de trabalho cada
//! janela está, e o Hyprland não tem minimizar. Pelo IPC o Pier sabe as duas coisas, lê o cursor
//! global, registra os atalhos do Pier e minimiza como o Omarchy: a janela espera na área
//! especial `special:minimized`.
//!
//! O `dispatch` tem duas sintaxes: Lua (configuração em `hyprland.lua`) e a antiga
//! (`hyprland.conf`). Cada ação manda a primeira e, se o Hyprland recusar, a segunda.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::dock_window::Band;
use crate::shortcuts::accel::{Accel, Key};
use crate::shortcuts::registry::{Binding, Status};

const MINIMIZED: &str = "special:minimized";
/// Evento que os atalhos do Pier emitem no socket do Hyprland, seguido da combinação.
const SHORTCUT_EVENT: &str = "pier-shortcut:";

#[derive(Clone, Debug, Default, Deserialize)]
struct WorkspaceRef {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name: String,
}

impl WorkspaceRef {
    fn selector(&self) -> String {
        if self.id > 0 { self.id.to_string() } else { format!("name:{}", self.name) }
    }
}

#[derive(Deserialize)]
struct RawClient {
    address: String,
    #[serde(default = "mapped")]
    mapped: bool,
    #[serde(default)]
    title: String,
    #[serde(default)]
    class: String,
    #[serde(default, rename = "initialClass")]
    initial_class: String,
    #[serde(default)]
    pid: i64,
    #[serde(default)]
    size: [f64; 2],
    #[serde(default)]
    workspace: WorkspaceRef,
    #[serde(default)]
    fullscreen: serde_json::Value,
    #[serde(default, rename = "focusHistoryID")]
    focus_order: i64,
    #[serde(default, rename = "stableId")]
    stable_id: Option<String>,
}

fn mapped() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    name: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    #[serde(default = "one")]
    scale: f64,
    #[serde(default)]
    transform: i64,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    active_workspace: WorkspaceRef,
    #[serde(default)]
    special_workspace: WorkspaceRef,
}

fn one() -> f64 {
    1.0
}

impl Monitor {
    /// O GDK 3 só conhece escalas inteiras: com 1,5 ele desenha a 2, e é nessa escala que o resto
    /// do Pier mede os monitores.
    fn gdk_scale(&self) -> f64 {
        self.scale.ceil().max(1.0)
    }

    /// `[x, y, largura, altura]` no espaço lógico do compositor, o mesmo do cursor.
    fn logical(&self) -> [f64; 4] {
        let (w, h) = if self.transform % 2 == 1 { (self.height, self.width) } else { (self.width, self.height) };
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        [self.x, self.y, (w / scale).round(), (h / scale).round()]
    }

    fn band(&self) -> Band {
        let s = self.gdk_scale();
        let [x, y, w, h] = self.logical();
        Band::new((x * s) as i32, (y * s) as i32, ((x + w) * s) as i32, ((y + h) * s) as i32)
    }

    fn shows(&self, workspace: &str) -> bool {
        !workspace.is_empty() && (self.active_workspace.name == workspace || self.special_workspace.name == workspace)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: i64,
    pub title: String,
    pub class: String,
    pub initial_class: String,
    pub pid: u32,
    pub minimized: bool,
    fullscreen: bool,
    workspace: String,
    width: f64,
    stable_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// Da usada mais recentemente para a mais antiga.
    pub windows: Vec<Window>,
    pub active: Option<i64>,
    monitors: Vec<Monitor>,
}

impl State {
    fn monitor_at(&self, (x, y): (i32, i32)) -> Option<&Monitor> {
        self.monitors.iter().find(|m| {
            let b = m.band();
            x >= b.left && x < b.right && y >= b.top && y < b.bottom
        })
    }

    fn visible_on<'a>(&'a self, monitor: &'a Monitor) -> impl Iterator<Item = &'a Window> {
        self.windows.iter().filter(|w| !w.minimized && monitor.shows(&w.workspace))
    }

    fn fullscreen_at(&self, point: (i32, i32)) -> bool {
        self.monitor_at(point).is_some_and(|m| self.visible_on(m).any(|w| w.fullscreen))
    }

    fn occupied_at(&self, point: (i32, i32), own_pid: u32) -> bool {
        self.monitor_at(point).is_some_and(|m| self.visible_on(m).any(|w| w.pid != own_pid))
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn socket(name: &str) -> Option<PathBuf> {
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok().filter(|s| !s.is_empty())?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    runtime.into_iter().map(|dir| dir.join("hypr")).chain([PathBuf::from("/tmp/hypr")]).map(|dir| dir.join(&signature).join(name)).find(|p| p.exists())
}

pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| super::is_wayland() && request("j/version").is_some())
}

fn request(command: &str) -> Option<String> {
    let mut stream = UnixStream::connect(socket(".socket.sock")?).ok()?;
    let timeout = Some(Duration::from_secs(2));
    stream.set_read_timeout(timeout).ok()?;
    stream.set_write_timeout(timeout).ok()?;
    stream.write_all(command.as_bytes()).ok()?;
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).ok()?;
    Some(String::from_utf8_lossy(&reply).into_owned())
}

fn query<T: DeserializeOwned>(what: &str) -> Option<T> {
    serde_json::from_str(&request(&format!("j/{what}"))?).ok()
}

/// `0x562c93ab79b0` → o número, que cabe com folga num inteiro do JavaScript.
fn parse_address(address: &str) -> Option<i64> {
    i64::from_str_radix(address.trim_start_matches("0x"), 16).ok().filter(|id| *id != 0)
}

fn window_of(client: RawClient) -> Option<Window> {
    // 0 nada, 1 maximizada, 2 tela cheia, 3 as duas; em versões antigas, um booleano.
    let fullscreen = client.fullscreen.as_i64().map_or_else(|| client.fullscreen.as_bool().unwrap_or(false), |mode| mode >= 2);
    client.mapped.then_some(())?;
    Some(Window {
        id: parse_address(&client.address)?,
        title: if client.title.is_empty() { client.class.clone() } else { client.title },
        class: client.class,
        initial_class: client.initial_class,
        pid: u32::try_from(client.pid).unwrap_or(0),
        minimized: client.workspace.name == MINIMIZED,
        fullscreen,
        workspace: client.workspace.name,
        width: client.size[0],
        stable_id: client.stable_id,
    })
}

fn fetch() -> Option<State> {
    #[derive(Deserialize)]
    struct Active {
        address: Option<String>,
    }
    let mut clients: Vec<RawClient> = query("clients")?;
    clients.sort_by_key(|c| if c.focus_order < 0 { i64::MAX } else { c.focus_order });
    Some(State {
        windows: clients.into_iter().filter_map(window_of).collect(),
        active: query::<Active>("activewindow").and_then(|a| a.address).and_then(|a| parse_address(&a)),
        monitors: query("monitors")?,
    })
}

fn refresh() {
    if let Some(state) = fetch() {
        *STATE.lock().unwrap() = Some(state);
    }
}

pub fn state() -> Option<State> {
    if !available() {
        return None;
    }
    if STATE.lock().unwrap().is_none() {
        refresh();
    }
    STATE.lock().unwrap().clone()
}

/// Há um app em tela cheia no monitor que contém o ponto?
pub fn fullscreen_at(point: (i32, i32)) -> bool {
    STATE.lock().unwrap().as_ref().is_some_and(|s| s.fullscreen_at(point))
}

/// Há uma janela de outro app à vista no monitor que contém o ponto?
pub fn occupied_at(point: (i32, i32)) -> bool {
    STATE.lock().unwrap().as_ref().is_some_and(|s| s.occupied_at(point, std::process::id()))
}

/// O cursor global, no mesmo espaço dos monitores (ver [`Monitor::gdk_scale`]).
pub fn pointer() -> Option<(i32, i32)> {
    #[derive(Deserialize)]
    struct Pos {
        x: f64,
        y: f64,
    }
    if !available() {
        return None;
    }
    let pos: Pos = query("cursorpos")?;
    let guard = STATE.lock().unwrap();
    let scale = guard.as_ref().and_then(|s| {
        s.monitors.iter().find(|m| {
            let [x, y, w, h] = m.logical();
            pos.x >= x && pos.x < x + w && pos.y >= y && pos.y < y + h
        })
    });
    let scale = scale.map_or(1.0, Monitor::gdk_scale);
    Some(((pos.x * scale) as i32, (pos.y * scale) as i32))
}

fn accepted(reply: Option<String>) -> bool {
    reply.is_some_and(|r| r.trim() == "ok")
}

fn dispatch(lua: &str, legacy: &str) {
    if !accepted(request(&format!("/dispatch {lua}"))) && !accepted(request(&format!("/dispatch {legacy}"))) {
        log::warn!("o Hyprland recusou a ação: {legacy}");
    }
}

fn move_to(id: i64, workspace: &str) {
    dispatch(
        &format!("hl.dsp.window.move({{ workspace = \"{workspace}\", follow = false, window = \"address:{id:#x}\" }})"),
        &format!("movetoworkspacesilent {workspace},address:{id:#x}"),
    );
}

/// Traz a janela para a frente; uma minimizada volta para a área de trabalho que o usuário vê.
pub fn activate(id: i64) {
    let state = fetch().unwrap_or_default();
    if state.windows.iter().any(|w| w.id == id && w.minimized) {
        if let Some(monitor) = state.monitors.iter().find(|m| m.focused).or(state.monitors.first()) {
            move_to(id, &monitor.active_workspace.selector());
        }
    }
    dispatch(&format!("hl.dsp.focus({{ window = \"address:{id:#x}\" }})"), &format!("focuswindow address:{id:#x}"));
}

pub fn minimize(id: i64) {
    move_to(id, MINIMIZED);
}

pub fn close(id: i64) {
    dispatch(&format!("hl.dsp.window.close({{ window = \"address:{id:#x}\" }})"), &format!("closewindow address:{id:#x}"));
}

/// A área de trabalho vazia que "mostrar área de trabalho" abre num monitor. Com nome próprio: uma
/// numerada pode pertencer a outro monitor, e o foco iria para lá.
fn desktop_of(monitor: &Monitor) -> String {
    format!("desktop-{}", monitor.name)
}

/// Para onde cada monitor vai em "mostrar área de trabalho" (monitor e área). Se algum já está na
/// área vazia dele, é a volta, para `before`.
fn desktop_steps(state: &State, before: &mut Vec<(String, String)>) -> Vec<(String, String)> {
    let shown = |m: &Monitor| m.active_workspace.name == desktop_of(m);
    if state.monitors.iter().any(shown) {
        return std::mem::take(before)
            .into_iter()
            .filter(|(name, _)| state.monitors.iter().any(|m| m.name == *name && shown(m)))
            .collect();
    }
    let busy = state.monitors.iter().filter(|m| state.visible_on(m).next().is_some());
    let (back, steps) = busy.map(|m| ((m.name.clone(), m.active_workspace.selector()), (m.name.clone(), format!("name:{}", desktop_of(m))))).unzip();
    *before = back;
    steps
}

/// Mostra a área de trabalho indo para uma vazia em cada monitor, o que mantém a disposição das
/// janelas; de novo, volta para onde cada monitor estava.
pub fn toggle_desktop() -> Result<(), String> {
    static BEFORE: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let state = fetch().ok_or(crate::i18n::tr("o Hyprland não respondeu", "Hyprland didn't respond", "Hyprland yanıt vermedi"))?;
    let steps = desktop_steps(&state, &mut BEFORE.lock().unwrap());
    for (monitor, workspace) in &steps {
        dispatch(&format!("hl.dsp.focus({{ monitor = \"{monitor}\" }})"), &format!("focusmonitor {monitor}"));
        dispatch(&format!("hl.dsp.focus({{ workspace = \"{workspace}\" }})"), &format!("workspace {workspace}"));
    }
    if let Some(focused) = state.monitors.iter().find(|m| m.focused).filter(|_| !steps.is_empty()) {
        dispatch(&format!("hl.dsp.focus({{ monitor = \"{}\" }})", focused.name), &format!("focusmonitor {}", focused.name));
    }
    Ok(())
}

/// Miniatura da janela pelo `grim` (que o Omarchy já traz); sem ele, `None`, e a prévia mostra o ícone.
pub fn thumbnail(id: i64) -> Option<image::RgbaImage> {
    let window = state()?.windows.into_iter().find(|w| w.id == id)?;
    let stable_id = window.stable_id?;
    // Já reduzida: capturar e decodificar a janela inteira atrasaria cada prévia.
    let scale = (f64::from(crate::windows_list::THUMBNAIL_WIDTH) / window.width.max(1.0)).clamp(0.05, 1.0).to_string();
    let mut command = std::process::Command::new("grim");
    crate::util::configure_host_command(&mut command);
    let output = command.args(["-l", "1", "-s", &scale, "-T", &stable_id, "-"]).stdin(std::process::Stdio::null()).output().ok()?;
    output.status.success().then(|| image::load_from_memory_with_format(&output.stdout, image::ImageFormat::Png).ok())?.map(|img| img.to_rgba8())
}

#[derive(Deserialize)]
struct Bind {
    #[serde(default)]
    modmask: u32,
    #[serde(default)]
    submap: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    keycode: u32,
    #[serde(default)]
    description: String,
    #[serde(default)]
    arg: String,
}

/// Começo da descrição dos atalhos do Pier.
const SHORTCUT_LABEL: &str = "Pier: ";

impl Bind {
    /// Um atalho do próprio Pier (o de uma instância que caiu fica), inclusive os das versões
    /// anteriores (`Pier: app N`, `pier-app:N`).
    fn own(&self) -> bool {
        self.description.starts_with(SHORTCUT_LABEL) || self.arg.starts_with(SHORTCUT_EVENT) || self.arg.starts_with("pier-app:")
    }

    /// A tecla como o `hl.unbind` a escreve.
    fn key_name(&self) -> String {
        if self.keycode > 0 { format!("code:{}", self.keycode) } else { self.key.clone() }
    }

    fn mod_names(&self) -> impl Iterator<Item = &'static str> + '_ {
        [(4, "CTRL"), (8, "ALT"), (1, "SHIFT"), (64, "SUPER")].into_iter().filter(|(bit, _)| self.modmask & bit != 0).map(|(_, name)| name)
    }

    /// Usa a mesma combinação, pelo código ou pelo nome da tecla (o do layout dos EUA ou o atual).
    fn uses(&self, accel: Accel, localized: &Key) -> bool {
        let aliases: &[&str] = match accel.key.sym {
            "prior" => &["page_up"],
            "next" => &["page_down"],
            "return" => &["enter"],
            _ => &[],
        };
        let named = [accel.key.sym, localized.sym].iter().chain(aliases).any(|name| self.key.eq_ignore_ascii_case(name));
        self.modmask == accel.hyprland_mask() && self.submap.is_empty() && (self.keycode == accel.key.xkb || named || self.key == accel.hyprland_key())
    }
}

/// A combinação já é de um atalho do usuário?
fn taken(binds: &[Bind], accel: Accel) -> bool {
    // O nome da tecla no layout atual, lido uma vez só.
    let localized = crate::shortcuts::layout::localize(accel).key;
    binds.iter().any(|b| !b.own() && b.uses(accel, localized))
}

/// As configurações e as novidades abrem flutuando: lado a lado com outras janelas elas ficariam
/// menores do que o conteúdo delas aceita. A dock e os painéis não são janelas para o Hyprland.
fn float_own_windows() {
    let lua = "/eval hl.window_rule({ name = \"pier-windows\", match = { class = \"^(pier)$\" }, float = true, center = true })";
    if !accepted(request(lua)) {
        request("/keyword windowrulev2 float,class:^(pier)$");
    }
}

static BOUND: Mutex<Vec<Accel>> = Mutex::new(Vec::new());

fn bind(accel: Accel) -> bool {
    let (combo, event) = (accel.hyprland_combo(), format!("{SHORTCUT_EVENT}{accel}"));
    let lua = format!("/eval hl.bind(\"{combo}\", hl.dsp.event(\"{event}\"), {{ description = \"{SHORTCUT_LABEL}{accel}\" }})");
    accepted(request(&lua)) || accepted(request(&format!("/keyword bind {},{},event,{event}", accel.hyprland_mods(), accel.hyprland_key())))
}

fn unbind(combo: &str, mods: &str, key: &str) {
    if !accepted(request(&format!("/eval hl.unbind(\"{combo}\")"))) {
        request(&format!("/keyword unbind {mods},{key}"));
    }
}

/// O `unbind` tira todos os atalhos da combinação: só se nenhum deles for do usuário.
fn unbind_own(binds: &[Bind], accel: Accel) {
    if !taken(binds, accel) {
        unbind(&accel.hyprland_combo(), &accel.hyprland_mods(), &accel.hyprland_key());
    }
}

/// Os atalhos que uma instância anterior deixou.
fn remove_leftovers(binds: &[Bind]) {
    for b in binds.iter().filter(|b| b.own()) {
        let shared = binds.iter().any(|o| !o.own() && o.modmask == b.modmask && o.submap == b.submap && o.key_name() == b.key_name());
        if !shared {
            let mods: Vec<&str> = b.mod_names().collect();
            let combo = mods.iter().copied().chain([b.key_name().as_str()]).collect::<Vec<_>>().join(" + ");
            unbind(&combo, &mods.join(" "), &b.key_name());
        }
    }
}

/// Registra `added` sem nunca passar por cima de um atalho do usuário.
pub fn apply_shortcuts(removed: &[Binding], added: &[Binding]) -> Vec<Status> {
    let Some(binds) = query::<Vec<Bind>>("binds") else { return vec![Status::Unknown; added.len()] };
    let mut bound = BOUND.lock().unwrap();
    static CLEANED: std::sync::Once = std::sync::Once::new();
    CLEANED.call_once(|| remove_leftovers(&binds));
    for binding in removed {
        unbind_own(&binds, binding.accel);
        bound.retain(|a| *a != binding.accel);
    }
    added
        .iter()
        .map(|binding| {
            if taken(&binds, binding.accel) || !bind(binding.accel) {
                return Status::Refused;
            }
            // Depois de um `hyprctl reload` a combinação já pode estar anotada.
            bound.retain(|a| *a != binding.accel);
            bound.push(binding.accel);
            Status::Active
        })
        .collect()
}

/// Devolve as combinações ao fechar: sem o Pier elas não fariam nada, mas ninguém mais as receberia.
pub fn release_shortcuts() {
    let bound = std::mem::take(&mut *BOUND.lock().unwrap());
    if !bound.is_empty() {
        let binds = query::<Vec<Bind>>("binds").unwrap_or_default();
        bound.into_iter().for_each(|accel| unbind_own(&binds, accel));
    }
}

/// A combinação apertada, se o evento for de um atalho do Pier.
fn shortcut_of(event: &str) -> Option<Accel> {
    event.strip_prefix("custom>>")?.strip_prefix(SHORTCUT_EVENT)?.trim().parse().ok()
}

/// Eventos que não mudam nada do que o Pier lê.
fn irrelevant(event: &str) -> bool {
    ["activelayout>>", "openlayer>>", "closelayer>>", "custom>>", "submap>>", "screencast"].iter().any(|prefix| event.starts_with(prefix))
}

/// Acompanha os eventos do Hyprland. Eventos chegam em rajadas: o estado é lido de novo quando a
/// rajada acaba, ou a cada `MAX_WAIT` se ela não acabar.
pub fn start(on_change: impl Fn() + Send + 'static, on_shortcut: impl Fn(Accel) + Send + 'static, on_reload: impl Fn() + Send + 'static) {
    const QUIET: Duration = Duration::from_millis(40);
    const MAX_WAIT: Duration = Duration::from_millis(160);
    let Some(mut stream) = socket(".socket2.sock").and_then(|path| UnixStream::connect(path).ok()) else { return };
    float_own_windows();
    std::thread::spawn(move || {
        refresh();
        on_change();
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut pending: Option<Instant> = None;
        loop {
            let _ = stream.set_read_timeout(pending.map(|_| QUIET));
            let quiet = match stream.read(&mut chunk) {
                Ok(0) => return,
                Ok(n) => {
                    buffer.extend_from_slice(&chunk[..n]);
                    false
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => true,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return,
            };
            while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buffer.drain(..=end).collect();
                let event = String::from_utf8_lossy(&line);
                if let Some(accel) = shortcut_of(&event) {
                    on_shortcut(accel);
                } else if event.starts_with("configreloaded>>") {
                    // Recarregar a configuração apaga o que foi registrado em tempo de execução.
                    float_own_windows();
                    on_reload();
                }
                if !irrelevant(&event) {
                    pending.get_or_insert_with(Instant::now);
                }
            }
            if pending.is_some_and(|since| quiet || since.elapsed() >= MAX_WAIT) {
                pending = None;
                refresh();
                on_change();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(json: serde_json::Value) -> Monitor {
        serde_json::from_value(json).unwrap()
    }

    fn client(json: serde_json::Value) -> Window {
        window_of(serde_json::from_value(json).unwrap()).unwrap()
    }

    fn two_monitors(windows: Vec<Window>) -> State {
        State {
            windows,
            active: None,
            monitors: vec![
                monitor(serde_json::json!({ "name": "HDMI-A-1", "x": 0, "y": 0, "width": 1920, "height": 1080, "scale": 1.0, "focused": false,
                    "activeWorkspace": { "id": 1, "name": "1" }, "specialWorkspace": { "id": 0, "name": "" } })),
                monitor(serde_json::json!({ "name": "DP-3", "x": 1920, "y": 0, "width": 1920, "height": 1080, "scale": 1.0, "focused": true,
                    "activeWorkspace": { "id": 11, "name": "11" }, "specialWorkspace": { "address": "", "type": "", "name": "" } })),
            ],
        }
    }

    const LEFT: (i32, i32) = (960, 540);
    const RIGHT: (i32, i32) = (2880, 540);

    #[test]
    fn each_monitor_answers_for_its_own_windows() {
        let state = two_monitors(vec![client(serde_json::json!({ "address": "0x1", "class": "foot", "pid": 7, "workspace": { "id": 11, "name": "11" }, "fullscreen": 2 }))]);
        assert!(state.fullscreen_at(RIGHT) && !state.fullscreen_at(LEFT));
        assert!(state.occupied_at(RIGHT, 1) && !state.occupied_at(LEFT, 1));
        // A janela de configurações do próprio Pier não esconde a dock.
        assert!(!state.occupied_at(RIGHT, 7));
    }

    #[test]
    fn hidden_and_minimized_windows_do_not_occupy_a_monitor() {
        let elsewhere = client(serde_json::json!({ "address": "0x1", "pid": 7, "workspace": { "id": 4, "name": "4" }, "fullscreen": 2 }));
        let minimized = client(serde_json::json!({ "address": "0x2", "pid": 7, "workspace": { "id": -98, "name": "special:minimized" } }));
        assert!(minimized.minimized);
        let state = two_monitors(vec![elsewhere, minimized]);
        assert!(!state.occupied_at(LEFT, 1) && !state.occupied_at(RIGHT, 1) && !state.fullscreen_at(LEFT));
    }

    #[test]
    fn maximized_is_not_fullscreen() {
        let window = |mode: serde_json::Value| client(serde_json::json!({ "address": "0x1", "fullscreen": mode }));
        assert!(!window(0.into()).fullscreen && !window(1.into()).fullscreen);
        assert!(window(2.into()).fullscreen && window(3.into()).fullscreen);
        assert!(window(true.into()).fullscreen && !window(false.into()).fullscreen);
    }

    #[test]
    fn monitor_geometry_follows_the_gdk_scale() {
        let fractional = monitor(serde_json::json!({ "name": "A", "x": 1920, "y": 0, "width": 2880, "height": 1800, "scale": 1.5 }));
        let band = fractional.band();
        assert_eq!((band.left, band.top, band.right, band.bottom), (3840, 0, 7680, 2400));
        let rotated = monitor(serde_json::json!({ "name": "B", "x": 0, "y": 0, "width": 1920, "height": 1080, "scale": 1.0, "transform": 1 }));
        assert_eq!((rotated.band().width(), rotated.band().height()), (1080, 1920));
    }

    #[test]
    fn show_desktop_goes_and_comes_back_on_busy_monitors() {
        let step = |a: &str, b: &str| (a.to_string(), b.to_string());
        let mut state = two_monitors(vec![client(serde_json::json!({ "address": "0x1", "workspace": { "id": 11, "name": "11" } }))]);
        let mut before = Vec::new();
        assert_eq!(desktop_steps(&state, &mut before), [step("DP-3", "name:desktop-DP-3")]);
        state.monitors[1].active_workspace = WorkspaceRef { id: -1337, name: "desktop-DP-3".into() };
        assert_eq!(desktop_steps(&state, &mut before), [step("DP-3", "11")]);
        assert!(before.is_empty());
    }

    #[test]
    fn addresses_round_trip() {
        let id = parse_address("0x562c93ab79b0").unwrap();
        assert_eq!(format!("{id:#x}"), "0x562c93ab79b0");
        assert!(id < 1 << 53);
        assert_eq!(parse_address(""), None);
        assert_eq!(parse_address("0x0"), None);
    }

    fn binds(json: serde_json::Value) -> Vec<Bind> {
        serde_json::from_value(json).unwrap()
    }

    fn accel(text: &str) -> Accel {
        text.parse().unwrap()
    }

    #[test]
    fn shortcuts_leave_the_users_binds_alone() {
        let binds = binds(serde_json::json!([
            { "modmask": 12, "key": "1", "keycode": 0, "submap": "" },
            { "modmask": 12, "key": "", "keycode": 12, "submap": "" },
            { "modmask": 64, "key": "2", "keycode": 0, "submap": "" },
            { "modmask": 12, "key": "4", "keycode": 0, "submap": "resize" },
            { "modmask": 64, "key": "T", "keycode": 0, "submap": "" },
            { "modmask": 64, "key": "code:24", "keycode": 0, "submap": "" },
            { "modmask": 12, "key": "Return", "keycode": 0, "submap": "" }
        ]));
        let free: Vec<usize> = (1..=9).filter(|n| !taken(&binds, Accel::position(*n))).collect();
        assert_eq!(free, [2, 4, 5, 6, 7, 8, 9]);
        assert!(taken(&binds, accel("Super+KeyT")) && taken(&binds, accel("Super+KeyQ")) && taken(&binds, accel("Ctrl+Alt+Enter")));
        assert!(!taken(&binds, accel("Ctrl+Alt+KeyT")) && !taken(&binds, accel("Super+Shift+KeyT")));
    }

    #[test]
    fn recognizes_shortcuts_left_by_an_instance_that_crashed() {
        let binds = binds(serde_json::json!([
            { "modmask": 12, "keycode": 11, "description": "Pier: app 2", "arg": "28" },
            { "modmask": 12, "keycode": 12, "arg": "pier-app:3" },
            { "modmask": 65, "keycode": 28, "description": "Pier: Shift+Super+KeyT", "arg": "29" },
            { "modmask": 12, "keycode": 13, "description": "Terminal" },
        ]));
        assert_eq!(binds.iter().filter(|b| b.own()).count(), 3);
        assert_eq!(binds[2].mod_names().collect::<Vec<_>>(), ["SHIFT", "SUPER"]);
        assert_eq!(binds[2].key_name(), "code:28");
        // Os do próprio Pier não impedem registrar de novo.
        assert!(!taken(&binds, Accel::position(2)));
    }

    #[test]
    fn reads_only_its_own_shortcut_events() {
        assert_eq!(shortcut_of("custom>>pier-shortcut:Ctrl+Alt+Digit1\n"), Some(Accel::position(1)));
        assert_eq!(shortcut_of("custom>>pier-shortcut:F13"), Some(accel("F13")));
        assert_eq!(shortcut_of("custom>>pier-shortcut:Shift+KeyA"), None);
        assert_eq!(shortcut_of("custom>>other:1"), None);
        assert_eq!(shortcut_of("workspace>>1"), None);
    }
}
