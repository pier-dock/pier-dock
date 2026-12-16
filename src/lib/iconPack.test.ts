import assert from "node:assert/strict";
import { test } from "node:test";
import { PACK_ICON_IDS, normalizePack, resolvePackIcon } from "./iconPack.ts";

test("normalizes icon pack choices safely", () => {
  assert.equal(normalizePack("pier"), "pier");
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
    assert.ok(url.includes("rx%3D%2214%22"));
  }
  assert.notEqual(vscode, spotify);
  assert.notEqual(terminal, brave);
});

test("returns null for apps without a bundled Pier glyph", () => {
  assert.equal(resolvePackIcon({ name: "My Custom Local Script", target: "/usr/local/bin/custom-tool" }), null);
  assert.ok(PACK_ICON_IDS.length >= 20);
});
