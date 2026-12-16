import { FolderOpen, GitBranch, Pin } from "lucide-react";
import { ipc, type RepoStatus } from "../lib/ipc";
import { useGitStatus } from "../hooks/useGitStatus";
import { useConfig } from "../store/config";
import { ActionFooter } from "../ui/ActionFooter";
import { useT } from "../i18n";

function title(repo: RepoStatus, repos: RepoStatus[]) {
  const parts = (path: string) => path.split(/[\\/]/).filter(Boolean);
  const parent = (path: string) => parts(path).slice(0, -1).join("/");
  const siblings = repos.filter((other) => parent(other.path) === parent(repo.path)).length;
  const folder = parts(repo.path).slice(-2, -1)[0];
  return siblings > 1 && folder ? `${folder} / ${repo.name}` : repo.name;
}

function detail(repo: RepoStatus, t: ReturnType<typeof useT>["git"]) {
  if (repo.error) return repo.error;
  const parts = [repo.branch];
  if (repo.ahead) parts.push(`↑${repo.ahead}`);
  if (repo.behind) parts.push(`↓${repo.behind}`);
  if (repo.conflicts) parts.push(t.conflicts(repo.conflicts));
  if (repo.staged) parts.push(t.staged(repo.staged));
  if (repo.changed) parts.push(t.changed(repo.changed));
  if (repo.untracked) parts.push(t.untracked(repo.untracked));
  if (!repo.files) parts.push(t.clean);
  return parts.join(" · ");
}

export function GitStatusPanel() {
  const overview = useGitStatus();
  const update = useConfig((s) => s.update);
  const pinned = useConfig((s) => s.config?.devRepoPinned ?? null);
  const t = useT().git;
  const repos = overview?.repos ?? [];

  return (
    <>
      <header className="popover-header">
        <span className="popover-heading">{t.title}</span>
        {repos.length > 0 && <span className="popover-meta">{pinned ? t.modePinned : t.modeAuto}</span>}
      </header>
      <div className="popover-body">
        {overview && repos.length === 0 ? (
          <div className="popover-empty">
            <span className="empty-icon">
              <GitBranch size={22} />
            </span>
            <span className="empty-title">{t.empty}</span>
            <span className="popover-meta">{t.emptyHint}</span>
          </div>
        ) : (
          <ul className="list" aria-label={t.title}>
            {repos.map((repo) => (
              <li key={repo.path} className={`git-row ${repo.path === overview?.focused ? "focused" : ""}`}>
                <span className="git-row-main" title={repo.path}>
                  <span className="list-title">{title(repo, repos)}</span>
                  <span className={`list-sub ${repo.conflicts || repo.error ? "git-danger" : ""}`}>{detail(repo, t)}</span>
                </span>
                <button
                  className="icon-button"
                  aria-pressed={repo.path === pinned}
                  aria-label={repo.path === pinned ? t.unpin(repo.name) : t.pin(repo.name)}
                  title={repo.path === pinned ? t.unpin(repo.name) : t.pin(repo.name)}
                  onClick={() => update({ devRepoPinned: repo.path === pinned ? null : repo.path })}
                >
                  <Pin size={15} />
                </button>
                <button className="icon-button" aria-label={t.open(repo.name)} title={t.open(repo.name)} onClick={() => ipc.openDevRepo(repo.path).catch(console.error)}>
                  <FolderOpen size={15} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      <ActionFooter context="" actions={[{ label: t.manage, keys: "↵", onClick: () => ipc.openSettings("widgets") }]} />
    </>
  );
}
