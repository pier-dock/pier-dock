import type { Config, PlatformInfo } from "../lib/ipc";

export type StopId =
  | "intro"
  | "system"
  | "dockApp"
  | "dockBack"
  | "pin"
  | "pinned"
  | "widget"
  | "widgetAdded"
  | "position"
  | "permissions"
  | "shortcuts"
  | "launcher"
  | "launcherAdded"
  | "finish";

export type StopTab = "general" | "apps" | "widgets" | "appearance";

export interface TourContext {
  config: Config;
  platform: PlatformInfo | null;
  /** App ou widget que o usuário acabou de pôr na dock. */
  item: string | null;
}

/** O que, além de "Avançar", conclui o passo: um gesto na dock ou uma mudança na config. */
export type Completion = "click" | "context" | "pin" | "widget" | "position" | "bar" | "shortcut" | "launcher";

export interface Stop {
  id: StopId;
  window: "settings" | "dock" | ((c: TourContext) => "settings" | "dock");
  tab?: StopTab;
  /** Valor de `data-guide` do alvo. Com vários elementos iguais, `all` cobre todos; sem, o primeiro. */
  target?: string | ((c: TourContext) => string);
  all?: boolean;
  completes?: Completion;
  /** O ponteiro que ensina o gesto. */
  pointer?: "click" | "context";
  /** Só aparece quando o passo anterior é concluído de verdade, e divide o ponto de progresso com ele. */
  follows?: boolean;
  when?: (c: TourContext) => boolean;
}

/** Falta a extensão do GNOME: sem ela não há janelas no Wayland, nem como esconder o Dash no X11. */
export const needsExtension = (p: PlatformInfo | null) =>
  p?.windowList === "needs-extension" || (p?.desktop === "gnome" && p.windowList === "ok" && !p.hideNative);

export const offersKRunner = (p: PlatformInfo | null) => p?.desktop === "kde" && p.shortcuts !== false;

const systemTarget = ({ platform }: TourContext) =>
  platform?.desktop === "gnome" && needsExtension(platform) ? "install-extension" : platform?.hideNative ? "replace-bar" : "system-status";

export const STOPS: Stop[] = [
  { id: "intro", window: "settings" },
  // Antes dos passos da dock: a barra do sistema na mesma borda a cobriria.
  { id: "system", window: "settings", tab: "general", target: systemTarget, completes: "bar" },
  { id: "dockApp", window: "dock", target: "dock-app", completes: "click", pointer: "click" },
  { id: "dockBack", window: "dock", target: "dock-bar", completes: "context", pointer: "context" },
  { id: "pin", window: "settings", tab: "apps", target: "apps-pin", completes: "pin", pointer: "click" },
  { id: "pinned", window: "dock", target: ({ item }) => `app:${item}`, follows: true },
  { id: "widget", window: "settings", tab: "widgets", target: "widget-add", completes: "widget", pointer: "click" },
  // O painel que o clique abre cobre o balão: o passo termina com ele.
  { id: "widgetAdded", window: "dock", target: ({ item }) => `widget:${item}`, completes: "click", follows: true },
  { id: "position", window: "settings", tab: "appearance", target: "dock-position", completes: "position", pointer: "click" },
  { id: "permissions", window: "settings", tab: "general", target: "permissions", when: ({ platform }) => platform?.os === "macos" },
  {
    id: "shortcuts",
    window: "settings",
    tab: "apps",
    // Sem atalhos neste ambiente, só a coluna.
    target: ({ platform }) => (platform?.shortcuts === false ? "shortcut-column" : "shortcut-cell"),
    completes: "shortcut",
    pointer: "click",
  },
  {
    id: "launcher",
    // No KDE o passo fica nas configurações, onde está a opção do KRunner.
    window: (c) => (c.config.showLauncher && !offersKRunner(c.platform) ? "dock" : "settings"),
    tab: "apps",
    target: (c) => (offersKRunner(c.platform) ? "launcher-row" : c.config.showLauncher ? "dock-launcher" : "launcher-add"),
    completes: "launcher",
    pointer: "click",
  },
  { id: "launcherAdded", window: "dock", target: "dock-launcher", completes: "click", follows: true },
  { id: "finish", window: "settings", tab: "general", target: "guide-reopen" },
];

export function resolveStop(stop: Stop, context: TourContext) {
  return {
    window: typeof stop.window === "function" ? stop.window(context) : stop.window,
    target: typeof stop.target === "function" ? stop.target(context) : stop.target,
  };
}

/**
 * A dock mostra este passo? Ela não sabe a plataforma, da qual a janela do passo pode depender; `hold`
 * vem das configurações, que sabem.
 */
export function dockShows(view: { stop: string; hold: boolean; item: string | null }, config: Config) {
  const stop = STOPS.find((s) => s.id === view.stop);
  return !!stop && view.hold && resolveStop(stop, { config, platform: null, item: view.item }).window === "dock";
}

/** O próximo passo na direção dada, pulando os que não valem aqui; `null` depois do último. */
export function neighbour(from: number, direction: 1 | -1, context: TourContext): number | null {
  for (let i = from + direction; i >= 0 && i < STOPS.length; i += direction) {
    const stop = STOPS[i];
    if (!stop.follows && (stop.when?.(context) ?? true)) return i;
  }
  return null;
}

/** Posição e total dos pontos de progresso; a abertura não tem ponto. */
export function progress(index: number, context: TourContext) {
  const own = (i: number): number => (STOPS[i].follows ? own(i - 1) : i);
  const dots = STOPS.flatMap((s, i) => (s.id !== "intro" && !s.follows && (s.when?.(context) ?? true) ? [i] : []));
  return { step: dots.indexOf(own(index)), steps: dots.length };
}

/** A mudança na config que conclui o passo, e o que entrou na dock com ela. */
export function completedBy(completion: Completion | undefined, before: Config, after: Config): { item: string | null } | null {
  switch (completion) {
    case "pin": {
      const app = after.pinnedApps.find((a) => !before.pinnedApps.some((b) => b.id === a.id));
      return app ? { item: app.id } : null;
    }
    case "widget": {
      const widget = after.widgets.find((w) => w.enabled && !before.widgets.some((b) => b.kind === w.kind && b.enabled));
      return widget ? { item: widget.kind } : null;
    }
    case "position":
      return after.dockPosition !== before.dockPosition ? { item: null } : null;
    case "bar":
      return after.hideTaskbar !== before.hideTaskbar ? { item: null } : null;
    case "shortcut":
      return JSON.stringify(after.appShortcuts) !== JSON.stringify(before.appShortcuts) ? { item: null } : null;
    case "launcher":
      return after.showLauncher && !before.showLauncher ? { item: null } : null;
    default:
      return null;
  }
}
