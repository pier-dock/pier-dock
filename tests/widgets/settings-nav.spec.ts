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

test("widget cards filter by category and status, and turn the widget off", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Widgets").click();
  const clock = page.locator('.widget-card[data-kind="clock"]');
  const categories = page.getByRole("group", { name: "Filter" });
  await categories.getByRole("button", { name: /^GitHub/ }).click();
  await expect(clock).toHaveCount(0);
  await expect(page.locator('.widget-card[data-kind="github-mine"]')).toBeVisible();
  await categories.getByRole("button", { name: /^All/ }).click();
  await clock.getByRole("checkbox", { name: "Show Clock" }).click();
  await expect(clock.getByRole("checkbox")).not.toBeChecked();
  await expectCall(page, "save_config");
  const status = page.getByRole("radiogroup", { name: "Status" });
  await status.getByRole("radio", { name: "In the dock" }).click();
  await expect(clock).toHaveCount(0);
  await status.getByRole("radio", { name: "Off" }).click();
  await expect(clock).toBeVisible();
});

test("widget cards stay in place while they are turned on and off", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Widgets").click();
  const cards = page.locator(".widget-card");
  const order = () => cards.evaluateAll((els) => els.map((el) => el.getAttribute("data-kind")));
  const before = await order();
  const first = cards.first().getByRole("checkbox");
  await expect(first).toBeChecked();
  // On WebKit a click that lands on the check mark, inside a label, would toggle the box twice.
  await expect(first.locator("svg")).toHaveCSS("pointer-events", "none");
  await first.click();
  await expect(first).not.toBeChecked();
  await first.click();
  await expect(first).toBeChecked();
  expect(await order()).toEqual(before);
});

test("the widget dialog changes the format and turns the widget on", async ({ page }) => {
  await openSettings(page);
  await tab(page, "Widgets").click();
  await page.getByRole("button", { name: "Configure Weather" }).click();
  const dialog = page.getByRole("dialog", { name: "Weather" });
  await dialog.getByRole("radio", { name: "Square" }).click();
  await expect(dialog.getByRole("radio", { name: "Square" })).toBeChecked();
  const show = dialog.getByRole("checkbox", { name: "Show in the dock" });
  await expect(show).not.toBeChecked();
  await show.click();
  await expect(show).toBeChecked();
  await expect(page.locator('.widget-card[data-kind="weather"]')).toHaveAttribute("data-on", "true");
  await dialog.getByRole("button", { name: "Done" }).click();
  await expect(dialog).toHaveCount(0);
});

test("a section collapses from its title", async ({ page }) => {
  await openSettings(page);
  await tab(page, "General").click();
  const system = page.getByRole("region", { name: "System" });
  await system.getByRole("button", { name: "System", exact: true }).click();
  await expect(system.locator(".row")).toHaveCount(0);
  await system.getByRole("button", { name: "System", exact: true }).click();
  await expect(system.locator(".row").first()).toBeVisible();
});

test("an app row expands to move the app and its checkbox unpins it", async ({ page }) => {
  await openSettings(page);
  const pinned = page.getByRole("region", { name: "Pinned to the dock" });
  await pinned.getByRole("button", { name: "Spotify", exact: true }).click();
  await pinned.getByRole("button", { name: "Move up" }).click();
  await expectCall(page, "save_config");
  await pinned.getByRole("checkbox", { name: "In the dock: Spotify" }).click();
  await expect(pinned.getByRole("button", { name: "Spotify" })).toHaveCount(0);
  await page.getByRole("region", { name: "Installed" }).getByRole("checkbox", { name: "In the dock: Books" }).click();
  await expect(pinned.getByRole("button", { name: "Books", exact: true })).toBeVisible();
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
