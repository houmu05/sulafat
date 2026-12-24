/**
 * Album-driven accent extraction. No network or CSS hack: sample the cover on
 * a canvas, pick the strongest colour family, then derive an accessible solid
 * action colour plus soft ambient tints. When a cover is monochrome or absent,
 * a stable album-derived hue is used so the UI never loses its accent.
 */

export function hashHue(text) {
  let hash = 2166136261;
  for (const char of String(text ?? 'lilt')) {
    hash ^= char.codePointAt(0);
    hash = Math.imul(hash, 16777619);
  }
  return ((hash >>> 0) % 360 + 360) % 360;
}

export function rgbToHsl(r, g, b) {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  let h = 0;
  let s = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case r:
        h = (g - b) / d + (g < b ? 6 : 0);
        break;
      case g:
        h = (b - r) / d + 2;
        break;
      default:
        h = (r - g) / d + 4;
    }
    h *= 60;
  }
  return { h: (h + 360) % 360, s: s * 100, l: l * 100 };
}

export function hslToRgb(h, s, l) {
  h = ((h % 360) + 360) % 360;
  s = Math.max(0, Math.min(100, s)) / 100;
  l = Math.max(0, Math.min(100, l)) / 100;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  let rp = 0;
  let gp = 0;
  let bp = 0;
  if (h < 60) [rp, gp, bp] = [c, x, 0];
  else if (h < 120) [rp, gp, bp] = [x, c, 0];
  else if (h < 180) [rp, gp, bp] = [0, c, x];
  else if (h < 240) [rp, gp, bp] = [0, x, c];
  else if (h < 300) [rp, gp, bp] = [x, 0, c];
  else [rp, gp, bp] = [c, 0, x];
  return [Math.round((rp + m) * 255), Math.round((gp + m) * 255), Math.round((bp + m) * 255)];
}

export function hslToHex(h, s, l) {
  return '#' + hslToRgb(h, s, l).map((v) => v.toString(16).padStart(2, '0')).join('');
}

export function relativeLuminance(rgb) {
  const [r, g, b] = rgb.map((value) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(rgbA, rgbB) {
  const a = relativeLuminance(rgbA);
  const b = relativeLuminance(rgbB);
  const light = Math.max(a, b);
  const dark = Math.min(a, b);
  return (light + 0.05) / (dark + 0.05);
}

function hexToRgb(hex) {
  const clean = String(hex).replace('#', '');
  return [0, 2, 4].map((index) => parseInt(clean.slice(index, index + 2), 16));
}

/** Build the full palette from one hue. Solid action colour meets 4.5:1. */
export function paletteFromHue(hue, saturation = 70, meta = {}) {
  const h = ((Number(hue) || 0) % 360 + 360) % 360;
  const s = Math.max(0, Math.min(100, saturation));
  const actionS = Math.max(58, Math.min(88, s < 30 ? s + 40 : s));
  const white = [255, 255, 255];
  const dark = [13, 8, 14];
  let solidL = null;
  let ink = white;
  // Prefer a white-ink solid; darken only as much as needed.
  for (let l = 54; l >= 38; l -= 2) {
    if (contrastRatio(white, hslToRgb(h, actionS, l)) >= 4.5) {
      solidL = l;
      ink = white;
      break;
    }
  }
  if (solidL === null) {
    // Yellow/green covers: use dark ink on a bright solid instead of making
    // an unrecognisable brown/black button.
    solidL = 56;
    ink = dark;
    while (solidL < 68 && contrastRatio(dark, hslToRgb(h, actionS, solidL)) < 4.5) solidL += 2;
  }
  const actionHoverL = Math.min(70, solidL + 6);
  const accentBrightL = 68;
  const accentBright = hslToHex(h, Math.max(55, Math.min(92, s * 0.95 + 16)), accentBrightL);
  const solid = hslToHex(h, actionS, solidL);
  const solidHover = hslToHex(h, actionS, actionHoverL);
  const accentRgb = hslToRgb(h, actionS, 62);
  const softRgb = accentRgb.join(', ');
  const accentText = hslToHex(h, Math.max(45, Math.min(88, s)), 72);
  return {
    hue: h,
    saturation: s,
    accent: accentText,
    accentBright,
    accentSolid: solid,
    accentSolidHover: solidHover,
    onAccent: solidL >= 50 && ink === dark ? '#170c12' : '#ffffff',
    accentRgb: softRgb,
    soft: `rgba(${softRgb}, 0.14)`,
    softStrong: `rgba(${softRgb}, 0.24)`,
    line: `rgba(${softRgb}, 0.38)`,
    glow: `rgba(${softRgb}, 0.34)`,
    ambientA: `hsla(${h}, ${Math.max(45, actionS)}%, 42%, 0.25)`,
    ambientB: `hsla(${(h + 46) % 360}, ${Math.max(35, actionS - 15)}%, 38%, 0.17)`,
    swatches: [accentText, solid, accentBright, hslToHex((h + 46) % 360, actionS, 58)],
    ...meta,
  };
}

export function fallbackPalette(seed, meta = {}) {
  const hue = hashHue(seed);
  const saturation = 58 + (hashHue(`${seed}:s`) % 22);
  return paletteFromHue(hue, saturation, { ...meta, source: 'fallback' });
}

/**
 * Choose the dominant vivid colour family from RGBA pixel data.
 * Returns null when the image is essentially monochrome/dark.
 */
export function dominantHueFromPixels(pixels, width, height) {
  const bins = Array.from({ length: 24 }, () => ({ score: 0, r: 0, g: 0, b: 0, count: 0 }));
  let coloured = 0;
  let sampled = 0;
  const total = width * height;
  const step = Math.max(1, Math.floor(total / 4096));
  for (let i = 0; i < total; i += step) {
    const offset = i * 4;
    if (pixels[offset + 3] < 160) continue;
    sampled++;
    const r = pixels[offset];
    const g = pixels[offset + 1];
    const b = pixels[offset + 2];
    const { h, s, l } = rgbToHsl(r, g, b);
    if (l < 6 || l > 96) continue;
    const sat = s / 100;
    const light = l / 100;
    // Very dark pixels carry little hue; nearly white pixels are highlights.
    const weight = (0.1 + sat * 1.15) * (1 - Math.abs(light - 0.52) * 1.05) * (light > 0.16 ? 1 : 0.35);
    if (weight <= 0.015) continue;
    const bin = bins[Math.floor(h / 15) % 24];
    bin.score += weight;
    bin.r += r * weight;
    bin.g += g * weight;
    bin.b += b * weight;
    bin.count += 1;
    if (sat > 0.16) coloured += weight;
  }
  if (!sampled || !coloured) return null;
  let best = 0;
  let bestScore = -1;
  for (let i = 0; i < 24; i++) {
    // Neighbour smoothing: a hue sitting on a bin boundary should not split.
    const score = bins[(i + 23) % 24].score * 0.45 + bins[i].score + bins[(i + 1) % 24].score * 0.45;
    if (score > bestScore) {
      bestScore = score;
      best = i;
    }
  }
  const indices = [(best + 23) % 24, best, (best + 1) % 24];
  let sr = 0;
  let sg = 0;
  let sb = 0;
  let weight = 0;
  for (const index of indices) {
    const bin = bins[index];
    sr += bin.r;
    sg += bin.g;
    sb += bin.b;
    weight += bin.score;
  }
  if (!weight) return null;
  const mean = rgbToHsl(sr / weight, sg / weight, sb / weight);
  if (mean.s < 13) return null;
  return mean;
}

/** Load a same-origin cover onto a tiny canvas and extract its palette. */
export async function paletteFromCover(url, seed = 'lilt', ImageImpl = Image) {
  if (!url) return fallbackPalette(seed);
  try {
    const image = new ImageImpl();
    image.decoding = 'async';
    image.src = url;
    if (typeof image.decode === 'function') await image.decode();
    else {
      await new Promise((resolve, reject) => {
        image.onload = resolve;
        image.onerror = reject;
      });
    }
    const canvas = document.createElement('canvas');
    canvas.width = 56;
    canvas.height = 56;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
    const mean = dominantHueFromPixels(pixels, canvas.width, canvas.height);
    if (!mean) return fallbackPalette(seed, { coverUrl: url });
    // Saturate the sampled mean a little so dark indie covers still read as a
    // clear accent instead of a muddy grey.
    return paletteFromHue(mean.h, Math.max(48, Math.min(86, mean.s * 1.25 + 8)), { coverUrl: url, source: 'cover' });
  } catch {
    return fallbackPalette(seed, { coverUrl: url, source: 'fallback' });
  }
}

export function applyPalette(palette, root = document.documentElement) {
  const style = root.style;
  const vars = {
    '--accent': palette.accent,
    '--accent-bright': palette.accentBright,
    '--accent-solid': palette.accentSolid,
    '--accent-solid-hover': palette.accentSolidHover,
    '--on-accent': palette.onAccent,
    '--accent-rgb': palette.accentRgb,
    '--accent-soft': palette.soft,
    '--accent-soft-strong': palette.softStrong,
    '--accent-line': palette.line,
    '--accent-glow': palette.glow,
    '--ambient-a': palette.ambientA,
    '--ambient-b': palette.ambientB,
  };
  for (const [name, value] of Object.entries(vars)) style.setProperty(name, value);
  root.dataset.accentHue = String(Math.round(palette.hue));
}

export { hexToRgb };
