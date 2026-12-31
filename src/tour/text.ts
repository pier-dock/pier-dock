import type { PlatformInfo } from "../lib/ipc";
import type { Dict } from "../i18n";
import type { StopId } from "./stops";

interface TextContext {
  platform: PlatformInfo | null;
  panel: string;
  shortcut: string;
  missingExtension: boolean;
}

/** O título e as frases de um passo. Só o do sistema muda com o ambiente e tem até duas. */
export function tourText(t: Dict["tour"], id: Exclude<StopId, "intro">, { platform, panel, shortcut, missingExtension }: TextContext) {
  const stop = t.stops[id];
  const title = stop.title;
  if (id === "shortcuts") return { title, text: [platform?.shortcuts === false ? t.system.noShortcuts : t.shortcuts(shortcut)] };
  if (id !== "system") return { title, text: [t.stops[id].text] };
  const s = t.system;
  let text: string[];
  if (platform?.desktop === "gnome" && missingExtension) text = [s.extension];
  else if (platform?.desktop === "gnome" && platform.windowList === "needs-relogin") text = [s.relogin];
  else if (platform?.desktop === "kde") {
    const problem = !platform.hideNative || panel === "waiting" ? s.kdeWaiting : panel === "failed" ? s.kdeFailed : null;
    text = [problem ?? s.kde, s.kdeByHand];
  } else text = [platform?.hideNative ? s.replace : s.nothing];
  return { title, text };
}
