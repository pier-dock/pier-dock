//! Linux. No GNOME (Wayland ou X11) a extensão `pier@pier.dev` dá acesso às janelas, reserva o
//! espaço da tela e esconde o Dash. No KDE Plasma 6 (X11) o EWMH e os struts bastam: o Pier lista
//! as janelas, reserva a área de trabalho e desenha o vidro com o blur do KWin, sem extensão
//! nenhuma. Na sessão Wayland, quando o compositor anuncia o layer-shell (KWin, wlroots), a
//! dock roda nativa como `wl_layer_surface`; senão (GNOME/Mutter) ela vai para o XWayland, onde
//! pode se posicionar como janela `_NET_WM_WINDOW_TYPE_DOCK`. Nas outras DEs sem layer-shell,
//! só sessões X11 funcionam (EWMH).

pub mod dbus;
pub mod desktop_entry;
pub mod desktop_integration;
pub mod focus_grab;
pub mod foreign_toplevel;
pub mod gnome_shell;
pub mod hyprland;
pub mod kglobalaccel;
pub mod krunner;
pub mod kwin;
pub mod layer_shell;
pub mod plasma_panel;
pub mod x11;

use super::PlatformInfo;

fn env_is(name: &str, value: &str) -> bool {
    std::env::var(name).map(|v| v.eq_ignore_ascii_case(value)).unwrap_or(false)
}

pub fn is_wayland() -> bool {
    env_is("XDG_SESSION_TYPE", "wayland")
}

/// `XDG_CURRENT_DESKTOP` pode listar mais de um ambiente, separados por `:`.
fn desktop_is(desktop: &str, name: &str) -> bool {
    desktop.split(':').any(|part| part.eq_ignore_ascii_case(name))
}

pub fn current_desktop_is(name: &str) -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").map(|d| desktop_is(&d, name)).unwrap_or(false)
}

pub fn is_gnome() -> bool {
    current_desktop_is("gnome")
}

/// Sessão do KDE Plasma. No Plasma 6 (X11) a dock é completa: janelas, espaço reservado e o blur
/// do KWin. No Wayland ela usa o layer-shell do KWin (sem o blur via X11).
pub fn is_kde() -> bool {
    current_desktop_is("kde")
}

/// Sessão X11 de verdade: só nela o EWMH enxerga as janelas de todos os apps.
pub fn is_x11_session() -> bool {
    !is_wayland() && std::env::var_os("DISPLAY").is_some()
}

/// A sessão Wayland roda a dock nativamente (layer-shell) quando o compositor a anuncia;
/// `prepare_env` marca `PIER_WAYLAND_NATIVE` para o backend saber, sem depender de estado global.
pub fn is_native_wayland() -> bool {
    std::env::var_os("PIER_WAYLAND_NATIVE").is_some()
}

/// O compositor anuncia `zwlr_layer_shell_v1`? Sonda de registro via libwayland-client, antes
/// do GTK escolher o backend (depois do `gtk_init` a escolha já foi feita).
fn layer_shell_supported() -> bool {
    use std::ffi::{c_char, c_void, CStr};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};

    // Os atalhos `wl_display_get_registry`/`wl_registry_add_listener`/`wl_registry_destroy` são
    // inline no header (somem no link); abaixo, as chamadas de proxy que eles embrulham.
    #[link(name = "wayland-client")]
    extern "C" {
        fn wl_display_connect(name: *const c_char) -> *mut c_void;
        fn wl_display_roundtrip(display: *mut c_void) -> i32;
        fn wl_display_disconnect(display: *mut c_void);
        fn wl_proxy_get_version(proxy: *mut c_void) -> u32;
        fn wl_proxy_marshal_flags(proxy: *mut c_void, opcode: u32, iface: *const c_void, version: u32, flags: u32, ...) -> *mut c_void;
        fn wl_proxy_add_listener(proxy: *mut c_void, listener: *const c_void, data: *mut c_void) -> i32;
        fn wl_proxy_destroy(proxy: *mut c_void);
        static wl_registry_interface: u8;
    }
    #[repr(C)]
    struct RegistryListener {
        global: extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32),
        global_remove: extern "C" fn(*mut c_void, *mut c_void, u32),
    }
    static FOUND: AtomicBool = AtomicBool::new(false);
    extern "C" fn on_global(_data: *mut c_void, _registry: *mut c_void, _name: u32, iface: *const c_char, _version: u32) {
        if !iface.is_null() && unsafe { CStr::from_ptr(iface) } == c"zwlr_layer_shell_v1" {
            FOUND.store(true, Ordering::SeqCst);
        }
    }
    extern "C" fn on_global_remove(_data: *mut c_void, _registry: *mut c_void, _name: u32) {}
    unsafe {
        let display = wl_display_connect(null());
        if display.is_null() {
            return false;
        }
        // `wl_display.get_registry` (opcode 1) sem atalho inline do header.
        let version = wl_proxy_get_version(display);
        let registry = wl_proxy_marshal_flags(display, 1, std::ptr::addr_of!(wl_registry_interface).cast::<c_void>(), version, 0, null::<c_void>());
        if registry.is_null() {
            wl_display_disconnect(display);
            return false;
        }
        let listener = RegistryListener { global: on_global, global_remove: on_global_remove };
        wl_proxy_add_listener(registry, (&raw const listener).cast(), null_mut());
        wl_display_roundtrip(display);
        let found = FOUND.load(Ordering::SeqCst);
        wl_proxy_destroy(registry);
        wl_display_disconnect(display);
        found
    }
}

/// Tem que rodar antes do GTK iniciar. No Wayland com layer-shell a dock é nativa; sem ele
/// (GNOME/Mutter) vai para o XWayland, onde pode escolher a própria posição. Um `GDK_BACKEND`
/// já definido é respeitado: só segue no nativo se ele já escolhe o Wayland.
pub fn prepare_env() {
    // Tauri restarts the AppImage directly after updates. Preserve FUSE-free
    // execution even when the initial launch used the runtime's command-line flag.
    if std::env::var_os("APPIMAGE").is_some() {
        std::env::set_var("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    if !is_wayland() {
        return;
    }
    let chosen = std::env::var_os("GDK_BACKEND");
    if chosen.as_ref().is_some_and(|list| !wayland_first(&list.to_string_lossy())) {
        return;
    }
    let native = layer_shell_supported() && layer_shell::available();
    if native {
        std::env::set_var("PIER_WAYLAND_NATIVE", "1");
    }
    if chosen.is_none() {
        std::env::set_var("GDK_BACKEND", if native { "wayland" } else { "x11" });
    }
}

/// A lista do `GDK_BACKEND` começa pelo Wayland? O Omarchy, por exemplo, define
/// `wayland,x11,*` para todos os apps, e o GDK usa o primeiro que funcionar.
fn wayland_first(list: &str) -> bool {
    list.split(',').next().is_some_and(|first| first.trim() == "wayland")
}

/// Sem a posição, o GTK no Wayland prende o menu a uma janela invisível: o Hyprland a põe lado a
/// lado com as outras, e o KWin a mostra em tela cheia, com título, longe do ícone.
fn anchors_menus(hyprland: bool, native_kwin: bool) -> bool {
    hyprland || native_kwin
}

pub fn info() -> PlatformInfo {
    let extension = gnome_shell::available();
    let kwin = kwin::available();
    let hyprland = hyprland::available();
    let toplevel = hyprland || foreign_toplevel::available();
    let window_list = if extension || is_x11_session() || kwin || toplevel {
        "ok"
    } else if is_gnome() && gnome_shell::extension_installed() {
        "needs-relogin"
    } else if is_gnome() {
        "needs-extension"
    } else if is_kde() && std::env::var_os("DISPLAY").is_some() {
        // Plasma Wayland sem KWin scripting: o EWMH do XWayland enxerga só os apps X11.
        "x11-only"
    } else {
        "unsupported"
    };
    PlatformInfo {
        os: "linux",
        window_list,
        hide_native: extension || plasma_panel::available(),
        desktop: if is_gnome() {
            "gnome"
        } else if is_kde() {
            "kde"
        } else if hyprland {
            "hyprland"
        } else {
            "other"
        },
        shortcuts: extension || is_x11_session() || kwin || hyprland,
        glass: crate::backdrop::supported(),
        glass_needs_extension: gnome_shell::glass_needs_extension(),
        liquid_glass: false,
        // No XWayland o cursor global só é atualizado sobre janelas X11; a extensão 4 lê pelo Shell e o KWin lê `workspace.cursorPos` e o Hyprland responde pelo IPC.
        follow_cursor: is_x11_session() || gnome_shell::pointer().is_some() || kwin || hyprland,
        anchor_menus: anchors_menus(hyprland, kwin && is_native_wayland()),
        reserve_any_monitor: gnome_shell::reserves_any_monitor() || is_native_wayland(),
        fullscreen_per_monitor: gnome_shell::fullscreen_per_monitor() || kwin || hyprland,
    }
}

#[cfg(test)]
mod tests {
    use super::{anchors_menus, desktop_is, wayland_first};

    #[test]
    fn menus_ancorados_no_hyprland_e_no_kwin_nativo() {
        assert!(anchors_menus(true, false));
        assert!(anchors_menus(false, true));
        assert!(!anchors_menus(false, false));
    }

    #[test]
    fn reconhece_o_ambiente_na_lista() {
        assert!(desktop_is("KDE", "kde"));
        assert!(desktop_is("GNOME:Unity", "gnome"));
        assert!(desktop_is("ubuntu:GNOME", "gnome"));
        assert!(desktop_is("X-Cinnamon:GNOME", "gnome"));
        assert!(!desktop_is("X-Cinnamon", "gnome"));
        assert!(!desktop_is("KDE", "gnome"));
        assert!(!desktop_is("", "kde"));
    }

    #[test]
    fn gdk_backend_que_comeca_pelo_wayland_segue_no_nativo() {
        assert!(wayland_first("wayland"));
        assert!(wayland_first("wayland,x11,*"));
        assert!(wayland_first(" wayland , x11"));
        assert!(!wayland_first("x11"));
        assert!(!wayland_first("x11,wayland"));
        assert!(!wayland_first("*"));
        assert!(!wayland_first(""));
    }
}
