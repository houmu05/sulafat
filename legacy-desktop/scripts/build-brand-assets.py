"""Build the Sulafat / 天琴 brand tile from the shared geometry.

Requires Pillow + NumPy (development tools only; the desktop runtime does not
depend on them). Outputs the SVG master plus PNG/ICO raster derivatives.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
PUBLIC = ROOT / "desktop" / "public"
ASSETS = PUBLIC / "assets"
SIZE = 256
SCALE = 4
W = SIZE * SCALE

INK_TOP = (29, 21, 35)
INK_BOTTOM = (8, 9, 15)
GLOW = (255, 128, 153)


def hex_rgb(value):
    value = value.lstrip("#")
    return tuple(int(value[i:i + 2], 16) for i in (0, 2, 4))


def vertical_gradient(mask, top, bottom, top_y, bottom_y):
    yy = np.arange(W, dtype=np.float32)[:, None]
    t = np.clip((yy - top_y * SCALE) / ((bottom_y - top_y) * SCALE), 0, 1)
    out = np.empty((W, W, 3), dtype=np.float32)
    for channel in range(3):
        out[:, :, channel] = top[channel] + (bottom[channel] - top[channel]) * t
    rgba = np.empty((W, W, 4), dtype=np.uint8)
    rgba[:, :, :3] = np.clip(out, 0, 255).astype(np.uint8)
    rgba[:, :, 3] = np.asarray(mask, dtype=np.uint8)
    return Image.fromarray(rgba, "RGBA")


def polygon_mask(points, fill=255):
    mask = Image.new("L", (W, W), 0)
    ImageDraw.Draw(mask).polygon([(int(x * SCALE), int(y * SCALE)) for x, y in points], fill=fill)
    return mask


# Tile: deep ink with a warm bloom behind the two facets.
yy, xx = np.mgrid[0:W, 0:W].astype(np.float32)
t = np.clip((xx + yy) / (2 * (W - 1)), 0, 1)
tile = np.empty((W, W, 3), dtype=np.float32)
for c in range(3):
    tile[:, :, c] = INK_TOP[c] + (INK_BOTTOM[c] - INK_TOP[c]) * t
cx, cy = W * 0.58, W * 0.39
gx = (xx - cx) / (W * 0.48)
gy = (yy - cy) / (W * 0.54)
glow = np.clip(1.0 - np.sqrt(gx * gx + gy * gy), 0, 1) ** 2.0
for c in range(3):
    tile[:, :, c] += (GLOW[c] - tile[:, :, c]) * glow * 0.22
tile_img = Image.fromarray(np.dstack([np.clip(tile, 0, 255).astype(np.uint8), np.full((W, W), 255, dtype=np.uint8)]), "RGBA")

radius = 58 * SCALE
rounded_mask = Image.new("L", (W, W), 0)
ImageDraw.Draw(rounded_mask).rounded_rectangle((0, 0, W - 1, W - 1), radius=radius, fill=255)
canvas = Image.new("RGBA", (W, W), (0, 0, 0, 0))
canvas.paste(tile_img, (0, 0), rounded_mask)

# Keep the existing twin-ribbon/lyre motif, enlarged and warmed with two lacquer tones.
left = [(43, 69), (116, 38), (116, 188), (43, 220)]
right = [(140, 72), (213, 39), (213, 188), (140, 221)]
left_mask = polygon_mask(left)
right_mask = polygon_mask(right)
left_img = vertical_gradient(left_mask, hex_rgb("#ffc0d7"), hex_rgb("#ff4f8a"), 38, 220)
right_img = vertical_gradient(right_mask, hex_rgb("#ffd391"), hex_rgb("#ed5d91"), 39, 221)
canvas.alpha_composite(left_img)
canvas.alpha_composite(right_img)

draw = ImageDraw.Draw(canvas)


def rounded_line(x, y0, y1, width, color):
    draw.line([(int(x * SCALE), int(y0 * SCALE)), (int(x * SCALE), int(y1 * SCALE))], fill=color, width=int(width * SCALE))
    r = width * SCALE / 2
    for yy_end in (y0 * SCALE, y1 * SCALE):
        draw.ellipse((x * SCALE - r, yy_end - r, x * SCALE + r, yy_end + r), fill=color)


# Two quiet cut strings; the left one survives at 16 px, the right at 32 px and above.
rounded_line(78, 94, 183, 6.2, (74, 19, 45, 230))
rounded_line(177, 98, 180, 5.0, (108, 43, 33, 210))

# One pale four-point spark in the gap: Sulafat / gamma Lyrae, not decoration.
sx, sy, outer, inner = 128.0, 55.0, 10.5, 2.4
spark = [(sx, sy - outer), (sx + inner, sy - inner), (sx + outer, sy), (sx + inner, sy + inner),
         (sx, sy + outer), (sx - inner, sy + inner), (sx - outer, sy), (sx - inner, sy - inner)]
draw.polygon([(int(x * SCALE), int(y * SCALE)) for x, y in spark], fill=(255, 236, 187, 245))

# A hairline rim catches the tile edge without turning into a generic outline.
draw.rounded_rectangle((4 * SCALE, 4 * SCALE, W - 4 * SCALE - 1, W - 4 * SCALE - 1), radius=54 * SCALE, outline=(255, 255, 255, 24), width=1 * SCALE)

ASSETS.mkdir(parents=True, exist_ok=True)
master = canvas.resize((SIZE, SIZE), Image.Resampling.LANCZOS)
master.save(ASSETS / "sulafat-256.png", optimize=True)
canvas.resize((512, 512), Image.Resampling.LANCZOS).save(ASSETS / "sulafat-512.png", optimize=True)
for small in (16, 24, 32, 48):
    canvas.resize((small, small), Image.Resampling.LANCZOS).save(ASSETS / ("sulafat-" + str(small) + ".png"), optimize=True)
master.save(PUBLIC / "favicon.ico", format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" role="img" aria-labelledby="title desc">
  <title id="title">Sulafat / 天琴</title>
  <desc id="desc">深墨色圆角底上，两片玫红与暖金的琴翼，中间一颗浅金四芒星。</desc>
  <defs>
    <linearGradient id="ink" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#1d1523"/><stop offset="1" stop-color="#08090f"/>
    </linearGradient>
    <radialGradient id="bloom" cx="58%" cy="39%" r="56%">
      <stop offset="0" stop-color="#ff8099" stop-opacity=".22"/><stop offset="1" stop-color="#ff8099" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="rose" gradientUnits="userSpaceOnUse" x1="0" y1="38" x2="0" y2="220">
      <stop offset="0" stop-color="#ffc0d7"/><stop offset="1" stop-color="#ff4f8a"/>
    </linearGradient>
    <linearGradient id="ember" gradientUnits="userSpaceOnUse" x1="0" y1="39" x2="0" y2="221">
      <stop offset="0" stop-color="#ffd391"/><stop offset="1" stop-color="#ed5d91"/>
    </linearGradient>
  </defs>
  <rect width="256" height="256" rx="58" fill="url(#ink)"/>
  <rect width="256" height="256" rx="58" fill="url(#bloom)"/>
  <path d="M43 69 116 38v150L43 220Z" fill="url(#rose)"/>
  <path d="m140 72 73-33v149l-73 33Z" fill="url(#ember)"/>
  <path d="M78 94v89" fill="none" stroke="#4a132d" stroke-width="6.2" stroke-linecap="round" opacity=".9"/>
  <path d="M177 98v82" fill="none" stroke="#6c2b21" stroke-width="5" stroke-linecap="round" opacity=".82"/>
  <path d="M128 44.5 130.4 52.6 138.5 55 130.4 57.4 128 65.5 125.6 57.4 117.5 55 125.6 52.6Z" fill="#ffecbb"/>
  <rect x="4" y="4" width="248" height="248" rx="54" fill="none" stroke="#fff" stroke-opacity=".094"/>
</svg>
"""
(ASSETS / "sulafat.svg").write_text(svg, encoding="utf-8")
print("Wrote", (ASSETS / "sulafat.svg").relative_to(ROOT))
print("Wrote", (ASSETS / "sulafat-256.png").relative_to(ROOT))
print("Wrote", (PUBLIC / "favicon.ico").relative_to(ROOT))
