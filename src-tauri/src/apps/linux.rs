//! Apps no Linux: arquivos `.desktop`, abertos por D-Bus quando o app aceita e, senão, com
//! `gio launch` (que cuida de `%U` e Flatpak).

use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::app_id;
use crate::config::AppEntry;
use crate::platform::linux::dbus;
use crate::platform::linux::desktop_entry::{self, DesktopEntry};
use crate::util::spawn_detached;

fn entry_to_app(entry: &DesktopEntry) -> AppEntry {
    AppEntry {
        id: app_id(&entry.id),
        name: entry.name.clone(),
        target: entry.path.to_string_lossy().into_owned(),
        exe: entry.executable(),
        aumid: Some(entry.id.clone()),
    }
}

pub fn installed_apps() -> Result<Vec<AppEntry>, String> {
    let mut seen = HashSet::new();
    let mut apps: Vec<AppEntry> = desktop_entry::all()
        .iter()
        .filter(|e| !e.hidden && seen.insert(e.name.to_lowercase()))
        .map(entry_to_app)
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    Ok(apps)
}

fn is_executable(path: &Path) -> bool {
    path.metadata().map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

fn normalize_drop_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("file://") else {
        return trimmed.to_string();
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Transforma um arquivo arrastado para a dock (.desktop, executável, pasta…) num app fixável.
pub fn resolve_path(path: &str) -> AppEntry {
    let normalized = normalize_drop_path(path);
    let p = Path::new(&normalized);
    if normalized.to_ascii_lowercase().ends_with(".desktop") {
        if let Some(entry) = desktop_entry::read_file(p) {
            if let Some(official) = desktop_entry::by_id(&entry.id).filter(|o| o.path == p) {
                return entry_to_app(&official);
            }
            // .desktop fora das pastas XDG (ex.: Área de Trabalho): manter o caminho em `target`
            // sem `aumid` para o `get_icon` ler direto desse arquivo.
            return AppEntry {
                id: app_id(&normalized),
                name: entry.name.clone(),
                target: normalized,
                exe: entry.executable(),
                aumid: None,
            };
        }
    }
    if is_executable(p) {
        if let Some(entry) = desktop_entry::all().iter().find(|e| e.executable().as_deref() == Some(normalized.as_str())) {
            return entry_to_app(entry);
        }
    }
    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| normalized.clone());
    AppEntry {
        id: app_id(&normalized),
        name,
        target: normalized.clone(),
        exe: is_executable(p).then_some(normalized),
        aumid: None,
    }
}

/// Nome no bus e caminho do objeto de um app com `DBusActivatable`, pela especificação do
/// `.desktop`: o nome é o do arquivo e o caminho troca `.` por `/` e `-` por `_`.
fn activation_address(entry: &DesktopEntry) -> Option<(String, String)> {
    if !entry.dbus_activatable {
        return None;
    }
    let name = entry.path.file_stem()?.to_str()?;
    zbus::names::WellKnownName::try_from(name).ok()?;
    Some((name.to_string(), format!("/{}", name.replace('.', "/").replace('-', "_"))))
}

/// O bus recusou antes de o app receber o pedido? Só então é seguro abrir de outro jeito: num
/// tempo esgotado, por exemplo, o app ainda pode aparecer, e abriria duas vezes.
fn never_delivered(error: &str) -> bool {
    let Some(kind) = error.strip_prefix("org.freedesktop.DBus.Error.") else { return false };
    kind.starts_with("Spawn.") || matches!(kind, "ServiceUnknown" | "NameHasNoOwner" | "UnknownMethod" | "UnknownObject" | "UnknownInterface")
}

/// Abre o app por D-Bus e espera a resposta. `Ok(false)`: não dá para abrir assim. O `gio launch`
/// faz o mesmo pedido, mas às vezes termina antes de ele sair, e o clique se perde sem erro.
fn activate_by_dbus(conn: &zbus::blocking::Connection, entry: &DesktopEntry) -> Result<bool, String> {
    let Some((name, path)) = activation_address(entry) else { return Ok(false) };
    let platform_data = std::collections::HashMap::<&str, zbus::zvariant::Value>::new();
    match conn.call_method(Some(name.as_str()), path.as_str(), Some("org.freedesktop.Application"), "Activate", &(platform_data,)) {
        Ok(_) => Ok(true),
        Err(zbus::Error::MethodError(kind, message, _)) if !never_delivered(kind.as_str()) => Err(message.unwrap_or_else(|| kind.to_string())),
        // Recusado pelo bus, ou a conexão do Pier com ele caiu.
        Err(_) => Ok(false),
    }
}

pub fn launch(target: &str) -> Result<(), String> {
    let path = Path::new(target);
    if target.ends_with(".desktop") {
        // Um .desktop fixado que mudou de lugar (atualização, outra distro) ainda abre pelo id.
        let file = if path.exists() {
            target.to_string()
        } else {
            let id = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let entry = desktop_entry::by_id(&id).ok_or_else(|| format!("app não encontrado: {id}"))?;
            entry.path.to_string_lossy().into_owned()
        };
        if let (Some(entry), Some(conn)) = (desktop_entry::read_file(Path::new(&file)), dbus::session()) {
            if activate_by_dbus(conn, &entry)? {
                return Ok(());
            }
        }
        return spawn_detached("gio", &["launch", &file]);
    }
    if is_executable(path) {
        return spawn_detached(path, &[]);
    }
    spawn_detached("xdg-open", &[target])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_path_keeps_custom_desktop_target_for_icon_lookup() {
        let dir = std::env::temp_dir().join(format!("pier-desktop-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let desktop = dir.join("My%20App.desktop");
        let real = dir.join("My App.desktop");
        let _ = std::fs::write(&real, "[Desktop Entry]\nType=Application\nName=My App\nExec=/bin/true\nIcon=utilities-terminal\n");
        let uri = format!("file://{}", desktop.to_string_lossy());
        let resolved = resolve_path(&uri);
        assert_eq!(resolved.name, "My App");
        assert_eq!(resolved.target, real.to_string_lossy());
        assert_eq!(resolved.aumid, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn entry(file: &str, text: &str) -> DesktopEntry {
        desktop_entry::parse(file, &Path::new("/apps").join(file), &format!("[Desktop Entry]\nType=Application\nName=App\n{text}"), &[], &[]).unwrap()
    }

    #[test]
    fn activation_address_follows_the_file_name() {
        let address = |file: &str, text: &str| activation_address(&entry(file, text));
        assert_eq!(
            address("org.gnome.Text-Editor.desktop", "DBusActivatable=true"),
            Some(("org.gnome.Text-Editor".into(), "/org/gnome/Text_Editor".into()))
        );
        assert_eq!(address("org.gnome.Calculator.desktop", "Exec=gnome-calculator"), None);
        assert_eq!(address("org.gnome.Calculator.desktop", "DBusActivatable=false"), None);
        // Sem ponto não é um nome de bus válido.
        assert_eq!(address("firefox.desktop", "DBusActivatable=true"), None);
    }

    #[test]
    fn only_undelivered_requests_open_another_way() {
        assert!(never_delivered("org.freedesktop.DBus.Error.ServiceUnknown"));
        assert!(never_delivered("org.freedesktop.DBus.Error.Spawn.ChildExited"));
        assert!(!never_delivered("org.freedesktop.DBus.Error.NoReply"));
        assert!(!never_delivered("org.freedesktop.DBus.Error.TimedOut"));
        assert!(!never_delivered("org.example.Failed"));
    }

    #[test]
    #[ignore = "smoke test: depende dos apps instalados"]
    fn lists_installed_apps_and_icons() {
        let apps = super::installed_apps().unwrap();
        println!("{} apps", apps.len());
        for a in apps.iter().take(15) {
            println!("{} | {} | exe={:?} | {:?}", a.name, a.target, a.exe, a.aumid);
        }
        assert!(!apps.is_empty());
        let first = apps.iter().find(|a| a.aumid.is_some()).unwrap();
        let icon = crate::icons::icon_data_url(first.aumid.as_deref().unwrap()).unwrap();
        assert!(icon.starts_with("data:image/"));
    }
}
