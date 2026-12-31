import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import worker from "./index.ts";

const realFetch = globalThis.fetch;
afterEach(() => {
  globalThis.fetch = realFetch;
});

/** Answers each repository with a status and records who was called, with which token. */
function github(statuses: Record<string, number>) {
  const calls: string[] = [];
  globalThis.fetch = (async (url: string, init: RequestInit) => {
    const repo = url.replace("https://api.github.com/repos/", "").replace("/issues", "");
    calls.push(`${repo} ${new Headers(init.headers).get("Authorization")}`);
    const status = statuses[repo] ?? 404;
    return Response.json(status === 201 ? { html_url: `https://github.com/${repo}/issues/1` } : { message: "no" }, { status });
  }) as typeof fetch;
  return calls;
}

const env = { REPO: "old/pier", GITHUB_TOKEN: "a", NEXT_REPO: "new/pier", LIMITER: { limit: async () => ({ success: true }) } };
const send = (extra: object = {}) =>
  worker.fetch(new Request("https://report.test", { method: "POST", body: JSON.stringify({ kind: "bug", title: "Froze", body: "Details" }) }), { ...env, ...extra });

test("before the move, only the current repository is used", async () => {
  const calls = github({ "old/pier": 201 });
  const response = await send();
  assert.deepEqual(await response.json(), { url: "https://github.com/old/pier/issues/1" });
  assert.deepEqual(calls, ["old/pier Bearer a"]);
});

test("after the move, the new repository gets the report once", async () => {
  const calls = github({ "new/pier": 201, "old/pier": 201 });
  const response = await send({ NEXT_GITHUB_TOKEN: "b" });
  assert.deepEqual(await response.json(), { url: "https://github.com/new/pier/issues/1" });
  assert.deepEqual(calls, ["new/pier Bearer b"]);
});

test("a refusal falls back to the current repository", async () => {
  const calls = github({ "new/pier": 404, "old/pier": 201 });
  assert.equal((await send({ NEXT_GITHUB_TOKEN: "b" })).status, 200);
  assert.deepEqual(calls, ["new/pier Bearer b", "old/pier Bearer a"]);
});

test("a server error isn't retried elsewhere, since the issue may exist", async () => {
  const calls = github({ "new/pier": 500, "old/pier": 201 });
  assert.equal((await send({ NEXT_GITHUB_TOKEN: "b" })).status, 502);
  assert.equal(calls.length, 1);
});

test("the app gets an error when every repository refuses", async () => {
  github({ "old/pier": 401 });
  assert.equal((await send()).status, 502);
});
