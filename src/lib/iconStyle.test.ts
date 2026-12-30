import assert from "node:assert/strict";
import { test } from "node:test";
import { extractLogo, liftColor, type Pixels } from "./iconStyle.ts";

type Rgba = [number, number, number, number];

function draw(size: number, at: (x: number, y: number) => Rgba): Pixels {
  const data = new Uint8ClampedArray(size * size * 4);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) data.set(at(x, y), (y * size + x) * 4);
  return { data, width: size, height: size };
}

const inside = (x: number, y: number, r: number) => Math.hypot(x - 31.5, y - 31.5) < r;
const pixel = ({ data, width }: Pixels, x: number, y: number) => [...data.slice((y * width + x) * 4, (y * width + x) * 4 + 4)];
const badge = draw(64, (x, y) => (inside(x, y, 10) ? [255, 255, 255, 255] : inside(x, y, 31) ? [88, 101, 242, 255] : [0, 0, 0, 0]));

test("a white logo on a colored plate loses the plate and takes its color", () => {
  const logo = extractLogo(badge, "original")!;
  assert.equal(logo.extracted, true);
  assert.equal(pixel(logo, 31, 8)[3], 0);
  const [r, , b, a] = pixel(logo, 31, 31);
  assert.equal(a, 255);
  assert.ok(b > r + 40);
});

test("a loose logo keeps its colors in Original and turns gray in the one-color packs", () => {
  const loose = draw(64, (_, y) => (y > 20 && y < 40 ? [230, 90, 40, 255] : [0, 0, 0, 0]));
  assert.deepEqual(pixel(extractLogo(loose, "original")!, 31, 31), [230, 90, 40, 255]);
  const [r, g, b] = pixel(extractLogo(loose, "mono-white")!, 31, 31);
  assert.ok(r === g && g === b && r < 60);
});

test("an empty icon has no logo, and dark colors are lifted without losing their hue", () => {
  assert.equal(extractLogo(draw(8, () => [0, 0, 0, 0]), "original"), null);
  const [r, g, b] = liftColor([0, 0, 90]);
  assert.ok(b > r && b > g && r > 0);
});
