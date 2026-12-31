//! Atalhos globais no KDE Plasma (Wayland) pelo `org.kde.kglobalaccel`.
//!
//! O `registerShortcut` dos scripts do KWin não serve: o KDE mantém a tecla já salva para a ação.
//! Aqui o `setShortcutKeys` vai com `NoAutoloading`, que troca a tecla salva.

use std::sync::{Mutex, Once};

use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::OwnedObjectPath;

use super::dbus;
use crate::shortcuts::accel::Accel;
use crate::shortcuts::registry::{Binding, Status};

const SERVICE: &str = "org.kde.kglobalaccel";
const PATH: &str = "/kglobalaccel";
const INTERFACE: &str = "org.kde.KGlobalAccel";
const COMPONENT_INTERFACE: &str = "org.kde.kglobalaccel.Component";
const COMPONENT: &str = "pier";

/// `SetShortcutFlag`: sem `SetPresent` a ação fica inativa.
const SET_PRESENT: u32 = 0x2;
const NO_AUTOLOADING: u32 = 0x4;

/// Uma `QKeySequence` no D-Bus: `(ai)` com quatro teclas.
type Sequence = (Vec<i32>,);

fn sequence(key: i32) -> Sequence {
    (vec![key, 0, 0, 0],)
}

/// `[componente, ação, nome do componente, nome da ação]`.
fn action_id(action: &str) -> Vec<String> {
    vec![COMPONENT.into(), action.into(), "Pier".into(), format!("Pier: {action}")]
}

/// O que o Pier pede ao daemon, separado para os testes.
trait Daemon {
    fn available(&self, key: i32) -> Option<bool>;
    fn register(&self, action: &str) -> Option<()>;
    /// Devolve as teclas que ficaram valendo.
    fn set_key(&self, action: &str, key: i32) -> Option<Vec<i32>>;
    fn release(&self, component: &str, action: &str);
    /// Ações já gravadas para o componente do Pier.
    fn own_actions(&self) -> Vec<String>;
}

struct Bus(&'static Connection, Proxy<'static>);

impl Bus {
    fn connect() -> Option<Self> {
        let conn = dbus::session()?;
        Some(Self(conn, dbus::proxy(conn, SERVICE, PATH, INTERFACE)?))
    }
}

impl Daemon for Bus {
    fn available(&self, key: i32) -> Option<bool> {
        self.1.call("globalShortcutAvailable", &(sequence(key), COMPONENT)).ok()
    }

    fn register(&self, action: &str) -> Option<()> {
        self.1.call("doRegister", &(action_id(action),)).ok()
    }

    fn set_key(&self, action: &str, key: i32) -> Option<Vec<i32>> {
        let kept: Vec<Sequence> = self.1.call("setShortcutKeys", &(action_id(action), vec![sequence(key)], SET_PRESENT | NO_AUTOLOADING)).ok()?;
        Some(kept.into_iter().filter_map(|(keys,)| keys.first().copied()).collect())
    }

    fn release(&self, component: &str, action: &str) {
        let _: zbus::Result<()> = self.1.call("setInactive", &(vec![component, action, "", ""],));
        let _: zbus::Result<bool> = self.1.call("unregister", &(component, action));
    }

    fn own_actions(&self) -> Vec<String> {
        let Ok(path) = self.1.call::<_, _, OwnedObjectPath>("getComponent", &(COMPONENT,)) else { return Vec::new() };
        let Some(component) = dbus::proxy(self.0, SERVICE, path.as_str(), COMPONENT_INTERFACE) else { return Vec::new() };
        component.call("shortcutNames", &()).unwrap_or_default()
    }
}

/// Ações registradas agora, para soltar ao sair.
static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Sobras de uma instância que caiu, e os `Ctrl+Alt+N` que o script do KWin deixava salvos: os
/// dois segurariam as teclas.
fn clean_up(daemon: &dyn Daemon) {
    for action in daemon.own_actions() {
        daemon.release(COMPONENT, &action);
    }
    for n in 1..=9 {
        daemon.release("kwin", &format!("PierApp{n}"));
    }
}

fn register(daemon: &dyn Daemon, action: &str, accel: Accel) -> Status {
    let key = accel.qt();
    // De outro componente: não é do Pier tomar.
    if daemon.available(key) == Some(false) {
        log::info!("{accel} já é de outro atalho do KDE");
        return Status::Refused;
    }
    let kept = daemon.register(action).and_then(|()| daemon.set_key(action, key));
    match kept {
        Some(keys) if keys.contains(&key) => Status::Active,
        Some(_) => {
            daemon.release(COMPONENT, action);
            Status::Refused
        }
        None => Status::Refused,
    }
}

fn apply_to(daemon: &dyn Daemon, removed: &[Binding], added: &[Binding]) -> Vec<Status> {
    let mut registered = REGISTERED.lock().unwrap();
    for binding in removed {
        daemon.release(COMPONENT, &binding.action);
        registered.retain(|a| a != &binding.action);
    }
    added
        .iter()
        .map(|binding| {
            let status = register(daemon, &binding.action, crate::shortcuts::layout::localize(binding.accel));
            if status == Status::Active {
                registered.push(binding.action.clone());
            }
            status
        })
        .collect()
}

/// Uma vez por execução, antes de registrar ou de mexer nas teclas de outro app.
pub fn clean_up_leftovers() {
    static CLEANED: Once = Once::new();
    if let Some(bus) = Bus::connect() {
        CLEANED.call_once(|| clean_up(&bus));
    }
}

pub fn apply(removed: &[Binding], added: &[Binding]) -> Vec<Status> {
    let Some(bus) = Bus::connect() else { return vec![Status::Unknown; added.len()] };
    clean_up_leftovers();
    apply_to(&bus, removed, added)
}

/// `[componente, ação, nomes]` de uma ação de outro app: os nomes não importam para achá-la.
fn foreign_id<'a>(component: &'a str, action: &'a str) -> Vec<&'a str> {
    vec![component, action, "", ""]
}

/// As teclas de outro app; `None` sem o daemon ou sem o componente.
pub fn foreign_keys(component: &str, action: &str) -> Option<Vec<Vec<i32>>> {
    let bus = Bus::connect()?;
    bus.1.call::<_, _, OwnedObjectPath>("getComponent", &(component,)).ok()?;
    let keys: Vec<Sequence> = bus.1.call("shortcutKeys", &(foreign_id(component, action),)).ok()?;
    Some(keys.into_iter().map(|(keys,)| keys).collect())
}

pub fn set_foreign_keys(component: &str, action: &str, keys: &[Vec<i32>]) -> Option<()> {
    let keys: Vec<Sequence> = keys.iter().map(|k| (k.clone(),)).collect();
    Bus::connect()?.1.call("setForeignShortcutKeys", &(foreign_id(component, action), keys)).ok()
}

pub fn release_all() {
    let actions = std::mem::take(&mut *REGISTERED.lock().unwrap());
    let Some(bus) = (!actions.is_empty()).then(Bus::connect).flatten() else { return };
    for action in actions {
        bus.release(COMPONENT, &action);
    }
}

/// A ação do sinal `globalShortcutPressed`, se for do Pier.
fn pressed_action(component: &str, action: String) -> Option<String> {
    (component == COMPONENT).then_some(action)
}

/// Acompanha os atalhos apertados. A regra é pelo sinal, não pelo objeto do componente: ele some
/// quando a última ação é solta.
pub fn listen(on_pressed: impl Fn(&str) + Send + 'static) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(move || {
            let Some(conn) = dbus::session() else { return };
            let rule = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(SERVICE)
                .and_then(|b| b.interface(COMPONENT_INTERFACE))
                .and_then(|b| b.member("globalShortcutPressed"))
                .map(|b| b.build());
            let Ok(signals) = rule.and_then(|rule| MessageIterator::for_match_rule(rule, conn, None)) else { return };
            for message in signals.flatten() {
                if let Ok((component, action, _)) = message.body().deserialize::<(String, String, i64)>() {
                    if let Some(action) = pressed_action(&component, action) {
                        on_pressed(&action);
                    }
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<String>>,
        taken: Vec<i32>,
        drops_key: bool,
    }

    impl Daemon for Fake {
        fn available(&self, key: i32) -> Option<bool> {
            Some(!self.taken.contains(&key))
        }
        fn register(&self, action: &str) -> Option<()> {
            self.calls.borrow_mut().push(format!("register {action}"));
            Some(())
        }
        fn set_key(&self, action: &str, key: i32) -> Option<Vec<i32>> {
            self.calls.borrow_mut().push(format!("set {action} {key:#x}"));
            Some(if self.drops_key { vec![0] } else { vec![key] })
        }
        fn release(&self, component: &str, action: &str) {
            self.calls.borrow_mut().push(format!("release {component} {action}"));
        }
        fn own_actions(&self) -> Vec<String> {
            vec!["app:old".into()]
        }
    }

    fn accel(text: &str) -> Accel {
        text.parse().unwrap()
    }

    #[test]
    fn registers_then_sets_the_key() {
        let daemon = Fake::default();
        assert_eq!(register(&daemon, "app:a", accel("Ctrl+Alt+Digit1")), Status::Active);
        assert_eq!(*daemon.calls.borrow(), ["register app:a", "set app:a 0xc000031"]);
    }

    #[test]
    fn a_taken_key_is_refused_without_registering() {
        let daemon = Fake { taken: vec![accel("Super+KeyE").qt()], ..Fake::default() };
        assert_eq!(register(&daemon, "app:a", accel("Super+KeyE")), Status::Refused);
        assert!(daemon.calls.borrow().is_empty());
    }

    #[test]
    fn a_key_the_daemon_dropped_is_refused_and_the_action_released() {
        let daemon = Fake { drops_key: true, ..Fake::default() };
        assert_eq!(register(&daemon, "app:a", accel("F13")), Status::Refused);
        assert_eq!(daemon.calls.borrow().last().unwrap(), "release pier app:a");
    }

    #[test]
    fn cleans_up_its_leftovers_and_the_old_kwin_script_keys() {
        let daemon = Fake::default();
        clean_up(&daemon);
        let calls = daemon.calls.borrow();
        assert_eq!(calls[0], "release pier app:old");
        assert_eq!(calls[1], "release kwin PierApp1");
        assert_eq!(calls.len(), 10);
    }

    #[test]
    fn reads_only_its_own_presses_and_marshals_like_qt() {
        assert_eq!(pressed_action("pier", "app:a".into()).as_deref(), Some("app:a"));
        assert_eq!(pressed_action("kwin", "app:a".into()), None);
        assert_eq!(<Sequence as zbus::zvariant::Type>::SIGNATURE.to_string(), "(ai)");
        assert_eq!(action_id("app:a"), ["pier", "app:a", "Pier", "Pier: app:a"]);
    }

    #[test]
    #[ignore = "precisa de um kglobalaccel no session bus (laboratório de KDE)"]
    fn registers_on_a_real_daemon() {
        let bindings = [Binding { action: "app:smoke".into(), accel: accel("Ctrl+Alt+Shift+F12") }];
        assert_eq!(apply(&[], &bindings), [Status::Active]);
        let bus = Bus::connect().unwrap();
        assert_eq!(bus.own_actions(), ["app:smoke"]);
        release_all();
        assert!(bus.own_actions().is_empty());
    }
}
