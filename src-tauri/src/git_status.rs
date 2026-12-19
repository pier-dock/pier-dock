use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::config::ConfigState;
use crate::util::ErrStr;

const TIMEOUT: Duration = Duration::from_secs(10);
const CACHE_FOR: Duration = Duration::from_secs(4);

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub path: String,
    pub name: String,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: u32,
    pub staged: u32,
    pub changed: u32,
    pub untracked: u32,
    pub conflicts: u32,
    pub error: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitOverview {
    pub focused: Option<String>,
    pub repos: Vec<RepoStatus>,
}

type Cached = (Instant, Vec<String>, Vec<RepoStatus>);

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn parse(output: &str) -> RepoStatus {
    let mut status = RepoStatus::default();
    let mut oid = "";
    let mut records = output.split('\0');
    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# ") {
            if let Some(value) = header.strip_prefix("branch.oid ") {
                oid = value;
            } else if let Some(value) = header.strip_prefix("branch.head ") {
                status.branch = value.to_string();
            } else if let Some(value) = header.strip_prefix("branch.ab ") {
                for part in value.split(' ') {
                    if let Some(n) = part.strip_prefix('+') {
                        status.ahead = n.parse().unwrap_or(0);
                    } else if let Some(n) = part.strip_prefix('-') {
                        status.behind = n.parse().unwrap_or(0);
                    }
                }
            }
            continue;
        }
        let bytes = record.as_bytes();
        match bytes.first() {
            Some(b'1' | b'2') if bytes.len() >= 4 => {
                status.files += 1;
                status.staged += u32::from(bytes[2] != b'.');
                status.changed += u32::from(bytes[3] != b'.');
                if bytes[0] == b'2' {
                    records.next();
                }
            }
            Some(b'u') => {
                status.files += 1;
                status.conflicts += 1;
            }
            Some(b'?') => {
                status.files += 1;
                status.untracked += 1;
            }
            _ => {}
        }
    }
    if status.branch == "(detached)" {
        status.branch = oid.chars().take(7).collect();
    }
    status
}

fn git_program() -> &'static str {
    #[cfg(unix)]
    for candidate in ["/opt/homebrew/bin/git", "/usr/local/bin/git", "/usr/bin/git"] {
        if Path::new(candidate).exists() {
            return candidate;
        }
    }
    "git"
}

pub(crate) fn run_git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(git_program());
    command
        .arg("-C")
        .arg(dir)
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().err_str()?;
    let drain = |mut stream: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let stdout = drain(Box::new(child.stdout.take().unwrap()));
    let stderr = drain(Box::new(child.stderr.take().unwrap()));
    let started = Instant::now();
    let exit = loop {
        if let Some(exit) = child.try_wait().err_str()? {
            break exit;
        }
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err("git timed out".into());
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    if exit.success() {
        Ok(stdout)
    } else {
        Err(stderr.lines().next().unwrap_or("git failed").to_string())
    }
}

fn read_repo(path: &str) -> RepoStatus {
    let dir = Path::new(path);
    let mut status = match run_git(dir, &["status", "--porcelain=v2", "--branch", "-z"]) {
        Ok(output) => parse(&output),
        Err(error) => RepoStatus { error: Some(error), ..RepoStatus::default() },
    };
    status.path = path.to_string();
    status.name = dir.file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    status
}

fn read_all(paths: &[String]) -> Vec<RepoStatus> {
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, cached_paths, repos)) = cache.as_ref() {
        if at.elapsed() < CACHE_FOR && cached_paths == paths {
            return repos.clone();
        }
    }
    let repos: Vec<RepoStatus> = std::thread::scope(|scope| {
        let handles: Vec<_> = paths.iter().map(|path| scope.spawn(move || read_repo(path))).collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    *cache = Some((Instant::now(), paths.to_vec(), repos.clone()));
    repos
}

#[tauri::command]
pub async fn git_overview(app: AppHandle) -> Result<GitOverview, String> {
    let (paths, pinned) = {
        let state = app.state::<ConfigState>();
        let config = state.0.lock().unwrap();
        (config.dev_repos.clone(), config.dev_repo_pinned.clone())
    };
    tauri::async_runtime::spawn_blocking(move || GitOverview {
        focused: crate::dev_repo::focused(&paths, pinned.as_deref(), &crate::agent_sessions::recent_cwds()),
        repos: read_all(&paths),
    })
    .await
    .err_str()
}

fn repositories_in(dir: &Path) -> Vec<PathBuf> {
    let is_root = |path: &Path| path.join(".git").exists();
    if is_root(dir) {
        return vec![dir.to_path_buf()];
    }
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| is_root(path))
        .collect();
    children.sort();
    if !children.is_empty() {
        return children;
    }
    run_git(dir, &["rev-parse", "--show-toplevel"])
        .map(|root| vec![PathBuf::from(root.trim_end_matches(['\r', '\n']))])
        .unwrap_or_default()
}

#[tauri::command]
pub async fn pick_dev_repos(app: AppHandle, window: WebviewWindow) -> Result<Vec<String>, String> {
    let lang = crate::i18n::current(&app);
    let dialog = app.dialog().file().set_parent(&window).set_title(lang.t("Escolher repositório Git", "Choose a Git repository", "Git deposu seçin"));
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder()).await.err_str()? else {
        return Ok(Vec::new());
    };
    let dir = picked.into_path().err_str()?;
    let found = tauri::async_runtime::spawn_blocking(move || repositories_in(&dir)).await.err_str()?;
    if found.is_empty() {
        return Err(lang.t("nenhum repositório Git nessa pasta", "no Git repository in that folder", "bu klasörde Git deposu yok").to_string());
    }
    Ok(found.into_iter().map(|path| path.components().collect::<PathBuf>().to_string_lossy().into_owned()).collect())
}

#[tauri::command]
pub fn open_dev_repo(app: AppHandle, path: String) -> Result<(), String> {
    let known = app.state::<ConfigState>().0.lock().unwrap().dev_repos.contains(&path);
    if !known {
        return Err("unknown repository".into());
    }
    app.opener().open_path(path, None::<&str>).err_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(records: &[&str]) -> String {
        records.iter().map(|r| format!("{r}\0")).collect()
    }

    #[test]
    fn reads_branch_and_divergence() {
        let status = parse(&join(&["# branch.oid abc1234def", "# branch.head feature/x", "# branch.upstream origin/feature/x", "# branch.ab +2 -3"]));
        assert_eq!(status.branch, "feature/x");
        assert_eq!((status.ahead, status.behind, status.files), (2, 3, 0));
    }

    #[test]
    fn detached_head_shows_the_short_oid() {
        let status = parse(&join(&["# branch.oid abc1234def5678", "# branch.head (detached)"]));
        assert_eq!(status.branch, "abc1234");
    }

    #[test]
    fn counts_each_kind_of_entry() {
        let status = parse(&join(&[
            "# branch.head main",
            "1 M. N... 100644 100644 100644 a b staged.rs",
            "1 .M N... 100644 100644 100644 a b changed.rs",
            "1 MM N... 100644 100644 100644 a b both.rs",
            "u UU N... 100644 100644 100644 100644 a b c conflict.rs",
            "? new file.txt",
        ]));
        assert_eq!((status.files, status.staged, status.changed, status.untracked, status.conflicts), (5, 2, 2, 1, 1));
    }

    #[test]
    fn the_original_path_of_a_rename_is_not_an_entry() {
        let status = parse(&join(&["2 R. N... 100644 100644 100644 a b R100 new.rs", "? looks-untracked", "? real"]));
        assert_eq!((status.files, status.staged, status.untracked), (2, 1, 1));
    }

    #[test]
    fn a_real_merge_conflict_is_counted() {
        let dir = std::env::temp_dir().join(format!("pier-git-conflict-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let mut full = vec!["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"];
            full.extend_from_slice(args);
            run_git(&dir, &full)
        };
        let commit = |content: &str| {
            std::fs::write(dir.join("a.txt"), content).unwrap();
            git(&["add", "a.txt"]).unwrap();
            git(&["commit", "-q", "-m", content]).unwrap();
        };
        git(&["init", "-q", "-b", "trunk"]).unwrap();
        commit("base");
        git(&["switch", "-q", "-c", "other"]).unwrap();
        commit("theirs");
        git(&["switch", "-q", "trunk"]).unwrap();
        commit("ours");
        assert!(git(&["merge", "other"]).is_err());
        let status = read_repo(&dir.to_string_lossy());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(status.error, None);
        assert_eq!((status.files, status.conflicts), (1, 1));
    }

    #[test]
    fn a_project_folder_yields_every_repository_inside_it() {
        let dir = std::env::temp_dir().join(format!("pier-git-project-{}", std::process::id()));
        for name in ["web", "api", "docs"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        run_git(&dir.join("web"), &["init", "-q"]).unwrap();
        run_git(&dir.join("api"), &["init", "-q"]).unwrap();
        let found = repositories_in(&dir);
        let single = repositories_in(&dir.join("api"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, vec![dir.join("api"), dir.join("web")]);
        assert_eq!(single, vec![dir.join("api")]);
    }

    #[test]
    fn reads_a_real_repository() {
        let dir = std::env::temp_dir().join(format!("pier-git-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init", "-q", "-b", "trunk"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        let status = read_repo(&dir.to_string_lossy());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(status.error, None);
        assert_eq!(status.branch, "trunk");
        assert_eq!((status.files, status.untracked), (1, 1));
    }
}
