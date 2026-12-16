use std::collections::VecDeque;
use std::sync::Mutex;

/// Capas recentes, limitadas tanto em quantidade quanto em bytes das data URLs.
pub(super) struct ThumbnailCache {
    entries: VecDeque<(String, String)>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl ThumbnailCache {
    pub const fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self { entries: VecDeque::new(), bytes: 0, max_entries, max_bytes }
    }

    pub fn get(&mut self, key: &str) -> Option<&str> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index)?;
        self.entries.push_back(entry);
        self.entries.back().map(|(_, data)| data.as_str())
    }

    fn insert(&mut self, key: String, data: String) -> bool {
        if self.max_entries == 0 || data.len() > self.max_bytes {
            return false;
        }
        if let Some(index) = self.entries.iter().position(|(k, _)| k == &key) {
            self.bytes -= self.entries.remove(index).unwrap().1.len();
        }
        while self.entries.len() >= self.max_entries || self.bytes + data.len() > self.max_bytes {
            self.bytes -= self.entries.pop_front().unwrap().1.len();
        }
        self.bytes += data.len();
        self.entries.push_back((key, data));
        true
    }
}

pub(super) fn get_or_fetch(cache: &Mutex<ThumbnailCache>, key: String, fetch: impl FnOnce() -> Option<String>) -> Option<String> {
    if cache.lock().unwrap().get(&key).is_some() {
        return Some(key);
    }
    // O fetch pode levar segundos: nunca segura o lock lido pelo comando síncrono do frontend.
    let data = fetch()?;
    cache.lock().unwrap().insert(key.clone(), data).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetching_does_not_lock_out_readers() {
        let cache = Mutex::new(ThumbnailCache::new(2, 100));
        cache.lock().unwrap().insert("previous".into(), "art".into());
        assert_eq!(
            get_or_fetch(&cache, "next".into(), || {
                let mut reader = cache.try_lock().expect("o download não pode bloquear leitores");
                assert_eq!(reader.get("previous"), Some("art"));
                Some("new art".into())
            }),
            Some("next".into())
        );
        assert_eq!(get_or_fetch(&cache, "next".into(), || panic!("cache hit não faz download")), Some("next".into()));
    }

    #[test]
    fn evicts_by_bytes_and_recency() {
        let mut cache = ThumbnailCache::new(3, 8);
        cache.insert("a".into(), "aaa".into());
        cache.insert("b".into(), "bbb".into());
        assert_eq!(cache.get("a"), Some("aaa"));
        cache.insert("c".into(), "ccc".into());
        assert!(cache.get("b").is_none());
        assert!(cache.get("a").is_some());
        assert_eq!(cache.bytes, 6);
        assert!(!cache.insert("oversized".into(), "123456789".into()));
        assert_eq!(cache.bytes, 6);
    }

    #[test]
    fn evicts_by_count_and_accounts_for_replacement() {
        let mut cache = ThumbnailCache::new(2, 100);
        cache.insert("a".into(), "aaa".into());
        cache.insert("b".into(), "bbb".into());
        cache.insert("c".into(), "ccc".into());
        assert!(cache.get("a").is_none());
        cache.insert("b".into(), "replacement".into());
        assert_eq!(cache.bytes, "replacement".len() + 3);
        assert_eq!(cache.entries.len(), 2);
    }
}
