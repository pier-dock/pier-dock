import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { menuPoint, setMenusAnchored } from "./menuPoint.ts";

const target = { getBoundingClientRect: () => ({ left: 40, top: 12 }) } as unknown as Element;

afterEach(() => setMenusAnchored(false));

test("leaves the menu at the cursor by default", () => {
  assert.equal(menuPoint({ clientX: 10, clientY: 20, currentTarget: target }), undefined);
});

test("anchors at the click, or at the element when opened from the keyboard", () => {
  setMenusAnchored(true);
  const click = menuPoint({ clientX: 10, clientY: 20, currentTarget: target });
  assert.deepEqual([click?.x, click?.y], [10, 20]);
  const key = menuPoint({ clientX: 0, clientY: 0, currentTarget: target });
  assert.deepEqual([key?.x, key?.y], [40, 12]);
});
