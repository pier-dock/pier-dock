import { useCallback, useEffect, useState } from "react";
import { ipc, type LocalPort } from "../lib/ipc";
import { setActiveInterval } from "../lib/dockActivity";

export function useLocalPorts(): [LocalPort[] | null, () => void] {
  const [ports, setPorts] = useState<LocalPort[] | null>(null);
  const refresh = useCallback(() => {
    ipc.localPorts().then(setPorts).catch(() => {});
  }, []);
  useEffect(() => {
    refresh();
    return setActiveInterval(refresh, 5000);
  }, [refresh]);
  return [ports, refresh];
}
