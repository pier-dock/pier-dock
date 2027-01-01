//! Os atalhos globais. O registro recebe a lista de `(ação, atalho)` calculada da config e aplica
//! as diferenças no backend do sistema; quem decide o que um atalho faz é a dock, pelo id da ação.
//!
//! Tudo passa por uma thread só: os registros são em ordem e não travam a interface.

pub mod accel;
pub mod layout;
pub mod plan;
pub mod registry;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

use accel::Accel;
use registry::{Backend, Binding, Registry, Status};

enum Message {
    /// `reset`: registra tudo de novo (extensão recarregada, `hyprctl reload`, `taskbar::restore`).
    Sync { reset: bool },
    Suspend(bool, Option<Sender<()>>),
}

static QUEUE: OnceLock<Sender<Message>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
/// A lista em vigor, para saber a ação dos backends que avisam pelo atalho.
static BOUND: Mutex<Vec<Binding>> = Mutex::new(Vec::new());
static STATUS: Mutex<BTreeMap<String, Status>> = Mutex::new(BTreeMap::new());
/// Gravando um atalho nas configurações: os do Pier não podem disparar.
static SUSPENDED: AtomicBool = AtomicBool::new(false);
/// O registrado no plugin e a combinação da lista (a tecla registrada muda com o layout).
static PLUGIN: Mutex<Vec<(Shortcut, Accel)>> = Mutex::new(Vec::new());
static KRUNNER: Mutex<KRunner> = Mutex::new(KRunner { available: false, keys: Vec::new(), failed: false });

/// O que a linha do lançador nas configurações mostra sobre o KRunner.
#[derive(Clone, serde::Serialize)]
pub struct KRunner {
    /// Plasma: a opção existe.
    available: bool,
    /// As teclas que estão com o lançador.
    keys: Vec<String>,
    /// Não deu para assumir: elas voltaram para o KRunner.
    failed: bool,
}

pub fn start(app: AppHandle) {
    let (queue, messages) = channel();
    if APP.set(app.clone()).is_err() || QUEUE.set(queue).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut registry = Registry::new();
        let mut target = Target::None;
        for message in messages {
            let (mut reset, mut done) = (false, None);
            match message {
                Message::Sync { reset: r } => reset = r,
                Message::Suspend(suspended, reply) => {
                    SUSPENDED.store(suspended, Ordering::SeqCst);
                    done = reply;
                }
            }
            sync_now(&app, &mut registry, &mut target, reset);
            if let Some(done) = done {
                let _ = done.send(());
            }
        }
    });
    sync();
}

fn send(message: Message) {
    if let Some(queue) = QUEUE.get() {
        let _ = queue.send(message);
    }
}

/// A config mudou.
pub fn sync() {
    send(Message::Sync { reset: false });
}

/// O que está registrado pode ter se perdido: registra tudo de novo.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn reapply() {
    send(Message::Sync { reset: true });
}

pub fn resume() {
    send(Message::Suspend(false, None));
}

fn sync_now(app: &AppHandle, registry: &mut Registry, target: &mut Target, reset: bool) {
    let suspended = SUSPENDED.load(Ordering::SeqCst);
    let (pinned, custom, launcher, replace) = {
        let config = app.state::<crate::config::ConfigState>();
        let config = config.0.lock().unwrap();
        (config.pinned_apps.clone(), config.app_shortcuts.clone(), config.launcher_shortcut.clone(), config.replace_krunner)
    };
    let krunner = take_krunner(replace);
    let mut wanted = if suspended { Vec::new() } else { plan::bindings(&pinned, &custom, &launcher, &krunner) };
    let now = Target::current();
    let changed = now != *target;
    if changed {
        registry.apply(&[], &mut Current(app, *target));
        registry.forget();
        *target = now;
    }
    if !suspended {
        *BOUND.lock().unwrap() = wanted.clone();
    }
    if now != Target::None {
        let backend = &mut Current(app, now);
        if reset && !changed {
            registry.rebind(&wanted, backend);
        } else {
            registry.apply(&wanted, backend);
        }
    }
    // Só depois de soltas as do Pier o daemon aceita as teclas de volta.
    if !replace {
        give_back_krunner();
    } else if !suspended && !krunner.is_empty() && !all_active(&wanted, registry) {
        // No X11 o `kglobalaccel` pode ainda não ter largado a tecla: uma segunda tentativa.
        std::thread::sleep(std::time::Duration::from_millis(300));
        registry.apply(&wanted, &mut Current(app, now));
        if !all_active(&wanted, registry) {
            wanted.retain(|b| !b.action.starts_with(plan::KRUNNER));
            registry.apply(&wanted, &mut Current(app, now));
            *BOUND.lock().unwrap() = wanted.clone();
            fail_krunner();
        }
    }
    // Suspensos, o que se mostra continua sendo o resultado da última vez.
    if !suspended {
        // Sem quem registre (um compositor que não deixa), nenhum atalho vale.
        let status = match now {
            Target::None => wanted.into_iter().map(|b| (b.action, Status::Refused)).collect(),
            _ => registry.statuses(),
        };
        *STATUS.lock().unwrap() = status.clone();
        let _ = app.emit("shortcuts-changed", status);
    }
}

fn all_active(wanted: &[Binding], registry: &Registry) -> bool {
    let statuses = registry.statuses();
    wanted.iter().filter(|b| b.action.starts_with(plan::KRUNNER)).all(|b| statuses.get(&b.action) == Some(&Status::Active))
}

/// Com a opção ligada, as teclas do KRunner que agora são do lançador.
#[cfg(target_os = "linux")]
fn take_krunner(replace: bool) -> Vec<Accel> {
    use crate::platform::linux::{is_kde, krunner};
    let mut state = KRUNNER.lock().unwrap();
    state.available = is_kde();
    // Depois de uma falha, só tenta de novo quando a opção for religada.
    state.failed &= replace;
    let mut keys = Vec::new();
    if replace && state.available && !state.failed {
        match krunner::take() {
            Ok(taken) => keys = taken,
            Err(e) => {
                log::warn!("as teclas do KRunner ficaram com ele: {e}");
                state.failed = true;
            }
        }
    }
    state.keys = keys.iter().map(Accel::to_string).collect();
    keys
}

#[cfg(not(target_os = "linux"))]
fn take_krunner(_replace: bool) -> Vec<Accel> {
    Vec::new()
}

fn give_back_krunner() {
    #[cfg(target_os = "linux")]
    crate::platform::linux::krunner::give_back();
}

fn fail_krunner() {
    give_back_krunner();
    let mut state = KRUNNER.lock().unwrap();
    state.keys.clear();
    state.failed = true;
}

/// Quem registra os atalhos nesta sessão.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    None,
    /// `tauri_plugin_global_shortcut`: Windows, macOS e sessões X11.
    Plugin,
    #[cfg(target_os = "linux")]
    Gnome,
    #[cfg(target_os = "linux")]
    Hyprland,
    #[cfg(target_os = "linux")]
    Kde,
}

impl Target {
    #[cfg(not(target_os = "linux"))]
    fn current() -> Self {
        Self::Plugin
    }

    #[cfg(target_os = "linux")]
    fn current() -> Self {
        use crate::platform::linux::{gnome_shell, hyprland, is_x11_session, kwin};
        if gnome_shell::available() {
            Self::Gnome
        } else if is_x11_session() {
            Self::Plugin
        } else if hyprland::available() {
            Self::Hyprland
        } else if kwin::available() {
            Self::Kde
        } else {
            Self::None
        }
    }
}

struct Current<'a>(&'a AppHandle, Target);

impl Backend for Current<'_> {
    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    fn apply(&mut self, removed: &[Binding], added: &[Binding], all: &[Binding]) -> Vec<Status> {
        match self.1 {
            Target::None => vec![Status::Unknown; added.len()],
            Target::Plugin => apply_plugin(self.0, removed, added),
            #[cfg(target_os = "linux")]
            Target::Gnome => crate::platform::linux::gnome_shell::apply_shortcuts(added, all),
            #[cfg(target_os = "linux")]
            Target::Hyprland => crate::platform::linux::hyprland::apply_shortcuts(removed, added),
            #[cfg(target_os = "linux")]
            Target::Kde => {
                use crate::platform::linux::kglobalaccel;
                kglobalaccel::listen(press_action);
                kglobalaccel::apply(removed, added)
            }
        }
    }
}

fn plugin_shortcut(accel: Accel) -> Option<Shortcut> {
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::CONTROL, accel.mods.ctrl);
    mods.set(Modifiers::ALT, accel.mods.alt);
    mods.set(Modifiers::SHIFT, accel.mods.shift);
    mods.set(Modifiers::SUPER, accel.mods.meta);
    let code: Code = layout::localize(accel).key.code.parse().ok()?;
    Some(Shortcut::new(Some(mods), code))
}

/// No X11 o `global-hotkey` (0.8) deixa o `ungrab_key` na fila, sem enviar: a tecla continua presa ao
/// Pier até a próxima ida e volta ao servidor. Soltar de novo faz essa ida e volta.
fn release_plugin(app: &AppHandle, shortcut: Shortcut) {
    let manager = app.global_shortcut();
    let _ = manager.unregister(shortcut);
    if cfg!(target_os = "linux") {
        let _ = manager.unregister(shortcut);
    }
}

fn apply_plugin(app: &AppHandle, removed: &[Binding], added: &[Binding]) -> Vec<Status> {
    let manager = app.global_shortcut();
    for binding in removed {
        // Solta o que foi registrado, não o que o layout de agora daria. A trava não atravessa a
        // chamada ao plugin, que roda na thread principal.
        let found = PLUGIN.lock().unwrap().iter().find(|(_, a)| *a == binding.accel).map(|(s, _)| *s);
        let Some(shortcut) = found else { continue };
        release_plugin(app, shortcut);
        PLUGIN.lock().unwrap().retain(|(s, _)| *s != shortcut);
    }
    added
        .iter()
        .map(|binding| {
            let Some(shortcut) = plugin_shortcut(binding.accel) else { return Status::Refused };
            if let Err(e) = manager.register(shortcut) {
                log::info!("o sistema recusou {}: {e}", binding.accel);
                return Status::Refused;
            }
            PLUGIN.lock().unwrap().push((shortcut, binding.accel));
            // O macOS aceita o registro mesmo quando outro programa já usa a combinação.
            if cfg!(target_os = "macos") { Status::Unknown } else { Status::Active }
        })
        .collect()
}

/// Um atalho do plugin foi apertado.
pub fn plugin_pressed(shortcut: &Shortcut) {
    let accel = PLUGIN.lock().unwrap().iter().find(|(s, _)| s == shortcut).map(|(_, a)| *a);
    if let Some(accel) = accel {
        press(accel);
    }
}

fn action_of(bound: &[Binding], accel: Accel) -> Option<String> {
    bound.iter().find(|b| b.accel == accel).map(|b| b.action.clone())
}

/// Para os backends que avisam qual combinação foi apertada.
pub fn press(accel: Accel) {
    let action = action_of(&BOUND.lock().unwrap(), accel);
    if let Some(action) = action {
        press_action(&action);
    }
}

pub fn press_action(action: &str) {
    if SUSPENDED.load(Ordering::SeqCst) {
        return;
    }
    let Some(app) = APP.get() else { return };
    // O lançador abre sem a dock; o resto é ela que resolve.
    if action.starts_with(plan::LAUNCHER) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = crate::panels::toggle_launcher(&app) {
                log::warn!("o lançador não abriu: {e}");
            }
        });
    } else {
        let _ = app.emit_to(crate::dock_window::DOCK_LABEL, "shortcut-action", action);
    }
}

/// Antes de sair: o que sobreviveria ao processo (no Hyprland e no KDE).
pub fn release() {
    #[cfg(target_os = "linux")]
    {
        use crate::platform::linux::{hyprland, kglobalaccel, krunner};
        hyprland::release_shortcuts();
        kglobalaccel::release_all();
        if krunner::holding() {
            // No X11 o grab do plugin impediria o KRunner de pegar a tecla de volta.
            if let Some(app) = APP.get() {
                let grabbed: Vec<Shortcut> = PLUGIN.lock().unwrap().iter().map(|(s, _)| *s).collect();
                for shortcut in grabbed {
                    let _ = app.global_shortcut().unregister(shortcut);
                }
                PLUGIN.lock().unwrap().clear();
            }
            krunner::give_back();
        }
    }
}

#[tauri::command]
pub fn krunner_status() -> KRunner {
    KRUNNER.lock().unwrap().clone()
}

#[tauri::command]
pub fn shortcut_status() -> BTreeMap<String, Status> {
    STATUS.lock().unwrap().clone()
}

/// Volta só depois de os atalhos serem soltos, para a combinação chegar à janela que grava.
#[tauri::command]
pub async fn suspend_shortcuts(suspended: bool) -> Result<(), String> {
    let (done, wait) = channel();
    send(Message::Suspend(suspended, Some(done)));
    tauri::async_runtime::spawn_blocking(move || wait.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())?
}
