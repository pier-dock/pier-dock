import { expect, test } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const repo = (patch: Record<string, unknown> = {}) => ({
  path: "/code/app", name: "app", branch: "main", ahead: 0, behind: 0,
  files: 0, staged: 0, changed: 0, untracked: 0, conflicts: 0, error: null, ...patch,
});
const overview = (patch: Record<string, unknown> = {}) => ({ git_overview: { focused: "/code/app", repos: [repo(patch)] } });

test("a clean repository shows its branch", async ({ page }) => {
  await openMock(page, "view=dock&new", overview());
  const tile = page.locator(".git-tile");
  await expect(tile).toHaveClass(/clean/);
  await expect(tile.locator(".git-branch")).toHaveText("main");
  await expect(tile.locator(".git-summary")).toHaveText("clean");
});

test("uncommitted files turn the tile amber", async ({ page }) => {
  await openMock(page, "view=dock&new", overview({ files: 3, changed: 3 }));
  await expect(page.locator(".git-tile")).toHaveClass(/dirty/);
  await expect(page.locator(".git-summary")).toHaveText("3 files changed");
});

test("conflicts take precedence over other changes", async ({ page }) => {
  await openMock(page, "view=dock&new", overview({ files: 4, changed: 3, conflicts: 1 }));
  await expect(page.locator(".git-tile")).toHaveClass(/conflict/);
  await expect(page.locator(".git-summary")).toHaveText("1 conflict");
});

test("without repositories the tile asks for one", async ({ page }) => {
  await openMock(page, "view=dock&new", { git_overview: { focused: null, repos: [] } });
  await expect(page.locator(".git-tile.idle")).toContainText("add a repository");
});

test("the panel pins a repository", async ({ page }) => {
  await openMock(page, "view=panel&kind=git-status");
  await page.getByRole("button", { name: "Pin site" }).click();
  await expectCall(page, "save_config", { config: expect.objectContaining({ devRepoPinned: "/home/ana/code/site" }) });
  await expect(page.getByRole("button", { name: "Unpin site" })).toBeVisible();
});

test("the panel opens the repository folder", async ({ page }) => {
  await openMock(page, "view=panel&kind=git-status");
  await page.getByRole("button", { name: "Open site folder" }).click();
  await expectCall(page, "open_dev_repo", { path: "/home/ana/code/site" });
});
