use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::config::ConfigState;
use crate::git_status::run_git;
use crate::util::ErrStr;

const RUNNING_TTL: Duration = Duration::from_secs(18);
const IDLE_TTL: Duration = Duration::from_secs(115);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub workflow: String,
    pub title: String,
    pub branch: String,
    pub state: String,
    pub started_at: String,
    pub updated_at: String,
    pub url: String,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PipelineData {
    pub status: String,
    pub repo: String,
    pub runs: Vec<Run>,
    pub error: Option<String>,
}

impl PipelineData {
    fn only(status: &str) -> Self {
        Self { status: status.into(), ..Self::default() }
    }
}

type Cached = (Instant, String, PipelineData);

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn github_slug(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let path = if let Some(rest) = remote.strip_prefix("git@github.com:") {
        rest
    } else {
        let (_, rest) = remote.split_once("://")?;
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let host = host.split_once(':').map_or(host, |(h, _)| h);
        if !host.eq_ignore_ascii_case("github.com") {
            return None;
        }
        path
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let valid = |part: &str| !part.is_empty() && part != "." && part != ".." && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (valid(owner) && valid(name)).then(|| format!("{owner}/{name}"))
}

fn run_state(status: &str, conclusion: &str) -> &'static str {
    if status != "completed" {
        return "running";
    }
    match conclusion {
        "success" => "success",
        "failure" | "timed_out" | "startup_failure" => "failed",
        _ => "other",
    }
}

fn parse_runs(response: &Value) -> Vec<Run> {
    let text = |run: &Value, key: &str| run.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let Some(runs) = response.get("workflow_runs").and_then(Value::as_array) else { return Vec::new() };
    runs.iter()
        .filter_map(|run| {
            Some(Run {
                id: run.get("id")?.as_i64()?,
                workflow: text(run, "name"),
                title: text(run, "display_title"),
                branch: text(run, "head_branch"),
                state: run_state(&text(run, "status"), &text(run, "conclusion")).into(),
                started_at: Some(text(run, "run_started_at")).filter(|s| !s.is_empty()).unwrap_or_else(|| text(run, "created_at")),
                updated_at: text(run, "updated_at"),
                url: text(run, "html_url"),
            })
        })
        .collect()
}

async fn fetch(token: &str, slug: &str, branch: Option<&str>) -> Result<Vec<Run>, String> {
    let client = reqwest::Client::builder().user_agent("pier").timeout(Duration::from_secs(15)).build().err_str()?;
    let get = |branch: Option<&str>| {
        let mut request = client
            .get(format!("https://api.github.com/repos/{slug}/actions/runs"))
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .query(&[("per_page", "5")]);
        if let Some(branch) = branch {
            request = request.query(&[("branch", branch)]);
        }
        async move { request.send().await.err_str()?.error_for_status().err_str()?.json::<Value>().await.err_str() }
    };
    if let Some(branch) = branch {
        let runs = parse_runs(&get(Some(branch)).await?);
        if !runs.is_empty() {
            return Ok(runs);
        }
    }
    Ok(parse_runs(&get(None).await?))
}

fn ttl(data: &PipelineData) -> Duration {
    if data.runs.iter().any(|r| r.state == "running") {
        RUNNING_TTL
    } else {
        IDLE_TTL
    }
}

#[tauri::command]
pub async fn pipeline_status(app: AppHandle) -> Result<PipelineData, String> {
    let (paths, pinned) = {
        let state = app.state::<ConfigState>();
        let config = state.0.lock().unwrap();
        (config.dev_repos.clone(), config.dev_repo_pinned.clone())
    };
    let local = tauri::async_runtime::spawn_blocking(move || {
        let path = crate::dev_repo::focused(&paths, pinned.as_deref(), &crate::agent_sessions::recent_cwds())?;
        let dir = Path::new(&path);
        let slug = run_git(dir, &["remote", "get-url", "origin"]).ok().and_then(|remote| github_slug(&remote));
        let branch = run_git(dir, &["symbolic-ref", "--short", "-q", "HEAD"]).ok().map(|b| b.trim().to_string());
        Some((slug, branch))
    })
    .await
    .err_str()?;

    let Some((slug, branch)) = local else { return Ok(PipelineData::only("no-repo")) };
    let Some(slug) = slug else { return Ok(PipelineData::only("no-github")) };
    let key = format!("{slug}@{}", branch.as_deref().unwrap_or_default());
    if let Some((at, cached_key, data)) = CACHE.lock().unwrap().as_ref() {
        if *cached_key == key && at.elapsed() < ttl(data) {
            return Ok(data.clone());
        }
    }
    let Some((token, _)) = tauri::async_runtime::spawn_blocking(crate::github::token).await.err_str()? else {
        return Ok(PipelineData::only("no-token"));
    };
    let data = match fetch(&token, &slug, branch.as_deref()).await {
        Ok(runs) => PipelineData { status: "ok".into(), repo: slug, runs, error: None },
        Err(error) => PipelineData { status: "error".into(), repo: slug, runs: Vec::new(), error: Some(error) },
    };
    *CACHE.lock().unwrap() = Some((Instant::now(), key, data.clone()));
    Ok(data)
}

#[tauri::command]
pub fn open_pipeline_run(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("unexpected run url".into());
    }
    app.opener().open_url(url, None::<&str>).err_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_owner_and_name_from_every_remote_style() {
        for remote in ["https://github.com/pier-dock/pier-dock.git\n", "git@github.com:pier-dock/pier-dock.git", "ssh://git@github.com/pier-dock/pier-dock", "https://user@github.com/pier-dock/pier-dock/"] {
            assert_eq!(github_slug(remote).as_deref(), Some("pier-dock/pier-dock"), "{remote}");
        }
    }

    #[test]
    fn other_hosts_and_odd_paths_are_not_github() {
        for remote in ["https://gitlab.com/a/b.git", "https://github.com.evil.dev/a/b", "git@bitbucket.org:a/b.git", "/srv/git/repo.git", "https://github.com/a/b/../c", "https://github.com/a/.."] {
            assert_eq!(github_slug(remote), None, "{remote}");
        }
    }

    #[test]
    fn maps_status_and_conclusion() {
        assert_eq!(run_state("queued", ""), "running");
        assert_eq!(run_state("in_progress", ""), "running");
        assert_eq!(run_state("completed", "success"), "success");
        assert_eq!(run_state("completed", "timed_out"), "failed");
        assert_eq!(run_state("completed", "cancelled"), "other");
    }

    #[test]
    fn parses_workflow_runs() {
        let runs = parse_runs(&json!({ "workflow_runs": [{
            "id": 7, "name": "CI", "display_title": "fix: x", "head_branch": "main",
            "status": "completed", "conclusion": "failure",
            "run_started_at": "2026-12-16T10:00:00Z", "updated_at": "2026-12-16T10:03:20Z",
            "html_url": "https://github.com/a/b/actions/runs/7"
        }]}));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].workflow.as_str(), runs[0].state.as_str()), ("CI", "failed"));
    }

    #[test]
    #[ignore = "smoke test: calls the real GitHub API with the local token"]
    fn fetches_real_runs() {
        let (token, _) = crate::github::token().expect("no token");
        let runs = tauri::async_runtime::block_on(fetch(&token, "pier-dock/pier-dock", Some("feature/local-ports-widget"))).unwrap();
        for run in &runs {
            println!("{} {} {} {}", run.state, run.workflow, run.branch, run.url);
        }
        assert!(!runs.is_empty());
    }
}
