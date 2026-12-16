import { CircleCheck, CircleSlash, CircleX, LoaderCircle, Workflow } from "lucide-react";
import { useT } from "../i18n";
import { usePipeline } from "../hooks/usePipeline";
import { runDuration } from "../lib/pipeline";
import type { PipelineRun } from "../lib/ipc";
import { Tile } from "./Tile";

const ICONS = { running: LoaderCircle, success: CircleCheck, failed: CircleX, other: CircleSlash };

export function RunIcon({ state, size }: { state: PipelineRun["state"]; size: number }) {
  const Icon = ICONS[state];
  return <Icon className={`pipeline-icon ${state}`} size={size} strokeWidth={2} aria-hidden />;
}

export function PipelineWidget({ wide }: { wide: boolean }) {
  const data = usePipeline();
  const t = useT().pipeline;
  const run = data?.status === "ok" ? data.runs[0] : undefined;

  if (!run) {
    const label = t.tileIdle[data?.status ?? "ok"];
    return (
      <Tile kind="pipeline" label={label} className={`pipeline-tile idle ${wide ? "wide" : "small"}`}>
        <Workflow size={wide ? 22 : 18} strokeWidth={1.8} aria-hidden />
      </Tile>
    );
  }

  return (
    <Tile kind="pipeline" label={t.tileLabel(run.workflow, t.states[run.state], run.branch)} className={`pipeline-tile ${run.state} ${wide ? "wide" : "small"}`}>
      <RunIcon state={run.state} size={wide ? 22 : 20} />
      {wide && (
        <span className="pipeline-body">
          <span className="pipeline-name">{run.workflow}</span>
          <span className="pipeline-sub">{runDuration(run, Date.now())}</span>
        </span>
      )}
    </Tile>
  );
}
