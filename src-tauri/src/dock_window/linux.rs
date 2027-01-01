//! Dock no Linux. A janela roda em X11/XWayland como `_NET_WM_WINDOW_TYPE_DOCK` (acima das
//! janelas, fora do alt-tab, sem foco). A área de trabalho é reservada pela extensão do GNOME ou,
//! sem ela, por struts X11.
//!
//! Click-through: no XWayland o cursor global não é confiável fora das janelas X11, então em vez
//! de acompanhá-lo a dock recorta a região de input da própria janela — a barra (mais a folga para
//! a magnificação enquanto o mouse está nela) ou, escondida, uma faixa de 2px na borda da tela. O
//! hover vem do próprio WebView (`set_dock_hover`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use gtk::prelude::*;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::{
    auto_hide, clickable_area_with, edge_name, hit_rect_for, is_dock_bar, layout, pet_rect_for, place_window, place_window_on, position, reveal_strip, tour_rect_for,
    set_extra_visible, set_visible, visible_for, want_visible, want_visible_base, Placement, AUTO_HIDE_NEVER, BASE_VISIBLE, BOTTOM, DOCK_LABEL,
    FULLSCREEN_ACTIVE, HOVER_GRACE_MS, LEFT, RIGHT, TOP,
};
use crate::platform::linux::{gnome_shell, hyprland, kwin, layer_shell, x11};

/// As docks com o mouse em cima, por rótulo: a folga de hover só vale na janela do cursor, mas
/// qualquer uma delas revela todas. No Hyprland, que diz as janelas de cada monitor, cada dock
/// decide por si.
static HOVER: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// Avisa a thread de visibilidade que o mouse entrou numa dock.
static HOVER_ENTERED: Condvar = Condvar::new();
static CENTERS: Mutex<BTreeMap<String, (i32, i32)>> = Mutex::new(BTreeMap::new());

/// Wayland nativo: âncoras, margens e zona exclusiva do layer-shell no lugar da posição e do
/// strut X11. A geometria vem do mesmo `Placement`: cada margem é a distância da janela à
/// borda correspondente do monitor (o compositor usa a da âncora e a do eixo livre).
fn apply_layer(label: &str, window: &gtk::ApplicationWindow, p: &Placement, scale: i32) {
    let zone = if auto_hide() == AUTO_HIDE_NEVER {
        match position() {
            TOP | BOTTOM => p.band.height(),
            _ => p.band.width(),
        }
    } else {
        0
    };
    layer_shell::apply_dock(label, window, position(), p, zone, scale);
}

/// O X11 do Plasma é o único caminho em que os painéis de outros precisam entrar na conta aqui:
/// no Wayland o compositor já os respeita.
fn avoids_panels() -> Option<&'static x11::X11> {
    x11::get().filter(|_| crate::platform::linux::is_kde() && !crate::platform::linux::is_native_wayland())
}

pub fn dock_area(bounds: super::Band) -> super::Band {
    let Some(x11) = avoids_panels() else { return bounds };
    let [left, top, right, bottom] = x11.free_area([bounds.left, bounds.top, bounds.right, bounds.bottom]);
    // No XWayland os painéis do Plasma são layer surfaces, sem strut: quem sabe deles é o KWin.
    inside_kwin_area(super::Band::new(left, top, right, bottom), bounds, &kwin::screens())
}

/// `area` sem o que o KWin diz estar ocupado no monitor `bounds` (pixels do X, que são os lógicos
/// do KWin vezes uma escala só).
fn inside_kwin_area(area: super::Band, bounds: super::Band, screens: &[kwin::KwinScreen]) -> super::Band {
    for screen in screens {
        let [x, y, width, _] = screen.geometry;
        let scale = bounds.width() as f64 / width;
        if (x * scale - bounds.left as f64).abs() > 2.0 || (y * scale - bounds.top as f64).abs() > 2.0 {
            continue;
        }
        let [x, y, width, height] = screen.area;
        let px = |v: f64| (v * scale).round() as i32;
        return super::Band::new(area.left.max(px(x)), area.top.max(px(y)), area.right.min(px(x + width)), area.bottom.min(px(y + height)));
    }
    area
}

/// Bits do zoom do WebView (0 = ainda não lido, vale 1).
static ZOOM: AtomicU64 = AtomicU64::new(0);

/// Pixels da janela por pixel da página. No KDE fora do layer-shell, numa escala fracionária o GTK
/// anuncia 1 e o WebKit amplia a página pelo DPI das fontes: sem esta conta a janela sai pequena e
/// o blur e a região de input, no lugar errado.
pub fn ui_zoom() -> f64 {
    match ZOOM.load(Ordering::SeqCst) {
        0 => 1.0,
        bits => f64::from_bits(bits),
    }
}

/// Só na thread principal. `dpi` é o `gtk-xft-dpi`, em 1024 avos.
fn zoom_for(dpi: i32) -> f64 {
    if dpi > 0 {
        f64::from(dpi) / (96.0 * 1024.0)
    } else {
        1.0
    }
}

fn read_zoom() {
    if crate::platform::linux::is_kde() && !crate::platform::linux::is_native_wayland() {
        if let Some(settings) = gtk::Settings::default() {
            ZOOM.store(zoom_for(settings.gtk_xft_dpi()).to_bits(), Ordering::SeqCst);
        }
    }
}

fn activate_wayland(window: &WebviewWindow) {
    if crate::platform::linux::is_native_wayland() {
        let w = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(gw) = w.gtk_window() {
                gw.activate();
            }
        });
    }
}

pub fn init(window: &WebviewWindow) {
    prepare_window(window);
    apply_layout(window);
    let _ = window.show();
    activate_wayland(window);
    let _ = window.set_visible_on_all_workspaces(true);
    update_input_region(window);
    start_visibility_thread(window.clone());
}

/// Uma dock extra recebe a mesma preparação da principal. A visibilidade dela também é decidida
/// na thread da principal, e só a principal reserva área de trabalho.
pub fn init_extra(window: &WebviewWindow, monitor_id: &str) {
    prepare_window(window);
    apply_layout_extra(window, monitor_id);
    let _ = window.show();
    activate_wayland(window);
    let _ = window.set_visible_on_all_workspaces(true);
}

/// O que faz da janela uma dock, antes de ela aparecer: o tipo e o hover pelo GTK.
fn prepare_window(window: &WebviewWindow) {
    let w = window.clone();
    let label = window.label().to_string();
    let _ = window.run_on_main_thread(move || {
        let Ok(gtk_window) = w.gtk_window() else { return };
        read_zoom();
        if crate::platform::linux::is_native_wayland() {
            layer_shell::init_dock(&gtk_window, position());
        } else {
            gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
        }
        // Hover pelo GTK, independente do WebView: entrar na faixa de 2px da dock escondida
        // nem sempre gera um mouseenter na página. Sair para um filho (o próprio WebView) chega
        // como `Inferior` e não conta.
        gtk_window.add_events(gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK);
        let enter_label = label.clone();
        let enter_window = gtk_window.clone();
        gtk_window.connect_enter_notify_event(move |_, _| {
            set_hover(&enter_label, true);
            if crate::platform::linux::is_native_wayland() {
                // Com o cursor aqui, pedir o foco: sem ele o relógio de frames do webview não
                // roda e rAF/animações (amplificação, molas) ficam congelados.
                layer_shell::focus_window(&enter_window);
            }
            gtk::glib::Propagation::Proceed
        });
        gtk_window.connect_leave_notify_event(move |_, event| {
            if event.detail() != gtk::gdk::NotifyType::Inferior {
                set_hover(&label, false);
            }
            gtk::glib::Propagation::Proceed
        });
        // A região de input depende do tamanho da janela, que o GTK muda depois do pedido: sem
        // isto a faixa que revela a dock escondida ficaria onde a borda estava antes.
        let resized = w.clone();
        gtk_window.connect_configure_event(move |_, _| {
            update_input_region(&resized);
            false
        });
        // Realizada, a janela já tem XID: o layout e a região de input valem antes de ela aparecer,
        // e nenhum clique cai numa janela inteira à mostra.
        gtk_window.realize();
    });
}

/// Posiciona a janela na borda escolhida do monitor da dock e reserva a área de trabalho.
pub fn apply_layout(window: &WebviewWindow) {
    let Some(p) = place_window(window) else { return };
    let reserve = auto_hide() == AUTO_HIDE_NEVER;
    let center = note_center(window, &p);
    gnome_shell::set_reserved(edge_name(), if reserve { layout().reserved.round() as u32 } else { 0 }, center);
    // Com a extensão, quem reserva é o Shell; struts num cliente XWayland nem sempre valem.
    let strut = if reserve && !gnome_shell::available() { Some(x11_edge()) } else { None };
    apply_geometry(window, p, strut);
}

/// Posiciona uma dock extra no monitor dela, sem reservar área de trabalho.
pub fn apply_layout_extra(window: &WebviewWindow, monitor_id: &str) {
    let Some(p) = place_window_on(window, monitor_id) else { return };
    note_center(window, &p);
    apply_geometry(window, p, None);
}

/// Guarda o centro do monitor no espaço das janelas do compositor e devolve o físico.
fn note_center(window: &WebviewWindow, p: &Placement) -> (i32, i32) {
    let monitor = p.monitor;
    let center = ((monitor.left + monitor.right) / 2, (monitor.top + monitor.bottom) / 2);
    let scale = if cursor_is_logical() { p.scale } else { 1.0 };
    CENTERS.lock().unwrap().insert(window.label().to_string(), scaled_down(center, scale));
    center
}

fn scaled_down((x, y): (i32, i32), scale: f64) -> (i32, i32) {
    ((x as f64 / scale).floor() as i32, (y as f64 / scale).floor() as i32)
}

/// O KWin fala em pixels lógicos; o tao, em lógicos vezes a escala inteira do GTK (também na
/// escala fracionária), então dividir por ela volta ao espaço do KWin. No XWayland ampliado, os
/// pixels da janela são os lógicos vezes o zoom.
pub fn cursor_is_logical() -> bool {
    kwin::available() && (crate::platform::linux::is_native_wayland() || ui_zoom() != 1.0)
}

/// Faz a janela assumir a posição e o tamanho calculados e recorta a região que recebe o mouse.
fn apply_geometry(window: &WebviewWindow, p: Placement, strut: Option<x11::Edge>) {
    if crate::platform::linux::is_native_wayland() {
        // No Wayland o tao não emite Resized para layer surface, então o autoresize do webview
        // nunca roda e ele fica com o tamanho inicial errado; forçar os bounds a cada layout.
        let _ = window.as_ref().set_bounds(tauri::Rect {
            position: tauri::Position::Physical(tauri::PhysicalPosition::new(0, 0)),
            size: tauri::Size::Physical(tauri::PhysicalSize::new(p.width, p.height)),
        });
    }
    let band = [p.band.left, p.band.top, p.band.right, p.band.bottom];
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(gtk_window) = w.gtk_window() else { return };
        // Não redimensionável, o GTK trava a janela no tamanho natural do WebView (200px), maior
        // que a dock, e ela sobra para baixo da tela. (O tao reaplica o `resizable: false` da
        // config no primeiro configure, por isso isto roda a cada layout.)
        gtk_window.set_resizable(true);
        let scale = gtk_window.scale_factor().max(1) as u32;
        if crate::platform::linux::is_native_wayland() {
            // Sem decoração: no Wayland a sombra CSD come ~90px da alocação e encolhe o webview.
            gtk_window.set_decorated(false);
            apply_layer(w.label(), &gtk_window, &p, scale as i32);
            return;
        }
        // Redimensionável e sem decoração, o tao transforma os 5px da borda em alças de
        // redimensionar (cursor de resize, arrastar muda o tamanho) — justamente onde fica a faixa
        // que revela a dock escondida. "Decorada" desliga isso, e o Mutter nunca desenha moldura
        // em janelas tipo dock. O KWin desenha (o XWayland do Plasma sem layer-shell): a ele se pede
        // "sem moldura" direto na janela, e o GTK continua se achando decorado.
        gtk_window.set_decorated(true);
        if let Some(gdk_window) = gtk_window.window().filter(|_| crate::platform::linux::is_kde()) {
            gdk_window.set_decorations(gtk::gdk::WMDecoration::empty());
        }
        gtk_window.resize((p.width / scale) as i32, (p.height / scale) as i32);
        // A janela só tem XID depois de realizada, e o pedido direto ao gerenciador de janelas
        // garante a posição mesmo quando o GTK ainda guarda a altura antiga.
        let xid = gtk_window.window().and_then(|g| g.downcast::<gdkx11::X11Window>().ok()).map(|x| x.xid() as u32);
        if let (Some(x11), Some(xid)) = (x11::get(), xid) {
            match strut {
                Some(edge) => x11.set_strut(xid, edge, band),
                None => x11.clear_strut(xid),
            }
            x11.move_resize(xid, p.x, p.y, p.width, p.height);
        }
    });
    update_input_region(window);
}

/// Borda da tela na linguagem dos struts X11.
fn x11_edge() -> x11::Edge {
    match position() {
        TOP => x11::Edge::Top,
        LEFT => x11::Edge::Left,
        RIGHT => x11::Edge::Right,
        _ => x11::Edge::Bottom,
    }
}

/// Recorta a região que recebe o mouse (em pixels lógicos da janela), com a barra medida por ela.
fn update_input_region(window: &WebviewWindow) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Some(gdk_window) = w.gtk_window().ok().and_then(|g| g.window()) else { return };
        let label = w.label();
        // A barra é medida pela página; a região, na janela.
        let zoom = ui_zoom();
        let size = (gdk_window.width() as f64 / zoom, gdk_window.height() as f64 / zoom);
        let visible = visible_for(label);
        let (x0, y0, x1, y1) = if visible {
            let headroom = if is_hovered(label) { layout().hover_headroom } else { 0.0 };
            clickable_area_with(hit_rect_for(label), size, headroom)
        } else {
            reveal_strip(2.0, size)
        };
        let rect = gtk::cairo::RectangleInt::new((x0 * zoom) as i32, (y0 * zoom) as i32, (((x1 - x0) * zoom) as i32).max(1), (((y1 - y0) * zoom) as i32).max(1));
        let region = gtk::cairo::Region::create_rectangle(&rect);
        for pet in [pet_rect_for(label), tour_rect_for(label)].into_iter().flatten().filter(|_| visible) {
            let pet = gtk::cairo::RectangleInt::new((pet.x * zoom) as i32, (pet.y * zoom) as i32, (pet.width * zoom) as i32, (pet.height * zoom) as i32);
            let _ = region.union_rectangle(&pet);
        }
        gdk_window.input_shape_combine_region(&region, 0, 0);
    });
}

/// A região de input de todas as docks, a principal e as extras.
fn update_all_input_regions(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if is_dock_bar(&label) {
            update_input_region(&window);
        }
    }
}

fn fullscreen_for(label: &str) -> bool {
    let center = CENTERS.lock().unwrap().get(label).copied();
    center.is_some_and(crate::windows_list::fullscreen_at)
}

/// Há um app à vista no monitor da dock `label`? (só no Hyprland)
fn occupied_for(label: &str) -> bool {
    let center = CENTERS.lock().unwrap().get(label).copied();
    center.is_some_and(hyprland::occupied_at)
}

fn cover(window: &WebviewWindow, covered: bool) {
    if covered {
        let _ = window.hide();
        set_hover(window.label(), false);
        return;
    }
    let _ = window.show();
    let _ = window.set_visible_on_all_workspaces(true);
    match crate::extra_dock::monitor_id_of(window.label()) {
        Some(monitor_id) => apply_layout_extra(window, &monitor_id),
        None => apply_layout(window),
    }
}

/// Decide quando as docks aparecem ou somem (ocultar automaticamente e tela cheia) e mantém a
/// região de input delas coerente com isso.
fn start_visibility_thread(window: WebviewWindow) {
    std::thread::spawn(move || {
        let per_monitor = hyprland::available();
        let mut hover_until: BTreeMap<String, Instant> = BTreeMap::new();
        // O frontend monta segundos depois da thread subir; cobrir a entrada dele também.
        let mut wake_until = Instant::now();
        let mut was_ready = false;
        let mut covered_extras = BTreeSet::new();
        let mut last = (Vec::new(), BTreeSet::new());
        let mut tick_ms = 100u64;
        // O painel do Plasma pode subir depois do Pier, ou mudar de lugar com ele aberto.
        let seen_panels = || avoids_panels().map(|x| (x.foreign_struts(), kwin::screens()));
        let mut panels = (Instant::now(), seen_panels());
        loop {
            if panels.0.elapsed() >= Duration::from_secs(2) {
                let now = seen_panels();
                if now != panels.1 {
                    apply_layout(&window);
                    crate::extra_dock::apply_all_layouts(window.app_handle());
                }
                panels = (Instant::now(), now);
            }
            // O mouse que chega numa dock escondida não espera o próximo ciclo: até a região de
            // input crescer, um clique passaria direto para o que está atrás dela.
            let hovered = HOVER_ENTERED.wait_timeout(HOVER.lock().unwrap(), Duration::from_millis(tick_ms)).unwrap().0.clone();
            let now = Instant::now();
            for label in &hovered {
                hover_until.insert(label.clone(), now + Duration::from_millis(HOVER_GRACE_MS));
            }
            hover_until.retain(|_, until| now < *until);
            // A dock também fica enquanto o painel que ela abriu estiver aberto.
            let hovering_on = |label: &str| hover_until.contains_key(label) || crate::panels::owns_open_panel(label);
            let hovering = if per_monitor { hovering_on(DOCK_LABEL) } else { !hover_until.is_empty() };
            let app_focused = || if per_monitor { occupied_for(DOCK_LABEL) } else { crate::windows_list::app_has_focus() };
            let base = want_visible_base(hovering, app_focused);
            BASE_VISIBLE.store(base, Ordering::SeqCst);

            let fullscreen = fullscreen_for(DOCK_LABEL);
            if fullscreen != FULLSCREEN_ACTIVE.swap(fullscreen, Ordering::SeqCst) {
                cover(&window, fullscreen);
            }
            set_visible(&window, want_visible(hovering, app_focused));

            let mut visibility = Vec::new();
            for (label, dock) in window.app_handle().webview_windows() {
                if !is_dock_bar(&label) {
                    continue;
                }
                if label != DOCK_LABEL {
                    let fullscreen = fullscreen_for(&label);
                    let changed = if fullscreen { covered_extras.insert(label.clone()) } else { covered_extras.remove(&label) };
                    if changed {
                        cover(&dock, fullscreen);
                    }
                    let base = if per_monitor { want_visible_base(hovering_on(&label), || occupied_for(&label)) } else { base };
                    set_extra_visible(&dock, base && !fullscreen);
                }
                let visible = visible_for(&label);
                visibility.push((label, visible));
            }
            visibility.sort();
            let state = (visibility, hovered.clone());
            if state != last {
                last = state;
                // A animação de entrar/sair é dirigida pelo relógio de frames do webview.
                wake_until = Instant::now() + Duration::from_millis(700);
                update_all_input_regions(window.app_handle());
            }
            // No Wayland nativo a layer surface nunca tem foco de teclado e o relógio de frames
            // do GTK não dispara parado — sem estas batidas, rAF/animações congelam na dock.
            // Mas desenhar antes de a página carregar quebra a superfície do webview: só depois
            // que o frontend respondeu (e cobrindo a animação de entrada dele).
            if super::frontend_ready() && !was_ready {
                was_ready = true;
                wake_until = Instant::now() + Duration::from_millis(700);
            }
            let waking = crate::platform::linux::is_native_wayland() && super::frontend_ready() && (!hovered.is_empty() || Instant::now() < wake_until);
            tick_ms = if waking { 16 } else { 100 };
            if waking {
                for (label, dock) in window.app_handle().webview_windows() {
                    if !is_dock_bar(&label) {
                        continue;
                    }
                    let d = dock.clone();
                    let _ = dock.run_on_main_thread(move || {
                        if let Ok(gw) = d.gtk_window() {
                            gw.queue_draw();
                        }
                    });
                }
            }
        }
    });
}

pub fn set_hover(label: &str, hovering: bool) {
    let mut hovered = HOVER.lock().unwrap();
    if hovering {
        if hovered.insert(label.to_string()) {
            HOVER_ENTERED.notify_all();
        }
    } else {
        hovered.remove(label);
    }
}

fn is_hovered(label: &str) -> bool {
    HOVER.lock().unwrap().contains(label)
}

pub fn hit_rect_changed(app: &AppHandle) {
    update_all_input_regions(app);
}

/// O cursor global, pela extensão do GNOME quando ela sabe (no XWayland o do X11 só se move sobre
/// janelas X11).
pub fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    if let Some((x, y)) = gnome_shell::pointer() {
        return Some((x as f64, y as f64));
    }
    // Sem o primeiro aviso do KWin não há posição: o fallback abaixo diria (0, 0) no Wayland.
    if kwin::available() {
        return kwin::pointer().map(|(x, y)| (x as f64, y as f64));
    }
    if let Some((x, y)) = hyprland::pointer() {
        return Some((x as f64, y as f64));
    }
    app.cursor_position().ok().map(|c| (c.x, c.y))
}

/// Nada fica fora do alcance das janelas na borda de cima no Linux.
pub fn top_inset(_monitor: super::Band) -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_xwayland_dock_stays_off_the_plasma_panel() {
        // Dois 1920x1080 a 125%, painel embaixo só no primeiro.
        let screens = [
            kwin::KwinScreen { geometry: [0.0, 0.0, 1536.0, 864.0], area: [0.0, 0.0, 1536.0, 818.0] },
            kwin::KwinScreen { geometry: [1536.0, 0.0, 1536.0, 864.0], area: [1536.0, 0.0, 1536.0, 864.0] },
        ];
        let inside = |b: super::super::Band| {
            let a = inside_kwin_area(b, b, &screens);
            [a.left, a.top, a.right, a.bottom]
        };
        assert_eq!(inside(super::super::Band::new(0, 0, 1920, 1080)), [0, 0, 1920, 1023]);
        assert_eq!(inside(super::super::Band::new(1920, 0, 3840, 1080)), [1920, 0, 3840, 1080]);
    }

    #[test]
    fn zoom_follows_the_font_dpi() {
        assert_eq!(zoom_for(120 * 1024), 1.25);
        assert_eq!(zoom_for(96 * 1024), 1.0);
        assert_eq!(zoom_for(-1), 1.0);
    }

    #[test]
    fn centers_go_to_logical_pixels() {
        // 2560x1440 a 150%: o GTK anuncia escala 2 e 1707x960 lógicos, à direita de um 1920 a 100%.
        assert_eq!(scaled_down((3840 + 1707, 960), 2.0), (2773, 480));
        assert_eq!(scaled_down((960, 540), 1.0), (960, 540));
    }

    #[test]
    fn hover_belongs_to_each_window() {
        set_hover("dock-extra-test-hover", true);
        assert!(is_hovered("dock-extra-test-hover"));
        assert!(!is_hovered("dock-extra-test-other"));
        set_hover("dock-extra-test-other", true);
        set_hover("dock-extra-test-hover", false);
        assert!(!is_hovered("dock-extra-test-hover"));
        assert!(is_hovered("dock-extra-test-other"));
        set_hover("dock-extra-test-other", false);
        assert!(!is_hovered("dock-extra-test-other"));
    }
}
