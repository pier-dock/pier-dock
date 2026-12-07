//! Centro de notificações no Windows: lê os toasts da Central de Notificações pela
//! `UserNotificationListener`. Dispensar tira de lá também; silenciar só esconde no Pier.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

use super::FeedRecord;
use crate::util::ErrStr;

/// Segundos entre 1601 (época do `DateTime` do WinRT) e 1970.
const UNIX_EPOCH_OFFSET: i64 = 11_644_473_600;

/// A última leitura (`None` dentro: acesso negado). Ler a Central leva mais de meio segundo, e cada
/// painel é uma janela nova: ele abre com esta e a atualização corre por trás.
static CACHE: Mutex<Option<Option<Vec<FeedRecord>>>> = Mutex::new(None);
static REFRESHING: AtomicBool = AtomicBool::new(false);
/// Sobe a cada dispensa: uma leitura que começou antes dela não pode trazer o item de volta.
static DISMISSALS: AtomicU64 = AtomicU64::new(0);

fn listener() -> windows::core::Result<Option<UserNotificationListener>> {
    let listener = UserNotificationListener::Current()?;
    let mut status = listener.GetAccessStatus()?;
    if status == UserNotificationListenerAccessStatus::Unspecified {
        status = listener.RequestAccessAsync()?.get()?;
    }
    Ok((status == UserNotificationListenerAccessStatus::Allowed).then_some(listener))
}

fn unix_seconds(ticks: i64) -> i64 {
    ticks / 10_000_000 - UNIX_EPOCH_OFFSET
}

/// A primeira linha do toast é o título; as outras, o corpo.
fn split_text(mut lines: Vec<String>) -> (String, String) {
    lines.retain(|line| !line.trim().is_empty());
    if lines.is_empty() {
        return Default::default();
    }
    let title = lines.remove(0);
    (title, lines.join("\n"))
}

fn text_lines(notification: &UserNotification) -> windows::core::Result<Vec<String>> {
    let binding = notification.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    Ok(binding.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string()).collect())
}

/// O ícone leva o AUMID no formato do AppsFolder: serve para desenhar e para abrir o app.
fn record(notification: &UserNotification) -> windows::core::Result<FeedRecord> {
    let info = notification.AppInfo()?;
    let app_id = info.AppUserModelId().map(|id| id.to_string()).unwrap_or_default();
    let icon = if app_id.is_empty() { String::new() } else { format!("shell:AppsFolder\\{app_id}") };
    let app = info.DisplayInfo()?.DisplayName()?.to_string();
    let (title, body) = split_text(text_lines(notification).unwrap_or_default());
    Ok(FeedRecord {
        id: notification.Id()?.into(),
        app,
        app_id,
        title,
        body,
        icon,
        received: unix_seconds(notification.CreationTime()?.UniversalTime),
        ..Default::default()
    })
}

/// Do mais antigo ao mais novo, a ordem que `group_records` espera.
fn records(listener: &UserNotificationListener) -> windows::core::Result<Vec<FeedRecord>> {
    let mut records: Vec<FeedRecord> =
        listener.GetNotificationsAsync(NotificationKinds::Toast)?.get()?.into_iter().filter_map(|n| record(&n).ok()).collect();
    records.sort_by_key(|r| r.received);
    Ok(records)
}

fn read() -> Result<Option<Vec<FeedRecord>>, String> {
    let before = DISMISSALS.load(Ordering::SeqCst);
    let fresh = match listener().err_str()? {
        Some(listener) => Some(records(&listener).err_str()?),
        None => None,
    };
    let mut cache = CACHE.lock().unwrap();
    if DISMISSALS.load(Ordering::SeqCst) == before {
        *cache = Some(fresh.clone());
    }
    Ok(fresh)
}

/// A leitura guardada, pedindo outra por trás; só a primeira de todas espera.
fn cached() -> Result<Option<Vec<FeedRecord>>, String> {
    let Some(cached) = CACHE.lock().unwrap().clone() else { return read() };
    if !REFRESHING.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            let _ = read();
            REFRESHING.store(false, Ordering::SeqCst);
        });
    }
    Ok(cached)
}

/// `None`: o sistema negou o acesso. Uma falha de leitura vira lista vazia, e a próxima tenta de novo.
pub fn current() -> Option<Vec<FeedRecord>> {
    cached().unwrap_or_else(|e| {
        log::warn!("não foi possível ler as notificações: {e}");
        Some(Vec::new())
    })
}

pub fn dismiss(ids: &[i64]) {
    let Ok(Some(listener)) = listener() else { return };
    for id in ids.iter().filter_map(|&id| u32::try_from(id).ok()) {
        // Já removida pelo usuário ou pelo próprio app: não há o que fazer.
        let _ = listener.RemoveNotification(id);
    }
    let mut cache = CACHE.lock().unwrap();
    DISMISSALS.fetch_add(1, Ordering::SeqCst);
    if let Some(Some(records)) = cache.as_mut() {
        records.retain(|r| !ids.contains(&r.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "smoke test: lê as notificações desta máquina"]
    fn reads_the_notification_center() {
        let records = read().unwrap().expect("sem acesso às notificações");
        println!(
            "items={} with_title={} with_app_id={}",
            records.len(),
            records.iter().filter(|r| !r.title.is_empty()).count(),
            records.iter().filter(|r| !r.app_id.is_empty()).count()
        );
    }

    #[test]
    fn first_line_is_the_title() {
        let lines = ["Ana", "", "Oi", "Tudo bem?"].map(String::from).to_vec();
        assert_eq!(split_text(lines), ("Ana".into(), "Oi\nTudo bem?".into()));
        assert_eq!(split_text(Vec::new()), (String::new(), String::new()));
    }

    #[test]
    fn converts_winrt_ticks_to_unix_seconds() {
        assert_eq!(unix_seconds(UNIX_EPOCH_OFFSET * 10_000_000 + 25_000_000), 2);
    }
}
