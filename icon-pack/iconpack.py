#!/usr/bin/env python3
"""Convert app icons into the Pier Icon Pack style.

Usage:
    python iconpack.py <input file or folder> --out ./output

Requires: Pillow, CairoSVG (for SVG inputs). See requirements.txt.
"""
from __future__ import annotations

import argparse
import io
import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageStat
import cairosvg

TILE = 512
DEFAULT_SCALE = 0.60
DEFAULT_RADIUS = 112
BORDER = 4
SUPPORTED = {".png", ".svg", ".ico", ".webp"}

VARIANTS = {
    "original/dark": {
        "label": "Original — Dark",
        "tile": "#1C1C1F",
        "border": "#3A3A40",
        "logo": None,
        "mono": False,
    },
    "original/white": {
        "label": "Original — White",
        "tile": "#F5F5F7",
        "border": "#D8D8DE",
        "logo": None,
        "mono": False,
    },
    "mono-dark": {
        "label": "Mono Dark",
        "tile": "#1C1C1F",
        "border": "#3A3A40",
        "logo": "#FFFFFF",
        "mono": True,
    },
    "mono-white": {
        "label": "Mono White",
        "tile": "#F5F5F7",
        "border": "#D8D8DE",
        "logo": "#1C1C1F",
        "mono": True,
    },
}


def hex_rgb(value: str) -> tuple[int, int, int]:
    value = value.lstrip("#")
    if len(value) == 3:
        value = "".join(c * 2 for c in value)
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def luminance(rgb: tuple[int, int, int]) -> float:
    def linear(c: float) -> float:
        c = c / 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    r, g, b = (linear(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast_ratio(a: tuple[int, int, int], b: tuple[int, int, int]) -> float:
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


def load_image(path: Path) -> tuple[Image.Image, bool]:
    """Return (RGBA image, low_resolution_flag)."""
    suffix = path.suffix.lower()
    if suffix == ".svg":
        png = cairosvg.svg2png(url=str(path), output_width=1024)
        im = Image.open(io.BytesIO(png)).convert("RGBA")
        return im, False
    if suffix == ".ico":
        im = Image.open(path)
        sizes = im.info.get("sizes")
        if not sizes and hasattr(im, "ico"):
            sizes = im.ico.sizes()
        if sizes:
            size = max(sizes, key=lambda s: s[0] * s[1])
            im = im.ico.getimage(size)
        im = im.convert("RGBA")
        return im, max(im.size) < 256
    im = Image.open(path).convert("RGBA")
    return im, max(im.size) < 256


def _corner_colors(im: Image.Image) -> list[tuple[int, int, int, int]]:
    w, h = im.size
    return [
        im.getpixel((0, 0)),
        im.getpixel((w - 1, 0)),
        im.getpixel((0, h - 1)),
        im.getpixel((w - 1, h - 1)),
    ]


def remove_solid_background(
    im: Image.Image, forced_bg: str | None = None, keep: bool = False
) -> tuple[Image.Image, str | None, str | None]:
    """Remove a solid background connected to the image edges.

    Returns (image, review_reason, note). Only removes when all four corners share one
    opaque color (or when an explicit per-app background override is provided).
    """
    corners = _corner_colors(im)
    if keep:
        return im, None, None

    bg: tuple[int, int, int] | None = None
    if forced_bg:
        bg = hex_rgb(forced_bg)
    else:
        if all(c[3] == 255 for c in corners) and len({c[:3] for c in corners}) == 1:
            bg = corners[0][:3]
        elif all(c[3] == 255 for c in corners):
            return im, "background removal failed: corners do not share one opaque color", None
        else:
            # Already transparent or non-opaque corners: nothing to remove.
            return im, None, None

    w, h = im.size
    data = bytearray(im.tobytes())
    br, bgc, bb = bg
    tol = 2

    def is_bg(idx: int) -> bool:
        return (
            data[idx + 3] != 0
            and abs(data[idx] - br) <= tol
            and abs(data[idx + 1] - bgc) <= tol
            and abs(data[idx + 2] - bb) <= tol
        )

    stack: list[int] = []
    # Seed every matching pixel on the four edges.
    for x in range(w):
        for y in (0, h - 1):
            idx = (y * w + x) * 4
            if is_bg(idx):
                stack.append(idx)
    for y in range(h):
        for x in (0, w - 1):
            idx = (y * w + x) * 4
            if is_bg(idx):
                stack.append(idx)

    removed = 0
    while stack:
        idx = stack.pop()
        if not is_bg(idx):
            continue
        data[idx + 3] = 0
        removed += 1
        p = idx // 4
        x = p % w
        y = p // w
        if x > 0:
            stack.append(idx - 4)
        if x + 1 < w:
            stack.append(idx + 4)
        if y > 0:
            stack.append(idx - w * 4)
        if y + 1 < h:
            stack.append(idx + w * 4)

    out = Image.frombytes("RGBA", (w, h), bytes(data))
    total = w * h
    if removed >= total * 0.995:
        return out, "background removal failed: image became empty", None
    note = f"removed solid background {('#%02X%02X%02X' % bg)}" if removed else None
    return out, None, note


def trim_transparent(im: Image.Image) -> Image.Image | None:
    alpha = im.getchannel("A")
    bbox = alpha.point(lambda a: 255 if a > 4 else 0).getbbox()
    if bbox is None:
        return None
    return im.crop(bbox)


def make_tile(tile_hex: str, border_hex: str, radius: int) -> Image.Image:
    ss = 4
    size = TILE * ss
    r = max(0, radius * ss)
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    tile = hex_rgb(tile_hex) + (255,)
    border = hex_rgb(border_hex) + (255,)
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=r, fill=tile)
    if BORDER > 0:
        d.rounded_rectangle(
            [0, 0, size - 1, size - 1],
            radius=r,
            outline=border,
            width=BORDER * ss,
        )
    return im.resize((TILE, TILE), Image.Resampling.LANCZOS)


def recolor_with_alpha(im: Image.Image, color_hex: str) -> Image.Image:
    r, g, b = hex_rgb(color_hex)
    alpha = im.getchannel("A")
    solid = Image.new("RGBA", im.size, (r, g, b, 0))
    solid.putalpha(alpha)
    return solid


def mono_logo(im: Image.Image, color_hex: str, method: str = "auto") -> tuple[Image.Image, bool, str | None]:
    """Recolor a logo for mono variants. Returns (image, detail_flag, review_reason)."""
    if method == "alpha":
        return recolor_with_alpha(im, color_hex), False, None

    pixels = im.load()
    w, h = im.size
    visible = []
    lums = []
    opaque = 0
    for y in range(h):
        for x in range(w):
            r, g, b, a = pixels[x, y]
            if a > 16:
                visible.append((x, y, r, g, b, a))
                lums.append(0.2126 * r + 0.7152 * g + 0.0722 * b)
                if a >= 250:
                    opaque += 1

    if not visible:
        return recolor_with_alpha(im, color_hex), False, "lost detail: no visible logo pixels"

    # A solid opaque colored shape with inner color detail (for example a circle with
    # dark waves) would become a flat silhouette with alpha-only recoloring.
    opaque_ratio = opaque / len(visible)
    lum_mean = sum(lums) / len(lums)
    lum_std = math.sqrt(sum((v - lum_mean) ** 2 for v in lums) / len(lums))
    flatten_risk = opaque_ratio > 0.92 and lum_std > 10

    if method == "auto" and not flatten_risk:
        return recolor_with_alpha(im, color_hex), False, None
    if method == "luminance" or flatten_risk:
        if lum_std < 4:
            # No usable luminance detail; keep alpha silhouette and flag it.
            return recolor_with_alpha(im, color_hex), False, "lost detail: logo luminance has no usable detail"
        sorted_l = sorted(lums)
        lo = sorted_l[int(len(sorted_l) * 0.05)]
        hi = sorted_l[min(len(sorted_l) - 1, int(len(sorted_l) * 0.95))]
        if hi - lo < 8:
            return recolor_with_alpha(im, color_hex), False, "lost detail: logo luminance contrast is too low"
        invert = lum_mean < 110
        r, g, b = hex_rgb(color_hex)
        out = Image.new("RGBA", (w, h), (r, g, b, 0))
        opx = out.load()
        for x, y, rr, gg, bb, a in visible:
            l = 0.2126 * rr + 0.7152 * gg + 0.0722 * bb
            n = max(0.0, min(1.0, (l - lo) / (hi - lo)))
            if invert:
                n = 1.0 - n
            # Keep original edge alpha but let luminance cut out inner detail.
            new_a = int(round(a * n))
            opx[x, y] = (r, g, b, new_a)
        out_alpha = out.getchannel("A")
        before = sum(im.getchannel("A").histogram()[17:])
        after = sum(out_alpha.histogram()[17:])
        if before and after / before < 0.15:
            return recolor_with_alpha(im, color_hex), True, "lost detail: luminance mask removed most of the logo"
        return out, True, None

    return recolor_with_alpha(im, color_hex), False, None


def logo_has_original_contrast(im: Image.Image, tile_hex: str) -> tuple[bool, bool]:
    """Return (is_achromatic, low_contrast_vs_tile).

    Chromatic logos always keep their original colors in the dark/white
    variants, even when the contrast against the tile is modest. Only truly
    black/white/grey marks are swapped when they would disappear into the tile.
    """
    px = im.load()
    w, h = im.size
    colors = []
    chroma_total = 0.0
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a > 32:
                colors.append((r, g, b))
                chroma_total += max(r, g, b) - min(r, g, b)
    if not colors:
        return True, True
    avg = tuple(sum(c[i] for c in colors) / len(colors) for i in range(3))
    mean_chroma = chroma_total / len(colors)
    is_achromatic = mean_chroma < 18
    return is_achromatic, contrast_ratio(tuple(int(round(v)) for v in avg), hex_rgb(tile_hex)) < 2.0


def process_icon(
    path: Path,
    out_dir: Path,
    args,
    override: dict,
    name: str,
    used_names: set[str],
) -> tuple[str, list[str], dict]:
    review: list[str] = []
    notes: dict = {}
    try:
        im, low_res = load_image(path)
    except Exception as e:  # noqa: BLE001
        return "", [f"failed to load: {e}"], notes
    if low_res:
        review.append("low resolution (under 256 px)")

    scale = float(override.get("scale", args.scale))
    radius = int(override.get("radius", args.radius))
    keep_bg = bool(override.get("keep_background", args.keep_background))
    forced_bg = override.get("background")
    mono_method = override.get("mono_method", "auto")

    im, bg_review, bg_note = remove_solid_background(im, forced_bg, keep_bg)
    if bg_review:
        review.append(bg_review)
    if bg_note:
        notes["background"] = bg_note

    trimmed = trim_transparent(im)
    if trimmed is None:
        review.append("failed background removal: no visible pixels left")
        return "", review, notes

    # Output name (never overwrite an input file).
    base = name
    if base in used_names:
        i = 2
        while f"{name}-{i}" in used_names:
            i += 1
        base = f"{name}-{i}"
    used_names.add(base)

    tile_size = max(1, round(TILE * scale))
    w, h = trimmed.size
    factor = tile_size / max(w, h)
    new_size = (max(1, round(w * factor)), max(1, round(h * factor)))
    logo = trimmed.resize(new_size, Image.Resampling.LANCZOS)
    x = (TILE - logo.width) // 2
    y = (TILE - logo.height) // 2

    written = {}
    mono_reviewed = False
    for variant, cfg in VARIANTS.items():
        tile = make_tile(cfg["tile"], cfg["border"], radius)
        if cfg["mono"]:
            logo_out, detail_flag, mono_review = mono_logo(logo, cfg["logo"], mono_method)
            if mono_review and not mono_reviewed:
                review.append(mono_review)
                mono_reviewed = True
            notes["mono_detail"] = "luminance" if detail_flag else "alpha"
        else:
            # Keep original colors, but a monochrome logo with poor contrast switches to
            # white (dark tile) or near-black (white tile).
            is_mono, low_contrast = logo_has_original_contrast(logo, cfg["tile"])
            if is_mono and low_contrast:
                fallback = "#FFFFFF" if luminance(hex_rgb(cfg["tile"])) < 0.5 else "#1C1C1F"
                logo_out = recolor_with_alpha(logo, override.get("logo_color", {}).get(variant, fallback) if isinstance(override.get("logo_color"), dict) else override.get("logo_color", fallback))
                notes[f"{variant}_contrast"] = f"monochrome logo switched to {fallback}"
            else:
                logo_out = logo
                color_override = override.get("logo_color")
                if isinstance(color_override, dict) and variant in color_override:
                    logo_out = recolor_with_alpha(logo, color_override[variant])
                elif isinstance(color_override, str):
                    logo_out = recolor_with_alpha(logo, color_override)

        tile.alpha_composite(logo_out, (x, y))
        vdir = out_dir / variant
        vdir.mkdir(parents=True, exist_ok=True)
        dest = vdir / f"{base}.png"
        # Never overwrite the source file itself.
        if dest.resolve() == path.resolve():
            raise RuntimeError("refusing to overwrite input file")
        tile.save(dest)
        written[variant] = dest

    return base, review, notes


def _font(size: int):
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ):
        if Path(candidate).exists():
            try:
                return ImageFont.truetype(candidate, size)
            except Exception:
                pass
    return ImageFont.load_default()


def build_preview(out_dir: Path, names: list[str], variants_order=None) -> Path | None:
    if not names:
        return None
    variants_order = variants_order or list(VARIANTS.keys())
    panel_w = 960
    tile = 56
    gap = 14
    pad_x = 20
    pad_y = 18
    max_cols = 10
    rows_per_variant = math.ceil(len(names) / max_cols)
    dock_h = pad_y * 2 + rows_per_variant * (tile + 26)
    panel_h = max(150, dock_h + 52)
    full = Image.new("RGBA", (panel_w, panel_h * len(variants_order)), (0, 0, 0, 255))
    font = _font(12)
    for vi, variant in enumerate(variants_order):
        cfg = VARIANTS[variant]
        dark = luminance(hex_rgb(cfg["tile"])) < 0.5
        top = vi * panel_h
        # Clean flat wallpaper backdrop.
        if dark:
            bg = (23, 16, 18, 255)
            orb = Image.new("RGBA", (panel_w, panel_h), (0, 0, 0, 0))
            od = ImageDraw.Draw(orb)
            od.ellipse([-120, -180, 340, 220], fill=(90, 43, 47, 110))
            od.ellipse([600, 80, 1120, 520], fill=(58, 32, 40, 110))
            dock_fill = (27, 26, 31, 168)
            dock_border = (255, 255, 255, 42)
            dot = (142, 141, 147, 255)
            label = (180, 180, 188, 255)
        else:
            bg = (238, 236, 231, 255)
            orb = Image.new("RGBA", (panel_w, panel_h), (0, 0, 0, 0))
            od = ImageDraw.Draw(orb)
            od.ellipse([-120, -180, 340, 220], fill=(255, 255, 255, 150))
            od.ellipse([600, 80, 1120, 520], fill=(203, 200, 192, 110))
            dock_fill = (255, 255, 255, 158)
            dock_border = (0, 0, 0, 28)
            dot = (133, 133, 138, 255)
            label = (90, 90, 96, 255)
        panel = Image.new("RGBA", (panel_w, panel_h), bg)
        panel.alpha_composite(orb)
        draw = ImageDraw.Draw(panel)
        draw.text((24, 12), cfg.get("label", variant), font=font, fill=label)

        rows = [names[i : i + max_cols] for i in range(0, len(names), max_cols)]
        dock_w = max(len(r) for r in rows) * tile + (max(len(r) for r in rows) - 1) * gap + pad_x * 2
        dx = (panel_w - dock_w) // 2
        dy = 34
        overlay = Image.new("RGBA", (panel_w, panel_h), (0, 0, 0, 0))
        od = ImageDraw.Draw(overlay)
        od.rounded_rectangle([dx, dy, dx + dock_w, dy + dock_h], radius=30, fill=dock_fill, outline=dock_border, width=2)
        panel.alpha_composite(overlay)
        for ri, row in enumerate(rows):
            row_w = len(row) * tile + (len(row) - 1) * gap
            rx = (panel_w - row_w) // 2
            ty = dy + pad_y + ri * (tile + 26)
            for ci, name in enumerate(row):
                tx = rx + ci * (tile + gap)
                icon = Image.open(out_dir / variant / f"{name}.png").convert("RGBA").resize((tile, tile), Image.Resampling.LANCZOS)
                is_active = (ri == len(rows) - 1 and ci == len(row) - 1)
                panel.alpha_composite(icon, (tx, ty))
                if is_active:
                    hi = Image.new("RGBA", (panel_w, panel_h), (0, 0, 0, 0))
                    hd = ImageDraw.Draw(hi)
                    hd.rounded_rectangle([tx, ty, tx + tile - 1, ty + tile - 1], radius=max(1, round(112 * tile / TILE)), fill=(255, 255, 255, 14) if dark else (0, 0, 0, 8), outline=(255, 255, 255, 36) if dark else (0, 0, 0, 28), width=1)
                    panel.alpha_composite(hi)
                    cx = tx + tile // 2
                    iy = ty + tile + 12
                    hd2 = ImageDraw.Draw(panel)
                    hd2.rounded_rectangle([cx - 9, iy, cx + 9, iy + 4], radius=2, fill=(242, 92, 92, 255))
                else:
                    cx = tx + tile // 2
                    iy = ty + tile + 14
                    d2 = ImageDraw.Draw(panel)
                    d2.ellipse([cx - 3, iy - 3, cx + 3, iy + 3], fill=dot)
        full.paste(panel, (0, top))
    out = out_dir / "preview.png"
    full.save(out)
    return out


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Convert app icons into the Pier Icon Pack style.")
    parser.add_argument("input", help="Input icon file or folder (PNG, SVG, ICO, WebP)")
    parser.add_argument("--out", default="./output", help="Output folder (default: ./output)")
    parser.add_argument("--scale", type=float, default=DEFAULT_SCALE, help="Logo longest side as fraction of tile (default: 0.60)")
    parser.add_argument("--radius", type=int, default=DEFAULT_RADIUS, help="Tile corner radius in px (default: 112)")
    parser.add_argument("--keep-background", action="store_true", help="Do not remove a solid background")
    parser.add_argument("--overrides", help="JSON file with per-app overrides (keyed by file stem)")
    args = parser.parse_args(argv)

    if not (0.05 <= args.scale <= 1.0):
        parser.error("--scale must be between 0.05 and 1.0")
    if not (0 <= args.radius <= 256):
        parser.error("--radius must be between 0 and 256")

    overrides = {}
    if args.overrides:
        overrides = json.loads(Path(args.overrides).read_text())
        if not isinstance(overrides, dict):
            parser.error("--overrides must be a JSON object keyed by app/file stem")

    inp = Path(args.input).expanduser()
    out_dir = Path(args.out).expanduser()
    if not inp.exists():
        print(f"Input not found: {inp}", file=sys.stderr)
        return 2
    out_resolved = out_dir.resolve()
    if inp.is_dir():
        files = sorted(p for p in inp.rglob("*") if p.is_file() and p.suffix.lower() in SUPPORTED)
        files = [p for p in files if out_resolved not in p.resolve().parents and p.resolve() != out_resolved]
    else:
        if inp.suffix.lower() not in SUPPORTED:
            print(f"Unsupported input type: {inp.suffix}", file=sys.stderr)
            return 2
        files = [inp]
    if not files:
        print("No supported input files found.", file=sys.stderr)
        return 1

    out_dir.mkdir(parents=True, exist_ok=True)
    for v in VARIANTS:
        (out_dir / v).mkdir(parents=True, exist_ok=True)

    used_names: set[str] = set()
    review_map: dict[str, list[str]] = {}
    written_names: list[str] = []
    notes_map: dict[str, dict] = {}
    for path in files:
        stem = path.stem
        override = overrides.get(stem, overrides.get(path.name, {})) or {}
        if not isinstance(override, dict):
            print(f"Ignoring invalid override for {stem}", file=sys.stderr)
            override = {}
        try:
            name, review, notes = process_icon(path, out_dir, args, override, stem, used_names)
        except Exception as e:  # noqa: BLE001
            review_map[str(path)] = [f"failed: {e}"]
            print(f"FAILED {path}: {e}", file=sys.stderr)
            continue
        if not name:
            review_map[str(path)] = review
            continue
        written_names.append(name)
        if review:
            review_map[str(path)] = review
        if notes:
            notes_map[name] = notes

    preview = build_preview(out_dir, written_names)
    review_path = out_dir / "review.txt"
    if review_map:
        lines = []
        for f, reasons in review_map.items():
            lines.append(f"{f}: {'; '.join(reasons)}")
        review_path.write_text("\n".join(lines) + "\n")
    elif review_path.exists():
        review_path.unlink()

    print(f"Converted {len(written_names)} icon(s) into {out_dir}")
    for v in VARIANTS:
        print(f"  {v}: {len(written_names)} PNG")
    if preview:
        print(f"  preview: {preview}")
    if review_map:
        print("Needs manual review:")
        for f, reasons in review_map.items():
            print(f"  {f}: {'; '.join(reasons)}")
    else:
        print("Needs manual review: none")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
