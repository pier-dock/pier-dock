import assert from "node:assert/strict";
import { test } from "node:test";
import { extractLogo, gruvboxGradient, liftColor, parseHex, type Pixels } from "./iconStyle.ts";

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

test("Gruvbox takes each brand hue to the closest color of the palette", () => {
  const dark = (hex: string) => gruvboxGradient(parseHex(hex), "gruvbox-dark")[1];
  assert.deepEqual(dark("#FF0000"), parseHex("#FB4934"));
  assert.deepEqual(dark("#1F9CF0"), parseHex("#83A598"));
  assert.deepEqual(dark("#7C3AED"), parseHex("#D3869B"));
  const [r, , b] = dark("#5865F2");
  assert.ok(b > r, "Discord stays blue");
  assert.deepEqual(dark("#FFFFFF"), parseHex("#FBF1C7"));
  assert.deepEqual(gruvboxGradient(parseHex("#FF0000"), "gruvbox-light")[1], parseHex("#9D0006"));
});

test("a logo with several colors keeps them apart in Gruvbox", () => {
  const two = draw(64, (x, y) => (y < 20 || y > 40 ? [0, 0, 0, 0] : x < 32 ? [230, 40, 40, 255] : [40, 110, 230, 255]));
  const logo = extractLogo(two, "gruvbox-dark")!;
  const [left, right] = [pixel(logo, 10, 31), pixel(logo, 50, 31)];
  assert.ok(left[0] > left[2] + 100);
  assert.ok(right[2] > right[0]);
});

test("a white logo is readable on the light Gruvbox tile, and white details on a color stay light", () => {
  const white = draw(64, (_, y) => (y > 20 && y < 40 ? [255, 255, 255, 255] : [0, 0, 0, 0]));
  assert.deepEqual(pixel(extractLogo(white, "gruvbox-light")!, 31, 31), [...parseHex("#3C3836"), 255]);
  const play = draw(64, (x, y) => (y < 14 || y > 50 ? [0, 0, 0, 0] : inside(x, y, 8) ? [255, 255, 255, 255] : [255, 0, 0, 255]));
  const logo = extractLogo(play, "gruvbox-light")!;
  assert.deepEqual(pixel(logo, 31, 31), [...parseHex("#FBF1C7"), 255]);
  assert.deepEqual(pixel(logo, 4, 31), [...parseHex("#9D0006"), 255]);
});

test("white parts on the outline of a colored logo don't vanish into the light Gruvbox tile", () => {
  const half = draw(64, (x, y) => (y < 14 || y > 50 ? [0, 0, 0, 0] : x < 40 ? [255, 0, 0, 255] : [255, 255, 255, 255]));
  assert.deepEqual(pixel(extractLogo(half, "gruvbox-light")!, 50, 31), [...parseHex("#BDAE93"), 255]);
});
