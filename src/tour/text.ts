import type { PlatformInfo } from "../lib/ipc";
import type { Dict } from "../i18n";
import { offersKRunner, type StopId } from "./stops";

interface TextContext {
  platform: PlatformInfo | null;
  panel: string;
  /** O lançador já está na dock. */
  launcherInDock: boolean;
  missingExtension: boolean;
}

/** O título e as frases de um passo. Só o do sistema muda com o ambiente e tem até duas. */
export function tourText(t: Dict["tour"], id: Exclude<StopId, "intro">, { platform, panel, launcherInDock, missingExtension }: TextContext) {
  const stop = t.stops[id];
  const title = stop.title;
  if (id === "shortcuts" && platform?.shortcuts === false) return { title, text: [t.system.noShortcuts] };
  if (id === "launcher" && offersKRunner(platform)) return { title, text: launcherInDock ? [t.launcherKrunner] : [t.launcherKrunner, t.launcherTick] };
  if (id === "launcher" && launcherInDock) return { title, text: [t.stops.launcherAdded.text] };
  if (id !== "system") return { title, text: [t.stops[id].text] };
  const s = t.system;
  let text: string[];
  if (platform?.desktop === "gnome" && missingExtension) text = [s.extension];
  else if (platform?.desktop === "gnome" && platform.windowList === "needs-relogin") text = [s.relogin];
  else if (platform?.desktop === "kde") {
    const problem = !platform.hideNative || panel === "waiting" ? s.kdeWaiting : panel === "failed" ? s.kdeFailed : null;
    text = [problem ?? s.kde, s.kdeByHand];
  } else text = [!platform?.hideNative ? s.nothing : platform.os === "macos" ? s.replaceMac : s.replace];
  return { title, text };
}
