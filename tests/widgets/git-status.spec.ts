import { expect, test } from "@playwright/test";
import { expectCall, openMock } from "./fixtures";

const repo = (patch: Record<string, unknown> = {}) => ({
  path: "/code/app", name: "app", branch: "main", ahead: 0, behind: 0,
  files: 0, staged: 0, changed: 0, untracked: 0, conflicts: 0, error: null, ...patch,
});
const overview = (patch: Record<string, unknown> = {}) => ({ git_overview: { focused: "/code/app", repos: [repo(patch)] } });

test("a clean repository shows its branch", async ({ page }) => {
  await openMock(page, "view=dock&dev", overview());
  const tile = page.locator(".git-tile");
  await expect(tile).toHaveClass(/clean/);
  await expect(tile.locator(".git-branch")).toHaveText("main");
  await expect(tile.locator(".git-summary")).toHaveText("clean");
});

test("uncommitted files turn the tile amber", async ({ page }) => {
  await openMock(page, "view=dock&dev", overview({ files: 3, changed: 3 }));
  await expect(page.locator(".git-tile")).toHaveClass(/dirty/);
  await expect(page.locator(".git-summary")).toHaveText("3 changed");
});

test("conflicts take precedence over other changes", async ({ page }) => {
  await openMock(page, "view=dock&dev", overview({ files: 4, changed: 3, conflicts: 1 }));
  await expect(page.locator(".git-tile")).toHaveClass(/conflict/);
  await expect(page.locator(".git-summary")).toHaveText("1 conflict");
});

test("without repositories the tile asks for one", async ({ page }) => {
  await openMock(page, "view=dock&dev", { git_overview: { focused: null, repos: [] } });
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

test("a project folder adds every repository inside it, once", async ({ page }) => {
  await page.addInitScript(() => {
    Object.assign(window, { __PIER_TEST_CALLS__: [], __PIER_TEST_RESPONSES__: { pick_dev_repos: ["/home/ana/code/site", "/home/ana/erp/client", "/home/ana/erp/server"] } });
  });
  await page.goto("/?view=settings");
  await page.getByRole("tab", { name: "Widgets" }).click();
  await page.getByRole("button", { name: "Configure Git" }).click();
  await page.getByRole("button", { name: "Add folder" }).click();
  await expectCall(page, "save_config", {
    config: expect.objectContaining({ devRepos: ["/home/ana/code/pier-dock", "/home/ana/code/site", "/home/ana/erp/client", "/home/ana/erp/server"] }),
  });
});

test("repositories sharing a project folder show it in the title", async ({ page }) => {
  const paths = ["/code/pier-dock", "/code/erp/client", "/code/erp/server"];
  const repos = paths.map((path) => repo({ path, name: path.split("/").pop() }));
  await openMock(page, "view=panel&kind=git-status", { git_overview: { focused: paths[0], repos } });
  await expect(page.locator(".git-row .list-title")).toHaveText(["pier-dock", "erp / client", "erp / server"]);
});
