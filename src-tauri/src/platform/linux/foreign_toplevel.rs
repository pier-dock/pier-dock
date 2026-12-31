//! Cliente nativo Wayland para `zwlr_foreign_toplevel_manager_v1` (compositors wlroots:
//! Sway, Hyprland, Wayfire, Labwc, Niri, River…).
//!
//! Lista janelas abertas, acompanha foco/minimização/tela cheia e executa ativação, minimização
//! e fechamento numa única thread dona da conexão `wl_display`.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

#[link(name = "wayland-client")]
extern "C" {
    fn wl_display_connect(name: *const c_char) -> *mut c_void;
    fn wl_display_get_fd(display: *mut c_void) -> c_int;
    pub(super) fn wl_display_roundtrip(display: *mut c_void) -> c_int;
    fn wl_display_flush(display: *mut c_void) -> c_int;
    fn wl_display_prepare_read(display: *mut c_void) -> c_int;
    fn wl_display_cancel_read(display: *mut c_void);
    fn wl_display_read_events(display: *mut c_void) -> c_int;
    fn wl_display_dispatch_pending(display: *mut c_void) -> c_int;
    fn wl_display_disconnect(display: *mut c_void);
    pub(super) fn wl_proxy_get_version(proxy: *mut c_void) -> u32;
    pub(super) fn wl_proxy_marshal_flags(proxy: *mut c_void, opcode: u32, iface: *const c_void, version: u32, flags: u32, ...) -> *mut c_void;
    pub(super) fn wl_proxy_add_listener(proxy: *mut c_void, listener: *const c_void, data: *mut c_void) -> c_int;
    pub(super) fn wl_proxy_destroy(proxy: *mut c_void);

    pub(super) static wl_registry_interface: WlInterface;
    static wl_seat_interface: WlInterface;
    static wl_output_interface: WlInterface;
    pub(super) static wl_surface_interface: WlInterface;
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x0001;

extern "C" {
    fn pipe(fds: *mut c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn close(fd: c_int) -> c_int;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: c_int) -> c_int;
}

#[repr(C)]
pub(super) struct WlMessage {
    pub(super) name: *const c_char,
    pub(super) signature: *const c_char,
    pub(super) types: *const *const WlInterface,
}

#[repr(C)]
pub(super) struct WlInterface {
    pub(super) name: *const c_char,
    pub(super) version: c_int,
    pub(super) method_count: c_int,
    pub(super) methods: *const WlMessage,
    pub(super) event_count: c_int,
    pub(super) events: *const WlMessage,
}

unsafe impl Sync for WlMessage {}
unsafe impl Sync for WlInterface {}

#[repr(C)]
struct WlArray {
    size: usize,
    alloc: usize,
    data: *mut c_void,
}

const STATE_MINIMIZED: u32 = 1;
const STATE_ACTIVATED: u32 = 2;
const STATE_FULLSCREEN: u32 = 3;

pub(super) const WL_MARSHAL_FLAG_DESTROY: u32 = 1;

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(super) struct InterfacePtr(pub(super) *const WlInterface);

unsafe impl Sync for InterfacePtr {}

static MANAGER_TYPES_TOPLEVEL: [InterfacePtr; 1] = [InterfacePtr(&HANDLE_INTERFACE)];
static MANAGER_METHODS: [WlMessage; 1] = [WlMessage { name: c"stop".as_ptr(), signature: c"".as_ptr(), types: null() }];
static MANAGER_EVENTS: [WlMessage; 2] = [
    WlMessage { name: c"toplevel".as_ptr(), signature: c"n".as_ptr(), types: MANAGER_TYPES_TOPLEVEL.as_ptr().cast() },
    WlMessage { name: c"finished".as_ptr(), signature: c"".as_ptr(), types: null() },
];
static MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"zwlr_foreign_toplevel_manager_v1".as_ptr(),
    version: 3,
    method_count: 1,
    methods: MANAGER_METHODS.as_ptr(),
    event_count: 2,
    events: MANAGER_EVENTS.as_ptr(),
};

static NULL_ONE: [InterfacePtr; 1] = [InterfacePtr(null())];
static HANDLE_TYPES_OUTPUT: [InterfacePtr; 1] = [InterfacePtr(std::ptr::addr_of!(wl_output_interface))];
static HANDLE_TYPES_SEAT: [InterfacePtr; 1] = [InterfacePtr(std::ptr::addr_of!(wl_seat_interface))];
static HANDLE_TYPES_RECT: [InterfacePtr; 5] = [
    InterfacePtr(std::ptr::addr_of!(wl_surface_interface)),
    InterfacePtr(null()),
    InterfacePtr(null()),
    InterfacePtr(null()),
    InterfacePtr(null()),
];
static HANDLE_TYPES_PARENT: [InterfacePtr; 1] = [InterfacePtr(&HANDLE_INTERFACE)];

static HANDLE_METHODS: [WlMessage; 10] = [
    WlMessage { name: c"set_maximized".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"unset_maximized".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"set_minimized".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"unset_minimized".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"activate".as_ptr(), signature: c"o".as_ptr(), types: HANDLE_TYPES_SEAT.as_ptr().cast() },
    WlMessage { name: c"close".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"set_rectangle".as_ptr(), signature: c"2oiiii".as_ptr(), types: HANDLE_TYPES_RECT.as_ptr().cast() },
    WlMessage { name: c"destroy".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"set_fullscreen".as_ptr(), signature: c"2?o".as_ptr(), types: HANDLE_TYPES_OUTPUT.as_ptr().cast() },
    WlMessage { name: c"unset_fullscreen".as_ptr(), signature: c"2".as_ptr(), types: null() },
];

static HANDLE_EVENTS: [WlMessage; 8] = [
    WlMessage { name: c"title".as_ptr(), signature: c"s".as_ptr(), types: NULL_ONE.as_ptr().cast() },
    WlMessage { name: c"app_id".as_ptr(), signature: c"s".as_ptr(), types: NULL_ONE.as_ptr().cast() },
    WlMessage { name: c"output_enter".as_ptr(), signature: c"o".as_ptr(), types: HANDLE_TYPES_OUTPUT.as_ptr().cast() },
    WlMessage { name: c"output_leave".as_ptr(), signature: c"o".as_ptr(), types: HANDLE_TYPES_OUTPUT.as_ptr().cast() },
    WlMessage { name: c"state".as_ptr(), signature: c"a".as_ptr(), types: NULL_ONE.as_ptr().cast() },
    WlMessage { name: c"done".as_ptr(), signature: c"2".as_ptr(), types: null() },
    WlMessage { name: c"closed".as_ptr(), signature: c"".as_ptr(), types: null() },
    WlMessage { name: c"parent".as_ptr(), signature: c"3?o".as_ptr(), types: HANDLE_TYPES_PARENT.as_ptr().cast() },
];

static HANDLE_INTERFACE: WlInterface = WlInterface {
    name: c"zwlr_foreign_toplevel_handle_v1".as_ptr(),
    version: 3,
    method_count: 10,
    methods: HANDLE_METHODS.as_ptr(),
    event_count: 8,
    events: HANDLE_EVENTS.as_ptr(),
};

#[derive(Clone, Debug, PartialEq)]
pub struct ToplevelWindow {
    pub id: i64,
    pub title: String,
    pub app_id: String,
    pub minimized: bool,
    pub activated: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, Default)]
struct PendingHandle {
    id: i64,
    title: String,
    app_id: String,
    minimized: bool,
    activated: bool,
    fullscreen: bool,
    ready: bool,
    proxy: usize,
}

enum Action {
    Activate(i64),
    Minimize(i64),
    Close(i64),
}

struct ClientState {
    next_id: i64,
    handles: HashMap<usize, PendingHandle>,
    ordered: Vec<i64>,
    seat: *mut c_void,
    manager: *mut c_void,
    registry: *mut c_void,
    manager_version: u32,
}

struct Shared {
    windows: Vec<ToplevelWindow>,
    actions: Vec<Action>,
    wake_tx: c_int,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { windows: Vec::new(), actions: Vec::new(), wake_tx: -1 });
static AVAILABLE: AtomicBool = AtomicBool::new(false);
static ON_CHANGE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

#[repr(C)]
pub(super) struct RegistryListener {
    pub(super) global: extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32),
    pub(super) global_remove: extern "C" fn(*mut c_void, *mut c_void, u32),
}

#[repr(C)]
struct ManagerListener {
    toplevel: extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    finished: extern "C" fn(*mut c_void, *mut c_void),
}

#[repr(C)]
struct HandleListener {
    title: extern "C" fn(*mut c_void, *mut c_void, *const c_char),
    app_id: extern "C" fn(*mut c_void, *mut c_void, *const c_char),
    output_enter: extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    output_leave: extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    state: extern "C" fn(*mut c_void, *mut c_void, *mut WlArray),
    done: extern "C" fn(*mut c_void, *mut c_void),
    closed: extern "C" fn(*mut c_void, *mut c_void),
    parent: extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
}

static HANDLE_LISTENER: HandleListener = HandleListener {
    title: on_title,
    app_id: on_app_id,
    output_enter: on_output,
    output_leave: on_output,
    state: on_state,
    done: on_done,
    closed: on_closed,
    parent: on_parent,
};

fn publish_from(state: &ClientState) {
    let by_id: HashMap<i64, &PendingHandle> = state.handles.values().filter(|h| h.ready).map(|h| (h.id, h)).collect();
    let windows: Vec<ToplevelWindow> = state
        .ordered
        .iter()
        .filter_map(|id| by_id.get(id))
        .map(|h| ToplevelWindow {
            id: h.id,
            title: h.title.clone(),
            app_id: h.app_id.clone(),
            minimized: h.minimized,
            activated: h.activated,
            fullscreen: h.fullscreen,
        })
        .collect();
    SHARED.lock().unwrap().windows = windows;
    if let Some(cb) = ON_CHANGE.get() {
        cb();
    }
}

fn cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
    }
}

extern "C" fn on_global(data: *mut c_void, registry: *mut c_void, name: u32, iface: *const c_char, version: u32) {
    if iface.is_null() || data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    let name_c = unsafe { CStr::from_ptr(iface) };
    if name_c == c"zwlr_foreign_toplevel_manager_v1" && state.manager.is_null() {
        let ver = version.min(3);
        let mgr = unsafe {
            wl_proxy_marshal_flags(
                registry,
                0,
                (&raw const MANAGER_INTERFACE).cast(),
                ver,
                0,
                name,
                MANAGER_INTERFACE.name,
                ver,
                null::<c_void>(),
            )
        };
        if !mgr.is_null() {
            state.manager = mgr;
            state.manager_version = ver;
            AVAILABLE.store(true, Ordering::SeqCst);
        }
    } else if name_c == c"wl_seat" && state.seat.is_null() {
        let ver = version.min(5);
        state.seat = unsafe {
            wl_proxy_marshal_flags(
                registry,
                0,
                std::ptr::addr_of!(wl_seat_interface).cast(),
                ver,
                0,
                name,
                wl_seat_interface.name,
                ver,
                null::<c_void>(),
            )
        };
    }
}

extern "C" fn on_global_remove(_data: *mut c_void, _registry: *mut c_void, _name: u32) {}

extern "C" fn on_toplevel(data: *mut c_void, _mgr: *mut c_void, handle: *mut c_void) {
    if data.is_null() || handle.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    let id = state.next_id;
    state.next_id += 1;
    let key = handle as usize;
    let ready = state.manager_version < 2;
    state.handles.insert(key, PendingHandle { id, ready, proxy: key, ..Default::default() });
    state.ordered.push(id);
    unsafe {
        wl_proxy_add_listener(handle, (&raw const HANDLE_LISTENER).cast(), data);
    }
}

extern "C" fn on_finished(data: *mut c_void, mgr: *mut c_void) {
    if data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    if state.manager == mgr {
        state.manager = null_mut();
    }
    unsafe { wl_proxy_destroy(mgr) };
}

extern "C" fn on_title(data: *mut c_void, handle: *mut c_void, title: *const c_char) {
    if data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    if let Some(entry) = state.handles.get_mut(&(handle as usize)) {
        entry.title = cstr(title);
    }
}

extern "C" fn on_app_id(data: *mut c_void, handle: *mut c_void, app_id: *const c_char) {
    if data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    if let Some(entry) = state.handles.get_mut(&(handle as usize)) {
        entry.app_id = cstr(app_id);
        if state.manager_version < 2 {
            entry.ready = true;
            publish_from(state);
        }
    }
}

extern "C" fn on_output(_data: *mut c_void, _handle: *mut c_void, _output: *mut c_void) {}
extern "C" fn on_parent(_data: *mut c_void, _handle: *mut c_void, _parent: *mut c_void) {}

extern "C" fn on_state(data: *mut c_void, handle: *mut c_void, states: *mut WlArray) {
    if data.is_null() || states.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    let arr = unsafe { &*states };
    let count = arr.size / std::mem::size_of::<u32>();
    let slice = if count == 0 || arr.data.is_null() {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(arr.data.cast::<u32>(), count) }
    };
    if let Some(entry) = state.handles.get_mut(&(handle as usize)) {
        entry.minimized = slice.contains(&STATE_MINIMIZED);
        entry.activated = slice.contains(&STATE_ACTIVATED);
        entry.fullscreen = slice.contains(&STATE_FULLSCREEN);
        if entry.activated {
            let id = entry.id;
            state.ordered.retain(|&x| x != id);
            state.ordered.insert(0, id);
        }
    }
}

extern "C" fn on_done(data: *mut c_void, handle: *mut c_void) {
    if data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    if let Some(entry) = state.handles.get_mut(&(handle as usize)) {
        entry.ready = true;
    }
    publish_from(state);
}

extern "C" fn on_closed(data: *mut c_void, handle: *mut c_void) {
    if data.is_null() {
        return;
    }
    let state = unsafe { &mut *data.cast::<ClientState>() };
    if let Some(removed) = state.handles.remove(&(handle as usize)) {
        state.ordered.retain(|&x| x != removed.id);
        publish_from(state);
    }
    unsafe {
        let ver = wl_proxy_get_version(handle);
        wl_proxy_marshal_flags(handle, 7, null(), ver, WL_MARSHAL_FLAG_DESTROY);
    }
}

fn drain_actions(state: &ClientState) {
    let actions: Vec<Action> = {
        let mut shared = SHARED.lock().unwrap();
        std::mem::take(&mut shared.actions)
    };
    for action in actions {
        let (target_id, opcode, needs_seat) = match action {
            Action::Activate(id) => (id, 4, true),
            Action::Minimize(id) => (id, 2, false),
            Action::Close(id) => (id, 5, false),
        };
        let Some(handle) = state.handles.values().find(|h| h.id == target_id).map(|h| h.proxy as *mut c_void) else {
            continue;
        };
        if needs_seat && state.seat.is_null() {
            continue;
        }
        unsafe {
            let ver = wl_proxy_get_version(handle);
            if needs_seat {
                wl_proxy_marshal_flags(handle, opcode, null(), ver, 0, state.seat);
            } else {
                wl_proxy_marshal_flags(handle, opcode, null(), ver, 0);
            }
        }
    }
}

struct WaylandConn {
    display: *mut c_void,
    state: Box<ClientState>,
    reg_listener: Box<RegistryListener>,
    mgr_listener: Box<ManagerListener>,
    wake_rx: c_int,
    wake_tx: c_int,
}

// A conexão e os ponteiros internos pertencem exclusivamente à thread do `run_loop`.
unsafe impl Send for WaylandConn {}

pub fn start(on_change: impl Fn() + Send + Sync + 'static) {
    let _ = ON_CHANGE.set(Box::new(on_change));
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if !super::is_native_wayland() || super::gnome_shell::available() || super::kwin::available() || super::hyprland::available() {
            return;
        }
        if let Some(conn) = connect_initial() {
            std::thread::spawn(move || run_loop(conn));
        }
    });
}

fn connect_initial() -> Option<WaylandConn> {
    let display = unsafe { wl_display_connect(null()) };
    if display.is_null() {
        return None;
    }
    let mut fds = [-1 as c_int; 2];
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        unsafe { wl_display_disconnect(display) };
        return None;
    }
    SHARED.lock().unwrap().wake_tx = fds[1];

    let mut state = Box::new(ClientState {
        next_id: 1,
        handles: HashMap::new(),
        ordered: Vec::new(),
        seat: null_mut(),
        manager: null_mut(),
        registry: null_mut(),
        manager_version: 0,
    });
    let state_ptr: *mut c_void = (&raw mut *state).cast();

    let version = unsafe { wl_proxy_get_version(display) };
    let registry = unsafe { wl_proxy_marshal_flags(display, 1, std::ptr::addr_of!(wl_registry_interface).cast(), version, 0, null::<c_void>()) };
    if registry.is_null() {
        unsafe {
            close(fds[0]);
            close(fds[1]);
            wl_display_disconnect(display);
        }
        return None;
    }
    state.registry = registry;
    let reg_listener = Box::new(RegistryListener { global: on_global, global_remove: on_global_remove });
    let mgr_listener = Box::new(ManagerListener { toplevel: on_toplevel, finished: on_finished });

    unsafe {
        wl_proxy_add_listener(registry, (&raw const *reg_listener).cast(), state_ptr);
        wl_display_roundtrip(display);
    }
    if state.manager.is_null() {
        unsafe {
            wl_proxy_destroy(registry);
            close(fds[0]);
            close(fds[1]);
            wl_display_disconnect(display);
        }
        SHARED.lock().unwrap().wake_tx = -1;
        return None;
    }
    unsafe {
        wl_proxy_add_listener(state.manager, (&raw const *mgr_listener).cast(), state_ptr);
        wl_display_roundtrip(display);
    }
    Some(WaylandConn { display, state, reg_listener, mgr_listener, wake_rx: fds[0], wake_tx: fds[1] })
}

fn run_loop(conn: WaylandConn) {
    let WaylandConn { display, state, reg_listener: _reg, mgr_listener: _mgr, wake_rx, wake_tx } = conn;
    let wl_fd = unsafe { wl_display_get_fd(display) };
    loop {
        drain_actions(&state);
        unsafe { wl_display_flush(display) };
        while unsafe { wl_display_prepare_read(display) } != 0 {
            if unsafe { wl_display_dispatch_pending(display) } < 0 {
                break;
            }
        }
        unsafe { wl_display_flush(display) };
        let mut pollfds = [
            PollFd { fd: wl_fd, events: POLLIN, revents: 0 },
            PollFd { fd: wake_rx, events: POLLIN, revents: 0 },
        ];
        if unsafe { poll(pollfds.as_mut_ptr(), 2, -1) } < 0 {
            unsafe { wl_display_cancel_read(display) };
            continue;
        }
        if (pollfds[0].revents & POLLIN) != 0 {
            if unsafe { wl_display_read_events(display) } < 0 {
                break;
            }
            unsafe { wl_display_dispatch_pending(display) };
        } else {
            unsafe { wl_display_cancel_read(display) };
        }
        if (pollfds[1].revents & POLLIN) != 0 {
            let mut buf = [0u8; 64];
            let _ = unsafe { read(wake_rx, buf.as_mut_ptr().cast(), buf.len()) };
        }
        if state.manager.is_null() {
            break;
        }
    }

    SHARED.lock().unwrap().wake_tx = -1;
    unsafe {
        if !state.seat.is_null() {
            wl_proxy_destroy(state.seat);
        }
        if !state.registry.is_null() {
            wl_proxy_destroy(state.registry);
        }
        close(wake_rx);
        close(wake_tx);
        wl_display_disconnect(display);
    }
}

pub fn available() -> bool {
    AVAILABLE.load(Ordering::SeqCst)
}

pub fn list_windows() -> Option<Vec<ToplevelWindow>> {
    if !available() {
        return None;
    }
    Some(SHARED.lock().unwrap().windows.clone())
}

fn push_action(action: Action) {
    let mut shared = SHARED.lock().unwrap();
    shared.actions.push(action);
    if shared.wake_tx >= 0 {
        let byte = 1u8;
        unsafe { write(shared.wake_tx, (&raw const byte).cast(), 1) };
    }
}

pub fn activate(id: i64) {
    push_action(Action::Activate(id));
}

pub fn minimize(id: i64) {
    push_action(Action::Minimize(id));
}

pub fn close_window(id: i64) {
    push_action(Action::Close(id));
}
