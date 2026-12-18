import { test } from "node:test";
import assert from "node:assert/strict";
import { addToFolder, createFolder, createFolderFromApps, dissolveFolder, removeFromFolder } from "./appFolders.ts";
import { applyOrder, removeItem, resolveOrder, unpinApp } from "./order.ts";

const app = (id: string) => ({ id, name: id, target: `/Applications/${id}.app` });
const base = {
  dockOrder: ["app:a", "app:b", "widget:clock", "app:c", "app:d"],
  widgetGroups: [],
  appFolders: [] as { id: string; name: string; members: string[] }[],
  pinnedApps: ["a", "b", "c", "d"].map(app),
  widgets: [{ kind: "clock" as const, enabled: true, size: "small" as const }],
  showStartButton: false,
  showLauncher: false,
};
const withFolder = (dragged = "c", target = "b") => ({ ...base, ...createFolder(base, dragged, target)! });

test("createFolder põe a pasta no lugar do alvo e reordena os fixados", () => {
  const config = withFolder();
  const [folder] = config.appFolders;
  assert.deepEqual(folder.members, ["b", "c"]);
  assert.deepEqual(config.dockOrder, ["app:a", `folder:${folder.id}`, "widget:clock", "app:d"]);
  assert.deepEqual(config.pinnedApps.map((p) => p.id), ["a", "b", "c", "d"]);
});

test("createFolder ignora o próprio app e apps que não estão fixados", () => {
  assert.equal(createFolder(base, "a", "a"), null);
  assert.equal(createFolder(base, "ghost", "a"), null);
});

test("addToFolder e removeFromFolder movem o app para dentro e para fora", () => {
  const config = withFolder();
  const id = config.appFolders[0].id;
  const added = { ...config, ...addToFolder(config, id, "a")! };
  assert.deepEqual(added.appFolders[0].members, ["b", "c", "a"]);
  assert.deepEqual(added.dockOrder, [`folder:${id}`, "widget:clock", "app:d"]);
  const removed = { ...added, ...removeFromFolder(added, id, "b")! };
  assert.deepEqual(removed.appFolders[0].members, ["c", "a"]);
  assert.deepEqual(removed.dockOrder, [`folder:${id}`, "app:b", "widget:clock", "app:d"]);
});

test("tirar um de dois desfaz a pasta no mesmo lugar", () => {
  const config = withFolder();
  const id = config.appFolders[0].id;
  const removed = { ...config, ...removeFromFolder(config, id, "c")! };
  assert.deepEqual(removed.appFolders, []);
  assert.deepEqual(removed.dockOrder, ["app:a", "app:b", "app:c", "widget:clock", "app:d"]);
  const unpinned = { ...config, ...unpinApp(config, "b") };
  assert.deepEqual(unpinned.appFolders, []);
  assert.deepEqual(unpinned.dockOrder, ["app:a", "app:c", "widget:clock", "app:d"]);
});

test("desfazer ou remover a pasta mantém os apps fixados", () => {
  const config = withFolder();
  const id = config.appFolders[0].id;
  for (const patch of [dissolveFolder(config, id), removeItem(config, `folder:${id}`)]) {
    assert.deepEqual(patch.appFolders, []);
    assert.deepEqual(patch.dockOrder, ["app:a", "app:b", "app:c", "widget:clock", "app:d"]);
    assert.equal(patch.pinnedApps, undefined);
  }
});

test("createFolderFromApps usa o lugar do primeiro escolhido", () => {
  const config = { ...base, ...createFolderFromApps(base, ["d", "a"])! };
  assert.equal(config.dockOrder[2], "app:c");
  assert.deepEqual(config.appFolders[0].members, ["d", "a"]);
  assert.equal(config.dockOrder[3], `folder:${config.appFolders[0].id}`);
  assert.equal(createFolderFromApps(base, ["a"]), null);
});

test("sem ordem salva a pasta fica com os apps, e arrastar a pasta leva os membros juntos", () => {
  const config = { ...withFolder(), dockOrder: [] as string[] };
  const key = `folder:${config.appFolders[0].id}`;
  assert.deepEqual(resolveOrder(config).filter((k) => !k.startsWith("divider:")), ["app:a", key, "app:d", "widget:clock"]);
  assert.deepEqual(applyOrder(config, [key, "app:a", "app:d", "widget:clock"]).pinnedApps.map((p) => p.id), ["b", "c", "a", "d"]);
});
