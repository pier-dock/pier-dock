import { PACK_ICONS, type PackIconEntry } from "./packIcons.generated.ts";
import { TILES, TILE_RADIUS, gruvboxGradient, isGruvbox, isMono, logoGradient, parseHex, toHex, type PackedVariant } from "./iconStyle.ts";

export type IconPack = "system" | PackedVariant;

export interface PackTarget {
  id?: string | null;
  name?: string | null;
  target?: string | null;
  exe?: string | null;
  aumid?: string | null;
  iconKey?: string | null;
}

const encodedCache = new Map<string, string>();

/** A pasta do gerenciador de arquivos, em três partes: aba, corpo e etiqueta. */
const FOLDER: Record<PackedVariant, [string, string, string]> = {
  original: ["#2F7BF0", "#63B8FF", "#A9D8FF"],
  "mono-dark": ["#A8A8AD", "#EDEDEF", "#6A6A70"],
  "mono-white": ["#55555B", "#18181A", "#98989F"],
  "gruvbox-dark": ["#D79921", "#FABD2F", "#FBF1C7"],
  "gruvbox-light": ["#8F5A0C", "#B57614", "#FBF1C7"],
};

/** Desenhos de sistema (engrenagem, pasta, relógio…), sem marca: só valem quando o app não tem ícone. */
const isGeneric = (entry: PackIconEntry) => !!entry.glyph?.includes('stroke="__C__"');

const stops = ([top, bottom]: [string, string]) => `<stop offset="0" stop-color="${top}"/><stop offset="1" stop-color="${bottom}"/>`;

/** Leva as cores do logo aos tons do pacote, como `toTones` faz com os pixels. */
const TONE_FILTERS = { "mono-dark": { slope: 0.72, intercept: 0.3 }, "mono-white": { slope: -0.62, intercept: 0.68 } };

function toDataUrl(entry: PackIconEntry, variant: PackedVariant): string {
  const cacheKey = `${variant}:${entry.id}`;
  const hit = encodedCache.get(cacheKey);
  if (hit) return hit;
  const { top, bottom, rim } = TILES[variant];
  let defs = "";
  let logo: string;
  if (entry.id === "files") {
    const [tab, body, label] = FOLDER[variant];
    logo =
      `<g transform="scale(5.12)"><path d="M18 30a7 7 0 0 1 7-7h16l8 8h26a7 7 0 0 1 7 7v4H18z" fill="${tab}"/>` +
      `<rect x="18" y="37" width="64" height="40" rx="7" fill="${body}"/><rect x="28" y="64" width="20" height="5" rx="2.5" fill="${label}"/></g>`;
  } else if (entry.logo) {
    const tone = isMono(variant) ? TONE_FILTERS[variant] : null;
    if (tone) {
      const curve = ["R", "G", "B"].map((c) => `<feFunc${c} type="linear" slope="${tone.slope}" intercept="${tone.intercept}"/>`).join("");
      defs = `<filter id="tone" color-interpolation-filters="sRGB"><feColorMatrix type="saturate" values="0"/><feComponentTransfer>${curve}</feComponentTransfer></filter>`;
    }
    logo = `<image x="92" y="92" width="328" height="328" href="${entry.logo}"${tone ? ' filter="url(#tone)"' : ""}/>`;
  } else {
    const color = parseHex(entry.color ?? "#FFFFFF");
    const shade = (
      variant === "mono-dark"
        ? ["#FFFFFF", "#C9C9CE"]
        : variant === "mono-white"
          ? ["#3A3A3E", "#121214"]
          : (isGruvbox(variant) ? gruvboxGradient(color, variant) : logoGradient(color)).map(toHex)
    ) as [string, string];
    // O degradê vale para o logo inteiro, e não para cada traço: as coordenadas são as do bloco,
    // desfeito o `translate(x y) scale(k)` do desenho. Uma máscara faria o mesmo, mas o WebKit a
    // desenha em baixa resolução e o logo sai serrilhado na ampliação.
    const glyph = entry.glyph ?? "";
    const [y, k] = (/translate\(\S+ (\S+)\) scale\((\S+)\)/.exec(glyph)?.slice(1) ?? ["0", "1"]).map(Number);
    defs = `<linearGradient id="logo" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="${(96 - y) / k}" y2="${(416 - y) / k}">${stops(shade)}</linearGradient>`;
    logo = glyph.replaceAll("__C__", "url(#logo)");
  }
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">` +
    `<defs><linearGradient id="tile" x2="0" y2="1">${stops([top, bottom])}</linearGradient>${defs}</defs>` +
    `<rect width="512" height="512" rx="${512 * TILE_RADIUS}" fill="url(#tile)"/>` +
    `<rect x="2.5" y="2.5" width="507" height="507" rx="${512 * TILE_RADIUS - 2.5}" fill="none" stroke="${rim}" stroke-width="5"/>` +
    `${logo}</svg>`;
  const url = `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  encodedCache.set(cacheKey, url);
  return url;
}

export function normalizePack(pack?: string | null): IconPack {
  if (pack === "original" || pack === "pier") return "original";
  return Object.keys(TILES).includes(pack ?? "") ? (pack as PackedVariant) : "system";
}

function findEntry(target: PackTarget): PackIconEntry | null {
  const candidates = [target.aumid, target.id, target.exe, target.target, target.iconKey, target.name]
    .filter((v): v is string => Boolean(v && v.trim()))
    .map((v) => v.trim());
  for (const raw of candidates) {
    const base = raw.split(/[\\/]/).pop() ?? raw;
    for (const candidate of [raw, base]) {
      // "Files" ou "Settings" no meio de um caminho (`C:\\Program Files`) não diz qual é o app.
      const path = /[\\/]/.test(candidate);
      const match = PACK_ICONS.find((entry) => entry.match.test(candidate) && !(path && isGeneric(entry)));
      if (match) return match;
    }
  }
  return null;
}

/**
 * O desenho do pacote para `target`, ou `null` se não houver. `brand` diz se é o logo do app: os
 * genéricos só entram quando o sistema não tem ícone para ele. `fixed` ganha sempre do ícone do
 * sistema: a pasta do pacote e, nos estilos de uma cor, o logo desenhado, mais nítido em tons de cinza.
 * `branded` diz se o logo é só daquele app: o do LibreOffice é o mesmo para o Writer, o Calc e o
 * Impress, e por isso não ganha do ícone do sistema. `logo` é a imagem do
 * logo quando ele não é vetorial: fora do Original ela sai melhor pelo canvas (`styleIcon`), porque
 * o WebKit aplica os filtros do SVG em baixa resolução e o Gruvbox troca cada cor por outra.
 */
export function packDrawing(target: PackTarget, pack: IconPack): { url: string; brand: boolean; branded: boolean; fixed: boolean; logo?: string } | null {
  const entry = pack === "system" ? null : findEntry(target);
  if (!entry || pack === "system") return null;
  const brand = !isGeneric(entry);
  const branded = brand && entry.id !== "libreoffice";
  return { url: toDataUrl(entry, pack), brand, branded, logo: entry.logo, fixed: entry.id === "files" || (branded && isMono(pack)) };
}

export const resolvePackIcon = (target: PackTarget, pack: IconPack = "original") => packDrawing(target, pack)?.url ?? null;

export const PACK_ICON_IDS = PACK_ICONS.map((e) => e.id);
