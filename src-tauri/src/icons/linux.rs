//! Ícones no Linux: o `Icon=` do .desktop procurado no tema de ícones atual (e nos temas que ele
//! herda, até o `hicolor` e pastas pixmaps). SVGs vão como estão; o WebView os desenha em qualquer
//! tamanho.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::platform::linux::desktop_entry;

const SIZES: [&str; 13] = [
    "scalable", "512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48", "32x32", "24x24", "22x22", "16x16", "symbolic",
];
const CONTEXTS: [&str; 5] = ["apps", "places", "mimetypes", "devices", "categories"];
/// O Breeze guarda alguns ícones de app só neste (emojis). Procurado depois de tudo falhar: a busca
/// vai do maior tamanho ao menor, e junto trocaria ícones que hoje já são achados. `actions`,
/// `status` e `emblems` ficam de fora: são glifos escuros que o KDE recolore, e somem na dock.
const FALLBACK_CONTEXTS: [&str; 1] = ["preferences"];
const EXTS: [&str; 7] = ["svg", "png", "webp", "jpg", "jpeg", "ico", "bmp"];

fn read_ini_value(path: &Path, section: Option<&str>, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut active = section.is_none();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            active = section.is_none_or(|s| line == format!("[{s}]"));
            continue;
        }
        if !active || line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let val = v.trim().trim_matches(['\'', '"']).to_string();
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

/// No Plasma quem manda é o `kdeglobals`, do usuário ou do sistema, e sem tema nele é o Breeze. O
/// `gsettings` pode seguir no padrão do GTK, e os ícones sairiam diferentes dos do painel.
fn kde_theme(config_dirs: &[PathBuf]) -> String {
    config_dirs
        .iter()
        .find_map(|dir| read_ini_value(&dir.join("kdeglobals"), Some("Icons"), "Theme"))
        .unwrap_or_else(|| "breeze".into())
}

fn current_theme() -> Option<String> {
    if crate::platform::linux::is_kde() {
        let system = std::env::var("XDG_CONFIG_DIRS").unwrap_or_default();
        let system = if system.is_empty() { "/etc/xdg".to_string() } else { system };
        let mut dirs: Vec<PathBuf> = dirs::config_dir().into_iter().collect();
        dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
        return Some(kde_theme(&dirs));
    }
    if let Some(out) = crate::util::run("gsettings", &["get", "org.gnome.desktop.interface", "icon-theme"]) {
        let theme = out.trim().trim_matches('\'').trim().to_string();
        if !theme.is_empty() {
            return Some(theme);
        }
    }
    if let Some(cfg) = dirs::config_dir() {
        if let Some(theme) = read_ini_value(&cfg.join("kdeglobals"), Some("Icons"), "Theme") {
            return Some(theme);
        }
        for gtk_ver in ["gtk-4.0", "gtk-3.0"] {
            if let Some(theme) = read_ini_value(&cfg.join(gtk_ver).join("settings.ini"), Some("Settings"), "gtk-icon-theme-name") {
                return Some(theme);
            }
        }
    }
    None
}

/// Lido uma vez: fora do KDE custa um `gsettings`, e o marcador do cache precisa valer para todos os
/// ícones da execução.
pub fn theme_name() -> Option<&'static str> {
    static THEME: OnceLock<Option<String>> = OnceLock::new();
    THEME.get_or_init(current_theme).as_deref()
}

fn icon_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(home) = dirs::home_dir() {
        bases.push(home.join(".icons"));
    }
    bases.extend(desktop_entry::data_dirs().into_iter().map(|d| d.join("icons")));
    bases
}

fn pixmap_dirs() -> Vec<PathBuf> {
    let mut dirs = desktop_entry::data_dirs().into_iter().map(|d| d.join("pixmaps")).collect::<Vec<_>>();
    dirs.push(PathBuf::from("/var/lib/snapd/desktop/icons"));
    dirs
}

/// O tema atual seguido dos que ele herda (`Inherits=` do index.theme) e do `hicolor`.
fn theme_chain(bases: &[PathBuf]) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut queue = vec![theme_name().unwrap_or("Adwaita").to_string()];
    while let Some(theme) = queue.pop() {
        if chain.contains(&theme) || chain.len() > 8 {
            continue;
        }
        let inherits = bases
            .iter()
            .find_map(|b| std::fs::read_to_string(b.join(&theme).join("index.theme")).ok())
            .and_then(|text| text.lines().find_map(|l| l.strip_prefix("Inherits=").map(str::to_string)));
        chain.push(theme);
        if let Some(parents) = inherits {
            queue.extend(parents.split(',').rev().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()));
        }
    }
    if !chain.iter().any(|t| t == "hicolor") {
        chain.push("hicolor".into());
    }
    chain
}

fn candidate_in_dir(dir: &Path, name: &str, stem: Option<&str>) -> Option<PathBuf> {
    if stem.is_some() {
        let exact = dir.join(name);
        if exact.is_file() {
            return Some(exact);
        }
    }
    let base = stem.unwrap_or(name);
    EXTS.iter().map(|ext| dir.join(format!("{base}.{ext}"))).find(|p| p.is_file())
}

/// Maior versão de um ícone do tema (ou da pasta pixmaps).
fn find_in_theme_with(name: &str, bases: &[PathBuf], pixmaps: &[PathBuf]) -> Option<PathBuf> {
    let stem = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|ext| EXTS.contains(&ext.as_str()))
        .and_then(|_| Path::new(name).file_stem().and_then(|s| s.to_str()));
    let themes = theme_chain(bases);
    find_in_contexts(name, stem, &themes, bases, &CONTEXTS)
        .or_else(|| pixmaps.iter().find_map(|dir| candidate_in_dir(dir, name, stem)))
        .or_else(|| find_in_contexts(name, stem, &themes, bases, &FALLBACK_CONTEXTS))
}

fn find_in_contexts(name: &str, stem: Option<&str>, themes: &[String], bases: &[PathBuf], contexts: &[&str]) -> Option<PathBuf> {
    for theme in themes {
        for base in bases {
            let root = base.join(theme);
            if !root.is_dir() {
                continue;
            }
            for size in SIZES {
                let short = size.split('x').next().unwrap_or(size);
                for context in contexts {
                    // "48x48/apps" (freedesktop), "apps/48" (Breeze e derivados) e variações @2x.
                    for dir in [
                        root.join(size).join(context),
                        root.join(context).join(short),
                        root.join(format!("{size}@2x")).join(context),
                        root.join(context).join(format!("{short}@2x")),
                    ] {
                        if let Some(found) = candidate_in_dir(&dir, name, stem) {
                            return Some(found);
                        }
                    }
                }
                if let Some(found) = candidate_in_dir(&root.join(size), name, stem) {
                    return Some(found);
                }
            }
            for context in contexts {
                if let Some(found) = candidate_in_dir(&root.join(context), name, stem) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn find_in_theme(name: &str) -> Option<PathBuf> {
    find_in_theme_with(name, &icon_bases(), &pixmap_dirs())
}

fn read_icon(path: &Path) -> Result<(Vec<u8>, &'static str), String> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("svg") => std::fs::read(path).map(|b| (b, "image/svg+xml")).map_err(|e| e.to_string()),
        Some("png") => std::fs::read(path).map(|b| (b, "image/png")).map_err(|e| e.to_string()),
        Some(other) if EXTS.contains(&other) => {
            let img = image::open(path).map_err(|e| e.to_string())?;
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            Ok((out.into_inner(), "image/png"))
        }
        _ => Err(format!("formato de ícone não suportado: {}", path.display())),
    }
}

/// Nome (ou caminho) do ícone para a chave: desktop id, arquivo .desktop, executável ou pasta.
fn icon_name(key: &str) -> Option<String> {
    if let Some(name) = key.strip_prefix("theme:") {
        return (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_.-+".contains(c))).then(|| name.to_string());
    }
    let path = Path::new(key);
    let entry = if key.to_ascii_lowercase().ends_with(".desktop") {
        if path.is_absolute() {
            desktop_entry::read_file(path).or_else(|| path.file_name().and_then(|f| f.to_str()).and_then(desktop_entry::by_id))
        } else {
            desktop_entry::by_id(key)
        }
    } else if path.is_dir() {
        return Some("folder".into());
    } else if path.is_absolute() {
        let found = desktop_entry::all()
            .iter()
            .find(|e| e.executable().as_deref() == Some(key))
            .cloned()
            .or_else(|| path.file_name().and_then(|f| f.to_str()).and_then(desktop_entry::by_wm_class));
        if found.is_none() {
            return Some("application-x-executable".into());
        }
        found
    } else {
        let with_ext = format!("{key}.desktop");
        let entry = desktop_entry::by_id(&with_ext).or_else(|| desktop_entry::by_wm_class(key));
        if entry.is_none() {
            return Some(key.to_string());
        }
        entry
    };
    entry.and_then(|e| e.icon)
}

pub fn extract(key: &str) -> Result<(Vec<u8>, &'static str), String> {
    let name = icon_name(key).ok_or_else(|| format!("sem ícone para {key}"))?;
    let path = if name.starts_with('/') {
        let direct = PathBuf::from(&name);
        if direct.is_file() {
            direct
        } else {
            let fallback = direct.file_stem().and_then(|s| s.to_str()).and_then(find_in_theme);
            fallback.ok_or_else(|| format!("ícone {name} não encontrado"))?
        }
    } else {
        find_in_theme(&name)
            .or_else(|| find_in_theme("application-x-executable"))
            .ok_or_else(|| format!("ícone {name} não encontrado no tema"))?
    };
    read_icon(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_icons_with_extension_and_in_pixmaps() {
        let root = std::env::temp_dir().join(format!("pier-icons-test-{}", std::process::id()));
        let icons = root.join("icons");
        let pixmaps = root.join("pixmaps");
        let theme_dir = icons.join("hicolor/48x48/apps");
        let _ = std::fs::create_dir_all(&theme_dir);
        let _ = std::fs::create_dir_all(&pixmaps);

        let themed = theme_dir.join("sample-app.png");
        let pixmap = pixmaps.join("pixmap-only.svg");
        let _ = std::fs::write(&themed, b"png");
        let _ = std::fs::write(&pixmap, b"<svg/>");

        // O Breeze põe o de emojis só em `preferences/32`.
        let preferences = icons.join("hicolor/preferences/32");
        let _ = std::fs::create_dir_all(&preferences);
        let emoticons = preferences.join("sample-emoticons.svg");
        let _ = std::fs::write(&emoticons, b"<svg/>");
        // Um ícone menor nas pastas de sempre continua valendo mais que um maior nas outras.
        let actions = icons.join("hicolor/64x64/actions");
        let _ = std::fs::create_dir_all(&actions);
        let _ = std::fs::write(actions.join("sample-app.png"), b"png");

        // Glifo monocromático: melhor o ícone genérico.
        let _ = std::fs::write(actions.join("sample-report.svg"), b"<svg/>");

        assert_eq!(find_in_theme_with("sample-report", &[icons.clone()], &[pixmaps.clone()]), None);
        assert_eq!(find_in_theme_with("sample-emoticons", &[icons.clone()], &[pixmaps.clone()]), Some(emoticons));
        assert_eq!(find_in_theme_with("sample-app.png", &[icons.clone()], &[pixmaps.clone()]), Some(themed));
        assert_eq!(find_in_theme_with("pixmap-only", &[icons], &[pixmaps]), Some(pixmap));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "smoke test: depende do tema de ícones instalado"]
    fn finds_theme_icons() {
        for name in ["folder", "org.gnome.Nautilus", "firefox"] {
            println!("{name}: {:?}", super::find_in_theme(name));
        }
        assert!(super::find_in_theme("folder").is_some());
    }

    #[test]
    fn plasma_without_an_icon_theme_uses_breeze() {
        let root = std::env::temp_dir().join(format!("pier-kde-theme-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(kde_theme(std::slice::from_ref(&root)), "breeze");
        std::fs::write(root.join("kdeglobals"), "[Icons]\nTheme=Papirus\n").unwrap();
        assert_eq!(kde_theme(std::slice::from_ref(&root)), "Papirus");
        std::fs::remove_dir_all(root).unwrap();
    }
}
