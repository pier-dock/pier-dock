/**
 * Desenha o ícone de um app no estilo dos pacotes do Pier: o logo dele, sem o fundo próprio, num
 * bloco escuro (Original), preto (Black), branco (White) ou nas cores do Gruvbox. O cálculo é
 * sobre pixels RGBA puros; só `styleIcon` precisa de canvas.
 */
export type MonoVariant = "mono-dark" | "mono-white";
export type GruvboxVariant = "gruvbox-dark" | "gruvbox-light";
export type PackedVariant = "original" | MonoVariant | GruvboxVariant;

export const isMono = (variant: PackedVariant): variant is MonoVariant => variant === "mono-dark" || variant === "mono-white";
export const isGruvbox = (variant: PackedVariant): variant is GruvboxVariant => variant === "gruvbox-dark" || variant === "gruvbox-light";

export const TILE_RADIUS = 0.23;

export const TILES: Record<PackedVariant, { top: string; bottom: string; rim: string }> = {
  original: { top: "#36363A", bottom: "#151517", rim: "rgba(255,255,255,0.16)" },
  "mono-dark": { top: "#111112", bottom: "#000000", rim: "rgba(255,255,255,0.14)" },
  "mono-white": { top: "#FFFFFF", bottom: "#E9E9ED", rim: "rgba(0,0,0,0.10)" },
  "gruvbox-dark": { top: "#3C3836", bottom: "#282828", rim: "rgba(251,241,199,0.14)" },
  "gruvbox-light": { top: "#FBF1C7", bottom: "#EBDBB2", rim: "rgba(60,56,54,0.14)" },
};

/** Tons de cinza do logo nos pacotes de uma cor: do detalhe mais escuro ao mais claro do original. */
const TONES = { "mono-dark": [0x5c, 0xf2], "mono-white": [0xa4, 0x18] } as const;

type Rgb = [number, number, number];

export interface Pixels {
  data: Uint8ClampedArray;
  width: number;
  height: number;
}

const luma = (r: number, g: number, b: number) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
const chroma = ([r, g, b]: Rgb) => Math.max(r, g, b) - Math.min(r, g, b);
const mix = (from: Rgb, to: Rgb, t: number): Rgb => [0, 1, 2].map((i) => Math.round(from[i] + (to[i] - from[i]) * t)) as Rgb;
const WHITE: Rgb = [255, 255, 255];
const smoothstep = (a: number, b: number, v: number) => {
  const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

export const parseHex = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
export const toHex = (rgb: Rgb) => `#${rgb.map((v) => v.toString(16).padStart(2, "0")).join("")}`;

/** Clareia uma cor escura demais para o bloco escuro, sem perder o matiz. */
export function liftColor(color: Rgb, min = 105): Rgb {
  const light = luma(...color);
  if (light >= min) return color;
  // Primeiro leva o canal mais forte ao máximo, que mantém a cor viva; o resto vem do branco.
  const peak = Math.max(...color);
  const vivid = (peak > 40 && chroma(color) > 12 ? color.map((v) => Math.min(255, (v * 235) / peak)) : color) as Rgb;
  const reached = luma(...vivid);
  if (reached >= min) return mix(color, vivid, (min - light) / (reached - light));
  return mix(vivid, WHITE, (min - reached) / (255 - reached));
}

/** O degradê do logo de uma cor só: mais claro em cima, como a luz do bloco. */
export function logoGradient(color: Rgb): [Rgb, Rgb] {
  const base = liftColor(color);
  return chroma(base) < 12 ? [WHITE, mix(base, [190, 190, 198], 0.5)] : [mix(base, WHITE, 0.26), base];
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export function visibleBox({ data, width, height }: Pixels): Box | null {
  let [left, top, right, bottom] = [width, height, -1, -1];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3] < 24) continue;
      if (x < left) left = x;
      if (x > right) right = x;
      if (y < top) top = y;
      if (y > bottom) bottom = y;
    }
  }
  return right < 0 ? null : { x: left, y: top, width: right - left + 1, height: bottom - top + 1 };
}

const ANGLES = 96;

interface Plate {
  /** Cor do fundo em cada ponto: ele costuma ser um degradê linear. */
  at: (x: number, y: number) => Rgb;
  color: Rgb;
  /** Distância do centro à borda, por ângulo. */
  radius: number[];
  cx: number;
  cy: number;
}

/** Plano `a + bx + cy` que melhor passa pelos valores (mínimos quadrados; `x` e `y` já centrados). */
function fitPlane(points: { x: number; y: number; v: number }[]) {
  let [sxx, sxy, syy, sxv, syv, sv] = [0, 0, 0, 0, 0, 0];
  for (const { x, y, v } of points) {
    sxx += x * x;
    sxy += x * y;
    syy += y * y;
    sxv += x * v;
    syv += y * v;
    sv += v;
  }
  const det = sxx * syy - sxy * sxy || 1;
  const b = (sxv * syy - syv * sxy) / det;
  const c = (syv * sxx - sxv * sxy) / det;
  const a = sv / points.length;
  return (x: number, y: number) => a + b * x + c * y;
}

/** O fundo próprio do ícone (quadrado arredondado ou círculo de uma cor), ou `null` se o logo é solto. */
function findPlate(image: Pixels, box: Box): Plate | null {
  const { data, width } = image;
  if (Math.abs(box.width - box.height) > Math.max(box.width, box.height) * 0.06) return null;
  let solid = 0;
  for (let y = box.y; y < box.y + box.height; y++) {
    for (let x = box.x; x < box.x + box.width; x++) if (data[(y * width + x) * 4 + 3] > 200) solid++;
  }
  // Um círculo cheio cobre 78% da caixa.
  if (solid / (box.width * box.height) < 0.74) return null;

  const cx = box.x + (box.width - 1) / 2;
  const cy = box.y + (box.height - 1) / 2;
  const size = Math.max(box.width, box.height);
  const radius: number[] = [];
  const samples: { x: number; y: number; rgb: Rgb }[] = [];
  for (let i = 0; i < ANGLES; i++) {
    const [dx, dy] = [Math.cos((i / ANGLES) * 2 * Math.PI), Math.sin((i / ANGLES) * 2 * Math.PI)];
    const offset = (r: number) => (Math.round(cy + dy * r) * width + Math.round(cx + dx * r)) * 4;
    let r = size * 0.75;
    for (; r > 0; r -= 0.5) {
      const [x, y] = [Math.round(cx + dx * r), Math.round(cy + dy * r)];
      if (x >= 0 && y >= 0 && x < width && y < image.height && data[offset(r) + 3] > 200) break;
    }
    // Um fundo é convexo e cheio: a borda nunca chega perto do centro.
    if (r < size * 0.44) return null;
    radius.push(r);
    const o = offset(r * 0.91);
    samples.push({ x: dx * r * 0.91, y: dy * r * 0.91, rgb: [data[o], data[o + 1], data[o + 2]] });
  }
  const planes = [0, 1, 2].map((c) => fitPlane(samples.map(({ x, y, rgb }) => ({ x, y, v: rgb[c] }))));
  const at = (x: number, y: number) => planes.map((plane) => plane(x - cx, y - cy)) as Rgb;
  // Uma ponta do logo pode encostar na borda, mas o resto dela tem que ser o fundo.
  const off = samples.filter(({ x, y, rgb }) => distance(rgb, planes.map((plane) => plane(x, y)) as Rgb) > 34).length;
  if (off > ANGLES * 0.12) return null;
  return { at, color: planes.map((plane) => Math.round(Math.min(255, Math.max(0, plane(0, 0))))) as Rgb, radius, cx, cy };
}

const distance = (a: Rgb, b: Rgb) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Tira o fundo e devolve só o logo, ou `null` quando não sobra um logo reconhecível. */
function withoutPlate(image: Pixels, plate: Plate): Pixels | null {
  const { width, height } = image;
  const data = new Uint8ClampedArray(image.data);
  let [area, kept, colorful] = [0, 0, 0];
  const mean: Rgb = [0, 0, 0];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      if (!data[o + 3]) continue;
      area += data[o + 3];
      const [dx, dy] = [x - plate.cx, y - plate.cy];
      const angle = Math.round(((Math.atan2(dy, dx) / (2 * Math.PI) + 1) % 1) * ANGLES) % ANGLES;
      const edge = Math.hypot(dx, dy) / plate.radius[angle];
      const rgb: Rgb = [data[o], data[o + 1], data[o + 2]];
      data[o + 3] *= smoothstep(26, 84, distance(rgb, plate.at(x, y))) * (1 - smoothstep(0.86, 0.92, edge));
      const alpha = data[o + 3];
      kept += alpha;
      if (chroma(rgb) > 40) colorful += alpha;
      for (let c = 0; c < 3; c++) mean[c] += rgb[c] * alpha;
    }
  }
  if (kept < area * 0.025 || kept > area * 0.72) return null;
  const logo = { data, width, height };
  // Logo branco sobre uma cor: no bloco escuro a cor passa do fundo para o logo, como no macOS.
  if (colorful < kept * 0.2 && chroma(plate.color) > 40) paint(logo, logoGradient(plate.color));
  else if (colorful < kept * 0.2 && luma(...(mean.map((v) => v / kept) as Rgb)) < 110) paint(logo, logoGradient(WHITE));
  return logo;
}

function paint({ data, width, height }: Pixels, [top, bottom]: [Rgb, Rgb]) {
  for (let y = 0; y < height; y++) {
    const color = mix(top, bottom, y / height);
    for (let x = 0; x < width; x++) data.set(color, (y * width + x) * 4);
  }
}

/** Um logo solto todo escuro some no bloco escuro: inverte os cinzas e clareia as cores. */
function brighten({ data }: Pixels) {
  let [light, weight] = [0, 0];
  for (let o = 0; o < data.length; o += 4) {
    if (luma(data[o], data[o + 1], data[o + 2]) > 90) light += data[o + 3];
    weight += data[o + 3];
  }
  // Basta uma parte clara (as letras de um terminal) para o ícone já se ler como veio.
  if (light > weight * 0.02) return;
  for (let o = 0; o < data.length; o += 4) {
    if (!data[o + 3]) continue;
    const rgb: Rgb = [data[o], data[o + 1], data[o + 2]];
    data.set(chroma(rgb) < 28 ? (rgb.map((v) => 255 - v) as Rgb) : liftColor(rgb), o);
  }
}

/**
 * De uma luminância ao lugar dela entre o tom fraco (0) e o forte (1), esticando o contraste dos
 * pixels de `include`. `edge` é a parte ignorada em cada ponta, e abaixo de `flat` de contraste o logo é liso.
 * Com `strong`, a maior parte do logo fica perto do tom forte, e só o detalhe vai para o fraco.
 */
function toneCurve({ data }: Pixels, { include = () => true, edge = 0.04, flat = 26, strong = true }: { include?: (offset: number) => boolean; edge?: number; flat?: number; strong?: boolean } = {}): (light: number) => number {
  const histogram = new Float64Array(256);
  let total = 0;
  for (let o = 0; o < data.length; o += 4) {
    if (data[o + 3] < 128 || !include(o)) continue;
    histogram[Math.round(luma(data[o], data[o + 1], data[o + 2]))]++;
    total++;
  }
  const percentile = (p: number) => {
    let seen = 0;
    return Math.max(0, histogram.findIndex((n) => (seen += n) >= total * p));
  };
  const [low, high] = [percentile(edge), percentile(1 - edge)];
  const middle = Math.min(0.95, Math.max(0.05, (percentile(0.5) - low) / (high - low || 1)));
  const gamma = strong ? Math.min(1, Math.log(0.72) / Math.log(middle)) : 1;
  return (light) => (high - low < flat ? 1 : Math.min(1, Math.max(0, (light - low) / (high - low))) ** gamma);
}

/** Troca as cores pelos tons do pacote, esticando o contraste do original para o detalhe não sumir. */
function toTones(logo: Pixels, variant: MonoVariant) {
  const { data } = logo;
  const curve = toneCurve(logo);
  const [dark, light] = TONES[variant];
  for (let o = 0; o < data.length; o += 4) {
    data.fill(dark + (light - dark) * curve(luma(data[o], data[o + 1], data[o + 2])), o, o + 3);
  }
}

/** Matiz (em graus) de cada cor do Gruvbox. O azul e o roxo ocupam uma faixa cada, e a volta fecha no vermelho. */
const HUES = [0, 28, 48, 130, 172, 212, 222, 255, 315, 360];

interface Palette {
  /** Uma cor para cada matiz de `HUES`. */
  accents: Rgb[];
  /** Neutros de um logo sem cor: do tom fraco ao forte. */
  neutral: [Rgb, Rgb];
  /** Neutros de um detalhe dentro de um logo colorido: do preto ao branco. */
  detail: [Rgb, Rgb];
}

/** `accents`: vermelho, laranja, amarelo, verde, água, azul e roxo. */
const palette = (accents: string[], neutral: [string, string], detail: [string, string]): Palette => ({
  accents: [0, 1, 2, 3, 4, 5, 5, 6, 6, 0].map((i) => parseHex(accents[i])),
  neutral: neutral.map(parseHex) as [Rgb, Rgb],
  detail: detail.map(parseHex) as [Rgb, Rgb],
});

const GRUVBOX: Record<GruvboxVariant, Palette> = {
  "gruvbox-dark": palette(["#FB4934", "#FE8019", "#FABD2F", "#B8BB26", "#8EC07C", "#83A598", "#D3869B"], ["#A89984", "#FBF1C7"], ["#1D2021", "#FBF1C7"]),
  "gruvbox-light": palette(["#9D0006", "#AF3A03", "#B57614", "#79740E", "#427B58", "#076678", "#8F3F71"], ["#928374", "#3C3836"], ["#3C3836", "#FBF1C7"]),
};

function hueOf(rgb: Rgb): number {
  const [r, g, b] = rgb;
  const max = Math.max(...rgb);
  const c = chroma(rgb) || 1;
  const sector = max === r ? (g - b) / c : max === g ? 2 + (b - r) / c : 4 + (r - g) / c;
  return (sector * 60 + 360) % 360;
}

/** A cor do Gruvbox para um matiz. Perto de cada cor ela é pura; só no meio do caminho as vizinhas se misturam. */
function accentFor(hue: number, { accents }: Palette): Rgb {
  const next = HUES.findIndex((h) => h > hue);
  const t = (hue - HUES[next - 1]) / (HUES[next] - HUES[next - 1]);
  return mix(accents[next - 1], accents[next], smoothstep(0.35, 0.65, t));
}

/** Quanto de cor há num pixel, de 0 (cinza) a 1. Num tom escuro, pouca diferença entre os canais já é cor. */
const tint = (rgb: Rgb) => smoothstep(30, 80, (chroma(rgb) * 255) / Math.max(80, ...rgb));
const lightness = (rgb: Rgb) => (Math.max(...rgb) + Math.min(...rgb)) / 510;

/** O degradê de um logo de uma cor só, na cor do Gruvbox mais próxima. */
export function gruvboxGradient(color: Rgb, variant: GruvboxVariant): [Rgb, Rgb] {
  const colors = GRUVBOX[variant];
  const base = tint(color) < 0.5 ? colors.neutral[1] : accentFor(hueOf(color), colors);
  return [mix(base, colors.detail[1], 0.14), base];
}

/** O branco de um logo que no bloco claro ficaria solto, sem uma cor em volta. */
const LOOSE_WHITE = parseHex("#BDAE93");

/** Se boa parte do contorno do logo é branca: no bloco claro ela sumiria. */
function hasWhiteEdge({ data, width }: Pixels): boolean {
  let [edge, white] = [0, 0];
  for (let o = 0; o < data.length; o += 4) {
    if (data[o + 3] < 128) continue;
    // Três pixels para dentro, além da borda suavizada.
    if (![-12, 12, -12 * width, 12 * width].some((d) => !((data[o + d + 3] ?? 0) >= 24))) continue;
    edge++;
    const rgb: Rgb = [data[o], data[o + 1], data[o + 2]];
    if (tint(rgb) < 0.5 && luma(...rgb) > 190) white++;
  }
  return white > edge * 0.15;
}

/** Se o logo é quase todo em tons de cinza. */
function isColorless({ data }: Pixels): boolean {
  let [weight, colored] = [0, 0];
  for (let o = 0; o < data.length; o += 4) {
    weight += data[o + 3];
    colored += tint([data[o], data[o + 1], data[o + 2]]) * data[o + 3];
  }
  return colored < weight * 0.05;
}

/** Leva cada cor do logo à do Gruvbox mais próxima, com o claro e escuro do original em volta dela. */
function toGruvbox(logo: Pixels, variant: GruvboxVariant) {
  const { data } = logo;
  const colors = GRUVBOX[variant];
  const at = (o: number): Rgb => [data[o], data[o + 1], data[o + 2]];
  let [weight, colored, light] = [0, 0, 0];
  for (let o = 0; o < data.length; o += 4) {
    if (!data[o + 3]) continue;
    const amount = tint(at(o)) * data[o + 3];
    weight += data[o + 3];
    colored += amount;
    light += lightness(at(o)) * amount;
  }
  const middle = light / (colored || 1);
  // Num logo colorido o branco e o preto são detalhes sobre a cor; num logo sem cor eles são o
  // próprio logo e precisam contrastar com o bloco.
  const detail = colored > weight * 0.5;
  const [black, white] = colors.detail;
  const paper = variant === "gruvbox-light" && detail && hasWhiteEdge(logo) ? LOOSE_WHITE : white;
  const curve = toneCurve(logo, { include: (o) => tint(at(o)) < 0.5, edge: 0.01, flat: 12, strong: false });
  for (let o = 0; o < data.length; o += 4) {
    if (!data[o + 3]) continue;
    const rgb = at(o);
    const y = luma(...rgb);
    const neutral = detail ? mix(black, paper, y / 255) : mix(...colors.neutral, curve(y));
    const amount = tint(rgb);
    if (!amount) {
      data.set(neutral, o);
      continue;
    }
    const shade = lightness(rgb) - middle;
    const accent = mix(accentFor(hueOf(rgb), colors), shade > 0 ? white : black, Math.min(0.35, Math.abs(shade) * 0.8));
    data.set(mix(neutral, accent, amount), o);
  }
}

export interface Logo extends Pixels {
  /** O ícone tinha fundo próprio e ele foi tirado; `false` também quando não deu para tirar. */
  extracted: boolean;
  /** Tem fundo próprio, tirado ou não. */
  plate: boolean;
}

/** O logo de um ícone, já nas cores da variante. */
export function extractLogo(source: Pixels, variant: PackedVariant, keepPlate = false): Logo | null {
  const box = visibleBox(source);
  if (!box) return null;
  const plate = keepPlate ? null : findPlate(source, box);
  const bare = plate && withoutPlate(source, plate);
  const { data, width, height } = source; // `ImageData` não se copia com spread: tamanho e dados são getters.
  const logo = bare ?? { data: new Uint8ClampedArray(data), width, height };
  if (variant === "original") {
    if (!bare) brighten(logo);
  } else if (isMono(variant)) toTones(logo, variant);
  else toGruvbox(logo, variant);
  return { ...logo, extracted: !!bare, plate: !!plate };
}

/** Maior lado do logo, em relação ao bloco: o que veio solto respira menos que um símbolo extraído. */
const LOGO_SCALE = { loose: 0.68, extracted: 0.6 };

const canvasOf = (width: number, height: number) => {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return { canvas, ctx: canvas.getContext("2d", { willReadFrequently: true })! };
};

function drawTile(ctx: CanvasRenderingContext2D, size: number, variant: PackedVariant) {
  const { top, bottom, rim } = TILES[variant];
  const fill = ctx.createLinearGradient(0, 0, 0, size);
  fill.addColorStop(0, top);
  fill.addColorStop(1, bottom);
  ctx.beginPath();
  ctx.roundRect(0, 0, size, size, size * TILE_RADIUS);
  ctx.fillStyle = fill;
  ctx.fill();
  const line = size / 100;
  ctx.beginPath();
  ctx.roundRect(line / 2, line / 2, size - line, size - line, size * TILE_RADIUS - line / 2);
  ctx.strokeStyle = rim;
  ctx.lineWidth = line;
  ctx.stroke();
}

/**
 * O ícone do sistema (`src`, uma data URL) no estilo do pacote. Com `drawn` existe um desenho do
 * pacote para o app: ele ganha quando o ícone tem fundo próprio ou é pequeno demais, e a resposta é `null`.
 * Com `branded` esse desenho traz a cor da marca, e no Gruvbox ganha também de um ícone em tons de cinza.
 * `keepPlate` é para imagens que já são só o logo.
 */
export async function styleIcon(src: string, variant: PackedVariant, { size, drawn = false, branded = false, keepPlate = false }: { size: number; drawn?: boolean; branded?: boolean; keepPlate?: boolean }): Promise<string | null> {
  const image = new Image();
  image.src = src;
  await image.decode();
  const natural = Math.max(image.naturalWidth, image.naturalHeight) || size;
  const vector = src.startsWith("data:image/svg");
  if (drawn && !vector && natural < Math.min(size, 96)) return null;
  const scale = (vector ? size : Math.min(natural, size)) / natural;
  const width = Math.max(1, Math.round((image.naturalWidth || size) * scale));
  const height = Math.max(1, Math.round((image.naturalHeight || size) * scale));
  const work = canvasOf(width, height);
  work.ctx.drawImage(image, 0, 0, width, height);
  const source = work.ctx.getImageData(0, 0, width, height);
  if (branded && isGruvbox(variant) && isColorless(source)) return null;
  const logo = extractLogo(source, variant, keepPlate);
  if (!logo || (drawn && logo.plate)) return null;
  const box = visibleBox(logo);
  if (!box) return null;
  const pixels = work.ctx.createImageData(width, height);
  pixels.data.set(logo.data);
  work.ctx.putImageData(pixels, 0, 0);

  const { canvas, ctx } = canvasOf(size, size);
  drawTile(ctx, size, variant);
  const fit = (size * (logo.extracted ? LOGO_SCALE.extracted : LOGO_SCALE.loose)) / Math.max(box.width, box.height);
  const [w, h] = [box.width * fit, box.height * fit];
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(work.canvas, box.x, box.y, box.width, box.height, (size - w) / 2, (size - h) / 2, w, h);
  return canvas.toDataURL("image/png");
}
