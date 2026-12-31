//! Clique fora do painel no Hyprland, pelo protocolo `hyprland_focus_grab_v1`.
//!
//! Com `follow_mouse` o foco vai para o que está sob o cursor, então perder o foco não quer dizer
//! que o usuário clicou fora: o painel fecharia no caminho do mouse até ele. Com o grab, só as
//! superfícies da lista recebem foco, e o compositor avisa (`cleared`) quando um clique cai fora
//! delas.
//!
//! Tudo aqui roda na thread principal, na conexão Wayland do GDK.

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::{null, null_mut};

use gtk::prelude::*;

use super::foreign_toplevel::{
    wl_display_roundtrip, wl_proxy_add_listener, wl_proxy_destroy, wl_proxy_get_version, wl_proxy_marshal_flags, wl_registry_interface,
    wl_surface_interface, InterfacePtr, RegistryListener, WlInterface, WlMessage, WL_MARSHAL_FLAG_DESTROY,
};

extern "C" {
    fn gdk_wayland_display_get_wl_display(display: *mut gtk::gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_window_get_wl_surface(window: *mut gtk::gdk::ffi::GdkWindow) -> *mut c_void;
}

static MANAGER_TYPES: [InterfacePtr; 1] = [InterfacePtr(&GRAB_INTERFACE)];
static MANAGER_METHODS: [WlMessage; 2] = [
    WlMessage { name: c"create_grab".as_ptr(), signature: c"n".as_ptr(), types: MANAGER_TYPES.as_ptr().cast() },
    WlMessage { name: c"destroy".as_ptr(), signature: c"".as_ptr(), types: null() },
];
static MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"hyprland_focus_grab_manager_v1".as_ptr(),
    version: 1,
    method_count: 2,
    methods: MANAGER_METHODS.as_ptr(),
    event_count: 0,
    events: null(),
};

static SURFACE_TYPES: [InterfacePtr; 1] = [InterfacePtr(std::ptr::addr_of!(wl_surface_interface))];
static GRAB_METHODS: [WlMessage; 4] = [
    WlMessage { name: c"add_surface".as_ptr(), signature: c"o".as_ptr(), types: SURFACE_TYPES.as_ptr().cast() },
    WlMessage { name: c"remove_surface".as_ptr(), signature: c"o".as_ptr(), types: SURFACE_TYPES.as_ptr().cast() },
    WlMessage { name: c"commit".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"destroy".as_ptr(), signature: c"".as_ptr(), types: null() },
];
static GRAB_EVENTS: [WlMessage; 1] = [WlMessage { name: c"cleared".as_ptr(), signature: c"".as_ptr(), types: null() }];
static GRAB_INTERFACE: WlInterface = WlInterface {
    name: c"hyprland_focus_grab_v1".as_ptr(),
    version: 1,
    method_count: 4,
    methods: GRAB_METHODS.as_ptr(),
    event_count: 1,
    events: GRAB_EVENTS.as_ptr(),
};

const CREATE_GRAB: u32 = 0;
const ADD_SURFACE: u32 = 0;
const COMMIT: u32 = 2;
const DESTROY: u32 = 3;

#[repr(C)]
struct GrabListener {
    cleared: extern "C" fn(*mut c_void, *mut c_void),
}

static GRAB_LISTENER: GrabListener = GrabListener { cleared: on_cleared };

struct Grab {
    proxy: *mut c_void,
    owner: String,
    on_cleared: Box<dyn Fn()>,
}

thread_local! {
    static MANAGER: RefCell<Option<*mut c_void>> = const { RefCell::new(None) };
    static GRAB: RefCell<Option<Grab>> = const { RefCell::new(None) };
}

extern "C" fn on_cleared(_data: *mut c_void, proxy: *mut c_void) {
    let grab = GRAB.with(|g| g.borrow_mut().take_if(|grab| grab.proxy == proxy));
    if let Some(grab) = grab {
        destroy(grab.proxy);
        (grab.on_cleared)();
    }
}

extern "C" fn on_global(data: *mut c_void, registry: *mut c_void, name: u32, iface: *const c_char, _version: u32) {
    if iface.is_null() || unsafe { CStr::from_ptr(iface) } != c"hyprland_focus_grab_manager_v1" {
        return;
    }
    let version: c_int = 1;
    let manager = unsafe {
        wl_proxy_marshal_flags(registry, 0, (&raw const MANAGER_INTERFACE).cast(), version as u32, 0, name, MANAGER_INTERFACE.name, version, null::<c_void>())
    };
    unsafe { *data.cast::<*mut c_void>() = manager };
}

extern "C" fn on_global_remove(_data: *mut c_void, _registry: *mut c_void, _name: u32) {}

static REGISTRY_LISTENER: RegistryListener = RegistryListener { global: on_global, global_remove: on_global_remove };

fn bind_manager() -> *mut c_void {
    let Some(display) = gtk::gdk::Display::default().filter(|d| d.type_().name() == "GdkWaylandDisplay") else { return null_mut() };
    let mut manager: *mut c_void = null_mut();
    unsafe {
        let wl_display = gdk_wayland_display_get_wl_display(display.as_ptr());
        if wl_display.is_null() {
            return null_mut();
        }
        let version = wl_proxy_get_version(wl_display);
        let registry = wl_proxy_marshal_flags(wl_display, 1, std::ptr::addr_of!(wl_registry_interface).cast(), version, 0, null::<c_void>());
        if registry.is_null() {
            return null_mut();
        }
        wl_proxy_add_listener(registry, (&raw const REGISTRY_LISTENER).cast(), (&raw mut manager).cast());
        wl_display_roundtrip(wl_display);
        wl_proxy_destroy(registry);
    }
    manager
}

fn manager() -> *mut c_void {
    if let Some(manager) = MANAGER.with(|m| *m.borrow()) {
        return manager;
    }
    let bound = bind_manager();
    MANAGER.with(|m| *m.borrow_mut() = Some(bound));
    bound
}

fn destroy(proxy: *mut c_void) {
    unsafe { wl_proxy_marshal_flags(proxy, DESTROY, null(), wl_proxy_get_version(proxy), WL_MARSHAL_FLAG_DESTROY) };
}

/// Limita o foco às janelas dadas (a primeira recebe o teclado) até um clique cair fora delas, que
/// chama `on_cleared`. Substitui o grab anterior. Retorna `false` se o compositor não tem o protocolo.
pub fn grab(owner: &str, windows: &[gtk::gdk::Window], on_cleared: impl Fn() + 'static) -> bool {
    let manager = manager();
    if manager.is_null() {
        return false;
    }
    let surfaces: Vec<_> = windows.iter().map(|w| unsafe { gdk_wayland_window_get_wl_surface(w.as_ptr()) }).filter(|s| !s.is_null()).collect();
    if surfaces.is_empty() {
        return false;
    }
    let proxy = unsafe {
        let version = wl_proxy_get_version(manager);
        let proxy = wl_proxy_marshal_flags(manager, CREATE_GRAB, (&raw const GRAB_INTERFACE).cast(), version, 0, null::<c_void>());
        if proxy.is_null() {
            return false;
        }
        wl_proxy_add_listener(proxy, (&raw const GRAB_LISTENER).cast(), null_mut());
        for surface in surfaces {
            wl_proxy_marshal_flags(proxy, ADD_SURFACE, null(), version, 0, surface);
        }
        wl_proxy_marshal_flags(proxy, COMMIT, null(), version, 0);
        proxy
    };
    let previous = GRAB.with(|g| g.borrow_mut().replace(Grab { proxy, owner: owner.to_string(), on_cleared: Box::new(on_cleared) }));
    if let Some(previous) = previous {
        destroy(previous.proxy);
    }
    true
}

pub fn holds(owner: &str) -> bool {
    GRAB.with(|g| g.borrow().as_ref().is_some_and(|grab| grab.owner == owner))
}

/// Solta o grab de `owner`, se ainda for dele: um painel novo pode já ter pego o próprio.
pub fn release(owner: &str) {
    if let Some(grab) = GRAB.with(|g| g.borrow_mut().take_if(|grab| grab.owner == owner)) {
        destroy(grab.proxy);
    }
}
