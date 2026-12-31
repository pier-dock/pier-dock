//! Infraestrutura específica de cada sistema, compartilhada pelos módulos de features, e o que o
//! frontend precisa saber sobre o sistema (`platform_info`).

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;

use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    /// "windows", "linux" ou "macos".
    pub os: &'static str,
    /// "ok", "needs-extension", "needs-relogin", "needs-accessibility" ou "unsupported".
    pub window_list: &'static str,
    /// Dá para esconder a barra nativa (taskbar, Dash do GNOME, Dock do macOS)?
    pub hide_native: bool,
    /// No Linux, "gnome", "kde", "hyprland" ou "other"; nos outros sistemas, "other".
    pub desktop: &'static str,
    /// Os atalhos Ctrl+Alt+1..9 funcionam?
    pub shortcuts: bool,
    /// O sistema desenha o vidro (blur atrás da janela)? Sem ele o material é sempre sólido.
    pub glass: bool,
    /// A extensão do GNOME carregada é antiga e não desenha o vidro; atualizar e entrar de novo.
    pub glass_needs_extension: bool,
    /// O vidro é o Liquid Glass do macOS 26, que já vem fosco: a página quase não tinge por cima.
    pub liquid_glass: bool,
    /// Dá para ler o cursor em qualquer monitor (a dock pode seguir o cursor)?
    pub follow_cursor: bool,
    /// Os menus nativos precisam de uma posição na janela que os abre (Hyprland).
    pub anchor_menus: bool,
    /// A área reservada acompanha a dock fora do monitor principal? Falso só com a extensão do
    /// GNOME anterior à versão 4.
    pub reserve_any_monitor: bool,
    pub fullscreen_per_monitor: bool,
}

#[tauri::command]
pub async fn platform_info(window: tauri::WebviewWindow) -> Result<PlatformInfo, String> {
    #[allow(unused_mut)]
    let mut info = tauri::async_runtime::spawn_blocking(info).await.map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if matches!(window.label(), crate::panels::SETTINGS_LABEL | crate::panels::WHATS_NEW_LABEL) && !crate::panels::mica_applied() {
        info.glass = false;
    }
    let _ = window;
    Ok(info)
}

#[cfg(windows)]
fn info() -> PlatformInfo {
    PlatformInfo { os: "windows", window_list: "ok", hide_native: true, desktop: "other", shortcuts: true, glass: crate::backdrop::supported(), glass_needs_extension: false, liquid_glass: false, follow_cursor: true, anchor_menus: false, reserve_any_monitor: true, fullscreen_per_monitor: true }
}

#[cfg(target_os = "linux")]
fn info() -> PlatformInfo {
    linux::info()
}

#[cfg(target_os = "macos")]
fn info() -> PlatformInfo {
    macos::info()
}

/// Como ficou o último pedido para esconder ou devolver os painéis do Plasma: "ok", "waiting" (o
/// plasmashell ainda não respondeu) ou "failed".
#[tauri::command]
pub async fn panel_status() -> Result<&'static str, String> {
    #[cfg(target_os = "linux")]
    return tauri::async_runtime::spawn_blocking(linux::plasma_panel::status).await.map_err(|e| e.to_string());
    #[cfg(not(target_os = "linux"))]
    Ok("ok")
}

/// Ações de configuração do sistema pedidas pela tela de configurações: instalar a extensão do
/// GNOME (`install-extension`) ou pedir a permissão de Acessibilidade do macOS
/// (`request-accessibility`).
#[tauri::command]
pub async fn platform_setup(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || setup(&action)).await.map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn setup(action: &str) -> Result<(), String> {
    Err(format!("ação não suportada no Windows: {action}"))
}

#[cfg(target_os = "linux")]
fn setup(action: &str) -> Result<(), String> {
    match action {
        "install-extension" => linux::gnome_shell::install_extension(),
        _ => Err(format!("ação não suportada no Linux: {action}")),
    }
}

#[cfg(target_os = "macos")]
fn setup(action: &str) -> Result<(), String> {
    match action {
        "request-accessibility" => {
            macos::ax::request_trust();
            Ok(())
        }
        _ => Err(format!("ação não suportada no macOS: {action}")),
    }
}

/// SIGINT/SIGTERM/SIGHUP: roda `cleanup` (restaurar a barra nativa) e encerra.
#[cfg(unix)]
pub fn on_terminate(cleanup: fn()) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGINT, SIGTERM, SIGHUP]) else { return };
    std::thread::spawn(move || {
        if let Some(signal) = signals.forever().next() {
            cleanup();
            // Sem os destrutores de `std::process::exit`: a thread principal ainda desenha, e desmontar
            // o driver de vídeo embaixo dela derrubava o processo.
            signal_hook::low_level::exit(128 + signal);
        }
    });
}
