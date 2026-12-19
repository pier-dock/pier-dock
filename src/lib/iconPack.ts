import { PACK_ICONS, type PackIconEntry } from "./packIcons.generated.ts";

export type IconPack = "system" | "original" | "mono-dark" | "mono-white";
export type PackedVariant = Exclude<IconPack, "system">;

export interface PackTarget {
  id?: string | null;
  name?: string | null;
  target?: string | null;
  exe?: string | null;
  aumid?: string | null;
  iconKey?: string | null;
}

const PACK_STYLES: Record<PackedVariant, { tile: string; border: string; mono?: string }> = {
  original: { tile: "#1C1C1F", border: "#3A3A40" },
  "mono-dark": { tile: "#1C1C1F", border: "#3A3A40", mono: "#FFFFFF" },
  "mono-white": { tile: "#F5F5F7", border: "#D8D8DE", mono: "#1C1C1F" },
};

const encodedCache = new Map<string, string>();

function toDataUrl(entry: PackIconEntry, variant: PackedVariant): string {
  if (entry.png) return entry.png[variant];
  const cacheKey = `${variant}:${entry.id}`;
  const hit = encodedCache.get(cacheKey);
  if (hit) return hit;
  const style = PACK_STYLES[variant];
  const color = style.mono ?? entry.color ?? "#FFFFFF";
  const glyph = (entry.glyph ?? "").replaceAll("__C__", color);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">` +
    `<rect x="0" y="0" width="512" height="512" rx="112" fill="${style.tile}"/>` +
    `<rect x="2" y="2" width="508" height="508" rx="110" fill="none" stroke="${style.border}" stroke-width="4"/>` +
    `${glyph}</svg>`;
  const url = `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  encodedCache.set(cacheKey, url);
  return url;
}

export function normalizePack(pack?: string | null): IconPack {
  if (pack === "original" || pack === "pier") return "original";
  if (pack === "mono-dark" || pack === "mono-white") return pack;
  return "system";
}

/**
 * Returns a Pier Icon Pack data URL matching `target` for the selected pack variant, or `null`
 * so the caller falls back to the system/native icon.
 */
export function resolvePackIcon(target: PackTarget, pack: IconPack = "original"): string | null {
  if (pack === "system") return null;
  const candidates = [target.aumid, target.id, target.exe, target.target, target.iconKey, target.name]
    .filter((v): v is string => Boolean(v && v.trim()))
    .map((v) => v.trim());
  for (const raw of candidates) {
    const base = raw.split(/[\\/]/).pop() ?? raw;
    for (const candidate of [raw, base]) {
      const match = PACK_ICONS.find((entry) => entry.match.test(candidate));
      if (match) return toDataUrl(match, pack);
    }
  }
  return null;
}

export const PACK_ICON_IDS = PACK_ICONS.map((e) => e.id);
