//! O formato canônico dos atalhos, `Ctrl+Alt+Shift+Super+<código>`, com o código da tecla física
//! (`KeyboardEvent.code`), e a conversão para o que cada backend entende.
//!
//! O frontend grava o mesmo formato (`src/lib/shortcuts.ts`).

// As conversões dos backends do Linux não são usadas nos outros sistemas.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::fmt;

/// Modificadores, na ordem canônica.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// Uma tecla: o código físico, o número dela no XKB (evdev + 8), o nome do símbolo no layout dos
/// EUA e o código `Qt::Key` correspondente.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: &'static str,
    pub xkb: u32,
    pub sym: &'static str,
    pub qt: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Accel {
    pub mods: Mods,
    pub key: &'static Key,
}

macro_rules! keys {
    ($($code:literal $xkb:literal $sym:literal $qt:literal,)*) => {
        pub static KEYS: &[Key] = &[$(Key { code: $code, xkb: $xkb, sym: $sym, qt: $qt },)*];
    };
}

keys! {
    "Digit1" 10 "1" 0x31, "Digit2" 11 "2" 0x32, "Digit3" 12 "3" 0x33, "Digit4" 13 "4" 0x34, "Digit5" 14 "5" 0x35,
    "Digit6" 15 "6" 0x36, "Digit7" 16 "7" 0x37, "Digit8" 17 "8" 0x38, "Digit9" 18 "9" 0x39, "Digit0" 19 "0" 0x30,
    "KeyQ" 24 "q" 0x51, "KeyW" 25 "w" 0x57, "KeyE" 26 "e" 0x45, "KeyR" 27 "r" 0x52, "KeyT" 28 "t" 0x54,
    "KeyY" 29 "y" 0x59, "KeyU" 30 "u" 0x55, "KeyI" 31 "i" 0x49, "KeyO" 32 "o" 0x4f, "KeyP" 33 "p" 0x50,
    "KeyA" 38 "a" 0x41, "KeyS" 39 "s" 0x53, "KeyD" 40 "d" 0x44, "KeyF" 41 "f" 0x46, "KeyG" 42 "g" 0x47,
    "KeyH" 43 "h" 0x48, "KeyJ" 44 "j" 0x4a, "KeyK" 45 "k" 0x4b, "KeyL" 46 "l" 0x4c,
    "KeyZ" 52 "z" 0x5a, "KeyX" 53 "x" 0x58, "KeyC" 54 "c" 0x43, "KeyV" 55 "v" 0x56, "KeyB" 56 "b" 0x42,
    "KeyN" 57 "n" 0x4e, "KeyM" 58 "m" 0x4d,
    "Minus" 20 "minus" 0x2d, "Equal" 21 "equal" 0x3d, "BracketLeft" 34 "bracketleft" 0x5b,
    "BracketRight" 35 "bracketright" 0x5d, "Semicolon" 47 "semicolon" 0x3b, "Quote" 48 "apostrophe" 0x27,
    "Backquote" 49 "grave" 0x60, "Backslash" 51 "backslash" 0x5c, "Comma" 59 "comma" 0x2c,
    "Period" 60 "period" 0x2e, "Slash" 61 "slash" 0x2f, "IntlBackslash" 94 "less" 0x3c,
    "Tab" 23 "tab" 0x01000001, "Backspace" 22 "backspace" 0x01000003, "Enter" 36 "return" 0x01000004,
    "Space" 65 "space" 0x20,
    "Insert" 118 "insert" 0x01000006, "Delete" 119 "delete" 0x01000007, "Home" 110 "home" 0x01000010,
    "End" 115 "end" 0x01000011, "ArrowLeft" 113 "left" 0x01000012, "ArrowUp" 111 "up" 0x01000013,
    "ArrowRight" 114 "right" 0x01000014, "ArrowDown" 116 "down" 0x01000015, "PageUp" 112 "prior" 0x01000016,
    "PageDown" 117 "next" 0x01000017,
    "F1" 67 "f1" 0x01000030, "F2" 68 "f2" 0x01000031, "F3" 69 "f3" 0x01000032, "F4" 70 "f4" 0x01000033,
    "F5" 71 "f5" 0x01000034, "F6" 72 "f6" 0x01000035, "F7" 73 "f7" 0x01000036, "F8" 74 "f8" 0x01000037,
    "F9" 75 "f9" 0x01000038, "F10" 76 "f10" 0x01000039, "F11" 95 "f11" 0x0100003a, "F12" 96 "f12" 0x0100003b,
    "F13" 191 "f13" 0x0100003c, "F14" 192 "f14" 0x0100003d, "F15" 193 "f15" 0x0100003e, "F16" 194 "f16" 0x0100003f,
    "F17" 195 "f17" 0x01000040, "F18" 196 "f18" 0x01000041, "F19" 197 "f19" 0x01000042, "F20" 198 "f20" 0x01000043,
    "F21" 199 "f21" 0x01000044, "F22" 200 "f22" 0x01000045, "F23" 201 "f23" 0x01000046, "F24" 202 "f24" 0x01000047,
    "Numpad7" 79 "kp_7" 0x37, "Numpad8" 80 "kp_8" 0x38, "Numpad9" 81 "kp_9" 0x39, "NumpadSubtract" 82 "kp_subtract" 0x2d,
    "Numpad4" 83 "kp_4" 0x34, "Numpad5" 84 "kp_5" 0x35, "Numpad6" 85 "kp_6" 0x36, "NumpadAdd" 86 "kp_add" 0x2b,
    "Numpad1" 87 "kp_1" 0x31, "Numpad2" 88 "kp_2" 0x32, "Numpad3" 89 "kp_3" 0x33, "Numpad0" 90 "kp_0" 0x30,
    "NumpadDecimal" 91 "kp_decimal" 0x2e, "NumpadEnter" 104 "kp_enter" 0x01000005,
    "NumpadMultiply" 63 "kp_multiply" 0x2a, "NumpadDivide" 106 "kp_divide" 0x2f,
}

pub fn key(code: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

impl Key {
    /// F1 a F24, que podem ser atalho sozinhas.
    pub fn is_function(&self) -> bool {
        self.sym.len() > 1 && self.sym.starts_with('f') && self.sym[1..].parse::<u8>().is_ok()
    }
}

impl std::str::FromStr for Accel {
    type Err = String;

    /// Aceita os modificadores em qualquer ordem; a escrita é sempre a canônica.
    fn from_str(text: &str) -> Result<Self, String> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let code = parts.pop().unwrap_or_default();
        let mut mods = Mods::default();
        for part in parts {
            let flag = match part {
                "Ctrl" => &mut mods.ctrl,
                "Alt" => &mut mods.alt,
                "Shift" => &mut mods.shift,
                "Super" => &mut mods.meta,
                _ => return Err(format!("modificador desconhecido em {text:?}")),
            };
            if std::mem::replace(flag, true) {
                return Err(format!("modificador repetido em {text:?}"));
            }
        }
        let key = key(code).ok_or_else(|| format!("tecla desconhecida em {text:?}"))?;
        // Só Shift não basta: a combinação roubaria a digitação normal.
        if !(mods.ctrl || mods.alt || mods.meta || key.is_function()) {
            return Err(format!("{text:?} precisa de Ctrl, Alt ou Super"));
        }
        Ok(Self { mods, key })
    }
}

impl Mods {
    fn names<'a>(&self, names: [&'a str; 4]) -> impl Iterator<Item = &'a str> {
        [self.ctrl, self.alt, self.shift, self.meta].into_iter().zip(names).filter_map(|(on, name)| on.then_some(name))
    }
}

impl fmt::Display for Accel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for name in self.mods.names(["Ctrl", "Alt", "Shift", "Super"]) {
            write!(f, "{name}+")?;
        }
        f.write_str(self.key.code)
    }
}

impl Accel {
    /// O `Ctrl+Alt+N` padrão da posição N (1 a 9).
    pub fn position(n: usize) -> Self {
        Self { mods: Mods { ctrl: true, alt: true, ..Mods::default() }, key: &KEYS[n - 1] }
    }

    /// Modificadores do Hyprland para o `bind` antigo (`CTRL ALT`).
    pub fn hyprland_mods(&self) -> String {
        self.mods.names(["CTRL", "ALT", "SHIFT", "SUPER"]).collect::<Vec<_>>().join(" ")
    }

    /// Tecla pelo código, para o atalho valer em qualquer layout.
    pub fn hyprland_key(&self) -> String {
        format!("code:{}", self.key.xkb)
    }

    /// A combinação inteira, como o `hl.bind` do Lua a escreve.
    pub fn hyprland_combo(&self) -> String {
        let mut parts: Vec<String> = self.mods.names(["CTRL", "ALT", "SHIFT", "SUPER"]).map(str::to_string).collect();
        parts.push(self.hyprland_key());
        parts.join(" + ")
    }

    /// A máscara de modificadores do `hyprctl binds`.
    pub fn hyprland_mask(&self) -> u32 {
        [(self.mods.shift, 1), (self.mods.ctrl, 4), (self.mods.alt, 8), (self.mods.meta, 64)].into_iter().filter(|(on, _)| *on).map(|(_, bit)| bit).sum()
    }

    /// Acelerador do Mutter; a tecla vai como código (`0x0a`), que não depende do layout.
    pub fn gnome(&self) -> String {
        let mods: String = self.mods.names(["<Control>", "<Alt>", "<Shift>", "<Super>"]).collect();
        format!("{mods}0x{:02x}", self.key.xkb)
    }

    /// O inverso de `qt`, para assumir as teclas de outro app. `None`: a tecla não está na tabela
    /// ou a combinação não vale como atalho do Pier.
    pub fn from_qt(combination: i32) -> Option<Self> {
        let bits = combination as u32;
        let mods = Mods {
            ctrl: bits & 0x0400_0000 != 0,
            alt: bits & 0x0800_0000 != 0,
            shift: bits & 0x0200_0000 != 0,
            meta: bits & 0x1000_0000 != 0,
        };
        let keypad = bits & 0x2000_0000 != 0;
        let key = KEYS.iter().find(|k| k.qt == bits & 0x01ff_ffff && k.sym.starts_with("kp_") == keypad)?;
        (mods.ctrl || mods.alt || mods.meta || key.is_function()).then_some(Self { mods, key })
    }

    /// `QKeyCombination` do Qt. O KDE casa atalhos pelo símbolo: vale o do layout dos EUA.
    pub fn qt(&self) -> i32 {
        let mut bits = self.key.qt;
        for (on, bit) in [(self.mods.shift, 0x0200_0000), (self.mods.ctrl, 0x0400_0000), (self.mods.alt, 0x0800_0000), (self.mods.meta, 0x1000_0000)] {
            if on {
                bits |= bit;
            }
        }
        if self.key.sym.starts_with("kp_") {
            bits |= 0x2000_0000;
        }
        bits as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn accel(text: &str) -> Accel {
        text.parse().unwrap()
    }

    #[test]
    fn reads_back_what_it_writes_for_qt() {
        for text in ["Alt+Space", "Alt+F2", "Ctrl+Alt+Shift+Super+KeyK", "F13", "Ctrl+Numpad1", "Ctrl+Digit1"] {
            assert_eq!(Accel::from_qt(accel(text).qt()), Some(accel(text)), "{text}");
        }
        // Search, Meta sozinho e uma letra sem modificador ficam com o dono.
        for key in [0x0100_0092, 0x1000_0000, 0x41] {
            assert_eq!(Accel::from_qt(key), None, "{key:#x}");
        }
    }

    #[test]
    fn parses_and_writes_the_canonical_order() {
        assert_eq!(accel("Ctrl+Alt+Digit1").to_string(), "Ctrl+Alt+Digit1");
        assert_eq!(accel("Super+Shift+Alt+Ctrl+KeyT").to_string(), "Ctrl+Alt+Shift+Super+KeyT");
        assert_eq!(accel("Alt+F4").to_string(), "Alt+F4");
        assert_eq!(accel("F13").to_string(), "F13");
        assert_eq!(accel("Shift+F1").to_string(), "Shift+F1");
    }

    #[test]
    fn needs_ctrl_alt_or_super_unless_a_function_key() {
        for text in ["KeyT", "Shift+KeyT", "Space", "", "Ctrl+", "Ctrl+Alt", "Ctrl+Escape", "Ctrl+Ctrl+KeyA", "Hyper+KeyA", "Ctrl+t"] {
            assert!(text.parse::<Accel>().is_err(), "{text}");
        }
        assert!("Super+KeyF".parse::<Accel>().is_ok());
    }

    #[test]
    fn key_table_has_no_duplicates() {
        assert_eq!(KEYS.iter().map(|k| k.code).collect::<HashSet<_>>().len(), KEYS.len());
        assert_eq!(KEYS.iter().map(|k| k.xkb).collect::<HashSet<_>>().len(), KEYS.len());
    }

    #[test]
    fn positions_are_ctrl_alt_digits() {
        assert_eq!(Accel::position(1).to_string(), "Ctrl+Alt+Digit1");
        assert_eq!(Accel::position(9).to_string(), "Ctrl+Alt+Digit9");
    }

    #[test]
    fn converts_for_hyprland() {
        let a = accel("Ctrl+Alt+Digit1");
        assert_eq!((a.hyprland_combo().as_str(), a.hyprland_mods().as_str(), a.hyprland_key().as_str(), a.hyprland_mask()), ("CTRL + ALT + code:10", "CTRL ALT", "code:10", 12));
        let b = accel("Shift+Super+KeyQ");
        assert_eq!((b.hyprland_combo().as_str(), b.hyprland_mask()), ("SHIFT + SUPER + code:24", 65));
        assert_eq!(accel("F5").hyprland_combo(), "code:71");
    }

    #[test]
    fn converts_for_gnome() {
        assert_eq!(accel("Ctrl+Alt+Digit1").gnome(), "<Control><Alt>0x0a");
        assert_eq!(accel("Super+Shift+KeyT").gnome(), "<Shift><Super>0x1c");
        assert_eq!(accel("F12").gnome(), "0x60");
    }

    #[test]
    fn converts_for_qt() {
        assert_eq!(accel("Ctrl+Alt+Digit1").qt(), 0x0c00_0031);
        assert_eq!(accel("Super+Shift+KeyT").qt(), 0x1200_0054);
        assert_eq!(accel("Alt+F4").qt(), 0x0900_0033);
        assert_eq!(accel("Ctrl+Numpad1").qt(), 0x2400_0031);
    }

    #[test]
    fn every_key_is_known_to_the_global_shortcut_plugin() {
        use std::str::FromStr;
        for k in KEYS {
            assert!(tauri_plugin_global_shortcut::Code::from_str(k.code).is_ok(), "{}", k.code);
        }
    }
}
