import type { Rect } from "./layer";

/** O balão está inteiro na janela e não cobre a barra? Meio pixel de folga para o arredondamento. */
export function fits(bubble: Rect, bar: Rect, view: { width: number; height: number }) {
  const inside = bubble.x >= -0.5 && bubble.y >= -0.5 && bubble.x + bubble.width <= view.width + 0.5 && bubble.y + bubble.height <= view.height + 0.5;
  const apart = bubble.x >= bar.x + bar.width || bubble.x + bubble.width <= bar.x || bubble.y >= bar.y + bar.height || bubble.y + bubble.height <= bar.y;
  return inside && apart;
}
