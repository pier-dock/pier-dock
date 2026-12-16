import { useEffect, useState } from "react";
import { ipc, type AppEntry } from "../lib/ipc";
import { ImageCache } from "../lib/imageCache";
import { normalizePack, resolvePackIcon, type PackTarget } from "../lib/iconPack";
import { useConfig } from "../store/config";
import type { DockApp } from "../dock/apps";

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

function toPackTarget(item: DockApp | AppEntry, iconKey: string): PackTarget {
  if ("windows" in item) {
    return {
      id: item.key,
      name: item.name,
      target: item.launchTarget,
      exe: item.pinned?.exe ?? item.windows[0]?.exe,
      aumid: item.pinned?.aumid ?? item.windows[0]?.aumid,
      iconKey,
    };
  }
  return {
    id: item.id,
    name: item.name,
    target: item.target,
    exe: item.exe,
    aumid: item.aumid,
    iconKey,
  };
}

/** Resolves an app's icon, honoring the active `iconPack` setting before falling back to the OS icon. */
export function useAppIcon(item: DockApp | AppEntry, iconKey: string, small = false): string | null {
  const pack = normalizePack(useConfig((s) => s.config?.iconPack));
  const packed = pack === "pier" ? resolvePackIcon(toPackTarget(item, iconKey)) : null;
  const native = useIcon(packed ? null : iconKey, small);
  return packed ?? native;
}
