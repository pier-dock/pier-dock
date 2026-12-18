//! Idioma da interface: português, inglês ou turco. A config guarda "system", "pt", "en" ou "tr";
//! "system" segue o idioma do sistema (`pt` e `tr` pelo prefixo, inglês para todo o resto).

use std::sync::atomic::{AtomicU8, Ordering};

use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Wry};

use crate::config::ConfigState;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Pt,
    En,
    Tr,
}

impl Lang {
    pub fn t(self, pt: &'static str, en: &'static str, turkish: &'static str) -> &'static str {
        match self {
            Lang::Pt => pt,
            Lang::En => en,
            Lang::Tr => turkish,
        }
    }

    pub fn code(self) -> &'static str {
        self.t("pt", "en", "tr")
    }
}

fn from_locale(locale: &str) -> Lang {
    let locale = locale.to_lowercase();
    if locale.starts_with("pt") {
        Lang::Pt
    } else if locale.starts_with("tr") {
        Lang::Tr
    } else {
        Lang::En
    }
}

pub fn system() -> Lang {
    sys_locale::get_locale().map(|l| from_locale(&l)).unwrap_or(Lang::En)
}

pub fn resolve(setting: &str) -> Lang {
    match setting {
        "pt" => Lang::Pt,
        "en" => Lang::En,
        "tr" => Lang::Tr,
        _ => system(),
    }
}

/// O idioma atual para quem não tem o `AppHandle` (erros dos comandos, que o frontend mostra como
/// vêm). Acompanha a config: definido ao abrir e a cada troca de idioma.
static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn remember(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn tr(pt: &'static str, en: &'static str, turkish: &'static str) -> &'static str {
    let current = CURRENT.load(Ordering::Relaxed);
    let lang = [Lang::Pt, Lang::Tr].into_iter().find(|&lang| lang as u8 == current).unwrap_or(Lang::En);
    lang.t(pt, en, turkish)
}

pub fn current(app: &AppHandle) -> Lang {
    resolve(&app.state::<ConfigState>().0.lock().unwrap().language)
}

#[tauri::command]
pub fn system_language() -> &'static str {
    system().code()
}

/// Itens fixos do menu da bandeja, guardados para trocar o texto quando o idioma muda.
pub struct TrayItems {
    pub settings: MenuItem<Wry>,
    pub reload: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

pub fn settings_title(lang: Lang) -> &'static str {
    lang.t("Pier — Configurações", "Pier — Settings", "Pier — Ayarlar")
}

pub fn tray_labels(lang: Lang) -> [&'static str; 3] {
    let quit = if cfg!(windows) { lang.t("Restaurar taskbar e sair", "Restore taskbar and quit", "Görev çubuğunu geri getir ve çık") } else { lang.t("Sair", "Quit", "Çık") };
    [lang.t("Configurações", "Settings", "Ayarlar"), lang.t("Recarregar dock", "Reload dock", "Dock'u yeniden yükle"), quit]
}

/// Reaplica o idioma no que o Rust desenha: menu da bandeja e título da janela de configurações.
pub fn apply(app: &AppHandle) {
    let lang = current(app);
    remember(lang);
    if let Some(items) = app.try_state::<TrayItems>() {
        let [settings, reload, quit] = tray_labels(lang);
        let _ = items.settings.set_text(settings);
        let _ = items.reload.set_text(reload);
        let _ = items.quit.set_text(quit);
    }
    crate::updater::relabel(app);
    if let Some(window) = app.get_webview_window(crate::panels::SETTINGS_LABEL) {
        let _ = window.set_title(settings_title(lang));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_errors_follow_the_remembered_language() {
        remember(Lang::Pt);
        assert_eq!(tr("rede não encontrada", "network not found", "ağ bulunamadı"), "rede não encontrada");
        remember(Lang::En);
        assert_eq!(tr("rede não encontrada", "network not found", "ağ bulunamadı"), "network not found");
        remember(Lang::Tr);
        assert_eq!(tr("rede não encontrada", "network not found", "ağ bulunamadı"), "ağ bulunamadı");
    }

    #[test]
    fn locale_mapping() {
        assert_eq!(from_locale("pt-BR"), Lang::Pt);
        assert_eq!(from_locale("pt_PT"), Lang::Pt);
        assert_eq!(from_locale("en-US"), Lang::En);
        assert_eq!(from_locale("es-ES"), Lang::En);
        assert_eq!(from_locale("tr-TR"), Lang::Tr);
        assert_eq!(resolve("tr"), Lang::Tr);
        assert_eq!(resolve("pt"), Lang::Pt);
        assert_eq!(resolve("en"), Lang::En);
    }
}
