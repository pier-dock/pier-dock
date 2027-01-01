import { test, expect, type Frame, type Page } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const platform = (patch: Record<string, unknown> = {}) => ({
  os: "linux", windowList: "ok", hideNative: true, desktop: "gnome", shortcuts: true, glass: true, glassNeedsExtension: false,
  liquidGlass: false, followCursor: true, anchorMenus: false, reserveAnyMonitor: true, fullscreenPerMonitor: true, ...patch,
});
const hyprland = platform({ desktop: "hyprland", hideNative: false });

/** `?first` abre o mock como uma instalação nova. */
async function openSettings(page: Page, responses: Record<string, unknown> = {}, query = "first") {
  await page.addInitScript(({ responses }) => {
    Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: responses, __PIER_TEST_ERRORS__: {} });
  }, { responses: { platform_info: hyprland, ...responses } });
  await page.goto(`/?view=settings&${query}`);
  await page.getByRole("tablist").waitFor();
}

const bubble = (page: Page | Frame) => page.locator(".tour-bubble");
const title = (page: Page | Frame) => page.locator("#tour-title");
const button = (page: Page | Frame, name: string) => bubble(page).getByRole("button", { name, exact: true });

/** Um botão apertado na dock, sem a janela dela: o canal que liga os quadros do mock. */
const fromDock = (page: Page, action: string) =>
  page.evaluate((payload) => new BroadcastChannel("pier-mock").postMessage({ event: "tour-action", payload }), action);

const calls = (page: Page, command: string) =>
  page.evaluate(
    (command) => (window as unknown as { __PIER_TEST_CALLS__: { command: string; args: Record<string, unknown> }[] }).__PIER_TEST_CALLS__.filter((c) => c.command === command).map((c) => c.args),
    command,
  );

const stopId = async (page: Page) => ((await calls(page, "tour_set")).at(-1)?.view as { stop: string } | null)?.stop;

/** Avança até o passo `name`, respondendo pela dock quando o balão está nela. */
async function advanceTo(page: Page, name: string) {
  await button(page, "Start").click();
  for (let i = 0; i < 20; i++) {
    await expect(title(page)).toBeVisible();
    if ((await title(page).textContent()) === name) return;
    const before = await stopId(page);
    if (await bubble(page).getByRole("button").count()) await button(page, "Next").click();
    else await fromDock(page, "next");
    await expect.poll(() => stopId(page)).not.toBe(before);
  }
  throw new Error(`no stop called ${name}`);
}

/** As duas janelas como no app: configurações em cima, dock embaixo. */
async function openBoth(page: Page) {
  await page.route("**/demo", (route) =>
    route.fulfill({
      contentType: "text/html",
      body: `<body style="margin:0"><iframe name="settings" src="/?view=settings&first" style="width:1280px;height:660px;border:0"></iframe>
        <iframe name="dock" src="/?view=dock&first" style="width:1280px;height:300px;border:0"></iframe></body>`,
    }),
  );
  await page.setViewportSize({ width: 1280, height: 960 });
  await page.goto("/demo");
  const settings = page.frame({ name: "settings" })!;
  const dock = page.frame({ name: "dock" })!;
  await expect(title(settings)).toHaveText("Welcome to Pier");
  return { settings, dock };
}

test("the whole tour, doing the real actions in both windows", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const { settings, dock } = await openBoth(page);
  await button(settings, "Start").click();
  await expect(title(settings)).toHaveText("Your system");
  await expect(bubble(dock)).toHaveCount(0);
  await settings.locator('[data-guide="replace-bar"]').getByRole("checkbox").click();

  await expect(title(dock)).toHaveText("Your apps");
  // Um só conjunto de botões: nas configurações fica o aviso.
  await expect(bubble(settings).locator("#tour-title")).toHaveText("Look at the dock.");
  await expect(bubble(settings).getByRole("button")).toHaveCount(0);
  await dock.locator('[data-guide="dock-app"]').first().click();

  await expect(bubble(dock)).toContainText("Right-click here");
  await dock.locator('[data-guide="dock-bar"]').click({ button: "right", position: { x: 4, y: 30 } });

  await expect(title(settings)).toHaveText("Pin an app");
  await expect(bubble(dock)).toHaveCount(0);
  await settings.locator('[data-guide="apps-pin"]').getByRole("checkbox").click();
  await expect(title(dock)).toHaveText("In the dock");
  await button(dock, "Next").click();

  await expect(title(settings)).toHaveText("Add a widget");
  const items = () => dock.locator('[data-item^="widget:"]').evaluateAll((els) => els.map((el) => el.getAttribute("data-item")!));
  const before = await items();
  await settings.locator('[data-guide="widget-add"]').first().getByRole("checkbox").click();
  await expect(title(dock)).toHaveText("Widget added");
  // O painel aberto cobriria o balão: o clique no widget já conclui o passo.
  const added = (await items()).find((item) => !before.includes(item));
  await dock.locator(`[data-item="${added}"] button`).first().click();

  await expect(title(settings)).toHaveText("Dock position");
  await settings.locator('[data-guide="dock-position"]').getByRole("radio", { name: "Top" }).click();
  // O mock se diz macOS, então há o passo das permissões.
  await expect(title(settings)).toHaveText("Permissions");
  await button(settings, "Next").click();
  await expect(title(settings)).toHaveText("Shortcuts");
  await button(settings, "Next").click();
  await expect(title(settings)).toHaveText("App launcher");
  await settings.locator('[data-guide="launcher-add"]').click();
  await expect(title(dock)).toHaveText("App launcher");
  await button(dock, "Next").click();

  await expect(title(settings)).toHaveText("End of the tour");
  await expect(dock.locator(".dock-root")).toHaveAttribute("data-tour-finale");
  await button(settings, "Finish").click();
  for (const frame of [settings, dock]) await expect(frame.locator(".tour")).toHaveCount(0);
  await expect(dock.locator(".dock-root")).not.toHaveAttribute("data-tour-finale");
  expect(errors).toEqual([]);
});

// Encolher a janela da dock com o menu aberto o leva para fora da tela (Hyprland).
test("the dock menu stop waits for the menu to close", async ({ page }) => {
  const { settings, dock } = await openBoth(page);
  await dock.evaluate(() => {
    const w = window as unknown as { __PIER_TEST_RESPONSES__: Record<string, unknown>; closeMenu: () => void };
    w.__PIER_TEST_RESPONSES__ = { "plugin:menu|popup": new Promise<void>((resolve) => (w.closeMenu = resolve)) };
  });
  await button(settings, "Start").click();
  await button(settings, "Next").click();
  await dock.locator('[data-guide="dock-app"]').first().click();
  await expect(bubble(dock)).toContainText("Right-click here");
  await dock.locator('[data-guide="dock-bar"]').click({ button: "right", position: { x: 4, y: 30 } });
  await page.waitForTimeout(500);
  await expect(bubble(dock)).toContainText("Right-click here");
  await dock.evaluate(() => (window as unknown as { closeMenu: () => void }).closeMenu());
  await expect(title(settings)).toHaveText("Pin an app");
  await expect(bubble(dock)).toHaveCount(0);
});

test("Esc on the dock ends the tour in both windows", async ({ page }) => {
  const { settings, dock } = await openBoth(page);
  await button(settings, "Start").click();
  await button(settings, "Next").click();
  await expect(title(dock)).toHaveText("Your apps");
  await bubble(dock).press("Escape");
  for (const frame of [settings, dock]) await expect(frame.locator(".tour")).toHaveCount(0);
});

test("reloading Settings in the middle starts over and frees the dock", async ({ page }) => {
  const { settings, dock } = await openBoth(page);
  await button(settings, "Start").click();
  await button(settings, "Next").click();
  await expect(title(dock)).toHaveText("Your apps");
  await settings.evaluate(() => location.reload());
  await expect(title(settings)).toHaveText("Welcome to Pier");
  await expect(bubble(dock)).toHaveCount(0);
});

test("skip saves the config, changes nothing and gives the focus back", async ({ page }) => {
  await openSettings(page);
  await expect(bubble(page)).toBeFocused();
  await button(page, "Skip").click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ hideTaskbar: false, showLauncher: false }) });
  await expectCall(page, "tour_set", { view: null });
  await expect(page.locator(".tour")).toHaveCount(0);
  await expect(page.getByRole("tab", { selected: true })).toBeFocused();
});

test("the dock is never let go between the first stop and the end", async ({ page }) => {
  await openSettings(page);
  await advanceTo(page, "End of the tour");
  const views = (await calls(page, "tour_set")).map((c) => c.view);
  expect(views.length).toBeGreaterThan(5);
  expect(views).not.toContain(null);
  await button(page, "Finish").click();
  await expectCall(page, "tour_set", { view: null });
});

test("back goes over the result stops, and nothing is saved on the way", async ({ page }) => {
  await openSettings(page);
  await advanceTo(page, "Add a widget");
  await button(page, "Back").click();
  await expect(title(page)).toHaveText("Pin an app");
  expect(await calls(page, "save_config")).toEqual([]);
});

test("only the target and the bubble answer, from mouse and keyboard", async ({ page }) => {
  await openSettings(page);
  await advanceTo(page, "Dock position");
  await page.getByRole("tab", { name: "General" }).click({ force: true });
  await expect(page.getByRole("tab", { name: "Appearance" })).toHaveAttribute("aria-selected", "true");
  await expect(bubble(page)).toBeFocused();
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press("Tab");
    expect(await page.evaluate(() => !!document.activeElement?.closest('.tour-bubble, [data-guide="dock-position"]'))).toBe(true);
  }
});

test("a stop without its target is skipped", async ({ page }) => {
  await openSettings(page, { list_installed_apps: [] });
  await advanceTo(page, "Add a widget");
  expect((await calls(page, "tour_set")).map((c) => (c.view as { stop: string } | null)?.stop)).toContain("pin");
});

test("no tour after the first run, until it is reopened from General", async ({ page }) => {
  await openSettings(page, {}, "seen");
  await expect(page.locator(".tour")).toHaveCount(0);
  await page.getByRole("tab", { name: "General" }).click();
  await page.locator('[data-guide="guide-reopen"]').getByRole("button", { name: "Open" }).click();
  await expect(title(page)).toHaveText("Welcome to Pier");
  await page.keyboard.press("Escape");
  await expect(page.locator(".tour")).toHaveCount(0);
});

test("reduced motion keeps a static ring and leaves nothing running", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openSettings(page);
  await advanceTo(page, "Dock position");
  await expect(page.locator(".tour-ring")).toBeVisible();
  await expect(page.locator(".tour-pointer")).toHaveCount(0);
  const running = () => page.evaluate(() => document.getAnimations().filter((a) => (a.effect as KeyframeEffect).target?.closest(".tour")).length);
  expect(await running()).toBe(0);
});

test("the reduced effects setting stops the tour's motion too", async ({ page }) => {
  await openSettings(page);
  await page.evaluate(async () => {
    const path = "/src/store/config.ts";
    const { useConfig } = await import(path);
    useConfig.setState({ config: { ...useConfig.getState().config, reducedEffects: true } });
  });
  await advanceTo(page, "Dock position");
  await expect(page.locator(".tour-spotlight")).toHaveAttribute("data-still");
  await expect(page.locator(".tour-pointer")).toHaveCount(0);
});

const systems: [string, Record<string, unknown>, string, string][] = [
  ["macOS", platform({ os: "macos", desktop: "other" }), "replace-bar", "hidden during the tour"],
  ["Windows", platform({ os: "windows", desktop: "other" }), "replace-bar", "take the system bar's place"],
  ["GNOME", platform(), "replace-bar", "take the system bar's place"],
  ["GNOME without the extension", platform({ windowList: "needs-extension", hideNative: false }), "install-extension", "Install the extension"],
  ["GNOME on X11 without the extension", platform({ hideNative: false }), "install-extension", "Install the extension"],
  ["GNOME before the next login", platform({ windowList: "needs-relogin", hideNative: false }), "system-status", "Log out and back in"],
  ["Hyprland", hyprland, "system-status", "Nothing to install"],
  ["another Linux session", platform({ desktop: "other", hideNative: false, windowList: "unsupported" }), "system-status", "Nothing to install"],
];

for (const [name, info, target, text] of systems) {
  test(`system stop: ${name}`, async ({ page }) => {
    await openSettings(page, { platform_info: info });
    await advanceTo(page, "Your system");
    await expect(bubble(page)).toContainText(text);
    const ring = page.locator(".tour-ring");
    await expect.poll(async () => {
      const [a, b] = [await ring.boundingBox(), await page.locator(`[data-guide="${target}"]`).boundingBox()];
      return !!a && !!b && Math.abs(a.x + a.width / 2 - b.x - b.width / 2) < 2 && Math.abs(a.y + a.height / 2 - b.y - b.height / 2) < 2;
    }).toBe(true);
  });
}

test("system stop on macOS: the permissions dialog answers", async ({ page }) => {
  await openSettings(page, { platform_info: platform({ os: "macos", desktop: "other" }) });
  await advanceTo(page, "Permissions");
  await page.locator('[data-guide="permissions"]').getByRole("button").click();
  const dialog = page.locator("dialog[open]");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(title(page)).toHaveText("Permissions");
});

const kde: [string, Record<string, unknown>, string | null][] = [
  ["ok", { panel_status: "ok" }, null],
  ["failed", { panel_status: "failed" }, "couldn't change the panel"],
  ["waiting", { panel_status: "waiting" }, "hasn't answered"],
  ["without plasmashell", { platform_info: platform({ desktop: "kde", hideNative: false }) }, "hasn't answered"],
];

for (const [name, responses, problem] of kde) {
  test(`system stop on KDE, ${name}: the choice stays on screen with the way by hand`, async ({ page }) => {
    await openSettings(page, { platform_info: platform({ desktop: "kde" }), ...responses });
    await advanceTo(page, "Your system");
    await expect(bubble(page)).toContainText("Show Panel Configuration");
    await expect(bubble(page)).toContainText(problem ?? "auto-hide the Plasma panel");
    if (!("platform_info" in responses)) {
      await page.locator('[data-guide="replace-bar"]').getByRole("checkbox").click();
      await expectCall(page, "save_config", { config: expect.objectContaining({ hideTaskbar: true }) });
      await expect(title(page)).toHaveText("Your system");
    }
  });
}

const stopOnDock = (stop: string) => ({ tour_get: { stop, hold: true, step: 1, steps: 10, item: null } });

test("the first stop only points at an app that opens", async ({ page }) => {
  // Nem instalado nem aberto, como o Nautilus fixado num sistema sem ele.
  await openMock(page, "view=dock", { ...stopOnDock("dockApp"), list_installed_apps: [], get_windows: { windows: [], foreground: 0 } });
  await expectCall(page, "tour_action", { action: "missing" });
});

// O Rust dá à janela a altura (ou largura) pedida; o balão tem de caber nela ao lado da barra.
for (const position of ["bottom", "top", "left", "right"] as const) {
  for (const language of ["en-US", "tr-TR", "pt-BR"]) {
    test(`the bubble fits the dock window: ${position}, ${language}`, async ({ browser }) => {
      const context = await browser.newContext({ locale: language, viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();
      await openMock(page, "view=dock", stopOnDock("dockBack"));
      await page.evaluate(async (dockPosition) => {
        const path = "/src/store/config.ts";
        const { useConfig } = await import(path);
        useConfig.setState({ config: { ...useConfig.getState().config, dockPosition } });
      }, position);
      const vertical = position === "left" || position === "right";
      await expect.poll(async () => (await calls(page, "set_dock_layout")).length).toBeGreaterThan(vertical || position === "top" ? 1 : 0);
      const { windowSize, tourRoom } = (await calls(page, "set_dock_layout")).at(-1)!.layout as { windowSize: number; tourRoom: number };
      await page.setViewportSize(vertical ? { width: windowSize + tourRoom, height: 900 } : { width: 1440, height: windowSize + tourRoom });
      await expect(bubble(page)).toBeVisible();
      // Passa do tempo que o tour espera antes de desistir do balão.
      await page.waitForTimeout(1000);
      expect((await calls(page, "tour_action")).map((c) => c.action)).not.toContain("nofit");
      const box = (await bubble(page).boundingBox())!;
      const bar = (await page.locator(".dock-bar").boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(page.viewportSize()!.width);
      expect(box.y + box.height).toBeLessThanOrEqual(page.viewportSize()!.height);
      expect(box.x >= bar.x + bar.width || box.x + box.width <= bar.x || box.y >= bar.y + bar.height || box.y + box.height <= bar.y).toBe(true);
      expect(await bubble(page).evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
      await context.close();
    });
  }
}

test("a bubble that doesn't fit the dock moves to Settings", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 120 });
  await openMock(page, "view=dock", stopOnDock("dockBack"));
  await expectCall(page, "tour_action", { action: "nofit" });
  await expect(bubble(page)).toHaveCount(0);
  await expectCall(page, "set_tour_rect", { rect: null });
});

test("a dock stop never scrolls the dock window", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 280 });
  await openMock(page, "view=dock", stopOnDock("dockApp"));
  await expect(bubble(page)).toBeVisible();
  await page.waitForTimeout(1800);
  expect(await page.evaluate(() => [document.documentElement.scrollTop, document.body.scrollTop, document.querySelector(".dock-root")!.scrollTop])).toEqual([0, 0, 0]);
});

test("the arrows drive the dock stops from the keyboard", async ({ page }) => {
  await openSettings(page);
  await button(page, "Start").click();
  await button(page, "Next").click();
  await expect(bubble(page)).toContainText("Right arrow continues");
  await page.keyboard.press("ArrowRight");
  await expect(bubble(page)).toContainText("Right-click here");
  await page.keyboard.press("ArrowLeft");
  await expect(bubble(page)).toContainText("Click to open");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(title(page)).toHaveText("Pin an app");
  await expect(bubble(page)).toHaveAccessibleDescription("Tick one to put it in the dock.");
});

test("while the installed list loads, a pinned app counts, and is dropped if it isn't there", async ({ page }) => {
  await page.addInitScript(() => {
    Object.assign(window, { __PIER_TEST_RESPONSES__: { list_installed_apps: new Promise((done) => Object.assign(window, { __LISTED__: () => done([]) })) } });
  });
  await page.addInitScript(() => {
    Object.assign((window as unknown as { __PIER_TEST_RESPONSES__: Record<string, unknown> }).__PIER_TEST_RESPONSES__, {
      tour_get: { stop: "dockApp", hold: true, step: 0, steps: 10, item: null },
      get_windows: { windows: [], foreground: 0 },
    });
    Object.assign(window, { __PIER_TEST_CALLS__: [] });
  });
  await page.goto("/?view=dock");
  await expect(page.locator(".tour-ring")).toBeVisible();
  expect((await calls(page, "tour_action")).length).toBe(0);
  // A lista chega sem o app: o passo é pulado.
  await page.evaluate(() => (window as unknown as { __LISTED__: () => void }).__LISTED__());
  await expectCall(page, "tour_action", { action: "missing" });
  await expect(page.locator(".tour-ring")).toHaveCount(0);
});

test("the shortcuts stop: the recorder owns the keys, and recording one moves on", async ({ page }) => {
  await openSettings(page);
  await advanceTo(page, "Shortcuts");
  const cell = page.locator('[data-guide="shortcut-cell"]').getByRole("button");
  await expect(page.locator(".tour-ring")).toBeVisible();
  await cell.click();
  await expect(cell).toHaveAttribute("aria-pressed", "true");
  // Esc cancela a gravação, não o tour.
  await page.keyboard.press("Escape");
  await expect(cell).toHaveAttribute("aria-pressed", "false");
  await expect(title(page)).toHaveText("Shortcuts");
  await cell.click();
  await page.keyboard.press("ArrowRight");
  await expect(title(page)).toHaveText("Shortcuts");
  await expect(cell).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Control+Alt+KeyK");
  await expect(title(page)).toHaveText("App launcher");
});

test("Tab leaves the recorder while it records", async ({ page }) => {
  await openSettings(page);
  await advanceTo(page, "Shortcuts");
  const cell = page.locator('[data-guide="shortcut-cell"]').getByRole("button");
  await cell.click();
  await page.keyboard.press("Tab");
  await expect(cell).toHaveAttribute("aria-pressed", "false");
  await expect(title(page)).toHaveText("Shortcuts");
});

test("on KDE the launcher stop points at its shortcut and the KRunner switch, left off", async ({ page }) => {
  await openSettings(page, {
    platform_info: platform({ desktop: "kde" }),
    krunner_status: { available: true, keys: [], failed: false },
    panel_status: "ok",
  });
  await advanceTo(page, "App launcher");
  await expect(bubble(page)).toContainText("use it in place of KRunner");
  const row = page.locator('[data-guide="launcher-row"]');
  await expect(row.getByRole("switch")).not.toBeChecked();
  await expect(row.locator(".shortcut-cell")).toBeVisible();
  await expect(page.locator(".tour-pointer")).toHaveCount(0);
});

// No KDE o passo do lançador fica nas configurações mesmo com o botão já na dock.
for (const hold of [false, true]) {
  test(`the dock ${hold ? "shows" : "leaves to Settings"} the launcher stop, held ${hold}`, async ({ page }) => {
    await page.addInitScript((hold) => {
      Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: { tour_get: { stop: "launcher", hold, step: 7, steps: 9, item: null } } });
    }, hold);
    await page.goto("/?view=dock&launcher");
    await expect(page.locator('[data-guide="dock-launcher"]')).toBeVisible();
    await expect(bubble(page)).toHaveCount(hold ? 1 : 0);
  });
}

// Numa tela baixa a dock embaixo cobre o rodapé da janela: os botões do balão ficam acima dela.
test("on a short screen the last bubble stays clear of the dock", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 790 });
  await openSettings(page);
  await advanceTo(page, "End of the tour");
  await expect.poll(async () => {
    const box = (await bubble(page).boundingBox())!;
    return box.y + box.height;
  }).toBeLessThanOrEqual(790 - 120);
});
