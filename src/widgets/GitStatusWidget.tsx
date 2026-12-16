import { GitBranch } from "lucide-react";
import { useT } from "../i18n";
import { useGitStatus } from "../hooks/useGitStatus";
import { Tile } from "./Tile";

export function GitStatusWidget({ wide }: { wide: boolean }) {
  const overview = useGitStatus();
  const t = useT().git;
  const repo = overview?.repos.find((r) => r.path === overview.focused);

  if (!repo || repo.error) {
    const label = repo ? t.tileError(repo.name) : t.tileEmpty;
    return (
      <Tile kind="git-status" label={label} className={`git-tile idle ${wide ? "wide" : "small"}`}>
        <GitBranch size={wide ? 22 : 18} strokeWidth={1.8} aria-hidden />
        {wide && <span className="git-idle-text">{label}</span>}
      </Tile>
    );
  }

  const state = repo.conflicts ? "conflict" : repo.files ? "dirty" : "clean";
  const summary = repo.conflicts ? t.conflicts(repo.conflicts) : repo.files ? t.files(repo.files) : t.clean;
  return (
    <Tile kind="git-status" label={t.tileLabel(repo.name, repo.branch, summary)} className={`git-tile ${state} ${wide ? "wide" : "small"}`}>
      {wide ? (
        <>
          <GitBranch size={20} strokeWidth={1.8} aria-hidden />
          <span className="git-body">
            <span className="git-branch">{repo.branch}</span>
            <span className="git-summary">{summary}</span>
          </span>
        </>
      ) : (
        <>
          <GitBranch size={17} strokeWidth={1.8} aria-hidden />
          <span className="git-count">{repo.conflicts || repo.files || "✓"}</span>
        </>
      )}
    </Tile>
  );
}
