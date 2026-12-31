//! O registro: recebe a lista inteira de `(ação, atalho)` e aplica no backend só o que mudou.
//! Não sabe o que são as ações (`app:<id>`, `position:<n>` e as que vierem).

use std::collections::BTreeMap;

use serde::Serialize;

use super::accel::Accel;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Active,
    /// O sistema recusou: a combinação é de outro programa.
    Refused,
    /// Registrado, mas o sistema não diz se vale.
    Unknown,
    /// A extensão do GNOME carregada é antiga demais para atalhos personalizados.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    NeedsExtension,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub action: String,
    pub accel: Accel,
}

pub trait Backend {
    /// Solta `removed` e registra `added`, devolvendo o resultado de cada um de `added`. `all` é a
    /// lista completa, para os backends que só trocam tudo de uma vez.
    fn apply(&mut self, removed: &[Binding], added: &[Binding], all: &[Binding]) -> Vec<Status>;
}

#[derive(Default)]
pub struct Registry {
    applied: BTreeMap<String, (Accel, Status)>,
}

impl Registry {
    pub const fn new() -> Self {
        Self { applied: BTreeMap::new() }
    }

    /// O que foi registrado antes já não existe no sistema (backend trocado ou reiniciado).
    pub fn forget(&mut self) {
        self.applied.clear();
    }

    pub fn statuses(&self) -> BTreeMap<String, Status> {
        self.applied.iter().map(|(action, (_, status))| (action.clone(), *status)).collect()
    }

    pub fn apply(&mut self, wanted: &[Binding], backend: &mut dyn Backend) {
        let keeps = |action: &str, accel: Accel| wanted.iter().any(|b| b.action == action && b.accel == accel);
        let removed: Vec<Binding> = self
            .applied
            .iter()
            // Um recusado nunca foi registrado: não há o que soltar.
            .filter(|(action, (accel, status))| *status != Status::Refused && !keeps(action, *accel))
            .map(|(action, (accel, _))| Binding { action: action.clone(), accel: *accel })
            .collect();
        self.applied.retain(|action, (accel, _)| keeps(action, *accel));
        // Os recusados são tentados de novo: o outro programa pode ter soltado a tecla.
        let added: Vec<Binding> = wanted.iter().filter(|b| self.applied.get(&b.action).is_none_or(|(_, s)| *s == Status::Refused)).cloned().collect();
        if removed.is_empty() && added.is_empty() {
            return;
        }
        let results = backend.apply(&removed, &added, wanted);
        for (binding, status) in added.into_iter().zip(results) {
            self.applied.insert(binding.action, (binding.accel, status));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        refuse: Vec<&'static str>,
    }

    impl Backend for Fake {
        fn apply(&mut self, removed: &[Binding], added: &[Binding], _all: &[Binding]) -> Vec<Status> {
            self.calls.extend(removed.iter().map(|b| format!("-{}", b.action)));
            self.calls.extend(added.iter().map(|b| format!("+{}", b.action)));
            added.iter().map(|b| if self.refuse.contains(&b.action.as_str()) { Status::Refused } else { Status::Active }).collect()
        }
    }

    fn binding(action: &str, accel: &str) -> Binding {
        Binding { action: action.into(), accel: accel.parse().unwrap() }
    }

    #[test]
    fn applies_only_the_differences_and_releases_first() {
        let (mut registry, mut backend) = (Registry::default(), Fake::default());
        let a = binding("app:a", "Ctrl+Alt+Digit1");
        registry.apply(&[a.clone(), binding("app:b", "Ctrl+Alt+Digit2")], &mut backend);
        assert_eq!(backend.calls, ["+app:a", "+app:b"]);
        backend.calls.clear();
        registry.apply(&[a.clone(), binding("app:b", "Ctrl+Alt+Digit2")], &mut backend);
        assert!(backend.calls.is_empty());
        registry.apply(&[a.clone(), binding("launcher", "Super+Space")], &mut backend);
        assert_eq!(backend.calls, ["-app:b", "+launcher"]);
        backend.calls.clear();
        // Trocar as teclas entre duas ações solta as duas antes de registrar.
        registry.apply(&[binding("app:a", "Super+Space"), binding("launcher", "Ctrl+Alt+Digit1")], &mut backend);
        assert_eq!(backend.calls, ["-app:a", "-launcher", "+app:a", "+launcher"]);
    }

    #[test]
    fn refused_ones_are_retried_and_never_released() {
        let (mut registry, mut backend) = (Registry::default(), Fake { refuse: vec!["app:a"], ..Fake::default() });
        let wanted = [binding("app:a", "Ctrl+Alt+KeyT")];
        registry.apply(&wanted, &mut backend);
        assert_eq!(registry.statuses()["app:a"], Status::Refused);
        backend.calls.clear();
        backend.refuse.clear();
        registry.apply(&wanted, &mut backend);
        assert_eq!(backend.calls, ["+app:a"]);
        assert_eq!(registry.statuses()["app:a"], Status::Active);

        let mut refused = Fake { refuse: vec!["app:a"], ..Fake::default() };
        registry.forget();
        registry.apply(&wanted, &mut refused);
        refused.calls.clear();
        registry.apply(&[], &mut refused);
        assert!(refused.calls.is_empty());
        assert!(registry.statuses().is_empty());
    }

    #[test]
    fn a_forgotten_backend_gets_everything_again() {
        let (mut registry, mut backend) = (Registry::default(), Fake::default());
        let wanted = [binding("app:a", "F13")];
        registry.apply(&wanted, &mut backend);
        registry.forget();
        backend.calls.clear();
        registry.apply(&wanted, &mut backend);
        assert_eq!(backend.calls, ["+app:a"]);
    }
}
