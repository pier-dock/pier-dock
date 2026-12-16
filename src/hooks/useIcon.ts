import { useEffect, useState } from "react";
import { ipc } from "../lib/ipc";
import { ImageCache } from "../lib/imageCache";

const cache = new ImageCache(64, 2 * 1024 * 1024);

function loadIcon(key: string, small: boolean): Promise<string | null> {
  const id = `${small ? "s" : "l"}:${key}`;
  // Falha transitória (pacote da Store ainda não registrado no boot) não pode virar null para sempre.
  return cache.load(id, () => ipc.getIcon(key, small).catch(() => null));
}

/** `small` serve ícones até ~48 px na tela (listas, popovers): a versão cheia é de 256 px. */
export function useIcon(key: string | null | undefined, small = false): string | null {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    if (!key) {
      setSrc(null);
      return;
    }
    let alive = true;
    loadIcon(key, small).then((s) => alive && setSrc(s));
    return () => {
      alive = false;
    };
  }, [key, small]);
  return src;
}
