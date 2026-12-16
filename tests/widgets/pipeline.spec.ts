import { expect, test } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const run = (patch: Record<string, unknown> = {}) => ({
  id: 7, workflow: "CI", title: "fix: hide the dock", branch: "main", state: "success",
  startedAt: "2026-12-16T10:00:00Z", updatedAt: "2026-12-16T10:03:20Z",
  url: "https://github.com/acme/app/actions/runs/7", ...patch,
});
const ok = (patch: Record<string, unknown> = {}) => ({ pipeline_status: { status: "ok", repo: "acme/app", runs: [run(patch)], error: null } });
const without = (status: string, error: string | null = null) => ({ pipeline_status: { status, repo: "", runs: [], error } });

for (const state of ["success", "failed", "running", "other"]) {
  test(`the tile shows a ${state} run`, async ({ page }) => {
    await openMock(page, "view=dock&dev", ok({ state }));
    await expect(page.locator(".pipeline-tile .pipeline-icon")).toHaveClass(new RegExp(state));
  });
}

test("a finished run shows how long it took", async ({ page }) => {
  await openMock(page, "view=dock&dev", ok());
  await expect(page.locator(".pipeline-sub")).toHaveText("3m 20s");
});

test("clicking a run opens its log", async ({ page }) => {
  await openMock(page, "view=panel&kind=pipeline", ok());
  await page.getByRole("button", { name: /fix: hide the dock/ }).click();
  await expectCall(page, "open_pipeline_run", { url: "https://github.com/acme/app/actions/runs/7" });
});

test("without a token the panel leads to the GitHub settings", async ({ page }) => {
  await openMock(page, "view=panel&kind=pipeline", without("no-token"));
  await page.locator(".action-footer button").click();
  await expectCall(page, "open_settings", { tab: "github" });
});

test("without a repository the panel leads to the widget settings", async ({ page }) => {
  await openMock(page, "view=panel&kind=pipeline", without("no-repo"));
  await page.locator(".action-footer button").click();
  await expectCall(page, "open_settings", { tab: "widgets" });
});

test("an API failure is shown", async ({ page }) => {
  await openMock(page, "view=panel&kind=pipeline", without("error", "403 Forbidden"));
  await expect(page.locator(".pipeline-error")).toHaveText("403 Forbidden");
});
