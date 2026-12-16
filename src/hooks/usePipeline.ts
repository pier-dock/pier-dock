import { useEffect, useState } from "react";
import { ipc, type PipelineData } from "../lib/ipc";
import { setActiveInterval } from "../lib/dockActivity";
import { useConfig } from "../store/config";

export function usePipeline(): PipelineData | null {
  const [data, setData] = useState<PipelineData | null>(null);
  const repos = useConfig((s) => s.config?.devRepos);
  const pinned = useConfig((s) => s.config?.devRepoPinned);
  useEffect(() => {
    let current = true;
    const load = () =>
      ipc
        .pipelineStatus()
        .then((next) => current && setData(next))
        .catch(() => {});
    load();
    const stop = setActiveInterval(load, 10_000);
    return () => {
      current = false;
      stop();
    };
  }, [repos, pinned]);
  return data;
}
