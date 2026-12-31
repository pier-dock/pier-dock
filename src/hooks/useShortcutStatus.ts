import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ipc, type KRunnerStatus, type ShortcutStatuses } from "../lib/ipc";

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

/** A situação do KRunner; `status` muda a cada aviso dos atalhos, e é quando ela é relida. */
export function useKRunner(status: ShortcutStatuses): KRunnerStatus {
  const [krunner, setKRunner] = useState<KRunnerStatus>({ available: false, keys: [], failed: false });
  useEffect(() => {
    ipc.krunnerStatus().then((k) => k && setKRunner(k)).catch(() => {});
  }, [status]);
  return krunner;
}

/** O atalho está registrado, até onde o sistema conta. */
export const isInactive = (status: ShortcutStatuses, action: string) => status[action] === "refused" || status[action] === "needs-extension";
