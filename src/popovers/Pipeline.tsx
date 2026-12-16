import { Workflow } from "lucide-react";
import { ipc } from "../lib/ipc";
import { usePipeline } from "../hooks/usePipeline";
import { runDuration } from "../lib/pipeline";
import { RunIcon } from "../widgets/PipelineWidget";
import { ActionFooter } from "../ui/ActionFooter";
import { useT } from "../i18n";

export function PipelinePanel() {
  const data = usePipeline();
  const t = useT().pipeline;
  const tab = data?.status === "no-token" ? "github" : "widgets";

  return (
    <>
      <header className="popover-header">
        <span className="popover-heading">{t.title}</span>
        {data?.repo && <span className="popover-meta pipeline-repo">{data.repo}</span>}
      </header>
      <div className="popover-body">
        {!data ? null : data.status === "ok" && data.runs.length > 0 ? (
          <ul className="list" aria-label={t.title}>
            {data.runs.map((run) => (
              <li key={run.id}>
                <button className="pipeline-row" title={t.open} onClick={() => ipc.openPipelineRun(run.url).catch(console.error)}>
                  <RunIcon state={run.state} size={18} />
                  <span className="pipeline-row-main">
                    <span className="list-title pipeline-row-title">{run.title || run.workflow}</span>
                    <span className="list-sub">
                      {[run.workflow, run.branch, t.states[run.state], runDuration(run, Date.now())].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <div className="popover-empty">
            <span className="empty-icon">
              <Workflow size={22} />
            </span>
            <span className="empty-title">{t.empty[data.status]}</span>
            {data.error && <span className="popover-meta pipeline-error">{data.error}</span>}
          </div>
        )}
      </div>
      {data && data.status !== "ok" && data.status !== "error" && (
        <ActionFooter context="" actions={[{ label: t.configure, keys: "↵", onClick: () => ipc.openSettings(tab) }]} />
      )}
    </>
  );
}
