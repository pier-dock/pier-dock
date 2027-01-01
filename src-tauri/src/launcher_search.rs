//! O que o lançador acha além dos apps: as páginas de configuração do sistema e os comandos do
//! `PATH`.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct SettingsPage {
    /// Nome vindo do sistema, já no idioma dele. Vazio: o frontend dá o nome pelo `kind`.
    name: String,
    /// Abre pelo `launch_app`.
    target: String,
    /// Abre pelo `open_shell`.
    kind: String,
}

/// A lista curta do que o `open_shell` sabe abrir.
fn short_list() -> Vec<SettingsPage> {
    ["bluetooth", "sound", "network"].map(|kind| SettingsPage { kind: kind.into(), ..SettingsPage::default() }).into()
}

/// Os módulos das Configurações do Sistema do KDE: entradas escondidas `kcm_*.desktop`.
#[cfg(target_os = "linux")]
fn kde_modules(entries: &[crate::platform::linux::desktop_entry::DesktopEntry]) -> Vec<SettingsPage> {
    let mut pages: Vec<SettingsPage> = entries
        .iter()
        .filter(|e| e.id.starts_with("kcm_") && e.exec.as_deref().is_some_and(|exec| exec.starts_with("systemsettings ")))
        .map(|e| SettingsPage { name: e.name.clone(), target: e.path.to_string_lossy().into_owned(), ..SettingsPage::default() })
        .collect();
    pages.sort_by_key(|p| p.name.to_lowercase());
    pages
}

#[cfg(target_os = "linux")]
fn pages() -> Vec<SettingsPage> {
    use crate::platform::linux::{current_desktop_is, desktop_entry, is_kde};
    let installed = |program| std::env::var_os("PATH").is_some_and(|path| in_path(program, &path).is_some());
    if is_kde() {
        kde_modules(&desktop_entry::all())
    } else if (current_desktop_is("gnome") && installed("gnome-control-center")) || (current_desktop_is("x-cinnamon") && installed("cinnamon-settings")) {
        short_list()
    } else {
        Vec::new()
    }
}

#[cfg(not(target_os = "linux"))]
fn pages() -> Vec<SettingsPage> {
    short_list()
}

#[tauri::command]
pub async fn settings_pages() -> Vec<SettingsPage> {
    tauri::async_runtime::spawn_blocking(pages).await.unwrap_or_default()
}

/// O executável `program` numa das pastas de `path`. Caminhos não contam: só nomes.
#[cfg(unix)]
fn in_path(program: &str, path: &std::ffi::OsStr) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    if program.is_empty() || program.contains('/') {
        return None;
    }
    // As pastas do AppImage não valem: o comando roda sem elas.
    let appdir = std::env::var_os("APPDIR").filter(|dir| !dir.is_empty());
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty() && !appdir.as_ref().is_some_and(|appdir| dir.starts_with(appdir)))
        .map(|dir| dir.join(program))
        .find(|file| file.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// A primeira palavra é um executável do `PATH`?
#[tauri::command]
pub async fn is_command(line: String) -> bool {
    #[cfg(unix)]
    return tauri::async_runtime::spawn_blocking(move || {
        let first = line.split_whitespace().next().unwrap_or_default();
        std::env::var_os("PATH").is_some_and(|path| in_path(first, &path).is_some())
    })
    .await
    .unwrap_or(false);
    #[cfg(not(unix))]
    {
        let _ = line;
        false
    }
}

/// Roda a linha pelo `sh`, sem terminal e sem esperar, com o ambiente limpo do AppImage.
#[tauri::command]
pub async fn run_command(line: String) -> Result<(), String> {
    #[cfg(unix)]
    return crate::util::spawn_detached("/bin/sh", &["-c", &line]);
    #[cfg(not(unix))]
    {
        let _ = line;
        Err("Commands are not supported on this system".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn finds_only_executables_by_name_in_the_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("pier-path-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        for (name, mode) in [("tool", 0o755), ("notes", 0o644)] {
            std::fs::write(dir.join(name), "").unwrap();
            std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let path = std::env::join_paths([std::path::Path::new("/nonexistent"), &dir]).unwrap();
        assert_eq!(in_path("tool", &path), Some(dir.join("tool")));
        for name in ["notes", "folder", "missing", "", "./tool", dir.join("tool").to_str().unwrap()] {
            assert_eq!(in_path(name, &path), None, "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn lists_the_kde_modules_by_their_hidden_entries() {
        use crate::platform::linux::desktop_entry::parse;
        let entry = |id: &str, exec: &str| {
            let text = format!("[Desktop Entry]\nType=Application\nNoDisplay=true\nName=Colors\nName[pt_BR]=Cores\nExec={exec}\n");
            parse(id, std::path::Path::new(id), &text, &["pt_BR".into()], &["kde".into()]).unwrap()
        };
        let pages = kde_modules(&[
            entry("kcm_colors.desktop", "systemsettings kcm_colors"),
            entry("kcm_other.desktop", "something-else"),
            entry("org.kde.kwrite.desktop", "kwrite %U"),
        ]);
        assert_eq!(pages, [SettingsPage { name: "Cores".into(), target: "kcm_colors.desktop".into(), kind: String::new() }]);
    }
}
