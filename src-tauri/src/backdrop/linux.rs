//! Linux: o KWin borra o que está atrás das regiões listadas em `_KDE_NET_WM_BLUR_BEHIND_REGION`
//! de uma janela X11 (inclusive no XWayland). Outros compositores, como o Mutter do GNOME, não
//! oferecem nada parecido a clientes, e lá o material é sempre sólido.
//!
//! A propriedade só aceita retângulos, então os cantos arredondados viram faixas horizontais cada
//! vez mais estreitas.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gtk::prelude::*;
use tauri::{Manager, WebviewWindow};

use super::Rect;
use crate::platform::linux::{gnome_shell, x11};

#[derive(Clone, Copy, Default)]
struct Backdrop {
    rect: Rect,
    radius: f64,
    hidden: bool,
}

static BACKDROPS: Mutex<Option<HashMap<String, Backdrop>>> = Mutex::new(None);

fn with_backdrops<T>(f: impl FnOnce(&mut HashMap<String, Backdrop>) -> T) -> T {
    f(BACKDROPS.lock().unwrap().get_or_insert_with(HashMap::new))
}

pub fn supported() -> bool {
    // No Wayland nativo não há XID para o `_KDE_NET_WM_BLUR_BEHIND_REGION`; o vidro vira só tinta.
    if crate::platform::linux::is_native_wayland() {
        return false;
    }
    if gnome_shell::glass_supported() {
        return true;
    }
    // Perguntado a cada vez: o efeito pode ser desligado com o Pier aberto, e aí o próximo painel
    // já sai sólido.
    x11::get().is_some_and(|x| x.blur_supported())
}

/// Faixas `[x, y, largura, altura]` que cobrem um retângulo de cantos arredondados (pixels).
fn rounded_rect_bands(x: i32, y: i32, width: i32, height: i32, radius: i32) -> Vec<[u32; 4]> {
    let radius = radius.clamp(0, width.min(height) / 2);
    let mut bands: Vec<[u32; 4]> = Vec::new();
    let mut push = |bx: i32, by: i32, bw: i32, bh: i32| {
        if bw > 0 && bh > 0 {
            bands.push([bx.max(0) as u32, by.max(0) as u32, bw as u32, bh as u32]);
        }
    };
    let inset = |row: i32| {
        let dy = radius as f64 - row as f64 - 0.5;
        (radius as f64 - (radius as f64 * radius as f64 - dy * dy).max(0.0).sqrt()).round() as i32
    };
    // Linhas seguidas com o mesmo recuo viram uma faixa só.
    let mut row = 0;
    while row < radius {
        let i = inset(row);
        let mut end = row + 1;
        while end < radius && inset(end) == i {
            end += 1;
        }
        push(x + i, y + row, width - 2 * i, end - row);
        push(x + i, y + height - end, width - 2 * i, end - row);
        row = end;
    }
    push(x, y + radius, width, height - 2 * radius);
    bands
}

/// Faixas de todos os vidros visíveis da janela juntas: a propriedade é uma lista só por janela.
fn blur_bands(backdrops: &[Backdrop], scale: f64) -> Vec<[u32; 4]> {
    let px = |v: f64| (v * scale).round() as i32;
    backdrops
        .iter()
        .filter(|b| !b.hidden && b.rect.width > 0.0)
        .flat_map(|b| rounded_rect_bands(px(b.rect.x), px(b.rect.y), px(b.rect.width), px(b.rect.height), px(b.radius)))
        .collect()
}

fn apply(window: &WebviewWindow, backdrops: &[Backdrop]) {
    let Ok(gtk_window) = window.gtk_window() else { return };
    // Um painel ainda escondido não tem janela no X, e a região se perdia. No Wayland não: o
    // layer-shell precisa agir antes disso.
    if super::active() && !crate::platform::linux::is_native_wayland() {
        gtk_window.realize();
    }
    let Some(xid) = gtk_window.window().and_then(|g| g.downcast::<gdkx11::X11Window>().ok()).map(|x| x.xid() as u32) else {
        return;
    };
    let Some(x11) = x11::get() else { return };
    let bands = if super::active() { blur_bands(backdrops, gtk_window.scale_factor().max(1) as f64 * crate::dock_window::ui_zoom()) } else { Vec::new() };
    x11.set_blur_region(xid, &bands);
}

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// Manda para a extensão do GNOME Shell todos os retângulos visíveis de todas as janelas do Pier.
/// O Shell desenha o desfoque atrás de cada um com cantos arredondados; o KWin continua usando a
/// região X11 acima.
fn sync_gnome(app: &tauri::AppHandle) {
    if !gnome_shell::glass_supported() {
        return;
    }
    APP.get_or_init(|| app.clone());
    let entries = if super::active() {
        let windows = app.webview_windows();
        let guard = BACKDROPS.lock().unwrap();
        guard
            .as_ref()
            .map(|backdrops| {
                backdrops
                    .iter()
                    .filter_map(|(key, b)| {
                        if b.rect.width <= 0.0 || b.rect.height <= 0.0 || b.radius < 0.0 {
                            return None;
                        }
                        let window = windows.get(owner(key))?;
                        if !window.is_visible().unwrap_or(true) {
                            return None;
                        }
                        let title = window.title().unwrap_or_default();
                        Some(serde_json::json!({
                            "id": key,
                            "window": title,
                            "pid": std::process::id(),
                            "x": b.rect.x,
                            "y": b.rect.y,
                            "width": b.rect.width,
                            "height": b.rect.height,
                            "radius": b.radius,
                            "hidden": b.hidden,
                        }))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let json = serde_json::to_string(&entries).unwrap_or_else(|_| "[]".into());
    gnome_shell::set_glass(&json);
}

/// Chave do vidro principal de uma janela (`label`) ou de um vidro com nome (`label#nome`).
fn key(label: &str, name: Option<&str>) -> String {
    name.map_or_else(|| label.to_string(), |name| format!("{label}#{name}"))
}

fn owner(key: &str) -> &str {
    key.split('#').next().unwrap_or(key)
}

/// Aplica `change` ao vidro `only` da janela (criando-o, se `create`) ou, sem `only`, a todos os
/// vidros dela, e reescreve a região de blur da janela.
fn update(window: &WebviewWindow, only: Option<String>, create: bool, change: impl Fn(&mut Backdrop) + Send + 'static) {
    let label = window.label().to_string();
    let w = window.clone();
    let app = window.app_handle().clone();
    let _ = window.run_on_main_thread(move || {
        let shapes = with_backdrops(|backdrops| {
            if let Some(key) = only.as_ref().filter(|key| create && !backdrops.contains_key(*key)) {
                backdrops.insert(key.clone(), Backdrop { hidden: super::starts_hidden(key), ..Backdrop::default() });
            }
            let mut found = false;
            for (_, b) in backdrops.iter_mut().filter(|(k, _)| only.as_ref().map_or(owner(k) == label, |key| *k == key)) {
                change(b);
                found = true;
            }
            found.then(|| backdrops.iter().filter(|(k, _)| owner(k) == label).map(|(_, b)| *b).collect::<Vec<_>>())
        });
        if let Some(shapes) = shapes {
            apply(&w, &shapes);
            sync_gnome(&app);
        }
    });
}

pub fn set_frame(window: &WebviewWindow, rect: Rect, radius: f64) {
    set_frame_key(window, key(window.label(), None), rect, radius);
}

pub fn set_named_frame(window: &WebviewWindow, name: &str, rect: Rect, radius: f64) {
    set_frame_key(window, key(window.label(), Some(name)), rect, radius);
}

fn set_frame_key(window: &WebviewWindow, key: String, rect: Rect, radius: f64) {
    update(window, Some(key), true, move |b| {
        b.rect = rect;
        b.radius = radius;
    });
}

pub fn remove_named(window: &WebviewWindow, name: &str) {
    let (label, key) = (window.label().to_string(), key(window.label(), Some(name)));
    let w = window.clone();
    let app = window.app_handle().clone();
    let _ = window.run_on_main_thread(move || {
        let rest = with_backdrops(|backdrops| {
            backdrops.remove(&key)?;
            Some(backdrops.iter().filter(|(k, _)| owner(k) == label).map(|(_, b)| *b).collect::<Vec<_>>())
        });
        if let Some(rest) = rest {
            apply(&w, &rest);
            sync_gnome(&app);
        }
    });
}

pub fn set_hidden(window: &WebviewWindow, hidden: bool) {
    update(window, None, false, move |b| b.hidden = hidden);
}

pub fn refresh(window: &WebviewWindow) {
    update(window, None, false, |_| {});
}

pub fn forget(label: &str) {
    with_backdrops(|backdrops| backdrops.retain(|key, _| owner(key) != label));
    if let Some(app) = APP.get() {
        sync_gnome(app);
    }
}

#[cfg(test)]
mod tests {
    use super::{blur_bands, rounded_rect_bands, Backdrop, Rect};

    #[test]
    fn bands_cover_the_rect_without_overlap() {
        let bands = rounded_rect_bands(10, 20, 200, 64, 20);
        let rows: u32 = bands.iter().map(|b| b[3]).sum();
        assert_eq!(rows, 64);
        // A faixa do meio tem a largura toda; as das pontas são mais estreitas.
        assert!(bands.iter().any(|b| b[2] == 200 && b[3] == 24));
        assert!(bands.iter().all(|b| b[0] >= 10 && b[0] + b[2] <= 210));
    }

    #[test]
    fn no_radius_is_a_single_band() {
        assert_eq!(rounded_rect_bands(0, 0, 50, 30, 0), vec![[0, 0, 50, 30]]);
    }

    #[test]
    fn joins_the_visible_backdrops_of_a_window() {
        let shape = |x: f64, hidden: bool| Backdrop { rect: Rect { x, y: 0.0, width: 40.0, height: 20.0 }, radius: 0.0, hidden };
        let empty = Backdrop::default();
        assert_eq!(blur_bands(&[shape(0.0, false), shape(100.0, false), empty], 1.0), vec![[0, 0, 40, 20], [100, 0, 40, 20]]);
        assert_eq!(blur_bands(&[shape(0.0, false), shape(100.0, true)], 2.0), vec![[0, 0, 80, 40]]);
    }
}
