import { LogicalPosition } from "@tauri-apps/api/dpi";
import type { MouseEvent } from "react";

let anchored = false;

/** Se o sistema precisa da posição dos menus (`PlatformInfo.anchorMenus`). */
export const setMenusAnchored = (value: boolean) => void (anchored = value);

/**
 * Onde abrir um menu nativo, em pixels da janela, ou `undefined` para abrir no cursor.
 *
 * Chame antes de qualquer `await`: depois dele o React já limpou o `currentTarget`.
 */
export function menuPoint(e: Pick<MouseEvent, "clientX" | "clientY" | "currentTarget">): LogicalPosition | undefined {
  if (!anchored) return undefined;
  // Pelo teclado o evento não tem coordenadas: abre no próprio item.
  if (!e.clientX && !e.clientY) {
    const rect = e.currentTarget.getBoundingClientRect();
    return new LogicalPosition(rect.left, rect.top);
  }
  return new LogicalPosition(e.clientX, e.clientY);
}
