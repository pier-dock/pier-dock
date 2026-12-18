import type { AppFolder, Config, WidgetGroup, WidgetKind } from "../lib/ipc";

/** Ordem livre dos itens da dock. `pinnedApps` e `widgets` guardam os dados; `dockOrder`, só a posição. */
export type OrderConfig = Pick<
  Config,
  "dockOrder" | "widgetGroups" | "appFolders" | "pinnedApps" | "widgets" | "showStartButton" | "showLauncher"
>;

export const START_KEY = "start";
/** Lançador de apps do Pier (o `start` abre o menu do sistema). */
export const LAUNCHER_KEY = "launcher";
export const appKey = (id: string) => `app:${id}`;
export const widgetKey = (kind: string) => `widget:${kind}`;
export const groupKey = (id: string) => `group:${id}`;
export const isGroupKey = (key: string) => key.startsWith("group:");
export const groupIdOf = (key: string) => key.slice("group:".length);
export const folderKey = (id: string) => `folder:${id}`;
export const isFolderKey = (key: string) => key.startsWith("folder:");
export const folderIdOf = (key: string) => key.slice("folder:".length);
export const isDivider = (key: string) => key.startsWith("divider:");

/** Grupos que aparecem na dock: pelo menos dois membros ligados. */
export function activeGroups(config: OrderConfig): WidgetGroup[] {
  const enabled = new Set(config.widgets.filter((w) => w.enabled).map((w) => w.kind));
  return (config.widgetGroups ?? [])
    .map((group) => ({ ...group, members: [...new Set(group.members)].filter((kind) => enabled.has(kind)) }))
    .filter((group) => group.members.length >= 2);
}

/** Widgets que estão dentro de um grupo ativo; eles não ocupam um lugar próprio na dock. */
export function groupedKinds(config: OrderConfig): Set<string> {
  return new Set(activeGroups(config).flatMap((group) => group.members));
}

/** Pastas que aparecem na dock: pelo menos dois apps fixados. */
export function activeFolders(config: OrderConfig): AppFolder[] {
  const pinned = new Set(config.pinnedApps.map((p) => p.id));
  return (config.appFolders ?? [])
    .map((folder) => ({ ...folder, members: [...new Set(folder.members)].filter((id) => pinned.has(id)) }))
    .filter((folder) => folder.members.length >= 2);
}

/** O lugar de cada app fixado: a própria chave ou a da pasta em que ele está. */
function appSlots(config: OrderConfig): string[] {
  const folderOf = new Map(activeFolders(config).flatMap((folder) => folder.members.map((id) => [id, folderKey(folder.id)] as const)));
  return [...new Set(config.pinnedApps.map((p) => folderOf.get(p.id) ?? appKey(p.id)))];
}

/** Itens que devem estar na dock, sem separadores. */
function itemKeys(config: OrderConfig): string[] {
  const groups = activeGroups(config);
  const grouped = new Set<string>(groups.flatMap((group) => group.members));
  return [
    ...(config.showStartButton ? [START_KEY] : []),
    ...(config.showLauncher ? [LAUNCHER_KEY] : []),
    ...appSlots(config),
    ...groups.map((group) => groupKey(group.id)),
    ...config.widgets.filter((w) => w.enabled && !grouped.has(w.kind)).map((w) => widgetKey(w.kind)),
  ];
}

/** Grupo de um widget na ordem padrão: mídia, GitHub, IA ou sistema. */
function widgetGroup(kind: string): string {
  if (kind === "media") return "media";
  if (kind === "ai-usage" || kind === "ai-agents") return "ai";
  return kind.startsWith("github-") ? "github" : "system";
}

/**
 * Ordem de quem ainda não arrumou a dock: botão de apps, apps, mídia, GitHub e sistema, com um
 * separador entre cada grupo. Widgets agrupados dão lugar ao cartão do grupo, na categoria do
 * primeiro membro.
 */
function legacyOrder(config: OrderConfig): string[] {
  const groups = new Map<string, string[]>([
    ["start", [...(config.showStartButton ? [START_KEY] : []), ...(config.showLauncher ? [LAUNCHER_KEY] : [])]],
    ["apps", appSlots(config)],
  ]);
  const active = activeGroups(config);
  const groupOf = new Map<string, WidgetGroup>();
  for (const group of active) for (const kind of group.members) groupOf.set(kind, group);
  const emitted = new Set<string>();
  for (const w of config.widgets.filter((w) => w.enabled)) {
    const group = groupOf.get(w.kind);
    if (group) {
      if (emitted.has(group.id)) continue;
      emitted.add(group.id);
      const bucket = widgetGroup(w.kind);
      groups.set(bucket, [...(groups.get(bucket) ?? []), groupKey(group.id)]);
      continue;
    }
    const bucket = widgetGroup(w.kind);
    groups.set(bucket, [...(groups.get(bucket) ?? []), widgetKey(w.kind)]);
  }
  return [...groups]
    .filter(([, keys]) => keys.length)
    .flatMap(([group, keys], i) => (i === 0 ? keys : [`divider:${group}`, ...keys]));
}

/**
 * Ordem a renderizar: a salva, sem itens que não existem mais (app desafixado, widget desligado,
 * grupo dissolvido) e com os que ainda não têm lugar (app recém-fixado, widget recém-ligado) no fim.
 */
export function resolveOrder(config: OrderConfig): string[] {
  if (!config.dockOrder.length) return legacyOrder(config);
  const valid = new Set(itemKeys(config));
  const seen = new Set<string>();
  const kept = config.dockOrder.filter((key) => {
    if (seen.has(key) || (!isDivider(key) && !valid.has(key))) return false;
    seen.add(key);
    return true;
  });
  return [...kept, ...[...valid].filter((key) => !seen.has(key))];
}

/**
 * Salva uma nova ordem e reordena `pinnedApps` e `widgets` para acompanhá-la — assim o Ctrl+Alt+N
 * e as listas das configurações seguem a ordem da dock. Widgets desligados vão para o fim e os
 * agrupados ficam na posição do grupo.
 */
export function applyOrder(config: OrderConfig, keys: string[]): Pick<Config, "dockOrder" | "pinnedApps" | "widgets"> {
  const rank = new Map(keys.map((key, i) => [key, i]));
  const groupOf = new Map<string, string>();
  for (const group of activeGroups(config)) for (const kind of group.members) groupOf.set(kind, groupKey(group.id));
  const widgetPos = (kind: string) => {
    const grouped = groupOf.get(kind);
    if (grouped) {
      const position = rank.get(grouped);
      if (position !== undefined) return position;
    }
    return rank.get(widgetKey(kind)) ?? Number.MAX_SAFE_INTEGER;
  };
  const folderOf = new Map(activeFolders(config).flatMap((folder) => folder.members.map((id) => [id, folderKey(folder.id)] as const)));
  const appPos = (id: string) => rank.get(folderOf.get(id) ?? appKey(id)) ?? Number.MAX_SAFE_INTEGER;
  return {
    dockOrder: keys,
    pinnedApps: [...config.pinnedApps].sort((a, b) => appPos(a.id) - appPos(b.id)),
    widgets: [...config.widgets].sort((a, b) => widgetPos(a.kind) - widgetPos(b.kind)),
  };
}

/** Tira um item da dock: desafixa o app, desliga o widget, esconde o botão de apps ou apaga o separador. */
export function removeItem(config: OrderConfig, key: string): Partial<Config> {
  const dockOrder = resolveOrder(config).filter((k) => k !== key);
  if (key === START_KEY) return { dockOrder, showStartButton: false };
  if (key === LAUNCHER_KEY) return { dockOrder, showLauncher: false };
  if (key.startsWith("app:")) return unpinApp(config, key.slice("app:".length));
  if (isFolderKey(key)) {
    // Desfaz a pasta no mesmo lugar; os apps continuam fixados.
    return dissolveFolder(config, folderIdOf(key));
  }
  if (isGroupKey(key)) {
    const id = groupIdOf(key);
    return { dockOrder, widgetGroups: (config.widgetGroups ?? []).filter((group) => group.id !== id) };
  }
  if (key.startsWith("widget:")) {
    const kind = key.slice("widget:".length) as WidgetKind;
    const group = (config.widgetGroups ?? []).find((g) => g.members.includes(kind));
    return {
      dockOrder,
      widgets: config.widgets.map((w) => (w.kind === kind ? { ...w, enabled: false } : w)),
      ...(group
        ? {
            widgetGroups: (config.widgetGroups ?? [])
              .map((g) => (g.id === group.id ? { ...g, members: g.members.filter((member) => member !== kind) } : g))
              .filter((g) => g.members.length > 0),
          }
        : {}),
    };
  }
  return { dockOrder };
}

export function addDivider(config: OrderConfig): Partial<Config> {
  return { dockOrder: [...resolveOrder(config), `divider:${Date.now().toString(36)}`] };
}

/**
 * Move `key` uma posição para cima (-1) ou para baixo (+1) entre os itens que passam em `among`
 * (só os apps, só os widgets…); os outros itens ficam onde estão. `null` se não dá para mover.
 */
export function moveAmong(
  config: OrderConfig,
  key: string,
  delta: -1 | 1,
  among: (key: string) => boolean,
): Pick<Config, "dockOrder" | "pinnedApps" | "widgets"> | null {
  const keys = resolveOrder(config);
  const slots = keys.flatMap((k, i) => (among(k) ? [i] : []));
  const from = slots.findIndex((i) => keys[i] === key);
  const to = from + delta;
  if (from < 0 || to < 0 || to >= slots.length) return null;
  const next = [...keys];
  [next[slots[from]], next[slots[to]]] = [next[slots[to]], next[slots[from]]];
  return applyOrder(config, next);
}

/** Troca a chave da pasta por `keys` na ordem salva, no mesmo lugar. */
function replaceFolderKey(order: string[], id: string, keys: string[]): string[] {
  return order.flatMap((key) => (key === folderKey(id) ? keys : [key]));
}

/** Desfaz a pasta, devolvendo os apps à dock na posição em que ela estava. */
export function dissolveFolder(config: OrderConfig, id: string): Partial<Config> {
  const folder = (config.appFolders ?? []).find((f) => f.id === id);
  if (!folder) return {};
  return {
    dockOrder: replaceFolderKey(resolveOrder(config), id, folder.members.map(appKey)),
    appFolders: (config.appFolders ?? []).filter((f) => f.id !== id),
  };
}

/** Desafixa um app; a pasta que ficar com menos de dois se desfaz no mesmo lugar. */
export function unpinApp(config: OrderConfig, appId: string): Partial<Config> {
  const pinnedApps = config.pinnedApps.filter((p) => p.id !== appId);
  const folder = (config.appFolders ?? []).find((f) => f.members.includes(appId));
  const order = resolveOrder(config).filter((key) => key !== appKey(appId));
  if (!folder) return { dockOrder: order, pinnedApps };
  const members = folder.members.filter((member) => member !== appId);
  const keep = members.length >= 2;
  return {
    pinnedApps,
    dockOrder: keep ? order : replaceFolderKey(order, folder.id, members.map(appKey)),
    appFolders: keep
      ? (config.appFolders ?? []).map((f) => (f.id === folder.id ? { ...f, members } : f))
      : (config.appFolders ?? []).filter((f) => f.id !== folder.id),
  };
}
