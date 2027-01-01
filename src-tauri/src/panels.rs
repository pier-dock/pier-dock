//! Janelas auxiliares: painéis dos widgets (ancorados acima da dock) e a janela de configurações.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::dock_window::{cursor, cursor_is_logical, dock_position, is_dock_bar, position, reserved_rect, Band, DOCK_LABEL, LEFT, RIGHT, TOP};
use crate::util::ErrStr;

pub const SETTINGS_LABEL: &str = "settings";
pub const WHATS_NEW_LABEL: &str = "whats-new";

/// Margem transparente da janela em volta do painel, igual a `--panel-inset` no CSS.
const PANEL_INSET: f64 = 18.0;

/// Raio dos cantos do painel, igual ao `--radius-window` dos popovers no CSS.
fn panel_radius() -> f64 {
    #[cfg(target_os = "macos")]
    if crate::backdrop::liquid() {
        return 26.0;
    }
    18.0
}

/// Cada painel ganha um label novo porque fechar uma janela é assíncrono e reutilizar o label logo
/// em seguida falharia.
struct OpenPanel {
    label: String,
    kind: String,
    /// A dock cujas coordenadas o `anchor` do painel usa.
    owner: String,
}

static OPEN_PANEL: Mutex<Option<OpenPanel>> = Mutex::new(None);
static PANEL_COUNTER: AtomicU32 = AtomicU32::new(0);
/// Quando o lançador fechou por ter perdido o foco.
static LAUNCHER_BLURRED: Mutex<Option<Instant>> = Mutex::new(None);
/// No X11 o grab da tecla tira o foco antes de o aperto chegar: um atalho logo depois de o
/// lançador fechar assim é o pedido de fechar, e não de abrir outro.
const BLUR_GRACE: Duration = Duration::from_millis(400);

/// O frontend decide o que renderizar por esta variável global, injetada antes da página carregar.
fn view_script(view: &str, kind: &str, anchor: Option<(f64, f64)>) -> String {
    let mut info = serde_json::json!({ "view": view, "kind": kind });
    if let Some((x, y)) = anchor {
        info["anchor"] = serde_json::json!({ "x": x, "y": y });
    }
    format!("window.__PIER_VIEW__ = {};", info)
}

/// Avisa a dock qual painel está aberto (`None`: nenhum), para o Clawd parar enquanto o das sessões
/// estiver aberto.
fn notify(app: &AppHandle, owner: &str, kind: Option<&str>) {
    let _ = app.emit_to(owner, "panel-changed", kind);
}

pub fn panel_open() -> bool {
    OPEN_PANEL.lock().unwrap().is_some()
}

/// A dock `label` abriu o painel que está aberto?
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn owns_open_panel(label: &str) -> bool {
    OPEN_PANEL.lock().unwrap().as_ref().is_some_and(|panel| panel.owner == label)
}

fn take_open_panel(app: &AppHandle) -> Option<OpenPanel> {
    let panel = OPEN_PANEL.lock().unwrap().take()?;
    if let Some(window) = app.get_webview_window(&panel.label) {
        let _ = window.destroy();
    }
    notify(app, &panel.owner, None);
    Some(panel)
}

pub fn close_open_panel(app: &AppHandle) {
    take_open_panel(app);
}

/// Um painel de grupo abre outros painéis com o `anchor` da dock que o abriu, então herda o dono.
fn owner_label(caller: &str, open_owner: Option<&str>) -> String {
    if is_dock_bar(caller) {
        caller.to_string()
    } else {
        open_owner.unwrap_or(DOCK_LABEL).to_string()
    }
}

/// A dock em cujas coordenadas a janela `caller` informa um `anchor`.
pub fn owner_dock(app: &AppHandle, caller: &WebviewWindow) -> Option<WebviewWindow> {
    let open = OPEN_PANEL.lock().unwrap();
    let owner = owner_label(caller.label(), open.as_ref().map(|panel| panel.owner.as_str()));
    drop(open);
    app.get_webview_window(&owner)
}

/// Hyprland: o painel e as docks ficam com o foco até um clique fora deles, que fecha o painel.
/// Sem o grab o foco segue o mouse, e o painel fecharia no caminho até ele.
#[cfg(target_os = "linux")]
fn grab_focus(panel: &WebviewWindow) {
    use crate::platform::linux::{focus_grab, hyprland};
    use gtk::prelude::WidgetExt;
    if !hyprland::available() {
        return;
    }
    let app = panel.app_handle();
    let docks = app.webview_windows().into_iter().filter(|(label, _)| is_dock_bar(label)).map(|(_, dock)| dock);
    let windows: Vec<_> = std::iter::once(panel.clone()).chain(docks).filter_map(|w| w.gtk_window().ok()?.window()).collect();
    let handle = panel.clone();
    focus_grab::grab(panel.label(), &windows, move || close_panel_window(&handle));
}

/// X11: o Pier não vê o aperto que abre o lançador (o grab é do plugin), e a prevenção de roubo
/// de foco deixa a janela nova sem o teclado. O pedido como "pager" passa por ela. Chamado antes
/// do `show`: o id da janela só existe depois de mapeada.
#[cfg(target_os = "linux")]
fn activate_x11(panel: &WebviewWindow) {
    use gtk::glib::object::Cast;
    use gtk::prelude::{WidgetExt, WidgetExtManual};
    let window = panel.clone();
    let _ = panel.run_on_main_thread(move || {
        let Ok(gtk_window) = window.gtk_window() else { return };
        gtk_window.connect_map_event(|gtk_window, _| {
            let xid = gtk_window.window().and_then(|w| w.downcast::<gdkx11::X11Window>().ok()).map(|w| w.xid() as u32);
            if let (Some(xid), Some(x11)) = (xid, crate::platform::linux::x11::get()) {
                // O gerenciador ainda pode não conhecer a janela: insiste um pouco.
                // Sem `thread::spawn`: ele entra em pânico, e num callback do GTK isso aborta o Pier.
                let _ = std::thread::Builder::new().spawn(move || {
                    for _ in 0..10 {
                        x11.activate(xid);
                        std::thread::sleep(Duration::from_millis(50));
                        if x11.active_window() == Some(xid) {
                            break;
                        }
                    }
                });
            }
            gtk::glib::Propagation::Proceed
        });
    });
}

/// O `show` só entra na fila do tao: até a janela aparecer de fato, a extensão do GNOME não a
/// acharia, e o painel ficaria transparente, sem o vidro atrás.
#[cfg(target_os = "linux")]
fn refresh_backdrop_when_shown(panel: &WebviewWindow) {
    use gtk::prelude::WidgetExtManual;
    let window = panel.clone();
    let _ = panel.run_on_main_thread(move || {
        let Ok(gtk_window) = window.gtk_window() else { return };
        gtk_window.connect_map_event(move |_, _| {
            crate::backdrop::refresh(&window);
            gtk::glib::Propagation::Proceed
        });
    });
}

/// Fecha este painel, se ele ainda for o aberto, e avisa a dock dele.
fn close_panel_window(window: &WebviewWindow) {
    let closed = {
        let mut open = OPEN_PANEL.lock().unwrap();
        let closed = open.take_if(|panel| panel.label == window.label());
        // Ainda com a trava, para o atalho não passar no meio.
        if closed.as_ref().is_some_and(|panel| panel.kind == "launcher") {
            *LAUNCHER_BLURRED.lock().unwrap() = Some(Instant::now());
        }
        closed
    };
    if let Some(panel) = closed {
        notify(window.app_handle(), &panel.owner, None);
    }
    let _ = window.destroy();
}

/// Abre o painel de um widget ao lado dele; clicar de novo no mesmo widget fecha. `anchor_x` e
/// `anchor_y` são o centro do widget em pixels lógicos da janela da dock.
#[tauri::command]
pub async fn open_panel(app: AppHandle, window: WebviewWindow, kind: String, anchor_x: f64, anchor_y: f64, width: f64, height: f64) -> Result<(), String> {
    let dock = owner_dock(&app, &window).ok_or(crate::i18n::tr("dock não encontrada", "dock not found", "dock bulunamadı"))?;
    let owner = dock.label().to_string();
    if take_open_panel(&app).is_some_and(|panel| panel.kind == kind && panel.owner == owner) {
        return Ok(());
    }
    let reserved = reserved_rect(&dock).ok_or(crate::i18n::tr("monitor não encontrado", "monitor not found", "monitör bulunamadı"))?;
    let dock_pos = dock_position(&dock).ok_or(crate::i18n::tr("posição da dock indisponível", "dock position unavailable", "dock konumu alınamıyor"))?;

    let scale = reserved.scale;
    let monitor = reserved.monitor;
    let margin = 10.0 * scale;
    let (w, h) = (width * scale, height * scale);
    // O painel abre para dentro da tela, encostado na faixa reservada e centrado no widget.
    let anchor = (
        dock_pos.0 as f64 + anchor_x * scale,
        dock_pos.1 as f64 + anchor_y * scale,
    );
    let centered_x = clamp(anchor.0 - w / 2.0, monitor.left as f64 + margin, monitor.right as f64 - w - margin);
    let centered_y = clamp(anchor.1 - h / 2.0, monitor.top as f64 + margin, monitor.bottom as f64 - h - margin);
    let (x, y) = match position() {
        TOP => (centered_x, reserved.band.bottom as f64),
        LEFT => (reserved.band.right as f64, centered_y),
        RIGHT => (reserved.band.left as f64 - w, centered_y),
        // Acima da barra: a margem transparente em volta do painel (sombra) já serve de espaço
        // entre ele e a dock.
        _ => (centered_x, reserved.band.top as f64 - h),
    };

    // Sem ocultar, a zona exclusiva da dock já afasta o painel; ocultando, a folga é a faixa dela.
    #[cfg(target_os = "linux")]
    let beside = crate::platform::linux::is_kde().then(|| {
        let band = reserved.band;
        let thickness = if matches!(position(), TOP | crate::dock_window::BOTTOM) { band.height() } else { band.width() };
        (position(), if crate::dock_window::reserves_space() { 0 } else { thickness })
    });
    let place = Placement {
        x,
        y,
        width,
        height,
        scale,
        anchor: Some((anchor_x, anchor_y)),
        #[cfg(target_os = "linux")]
        monitor,
        #[cfg(target_os = "linux")]
        beside,
    };
    build_panel(&app, kind, owner, place)
}

/// Onde o painel abre: `x`, `y` e `monitor` em pixels físicos de tela, o tamanho em lógicos.
struct Placement {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
    /// `None`: centrado, sem widget que o abriu.
    anchor: Option<(f64, f64)>,
    #[cfg(target_os = "linux")]
    monitor: Band,
    /// Ver `layer_shell::init_panel`.
    #[cfg(target_os = "linux")]
    beside: Option<(u8, i32)>,
}

/// Tamanho do painel do lançador, igual a `PANEL_SIZES.launcher` em `sizes.ts`.
const LAUNCHER_SIZE: (f64, f64) = (720.0, 500.0);

fn just_blurred(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.duration_since(at) < BLUR_GRACE)
}

/// O monitor do cursor; sem saber onde ele está, `fallback`. `logical`: o cursor vem em pixels
/// lógicos (macOS e KWin), e cada monitor é comparado na própria escala.
fn monitor_under(monitors: &[(Band, f64)], cursor: Option<(f64, f64)>, logical: bool, fallback: Option<(Band, f64)>) -> Option<(Band, f64)> {
    let under = cursor.and_then(|(x, y)| {
        monitors.iter().copied().find(|&(m, scale)| {
            let scale = if logical { scale } else { 1.0 };
            x >= m.left as f64 / scale && x < m.right as f64 / scale && y >= m.top as f64 / scale && y < m.bottom as f64 / scale
        })
    });
    under.or(fallback).or_else(|| monitors.first().copied())
}

/// O canto de um painel `width`×`height` (lógicos) no meio do monitor, em pixels físicos. Maior que o
/// monitor, fica encostado no começo dele.
fn centered(monitor: Band, scale: f64, width: f64, height: f64) -> (f64, f64) {
    let (w, h) = (width * scale, height * scale);
    let x = monitor.left as f64 + ((monitor.right - monitor.left) as f64 - w) / 2.0;
    let y = monitor.top as f64 + ((monitor.bottom - monitor.top) as f64 - h) / 2.0;
    (x.max(monitor.left as f64).round(), y.max(monitor.top as f64).round())
}

/// O atalho global do lançador: abre no meio do monitor em uso, ou fecha o que estiver aberto. Não
/// depende da dock, que pode estar escondida e continua como está.
pub fn toggle_launcher(app: &AppHandle) -> Result<(), String> {
    if take_open_panel(app).is_some_and(|panel| panel.kind == "launcher") {
        return Ok(());
    }
    if just_blurred(LAUNCHER_BLURRED.lock().unwrap().take(), Instant::now()) {
        return Ok(());
    }
    let monitors: Vec<(Band, f64)> = app
        .available_monitors()
        .err_str()?
        .iter()
        .map(|m| {
            let (pos, size) = (m.position(), m.size());
            (Band::new(pos.x, pos.y, pos.x + size.width as i32, pos.y + size.height as i32), m.scale_factor() * crate::dock_window::ui_zoom())
        })
        .collect();
    let dock = app.get_webview_window(DOCK_LABEL).and_then(|dock| reserved_rect(&dock)).map(|r| (r.monitor, r.scale));
    let (monitor, scale) = monitor_under(&monitors, cursor(app), cursor_is_logical(), dock).ok_or("no monitor")?;
    let (width, height) = (LAUNCHER_SIZE.0 + 2.0 * PANEL_INSET, LAUNCHER_SIZE.1 + 2.0 * PANEL_INSET);
    let (x, y) = centered(monitor, scale, width, height);
    // Sem dono: nenhuma dock fica à mostra por causa dele.
    let place = Placement {
        x,
        y,
        width,
        height,
        scale,
        anchor: None,
        #[cfg(target_os = "linux")]
        monitor,
        // No meio do monitor, não ao lado da dock.
        #[cfg(target_os = "linux")]
        beside: None,
    };
    build_panel(app, "launcher".into(), String::new(), place)
}

fn build_panel(app: &AppHandle, kind: String, owner: String, place: Placement) -> Result<(), String> {
    let Placement { x, y, width, height, scale, anchor, .. } = place;
    // O Tauri converte pela escala do monitor, que não conta o zoom da página.
    let zoom = crate::dock_window::ui_zoom();
    let label = format!("panel-{}", PANEL_COUNTER.fetch_add(1, Ordering::SeqCst));
    // A extensão do GNOME identifica a janela pelo título para posicionar o vidro atrás dela;
    // painéis são skipTaskbar, então o sufixo não aparece para o usuário.
    let title = if cfg!(target_os = "linux") { format!("Pier Panel {label}") } else { "Pier Panel".to_string() };
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .initialization_script(view_script("panel", &kind, anchor))
        .title(title)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(width * zoom, height * zoom)
        .position(x * zoom / scale, y * zoom / scale)
        .focused(true);
    // No Linux a janela aparece preta até o WebKitGTK desenhar a primeira vez: só mostra depois
    // que a página carregou.
    #[cfg(target_os = "linux")]
    let by_shortcut = anchor.is_none();
    #[cfg(target_os = "linux")]
    let builder = builder.visible(false).on_page_load(move |window, payload| {
        if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
            if by_shortcut && !crate::platform::linux::is_native_wayland() {
                activate_x11(&window);
            }
            refresh_backdrop_when_shown(&window);
            let _ = window.show();
            let _ = window.set_focus();
            if crate::platform::linux::is_native_wayland() {
                let w = window.clone();
                let _ = window.run_on_main_thread(move || {
                    if let Ok(gw) = w.gtk_window() {
                        crate::platform::linux::layer_shell::focus_window(&gw);
                    }
                });
            }
        }
    });
    #[cfg(target_os = "macos")]
    let builder = builder.accept_first_mouse(true);
    let window = builder.build().err_str()?;
    #[cfg(target_os = "linux")]
    if crate::platform::linux::is_native_wayland() {
        use gtk::prelude::WidgetExtManual;
        let (w, h) = (width * scale, height * scale);
        let _ = window.as_ref().set_bounds(tauri::Rect {
            position: tauri::Position::Physical(tauri::PhysicalPosition::new(0, 0)),
            size: tauri::Size::Physical(tauri::PhysicalSize::new(w.round().max(1.0) as u32, h.round().max(1.0) as u32)),
        });
        let win = window.clone();
        let Placement { monitor, beside, .. } = place;
        let (px, py, pw, ph) = (x.round() as i32, y.round() as i32, width.round().max(1.0) as i32, height.round().max(1.0) as i32);
        let _ = window.run_on_main_thread(move || {
            if let Ok(gw) = win.gtk_window() {
                crate::platform::linux::layer_shell::init_panel(&gw, px, py, pw, ph, &monitor, scale, beside);
                // Antes de mapeada a janela não tem superfície, e o grab valeria só para as docks.
                gw.connect_map_event(move |_, _| {
                    grab_focus(&win);
                    gtk::glib::Propagation::Proceed
                });
            }
        });
    }
    #[cfg(target_os = "macos")]
    {
        crate::platform::macos::pointer::forward(&window);
        // Sem um valor explícito, o AppKit decide o clique pelo alfa do que a janela transparente
        // desenhou; depois de um tempo parado o clique no painel passava para o app de trás.
        let _ = window.set_ignore_cursor_events(false);
    }
    let rect = crate::backdrop::Rect { x: PANEL_INSET, y: PANEL_INSET, width: width - 2.0 * PANEL_INSET, height: height - 2.0 * PANEL_INSET };
    crate::backdrop::set_frame(&window, rect, panel_radius());

    // Fecha ao perder o foco, mas só depois de ter tido foco: no X11 a janela recém-criada recebe
    // um "sem foco" antes de ser focada, o que a fechava na hora.
    let handle = window.clone();
    let was_focused = AtomicBool::new(false);
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            crate::backdrop::forget(handle.label());
            #[cfg(target_os = "linux")]
            crate::platform::linux::focus_grab::release(handle.label());
        }
        if let WindowEvent::Focused(focused) = event {
            if *focused {
                was_focused.store(true, Ordering::SeqCst);
                return;
            }
            if !was_focused.load(Ordering::SeqCst) {
                return;
            }
            #[cfg(target_os = "linux")]
            if crate::platform::linux::focus_grab::holds(handle.label()) {
                return;
            }
            close_panel_window(&handle);
        }
    });
    // Aberto por um atalho, sem clique, o sistema pode não dar o foco sozinho (no Linux a janela
    // ainda está escondida e o `on_page_load` cuida disso).
    #[cfg(not(target_os = "linux"))]
    if anchor.is_none() {
        let _ = window.set_focus();
    }
    notify(app, &owner, Some(&kind));
    *OPEN_PANEL.lock().unwrap() = Some(OpenPanel { label, kind, owner });
    Ok(())
}

/// Prende `value` entre `min` e `max`. Uma janela maior que o intervalo fica no começo dele, em
/// vez de estourar o `clamp` do `f64`.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.clamp(min, max.max(min))
}

/// Fecha o painel aberto se o clique (em pixels físicos de tela) caiu fora dele. No Windows o
/// painel quase nunca ganha foco: o clique na dock vai para o processo do WebView2, então o
/// Windows recusa trazer a janela nova para a frente e o `Focused(false)` nunca chega.
#[cfg(windows)]
pub fn close_if_outside(app: &AppHandle, x: i32, y: i32) {
    let Some(label) = OPEN_PANEL.lock().unwrap().as_ref().map(|panel| panel.label.clone()) else { return };
    let Some(window) = app.get_webview_window(&label) else { return };
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else { return };
    let inside = x >= pos.x && x < pos.x + size.width as i32 && y >= pos.y && y < pos.y + size.height as i32;
    if !inside {
        close_open_panel(app);
    }
}

/// O painel não costuma receber o teclado (no macOS o app nunca fica ativo, no Windows o clique
/// vai para o processo do WebView2). Chamado antes de digitar, como na senha do Wi-Fi: o
/// `set_focus` do tao ativa o app no macOS e força o primeiro plano no Windows.
#[tauri::command]
pub fn focus_panel(window: WebviewWindow) {
    let _ = window.set_focus();
}

#[tauri::command]
pub fn close_panel(app: AppHandle) {
    close_open_panel(&app);
}

pub fn open_settings_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    open_settings_tab(app, "")
}

/// `tab` vazio: a aba inicial. Com a janela já aberta, a aba é trocada por evento.
fn open_settings_tab(app: &AppHandle, tab: &str) -> tauri::Result<WebviewWindow> {
    let title = crate::i18n::settings_title(crate::i18n::current(app));
    let existed = app.get_webview_window(SETTINGS_LABEL).is_some();
    let window = app_window(app, SETTINGS_LABEL, tab, title, (1280.0, 800.0), (980.0, 600.0))?;
    if existed && !tab.is_empty() {
        let _ = app.emit_to(SETTINGS_LABEL, "settings-tab", tab);
    }
    Ok(window)
}

/// Novidades das versões depois de `since` (vazio: só a atual), lidas do changelog pelo frontend.
pub fn open_whats_new_window(app: &AppHandle, since: &str) -> tauri::Result<WebviewWindow> {
    let title = crate::i18n::current(app).t("Novidades do Pier", "What's new in Pier", "Pier'deki yenilikler");
    let window = app_window(app, WHATS_NEW_LABEL, since, title, (600.0, 680.0), (480.0, 480.0))?;
    // Aberta no boot, sem interação do usuário, o sistema não traz a janela para a frente (o app
    // não está ativo no macOS, o Windows bloqueia o primeiro plano). Fica por cima até a primeira
    // mudança de foco e depois volta a ser uma janela comum.
    let _ = window.set_always_on_top(true);
    let handle = window.clone();
    let released = AtomicBool::new(false);
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(_) = event {
            if !released.swap(true, Ordering::SeqCst) {
                let _ = handle.set_always_on_top(false);
            }
        }
    });
    let _ = window.set_focus();
    Ok(window)
}

/// Janelas normais do app (configurações e novidades), com o material do sistema; o label também é
/// a view que o frontend renderiza. Se já estiver aberta, só traz para a frente.
fn app_window(app: &AppHandle, label: &str, kind: &str, title: &str, size: (f64, f64), min_size: (f64, f64)) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(label) {
        #[cfg(target_os = "macos")]
        set_regular_policy(app, true);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(window);
    }
    let zoom = crate::dock_window::ui_zoom();
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .initialization_script(view_script(label, kind, None))
        .title(title)
        .inner_size(size.0 * zoom, size.1 * zoom)
        .min_inner_size(min_size.0 * zoom, min_size.1 * zoom)
        .theme(Some(tauri::Theme::Dark))
        // Numa tela menor que a janela, ela abre do tamanho da área útil.
        .prevent_overflow()
        .center()
        .focused(true);
    // O cabeçalho da página faz as vezes da barra de título, com os semáforos por cima.
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    // O material da janela inteira vem do sistema; no Linux não há, e a página pinta o sólido.
    #[cfg(not(any(target_os = "linux", windows)))]
    let builder = builder.transparent(true).effects(settings_effects());
    #[cfg(windows)]
    let builder = builder.transparent(true);
    let window = builder.build()?;
    #[cfg(windows)]
    apply_mica(&window);
    #[cfg(target_os = "macos")]
    set_regular_policy(app, true);
    // Os eventos do sistema ignoram o próprio processo, então a lista de janelas é avisada daqui.
    #[cfg(target_os = "macos")]
    let (handle, closing) = (app.clone(), label.to_owned());
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(_) | WindowEvent::Resized(_) | WindowEvent::Destroyed => {
            if matches!(event, WindowEvent::Destroyed) {
                #[cfg(target_os = "macos")]
                set_regular_policy(&handle, handle.webview_windows().keys().any(|l| *l != closing && (l == SETTINGS_LABEL || l == WHATS_NEW_LABEL)));
            }
            crate::windows_list::mark_dirty();
        }
        _ => {}
    });
    crate::windows_list::mark_dirty();
    Ok(window)
}

#[cfg(target_os = "macos")]
static REGULAR_WINDOW_OPEN: AtomicBool = AtomicBool::new(false);

/// Há uma janela comum do Pier aberta (configurações ou novidades)?
#[cfg(target_os = "macos")]
pub fn regular_window_open() -> bool {
    REGULAR_WINDOW_OPEN.load(Ordering::SeqCst)
}

/// No macOS o Pier é um app de segundo plano (sem ícone no Dock); enquanto há uma janela comum
/// aberta ele vira um app regular, para aparecer na dock e poder ser trazido de volta.
#[cfg(target_os = "macos")]
fn set_regular_policy(app: &AppHandle, regular: bool) {
    REGULAR_WINDOW_OPEN.store(regular, Ordering::SeqCst);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let policy = if regular { tauri::ActivationPolicy::Regular } else { tauri::ActivationPolicy::Accessory };
        let _ = handle.set_activation_policy(policy);
        if regular {
            set_dock_icon();
        }
    });
}

/// Fora de um bundle `.app` (em `tauri dev`) o macOS mostra o ícone genérico de executável.
#[cfg(target_os = "macos")]
fn set_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else { return };
    let data = NSData::with_bytes(include_bytes!("../icons/128x128@2x.png"));
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}

/// O Mica falha sem aviso no `.effects()` do Tauri; aplicado direto, dá para saber e cair no
/// material sólido (`mica_applied`) em vez de deixar a janela transparente sem nada atrás.
#[cfg(windows)]
static MICA_FAILED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn apply_mica(window: &WebviewWindow) {
    let result = if crate::backdrop::active() { window_vibrancy::apply_mica(window, Some(true)) } else { window_vibrancy::clear_mica(window) };
    if let Err(error) = &result {
        log::warn!("Mica indisponível na janela {}: {error}", window.label());
    }
    MICA_FAILED.store(result.is_err() && crate::backdrop::active(), Ordering::SeqCst);
}

#[cfg(windows)]
pub fn mica_applied() -> bool {
    !MICA_FAILED.load(Ordering::SeqCst)
}

/// Vibrancy escura no macOS; sem efeito com os efeitos reduzidos. No Windows o Mica é aplicado por
/// `apply_mica`.
#[cfg(not(any(target_os = "linux", windows)))]
fn settings_effects() -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::{Effect, EffectState, EffectsBuilder};
    if !crate::backdrop::active() {
        return EffectsBuilder::new().build();
    }
    EffectsBuilder::new().effect(Effect::HudWindow).state(EffectState::Active).build()
}

/// Troca o material das janelas de configurações e de novidades abertas (a dock e os painéis são
/// do `backdrop`).
pub fn apply_settings_material(app: &AppHandle) {
    #[cfg(not(target_os = "linux"))]
    for window in [SETTINGS_LABEL, WHATS_NEW_LABEL].into_iter().filter_map(|label| app.get_webview_window(label)) {
        #[cfg(windows)]
        apply_mica(&window);
        #[cfg(not(windows))]
        let _ = window.set_effects(settings_effects());
    }
    #[cfg(target_os = "linux")]
    let _ = app;
}

#[tauri::command]
pub async fn open_settings(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    open_settings_tab(&app, tab.as_deref().unwrap_or("")).map(|_| ()).err_str()
}

#[tauri::command]
pub async fn open_whats_new(app: AppHandle) -> Result<(), String> {
    open_whats_new_window(&app, "").map(|_| ()).err_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_goes_to_the_cursors_monitor_or_the_docks() {
        // Um monitor à esquerda (coordenadas negativas) a 1x e o principal a 2x.
        let left = (Band::new(-1920, 0, 0, 1080), 1.0);
        let main = (Band::new(0, 0, 3840, 2160), 2.0);
        let monitors = [left, main];
        let under = |cursor, logical, dock| monitor_under(&monitors, cursor, logical, dock);
        assert_eq!(under(Some((-10.0, 500.0)), false, Some(main)), Some(left));
        assert_eq!(under(Some((3000.0, 1500.0)), false, Some(left)), Some(main));
        // Lógicos: o monitor a 2x vai só até 1920×1080.
        assert_eq!(under(Some((1900.0, 1000.0)), true, Some(left)), Some(main));
        assert_eq!(under(Some((3000.0, 1500.0)), true, Some(left)), Some(left));
        assert_eq!(under(None, false, Some(main)), Some(main));
        assert_eq!(under(None, false, None), Some(left));
        assert_eq!(monitor_under(&[], None, false, None), None);
    }

    #[test]
    fn a_press_right_after_the_focus_loss_does_not_reopen_the_launcher() {
        let at = Instant::now();
        assert!(just_blurred(Some(at), at + Duration::from_millis(20)));
        assert!(!just_blurred(Some(at), at + BLUR_GRACE));
        assert!(!just_blurred(None, at));
    }

    #[test]
    fn centers_in_physical_pixels_of_the_monitors_scale() {
        assert_eq!(centered(Band::new(-1920, 0, 0, 1080), 1.0, 756.0, 536.0), (-1338.0, 272.0));
        assert_eq!(centered(Band::new(0, -2160, 3840, 0), 2.0, 756.0, 536.0), (1164.0, -1616.0));
        assert_eq!(centered(Band::new(100, 200, 1124, 968), 1.5, 756.0, 536.0), (100.0, 200.0));
    }

    #[test]
    fn a_dock_owns_the_panels_it_opens() {
        assert_eq!(owner_label(DOCK_LABEL, None), DOCK_LABEL);
        assert_eq!(owner_label("dock-extra-0", None), "dock-extra-0");
        assert_eq!(owner_label("dock-extra-0", Some(DOCK_LABEL)), "dock-extra-0");
    }

    #[test]
    fn a_group_panel_passes_on_the_dock_that_opened_it() {
        assert_eq!(owner_label("panel-3", Some("dock-extra-0")), "dock-extra-0");
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn only_the_dock_that_opened_the_panel_owns_it() {
        *OPEN_PANEL.lock().unwrap() = Some(OpenPanel { label: "panel-test".into(), kind: "calendar".into(), owner: "dock-extra-0".into() });
        assert!(owns_open_panel("dock-extra-0"));
        assert!(!owns_open_panel(DOCK_LABEL));
        *OPEN_PANEL.lock().unwrap() = None;
        assert!(!owns_open_panel("dock-extra-0"));
    }

    #[test]
    fn without_an_owner_panels_belong_to_the_main_dock() {
        assert_eq!(owner_label("panel-3", None), DOCK_LABEL);
        assert_eq!(owner_label(SETTINGS_LABEL, None), DOCK_LABEL);
    }
}
