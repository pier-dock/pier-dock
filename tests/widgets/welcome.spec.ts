import { test, expect, type Page } from "@playwright/test";
import { expectCall } from "./fixtures";

const platform = (patch: Record<string, unknown> = {}) => ({
  os: "linux", windowList: "ok", hideNative: true, desktop: "gnome", shortcuts: true, glass: true, glassNeedsExtension: false,
  liquidGlass: false, followCursor: true, anchorMenus: false, reserveAnyMonitor: true, fullscreenPerMonitor: true, ...patch,
});

/** `?first` abre o mock como uma instalação nova: a barra do sistema ainda não está escondida. */
async function openSettings(page: Page, responses: Record<string, unknown>) {
  await page.addInitScript(({ responses }) => {
    Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: responses, __PIER_TEST_ERRORS__: {} });
  }, { responses });
  await page.goto("/?view=settings&first");
  await page.getByRole("tablist").waitFor();
}

const guide = (page: Page) => page.getByRole("region", { name: "Welcome to Pier" });
const heading = (page: Page, name: string) => guide(page).getByRole("heading", { name });
const button = (page: Page, name: string) => guide(page).getByRole("button", { name, exact: true });

async function openStep(page: Page, step: number, info = platform()) {
  await openSettings(page, { first_run: true, platform_info: info });
  for (let i = 1; i < step; i++) await button(page, "Next").click();
}

const saves = (page: Page) =>
  page.evaluate(() =>
    (window as unknown as { __PIER_TEST_CALLS__: { command: string; args: { config: Record<string, unknown> } }[] }).__PIER_TEST_CALLS__
      .filter((c) => c.command === "save_config")
      .map((c) => c.args.config),
  );

test("first run walks the four steps, forward and back", async ({ page }) => {
  await openSettings(page, { first_run: true, platform_info: platform() });
  await expect(guide(page)).toContainText("Step 1 of 4");
  await expect(heading(page, "The dock")).toBeFocused();
  await expect(guide(page)).toContainText("Scroll over the dock to switch profiles.");
  await expect(button(page, "Back")).toHaveCount(0);

  await button(page, "Next").click();
  await expect(heading(page, "Settings")).toBeFocused();
  for (const text of ["Apps: ", "Widgets: ", "Appearance: ", "Profiles: "]) await expect(guide(page)).toContainText(text);

  await button(page, "Next").click();
  await expect(heading(page, "Your system")).toBeFocused();

  await button(page, "Next").click();
  await expect(heading(page, "Shortcuts and launcher")).toBeFocused();
  await expect(guide(page).locator("kbd")).toHaveText(["Ctrl", "Alt", "1…9"]);
  await expect(guide(page)).toContainText("listed in Settings > Apps");
  await expect(button(page, "Next")).toHaveCount(0);

  await button(page, "Back").click();
  await expect(heading(page, "Your system")).toBeFocused();
  await expect(guide(page)).toContainText("Step 3 of 4");
  expect(await saves(page)).toEqual([]);
});

test("the guide works from the keyboard", async ({ page }) => {
  await openSettings(page, { first_run: true, platform_info: platform() });
  await expect(heading(page, "The dock")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(button(page, "Skip")).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(heading(page, "Settings")).toBeFocused();
});

test("skipping saves the config without hiding the system bar", async ({ page }) => {
  await openSettings(page, { first_run: true, platform_info: platform() });
  await button(page, "Skip").click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ hideTaskbar: false }) });
  await expect(guide(page)).toHaveCount(0);
  await expect(page.getByRole("tab", { selected: true })).toBeFocused();
});

test("finishing saves the config and the chosen bar", async ({ page }) => {
  await openStep(page, 3);
  await expect(guide(page)).toContainText("Pier can take the place of the");
  await expect(guide(page).getByRole("radio", { name: "Keep both" })).toBeChecked();
  await guide(page).getByRole("radio", { name: "Replace it" }).click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ hideTaskbar: true }) });
  await button(page, "Next").click();
  await button(page, "Finish").click();
  await expect(guide(page)).toHaveCount(0);
  expect((await saves(page)).at(-1)).toMatchObject({ hideTaskbar: true });
});

test("the launcher can be added to the dock", async ({ page }) => {
  await openStep(page, 4);
  await button(page, "Add it to the dock").click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ showLauncher: true, hideTaskbar: false }) });
  await expect(guide(page)).toContainText("The launcher is in the dock.");
});

test("no guide after the first run, until it is reopened from General", async ({ page }) => {
  await openSettings(page, { first_run: false, platform_info: platform() });
  await expect(guide(page)).toHaveCount(0);
  await page.getByRole("tab", { name: "General" }).click();
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page, "The dock")).toBeFocused();
  for (let i = 0; i < 3; i++) await button(page, "Next").click();
  expect(await saves(page)).toEqual([]);
  await button(page, "Finish").click();
  await expect(guide(page)).toHaveCount(0);
  for (const config of await saves(page)) expect(config).toMatchObject({ hideTaskbar: false, showLauncher: false });
});

test("GNOME: installs the extension from the system step", async ({ page }) => {
  await openStep(page, 3, platform({ windowList: "needs-extension", hideNative: false }));
  await expect(guide(page)).toContainText("log out and back in");
  await expect(guide(page)).toContainText("The extension isn't active yet.");
  // A faixa do topo dá lugar ao passo, sem repetir o botão.
  await expect(page.getByRole("button", { name: "Install extension" })).toHaveCount(1);
  await button(page, "Install extension").click();
  await expectCall(page, "platform_setup", { action: "install-extension" });
  await expect(guide(page)).toContainText("Extension installed. Log out and back in");
  await expect(button(page, "Install extension")).toHaveCount(0);
  await expect(guide(page).getByRole("radio")).toHaveCount(0);
});

test("GNOME: waits for the next login", async ({ page }) => {
  await openStep(page, 3, platform({ windowList: "needs-relogin", hideNative: false }));
  await expect(guide(page)).toContainText("GNOME only loads it on the next login");
  await expect(button(page, "Install extension")).toHaveCount(0);
});

test("GNOME: working extension offers the Dash choice", async ({ page }) => {
  await openStep(page, 3);
  await expect(guide(page)).toContainText("The extension is installed and working.");
  await expect(guide(page)).toContainText("GNOME Dash");
  await expect(guide(page).getByRole("radio")).toHaveCount(2);
});

test("KDE: replaces the panel and keeps the instruction when it fails", async ({ page }) => {
  await openSettings(page, { first_run: true, platform_info: platform({ desktop: "kde" }), panel_status: "failed" });
  await button(page, "Next").click();
  await button(page, "Next").click();
  await expect(guide(page)).toContainText("Plasma panel");
  await expect(guide(page)).not.toContainText("GNOME");
  await expect(guide(page)).toContainText("Show Panel Configuration");
  await expect(guide(page)).toContainText("still appears when the mouse touches its edge");
  await guide(page).getByRole("radio", { name: "Replace it" }).click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ hideTaskbar: true }) });
  await expectCall(page, "panel_status");
  await expect(guide(page).getByRole("status")).toContainText("couldn't change the panel");
  await expect(guide(page)).toContainText("Delete Panel");
});

test("KDE: without plasmashell only the instruction and a retry", async ({ page }) => {
  await openStep(page, 3, platform({ desktop: "kde", hideNative: false }));
  await expect(guide(page)).toContainText("Show Panel Configuration");
  await expect(guide(page).getByRole("status")).toContainText("Plasma hasn't answered yet");
  await expect(guide(page).getByRole("radio")).toHaveCount(0);
  await expect(button(page, "Check again")).toBeVisible();
});

test("KDE: General names the Plasma panel", async ({ page }) => {
  await openSettings(page, { first_run: false, platform_info: platform({ desktop: "kde" }) });
  await page.getByRole("tab", { name: "General" }).click();
  await expect(page.getByText("Auto-hide the Plasma panel while the dock is open")).toBeVisible();
});

test("Hyprland: nothing to install and the bar stays", async ({ page }) => {
  await openStep(page, 3, platform({ desktop: "hyprland", hideNative: false }));
  await expect(guide(page)).toContainText("nothing to install on Hyprland");
  await expect(guide(page)).toContainText("Pier doesn't hide the system bar here.");
  await expect(guide(page).getByRole("radio")).toHaveCount(0);
});

test("other Linux desktops: says what the dock can't see", async ({ page }) => {
  await openStep(page, 3, platform({ desktop: "other", hideNative: false, windowList: "unsupported", shortcuts: false }));
  await expect(guide(page)).toContainText("doesn't let the dock see open windows");
  await button(page, "Next").click();
  await expect(guide(page)).toContainText("These shortcuts don't work in this environment.");
});

test("Windows: the taskbar choice", async ({ page }) => {
  await openStep(page, 3, platform({ os: "windows", desktop: "other" }));
  await expect(guide(page)).toContainText("Windows taskbar");
  await expect(guide(page)).toContainText("The taskbar comes back when Pier quits.");
});

test("macOS: the Dock choice and the permissions", async ({ page }) => {
  await openSettings(page, {
    first_run: true,
    platform_info: platform({ os: "macos", desktop: "other", windowList: "needs-accessibility" }),
    permissions: [{ id: "accessibility", status: "denied" }],
  });
  await button(page, "Next").click();
  await button(page, "Next").click();
  await expect(guide(page)).toContainText("macOS Dock");
  await expect(guide(page)).toContainText("Accessibility permission is required");
  await button(page, "Review").click();
  await expect(page.getByRole("dialog")).toBeVisible();
});
