import type { AppFolder, Config } from "../lib/ipc";
import { newGroupId } from "./groups.ts";
import { activeFolders, appKey, applyOrder, folderKey, resolveOrder, type OrderConfig } from "./order.ts";

export { dissolveFolder } from "./order.ts";

const folderOfApp = (config: OrderConfig, appId: string) => activeFolders(config).find((folder) => folder.members.includes(appId));
const isPinned = (config: OrderConfig, appId: string) => config.pinnedApps.some((p) => p.id === appId);

/** Grava as pastas e a ordem, mantendo `pinnedApps` (e o Ctrl+Alt+N) na ordem da dock. */
function withFolders(config: OrderConfig, appFolders: AppFolder[], order: string[]): Partial<Config> {
  const { dockOrder, pinnedApps } = applyOrder({ ...config, appFolders }, order);
  return { appFolders, dockOrder, pinnedApps };
}

/** Tira o app da pasta em que ele está; ele volta logo depois dela, ou a pasta de um só se desfaz. */
function detach(config: OrderConfig, appId: string): OrderConfig {
  const folder = folderOfApp(config, appId);
  const order = resolveOrder(config);
  if (!folder) return { ...config, dockOrder: order };
  const members = folder.members.filter((member) => member !== appId);
  const keep = members.length >= 2;
  return {
    ...config,
    appFolders: keep
      ? config.appFolders.map((f) => (f.id === folder.id ? { ...f, members } : f))
      : config.appFolders.filter((f) => f.id !== folder.id),
    dockOrder: order.flatMap((key) => {
      if (key !== folderKey(folder.id)) return [key];
      return keep ? [key, appKey(appId)] : [...members, appId].map(appKey);
    }),
  };
}

/** Cria uma pasta no lugar de `targetId`, com `draggedId` depois dele. */
export function createFolder(config: OrderConfig, draggedId: string, targetId: string): Partial<Config> | null {
  if (draggedId === targetId || !isPinned(config, draggedId) || !isPinned(config, targetId)) return null;
  const targetFolder = folderOfApp(config, targetId);
  if (targetFolder) return addToFolder(config, targetFolder.id, draggedId);

  const detached = detach(config, draggedId);
  const folder: AppFolder = { id: newGroupId(), name: "", members: [targetId, draggedId] };
  const order = resolveOrder(detached)
    .filter((key) => key !== appKey(draggedId))
    .map((key) => (key === appKey(targetId) ? folderKey(folder.id) : key));
  return withFolders(detached, [...(detached.appFolders ?? []), folder], order);
}

/** Acrescenta um app fixado a uma pasta, tirando-o da anterior. */
export function addToFolder(config: OrderConfig, folderId: string, appId: string): Partial<Config> | null {
  const folder = activeFolders(config).find((f) => f.id === folderId);
  if (!folder || !isPinned(config, appId)) return null;
  if (folder.members.includes(appId)) return {};
  const detached = detach(config, appId);
  const appFolders = detached.appFolders.map((f) => (f.id === folderId ? { ...f, members: [...f.members, appId] } : f));
  return withFolders(detached, appFolders, resolveOrder(detached).filter((key) => key !== appKey(appId)));
}

/** Tira um app da pasta; ele continua fixado. */
export function removeFromFolder(config: OrderConfig, folderId: string, appId: string): Partial<Config> | null {
  if (folderOfApp(config, appId)?.id !== folderId) return null;
  const detached = detach(config, appId);
  return withFolders(detached, detached.appFolders, detached.dockOrder);
}

/** Cria uma pasta com os apps escolhidos nas configurações, no lugar do primeiro. */
export function createFolderFromApps(config: OrderConfig, appIds: string[]): Partial<Config> | null {
  const free = [...new Set(appIds)].filter((id) => isPinned(config, id) && !folderOfApp(config, id));
  if (free.length < 2) return null;
  const folder: AppFolder = { id: newGroupId(), name: "", members: free };
  const rest = new Set(free.slice(1).map(appKey));
  const order = resolveOrder(config)
    .filter((key) => !rest.has(key))
    .map((key) => (key === appKey(free[0]) ? folderKey(folder.id) : key));
  return withFolders(config, [...(config.appFolders ?? []), folder], order);
}

export function renameFolder(config: OrderConfig, folderId: string, name: string): Partial<Config> {
  return { appFolders: (config.appFolders ?? []).map((f) => (f.id === folderId ? { ...f, name } : f)) };
}
