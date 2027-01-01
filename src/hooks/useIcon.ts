import { useEffect, useState } from "react";
import { ipc, type AppEntry } from "../lib/ipc";
import { ImageCache } from "../lib/imageCache";
import { normalizePack, packDrawing, type IconPack, type PackTarget } from "../lib/iconPack";
import { styleIcon } from "../lib/iconStyle";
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

const styled = new ImageCache(256, 12 * 1024 * 1024);

/** O ícone do app no estilo do pacote: o do próprio sistema, redesenhado, ou o logo que o pacote traz. */
function loadPackIcon(target: PackTarget, iconKey: string, pack: Exclude<IconPack, "system">, small: boolean): Promise<string | null> {
  const drawing = packDrawing(target, pack);
  const size = small ? 96 : 256;
  /** O desenho do pacote; fora do Original, um logo em imagem ainda passa pelas cores do pacote. */
  const drawn = async () => {
    if (!drawing?.logo || pack === "original") return drawing?.url ?? null;
    return (await styleIcon(drawing.logo, pack, { size, keepPlate: true }).catch(() => null)) ?? drawing.url;
  };
  if (drawing?.fixed) return drawing.logo ? styled.load(`${pack}:${small ? "s" : "l"}:${drawing.logo}`, drawn) : drawn();
  return styled.load(`${pack}:${small ? "s" : "l"}:${iconKey}:${drawing?.brand ? target.id ?? target.name : ""}`, async () => {
    const native = await loadIcon(iconKey, small);
    if (!native) return drawn();
    const own = await styleIcon(native, pack, { size, drawn: !!drawing?.brand, branded: drawing?.branded }).catch(() => null);
    return own ?? (await drawn()) ?? native;
  });
}

/** Resolves an app's icon in `pack` (default: the one picked in the settings). */
export function useAppIcon(item: DockApp | AppEntry, iconKey: string, small = false, pack?: IconPack): string | null {
  const saved = useConfig((s) => s.config?.iconPack);
  const active = pack ?? normalizePack(saved);
  const [src, setSrc] = useState<string | null>(null);
  const target = toPackTarget(item, iconKey);
  const targetKey = JSON.stringify(target);
  useEffect(() => {
    let alive = true;
    const load = active === "system" ? loadIcon(iconKey, small) : loadPackIcon(JSON.parse(targetKey), iconKey, active, small);
    load.then((s) => alive && setSrc(s));
    return () => {
      alive = false;
    };
  }, [targetKey, iconKey, small, active]);
  return src;
}
