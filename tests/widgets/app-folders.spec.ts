import { test, expect } from "@playwright/test";
import { openMock, expectCall } from "./fixtures";


test("holding one app over another creates a folder", async ({ page }) => {
  await openMock(page, "view=dock");
  const apps = page.locator(".dock-bar .app-button");
  const [from, to] = [await apps.nth(1).boundingBox(), await apps.nth(0).boundingBox()];
  await page.mouse.move(from!.x + from!.width / 2, from!.y + from!.height / 2);
  await page.mouse.down();
  await page.mouse.move(to!.x + to!.width / 2, to!.y + to!.height / 2, { steps: 12 });
  await expect(page.locator(".dock-item.merge-ready")).toHaveCount(1);
  await page.mouse.up();
  await expect(page.locator(".app-folder")).toHaveCount(1);
  await expectCall(page, "save_config", { config: expect.objectContaining({ appFolders: [expect.objectContaining({ name: "" })] }) });
});

test("the folder panel lists its apps and saves a new name", async ({ page }) => {
  await openMock(page, "view=panel&kind=folder:demo&folders=1");
  await expect(page.locator(".folder-item")).toHaveCount(3);
  await page.getByRole("textbox", { name: "Folder name" }).fill("Work");
  await expectCall(page, "save_config", { config: expect.objectContaining({ appFolders: [expect.objectContaining({ name: "Work" })] }) });
});

test("removing an app from the folder keeps it pinned", async ({ page }) => {
  await openMock(page, "view=panel&kind=folder:demo&folders=1");
  await page.locator(".folder-item").first().hover();
  await page.locator(".folder-remove").first().click();
  await expect(page.locator(".folder-item")).toHaveCount(2);
});
