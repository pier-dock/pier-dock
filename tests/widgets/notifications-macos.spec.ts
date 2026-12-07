import { test, expect } from "@playwright/test";
import { openMock, expectCall } from "./fixtures";

test.use({
  userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)",
});

test("each row opens the app's notification settings instead of muting it", async ({ page }) => {
  await openMock(page, "view=panel&kind=notifications");
  await page.locator('button[aria-label="Notification settings for Calendar"]').click();
  await expectCall(page, "notification_app_settings", { appId: "com.apple.iCal" });
  await expect(page.locator('button[aria-label="Mute Calendar"]')).toHaveCount(0);
});

test("without Full Disk Access the panel sends you to System Settings", async ({ page }) => {
  await openMock(page, "view=panel&kind=notifications&notif-locked");
  await page.getByRole("button", { name: "Open System Settings" }).click();
  await expectCall(page, "permission_action", { id: "full-disk-access" });
});

test("the tile is in the dock", async ({ page }) => {
  await openMock(page, "view=dock&new");
  await expect(page.locator(".notif-tile")).toBeVisible();
});

test.describe("on Windows", () => {
  test.use({ userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko)" });

  test("the tile is in the dock", async ({ page }) => {
    await openMock(page, "view=dock&new");
    await expect(page.locator(".notif-tile")).toBeVisible();
  });

  test("rows mute the app instead of opening system settings", async ({ page }) => {
    await openMock(page, "view=panel&kind=notifications");
    await page.locator('button[aria-label="Mute Calendar"]').click();
    await expectCall(page, "notification_mute", { app: "Calendar", muted: true });
    await expect(page.locator('button[aria-label="Notification settings for Calendar"]')).toHaveCount(0);
  });
});
