//! Alerta sonoro das sessões de IA: toca um som nativo de notificação do sistema quando uma sessão
//! passa a pedir permissão (ver `agent_sessions::start`). Os sons são os do próprio sistema, os
//! mesmos que mensageiros como WhatsApp e Discord usam, e não são embutidos no Pier.
//!
//! - Windows: eventos de som do registro (`Notification.*`), tocados por `PlaySoundW`; seguem o som
//!   que o usuário escolheu no Painel de Som.
//! - macOS: os sons de `/System/Library/Sounds`, tocados pelo `afplay`.
//! - Linux: os sons do tema freedesktop, pelo `canberra-gtk-play` ou, sem ele, pelo `paplay`.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::config::{Config, ConfigState};

/// Valor de `agent_alert_sound` com o alerta desligado.
pub const OFF: &str = "off";

/// Várias sessões pedindo permissão juntas tocam um som só.
const COOLDOWN: Duration = Duration::from_secs(3);

/// `(id, rótulo em português, rótulo em inglês)`. O primeiro é o escolhido ao ligar o alerta.
#[cfg(windows)]
const SOUNDS: &[(&str, &str, &str, &str)] = &[
    ("Notification.Default", "Notificação padrão", "Default notification", "Varsayılan bildirim"),
    ("Notification.IM", "Mensagem instantânea", "Instant message", "Anlık ileti"),
    ("Notification.Mail", "Novo e-mail", "New mail", "Yeni e-posta"),
    ("Notification.Reminder", "Lembrete", "Reminder", "Hatırlatıcı"),
    ("Notification.SMS", "Nova mensagem de texto", "New text message", "Yeni kısa mesaj"),
];

#[cfg(target_os = "macos")]
const SOUNDS: &[(&str, &str, &str, &str)] = &[
    ("Glass", "Glass", "Glass", "Glass"),
    ("Ping", "Ping", "Ping", "Ping"),
    ("Pop", "Pop", "Pop", "Pop"),
    ("Tink", "Tink", "Tink", "Tink"),
    ("Submarine", "Submarine", "Submarine", "Submarine"),
    ("Hero", "Hero", "Hero", "Hero"),
    ("Funk", "Funk", "Funk", "Funk"),
];

#[cfg(target_os = "linux")]
const SOUNDS: &[(&str, &str, &str, &str)] = &[
    ("message-new-instant", "Mensagem instantânea", "Instant message", "Anlık ileti"),
    ("message", "Mensagem", "Message", "İleti"),
    ("bell", "Sino", "Bell", "Zil"),
    ("complete", "Concluído", "Complete", "Tamamlandı"),
    ("dialog-information", "Informação", "Information", "Bilgi"),
];

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlertSound {
    pub id: &'static str,
    pub label: &'static str,
}

fn is_known(id: &str) -> bool {
    SOUNDS.iter().any(|(known, ..)| *known == id)
}

/// Um id de outro sistema (config importada) ou editado à mão vira o primeiro som daqui: o alerta
/// continua ligado.
pub fn normalize(id: String) -> String {
    if id == OFF || is_known(&id) { id } else { SOUNDS[0].0.into() }
}

/// O alerta só faz sentido com o widget ou o mascote das sessões na dock.
fn agents_shown(config: &Config) -> bool {
    config.claude_pet_enabled || config.widgets.iter().any(|w| w.kind == "ai-agents" && w.enabled)
}

/// `true` (e marca a hora) se o último som tocou há mais de `COOLDOWN`.
fn take_slot(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|at| now.duration_since(at) < COOLDOWN) {
        return false;
    }
    *last = Some(now);
    true
}

static LAST_PLAYED: Mutex<Option<Instant>> = Mutex::new(None);

/// Chamado quando alguma sessão acabou de pedir permissão.
pub fn on_permission_request(app: &AppHandle) {
    let state = app.state::<ConfigState>();
    let id = {
        let config = state.0.lock().unwrap();
        if config.agent_alert_sound == OFF || !agents_shown(&config) {
            return;
        }
        config.agent_alert_sound.clone()
    };
    if crate::system::do_not_disturb_on() {
        return;
    }
    if take_slot(&mut LAST_PLAYED.lock().unwrap(), Instant::now()) {
        play(&id);
    }
}

/// Toca numa thread própria: nenhum backend segura quem chamou.
fn play(id: &str) {
    let id = id.to_string();
    std::thread::spawn(move || {
        if let Err(e) = play_blocking(&id) {
            log::warn!("alert sound {id}: {e}");
        }
    });
}

#[cfg(windows)]
fn play_blocking(id: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT};

    // Síncrono (sem SND_ASYNC): a thread é nossa e o nome fica vivo até o som acabar.
    let alias = HSTRING::from(id);
    let ok = unsafe { PlaySoundW(&alias, HMODULE::default(), SND_ALIAS | SND_NODEFAULT) };
    if ok.as_bool() { Ok(()) } else { Err("PlaySound failed".into()) }
}

#[cfg(target_os = "macos")]
fn play_blocking(id: &str) -> Result<(), String> {
    let status = std::process::Command::new("afplay").arg(format!("/System/Library/Sounds/{id}.aiff")).status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("afplay exited with {status}")) }
}

#[cfg(target_os = "linux")]
fn play_blocking(id: &str) -> Result<(), String> {
    use std::process::Command;

    if Command::new("canberra-gtk-play").args(["-i", id]).status().is_ok_and(|s| s.success()) {
        return Ok(());
    }
    let status = Command::new("paplay")
        .arg(format!("/usr/share/sounds/freedesktop/stereo/{id}.oga"))
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("paplay exited with {status}")) }
}

#[tauri::command]
pub fn alert_sounds() -> Vec<AlertSound> {
    SOUNDS.iter().map(|&(id, pt, en, turkish)| AlertSound { id, label: crate::i18n::tr(pt, en, turkish) }).collect()
}

/// O "Testar" das configurações: toca mesmo com o alerta desligado ou o Não incomodar ligado.
#[tauri::command]
pub fn play_alert_sound(id: String) -> Result<(), String> {
    if !is_known(&id) {
        return Err(crate::i18n::tr("som desconhecido", "unknown sound", "bilinmeyen ses").into());
    }
    play(&id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_keeps_off_and_known_ids() {
        assert_eq!(normalize(OFF.into()), OFF);
        assert_eq!(normalize(SOUNDS[1].0.into()), SOUNDS[1].0);
    }

    #[test]
    fn normalize_maps_unknown_ids_to_the_first_sound() {
        assert_eq!(normalize("Some.Other.Os.Sound".into()), SOUNDS[0].0);
        assert_eq!(normalize(String::new()), SOUNDS[0].0);
    }

    #[test]
    fn cooldown_collapses_bursts() {
        let start = Instant::now();
        let mut last = None;
        assert!(take_slot(&mut last, start));
        assert!(!take_slot(&mut last, start + Duration::from_secs(1)));
        assert!(take_slot(&mut last, start + COOLDOWN));
    }

    #[test]
    fn alert_needs_the_widget_or_the_mascot() {
        let mut config = Config::default();
        config.claude_pet_enabled = false;
        for w in config.widgets.iter_mut().filter(|w| w.kind == "ai-agents") {
            w.enabled = false;
        }
        assert!(!agents_shown(&config));
        config.claude_pet_enabled = true;
        assert!(agents_shown(&config));
    }

    #[test]
    fn every_sound_has_labels() {
        assert!(!SOUNDS.is_empty());
        assert!(SOUNDS.iter().all(|(id, pt, en, turkish)| [id, pt, en, turkish].iter().all(|label| !label.is_empty())));
    }
}
