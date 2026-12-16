import assert from "node:assert/strict";
import { test } from "node:test";
import { ImageCache } from "./imageCache.ts";

test("deduplicates concurrent image reads", async () => {
  const cache = new ImageCache(2, 100);
  let reads = 0;
  const read = async () => { reads++; return "image"; };
  const first = cache.load("a", read);
  assert.equal(cache.load("a", read), first);
  assert.equal(await first, "image");
  assert.equal(reads, 1);
});

test("evicts the least recently used image at the entry limit", async () => {
  const cache = new ImageCache(2, 100);
  const a = cache.load("a", async () => "a");
  const b = cache.load("b", async () => "b");
  await Promise.all([a, b]);
  assert.equal(cache.load("a", async () => "unexpected"), a);
  await cache.load("c", async () => "c");
  assert.equal(cache.load("a", async () => "unexpected"), a);
  assert.equal(await cache.load("b", async () => "reloaded"), "reloaded");
});

test("limits retained image bytes even with few entries", async () => {
  const cache = new ImageCache(10, 12);
  await cache.load("a", async () => "aaaa");
  await cache.load("b", async () => "bbbb");
  assert.equal(await cache.load("a", async () => "new"), "new");
});

test("returns oversized images without retaining them", async () => {
  const cache = new ImageCache(10, 4);
  assert.equal(await cache.load("large", async () => "oversized"), "oversized");
  assert.equal(await cache.load("large", async () => "ok"), "ok");
});

test("does not retain failed or missing images", async () => {
  const cache = new ImageCache(2, 100);
  await assert.rejects(cache.load("a", async () => { throw new Error("offline"); }), /offline/);
  assert.equal(await cache.load("a", async () => null), null);
  assert.equal(await cache.load("a", async () => "available"), "available");
});

test("an evicted pending read cannot replace or evict a newer entry", async () => {
  const cache = new ImageCache(1, 8);
  let resolve!: (value: string) => void;
  const old = cache.load("a", () => new Promise<string>((done) => { resolve = done; }));
  await Promise.resolve();
  await cache.load("b", async () => "b");
  const current = cache.load("a", async () => "new");
  await current;
  resolve("a very large old image");
  await old;
  assert.equal(cache.load("a", async () => "unexpected"), current);
});
