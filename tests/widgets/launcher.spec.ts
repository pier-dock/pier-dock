import { test, expect, type Page } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const krunner = { available: true, keys: ["Alt+Space", "Alt+F2"], failed: false };

async function openApps(page: Page, responses: Record<string, unknown> = {}) {
  await page.addInitScript((responses) => {
    Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: responses });
  }, responses);
  await page.goto("/?view=settings");
  await page.locator(".table-item").first().waitFor();
}

const launcherCell = (page: Page) => page.getByRole("button", { name: /(Shortcut of|Recording the shortcut of) App launcher/ });
const launcherRow = (page: Page) => page.locator(".table-item", { has: launcherCell(page) });
const appCell = (page: Page, app: string) => page.getByRole("button", { name: new RegExp(`(Shortcut of|Recording the shortcut of) ${app}`) });
const saved = (page: Page, patch: Record<string, unknown>) => expectCall(page, "save_config", { config: expect.objectContaining(patch) });
const commands = (page: Page) =>
  page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__.map((c) => c.command));

test("records the launcher shortcut with the launcher out of the dock, and clears it", async ({ page }) => {
  await openApps(page);
  await expect(launcherRow(page).getByRole("checkbox")).not.toBeChecked();
  await expect(launcherCell(page)).toHaveText("None");
  await launcherCell(page).click();
  await expectCall(page, "suspend_shortcuts", { suspended: true });
  await page.keyboard.press("Alt+Space");
  await expect(launcherCell(page).locator(".kbd")).toHaveText(["Alt", "Space"]);
  await saved(page, { launcherShortcut: "Alt+Space" });
  await launcherRow(page).getByRole("button", { name: "Clear shortcut" }).click();
  await expect(launcherCell(page)).toHaveText("None");
  await saved(page, { launcherShortcut: "" });
});

test("reports conflicts between the launcher and the apps both ways", async ({ page }) => {
  await openApps(page);
  await appCell(page, "Spotify").click();
  await page.keyboard.press("Control+Alt+KeyT");
  await launcherCell(page).click();
  await page.keyboard.press("Control+Alt+KeyT");
  await expect(launcherRow(page).locator("[aria-live]")).toContainText("Spotify already uses");
  await page.keyboard.press("Control+Alt+KeyL");
  await saved(page, { launcherShortcut: "Ctrl+Alt+KeyL" });
  await appCell(page, "Spotify").click();
  await page.keyboard.press("Control+Alt+KeyL");
  await expect(page.locator(".table-item", { has: appCell(page, "Spotify") }).locator("[aria-live]")).toContainText("App launcher already uses");
});

test("the launcher can take a position's default, and the app says so", async ({ page }) => {
  await openApps(page);
  await launcherCell(page).click();
  await page.keyboard.press("Control+Alt+Digit2");
  await expect(appCell(page, "Spotify")).toHaveText("None");
  await page.getByRole("button", { name: "Spotify", exact: true }).click();
  await expect(page.locator(".table-item", { has: appCell(page, "Spotify") }).locator("[aria-live]")).toContainText("is the shortcut of App launcher");
});

test("the KRunner switch only shows where there is a KRunner", async ({ page }) => {
  await openApps(page);
  await expect(page.getByRole("switch", { name: "Use in place of KRunner" })).toHaveCount(0);
});

test("the KRunner switch is off by default, saves, and shows the taken keys", async ({ page }) => {
  await openApps(page, { krunner_status: krunner });
  const toggle = page.getByRole("switch", { name: "Use in place of KRunner" });
  await expect(toggle).not.toBeChecked();
  await toggle.click();
  await saved(page, { replaceKrunner: true });
  await expect(launcherRow(page)).toContainText("The launcher has KRunner's shortcuts: Alt Space, Alt F2.");
  // As teclas tomadas também são do lançador.
  await appCell(page, "Spotify").click();
  await page.keyboard.press("Alt+F2");
  await expect(page.locator(".table-item", { has: appCell(page, "Spotify") }).locator("[aria-live]")).toContainText("App launcher already uses");
});

test("says when KRunner's keys could not be taken", async ({ page }) => {
  await openApps(page, { krunner_status: { available: true, keys: [], failed: true } });
  await page.getByRole("switch", { name: "Use in place of KRunner" }).click();
  await expect(launcherRow(page)).toContainText("Couldn't take over the shortcuts. KRunner keeps them.");
});

async function openLauncher(page: Page, responses: Record<string, unknown> = {}) {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: async (text: string) => void Object.assign(window, { copied: text }) },
    });
  });
  await openMock(page, "view=panel&kind=launcher", responses);
  await expect(page.getByRole("textbox")).toBeFocused();
}

test("calculates, and Enter copies the result", async ({ page }) => {
  await openLauncher(page);
  await page.keyboard.type("(1,5+2)*4");
  const result = page.getByRole("option", { name: /Calculator/ });
  await expect(result).toContainText("14");
  await expect(result).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expectCall(page, "close_panel", {});
  expect(await page.evaluate(() => (window as unknown as { copied: string }).copied)).toBe("14");
});

test("finds settings pages after the apps and opens them", async ({ page }) => {
  await openLauncher(page, { settings_pages: [{ name: "Night Light", target: "/x/kcm_nightlight.desktop", kind: "" }, { name: "", target: "", kind: "sound" }] });
  await page.keyboard.type("night");
  await expect(page.getByRole("option", { name: /Night Light.*Setting/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expectCall(page, "launch_app", { target: "/x/kcm_nightlight.desktop" });
  await page.getByRole("textbox").fill("soun");
  await page.getByRole("option", { name: /Sound.*Setting/ }).click();
  await expectCall(page, "open_shell", { kind: "sound" });
});

test("a command is never picked while something else matches", async ({ page }) => {
  await openLauncher(page, { is_command: true });
  await page.keyboard.type("spot");
  const command = page.getByRole("option", { name: /Run command/ });
  await expect(command).toContainText("spot");
  await expect(command).toHaveAttribute("aria-selected", "false");
  await expect(page.getByRole("option").first()).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("option").last()).toContainText("Run command");
  await page.keyboard.press("Enter");
  await expectCall(page, "launch_app", {});
  expect(await commands(page)).not.toContain("run_command");
});

test("runs a command only on Enter or click", async ({ page }) => {
  await openLauncher(page, { is_command: true });
  await page.keyboard.type("notify-send hi");
  await expect(page.getByRole("option", { name: /Run command/ })).toHaveAttribute("aria-selected", "true");
  expect(await commands(page)).not.toContain("run_command");
  await page.keyboard.press("Enter");
  await expectCall(page, "run_command", { line: "notify-send hi" });
});
