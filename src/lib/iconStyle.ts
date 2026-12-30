/**
 * Desenha o ícone de um app no estilo dos pacotes do Pier: o logo dele, sem o fundo próprio, num
 * bloco escuro (Original), preto (Black) ou branco (White). O cálculo é sobre pixels RGBA puros;
 * só `styleIcon` precisa de canvas.
 */
export type PackedVariant = "original" | "mono-dark" | "mono-white";

export const TILE_RADIUS = 0.23;

export const TILES: Record<PackedVariant, { top: string; bottom: string; rim: string }> = {
  original: { top: "#36363A", bottom: "#151517", rim: "rgba(255,255,255,0.16)" },
  "mono-dark": { top: "#111112", bottom: "#000000", rim: "rgba(255,255,255,0.14)" },
  "mono-white": { top: "#FFFFFF", bottom: "#E9E9ED", rim: "rgba(0,0,0,0.10)" },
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

/** Troca as cores pelos tons do pacote, esticando o contraste do original para o detalhe não sumir. */
function toTones({ data }: Pixels, variant: "mono-dark" | "mono-white") {
  const histogram = new Float64Array(256);
  let total = 0;
  for (let o = 0; o < data.length; o += 4) {
    if (data[o + 3] < 128) continue;
    histogram[Math.round(luma(data[o], data[o + 1], data[o + 2]))]++;
    total++;
  }
  const percentile = (p: number) => {
    let seen = 0;
    return Math.max(0, histogram.findIndex((n) => (seen += n) >= total * p));
  };
  const [low, high] = [percentile(0.04), percentile(0.96)];
  const flat = high - low < 26;
  // A maior parte do logo fica perto do tom forte do pacote; só o detalhe vai para o tom fraco.
  const middle = Math.min(0.95, Math.max(0.05, (percentile(0.5) - low) / (high - low || 1)));
  const gamma = Math.min(1, Math.log(0.72) / Math.log(middle));
  const [dark, light] = TONES[variant];
  for (let o = 0; o < data.length; o += 4) {
    const t = flat ? 1 : Math.min(1, Math.max(0, (luma(data[o], data[o + 1], data[o + 2]) - low) / (high - low)));
    data.fill(dark + (light - dark) * t ** gamma, o, o + 3);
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
  } else toTones(logo, variant);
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
 * `keepPlate` é para imagens que já são só o logo.
 */
export async function styleIcon(src: string, variant: PackedVariant, { size, drawn = false, keepPlate = false }: { size: number; drawn?: boolean; keepPlate?: boolean }): Promise<string | null> {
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
  const logo = extractLogo(work.ctx.getImageData(0, 0, width, height), variant, keepPlate);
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
