import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { appForAction, assignShortcut, formatShortcut, KEY_LABELS, recordShortcut, restoreShortcut, shortcutBindings, shortcutOwner, type KeyPress } from "./shortcuts.ts";

const press = (code: string, mods: Partial<KeyPress> = {}): KeyPress => ({ code, key: "", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
const apps = (...ids: string[]) => ids.map((id) => ({ id, name: id.toUpperCase() }));
const list = (ids: string[], custom: Record<string, string> = {}) => [...shortcutBindings(apps(...ids), custom)].map(([a, k]) => `${a}=${k}`);

test("as teclas aceitas são as mesmas do Rust", () => {
  const rust = readFileSync(new URL("../../src-tauri/src/shortcuts/accel.rs", import.meta.url), "utf8");
  const table = rust.slice(rust.indexOf("keys! {"), rust.indexOf("pub fn key("));
  const codes = [...table.matchAll(/"(\w+)" \d+ "/g)].map((m) => m[1]);
  assert.deepEqual(codes.sort(), [...KEY_LABELS.keys()].sort());
});

test("grava a combinação na ordem canônica", () => {
  assert.deepEqual(recordShortcut(press("KeyT", { metaKey: true, shiftKey: true, altKey: true, ctrlKey: true })), { kind: "ok", accel: "Ctrl+Alt+Shift+Super+KeyT" });
  assert.deepEqual(recordShortcut(press("F5")), { kind: "ok", accel: "F5" });
  assert.deepEqual(recordShortcut(press("KeyF"), true), { kind: "ok", accel: "Super+KeyF" });
});

test("exige Ctrl, Alt ou Super, menos nas teclas de função", () => {
  assert.equal(recordShortcut(press("KeyT")).kind, "needs-modifier");
  assert.equal(recordShortcut(press("KeyT", { shiftKey: true })).kind, "needs-modifier");
  assert.equal(recordShortcut(press("ControlLeft", { ctrlKey: true })).kind, "pending");
  assert.equal(recordShortcut(press("OSLeft")).kind, "pending");
  assert.equal(recordShortcut(press("CapsLock", { ctrlKey: true })).kind, "unsupported");
});

test("mostra os símbolos do Mac no macOS", () => {
  assert.equal(formatShortcut("Ctrl+Alt+Digit1", "macos"), "⌃ ⌥ 1");
  assert.equal(formatShortcut("Shift+Super+KeyT", "macos"), "⇧ ⌘ T");
  assert.equal(formatShortcut("Ctrl+Alt+Digit1", "linux"), "Ctrl Alt 1");
  assert.equal(formatShortcut("Super+PageUp", "windows"), "Win PgUp");
});

test("sem personalizado, as nove posições ficam com Ctrl+Alt", () => {
  const bindings = list(["a", "b"]);
  assert.deepEqual(bindings.slice(0, 3), ["app:a=Ctrl+Alt+Digit1", "app:b=Ctrl+Alt+Digit2", "position:3=Ctrl+Alt+Digit3"]);
  assert.equal(bindings.length, 9);
});

test("o personalizado segue o app, passa da nona posição e vence o padrão", () => {
  assert.equal(shortcutBindings(apps("b", "a"), { a: "Alt+KeyA" }).get("app:a"), "Alt+KeyA");
  const ten = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
  assert.equal(shortcutBindings(apps(...ten), { j: "Super+KeyJ" }).get("app:j"), "Super+KeyJ");
  const taken = shortcutBindings(apps("a", "b", "c"), { c: "Ctrl+Alt+Digit1", b: "" });
  assert.equal(taken.get("app:c"), "Ctrl+Alt+Digit1");
  assert.equal(taken.has("app:a"), false);
  assert.equal(taken.has("app:b"), false);
});

test("a ação abre o fixado pelo id ou o app da posição", () => {
  const dock = [{ key: "app:a", pinned: {} }, { key: "run:x" }];
  assert.equal(appForAction(dock, "app:a"), dock[0]);
  assert.equal(appForAction(dock, "position:2"), dock[1]);
  assert.equal(appForAction(dock, "position:3"), undefined);
  assert.equal(appForAction(dock, "launcher"), undefined);
});

test("conflito, limpar e restaurar", () => {
  const custom = { a: "Super+KeyA", gone: "Super+KeyG" };
  assert.equal(shortcutOwner(apps("a", "b"), custom, "b", "Super+KeyA")?.name, "A");
  assert.equal(shortcutOwner(apps("a", "b"), custom, "a", "Super+KeyA"), undefined);
  assert.equal(shortcutOwner(apps("a", "b"), custom, "b", "Super+KeyG"), undefined);
  assert.deepEqual(assignShortcut(apps("a", "b"), custom, "b", "Super+KeyG"), { a: "Super+KeyA", b: "Super+KeyG" });
  assert.deepEqual(assignShortcut(apps("a", "b"), custom, "a", ""), { a: "", gone: "Super+KeyG" });
  assert.deepEqual(restoreShortcut(custom, "a"), { gone: "Super+KeyG" });
});

test("the launcher's combinations come before the apps'", () => {
  const bindings = shortcutBindings([{ id: "a" }, { id: "b" }, { id: "c" }], { a: "Alt+Space" }, ["Ctrl+Alt+Digit2", "Alt+Space", ""]);
  assert.deepEqual([...bindings].slice(0, 2), [["app:c", "Ctrl+Alt+Digit3"], ["position:4", "Ctrl+Alt+Digit4"]]);
  assert.ok(!bindings.has("app:a") && !bindings.has("app:b"));
});
