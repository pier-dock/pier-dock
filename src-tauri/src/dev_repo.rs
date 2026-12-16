use std::path::Path;

pub fn focused(repos: &[String], pinned: Option<&str>, recent_cwds: &[String]) -> Option<String> {
    if let Some(pinned) = pinned.filter(|p| repos.iter().any(|r| r == p)) {
        return Some(pinned.to_string());
    }
    for cwd in recent_cwds {
        let containing = repos
            .iter()
            .filter(|repo| Path::new(cwd).starts_with(repo))
            .max_by_key(|repo| Path::new(repo).components().count());
        if let Some(repo) = containing {
            return Some(repo.clone());
        }
    }
    repos.first().cloned()
}

#[cfg(test)]
mod tests {
    use super::focused;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn follows_the_most_recent_session_inside_a_known_repo() {
        let repos = list(&["/code/a", "/code/b"]);
        let cwds = list(&["/elsewhere", "/code/b/src", "/code/a"]);
        assert_eq!(focused(&repos, None, &cwds).as_deref(), Some("/code/b"));
    }

    #[test]
    fn the_innermost_repo_wins() {
        let repos = list(&["/code", "/code/nested"]);
        assert_eq!(focused(&repos, None, &list(&["/code/nested/src"])).as_deref(), Some("/code/nested"));
    }

    #[test]
    fn a_sibling_with_the_same_prefix_does_not_match() {
        let repos = list(&["/code/first", "/code/app"]);
        assert_eq!(focused(&repos, None, &list(&["/code/app-two"])).as_deref(), Some("/code/first"));
    }

    #[test]
    fn a_pin_wins_while_it_is_still_in_the_list() {
        let repos = list(&["/code/a", "/code/b"]);
        let cwds = list(&["/code/a"]);
        assert_eq!(focused(&repos, Some("/code/b"), &cwds).as_deref(), Some("/code/b"));
        assert_eq!(focused(&repos, Some("/code/gone"), &cwds).as_deref(), Some("/code/a"));
    }

    #[test]
    fn nothing_configured_means_no_focus() {
        assert_eq!(focused(&[], None, &list(&["/code/a"])), None);
    }
}
