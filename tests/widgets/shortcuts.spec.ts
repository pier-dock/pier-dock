import { test, expect, type Page } from "@playwright/test";
import { expectCall } from "./fixtures";

async function openApps(page: Page, responses: Record<string, unknown> = {}) {
  await page.addInitScript((responses) => {
    Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: responses });
  }, responses);
  await page.goto("/?view=settings");
  await page.locator(".table-item").first().waitFor();
}

/** A célula do atalho na linha do app. */
const cell = (page: Page, app: string) => page.getByRole("button", { name: new RegExp(`(Shortcut of|Recording the shortcut of) ${app}`) });
const row = (page: Page, app: string) => page.locator(".table-item", { has: cell(page, app) });
const chips = (page: Page, app: string) => cell(page, app).locator(".kbd");
const saved = (page: Page, appShortcuts: Record<string, string>) => expectCall(page, "save_config", { config: expect.objectContaining({ appShortcuts }) });

test("records the next combination and lets the app's own shortcuts go meanwhile", async ({ page }) => {
  await openApps(page);
  await expect(chips(page, "Spotify")).toHaveText(["Ctrl", "Alt", "2"]);
  await cell(page, "Spotify").click();
  await expect(cell(page, "Spotify")).toHaveText("Press keys…");
  await expectCall(page, "suspend_shortcuts", { suspended: true });
  await page.keyboard.press("Control+Alt+KeyT");
  await expect(chips(page, "Spotify")).toHaveText(["Ctrl", "Alt", "T"]);
  await saved(page, { spotify: "Ctrl+Alt+KeyT" });
  await expectCall(page, "suspend_shortcuts", { suspended: false });
});

test("works from the keyboard, and Esc cancels", async ({ page }) => {
  await openApps(page);
  await cell(page, "Terminal").focus();
  await page.keyboard.press("Enter");
  await expect(cell(page, "Terminal")).toHaveText("Press keys…");
  await page.keyboard.press("Escape");
  await expect(chips(page, "Terminal")).toHaveText(["Ctrl", "Alt", "3"]);
  await expect(cell(page, "Terminal")).toBeFocused();
  await page.keyboard.press("Space");
  await page.keyboard.press("Meta+KeyY");
  await expect(chips(page, "Terminal")).toHaveText(["Super", "Y"]);
  const calls = await page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__);
  expect(calls.filter((c) => c.command === "save_config")).toHaveLength(1);
});

test("asks for a modifier, except on function keys", async ({ page }) => {
  await openApps(page);
  await cell(page, "Spotify").click();
  await page.keyboard.press("Shift+KeyT");
  await expect(row(page, "Spotify").locator("[aria-live]")).toContainText("Only function keys work alone");
  await page.keyboard.press("F9");
  await expect(chips(page, "Spotify")).toHaveText(["F9"]);
});

test("clears a shortcut and restores the default", async ({ page }) => {
  await openApps(page);
  await cell(page, "Spotify").click();
  await page.getByRole("button", { name: "Clear shortcut" }).click();
  await expect(cell(page, "Spotify")).toHaveText("None");
  await saved(page, { spotify: "" });
  await page.getByRole("button", { name: "Restore default" }).click();
  await expect(chips(page, "Spotify")).toHaveText(["Ctrl", "Alt", "2"]);
  await saved(page, {});
});

test("says which app has a combination and doesn't save it", async ({ page }) => {
  await openApps(page);
  await cell(page, "Spotify").click();
  await page.keyboard.press("Control+Alt+KeyT");
  await cell(page, "Terminal").click();
  await page.keyboard.press("Control+Alt+KeyT");
  await expect(row(page, "Terminal").locator("[aria-live]")).toHaveText("Spotify already uses Ctrl Alt T. Nothing was saved.");
  await expect(cell(page, "Terminal")).toHaveText("Press keys…");
  await page.keyboard.press("Escape");
  await expect(chips(page, "Terminal")).toHaveText(["Ctrl", "Alt", "3"]);
});

test("a custom shortcut takes a position's default", async ({ page }) => {
  await openApps(page);
  await cell(page, "Spotify").click();
  await page.keyboard.press("Control+Alt+Digit1");
  await expect(chips(page, "Spotify")).toHaveText(["Ctrl", "Alt", "1"]);
  await expect(cell(page, "Finder")).toHaveText("None");
  await row(page, "Finder").locator(".table-name").click();
  await expect(row(page, "Finder").locator("[aria-live]")).toHaveText("Ctrl Alt 1 is the shortcut of Spotify.");
});

test("the shortcut follows a reordered app", async ({ page }) => {
  await openApps(page);
  await cell(page, "Spotify").click();
  await page.keyboard.press("Alt+KeyS");
  await page.getByRole("button", { name: "Move down" }).click();
  await expect(chips(page, "Spotify")).toHaveText(["Alt", "S"]);
  // Quem subiu para a segunda posição fica com o padrão dela.
  await expect(chips(page, "Terminal")).toHaveText(["Ctrl", "Alt", "2"]);
});

test("shows a shortcut the system refused", async ({ page }) => {
  await openApps(page, { shortcut_status: { "app:spotify": "refused", "app:finder": "active" } });
  await expect(cell(page, "Spotify")).toContainText("Inactive");
  await expect(cell(page, "Finder")).not.toContainText("Inactive");
  await row(page, "Spotify").locator(".table-name").click();
  await expect(row(page, "Spotify").locator("[aria-live]")).toContainText("another program uses it");
});

test("an old GNOME extension asks to be updated", async ({ page }) => {
  await openApps(page, { shortcut_status: { "app:spotify": "needs-extension" } });
  await expect(page.getByText("Custom shortcuts need the updated Pier GNOME extension.")).toBeVisible();
  await page.getByRole("button", { name: "Update the extension" }).click();
  await expectCall(page, "platform_setup", { action: "install-extension" });
});
