import { test } from "node:test";
import assert from "node:assert/strict";
import { runDuration } from "./pipeline.ts";

const startedAt = "2026-12-16T10:00:00Z";
const start = Date.parse(startedAt);

test("a finished run lasts until its last update", () => {
  assert.equal(runDuration({ state: "success", startedAt, updatedAt: "2026-12-16T10:03:20Z" }, start + 999_999), "3m 20s");
});

test("a running run counts up to now", () => {
  assert.equal(runDuration({ state: "running", startedAt, updatedAt: startedAt }, start + 42_000), "42s");
});

test("long runs show hours and minutes", () => {
  assert.equal(runDuration({ state: "failed", startedAt, updatedAt: "2026-12-16T11:05:59Z" }, start), "1h 5m");
});

test("a missing date gives no duration", () => {
  assert.equal(runDuration({ state: "success", startedAt: "", updatedAt: "" }, start), "");
});
