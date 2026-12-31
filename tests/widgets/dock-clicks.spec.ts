import { test, expect, type Page } from "@playwright/test";
import { openMock } from "./fixtures";

/** Uma dock só com apps fixados e fechados, para cada clique ser uma abertura. */
async function openDock(page: Page, config: Record<string, unknown> = {}) {
  await openMock(page, "view=dock", { get_windows: { foreground: 0, windows: [] } });
  await page.evaluate(async (config) => {
    const { useConfig } = await import("/src/store/config.ts");
    const current = useConfig.getState().config;
    useConfig.setState({ config: { ...current, widgets: [], pinnedApps: current.pinnedApps.slice(0, 3), ...config } });
  }, config);
  await expect(page.locator(".app-button")).toHaveCount(3);
  // A barra entra deslizando: a posição dos ícones só vale depois disso.
  await expect(page.locator(".dock-bar")).not.toHaveClass(/dock-hidden/);
  await page.locator(".dock-bar").evaluate((bar) => Promise.all(bar.getAnimations().map((a) => a.finished.catch(() => {}))));
}

const launches = (page: Page) =>
  page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__.filter((c) => c.command === "launch_app").length);

for (const edge of ["bottom", "top", "left", "right"]) {
  for (const width of ["fit", "full"]) {
    test(`clicking at the ${edge} screen edge opens the app of a ${width} dock`, async ({ page }) => {
      await openDock(page, { dockPosition: edge, dockWidth: width });
      const { width: w, height: h } = page.viewportSize()!;
      const box = (await page.locator(".app-button").nth(1).boundingBox())!;
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
      const at = { bottom: [x, h - 1], top: [x, 0], left: [0, y], right: [w - 1, y] }[edge]!;
      await page.mouse.move(at[0], at[1]);
      await expect(page.locator(".app-button").nth(1)).toHaveClass(/hovered/);
      await page.mouse.down();
      await page.mouse.up();
      await expect.poll(() => launches(page)).toBe(1);
    });
  }
}

test("one click opens the app once, even if the pointer moves a little", async ({ page }) => {
  await openDock(page);
  const box = (await page.locator(".app-button").nth(1).boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  for (const [i, drift] of [0, 6, 12].entries()) {
    await page.mouse.move(x - drift / 2, y);
    await page.mouse.down();
    await page.mouse.move(x + drift / 2, y, { steps: 4 });
    await page.mouse.up();
    await expect.poll(() => launches(page)).toBe(i + 1);
  }
});

test("the launcher button also reaches the screen edge", async ({ page }) => {
  await openDock(page, { showStartButton: true });
  const box = (await page.locator(".launcher-button").first().boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, page.viewportSize()!.height - 1);
  await expect.poll(() => page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__.some((c) => c.command === "open_shell"))).toBe(true);
});
