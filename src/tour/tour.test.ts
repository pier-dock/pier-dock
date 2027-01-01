import { test } from "node:test";
import assert from "node:assert/strict";
import type { Config, PlatformInfo } from "../lib/ipc";
import { completedBy, dockShows, needsExtension, neighbour, progress, resolveStop, STOPS, type TourContext } from "./stops.ts";
import { fits } from "./fit.ts";

const config = { pinnedApps: [], widgets: [{ kind: "clock", enabled: false }], dockPosition: "bottom", hideTaskbar: false, showLauncher: false } as unknown as Config;
const platform = (over: Partial<PlatformInfo>) => ({ os: "linux", desktop: "other", windowList: "ok", hideNative: false, ...over }) as PlatformInfo;
const context = (over: Partial<PlatformInfo> = {}, patch: Partial<Config> = {}): TourContext => ({ config: { ...config, ...patch }, platform: platform(over), item: null });
const at = (id: string) => STOPS.findIndex((s) => s.id === id);
const target = (id: string, c: TourContext) => resolveStop(STOPS[at(id)], c).target;

test("walking forward skips result stops and the ones of other systems", () => {
  const ids = (c: TourContext) => {
    const seen: string[] = [];
    for (let i: number | null = 0; i !== null; i = neighbour(i, 1, c)) seen.push(STOPS[i].id);
    return seen;
  };
  assert.deepEqual(ids(context()), ["intro", "dockApp", "dockBack", "pin", "widget", "position", "system", "shortcuts", "launcher", "finish"]);
  assert.ok(ids(context({ os: "macos" })).includes("permissions"));
  assert.equal(neighbour(at("widget"), -1, context()), at("pin"));
  assert.equal(neighbour(0, -1, context()), null);
});

test("a result stop shares the dot of the stop that led to it", () => {
  const c = context();
  assert.deepEqual(progress(at("pinned"), c), progress(at("pin"), c));
  assert.equal(progress(at("dockApp"), c).step, 0);
  const last = progress(at("finish"), c);
  assert.equal(last.step, last.steps - 1);
});

test("the system stop points at what each system has", () => {
  assert.equal(target("system", context({ os: "windows", hideNative: true })), "replace-bar");
  assert.equal(target("system", context({ desktop: "hyprland" })), "system-status");
  assert.equal(target("system", context({ desktop: "gnome", windowList: "needs-extension" })), "install-extension");
  assert.equal(target("system", context({ desktop: "gnome" })), "install-extension");
  assert.equal(target("system", context({ desktop: "gnome", windowList: "needs-relogin" })), "system-status");
  assert.equal(target("system", context({ desktop: "gnome", hideNative: true })), "replace-bar");
  assert.equal(target("system", context({ desktop: "kde", hideNative: true })), "replace-bar");
  assert.equal(needsExtension(platform({ desktop: "kde" })), false);
});

test("the launcher stop goes where the launcher is", () => {
  const stop = STOPS[at("launcher")];
  assert.deepEqual(resolveStop(stop, context()), { window: "settings", target: "launcher-add" });
  assert.deepEqual(resolveStop(stop, context({}, { showLauncher: true })), { window: "dock", target: "dock-launcher" });
});

test("only the real change completes a stop", () => {
  const app = { id: "a", name: "A", target: "a" };
  assert.deepEqual(completedBy("pin", config, { ...config, pinnedApps: [app] }), { item: "a" });
  assert.equal(completedBy("pin", { ...config, pinnedApps: [app] }, config), null);
  const clock = { ...config, widgets: [{ kind: "clock", enabled: true }] } as unknown as Config;
  assert.deepEqual(completedBy("widget", config, clock), { item: "clock" });
  assert.equal(completedBy("widget", clock, config), null);
  assert.deepEqual(completedBy("position", config, { ...config, dockPosition: "left" }), { item: null });
  assert.deepEqual(completedBy("bar", config, { ...config, hideTaskbar: true }), { item: null });
  assert.deepEqual(completedBy("launcher", config, { ...config, showLauncher: true }), { item: null });
  assert.equal(completedBy("position", config, config), null);
  assert.equal(completedBy("click", config, config), null);
});

test("a bubble fits only inside the window and off the bar", () => {
  const view = { width: 400, height: 800 };
  const bar = { x: 8, y: 100, width: 64, height: 600 };
  assert.ok(fits({ x: 88, y: 300, width: 270, height: 130 }, bar, view));
  assert.equal(fits({ x: 150, y: 300, width: 270, height: 130 }, bar, view), false);
  assert.equal(fits({ x: 8, y: 662, width: 270, height: 130 }, bar, view), false);
});

test("on KDE the launcher stop stays in Settings, by the KRunner switch", () => {
  const stop = STOPS[at("launcher")];
  const kde = context({ desktop: "kde", shortcuts: true }, { showLauncher: true });
  assert.deepEqual(resolveStop(stop, kde), { window: "settings", target: "launcher-row" });
});

test("changing an app shortcut completes the shortcuts stop", () => {
  const before = context().config;
  assert.deepEqual(completedBy("shortcut", before, { ...before, appShortcuts: { a: "Ctrl+Alt+KeyK" } }), { item: null });
  assert.equal(completedBy("shortcut", before, before), null);
});

test("the dock only shows a stop that Settings holds there", () => {
  const { config } = context({}, { showLauncher: true });
  const view = (stop: string, hold: boolean) => ({ stop, hold, item: null });
  assert.equal(dockShows(view("launcher", true), config), true);
  // No KDE as configurações ficam com o passo e não seguram a dock.
  assert.equal(dockShows(view("launcher", false), config), false);
  // O último segura a dock à mostra, sem balão nela.
  assert.equal(dockShows(view("finish", true), config), false);
});
