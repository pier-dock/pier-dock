//! Tela cheia por monitor. São dois casos: o app que ganha um Space só dele (vídeos no navegador,
//! o botão verde) e a janela comum esticada sobre o monitor inteiro (jogos sem borda, tela cheia
//! "não nativa").
//!
//! O primeiro só aparece numa SPI do WindowServer (a mesma que yabai e AltTab usam): num monitor
//! com entalhe, a janela em tela cheia nativa para abaixo dele e tem o mesmo retângulo de uma
//! maximizada.

use std::ffi::c_void;

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::uuid::CFUUIDRef;
use objc2::rc::autoreleasepool;
use objc2_foundation::{NSPoint, NSRect};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGGetDisplaysWithPoint(point: NSPoint, max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> NSRect;
    fn CGDisplayCreateUUIDFromDisplayID(display: u32) -> CFUUIDRef;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFArrayRef;
    fn CGRectMakeWithDictionaryRepresentation(dictionary: CFDictionaryRef, rect: *mut NSRect) -> bool;
    fn CGSMainConnectionID() -> i32;
    fn CGSCopyManagedDisplaySpaces(connection: i32) -> CFArrayRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFUUIDCreateString(allocator: *const c_void, uuid: CFUUIDRef) -> CFStringRef;
}

const ON_SCREEN_ONLY: u32 = 1;
const EXCLUDE_DESKTOP_ELEMENTS: u32 = 16;
/// `type` do Space de um app em tela cheia (ou de dois, lado a lado).
const FULLSCREEN_SPACE: i64 = 4;
const SLACK: f64 = 1.0;

/// Há um app em tela cheia no monitor que contém `point` (pontos, como em `cursor_points`)?
/// `menu_bar_shown` recebe a origem do monitor, em pontos: com a barra de menus oculta
/// automaticamente uma janela só maximizada também cobre a tela, então vale apenas o Space.
pub fn active(point: (f64, f64), menu_bar_shown: impl FnOnce((f64, f64)) -> bool) -> bool {
    autoreleasepool(|_| {
        let mut display = 0;
        let mut count = 0;
        let error = unsafe { CGGetDisplaysWithPoint(NSPoint::new(point.0, point.1), 1, &mut display, &mut count) };
        if error != 0 || count == 0 {
            return false;
        }
        if on_fullscreen_space(display) {
            return true;
        }
        let bounds = unsafe { CGDisplayBounds(display) };
        menu_bar_shown((bounds.origin.x, bounds.origin.y)) && front_window_on(bounds).is_some_and(|window| covers(window, bounds))
    })
}

fn items(array: CFArrayRef) -> Vec<CFDictionary> {
    if array.is_null() {
        return Vec::new();
    }
    let array: CFArray = unsafe { CFArray::wrap_under_create_rule(array) };
    array.iter().filter_map(|item| unsafe { CFType::wrap_under_get_rule(*item) }.downcast()).collect()
}

fn value(dictionary: &CFDictionary, key: &str) -> Option<CFType> {
    let key = CFString::new(key);
    let value = dictionary.find(key.as_CFTypeRef())?;
    Some(unsafe { CFType::wrap_under_get_rule(*value as CFTypeRef) })
}

fn number(dictionary: &CFDictionary, key: &str) -> Option<CFNumber> {
    value(dictionary, key)?.downcast()
}

fn display_uuid(display: u32) -> Option<String> {
    let uuid = unsafe { CGDisplayCreateUUIDFromDisplayID(display) };
    if uuid.is_null() {
        return None;
    }
    let uuid = unsafe { CFType::wrap_under_create_rule(uuid as CFTypeRef) };
    let text = unsafe { CFUUIDCreateString(std::ptr::null(), uuid.as_CFTypeRef() as CFUUIDRef) };
    (!text.is_null()).then(|| unsafe { CFString::wrap_under_create_rule(text) }.to_string())
}

/// O `type` do Space à mostra no monitor.
fn current_space_type(display: u32) -> Option<i64> {
    let uuid = display_uuid(display)?;
    let displays = items(unsafe { CGSCopyManagedDisplaySpaces(CGSMainConnectionID()) });
    let entry = displays.iter().find(|entry| {
        let id = value(entry, "Display Identifier").and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string());
        // "Main" é o único item quando os monitores não têm Spaces separados.
        id.is_some_and(|id| id == "Main" || id.eq_ignore_ascii_case(&uuid))
    })?;
    let space: CFDictionary = value(entry, "Current Space")?.downcast()?;
    number(&space, "type")?.to_i64()
}

fn on_fullscreen_space(display: u32) -> bool {
    current_space_type(display) == Some(FULLSCREEN_SPACE)
}

/// A janela comum (camada 0) mais à frente no monitor, tirando as do Pier.
fn front_window_on(display: NSRect) -> Option<NSRect> {
    let own = i64::from(std::process::id());
    // A lista vem da frente para trás.
    items(unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP_ELEMENTS, 0) }).iter().find_map(|window| {
        if number(window, "kCGWindowLayer")?.to_i64()? != 0
            || number(window, "kCGWindowOwnerPID")?.to_i64()? == own
            || number(window, "kCGWindowAlpha")?.to_f64()? <= 0.0
        {
            return None;
        }
        let bounds: CFDictionary = value(window, "kCGWindowBounds")?.downcast()?;
        let mut rect = NSRect::default();
        let read = unsafe { CGRectMakeWithDictionaryRepresentation(bounds.as_concrete_TypeRef(), &mut rect) };
        (read && overlaps(rect, display)).then_some(rect)
    })
}

fn edges(rect: NSRect) -> (f64, f64, f64, f64) {
    (rect.origin.x, rect.origin.y, rect.origin.x + rect.size.width, rect.origin.y + rect.size.height)
}

fn overlaps(window: NSRect, display: NSRect) -> bool {
    let (left, top, right, bottom) = edges(window);
    let (x0, y0, x1, y1) = edges(display);
    right > x0 + SLACK && left < x1 - SLACK && bottom > y0 + SLACK && top < y1 - SLACK
}

fn covers(window: NSRect, display: NSRect) -> bool {
    let (left, top, right, bottom) = edges(window);
    let (x0, y0, x1, y1) = edges(display);
    left <= x0 + SLACK && top <= y0 + SLACK && right >= x1 - SLACK && bottom >= y1 - SLACK
}

#[cfg(test)]
mod tests {
    use objc2_foundation::NSSize;

    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn only_a_window_over_the_whole_display_covers_it() {
        let display = rect(0.0, 0.0, 1512.0, 982.0);
        assert!(covers(display, display));
        assert!(!covers(rect(0.0, 38.0, 1512.0, 944.0), display));
        assert!(!covers(rect(0.0, 0.0, 756.0, 982.0), display));
    }

    #[test]
    fn a_window_on_the_neighbour_display_does_not_overlap() {
        let display = rect(0.0, 0.0, 1512.0, 982.0);
        assert!(overlaps(rect(100.0, 100.0, 400.0, 300.0), display));
        assert!(!overlaps(rect(1512.0, 0.0, 1920.0, 1080.0), display));
        assert!(!overlaps(rect(0.0, -1080.0, 1920.0, 1080.0), display));
    }

    #[test]
    #[ignore = "smoke test: depende da sessão gráfica da máquina"]
    fn reads_the_current_space_and_front_window() {
        let mut display = 0;
        let mut count = 0;
        assert_eq!(unsafe { CGGetDisplaysWithPoint(NSPoint::new(1.0, 1.0), 1, &mut display, &mut count) }, 0);
        let bounds = unsafe { CGDisplayBounds(display) };
        println!("space type: {:?}", current_space_type(display));
        println!("display: {:?}, front window: {:?}", edges(bounds), front_window_on(bounds).map(edges));
        assert!(current_space_type(display).is_some());
    }
}
