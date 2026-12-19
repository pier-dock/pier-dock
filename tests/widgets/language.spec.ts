import { test, expect } from "@playwright/test";
import { expectCall } from "./fixtures";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: {}, __PIER_TEST_ERRORS__: {} }));
  await page.goto("/?view=settings");
  await page.getByRole("tab", { name: "General" }).click();
});

test("picking Türkçe from the flag list translates the settings", async ({ page }) => {
  await page.locator(".language-trigger").click();
  await expect(page.getByRole("option")).toHaveCount(4);
  await page.getByRole("option", { name: "Türkçe" }).click();
  await expectCall(page, "save_config");
  await expect(page.locator(".language-trigger")).toHaveText("Türkçe");
  await expect(page.getByText("Dil", { exact: true })).toBeVisible();
});

test("the language list works from the keyboard and Escape keeps the choice", async ({ page }) => {
  const trigger = page.locator(".language-trigger");
  await trigger.press("Enter");
  await page.keyboard.press("End");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await trigger.press("Enter");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(trigger).toHaveText("Türkçe");
});
