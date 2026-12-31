//! KDE Plasma: "esconder a barra" é pôr cada painel em ocultar automaticamente pelo scripting do
//! plasmashell. Os modos originais ficam em disco até serem devolvidos, para que sair ou um crash não
//! os percam. O Pier nunca remove um painel.
//!
//! Tudo roda numa thread própria: o plasmashell pode demorar, e no login pode nem estar de pé.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::dbus;

const SERVICE: &str = "org.kde.plasmashell";
const AUTOHIDE: &str = "autohide";
const RETRY: Duration = Duration::from_secs(2);
/// Quantas vezes insistir quando o plasmashell responde sem nenhum painel (ainda carregando).
const EMPTY_RETRIES: u32 = 15;
/// Quanto quem sai do Pier espera o plasmashell.
const WAIT: Duration = Duration::from_secs(3);

const LIST_SCRIPT: &str = "print(JSON.stringify(panels().map(function (p) { return { id: p.id, hiding: p.hiding }; })));";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Panel {
    id: u32,
    hiding: String,
}

#[derive(Debug, PartialEq)]
enum Failure {
    /// Vale tentar de novo.
    NotRunning,
    NoPanels,
    /// Widgets travados, política do administrador, erro no script ou no disco.
    Refused(String),
}

trait Shell {
    fn evaluate(&self, script: &str) -> Result<String, Failure>;
}

struct Plasmashell;

fn has_owner() -> bool {
    dbus::session()
        .and_then(|conn| dbus::proxy(conn, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus"))
        .and_then(|bus| bus.call::<_, _, bool>("NameHasOwner", &(SERVICE,)).ok())
        .unwrap_or(false)
}

impl Shell for Plasmashell {
    fn evaluate(&self, script: &str) -> Result<String, Failure> {
        if !has_owner() {
            return Err(Failure::NotRunning);
        }
        let shell = dbus::session()
            .and_then(|conn| dbus::proxy(conn, SERVICE, "/PlasmaShell", "org.kde.PlasmaShell"))
            .ok_or(Failure::NotRunning)?;
        shell.call("evaluateScript", &(script,)).map_err(|e| match e {
            // `Failed` é a recusa do plasmashell; o resto é ele saindo ou ainda subindo.
            zbus::Error::MethodError(name, message, _) if name.as_str() == "org.freedesktop.DBus.Error.Failed" => {
                Failure::Refused(message.unwrap_or_default())
            }
            _ => Failure::NotRunning,
        })
    }
}

fn parse_panels(output: &str) -> Result<Vec<Panel>, Failure> {
    output
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str(line.trim()).ok())
        .ok_or_else(|| Failure::Refused(format!("unexpected answer: {output}")))
}

fn list(shell: &dyn Shell) -> Result<Vec<Panel>, Failure> {
    let panels = parse_panels(&shell.evaluate(LIST_SCRIPT)?)?;
    if panels.is_empty() {
        return Err(Failure::NoPanels);
    }
    Ok(panels)
}

/// O `Panel::hiding()` do Plasma responde "none" também para "windowsgobelow"; o `plasmashellrc` é o
/// único lugar que distingue os dois.
fn windows_go_below(rc: &str, id: u32) -> bool {
    let header = format!("[PlasmaViews][Panel {id}]");
    rc.lines()
        .map(str::trim)
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .any(|line| line == "panelVisibility=3")
}

/// O que guardar antes de esconder. Um painel em "autohide" que já estava salvo mantém o modo salvo:
/// o "autohide" é o do próprio Pier. Qualquer outro modo é escolha do usuário e vale o atual.
fn merge(saved: &[Panel], current: Vec<Panel>) -> Vec<Panel> {
    current
        .into_iter()
        .map(|panel| match saved.iter().find(|s| s.id == panel.id) {
            Some(original) if panel.hiding == AUTOHIDE => original.clone(),
            _ => panel,
        })
        .collect()
}

fn hide_script(panels: &[Panel]) -> String {
    let ids: Vec<u32> = panels.iter().map(|p| p.id).collect();
    format!("var ids = {}; panels().forEach(function (p) {{ if (ids.indexOf(p.id) >= 0) p.hiding = \"{AUTOHIDE}\"; }});", serde_json::json!(ids))
}

/// Só mexe no que continua em "autohide": quem o usuário mudou nesse meio tempo fica como está.
fn restore_script(saved: &[Panel]) -> String {
    let modes: BTreeMap<u32, &str> = saved.iter().map(|p| (p.id, p.hiding.as_str())).collect();
    format!("var saved = {}; panels().forEach(function (p) {{ if (saved[p.id] && p.hiding === \"{AUTOHIDE}\") p.hiding = saved[p.id]; }});", serde_json::json!(modes))
}

fn load(path: &Path) -> Vec<Panel> {
    std::fs::read_to_string(path).ok().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
}

/// Troca o arquivo de uma vez: um corte no meio não deixa os originais pela metade.
fn save(path: &Path, panels: &[Panel]) -> Result<(), Failure> {
    let temp = path.with_extension("json.tmp");
    let json = serde_json::to_string(panels).map_err(|e| Failure::Refused(e.to_string()))?;
    std::fs::write(&temp, json).and_then(|()| std::fs::rename(&temp, path)).map_err(|e| Failure::Refused(e.to_string()))
}

fn hide_panels(shell: &dyn Shell, path: &Path, rc: &str) -> Result<(), Failure> {
    let mut current = list(shell)?;
    for panel in current.iter_mut().filter(|p| p.hiding == "none" && windows_go_below(rc, p.id)) {
        panel.hiding = "windowsgobelow".into();
    }
    let next = merge(&load(path), current);
    // Sem os originais no disco, nenhum painel é tocado.
    save(path, &next)?;
    shell.evaluate(&hide_script(&next)).map(drop)
}

fn restore_panels(shell: &dyn Shell, path: &Path) -> Result<(), Failure> {
    let saved = load(path);
    if saved.is_empty() {
        return Ok(());
    }
    // Sem painéis o plasmashell ainda está carregando: apagar o arquivo agora perderia os originais.
    list(shell)?;
    shell.evaluate(&restore_script(&saved))?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Hide,
    Restore,
}

enum Message {
    Run(Job),
    /// Responde depois que os pedidos anteriores foram tentados uma vez.
    Wait(Sender<()>),
}

static QUEUE: OnceLock<Sender<Message>> = OnceLock::new();
/// "ok", "waiting" (vai tentar de novo) ou "failed".
static STATUS: Mutex<&'static str> = Mutex::new("ok");

fn state_path() -> PathBuf {
    crate::util::data_dir().join("plasma-panels.json")
}

fn run(job: Job) -> Result<(), Failure> {
    match job {
        Job::Hide => {
            let rc = dirs::config_dir().and_then(|d| std::fs::read_to_string(d.join("plasmashellrc")).ok()).unwrap_or_default();
            hide_panels(&Plasmashell, &state_path(), &rc)
        }
        Job::Restore => restore_panels(&Plasmashell, &state_path()),
    }
}

/// O estado depois de uma tentativa e se o pedido continua na fila.
fn after(result: &Result<(), Failure>, attempts: u32) -> (&'static str, bool) {
    match result {
        Ok(()) => ("ok", false),
        Err(Failure::NotRunning) => ("waiting", true),
        Err(Failure::NoPanels) if attempts < EMPTY_RETRIES => ("waiting", true),
        Err(Failure::NoPanels) => ("ok", false),
        Err(Failure::Refused(_)) => ("failed", false),
    }
}

fn work(queue: Receiver<Message>) {
    let mut pending: Option<(Job, u32)> = None;
    loop {
        let message = match pending {
            Some(_) => queue.recv_timeout(RETRY),
            None => queue.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match message {
            Ok(Message::Run(job)) => pending = Some((job, 0)),
            Ok(Message::Wait(done)) => {
                let _ = done.send(());
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some((job, attempts)) = pending else { continue };
        let result = run(job);
        if let Err(Failure::Refused(message)) = &result {
            log::warn!("plasmashell didn't change the panels: {message}");
        }
        let (status, retry) = after(&result, attempts);
        *STATUS.lock().unwrap() = status;
        pending = retry.then_some((job, attempts + 1));
    }
}

fn send(job: Job) {
    if !super::is_kde() {
        return;
    }
    let queue = QUEUE.get_or_init(|| {
        let (sender, receiver) = channel();
        std::thread::spawn(move || work(receiver));
        sender
    });
    let _ = queue.send(Message::Run(job));
}

pub fn hide() {
    send(Job::Hide);
}

pub fn restore() {
    send(Job::Restore);
}

/// Espera os pedidos feitos até aqui, com limite: quem vai encerrar o processo precisa disso.
pub fn wait() -> bool {
    let Some(queue) = QUEUE.get() else { return true };
    let (done, finished) = channel();
    queue.send(Message::Wait(done)).is_ok() && finished.recv_timeout(WAIT).is_ok()
}

/// Como ficou o último pedido, depois de esperá-lo.
pub fn status() -> &'static str {
    if wait() {
        *STATUS.lock().unwrap()
    } else {
        "waiting"
    }
}

/// Há um Plasma para esconder os painéis?
pub fn available() -> bool {
    super::is_kde() && has_owner()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn panel(id: u32, hiding: &str) -> Panel {
        Panel { id, hiding: hiding.into() }
    }

    /// Um plasmashell de mentira: lista os painéis e aplica os dois scripts de escrita.
    #[derive(Default)]
    struct Fake {
        panels: RefCell<Vec<Panel>>,
        failure: RefCell<Option<Failure>>,
        scripts: RefCell<Vec<String>>,
    }

    impl Fake {
        fn with(panels: &[Panel]) -> Self {
            Fake { panels: RefCell::new(panels.to_vec()), ..Fake::default() }
        }

        fn modes(&self) -> Vec<Panel> {
            self.panels.borrow().clone()
        }
    }

    impl Shell for Fake {
        fn evaluate(&self, script: &str) -> Result<String, Failure> {
            if let Some(failure) = self.failure.borrow_mut().take() {
                return Err(failure);
            }
            self.scripts.borrow_mut().push(script.to_string());
            if script == LIST_SCRIPT {
                return Ok(serde_json::to_string(&*self.panels.borrow()).unwrap());
            }
            let value = |prefix: &str| script.strip_prefix(prefix).and_then(|s| s.split_once("; panels()")).map(|(v, _)| v.to_string());
            let mut panels = self.panels.borrow_mut();
            if let Some(ids) = value("var ids = ") {
                let ids: Vec<u32> = serde_json::from_str(&ids).unwrap();
                panels.iter_mut().filter(|p| ids.contains(&p.id)).for_each(|p| p.hiding = AUTOHIDE.into());
            } else {
                let saved: BTreeMap<u32, String> = serde_json::from_str(&value("var saved = ").unwrap()).unwrap();
                for p in panels.iter_mut().filter(|p| p.hiding == AUTOHIDE) {
                    if let Some(mode) = saved.get(&p.id) {
                        p.hiding = mode.clone();
                    }
                }
            }
            Ok(String::new())
        }
    }

    fn file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pier-plasma-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("plasma-panels.json")
    }

    #[test]
    fn scripts_usam_ids_e_modos_como_json() {
        let panels = [panel(2, "none"), panel(7, "dodgewindows")];
        assert!(hide_script(&panels).starts_with("var ids = [2,7]; "));
        assert!(hide_script(&panels).contains("p.hiding = \"autohide\""));
        assert!(restore_script(&panels).starts_with(r#"var saved = {"2":"none","7":"dodgewindows"}; "#));
        assert!(restore_script(&panels).contains("p.hiding === \"autohide\""));
    }

    #[test]
    fn le_a_resposta_mesmo_com_avisos_antes() {
        let answer = "um aviso\n[{\"id\":3,\"hiding\":\"none\"}]";
        assert_eq!(parse_panels(answer), Ok(vec![panel(3, "none")]));
        assert_eq!(parse_panels("[]"), Ok(vec![]));
        assert!(matches!(parse_panels("TypeError"), Err(Failure::Refused(_))));
        assert!(matches!(parse_panels(""), Err(Failure::Refused(_))));
    }

    #[test]
    fn acha_o_windows_go_below_so_no_painel_certo() {
        let rc = "[PlasmaViews][Panel 2]\nfloating=1\npanelVisibility=3\n\n[PlasmaViews][Panel 2][Defaults]\nthickness=44\n\n[PlasmaViews][Panel 7]\npanelVisibility=0\n";
        assert!(windows_go_below(rc, 2));
        assert!(!windows_go_below(rc, 7));
        assert!(!windows_go_below(rc, 9));
        assert!(!windows_go_below("", 2));
    }

    #[test]
    fn esconde_salva_e_devolve() {
        let path = file("roundtrip");
        let original = [panel(2, "none"), panel(7, "dodgewindows")];
        let shell = Fake::with(&original);
        hide_panels(&shell, &path, "").unwrap();
        assert_eq!(shell.modes(), [panel(2, "autohide"), panel(7, "autohide")]);
        assert_eq!(load(&path), original);
        restore_panels(&shell, &path).unwrap();
        assert_eq!(shell.modes(), original);
        assert!(!path.exists());
    }

    #[test]
    fn windows_go_below_nao_se_perde() {
        let path = file("below");
        let shell = Fake::with(&[panel(2, "none")]);
        hide_panels(&shell, &path, "[PlasmaViews][Panel 2]\npanelVisibility=3\n").unwrap();
        restore_panels(&shell, &path).unwrap();
        assert_eq!(shell.modes(), [panel(2, "windowsgobelow")]);
    }

    #[test]
    fn depois_de_um_crash_o_autohide_do_pier_nao_vira_o_original() {
        let path = file("crash");
        let shell = Fake::with(&[panel(2, "none")]);
        hide_panels(&shell, &path, "").unwrap();
        // O Pier morreu sem devolver e abriu de novo, duas vezes.
        hide_panels(&shell, &path, "").unwrap();
        hide_panels(&shell, &path, "").unwrap();
        assert_eq!(load(&path), [panel(2, "none")]);
        restore_panels(&shell, &path).unwrap();
        assert_eq!(shell.modes(), [panel(2, "none")]);
    }

    #[test]
    fn respeita_paineis_adicionados_removidos_e_mudados() {
        let path = file("changes");
        let shell = Fake::with(&[panel(2, "none"), panel(3, "none"), panel(4, "none")]);
        hide_panels(&shell, &path, "").unwrap();
        // O usuário removeu o 3, mudou o 4 e criou o 9.
        *shell.panels.borrow_mut() = vec![panel(2, "autohide"), panel(4, "dodgewindows"), panel(9, "none")];
        restore_panels(&shell, &path).unwrap();
        assert_eq!(shell.modes(), [panel(2, "none"), panel(4, "dodgewindows"), panel(9, "none")]);

        hide_panels(&shell, &path, "").unwrap();
        assert_eq!(load(&path), [panel(2, "none"), panel(4, "dodgewindows"), panel(9, "none")]);
    }

    #[test]
    fn falhas_nao_tocam_os_paineis_nem_apagam_o_salvo() {
        let path = file("failures");
        let shell = Fake::with(&[panel(2, "none")]);
        *shell.failure.borrow_mut() = Some(Failure::Refused("Widgets are locked".into()));
        assert!(matches!(hide_panels(&shell, &path, ""), Err(Failure::Refused(_))));
        assert!(!path.exists());
        assert_eq!(shell.modes(), [panel(2, "none")]);

        hide_panels(&shell, &path, "").unwrap();
        *shell.failure.borrow_mut() = Some(Failure::NotRunning);
        assert_eq!(restore_panels(&shell, &path), Err(Failure::NotRunning));
        assert_eq!(load(&path), [panel(2, "none")]);

        // Plasmashell subindo: nenhum painel ainda.
        let starting = Fake::default();
        assert_eq!(restore_panels(&starting, &path), Err(Failure::NoPanels));
        assert_eq!(hide_panels(&starting, &path, ""), Err(Failure::NoPanels));
        assert_eq!(load(&path), [panel(2, "none")]);
    }

    #[test]
    fn sem_arquivo_nao_ha_o_que_devolver() {
        let shell = Fake::default();
        assert_eq!(restore_panels(&shell, &file("nothing")), Ok(()));
        assert!(shell.scripts.borrow().is_empty());
    }

    #[test]
    fn sem_os_originais_no_disco_nao_esconde() {
        let path = file("readonly").join("missing").join("plasma-panels.json");
        let shell = Fake::with(&[panel(2, "none")]);
        assert!(matches!(hide_panels(&shell, &path, ""), Err(Failure::Refused(_))));
        assert_eq!(shell.modes(), [panel(2, "none")]);
    }

    #[test]
    fn so_insiste_no_que_pode_mudar() {
        assert_eq!(after(&Ok(()), 0), ("ok", false));
        assert_eq!(after(&Err(Failure::NotRunning), 1000), ("waiting", true));
        assert_eq!(after(&Err(Failure::NoPanels), 0), ("waiting", true));
        assert_eq!(after(&Err(Failure::NoPanels), EMPTY_RETRIES), ("ok", false));
        assert_eq!(after(&Err(Failure::Refused(String::new())), 0), ("failed", false));
    }
}
