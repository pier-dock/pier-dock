#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_usage;
mod alert_sound;
mod apps;
mod audio;
mod backdrop;
mod calendar;
mod agent_sessions;
mod config;
mod dev_repo;
mod git_status;
mod dock_window;
mod extra_dock;
mod github;
mod i18n;
mod icons;
mod keyboard;
mod launcher_search;
mod market;
mod notes;
mod media;
#[cfg(windows)]
mod notifications;
mod notification_center;
mod panels;
mod permissions;
mod pipeline;
mod platform;
mod pokemon;
mod pomodoro;
mod ports;
mod power;
mod report;
mod shortcuts;
mod system;
mod taskbar;
mod tour;
mod updater;
mod usage;
mod util;
mod weather;
mod whats_new;
mod wifi;
mod windows_list;

use std::sync::Mutex;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_global_shortcut::ShortcutState;

fn quit(app: &AppHandle) {
    taskbar::restore();
    app.exit(0);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    quit(&app);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let [settings_label, reload_label, quit_label] = i18n::tray_labels(i18n::current(app));
    let settings = MenuItem::with_id(app, "settings", settings_label, true, None::<&str>)?;
    let reload = MenuItem::with_id(app, "reload", reload_label, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &reload, &separator, &quit_item])?;

    let tray = TrayIconBuilder::with_id("main")
        .tooltip("Pier")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => {
                let _ = panels::open_settings_window(app);
            }
            "reload" => {
                if let Some(dock) = app.get_webview_window(dock_window::DOCK_LABEL) {
                    let _ = dock.eval("location.reload()");
                }
            }
            "quit" => quit(app),
            updater::MENU_ID => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = updater::install_update(app).await {
                        log::error!("falha ao instalar a atualização: {e}");
                    }
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let _ = panels::open_settings_window(tray.app_handle());
            }
        });
    // Monocromático: no macOS como imagem-modelo (o sistema pinta na cor da barra de menus).
    #[cfg(target_os = "macos")]
    let tray = tray.icon(Image::from_bytes(include_bytes!("../icons/tray-template.png"))?).icon_as_template(true);
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?);
    tray.build(app)?;
    app.manage(updater::TrayMenu(menu));
    app.manage(i18n::TrayItems { settings, reload, quit: quit_item });
    Ok(())
}

/// O WinDock registrava o início automático com o nome dele, apontando para o executável antigo:
/// troca esse registro pelo do Pier.
fn migrate_autostart(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let mut builder = auto_launch::AutoLaunchBuilder::new();
    builder.set_app_name("WinDock").set_app_path(&exe.display().to_string());
    #[cfg(target_os = "macos")]
    builder.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
    let Ok(legacy) = builder.build() else { return };
    if legacy.is_enabled().unwrap_or(false) && legacy.disable().is_ok() {
        let _ = app.autolaunch().enable();
    }
}

/// O início automático guarda o caminho do executável de quando foi ligado (o do `tauri dev`, por
/// exemplo): a versão instalada o atualiza para o próprio caminho.
#[cfg(not(debug_assertions))]
fn refresh_autostart(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    let autolaunch = app.autolaunch();
    if autolaunch.is_enabled().unwrap_or(false) {
        let _ = autolaunch.enable();
    }
}

// Login launches the AppImage directly, without the installer's wrapper.
fn autostart_args() -> Option<Vec<&'static str>> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some() {
        return Some(vec!["--appimage-extract-and-run"]);
    }
    None
}

fn main() {
    #[cfg(target_os = "linux")]
    platform::linux::prepare_env();
    // Rodando como AppImage, o Pier se cadastra no menu na primeira execução.
    #[cfg(target_os = "linux")]
    platform::linux::desktop_integration::install_if_needed();
    if std::env::args().any(|a| a == "--restore-taskbar") {
        taskbar::restore();
        #[cfg(target_os = "linux")]
        taskbar::wait();
        return;
    }
    #[cfg(windows)]
    if let Some(pid) = std::env::args().skip_while(|a| a != "--guard-taskbar").nth(1).and_then(|p| p.parse().ok()) {
        taskbar::run_guardian(pid);
        return;
    }
    taskbar::install_crash_guards();

    let shortcut_plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|_app, shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                shortcuts::plugin_pressed(shortcut);
            }
        })
        .build();

    let (config, config_issue) = config::load_first_run_aware();
    i18n::remember(i18n::resolve(&config.language));
    let app = tauri::Builder::default()
        .plugin(report::log_plugin())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = panels::open_settings_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, autostart_args()))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(shortcut_plugin)
        .manage(config::ConfigState(Mutex::new(config)))
        .manage(updater::UpdateState::default())
        .on_window_event(|window, event| {
            // Fechada no meio de uma gravação, as configurações não podem deixar os atalhos soltos.
            if window.label() == panels::SETTINGS_LABEL && matches!(event, tauri::WindowEvent::Destroyed) {
                shortcuts::resume();
            }
        })
        .invoke_handler(tauri::generate_handler![
            quit_app,
            shortcuts::shortcut_status,
            shortcuts::krunner_status,
            shortcuts::suspend_shortcuts,
            config::get_config,
            config::save_config,
            config::export_config,
            config::import_config,
            config::reset_config,
            config::first_run,
            tour::tour_set,
            tour::tour_get,
            tour::tour_action,
            dock_window::set_tour_rect,
            dock_window::set_dock_layout,
            dock_window::set_hit_rect,
            dock_window::set_pet_rect,
            pokemon::pokemon_list,
            pokemon::pokemon_sprite,
            dock_window::set_preview_glass,
            dock_window::window_visible,
            dock_window::set_dock_hover,
            dock_window::list_monitors,
            extra_dock::extra_dock_monitor,
            windows_list::get_windows,
            windows_list::toggle_app_windows,
            windows_list::activate_window,
            windows_list::close_windows,
            windows_list::toggle_desktop,
            windows_list::window_thumbnail,
            apps::list_installed_apps,
            apps::launch_app,
            launcher_search::settings_pages,
            launcher_search::is_command,
            launcher_search::run_command,
            apps::resolve_app_path,
            icons::get_icon,
            media::media_state,
            media::media_thumbnail,
            media::media_control,
            notification_center::notification_center,
            notification_center::notification_dismiss,
            notification_center::notification_dismiss_many,
            notification_center::notification_clear,
            notification_center::notification_mute,
            notification_center::notification_app_settings,
            system::system_status,
            power::power_profiles,
            power::set_power_profile,
            system::get_volume,
            system::set_volume,
            system::open_shell,
            system::open_tray,
            keyboard::keyboard_layouts,
            keyboard::set_keyboard_layout,
            system::bluetooth_status,
            system::set_bluetooth,
            system::do_not_disturb_status,
            alert_sound::alert_sounds,
            alert_sound::play_alert_sound,
            system::set_do_not_disturb,
            system::bluetooth_connect,
            system::bluetooth_disconnect,
            audio::audio_status,
            audio::set_output_device,
            audio::set_app_volume,
            audio::set_app_output,
            wifi::wifi_status,
            wifi::wifi_scan,
            wifi::wifi_set_enabled,
            wifi::wifi_connect,
            wifi::wifi_disconnect,
            wifi::wifi_request_permission,
            github::github_fetch,
            github::github_cached,
            github::github_auth_status,
            github::github_set_token,
            weather::weather_fetch,
            weather::weather_cached,
            weather::weather_search,
            market::market_fetch,
            market::market_cached,
            market::market_token_status,
            market::market_set_token,
            notes::notes_list,
            notes::notes_save,
            notes::notes_delete,
            pomodoro::pomodoro_state,
            pomodoro::pomodoro_control,
            usage::system_usage,
            usage::top_apps_usage,
            usage::quit_app_processes,
            git_status::git_overview,
            git_status::pick_dev_repos,
            git_status::open_dev_repo,
            ports::local_ports,
            ports::open_local_port,
            ports::stop_local_port,
            pipeline::pipeline_status,
            pipeline::open_pipeline_run,
            calendar::calendar_fetch,
            calendar::calendar_cached,
            calendar::calendar_set_url,
            ai_usage::ai_usage,
            ai_usage::ai_usage_cached,
            ai_usage::ai_providers,
            agent_sessions::get_agent_sessions,
            agent_sessions::focus_agent_session,
            agent_sessions::agent_integrations,
            agent_sessions::install_agent_integration,
            agent_sessions::uninstall_agent_integration,
            panels::open_panel,
            panels::close_panel,
            panels::focus_panel,
            panels::open_settings,
            panels::open_whats_new,
            platform::platform_info,
            i18n::system_language,
            platform::platform_setup,
            platform::panel_status,
            permissions::permissions,
            permissions::permission_action,
            updater::check_update,
            updater::install_update,
            updater::pending_update,
            report::report_environment,
            report::recent_logs,
            report::report_issue,
        ])
        .setup(move |app| {
            if let Some(issue) = &config_issue {
                log::error!("{issue}");
            }
            // Sem ícone no Dock nem barra de menus: a dock é o app.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            let (hide_taskbar, auto_hide, blur, dock_position, dock_monitor) = {
                let config = app.state::<config::ConfigState>();
                let config = config.0.lock().unwrap();
                (config.hide_taskbar, config.auto_hide.clone(), config.blur(), config.dock_position.clone(), config.dock_monitor.clone())
            };
            dock_window::init_auto_hide(&auto_hide);
            dock_window::init_position(&dock_position);
            dock_window::init_monitor(&dock_monitor);
            backdrop::init_blur(blur);
            if hide_taskbar {
                taskbar::hide();
            }
            // O Dock que um crash no meio do tour deixou escondido. No primeiro uso o tour já o esconde
            // de novo, e os valores originais seguem salvos.
            #[cfg(target_os = "macos")]
            if !hide_taskbar && !config::first_run() {
                taskbar::restore();
            }
            // Painéis do Plasma que um crash deixou escondidos, com a opção já desligada.
            #[cfg(target_os = "linux")]
            if !hide_taskbar {
                platform::linux::plasma_panel::restore();
            }
            #[cfg(windows)]
            {
                let restart_handle = handle.clone();
                taskbar::start_watchdog(move || {
                    dock_window::reregister(&restart_handle);
                    extra_dock::reregister_all(&restart_handle);
                });
            }

            if let Some(dock) = app.get_webview_window(dock_window::DOCK_LABEL) {
                dock_window::init(&dock);
            }
            if config::first_run() {
                dock_window::set_tour_hold(&handle, true);
                if panels::open_settings_window(&handle).is_err() {
                    dock_window::set_tour_hold(&handle, false);
                }
            }
            dock_window::start_monitor_watch(handle.clone());
            extra_dock::sync_from_setting(&handle, &dock_monitor);
            // O painel não recebe foco no macOS (o app nunca fica ativo), então "perder o foco" não
            // serve para fechá-lo.
            #[cfg(target_os = "macos")]
            {
                let panel_handle = handle.clone();
                platform::macos::events::on_click_outside(move || {
                    panels::close_open_panel(&panel_handle);
                });
            }
            windows_list::start(handle.clone());
            #[cfg(windows)]
            notifications::start();
            agent_sessions::start(handle.clone());
            media::start(handle.clone());
            #[cfg(target_os = "macos")]
            audio::start();
            pomodoro::start(handle.clone());
            usage::start();
            migrate_autostart(&handle);
            #[cfg(not(debug_assertions))]
            refresh_autostart(&handle);
            #[cfg(not(debug_assertions))]
            updater::start(handle.clone());
            // Depois das janelas: no Linux o backend depende do que elas detectaram.
            shortcuts::start(handle.clone());
            if let Err(e) = build_tray(&handle) {
                log::error!("falha ao criar o ícone da bandeja: {e}");
            }
            whats_new::start(&handle);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o Pier");

    app.run(|app, event| match event {
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } if label == panels::SETTINGS_LABEL => tour::end(app),
        // Fechar a janela de configurações ou um painel não deve encerrar a dock.
        RunEvent::ExitRequested { code: None, api, .. } if app.get_webview_window(dock_window::DOCK_LABEL).is_some() => {
            api.prevent_exit();
        }
        RunEvent::Exit => {
            shortcuts::release();
            taskbar::restore();
            #[cfg(target_os = "linux")]
            taskbar::wait();
            updater::finish_restart(app);
        }
        _ => {}
    });
}
