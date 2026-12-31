//! As teclas globais do KRunner, para o lançador assumi-las (KDE Plasma).
//!
//! As teclas originais vão para o disco antes de qualquer mudança, para voltarem ao desligar a
//! opção, ao sair ou, depois de uma queda, na próxima abertura.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::kglobalaccel;
use crate::shortcuts::accel::Accel;

/// Componente e ação do KRunner no `kglobalaccel`; as outras ações dele ficam como estão.
const COMPONENT: &str = "org.kde.krunner.desktop";
const ACTION: &str = "_launch";

/// Uma `QKeySequence`: até quatro combinações. As do KRunner usam só a primeira.
pub type Keys = Vec<i32>;

/// O que se pede ao daemon sobre a ação do KRunner, separado para os testes.
pub trait Daemon {
    /// `None`: não há daemon ou KRunner para perguntar.
    fn keys(&self) -> Option<Vec<Keys>>;
    /// Como as Configurações do Sistema fazem: o KRunner é avisado da mudança.
    fn set_keys(&self, keys: &[Keys]) -> Option<()>;
}

#[derive(Serialize, Deserialize)]
struct Saved {
    /// As teclas do KRunner como estavam, na ordem em que o Plasma as deu.
    original: Vec<Keys>,
}

impl Saved {
    /// As que o Pier tira.
    fn taken(&self) -> impl Iterator<Item = &Keys> {
        self.original.iter().filter(|k| accel_of(k).is_some())
    }

    /// As que ficam com o KRunner (o Pier não sabe registrá-las).
    fn left(&self) -> Vec<Keys> {
        self.original.iter().filter(|k| accel_of(k).is_none()).cloned().collect()
    }
}

fn accel_of(keys: &Keys) -> Option<Accel> {
    let single = keys.iter().skip(1).all(|&k| k == 0);
    keys.first().filter(|_| single).and_then(|&key| Accel::from_qt(key))
}

/// Sem as sequências vazias.
fn used(mut keys: Vec<Keys>) -> Vec<Keys> {
    keys.retain(|k| k.iter().any(|&c| c != 0));
    keys
}

fn same(a: &[Keys], b: &[Keys]) -> bool {
    a.len() == b.len() && a.iter().all(|k| b.contains(k))
}

fn read(path: &Path) -> Option<Saved> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Tira do KRunner as teclas que o Pier sabe registrar e as devolve. `first`: ainda não foram
/// tomadas nesta execução; depois disso, o que o usuário der ao KRunner fica com ele.
fn take_from(daemon: &dyn Daemon, path: &Path, first: bool) -> Result<Vec<Accel>, String> {
    let current = used(daemon.keys().ok_or("KRunner is not available")?);
    let mut saved = read(path);
    // Vazio (ou só o que fica) é o que o próprio Pier deixou: nunca passa por cima do original.
    if current.iter().any(|k| accel_of(k).is_some()) && (first || saved.is_none()) {
        let new = Saved { original: current };
        let json = serde_json::to_vec(&new).map_err(|e| e.to_string())?;
        crate::util::write_atomic(path, json).map_err(|e| format!("could not save KRunner's keys: {e}"))?;
        let left = new.left();
        if !daemon.set_keys(&left).and_then(|()| daemon.keys()).is_some_and(|now| same(&used(now), &left)) {
            give_back_to(daemon, path);
            return Err("KRunner's keys could not be removed".into());
        }
        saved = Some(new);
    }
    let held = daemon.keys().map(used).unwrap_or_default();
    Ok(saved.map(|s| s.taken().filter(|k| !held.contains(k)).filter_map(accel_of).collect()).unwrap_or_default())
}

/// Devolve as teclas salvas, a não ser que o usuário tenha mexido nas do KRunner nesse meio-tempo.
/// Sem daemon, o arquivo fica para a próxima vez.
fn give_back_to(daemon: &dyn Daemon, path: &Path) {
    let Some(saved) = read(path) else { return };
    let Some(current) = daemon.keys().map(used) else { return };
    // Qualquer outra coisa é escolha do usuário (ou já é o original).
    if same(&current, &saved.left()) && daemon.set_keys(&saved.original).is_none() {
        return;
    }
    let _ = std::fs::remove_file(path);
}

struct Bus;

impl Daemon for Bus {
    fn keys(&self) -> Option<Vec<Keys>> {
        kglobalaccel::foreign_keys(COMPONENT, ACTION)
    }

    fn set_keys(&self, keys: &[Keys]) -> Option<()> {
        kglobalaccel::set_foreign_keys(COMPONENT, ACTION, keys)
    }
}

fn state_file() -> PathBuf {
    crate::util::data_dir().join("krunner-keys.json")
}

/// As trocas são uma de cada vez: a saída roda fora da thread dos atalhos.
static LOCK: Mutex<()> = Mutex::new(());
static HELD: AtomicBool = AtomicBool::new(false);

/// Há teclas do KRunner para devolver?
pub fn holding() -> bool {
    state_file().exists()
}

pub fn take() -> Result<Vec<Accel>, String> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // As ações que um Pier que caiu deixou seguram as mesmas teclas.
    kglobalaccel::clean_up_leftovers();
    let keys = take_from(&Bus, &state_file(), !HELD.load(Ordering::SeqCst))?;
    HELD.store(true, Ordering::SeqCst);
    Ok(keys)
}

/// Quem chama já soltou as teclas que o Pier registrou.
pub fn give_back() {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !holding() {
        return;
    }
    kglobalaccel::clean_up_leftovers();
    give_back_to(&Bus, &state_file());
    HELD.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Fake {
        keys: RefCell<Vec<Keys>>,
        /// O daemon aceita a chamada e não muda nada.
        stubborn: Cell<bool>,
        gone: Cell<bool>,
    }

    impl Daemon for Fake {
        fn keys(&self) -> Option<Vec<Keys>> {
            (!self.gone.get()).then(|| self.keys.borrow().clone())
        }
        fn set_keys(&self, keys: &[Keys]) -> Option<()> {
            if !self.stubborn.get() {
                *self.keys.borrow_mut() = keys.to_vec();
            }
            Some(())
        }
    }

    fn keys(text: &str) -> Keys {
        vec![text.parse::<Accel>().unwrap().qt(), 0, 0, 0]
    }

    const SEARCH: i32 = 0x0100_0092;

    /// Alt+Space, Alt+F2 e a tecla Search, como o Plasma vem.
    fn krunner() -> (Fake, Vec<Keys>) {
        let all = vec![vec![SEARCH, 0, 0, 0], keys("Alt+Space"), keys("Alt+F2")];
        (Fake { keys: RefCell::new(all.clone()), ..Fake::default() }, all)
    }

    fn file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("pier-krunner-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn texts(accels: &[Accel]) -> Vec<String> {
        let mut texts: Vec<_> = accels.iter().map(Accel::to_string).collect();
        texts.sort();
        texts
    }

    #[test]
    fn takes_what_it_can_register_and_gives_it_back() {
        let ((daemon, all), path) = (krunner(), file("take"));
        assert_eq!(texts(&take_from(&daemon, &path, true).unwrap()), ["Alt+F2", "Alt+Space"]);
        assert_eq!(*daemon.keys.borrow(), [vec![SEARCH, 0, 0, 0]]);
        // Outra sincronização não muda nada.
        assert_eq!(take_from(&daemon, &path, false).unwrap().len(), 2);
        give_back_to(&daemon, &path);
        assert_eq!(*daemon.keys.borrow(), all);
        assert!(!path.exists());
    }

    #[test]
    fn after_a_crash_the_emptied_keys_never_replace_the_saved_ones() {
        let ((daemon, all), path) = (krunner(), file("crash"));
        take_from(&daemon, &path, true).unwrap();
        // Próxima execução, com a opção ligada: nada muda no arquivo.
        assert_eq!(take_from(&daemon, &path, true).unwrap().len(), 2);
        // Com a opção desligada: devolve.
        give_back_to(&daemon, &path);
        assert_eq!(*daemon.keys.borrow(), all);
    }

    #[test]
    fn a_change_made_in_system_settings_is_respected() {
        let ((daemon, _), path) = (krunner(), file("changed"));
        take_from(&daemon, &path, true).unwrap();
        *daemon.keys.borrow_mut() = vec![keys("Alt+Space")];
        // Na mesma execução: a tecla devolvida ao KRunner fica com ele.
        assert_eq!(texts(&take_from(&daemon, &path, false).unwrap()), ["Alt+F2"]);
        assert_eq!(*daemon.keys.borrow(), [keys("Alt+Space")]);
        give_back_to(&daemon, &path);
        assert_eq!(*daemon.keys.borrow(), [keys("Alt+Space")]);
        assert!(!path.exists());
    }

    #[test]
    fn a_failure_leaves_krunner_with_its_keys() {
        let ((daemon, all), path) = (krunner(), file("fail"));
        daemon.stubborn.set(true);
        assert!(take_from(&daemon, &path, true).is_err());
        assert_eq!(*daemon.keys.borrow(), all);
        assert!(!path.exists());
    }

    #[test]
    fn without_a_daemon_the_saved_keys_wait() {
        let ((daemon, all), path) = (krunner(), file("gone"));
        take_from(&daemon, &path, true).unwrap();
        daemon.gone.set(true);
        give_back_to(&daemon, &path);
        assert!(path.exists());
        daemon.gone.set(false);
        give_back_to(&daemon, &path);
        assert_eq!(*daemon.keys.borrow(), all);
    }
}
