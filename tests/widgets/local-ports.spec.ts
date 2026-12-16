import { expect, test } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const ports = {
  local_ports: [
    { port: 3000, pid: 812, name: "node" },
    { port: 5432, pid: null, name: "" },
  ],
};

test("the tile shows the dev port and how many others are open", async ({ page }) => {
  await openMock(page, "view=dock&dev", ports);
  const tile = page.locator(".ports-tile");
  await expect(tile.locator(".ports-main")).toHaveText(":3000");
  await expect(tile.locator(".ports-sub")).toHaveText("node +1");
});

test("without ports the tile is idle", async ({ page }) => {
  await openMock(page, "view=dock&dev", { local_ports: [] });
  await expect(page.locator(".ports-tile.idle")).toBeVisible();
});

test("opening a port asks the backend for that port", async ({ page }) => {
  await openMock(page, "view=panel&kind=local-ports", ports);
  await page.getByRole("button", { name: "Open localhost:3000" }).click();
  await expectCall(page, "open_local_port", { port: 3000 });
});

test("stopping needs a second click", async ({ page }) => {
  await openMock(page, "view=panel&kind=local-ports", { ...ports, stop_local_port: true });
  await page.getByRole("button", { name: "Stop node on port 3000" }).click();
  const calls = () => page.evaluate(() => (window as unknown as { __PIER_TEST_CALLS__: { command: string }[] }).__PIER_TEST_CALLS__.filter((c) => c.command === "stop_local_port").length);
  expect(await calls()).toBe(0);
  await page.getByRole("button", { name: "Stop?" }).click();
  await expectCall(page, "stop_local_port", { port: 3000, pid: 812, force: false });
});

test("a process that survives offers to force it", async ({ page }) => {
  await openMock(page, "view=panel&kind=local-ports", { ...ports, stop_local_port: false });
  await page.getByRole("button", { name: "Stop node on port 3000" }).click();
  await page.getByRole("button", { name: "Stop?" }).click();
  await page.getByRole("button", { name: "Force" }).click();
  await expectCall(page, "stop_local_port", { port: 3000, pid: 812, force: true });
});

test("a port owned by someone else cannot be stopped", async ({ page }) => {
  await openMock(page, "view=panel&kind=local-ports", ports);
  const row = page.locator(".ports-row").filter({ hasText: ":5432" });
  await expect(row).toContainText("another user");
  await expect(row.getByRole("button")).toHaveCount(1);
});
