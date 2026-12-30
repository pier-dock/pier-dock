import { expect, test, type Page } from "@playwright/test";
import { expectCall } from "./fixtures";

async function openSettings(page: Page, query = "") {
  await page.addInitScript(() => Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: {}, __PIER_TEST_ERRORS__: {} }));
  await page.goto(`/?view=settings${query}`);
  await page.getByRole("tablist").waitFor();
}

const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });

test("the arrow keys walk the sidebar and wrap around", async ({ page }) => {
  await openSettings(page);
  await tab(page, "General").click();
  await page.keyboard.press("ArrowDown");
  await expect(tab(page, "Apps")).toBeFocused();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Apps");
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowUp");
  await expect(tab(page, "GitHub")).toHaveAttribute("aria-selected", "true");
});

test("a sidebar shortcut opens its widget even when a search was hiding it", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Widgets").click();
  await page.getByPlaceholder("Search widgets…").fill("battery");
  await expect(page.locator('[data-kind="pomodoro"]')).toHaveCount(0);
  await page.getByRole("button", { name: "Pomodoro", exact: true }).click();
  await expect(page.locator('[data-kind="pomodoro"] .widget-detail')).toBeInViewport();
  await expect(tab(page, "Widgets")).toHaveAttribute("aria-selected", "true");
  const shortcuts = page.getByRole("group", { name: "Configure widgets" });
  await expect(shortcuts.locator('[aria-current="true"]')).toHaveText("Pomodoro");
  await page.getByRole("button", { name: "Configure Clock" }).click();
  await expect(shortcuts.locator('[aria-current="true"]')).toHaveText("Clock");
  await tab(page, "Apps").click();
  await expect(shortcuts.locator('[aria-current="true"]')).toHaveCount(0);
});

test("only one widget stays expanded and the checkbox turns it off", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Widgets").click();
  await page.getByRole("button", { name: "Configure Media" }).click();
  await page.getByRole("button", { name: "Configure Clock" }).click();
  await expect(page.locator(".widget-detail")).toHaveCount(1);
  await page.getByRole("checkbox", { name: "Show Clock" }).click();
  await expect(page.getByRole("checkbox", { name: "Show Clock" })).not.toBeChecked();
  await expectCall(page, "save_config");
  await page.getByRole("combobox", { name: "Filter" }).selectOption("dock");
  await expect(page.locator('[data-kind="clock"]')).toHaveCount(0);
});

test("an app row expands to move the app and its checkbox unpins it", async ({ page }) => {
  await openSettings(page);
  const pinned = page.getByRole("region", { name: "Pinned to the dock" });
  await pinned.getByRole("button", { name: "Spotify" }).click();
  await pinned.getByRole("button", { name: "Move up" }).click();
  await expectCall(page, "save_config");
  await pinned.getByRole("checkbox", { name: "In the dock: Spotify" }).click();
  await expect(pinned.getByRole("button", { name: "Spotify" })).toHaveCount(0);
  await page.getByRole("region", { name: "Installed" }).getByRole("checkbox", { name: "In the dock: Books" }).click();
  await expect(pinned.getByRole("button", { name: "Books" })).toBeVisible();
});

test("restore defaults brings the appearance back", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Appearance").click();
  await page.getByRole("radio", { name: "Solid" }).click();
  await page.getByRole("radio", { name: "Left" }).click();
  const restore = page.getByRole("button", { name: "Restore defaults" });
  await restore.click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ material: "glass", dockPosition: "bottom", magnification: 1.6 }) });
  await expect(restore).toBeDisabled();
});

test("GitHub syncs from its button and from the shortcut", async ({ page }) => {
  await openSettings(page);
  await tab(page, "GitHub").click();
  const fetches = () =>
    page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__.filter((c) => c.command === "github_fetch").length);
  await page.getByRole("button", { name: "Sync now" }).click();
  await expect.poll(fetches).toBe(1);
  await expect(page.getByRole("button", { name: "Sync now" })).toBeEnabled();
  await page.keyboard.press("Control+r");
  await expect.poll(fetches).toBe(2);
});
