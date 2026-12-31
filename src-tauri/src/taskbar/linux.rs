//! GNOME: a extensão esconde o Dash (e o Dash to Dock / Ubuntu Dock). Ela mesma desfaz isso quando
//! o Pier some do session bus, então não há estado em disco nem watchdog. No KDE os painéis passam a
//! ocultar automaticamente (`plasma_panel`).

use crate::platform::linux::{gnome_shell, hyprland, plasma_panel};

pub fn hide() {
    gnome_shell::set_hide_native(true);
    plasma_panel::hide();
}

pub fn restore() {
    gnome_shell::set_hide_native(false);
    plasma_panel::restore();
    hyprland::release_shortcuts();
    crate::platform::linux::kwin::unload_scripts();
}

pub fn install_signal_guard() {
    crate::platform::on_terminate(|| {
        restore();
        wait();
    });
}

/// Espera os painéis do Plasma voltarem, para quem vai encerrar o processo logo depois.
pub fn wait() {
    plasma_panel::wait();
}
