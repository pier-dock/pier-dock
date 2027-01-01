import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ipc, type ShortcutStatuses } from "../lib/ipc";

/** Como o sistema respondeu a cada atalho, por ação. */
export function useShortcutStatus(): ShortcutStatuses {
  const [status, setStatus] = useState<ShortcutStatuses>({});
  useEffect(() => {
    let fresh = false;
    const unlisten = listen<ShortcutStatuses>("shortcuts-changed", (e) => {
      fresh = true;
      setStatus(e.payload);
    });
    void unlisten.then(() => ipc.shortcutStatus()).then((s) => !fresh && s && setStatus(s)).catch(() => {});
    return () => {
      unlisten.then((f) => f());
    };
  }, []);
  return status;
}

/** O atalho está registrado, até onde o sistema conta. */
export const isInactive = (status: ShortcutStatuses, action: string) => status[action] === "refused" || status[action] === "needs-extension";
