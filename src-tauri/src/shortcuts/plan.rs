//! Da config para a lista de atalhos. A mesma regra vale no frontend (`src/lib/shortcuts.ts`).

use std::collections::BTreeMap;

use super::accel::Accel;
use super::registry::Binding;
use crate::config::AppEntry;

/// Os fixados do perfil ativo, na ordem da dock, e os atalhos personalizados (vazio = nenhum).
/// Quem não tem um personalizado fica com o `Ctrl+Alt+<posição>`, a não ser que um personalizado
/// tenha tomado essa combinação. Posições além dos fixados são dos apps abertos (`position:<n>`).
pub fn bindings(pinned: &[AppEntry], custom: &BTreeMap<String, String>) -> Vec<Binding> {
    let mut list: Vec<Binding> = Vec::new();
    for app in pinned {
        let Some(accel) = custom.get(&app.id).and_then(|text| text.parse::<Accel>().ok()) else { continue };
        if !list.iter().any(|b| b.accel == accel) {
            list.push(Binding { action: format!("app:{}", app.id), accel });
        }
    }
    for n in 1..=9 {
        let accel = Accel::position(n);
        let app = pinned.get(n - 1);
        if app.is_some_and(|app| custom.contains_key(&app.id)) || list.iter().any(|b| b.accel == accel) {
            continue;
        }
        let action = app.map_or_else(|| format!("position:{n}"), |app| format!("app:{}", app.id));
        list.push(Binding { action, accel });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(ids: &[&str]) -> Vec<AppEntry> {
        ids.iter().map(|id| AppEntry { id: (*id).into(), ..AppEntry::default() }).collect()
    }

    fn plan(ids: &[&str], custom: &[(&str, &str)]) -> Vec<String> {
        let custom = custom.iter().map(|(id, a)| (id.to_string(), a.to_string())).collect();
        bindings(&apps(ids), &custom).iter().map(|b| format!("{}={}", b.action, b.accel)).collect()
    }

    #[test]
    fn without_custom_ones_the_positions_keep_ctrl_alt_digits() {
        let list = plan(&["a", "b"], &[]);
        assert_eq!(list[..3], ["app:a=Ctrl+Alt+Digit1", "app:b=Ctrl+Alt+Digit2", "position:3=Ctrl+Alt+Digit3"]);
        assert_eq!(list.len(), 9);
    }

    #[test]
    fn a_custom_one_replaces_the_default_and_works_beyond_the_ninth() {
        let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        let list = plan(&ids, &[("a", "Super+KeyA"), ("b", ""), ("j", "Ctrl+Alt+KeyJ")]);
        assert_eq!(list[..3], ["app:a=Super+KeyA", "app:j=Ctrl+Alt+KeyJ", "app:c=Ctrl+Alt+Digit3"]);
        assert_eq!(list.len(), 9);
        assert!(!list.iter().any(|b| b.starts_with("app:b=") || b.ends_with("Digit1") || b.ends_with("Digit2")));
    }

    #[test]
    fn a_custom_combination_wins_over_the_default_of_a_position() {
        let list = plan(&["a", "b", "c"], &[("c", "Ctrl+Alt+Digit1")]);
        assert_eq!(list[..2], ["app:c=Ctrl+Alt+Digit1", "app:b=Ctrl+Alt+Digit2"]);
        assert!(!list.iter().any(|b| b.starts_with("app:a=")));
        // O app não fixado neste perfil não toma a posição.
        assert_eq!(plan(&["a"], &[("z", "Ctrl+Alt+Digit1")])[0], "app:a=Ctrl+Alt+Digit1");
    }

    #[test]
    fn it_follows_the_app_when_it_moves() {
        let custom = [("a", "Alt+KeyA")];
        assert_eq!(plan(&["a", "b"], &custom)[0], "app:a=Alt+KeyA");
        assert_eq!(plan(&["b", "a"], &custom)[..2], ["app:a=Alt+KeyA", "app:b=Ctrl+Alt+Digit1"]);
    }
}
