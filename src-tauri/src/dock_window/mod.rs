//! Janela da dock: posicionamento na borda escolhida do monitor escolhido (o principal, por
//! padrão), reserva da área de trabalho, click-through fora da barra e ocultação automática.
//!
//! O estado (medidas vindas do frontend, borda da tela, modo de ocultar, visibilidade) é comum;
//! cada sistema tem um backend com `init`, `apply_layout` e `hit_rect_changed`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Monitor, WebviewWindow};

#[cfg_attr(target_os = "windows", path = "win32.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod backend;

pub use backend::init;
#[cfg(windows)]
pub use backend::{remove_appbar, reregister, init_extra, apply_layout_extra};
#[cfg(not(windows))]
pub use backend::init_extra;
#[cfg(target_os = "linux")]
pub use backend::apply_layout_extra;

pub const DOCK_LABEL: &str = "dock";
/// Prefixo do rótulo das janelas extras (`dock-extra-0`, `dock-extra-1`…). A capability em
/// `capabilities/default.json` casa com esse mesmo prefixo.
pub const EXTRA_LABEL_PREFIX: &str = "dock-extra-";

/// Borda da tela onde a dock fica.
pub const BOTTOM: u8 = 0;
pub const TOP: u8 = 1;
pub const LEFT: u8 = 2;
pub const RIGHT: u8 = 3;

static POSITION: AtomicU8 = AtomicU8::new(BOTTOM);

/// Tour em andamento: a dock fica à mostra, mesmo com "ocultar automaticamente".
static TOUR_HOLD: AtomicBool = AtomicBool::new(false);
/// O balão do tour na dock principal, clicável como a barra.
static TOUR: Mutex<Option<HitRect>> = Mutex::new(None);

pub fn set_tour_hold(app: &AppHandle, hold: bool) {
    let _changed = TOUR_HOLD.swap(hold, Ordering::SeqCst) != hold;
    #[cfg(target_os = "macos")]
    if _changed {
        backend::set_above_native(app, hold);
        // Só no tour: a escolha de esconder o Dock de vez continua sendo do usuário.
        if !app.state::<crate::config::ConfigState>().0.lock().unwrap().hide_taskbar {
            if hold {
                crate::taskbar::hide();
            } else {
                crate::taskbar::restore();
            }
        }
    }
    if !hold {
        *TOUR.lock().unwrap() = None;
        backend::hit_rect_changed(app);
    }
}

/// O tour já esconde o Dock do macOS; ao terminar, `set_tour_hold` segue a escolha salva.
pub fn tour_owns_native_bar() -> bool {
    cfg!(target_os = "macos") && TOUR_HOLD.load(Ordering::SeqCst)
}

#[tauri::command]
pub fn set_tour_rect(app: AppHandle, rect: Option<HitRect>) {
    *TOUR.lock().unwrap() = rect;
    backend::hit_rect_changed(&app);
}

fn tour_rect_for(label: &str) -> Option<HitRect> {
    (label == DOCK_LABEL).then(|| *TOUR.lock().unwrap()).flatten()
}

/// A dock está à mostra (ou escondida pelo "ocultar automaticamente"). Começa escondida: ela entra
/// na tela quando a página já desenhou a barra (`start_monitor_watch`).
static VISIBLE: AtomicBool = AtomicBool::new(false);
/// O frontend já respondeu via IPC (hit-rect/layout): a página carregou. No Wayland nativo o
/// wake de frames só pode começar daí — desenhar durante o load quebra a superfície do webview.
static FRONTEND_READY: AtomicBool = AtomicBool::new(false);

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn frontend_ready() -> bool {
    FRONTEND_READY.load(Ordering::SeqCst)
}
/// A dock está fora da tela de propósito: abrindo o Pier ou trocando de monitor.
static MOVING: AtomicBool = AtomicBool::new(true);
/// Um app ocupa a tela inteira do monitor da dock; ela some até ele sair, mesmo com o mouse na borda.
#[allow(dead_code)]
static FULLSCREEN_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Como `VISIBLE`, mas sem a regra de tela cheia da dock principal: as docks extras do Windows e
/// do Linux seguem esta e aplicam a tela cheia do próprio monitor.
#[cfg(any(windows, target_os = "linux"))]
static BASE_VISIBLE: AtomicBool = AtomicBool::new(false);
/// Até quando a dock fica à mostra depois de chegar num monitor, mesmo com o "ocultar
/// automaticamente": sem isso, numa tela com um app em foco ela chegaria escondida e a troca
/// passaria despercebida.
static ARRIVED_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
const ARRIVAL: Duration = Duration::from_millis(1500);
/// A saída da tela antiga, igual à transição do `.dock-hidden` no CSS.
const LEAVE: Duration = Duration::from_millis(260);
/// Para a janela assentar na tela nova antes de a dock entrar.
const SETTLE: Duration = Duration::from_millis(120);

const AUTO_HIDE_NEVER: u8 = 0;
const AUTO_HIDE_SMART: u8 = 1;
#[allow(dead_code)]
const AUTO_HIDE_ALWAYS: u8 = 2;
static AUTO_HIDE: AtomicU8 = AtomicU8::new(AUTO_HIDE_SMART);

/// Quanto tempo a dock continua à mostra depois que o mouse sai dela.
#[allow(dead_code)]
const HOVER_GRACE_MS: u64 = 500;

pub fn position() -> u8 {
    POSITION.load(Ordering::SeqCst)
}

/// Nome da borda, como o frontend e a extensão do GNOME o conhecem.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn edge_name() -> &'static str {
    match position() {
        TOP => "top",
        LEFT => "left",
        RIGHT => "right",
        _ => "bottom",
    }
}

fn parse_position(position: &str) -> u8 {
    match position {
        "top" => TOP,
        "left" => LEFT,
        "right" => RIGHT,
        _ => BOTTOM,
    }
}

pub fn init_position(position: &str) {
    POSITION.store(parse_position(position), Ordering::SeqCst);
}

/// Troca a borda onde a dock fica. A janela é reposicionada na hora, com as medidas que já estão
/// aqui (o frontend manda as novas logo em seguida).
pub fn set_position(app: &AppHandle, position: &str) {
    let position = parse_position(position);
    if POSITION.swap(position, Ordering::SeqCst) != position {
        if let Some(window) = app.get_webview_window(DOCK_LABEL) {
            backend::apply_layout(&window);
        }
        crate::extra_dock::apply_all_layouts(app);
    }
}

/// Monitor onde a dock fica: `primary`, `cursor` ou o id de um monitor (`monitor_ids`).
static MONITOR: Mutex<String> = Mutex::new(String::new());
/// Seguindo o cursor: o monitor para onde a dock foi por último (`None`: o principal).
static CURSOR_MONITOR: Mutex<Option<String>> = Mutex::new(None);

const PRIMARY: &str = "primary";
const CURSOR: &str = "cursor";
pub(crate) const ALL: &str = "all";
/// Seguindo o cursor, a dock só troca de monitor depois que ele fica um tempo no outro: passar de
/// raspão por uma tela no caminho não a arrasta junto.
const FOLLOW_TICK: Duration = Duration::from_millis(200);
const FOLLOW_DWELL: Duration = Duration::from_millis(400);

pub fn init_monitor(monitor: &str) {
    *MONITOR.lock().unwrap() = monitor.to_string();
}

/// Troca o monitor da dock. O painel aberto é fechado: ele ficaria ancorado no monitor antigo.
pub fn set_monitor(app: &AppHandle, monitor: &str) {
    let changed = std::mem::replace(&mut *MONITOR.lock().unwrap(), monitor.to_string()) != monitor;
    if changed {
        move_dock(app);
        // sync_from_setting é chamado dentro de move_dock, após arrive(), para garantir que as
        // janelas extras só sejam criadas quando a dock já está estável e visível.
    }
}

/// Ids estáveis para os monitores, na ordem recebida: o nome do sistema e, entre monitores com o
/// mesmo nome (dois do mesmo modelo), " 2", " 3"… da esquerda para a direita.
fn monitor_ids(monitors: &[(String, i32, i32)]) -> Vec<String> {
    monitors
        .iter()
        .map(|(name, x, y)| {
            let before = monitors.iter().filter(|(n, ox, oy)| n == name && (ox, oy) < (x, y)).count();
            if before == 0 {
                name.clone()
            } else {
                format!("{name} {}", before + 1)
            }
        })
        .collect()
}

fn ids_of(monitors: &[Monitor]) -> Vec<String> {
    let keys: Vec<_> = monitors
        .iter()
        .map(|m| (m.name().cloned().unwrap_or_else(|| "Monitor".into()), m.position().x, m.position().y))
        .collect();
    monitor_ids(&keys)
}

/// O monitor escolhido (ou, seguindo o cursor, o último para onde ela foi); se ele não estiver
/// conectado, o principal.
fn target_monitor(window: &WebviewWindow) -> Option<Monitor> {
    let mut wanted = MONITOR.lock().unwrap().clone();
    if wanted == CURSOR {
        wanted = CURSOR_MONITOR.lock().unwrap().clone().unwrap_or_default();
    }
    // "all": a janela principal fica no monitor primário; as extras cuidam dos outros.
    if wanted == ALL {
        wanted = PRIMARY.to_string();
    }
    if !wanted.is_empty() && wanted != PRIMARY {
        if let Ok(monitors) = window.available_monitors() {
            if let Some(i) = ids_of(&monitors).iter().position(|id| *id == wanted) {
                return monitors.into_iter().nth(i);
            }
        }
    }
    // No Wayland o tao nem sempre sabe o monitor primário (wl_output não tem esse conceito);
    // sem ele, o primeiro monitor da lista é o alvo.
    window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.available_monitors().ok().and_then(|mut m| if m.is_empty() { None } else { Some(m.remove(0)) }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub primary: bool,
    /// Tamanho em pixels lógicos.
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Vec<MonitorInfo> {
    let monitors = app.available_monitors().unwrap_or_default();
    // Sem primário (Wayland), o mesmo alvo de `target_monitor`: o primeiro. Com nenhum marcado, "all"
    // criaria uma dock extra por cima da principal.
    let primary = app.primary_monitor().ok().flatten().or_else(|| monitors.first().cloned()).map(|m| *m.position());
    ids_of(&monitors)
        .into_iter()
        .zip(&monitors)
        .map(|(id, m)| {
            let size = m.size().to_logical::<u32>(m.scale_factor() * ui_zoom());
            MonitorInfo {
                id,
                name: m.name().cloned().unwrap_or_else(|| "Monitor".into()),
                primary: Some(*m.position()) == primary,
                width: size.width,
                height: size.height,
            }
        })
        .collect()
}

/// O cursor global, quando o sistema sabe dizer.
pub fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    backend::cursor(app)
}

/// O `cursor` vem em pixels lógicos?
pub fn cursor_is_logical() -> bool {
    backend::cursor_is_logical()
}

/// O ponto (no espaço do `backend::cursor`) está no monitor? No macOS e no KWin cada monitor vem em
/// pixels da própria escala e o cursor em pontos lógicos: a comparação é nos lógicos.
fn contains(monitor: &Monitor, x: f64, y: f64) -> bool {
    let scale = if backend::cursor_is_logical() { monitor.scale_factor() * ui_zoom() } else { 1.0 };
    let (pos, size) = (monitor.position(), monitor.size());
    rect_contains((pos.x, pos.y), (size.width, size.height), scale, (x, y))
}

fn rect_contains(pos: (i32, i32), size: (u32, u32), scale: f64, (x, y): (f64, f64)) -> bool {
    let (left, top) = (pos.0 as f64 / scale, pos.1 as f64 / scale);
    let (width, height) = (size.0 as f64 / scale, size.1 as f64 / scale);
    x >= left && x < left + width && y >= top && y < top + height
}

/// Seguindo o cursor: o cursor ficou `FOLLOW_DWELL` em outro monitor, sem painel aberto (ele
/// fecharia no meio do uso)? Esse monitor vira o da dock. `pending` guarda o candidato e desde quando.
fn follow_cursor(app: &AppHandle, window: &WebviewWindow, pending: &mut Option<(String, Instant)>) {
    let (Some((x, y)), Ok(monitors)) = (backend::cursor(app), window.available_monitors()) else { return };
    let Some(index) = monitors.iter().position(|m| contains(m, x, y)) else { return };
    let current = target_monitor(window).map(|m| *m.position());
    if current == Some(*monitors[index].position()) || crate::panels::panel_open() {
        *pending = None;
        return;
    }
    let id = ids_of(&monitors).swap_remove(index);
    match pending {
        Some((candidate, since)) if *candidate == id => {
            if since.elapsed() >= FOLLOW_DWELL {
                *CURSOR_MONITOR.lock().unwrap() = Some(id);
                *pending = None;
            }
        }
        _ => *pending = Some((id, Instant::now())),
    }
}

/// Plugar ou desplugar um monitor, ou mudar a resolução, não move a janela sozinho: a cada segundo
/// confere se o monitor-alvo mudou e reposiciona a dock. Seguindo o cursor, confere mais vezes, e o
/// monitor-alvo muda junto com o cursor.
pub fn start_monitor_watch(app: AppHandle) {
    std::thread::spawn(move || {
        // Abrindo o Pier: a dock entra quando a página já mediu e desenhou a barra.
        let started = Instant::now();
        while hit_rect().width <= 0.0 && started.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(SETTLE);
        if let Some(window) = app.get_webview_window(DOCK_LABEL) {
            arrive(&window);
        }

        let mut pending = None;
        let mut last_monitor_count = 0usize;
        loop {
            let monitor_setting = MONITOR.lock().unwrap().clone();
            let following = monitor_setting == CURSOR;
            std::thread::sleep(if following { FOLLOW_TICK } else { Duration::from_secs(1) });
            // Uma troca em andamento já vai posicionar a dock no monitor-alvo mais recente.
            if MOVING.load(Ordering::SeqCst) {
                continue;
            }
            let Some(window) = app.get_webview_window(DOCK_LABEL) else { continue };
            if following {
                follow_cursor(&app, &window, &mut pending);
            }
            // "all": se um monitor foi plugado/desplugado, sincroniza as janelas extras.
            if monitor_setting == ALL {
                if let Ok(monitors) = window.available_monitors() {
                    let count = monitors.len();
                    if count != last_monitor_count {
                        last_monitor_count = count;
                        crate::extra_dock::sync_from_setting(&app, ALL);
                    }
                }
            } else {
                last_monitor_count = 0;
            }
            let Some(monitor) = target_monitor(&window) else { continue };
            // Compara com onde a dock foi posicionada de fato: uma troca pedida pelas configurações
            // já se moveu sozinha, e não pode ser animada de novo aqui.
            if *PLACED.lock().unwrap() != Some(monitor_key(&monitor)) {
                move_dock(&app);
            }
        }
    });
}

/// Medidas em pixels lógicos (CSS), informadas pelo frontend. As duas primeiras são medidas no eixo
/// da espessura da barra: a altura, nas bordas de cima e de baixo; a largura, nas laterais.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    /// Espessura reservada na borda da tela (a área que janelas maximizadas não ocupam).
    pub reserved: f64,
    /// Tamanho total da janela, incluindo a folga para a magnificação, as dicas e as prévias.
    pub window_size: f64,
    /// Quanto a área clicável cresce para dentro da tela enquanto o mouse está na dock.
    pub hover_headroom: f64,
    /// Espaço a mais para o balão do tour. Só vale o da dock principal.
    #[serde(default)]
    pub tour_room: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Raio dos cantos da barra, para o vidro acompanhar.
    #[serde(default)]
    pub radius: f64,
}

/// Retângulo em pixels de tela, ou em pixels da janela quando quem chama trabalha com o layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Band {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Faixa reservada e limites do monitor da dock, em pixels físicos de tela — usado para ancorar
/// os painéis dos widgets e a bandeja.
pub struct Reserved {
    pub band: Band,
    pub monitor: Band,
    pub scale: f64,
}

static LAYOUT: Mutex<Layout> = Mutex::new(Layout { reserved: 72.0, window_size: 170.0, hover_headroom: 80.0, tour_room: 0.0 });
/// Quanto a janela da dock principal cresce num passo do tour.
static TOUR_ROOM: Mutex<f64> = Mutex::new(0.0);
/// Geometria da barra medida pelo frontend, por janela (rótulo): cada dock (principal e extras)
/// mede a própria barra, e o tamanho/centro dependem do monitor em que ela está.
static HITS: Mutex<Option<HashMap<String, HitRect>>> = Mutex::new(None);
/// A área do Clawd, por janela: cada dock tem o seu, em coordenadas da própria janela.
static PET: Mutex<Option<HashMap<String, HitRect>>> = Mutex::new(None);
/// Última posição física calculada para cada dock, usada pelos painéis no Wayland onde
/// `outer_position()` não devolve coordenadas globais de tela.
static PLACEMENTS: Mutex<Option<HashMap<String, (i32, i32)>>> = Mutex::new(None);
/// Visibilidade das janelas extras que não são a da principal: pelo hover do próprio monitor
/// (macOS) ou pela tela cheia dele (Linux). As que não estão aqui seguem `VISIBLE`.
static EXTRA_VISIBLE: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn window_thickness(label: &str, window_size: f64) -> f64 {
    if label == DOCK_LABEL {
        window_size + *TOUR_ROOM.lock().unwrap()
    } else {
        window_size
    }
}

fn layout() -> Layout {
    *LAYOUT.lock().unwrap()
}

/// A barra da janela `label`, ou um `HitRect` zerado se ela ainda não mediu.
fn hit_rect_for(label: &str) -> HitRect {
    HITS.lock().unwrap().as_ref().and_then(|m| m.get(label).copied()).unwrap_or_default()
}

/// A barra da dock principal — a maioria dos chamadores do backend trabalha com ela.
fn hit_rect() -> HitRect {
    hit_rect_for(DOCK_LABEL)
}

fn auto_hide() -> u8 {
    AUTO_HIDE.load(Ordering::SeqCst)
}

/// A dock deve estar à mostra? `hovering` inclui a folga depois que o mouse sai.
#[allow(dead_code)]
fn want_visible(hovering: bool, app_focused: impl FnOnce() -> bool) -> bool {
    !FULLSCREEN_ACTIVE.load(Ordering::SeqCst) && want_visible_base(hovering, app_focused)
}

/// `want_visible` sem considerar a tela cheia.
#[allow(dead_code)]
fn want_visible_base(hovering: bool, app_focused: impl FnOnce() -> bool) -> bool {
    if MOVING.load(Ordering::SeqCst) {
        return false;
    }
    if TOUR_HOLD.load(Ordering::SeqCst) {
        return true;
    }
    if ARRIVED_UNTIL.lock().unwrap().is_some_and(|until| Instant::now() < until) {
        return true;
    }
    match auto_hide() {
        AUTO_HIDE_NEVER => true,
        AUTO_HIDE_SMART => hovering || !app_focused(),
        _ => hovering,
    }
}

/// Atualiza a visibilidade e avisa o frontend, que anima a dock para dentro/fora da tela; o vidro
/// nativo acompanha. Cada janela extra tem a própria visibilidade, decidida pela thread de
/// visibilidade (Linux) ou pela thread de ponteiro dela (Windows e macOS).
#[allow(dead_code)]
fn set_visible(window: &WebviewWindow, visible: bool) {
    use tauri::Emitter;
    if VISIBLE.swap(visible, Ordering::SeqCst) != visible {
        let _ = window.emit_to(window.label(), "dock-visibility", visible);
        crate::backdrop::set_hidden(window, !visible);
    }
}

/// Grava a visibilidade de uma janela extra. Retorna se ela mudou.
#[cfg_attr(windows, allow(dead_code))]
fn store_extra_visible(label: &str, visible: bool) -> bool {
    let mut states = EXTRA_VISIBLE.lock().unwrap();
    states.get_or_insert_with(HashMap::new).insert(label.to_string(), visible) != Some(visible)
}

/// Como `set_visible`, para uma janela extra que decide a própria visibilidade.
#[cfg_attr(windows, allow(dead_code))]
fn set_extra_visible(window: &WebviewWindow, visible: bool) {
    use tauri::Emitter;
    if store_extra_visible(window.label(), visible) {
        let _ = window.emit_to(window.label(), "dock-visibility", visible);
        crate::backdrop::set_hidden(window, !visible);
    }
}

/// Posição, tamanho e escala do monitor onde a dock foi posicionada por último.
type MonitorKey = (tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>, u64);
static PLACED: Mutex<Option<MonitorKey>> = Mutex::new(None);

fn monitor_key(monitor: &Monitor) -> MonitorKey {
    (*monitor.position(), *monitor.size(), monitor.scale_factor().to_bits())
}

/// A dock entra na tela (abrindo o Pier ou num monitor novo) e fica à mostra um instante.
fn arrive(window: &WebviewWindow) {
    *ARRIVED_UNTIL.lock().unwrap() = Some(Instant::now() + ARRIVAL);
    MOVING.store(false, Ordering::SeqCst);
    set_visible(window, true);
}

/// Troca a dock de monitor com animação: ela desliza para fora da tela antiga, a janela muda de
/// lugar e ela desliza para dentro da nova. Com uma troca já em andamento (ou o Pier abrindo), não
/// faz nada: a que está em andamento posiciona a dock no monitor-alvo do momento, e a thread de
/// monitores confere de novo depois.
fn move_dock(app: &AppHandle) {
    let Some(window) = app.get_webview_window(DOCK_LABEL) else { return };
    if MOVING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        crate::panels::close_open_panel(&app);
        if dock_visible() {
            set_visible(&window, false);
            std::thread::sleep(LEAVE);
        }
        backend::apply_layout(&window);
        std::thread::sleep(SETTLE);
        arrive(&window);
        // Sincronizar janelas extras após a dock estar estável e visível.
        let monitor_setting = MONITOR.lock().unwrap().clone();
        crate::extra_dock::sync_from_setting(&app, &monitor_setting);
        let _ = window.eval("location.reload()");
    });
}

fn parse_auto_hide(mode: &str) -> u8 {
    match mode {
        "never" => AUTO_HIDE_NEVER,
        "always" => AUTO_HIDE_ALWAYS,
        _ => AUTO_HIDE_SMART,
    }
}

/// Troca o modo de ocultar. Com ocultação ligada a dock não reserva área de trabalho, então
/// janelas maximizadas usam a tela inteira (como a taskbar em "ocultar automaticamente").
pub fn set_auto_hide(app: &AppHandle, mode: &str) {
    let mode = parse_auto_hide(mode);
    if AUTO_HIDE.swap(mode, Ordering::SeqCst) != mode {
        if let Some(window) = app.get_webview_window(DOCK_LABEL) {
            backend::apply_layout(&window);
        }
        crate::extra_dock::apply_all_layouts(app);
    }
}

/// Sem ocultar, a dock reserva a faixa dela e as janelas não a cobrem.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn reserves_space() -> bool {
    AUTO_HIDE.load(Ordering::SeqCst) == AUTO_HIDE_NEVER
}

pub fn init_auto_hide(mode: &str) {
    AUTO_HIDE.store(parse_auto_hide(mode), Ordering::SeqCst);
}

pub fn dock_visible() -> bool {
    VISIBLE.load(Ordering::SeqCst)
}

/// A dock da janela `label` está à mostra?
pub fn visible_for(label: &str) -> bool {
    EXTRA_VISIBLE.lock().unwrap().as_ref().and_then(|m| m.get(label).copied()).unwrap_or_else(dock_visible)
}

/// O rótulo é o da barra de uma dock? Vidros com nome (`label#nome`) não são.
pub fn is_dock_bar(key: &str) -> bool {
    key == DOCK_LABEL || (key.starts_with(EXTRA_LABEL_PREFIX) && !key.contains('#'))
}

#[tauri::command]
pub fn window_visible(window: WebviewWindow) -> bool {
    visible_for(window.label())
}

#[tauri::command]
pub fn set_dock_layout(window: WebviewWindow, layout: Layout) {
    *LAYOUT.lock().unwrap() = layout;
    // As extras medem o mesmo layout, mas não sabem do tour: o delas não apaga o da principal.
    if window.label() == DOCK_LABEL {
        *TOUR_ROOM.lock().unwrap() = layout.tour_room;
    }
    if let Some(dock) = window.app_handle().get_webview_window(DOCK_LABEL) {
        backend::apply_layout(&dock);
    }
    crate::extra_dock::apply_all_layouts(window.app_handle());
}

/// O mouse entrou ou saiu da área clicável da dock. Só o Linux usa: lá o click-through é feito
/// recortando a região de input da janela, e o hover vem do próprio WebView.
#[tauri::command]
pub fn set_dock_hover(window: WebviewWindow, hovering: bool) {
    backend::set_hover(window.label(), hovering);
}

/// A barra mudou de tamanho (itens, magnificação): atualiza a área clicável e o vidro. Cada janela
/// (a principal e as extras) manda a medida da própria barra; a geometria é guardada pelo rótulo
/// dela e o vidro é posicionado na janela que mediu.
#[tauri::command]
pub fn set_hit_rect(window: WebviewWindow, rect: HitRect) {
    FRONTEND_READY.store(true, Ordering::SeqCst);
    let label = window.label().to_string();
    {
        let mut hits = HITS.lock().unwrap();
        let hits = hits.get_or_insert_with(HashMap::new);
        if hits.get(&label) == Some(&rect) {
            return;
        }
        hits.insert(label, rect);
    }
    let glass = crate::backdrop::Rect { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    crate::backdrop::set_frame(&window, glass, rect.radius);
    backend::hit_rect_changed(window.app_handle());
}

/// Esquece a barra, o Clawd e a visibilidade de uma janela destruída.
pub fn forget_window(label: &str) {
    if let Some(m) = HITS.lock().unwrap().as_mut() {
        m.remove(label);
    }
    store_pet(label, None);
    if let Some(m) = PLACEMENTS.lock().unwrap().as_mut() {
        m.remove(label);
    }
    if let Some(m) = EXTRA_VISIBLE.lock().unwrap().as_mut() {
        m.remove(label);
    }
    // Uma janela destruída com o mouse em cima não recebe o evento de saída.
    backend::set_hover(label, false);
}

/// O Clawd (mascote das sessões do Claude Code) anda logo para fora da barra, então a área dele
/// também recebe clique, mesmo sem o cursor ter passado pela barra. `None` quando ele está
/// escondido ou não tem o que abrir.
#[tauri::command]
pub fn set_pet_rect(window: WebviewWindow, rect: Option<HitRect>) {
    store_pet(window.label(), rect);
    backend::hit_rect_changed(window.app_handle());
}

fn store_pet(label: &str, rect: Option<HitRect>) {
    let mut pets = PET.lock().unwrap();
    let pets = pets.get_or_insert_with(HashMap::new);
    match rect {
        Some(rect) => pets.insert(label.to_string(), rect),
        None => pets.remove(label),
    };
}

fn pet_rect_for(label: &str) -> Option<HitRect> {
    PET.lock().unwrap().as_ref().and_then(|m| m.get(label).copied())
}

/// O ponto (em pixels lógicos da janela `label`) está sobre o Clawd dela?
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn over_pet_for(label: &str, x: f64, y: f64) -> bool {
    [pet_rect_for(label), tour_rect_for(label)]
        .into_iter()
        .flatten()
        .any(|r| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
}

/// Como `over_pet_for`, na dock principal.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn over_pet(x: f64, y: f64) -> bool {
    over_pet_for(DOCK_LABEL, x, y)
}

/// A faixa de prévias das janelas abriu, mudou de tamanho (`Some`) ou fechou (`None`): o vidro
/// acompanha, como o da barra.
#[tauri::command]
pub fn set_preview_glass(app: AppHandle, rect: Option<HitRect>) {
    let Some(window) = app.get_webview_window(DOCK_LABEL) else { return };
    match rect {
        Some(r) => crate::backdrop::set_named_frame(&window, "preview", crate::backdrop::Rect { x: r.x, y: r.y, width: r.width, height: r.height }, r.radius),
        None => crate::backdrop::remove_named(&window, "preview"),
    }
}

/// Faixa de `reserved` pixels na borda escolhida do monitor. Na borda de cima a faixa começa
/// depois do que não pertence às janelas (a barra de menus do macOS).
fn reserved_band(monitor: Band, reserved: i32) -> Band {
    let top = monitor.top + backend::top_inset(monitor);
    match position() {
        TOP => Band::new(monitor.left, top, monitor.right, top + reserved),
        LEFT => Band::new(monitor.left, monitor.top, monitor.left + reserved, monitor.bottom),
        RIGHT => Band::new(monitor.right - reserved, monitor.top, monitor.right, monitor.bottom),
        _ => Band::new(monitor.left, monitor.bottom - reserved, monitor.right, monitor.bottom),
    }
}

/// Posição física global da janela da dock (pixels de tela).
pub fn dock_position(window: &WebviewWindow) -> Option<(i32, i32)> {
    if let Some(pos) = PLACEMENTS.lock().unwrap().as_ref().and_then(|m| m.get(window.label()).copied()) {
        return Some(pos);
    }
    window.outer_position().ok().map(|p| (p.x, p.y))
}

/// Faixa reservada no monitor da dock `window`, em pixels físicos de tela.
pub fn reserved_rect(window: &WebviewWindow) -> Option<Reserved> {
    let monitor = match crate::extra_dock::monitor_id_of(window.label()) {
        Some(id) => monitor_by_id(window, &id)?,
        None => target_monitor(window)?,
    };
    let scale = monitor.scale_factor() * ui_zoom();
    let pos = monitor.position();
    let size = monitor.size();
    let bounds = Band::new(pos.x, pos.y, pos.x + size.width as i32, pos.y + size.height as i32);
    let reserved = (layout().reserved * scale).round().max(0.0) as i32;
    Some(Reserved { band: reserved_band(dock_area(bounds), reserved), monitor: bounds, scale })
}

/// Área clicável da dock, em pixels da janela: a barra mais a folga para dentro da tela, como
/// `(x0, y0, x1, y1)`. Fora dela a janela é click-through.
pub fn clickable(hit: HitRect, headroom: f64, window: (f64, f64)) -> (f64, f64, f64, f64) {
    let (x0, y0, x1, y1) = (hit.x, hit.y, hit.x + hit.width, hit.y + hit.height);
    match position() {
        TOP => (x0, 0.0, x1, y1 + headroom),
        LEFT => (0.0, y0, x1 + headroom, y1),
        RIGHT => (x0 - headroom, y0, window.0, y1),
        _ => (x0, y0 - headroom, x1, window.1),
    }
}

/// Enquanto o frontend não mediu a barra, a área clicável é a faixa reservada inteira.
fn reserved_hit(layout: Layout, window: (f64, f64)) -> HitRect {
    let (width, height) = window;
    match position() {
        TOP => HitRect { x: 0.0, y: 0.0, width, height: layout.reserved, radius: 0.0 },
        LEFT => HitRect { x: 0.0, y: 0.0, width: layout.reserved, height, radius: 0.0 },
        RIGHT => HitRect { x: width - layout.reserved, y: 0.0, width: layout.reserved, height, radius: 0.0 },
        _ => HitRect { x: 0.0, y: height - layout.reserved, width, height: layout.reserved, radius: 0.0 },
    }
}

/// Faixa fina na borda da tela que revela a dock escondida, em pixels da janela.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn reveal_strip(thickness: f64, window: (f64, f64)) -> (f64, f64, f64, f64) {
    match position() {
        TOP => (0.0, 0.0, window.0, thickness),
        LEFT => (0.0, 0.0, thickness, window.1),
        RIGHT => (window.0 - thickness, 0.0, window.0, window.1),
        _ => (0.0, window.1 - thickness, window.0, window.1),
    }
}

/// Área clicável da dock na janela. `headroom` é a folga do hover, que só vale enquanto o cursor
/// está na dock; ela fica presa aos limites da janela.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn clickable_area(window: (f64, f64), headroom: f64) -> (f64, f64, f64, f64) {
    clickable_area_with(hit_rect(), window, headroom)
}

/// Como `clickable_area`, mas com a barra de uma janela específica (cada dock mede a própria).
pub fn clickable_area_with(hit: HitRect, window: (f64, f64), headroom: f64) -> (f64, f64, f64, f64) {
    let hit = if hit.width <= 0.0 { reserved_hit(layout(), window) } else { hit };
    let (x0, y0, x1, y1) = clickable(hit, headroom, window);
    (x0.max(0.0), y0.max(0.0), x1.min(window.0), y1.min(window.1))
}

/// O cursor encostou na borda da tela onde a dock vive? Revela a dock escondida.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn at_dock_edge(cx: f64, cy: f64, window: Band, scale: f64) -> bool {
    let reach = 2.0 * scale;
    let (left, top) = (window.left as f64, window.top as f64);
    let (right, bottom) = (window.right as f64, window.bottom as f64);
    match position() {
        TOP => cy <= top + reach && cx >= left && cx < right,
        LEFT => cx <= left + reach && cy >= top && cy < bottom,
        RIGHT => cx >= right - reach && cy >= top && cy < bottom,
        _ => cy >= bottom - reach && cx >= left && cx < right,
    }
}

/// Onde a janela da dock fica, em pixels físicos de tela.
#[derive(Clone, Copy, Debug)]
// O macOS não reserva área de trabalho, então só posiciona a janela; o Windows usa só a faixa.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct Placement {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Faixa que janelas maximizadas não devem ocupar.
    band: Band,
    /// Limites do monitor onde a janela ficou.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub(crate) monitor: Band,
    /// Escala do monitor onde a janela ficou.
    scale: f64,
}

/// Retângulo `(x, y, largura, altura)` da janela na borda dada. `inset` é o que não pertence às
/// janelas no topo do monitor (a barra de menus do macOS): a dock não entra nessa faixa.
fn window_rect(edge: u8, bounds: Band, thickness: i32, inset: i32) -> (i32, i32, u32, u32) {
    let width = bounds.width() as u32;
    let side_height = (bounds.height() - inset).max(1) as u32;
    match edge {
        TOP => (bounds.left, bounds.top + inset, width, thickness as u32),
        LEFT => (bounds.left, bounds.top + inset, thickness as u32, side_height),
        RIGHT => (bounds.right - thickness, bounds.top + inset, thickness as u32, side_height),
        _ => (bounds.left, bounds.bottom - thickness, width, thickness as u32),
    }
}

/// Pixels de janela por pixel da página, fora a escala do monitor (só no XWayland do KDE).
pub(crate) fn ui_zoom() -> f64 {
    #[cfg(target_os = "linux")]
    return backend::ui_zoom();
    #[cfg(not(target_os = "linux"))]
    1.0
}

/// Onde a dock se apoia: no X11 do Plasma, o monitor sem os painéis; nos outros, o monitor.
fn dock_area(bounds: Band) -> Band {
    #[cfg(target_os = "linux")]
    return backend::dock_area(bounds);
    #[cfg(not(target_os = "linux"))]
    bounds
}

/// Posiciona a janela no monitor dado, encostada na borda escolhida. Não grava em `PLACED`.
pub(crate) fn place_window_with(window: &WebviewWindow, monitor: Monitor) -> Option<Placement> {
    #[cfg(not(target_os = "macos"))]
    use tauri::{PhysicalPosition, PhysicalSize};
    let layout = layout();
    let scale = monitor.scale_factor() * ui_zoom();
    let pos = monitor.position();
    let size = monitor.size();
    let thickness = (window_thickness(window.label(), layout.window_size) * scale).round().max(1.0) as i32;
    let reserved = (layout.reserved * scale).round().max(0.0) as i32;
    let bounds = Band::new(pos.x, pos.y, pos.x + size.width as i32, pos.y + size.height as i32);
    let area = dock_area(bounds);
    let (x, y, width, height) = window_rect(position(), area, thickness, backend::top_inset(bounds));
    // No macOS o tao converte pixels físicos em pontos pela escala da tela onde a janela está
    // agora, não da tela de destino: indo de um Retina para um monitor 1x, a janela cairia no lugar
    // e no tamanho errados. Em pontos (pela escala do destino) ela chega certa.
    #[cfg(target_os = "macos")]
    {
        use tauri::{LogicalPosition, LogicalSize};
        let _ = window.set_size(LogicalSize::new(width as f64 / scale, height as f64 / scale));
        let _ = window.set_position(LogicalPosition::new(x as f64 / scale, y as f64 / scale));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window.set_size(PhysicalSize::new(width, height));
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    PLACEMENTS.lock().unwrap().get_or_insert_with(HashMap::new).insert(window.label().to_string(), (x, y));
    Some(Placement { x, y, width, height, band: reserved_band(area, reserved), monitor: bounds, scale })
}

/// Posiciona a janela na borda escolhida do monitor da dock, encostada na tela.
fn place_window(window: &WebviewWindow) -> Option<Placement> {
    let monitor = target_monitor(window)?;
    *PLACED.lock().unwrap() = Some(monitor_key(&monitor));
    place_window_with(window, monitor)
}

/// `None` quando o monitor não está conectado.
fn monitor_by_id(window: &WebviewWindow, monitor_id: &str) -> Option<Monitor> {
    let monitors = window.available_monitors().ok()?;
    let i = ids_of(&monitors).iter().position(|id| id == monitor_id)?;
    monitors.into_iter().nth(i)
}

/// Resolve o monitor pelo id e posiciona a janela nele. Não grava em `PLACED`.
/// Retorna `None` quando o monitor não está conectado.
pub(crate) fn place_window_on(window: &WebviewWindow, monitor_id: &str) -> Option<Placement> {
    place_window_with(window, monitor_by_id(window, monitor_id)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `POSITION` é global e os testes rodam em paralelo: sem a trava, um teste troca a borda
    /// no meio de outro.
    static POSITION_LOCK: Mutex<()> = Mutex::new(());

    fn with_position<T>(position: &str, f: impl FnOnce() -> T) -> T {
        let _guard = POSITION_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = POSITION.swap(parse_position(position), Ordering::SeqCst);
        let result = f();
        POSITION.store(previous, Ordering::SeqCst);
        result
    }

    const MONITOR: Band = Band { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn pet_at(x: f64) -> HitRect {
        HitRect { x, y: 0.0, width: 10.0, height: 10.0, radius: 0.0 }
    }

    #[test]
    fn extras_keep_their_own_visibility_and_others_follow_the_main_dock() {
        assert!(store_extra_visible("dock-extra-test-a", false));
        assert!(!store_extra_visible("dock-extra-test-a", false));
        assert!(!visible_for("dock-extra-test-a"));
        assert!(store_extra_visible("dock-extra-test-a", true));
        assert!(visible_for("dock-extra-test-a"));
        assert_eq!(visible_for("dock-extra-test-unknown"), dock_visible());
        assert_eq!(visible_for(DOCK_LABEL), dock_visible());

        forget_window("dock-extra-test-a");
        assert_eq!(visible_for("dock-extra-test-a"), dock_visible());
    }

    #[test]
    fn pet_area_belongs_to_the_window_that_reported_it() {
        store_pet("dock-extra-test-b", Some(pet_at(100.0)));
        store_pet("dock-extra-test-c", Some(pet_at(500.0)));
        assert!(over_pet_for("dock-extra-test-b", 105.0, 5.0));
        assert!(!over_pet_for("dock-extra-test-b", 505.0, 5.0));
        assert!(over_pet_for("dock-extra-test-c", 505.0, 5.0));

        store_pet("dock-extra-test-b", None);
        assert!(!over_pet_for("dock-extra-test-b", 105.0, 5.0));
        assert!(over_pet_for("dock-extra-test-c", 505.0, 5.0));

        forget_window("dock-extra-test-c");
        assert!(!over_pet_for("dock-extra-test-c", 505.0, 5.0));
    }

    #[test]
    fn only_the_bar_of_a_dock_counts_as_dock_bar() {
        assert!(is_dock_bar(DOCK_LABEL));
        assert!(is_dock_bar("dock-extra-0"));
        assert!(!is_dock_bar("dock-extra-0#previews"));
        assert!(!is_dock_bar("dock#previews"));
        assert!(!is_dock_bar("panel-calendar"));
    }

    #[test]
    fn a_logical_cursor_finds_its_scaled_monitor() {
        // Monitor lógico 1707x960 em x=1920, que o GTK anuncia com escala 2 (150% no KWin).
        let (pos, size) = ((3840, 0), (3414, 1920));
        assert!(rect_contains(pos, size, 2.0, (1920.0, 0.0)));
        assert!(rect_contains(pos, size, 2.0, (3626.0, 959.0)));
        assert!(!rect_contains(pos, size, 2.0, (1919.0, 500.0)));
        assert!(!rect_contains(pos, size, 2.0, (3627.0, 500.0)));
    }

    #[test]
    fn reserved_band_follows_the_edge() {
        assert_eq!(with_position("bottom", || reserved_band(MONITOR, 72)), Band::new(0, 1008, 1920, 1080));
        assert_eq!(with_position("top", || reserved_band(MONITOR, 72)), Band::new(0, 0, 1920, 72));
        assert_eq!(with_position("left", || reserved_band(MONITOR, 72)), Band::new(0, 0, 72, 1080));
        assert_eq!(with_position("right", || reserved_band(MONITOR, 72)), Band::new(1848, 0, 1920, 1080));
    }

    #[test]
    fn window_stays_below_the_menu_bar_on_every_edge_that_reaches_it() {
        let monitor = Band::new(100, 50, 2020, 1130);
        assert_eq!(window_rect(LEFT, monitor, 300, 28), (100, 78, 300, 1052));
        assert_eq!(window_rect(RIGHT, monitor, 300, 28), (1720, 78, 300, 1052));
        assert_eq!(window_rect(TOP, monitor, 300, 28), (100, 78, 1920, 300));
        assert_eq!(window_rect(BOTTOM, monitor, 300, 28), (100, 830, 1920, 300));
    }

    #[test]
    fn without_an_inset_the_window_takes_the_whole_edge() {
        let monitor = Band::new(0, 0, 1920, 1080);
        assert_eq!(window_rect(LEFT, monitor, 300, 0), (0, 0, 300, 1080));
        assert_eq!(window_rect(RIGHT, monitor, 300, 0), (1620, 0, 300, 1080));
        assert_eq!(window_rect(TOP, monitor, 300, 0), (0, 0, 1920, 300));
    }

    #[test]
    fn clickable_grows_towards_the_center_of_the_screen() {
        let hit = HitRect { x: 100.0, y: 1008.0, width: 400.0, height: 72.0, radius: 0.0 };
        let window = (1920.0, 1080.0);
        // Na base a área ganha a folga para cima e vai até o pé da janela.
        assert_eq!(with_position("bottom", || clickable(hit, 40.0, window)), (100.0, 968.0, 500.0, 1080.0));
        // Em cima ela ganha para baixo e começa no topo da janela.
        let top = HitRect { x: 100.0, y: 0.0, ..hit };
        assert_eq!(with_position("top", || clickable(top, 40.0, window)), (100.0, 0.0, 500.0, 112.0));
        // Nas laterais a folga é horizontal.
        let left = HitRect { x: 0.0, y: 300.0, width: 72.0, height: 400.0, radius: 0.0 };
        assert_eq!(with_position("left", || clickable(left, 40.0, window)), (0.0, 300.0, 112.0, 700.0));
        let right = HitRect { x: 1848.0, ..left };
        assert_eq!(with_position("right", || clickable(right, 40.0, window)), (1808.0, 300.0, 1920.0, 700.0));
    }

    #[test]
    fn without_a_measured_bar_the_whole_reserved_band_is_clickable() {
        let previous = layout();
        *LAYOUT.lock().unwrap() = Layout { reserved: 72.0, window_size: 170.0, hover_headroom: 80.0, tour_room: 0.0 };
        let no_bar = HitRect::default();
        let window = (1920.0, 1080.0);
        assert_eq!(with_position("right", || clickable_area_with(no_bar, window, 0.0)), (1848.0, 0.0, 1920.0, 1080.0));
        assert_eq!(with_position("bottom", || clickable_area_with(no_bar, window, 30.0)), (0.0, 978.0, 1920.0, 1080.0));
        *LAYOUT.lock().unwrap() = previous;
    }

    #[test]
    fn reveal_strip_stays_on_the_dock_edge() {
        let window = (1920.0, 1080.0);
        assert_eq!(with_position("bottom", || reveal_strip(2.0, window)), (0.0, 1078.0, 1920.0, 1080.0));
        assert_eq!(with_position("top", || reveal_strip(2.0, window)), (0.0, 0.0, 1920.0, 2.0));
        assert_eq!(with_position("left", || reveal_strip(2.0, window)), (0.0, 0.0, 2.0, 1080.0));
        assert_eq!(with_position("right", || reveal_strip(2.0, window)), (1918.0, 0.0, 1920.0, 1080.0));
    }

    #[test]
    fn dock_edge_only_reveals_near_the_dock() {
        let window = Band::new(0, 0, 1920, 1080);
        assert!(with_position("bottom", || at_dock_edge(900.0, 1079.0, window, 1.0)));
        assert!(!with_position("bottom", || at_dock_edge(900.0, 1000.0, window, 1.0)));
        assert!(with_position("top", || at_dock_edge(900.0, 1.0, window, 1.0)));
        assert!(with_position("left", || at_dock_edge(1.0, 500.0, window, 1.0)));
        assert!(with_position("right", || at_dock_edge(1919.0, 500.0, window, 1.0)));
        // A dock é uma faixa: encostar na borda fora do comprimento dela não revela nada.
        let band = Band::new(0, 0, 400, 300);
        assert!(!with_position("left", || at_dock_edge(1.0, 600.0, band, 1.0)));
    }

    #[test]
    fn monitors_with_the_same_name_get_a_number() {
        let ids = monitor_ids(&[
            ("Built-in Retina Display".into(), 0, 0),
            ("DELL U2720Q".into(), 3200, 0),
            ("DELL U2720Q".into(), 1440, 0),
        ]);
        // Da esquerda para a direita: o de x 1440 é o primeiro DELL, o de x 3200 o segundo.
        assert_eq!(ids, vec!["Built-in Retina Display", "DELL U2720Q 2", "DELL U2720Q"]);
    }

    #[test]
    fn the_tour_keeps_the_dock_in_view_unless_it_is_moving() {
        let (mode, moving) = (AUTO_HIDE.load(Ordering::SeqCst), MOVING.swap(false, Ordering::SeqCst));
        init_auto_hide("always");
        assert!(!want_visible_base(false, || true));
        TOUR_HOLD.store(true, Ordering::SeqCst);
        assert!(want_visible_base(false, || true));
        MOVING.store(true, Ordering::SeqCst);
        assert!(!want_visible_base(false, || true));
        TOUR_HOLD.store(false, Ordering::SeqCst);
        MOVING.store(moving, Ordering::SeqCst);
        AUTO_HIDE.store(mode, Ordering::SeqCst);
    }

    #[test]
    fn only_the_main_dock_grows_for_the_tour() {
        *TOUR_ROOM.lock().unwrap() = 70.0;
        assert_eq!(window_thickness(DOCK_LABEL, 210.0), 280.0);
        assert_eq!(window_thickness("dock-extra-a", 210.0), 210.0);
        *TOUR_ROOM.lock().unwrap() = 0.0;
    }

    #[test]
    fn layout_arrives_in_the_axis_of_the_edge() {
        let layout: Layout = serde_json::from_str(r#"{"reserved":80,"windowSize":260,"hoverHeadroom":180}"#).unwrap();
        assert_eq!((layout.reserved, layout.window_size, layout.hover_headroom), (80.0, 260.0, 180.0));
    }
}
