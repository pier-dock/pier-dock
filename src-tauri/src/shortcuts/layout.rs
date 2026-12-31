//! Os backends que casam atalhos por símbolo (plugin no Windows e no X11, KGlobalAccel) recebem a
//! tecla cujo nome no layout dos EUA é o símbolo gravado na tecla física no layout atual: num
//! AZERTY, a tecla física `KeyQ` vira `KeyA`. Sem como ler o layout, fica a tecla dos EUA.

use super::accel::{self, Accel};

/// `symbol`: o que a tecla física produz sem modificadores no layout atual.
fn by_symbol(accel: Accel, symbol: Option<char>) -> Accel {
    // Só letras trocam de lugar: os dígitos ficam na mesma tecla mesmo quando pedem Shift.
    if !accel.key.code.starts_with("Key") {
        return accel;
    }
    let key = symbol.filter(char::is_ascii_alphabetic).and_then(|c| accel::key(&format!("Key{}", c.to_ascii_uppercase())));
    key.map_or(accel, |key| Accel { key, ..accel })
}

pub fn localize(accel: Accel) -> Accel {
    by_symbol(accel, symbol_of(accel.key.xkb))
}

/// No X11 o código da tecla é o do XKB; na sessão Wayland, o XWayland espelha o layout.
#[cfg(target_os = "linux")]
fn symbol_of(xkb: u32) -> Option<char> {
    use x11rb::protocol::xproto::ConnectionExt;
    let (conn, _) = x11rb::connect(None).ok()?;
    let mapping = conn.get_keyboard_mapping(u8::try_from(xkb).ok()?, 1).ok()?.reply().ok()?;
    // Os símbolos Latin-1 coincidem com o Unicode.
    char::from_u32(*mapping.keysyms.first()?).filter(char::is_ascii)
}

#[cfg(windows)]
fn symbol_of(xkb: u32) -> Option<char> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VSC_TO_VK};
    // Para as letras, o código evdev é o scancode do teclado.
    let vk = unsafe { MapVirtualKeyW(xkb.checked_sub(8)?, MAPVK_VSC_TO_VK) };
    char::from_u32(vk).filter(char::is_ascii_alphabetic)
}

/// No macOS o plugin já registra pela tecla física.
#[cfg(target_os = "macos")]
fn symbol_of(_xkb: u32) -> Option<char> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_the_current_layout() {
        let q: Accel = "Ctrl+Alt+KeyQ".parse().unwrap();
        assert_eq!(by_symbol(q, Some('a')).to_string(), "Ctrl+Alt+KeyA");
        assert_eq!(by_symbol(q, None), q);
        // Um layout sem letras latinas fica com a tecla dos EUA.
        assert_eq!(by_symbol(q, Some('й')), q);
        let one: Accel = "Ctrl+Alt+Digit1".parse().unwrap();
        assert_eq!(by_symbol(one, Some('&')), one);
    }
}
