//! Carregamento dinâmico da `libgtk-layer-shell` e helpers para superfícies `wl_layer_surface`.
//!
//! Usar `dlopen` em vez de `#[link(name = "gtk-layer-shell")]` evita dependência obrigatória em
//! tempo de compilação/empacotamento e permite cair para o XWayland quando a biblioteca não está
//! instalada na máquina do usuário.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Mutex, OnceLock};

use gtk::prelude::*;

use crate::dock_window::{Band, Placement, BOTTOM, LEFT, TOP};

pub const LAYER_TOP: c_int = 2;
pub const LAYER_OVERLAY: c_int = 3;
pub const KEYBOARD_ON_DEMAND: c_int = 2;
const KEYBOARD_NONE: c_int = 0;

const EDGE_LEFT: c_int = 0;
const EDGE_RIGHT: c_int = 1;
const EDGE_TOP: c_int = 2;
const EDGE_BOTTOM: c_int = 3;

const RTLD_LAZY: c_int = 1;

#[link(name = "dl")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

struct Api {
    init_for_window: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow),
    set_layer: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, c_int),
    set_namespace: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, *const c_char),
    set_keyboard_mode: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, c_int),
    set_anchor: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, c_int, c_int),
    set_margin: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, c_int, c_int),
    set_exclusive_zone: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, c_int),
    set_monitor: unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, *mut gtk::gdk::ffi::GdkMonitor),
}

// Todos os ponteiros vêm de `dlsym` numa biblioteca mantida aberta pelo resto do processo.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

unsafe fn load_sym<T: Copy>(handle: *mut c_void, name: &CStr) -> Option<T> {
    let ptr = dlsym(handle, name.as_ptr());
    if ptr.is_null() {
        return None;
    }
    Some(std::mem::transmute_copy(&ptr))
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let mut handle = dlopen(c"libgtk-layer-shell.so.0".as_ptr(), RTLD_LAZY);
        if handle.is_null() {
            handle = dlopen(c"libgtk-layer-shell.so".as_ptr(), RTLD_LAZY);
        }
        if handle.is_null() {
            return None;
        }
        Some(Api {
            init_for_window: load_sym(handle, c"gtk_layer_init_for_window")?,
            set_layer: load_sym(handle, c"gtk_layer_set_layer")?,
            set_namespace: load_sym(handle, c"gtk_layer_set_namespace")?,
            set_keyboard_mode: load_sym(handle, c"gtk_layer_set_keyboard_mode")?,
            set_anchor: load_sym(handle, c"gtk_layer_set_anchor")?,
            set_margin: load_sym(handle, c"gtk_layer_set_margin")?,
            set_exclusive_zone: load_sym(handle, c"gtk_layer_set_exclusive_zone")?,
            set_monitor: load_sym(handle, c"gtk_layer_set_monitor")?,
        })
    })
    .as_ref()
}

pub fn available() -> bool {
    api().is_some()
}

fn layer_win(window: &gtk::ApplicationWindow) -> *mut gtk::ffi::GtkWindow {
    window.as_ptr().cast()
}

/// Borda da dock como `GtkLayerShellEdge`: LEFT=0, RIGHT=1, TOP=2, BOTTOM=3.
fn layer_edge(edge: u8) -> c_int {
    match edge {
        TOP => EDGE_TOP,
        BOTTOM => EDGE_BOTTOM,
        LEFT => EDGE_LEFT,
        _ => EDGE_RIGHT,
    }
}

/// O widget do webview dentro da janela (para pedir foco/ajustar o tamanho).
pub fn find_webview(w: &gtk::Widget) -> Option<gtk::Widget> {
    if w.type_().name() == "WebKitWebView" {
        return Some(w.clone());
    }
    if let Some(c) = w.downcast_ref::<gtk::Container>() {
        for ch in c.children() {
            if let Some(v) = find_webview(&ch) {
                return Some(v);
            }
        }
    }
    None
}

/// O `GdkMonitor` cuja geometria (lógica × escala) é a faixa física de `band`, se houver.
pub fn gdk_monitor_at(band: &Band) -> Option<gtk::gdk::Monitor> {
    let display = gtk::gdk::Display::default()?;
    for i in 0..display.n_monitors() {
        let monitor = display.monitor(i)?;
        let geo = monitor.geometry();
        let scale = monitor.scale_factor().max(1);
        if geo.x() * scale == band.left && geo.y() * scale == band.top && geo.width() * scale == band.width() && geo.height() * scale == band.height() {
            return Some(monitor);
        }
    }
    None
}

/// O KWin dá o teclado a toda layer surface que aceita foco quando ela é mapeada: a dock o tiraria
/// do app ao abrir, ao voltar da tela cheia e a cada troca de monitor. Nos wlroots ela precisa
/// aceitar foco para as animações do webview rodarem.
fn dock_keyboard_mode(kde: bool) -> c_int {
    if kde {
        KEYBOARD_NONE
    } else {
        KEYBOARD_ON_DEMAND
    }
}

/// Prepara uma janela da dock como layer surface antes de ser realizada/mostrada.
pub fn init_dock(window: &gtk::ApplicationWindow, edge: u8) {
    let Some(api) = api() else { return };
    window.set_decorated(false);
    let win = layer_win(window);
    unsafe {
        (api.init_for_window)(win);
        (api.set_layer)(win, LAYER_TOP);
        (api.set_namespace)(win, c"pier".as_ptr());
        (api.set_keyboard_mode)(win, dock_keyboard_mode(super::is_kde()));
        // A âncora precisa existir antes do realize: a superfície nasce dela.
        (api.set_anchor)(win, layer_edge(edge), 1);
    }
}

/// O KWin centra a dock lateral no que sobra dos painéis de cima e de baixo: com a altura do
/// monitor, ela vazaria da tela. Presa às duas pontas, é ele quem dá a altura. As de cima e de
/// baixo não: o KWin as arruma antes dos painéis laterais, e elas os encurtariam.
fn stretches(kde: bool, edge: c_int) -> bool {
    kde && matches!(edge, EDGE_LEFT | EDGE_RIGHT)
}

/// Âncoras e margens de um painel. `x` e `y` contam do canto do monitor. No KDE o painel se apoia
/// na borda da dock: o painel do Plasma empurra a dock para dentro, e só o KWin sabe quanto.
fn panel_anchors(beside: Option<(u8, i32)>, x: i32, y: i32) -> [(c_int, i32); 2] {
    match beside.map(|(edge, gap)| (layer_edge(edge), gap)) {
        None => [(EDGE_LEFT, x), (EDGE_TOP, y)],
        Some((edge @ (EDGE_LEFT | EDGE_RIGHT), gap)) => [(edge, gap), (EDGE_TOP, y)],
        Some((edge, gap)) => [(EDGE_LEFT, x), (edge, gap)],
    }
}

/// Atualiza âncoras, margens, zona exclusiva e tamanho de uma dock.
pub(crate) fn apply_dock(label: &str, window: &gtk::ApplicationWindow, edge: u8, p: &Placement, zone_px: i32, scale: i32) {
    let Some(api) = api() else { return };
    let win = layer_win(window);
    let logical = |px: i32| (px as f64 / scale as f64).round() as i32;
    let monitor = &p.monitor;
    let margins = [
        logical(p.x - monitor.left),
        logical(monitor.right - (p.x + p.width as i32)),
        logical(p.y - monitor.top),
        logical(monitor.bottom - (p.y + p.height as i32)),
    ];
    let edge = layer_edge(edge);
    if let Some(gdk_mon) = gdk_monitor_at(monitor) {
        unsafe { (api.set_monitor)(win, gdk_mon.as_ptr()) };
    }
    static LAST_EDGES: OnceLock<Mutex<HashMap<String, c_int>>> = OnceLock::new();
    let mut last_edges = LAST_EDGES.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    if last_edges.insert(label.to_string(), edge) != Some(edge) {
        for e in 0..4 {
            if e != edge {
                unsafe { (api.set_anchor)(win, e, 0) };
            }
        }
        unsafe { (api.set_anchor)(win, edge, 1) };
        if stretches(super::is_kde(), edge) {
            unsafe {
                (api.set_anchor)(win, EDGE_TOP, 1);
                (api.set_anchor)(win, EDGE_BOTTOM, 1);
            }
        }
    }
    drop(last_edges);
    for (e, margin) in margins.into_iter().enumerate() {
        unsafe { (api.set_margin)(win, e as c_int, margin) };
    }
    unsafe { (api.set_exclusive_zone)(win, logical(zone_px)) };
    let w = (p.width as i32 / scale).max(1);
    let h = (p.height as i32 / scale).max(1);
    // No eixo preso às duas pontas não se pede mínimo, senão a janela não encolhe.
    let min_h = if stretches(super::is_kde(), edge) { -1 } else { h };
    window.set_default_size(w, h);
    window.set_size_request(w, min_h);
    window.resize(w, h);
    if let Some(v) = find_webview(window.upcast_ref()) {
        v.set_size_request(w, min_h);
    }
    window.activate();
}

/// Configura e posiciona um painel (popover de widget) como layer surface flutuante nas
/// coordenadas físicas `(x, y)` relativas ao monitor dado. Deve rodar antes de `show()`.
///
/// Com `beside` (borda da dock e a folga até ela, em pixels físicos), o compositor é quem afasta o
/// painel da borda: ver `panel_anchors`.
#[allow(clippy::too_many_arguments)]
pub fn init_panel(window: &gtk::ApplicationWindow, x: i32, y: i32, width: i32, height: i32, monitor: &Band, scale: f64, beside: Option<(u8, i32)>) {
    let Some(api) = api() else { return };
    window.set_decorated(false);
    let win = layer_win(window);
    let logical = |px: f64| (px / scale.max(1.0)).round() as i32;
    unsafe {
        (api.init_for_window)(win);
        (api.set_layer)(win, LAYER_OVERLAY);
        (api.set_namespace)(win, c"pier-panel".as_ptr());
        (api.set_keyboard_mode)(win, KEYBOARD_ON_DEMAND);
        // -1 faz o compositor ignorar a zona exclusiva da dock e contar as margens da borda real do
        // monitor; 0, contar do que sobra das zonas exclusivas.
        (api.set_exclusive_zone)(win, if beside.is_some() { 0 } else { -1 });
        if let Some(gdk_mon) = gdk_monitor_at(monitor) {
            (api.set_monitor)(win, gdk_mon.as_ptr());
        }
        for (edge, margin) in panel_anchors(beside, x - monitor.left, y - monitor.top) {
            (api.set_anchor)(win, edge, 1);
            (api.set_margin)(win, edge, logical(f64::from(margin)));
        }
    }
    window.set_default_size(width, height);
    window.set_size_request(width, height);
    window.resize(width, height);
    if let Some(v) = find_webview(window.upcast_ref()) {
        v.set_size_request(width, height);
    }
}

pub fn focus_window(window: &gtk::ApplicationWindow) {
    window.activate();
    if let Some(v) = find_webview(window.upcast_ref()) {
        v.grab_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dock_no_kde_nao_pega_o_teclado() {
        assert_eq!(dock_keyboard_mode(true), KEYBOARD_NONE);
        assert_eq!(dock_keyboard_mode(false), KEYBOARD_ON_DEMAND);
    }

    #[test]
    fn only_side_docks_on_kde_stretch() {
        assert!(stretches(true, EDGE_LEFT) && stretches(true, EDGE_RIGHT));
        assert!(!stretches(true, EDGE_TOP) && !stretches(true, EDGE_BOTTOM));
        assert!(!stretches(false, EDGE_LEFT));
    }

    #[test]
    fn a_kde_panel_rests_on_the_edge_of_the_dock() {
        use crate::dock_window::{BOTTOM, LEFT};
        assert_eq!(panel_anchors(None, 10, 20), [(EDGE_LEFT, 10), (EDGE_TOP, 20)]);
        assert_eq!(panel_anchors(Some((BOTTOM, 0)), 10, 20), [(EDGE_LEFT, 10), (EDGE_BOTTOM, 0)]);
        assert_eq!(panel_anchors(Some((LEFT, 80)), 10, 20), [(EDGE_LEFT, 80), (EDGE_TOP, 20)]);
    }
}
