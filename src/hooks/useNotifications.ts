import { useEffect, useState } from "react";
import { ipc, type CenterState } from "../lib/ipc";

function usePolling<T>(read: () => Promise<T>, intervalMs: number): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => {
    const refresh = () => read().then(setValue).catch(() => {});
    refresh();
    const id = setInterval(refresh, intervalMs);
    return () => clearInterval(id);
  }, [read, intervalMs]);
  return value;
}

/** Centro de notificações (dunst): grupos por app, não-lidos e apps silenciados. */
export const useNotifications = () => usePolling(ipc.notificationCenter, 2000) as CenterState | null;
