//! Janelas no Linux: pela extensão do GNOME Shell (Wayland ou X11) ou, em sessões X11 de outras
//! DEs, por EWMH.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;

use tauri::AppHandle;

use super::{mark_dirty, WindowInfo, WindowsSnapshot};
use crate::dock_window::Band;
use crate::shortcuts::{self, accel::Accel};
use crate::platform::linux::{dbus, desktop_entry, foreign_toplevel, gnome_shell, hyprland, is_native_wayland, is_x11_session, kwin, x11};

pub use crate::platform::linux::kwin::place_update as kwin_place_update;

/// Última janela de outro processo que esteve em foco.
static LAST_FOREGROUND: AtomicI64 = AtomicI64::new(0);
/// Um app (não o desktop, a visão geral ou a própria dock) está em foco.
static APP_FOCUSED: AtomicBool = AtomicBool::new(false);

enum Fullscreen {
    Monitors(Vec<Band>),
    Everywhere(bool),
    Stack(Vec<(Band, bool)>),
}

impl Fullscreen {
    fn at(&self, (x, y): (i32, i32)) -> bool {
        let contains = |b: &Band| x >= b.left && x < b.right && y >= b.top && y < b.bottom;
        match self {
            Self::Monitors(monitors) => monitors.iter().any(contains),
            Self::Everywhere(fullscreen) => *fullscreen,
            Self::Stack(windows) => windows.iter().find(|(b, _)| contains(b)).is_some_and(|&(_, fullscreen)| fullscreen),
        }
    }
}

static FULLSCREEN: Mutex<Fullscreen> = Mutex::new(Fullscreen::Everywhere(false));

fn note_fullscreen(state: Fullscreen) {
    *FULLSCREEN.lock().unwrap() = state;
}

pub fn fullscreen_at(point: (i32, i32)) -> bool {
    if hyprland::available() {
        return hyprland::fullscreen_at(point);
    }
    FULLSCREEN.lock().unwrap().at(point)
}

pub fn start(_app: AppHandle) {
    gnome_shell::watch(
        || {
            mark_dirty();
            shortcuts::reapply();
        },
        mark_dirty,
        |index| shortcuts::press(Accel::position(index as usize + 1)),
        shortcuts::press_action,
    );
    if is_x11_session() {
        x11::watch(mark_dirty);
    } else if kwin::available() {
        // O script do KWin ainda registra os `Ctrl+Alt+N` por conta própria.
        kwin::start(mark_dirty, |index| shortcuts::press(Accel::position(index + 1)));
    } else if hyprland::available() {
        hyprland::start(
            mark_dirty,
            shortcuts::press,
            shortcuts::reapply,
        );
    } else if is_native_wayland() {
        foreign_toplevel::start(mark_dirty);
    }
}

fn x11_session() -> Option<&'static x11::X11> {
    x11::get().filter(|_| is_x11_session())
}

fn exe_of(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    std::fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn resolve_aumid(primary: &str, secondary: &str) -> Option<String> {
    for candidate in [primary, secondary] {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(entry) = desktop_entry::by_id(trimmed).or_else(|| desktop_entry::by_wm_class(trimmed)) {
            return Some(entry.id);
        }
    }
    (!primary.is_empty()).then(|| primary.to_string())
}

fn note_focus(id: i64, pid: u32, is_app: bool) {
    let own = pid != 0 && pid == std::process::id();
    if !own {
        LAST_FOREGROUND.store(id, Ordering::SeqCst);
    }
    APP_FOCUSED.store(is_app && !own, Ordering::SeqCst);
}

pub fn snapshot() -> WindowsSnapshot {
    let own = std::process::id() as i32;
    let windows = if let Some(snap) = gnome_shell::list_windows() {
        match snap.focus {
            Some(f) => note_focus(f.id as i64, f.pid as u32, !snap.overview),
            None => APP_FOCUSED.store(false, Ordering::SeqCst),
        }
        note_fullscreen(match &snap.fullscreen_monitors {
            Some(m) => Fullscreen::Monitors(m.iter().map(|r| Band::new(r.x, r.y, r.x + r.width, r.y + r.height)).collect()),
            None => Fullscreen::Everywhere(!snap.overview && snap.focus.is_some_and(|f| f.fullscreen)),
        });
        snap.windows
            .into_iter()
            .filter(|w| w.pid != own)
            .map(|w| WindowInfo {
                id: w.id as i64,
                exe: exe_of(w.pid as u32),
                aumid: w.app_id.or_else(|| w.wm_class.as_deref().and_then(desktop_entry::by_wm_class).map(|e| e.id)),
                title: w.title,
                minimized: w.minimized,
                pid: w.pid as u32,
                badge: 0,
            })
            .collect()
    } else if let Some(snap) = kwin::list_windows() {
        if let Some(active_id) = snap.active_id {
            LAST_FOREGROUND.store(active_id, Ordering::SeqCst);
        }
        APP_FOCUSED.store(snap.app_focused, Ordering::SeqCst);
        note_fullscreen(Fullscreen::Stack(
            snap.windows
                .iter()
                .filter(|w| !w.minimized && w.width > 0 && w.height > 0)
                .map(|w| (Band::new(w.x, w.y, w.x + w.width, w.y + w.height), w.fullscreen))
                .collect(),
        ));
        snap.windows
            .into_iter()
            .filter(|w| w.pid as i32 != own)
            .map(|w| WindowInfo {
                id: w.id,
                exe: exe_of(w.pid),
                aumid: resolve_aumid(&w.desktop_file, &w.resource_class),
                title: w.title,
                minimized: w.minimized,
                pid: w.pid,
                badge: 0,
            })
            .collect()
    } else if let Some(state) = hyprland::state() {
        match state.active.and_then(|id| state.windows.iter().find(|w| w.id == id)) {
            Some(active) => note_focus(active.id, active.pid, true),
            None => APP_FOCUSED.store(false, Ordering::SeqCst),
        }
        state
            .windows
            .into_iter()
            .filter(|w| w.pid != own as u32)
            .map(|w| WindowInfo {
                id: w.id,
                exe: exe_of(w.pid),
                aumid: resolve_aumid(&w.class, &w.initial_class),
                title: w.title,
                minimized: w.minimized,
                pid: w.pid,
                badge: 0,
            })
            .collect()
    } else if let Some(list) = foreign_toplevel::list_windows() {
        if let Some(active) = list.iter().find(|w| w.activated) {
            LAST_FOREGROUND.store(active.id, Ordering::SeqCst);
            APP_FOCUSED.store(true, Ordering::SeqCst);
        } else {
            APP_FOCUSED.store(false, Ordering::SeqCst);
        }
        note_fullscreen(Fullscreen::Everywhere(list.iter().any(|w| w.activated && w.fullscreen)));
        list.into_iter()
            .map(|w| {
                let entry = (!w.app_id.is_empty()).then(|| desktop_entry::by_wm_class(&w.app_id)).flatten();
                let exe = entry.as_ref().and_then(|e| e.executable()).unwrap_or_default();
                let aumid = entry.map(|e| e.id).or_else(|| (!w.app_id.is_empty()).then_some(w.app_id));
                WindowInfo { id: w.id, exe, aumid, title: w.title, minimized: w.minimized, pid: 0, badge: 0 }
            })
            .collect()
    } else if let Some(x) = x11_session() {
        match x.active_window() {
            Some(active) => note_focus(active as i64, x.pid(active), true),
            None => APP_FOCUSED.store(false, Ordering::SeqCst),
        }
        note_fullscreen(Fullscreen::Stack(x.stacking()));
        x.windows()
            .into_iter()
            .filter(|w| w.pid != own as u32)
            .map(|w| WindowInfo {
                id: w.id as i64,
                exe: exe_of(w.pid),
                aumid: w.wm_class.as_deref().and_then(desktop_entry::by_wm_class).map(|e| e.id),
                title: w.title,
                minimized: w.minimized,
                pid: w.pid,
                badge: 0,
            })
            .collect()
    } else {
        note_fullscreen(Fullscreen::Everywhere(false));
        Vec::new()
    };
    WindowsSnapshot { windows, foreground: LAST_FOREGROUND.load(Ordering::SeqCst) }
}

pub fn app_has_focus() -> bool {
    APP_FOCUSED.load(Ordering::SeqCst)
}

pub fn foreground() -> i64 {
    LAST_FOREGROUND.load(Ordering::SeqCst)
}

pub fn is_minimized(id: i64) -> bool {
    if let Some(snap) = gnome_shell::list_windows() {
        return snap.windows.iter().any(|w| w.id as i64 == id && w.minimized);
    }
    if let Some(snap) = kwin::list_windows() {
        return snap.windows.iter().any(|w| w.id == id && w.minimized);
    }
    if let Some(state) = hyprland::state() {
        return state.windows.iter().any(|w| w.id == id && w.minimized);
    }
    if let Some(list) = foreign_toplevel::list_windows() {
        return list.iter().any(|w| w.id == id && w.minimized);
    }
    x11_session().is_some_and(|x| x.is_minimized(id as u32))
}

pub fn activate(id: i64) {
    if let Some(shell) = gnome_shell::shell() {
        let _ = shell.activate(id as u64);
    } else if kwin::available() {
        kwin::activate(id);
    } else if hyprland::available() {
        hyprland::activate(id);
    } else if foreign_toplevel::available() {
        foreign_toplevel::activate(id);
    } else if let Some(x) = x11_session() {
        x.activate(id as u32);
    }
    LAST_FOREGROUND.store(id, Ordering::SeqCst);
}

pub fn minimize(id: i64) {
    if let Some(shell) = gnome_shell::shell() {
        let _ = shell.minimize(id as u64);
    } else if kwin::available() {
        kwin::minimize(id);
    } else if hyprland::available() {
        hyprland::minimize(id);
    } else if foreign_toplevel::available() {
        foreign_toplevel::minimize(id);
    } else if let Some(x) = x11_session() {
        x.minimize(id as u32);
    }
}

pub fn close(id: i64) {
    if let Some(shell) = gnome_shell::shell() {
        let _ = shell.close(id as u64);
    } else if kwin::available() {
        kwin::close(id);
    } else if hyprland::available() {
        hyprland::close(id);
    } else if foreign_toplevel::available() {
        foreign_toplevel::close_window(id);
    } else if let Some(x) = x11_session() {
        x.close(id as u32);
    }
}

/// Mostra a área de trabalho. Em X11 é o `_NET_SHOWING_DESKTOP` do EWMH, que o gerenciador de
/// janelas obedece; no Wayland, cada área de trabalho tem a sua ação: a extensão do GNOME ou o
/// `showDesktop` do KWin (KDE).
pub fn toggle_desktop() -> Result<(), String> {
    if is_x11_session() {
        return x11::get().map(|x| x.toggle_showing_desktop()).ok_or_else(|| crate::i18n::tr("sem conexão com o X11", "no X11 connection", "X11 bağlantısı yok").into());
    }
    if let Some(shell) = gnome_shell::shell() {
        if shell.version().unwrap_or(0) >= gnome_shell::SHOW_DESKTOP_VERSION {
            return shell.toggle_desktop().map_err(|e| e.to_string());
        }
    }
    if hyprland::available() {
        return hyprland::toggle_desktop();
    }
    kwin_toggle_desktop()
}

/// KDE Plasma no Wayland: o KWin expõe o estado e a ação de mostrar a área de trabalho no D-Bus.
fn kwin_toggle_desktop() -> Result<(), String> {
    let conn = dbus::session().ok_or(crate::i18n::tr("sem acesso ao D-Bus da sessão", "no access to the session D-Bus", "oturum D-Bus'ına erişilemiyor"))?;
    let kwin = dbus::proxy(conn, "org.kde.KWin", "/KWin", "org.kde.KWin").ok_or(crate::i18n::tr("nem a extensão do GNOME nem o KWin responderam", "neither the GNOME extension nor KWin responded", "ne GNOME uzantısı ne de KWin yanıt verdi"))?;
    let showing: bool = kwin.get_property("showingDesktop").map_err(|e| e.to_string())?;
    kwin.call_method("showDesktop", &(!showing,)).map(|_| ()).map_err(|e| e.to_string())
}

/// Prévia de uma janela. Só vale quando a lista vem do Hyprland ou do X11 (aí o id é um XID de verdade); com a
/// extensão do GNOME os ids são do Shell e capturar por eles pegaria outra janela.
pub fn thumbnail(id: i64) -> Option<Vec<u8>> {
    if gnome_shell::list_windows().is_some() {
        return None;
    }
    if hyprland::available() {
        return super::png_thumbnail(hyprland::thumbnail(id)?);
    }
    super::png_thumbnail(x11_session()?.thumbnail(id as u32)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Band = Band { left: 0, top: 0, right: 1920, bottom: 1080 };
    const RIGHT: Band = Band { left: 1920, top: 0, right: 3840, bottom: 1080 };

    #[test]
    fn fullscreen_belongs_to_its_monitor() {
        let state = Fullscreen::Monitors(vec![RIGHT]);
        assert!(state.at((2880, 540)));
        assert!(!state.at((960, 540)));
    }

    #[test]
    fn only_the_top_window_at_the_point_counts() {
        let state = Fullscreen::Stack(vec![(LEFT, false), (RIGHT, true), (LEFT, true)]);
        assert!(!state.at((960, 540)));
        assert!(state.at((2880, 540)));
        assert!(!state.at((5000, 540)));
    }
}
