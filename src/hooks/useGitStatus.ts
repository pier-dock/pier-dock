import { useEffect, useState } from "react";
import { ipc, type GitOverview } from "../lib/ipc";
import { setActiveInterval } from "../lib/dockActivity";
import { useConfig } from "../store/config";

export function useGitStatus(): GitOverview | null {
  const [overview, setOverview] = useState<GitOverview | null>(null);
  const repos = useConfig((s) => s.config?.devRepos);
  const pinned = useConfig((s) => s.config?.devRepoPinned);
  useEffect(() => {
    let current = true;
    const load = () =>
      ipc
        .gitOverview()
        .then((next) => current && setOverview(next))
        .catch(() => {});
    load();
    const stop = setActiveInterval(load, 5000);
    return () => {
      current = false;
      stop();
    };
  }, [repos, pinned]);
  return overview;
}
