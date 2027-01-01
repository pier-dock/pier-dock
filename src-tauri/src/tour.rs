//! Tour do primeiro uso. A janela de configurações conduz; aqui fica o passo atual, para a dock
//! acompanhar, e o que precisa do sistema: manter a dock à mostra e o balão dela clicável.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TourView {
    pub stop: String,
    /// A dock fica à mostra neste passo, mesmo com "ocultar automaticamente".
    pub hold: bool,
    pub step: u32,
    pub steps: u32,
    /// App ou widget que acabou de entrar na dock.
    pub item: Option<String>,
}

static VIEW: Mutex<Option<TourView>> = Mutex::new(None);

#[tauri::command]
pub fn tour_set(app: AppHandle, view: Option<TourView>) {
    crate::dock_window::set_tour_hold(&app, view.as_ref().is_some_and(|v| v.hold));
    *VIEW.lock().unwrap() = view.clone();
    let _ = app.emit("tour", view);
}

#[tauri::command]
pub fn tour_get() -> Option<TourView> {
    VIEW.lock().unwrap().clone()
}

/// Um botão ou gesto na dock, repassado a quem conduz o tour.
#[tauri::command]
pub fn tour_action(app: AppHandle, action: String) {
    let _ = app.emit_to(crate::panels::SETTINGS_LABEL, "tour-action", action);
}

/// A janela de configurações fechou: o tour acaba junto.
pub fn end(app: &AppHandle) {
    if VIEW.lock().unwrap().is_some() {
        tour_set(app.clone(), None);
    }
}
