import type { PipelineRun } from "./ipc";

export function runDuration(run: Pick<PipelineRun, "state" | "startedAt" | "updatedAt">, now: number): string {
  const start = Date.parse(run.startedAt);
  const end = run.state === "running" ? now : Date.parse(run.updatedAt);
  if (!Number.isFinite(start) || !Number.isFinite(end)) return "";
  const seconds = Math.max(0, Math.round((end - start) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}
