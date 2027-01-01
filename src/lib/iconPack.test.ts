import assert from "node:assert/strict";
import { test } from "node:test";
import { PACK_ICON_IDS, normalizePack, packDrawing, resolvePackIcon } from "./iconPack.ts";

test("normalizes icon pack choices safely", () => {
  assert.equal(normalizePack("pier"), "original");
  assert.equal(normalizePack("original"), "original");
  assert.equal(normalizePack("mono-dark"), "mono-dark");
  assert.equal(normalizePack("mono-white"), "mono-white");
  assert.equal(normalizePack("gruvbox-dark"), "gruvbox-dark");
  assert.equal(normalizePack("gruvbox-light"), "gruvbox-light");
  assert.equal(normalizePack("toString"), "system");
  assert.equal(normalizePack("system"), "system");
  assert.equal(normalizePack(undefined), "system");
  assert.equal(normalizePack("unknown-future-pack"), "system");
});

test("matches the four website showcase apps from Linux, macOS, and Windows identifiers", () => {
  const vscode = resolvePackIcon({ aumid: "code.desktop", name: "Visual Studio Code" });
  const spotify = resolvePackIcon({ exe: "/usr/bin/spotify", name: "Spotify" });
  const terminal = resolvePackIcon({ aumid: "org.gnome.Terminal.desktop", name: "Terminal" });
  const brave = resolvePackIcon({ aumid: "com.brave.Browser.desktop", name: "Brave Web Browser" });

  for (const url of [vscode, spotify, terminal, brave]) {
    assert.ok(url?.startsWith("data:image/svg+xml;utf8,"));
    assert.ok(url.includes("rx%3D%22117.76%22"));
  }
  assert.notEqual(vscode, spotify);
  assert.notEqual(terminal, brave);
  const mono = resolvePackIcon({ name: "Spotify" }, "mono-dark");
  assert.ok(mono?.startsWith("data:image/svg+xml;utf8,"));
  assert.notEqual(mono, spotify);
  assert.equal(resolvePackIcon({ name: "Spotify" }, "system"), null);
});

test("returns null for apps without a bundled Pier glyph", () => {
  assert.equal(resolvePackIcon({ name: "My Custom Local Script", target: "/usr/local/bin/custom-tool" }), null);
  assert.ok(PACK_ICON_IDS.length >= 20);
});

test("the file manager always gets the pack folder; other generic drawings only fill in", () => {
  for (const pack of ["original", "mono-dark", "mono-white", "gruvbox-dark", "gruvbox-light"] as const) {
    assert.equal(packDrawing({ aumid: "org.gnome.Nautilus.desktop", name: "Files" }, pack)?.fixed, true);
  }
  const settings = packDrawing({ name: "Settings" }, "mono-dark");
  assert.deepEqual([settings?.brand, settings?.fixed], [false, false]);
  assert.equal(packDrawing({ target: "C:\\Program Files\\Acme\\acme.exe", name: "Acme" }, "original"), null);
});

test("one-color packs use the drawn brand logo, and Original starts from the app's own icon", () => {
  assert.equal(packDrawing({ name: "Spotify" }, "mono-white")?.fixed, true);
  assert.equal(packDrawing({ name: "Spotify" }, "original")?.fixed, false);
});

test("the logo is painted straight with the gradient, in the drawing's own coordinates", () => {
  const svg = decodeURIComponent(packDrawing({ name: "Visual Studio Code" }, "mono-white")!.url);
  assert.ok(!svg.includes("<mask") && !svg.includes("__C__"));
  assert.match(svg, /id="logo"[^>]* y1="-0\.5\d*" y2="24\.5\d*"/);
});

test("Gruvbox starts from the app's own icon and paints drawn logos with the palette", () => {
  const svg = (name: string, pack: "gruvbox-dark" | "gruvbox-light") => decodeURIComponent(packDrawing({ name }, pack)!.url);
  assert.equal(packDrawing({ name: "Spotify" }, "gruvbox-dark")?.fixed, false);
  assert.match(svg("Visual Studio Code", "gruvbox-dark"), /stop-color="#83a598"/);
  assert.match(svg("Visual Studio Code", "gruvbox-light"), /stop-color="#076678"/);
  assert.match(svg("GitHub Desktop", "gruvbox-light"), /stop-color="#3c3836"/);
});

test("the drawing LibreOffice apps share doesn't replace their own icons", () => {
  assert.equal(packDrawing({ name: "LibreOffice Writer" }, "gruvbox-dark")?.branded, false);
  assert.equal(packDrawing({ name: "Spotify" }, "gruvbox-dark")?.branded, true);
});
