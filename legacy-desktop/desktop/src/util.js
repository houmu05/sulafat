import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const VERSION = '0.2.0';

export function nowIso() {
  return new Date().toISOString();
}

export function sha1(value) {
  return crypto.createHash('sha1').update(String(value)).digest('hex');
}

export function shortId(prefix, value, length = 14) {
  return `${prefix}-${sha1(value).slice(0, length)}`;
}

export function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

export function readJson(file, fallback) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    return fallback;
  }
}

export function writeJson(file, value) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(value, null, 2), 'utf8');
  fs.renameSync(tmp, file);
}

export function writeFileAtomic(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, data);
  fs.renameSync(tmp, file);
}

export function normalizeText(input) {
  return String(input ?? '')
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[\u2018\u2019\u201c\u201d]/g, '')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .replace(/\s+/g, ' ');
}

/** Title without edition noise, used only for matching. */
export function baseTitle(input) {
  return normalizeText(input)
    .replace(/[\(\（\[【][^)\]）】]*[\)\]）】]/g, ' ')
    .replace(/\b(feat|ft|featuring)\.?\s+.+$/i, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export function tokens(input) {
  return normalizeText(input).split(' ').filter(Boolean);
}

export function diceCoefficient(a, b) {
  const left = [...String(a ?? '')];
  const right = [...String(b ?? '')];
  if (!left.length && !right.length) return 0;
  if (!left.length || !right.length) return 0;
  if (left.join('') === right.join('')) return 1;
  if (left.length < 2 || right.length < 2) return 0;
  const grams = new Map();
  for (let i = 0; i < left.length - 1; i++) {
    const gram = left[i] + left[i + 1];
    grams.set(gram, (grams.get(gram) ?? 0) + 1);
  }
  let overlap = 0;
  for (let i = 0; i < right.length - 1; i++) {
    const gram = right[i] + right[i + 1];
    const count = grams.get(gram) ?? 0;
    if (count > 0) {
      overlap++;
      grams.set(gram, count - 1);
    }
  }
  return (2 * overlap) / (left.length - 1 + right.length - 1);
}

export function overlapCoefficient(a, b) {
  const left = new Set(tokens(a));
  const right = new Set(tokens(b));
  if (!left.size || !right.size) return 0;
  let overlap = 0;
  for (const token of left) if (right.has(token)) overlap++;
  return overlap / Math.min(left.size, right.size);
}

export function formatTime(totalSeconds) {
  if (!Number.isFinite(totalSeconds) || totalSeconds < 0) return '0:00';
  const seconds = Math.floor(totalSeconds);
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
}

export function extensionFromMime(mime) {
  const clean = String(mime ?? '').toLowerCase().split(';')[0].trim();
  if (clean.includes('png')) return 'png';
  if (clean.includes('webp')) return 'webp';
  if (clean.includes('gif')) return 'gif';
  return 'jpg';
}

export function normalizeDurationSeconds(value) {
  if (!Number.isFinite(value) || value <= 0) return 0;
  return value;
}

export function listFrom(value) {
  if (Array.isArray(value)) return value;
  if (value == null) return [];
  return [value];
}

export function pickArgs(argv) {
  const positional = [];
  const flags = new Map();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg.startsWith('--')) {
      const eq = arg.indexOf('=');
      if (eq > 0) {
        flags.set(arg.slice(2, eq), arg.slice(eq + 1));
      } else {
        const key = arg.slice(2);
        const next = argv[i + 1];
        if (next !== undefined && !next.startsWith('--')) {
          flags.set(key, next);
          i++;
        } else {
          flags.set(key, true);
        }
      }
    } else {
      positional.push(arg);
    }
  }
  return { positional, flags };
}

export function parseBool(value) {
  if (typeof value === 'boolean') return value;
  const text = String(value ?? '').toLowerCase();
  if (['true', '1', 'yes', 'on'].includes(text)) return true;
  if (['false', '0', 'no', 'off'].includes(text)) return false;
  throw new Error(`Invalid boolean: ${value}`);
}

export function parseJsonArg(value, fallback = null) {
  if (typeof value !== 'string') return fallback;
  try {
    return JSON.parse(value);
  } catch {
    return fallback;
  }
}

export function stripExtension(name) {
  return String(name).replace(/\.[^./\\]+$/, '');
}

export function fallbackFromFilename(file) {
  const stem = stripExtension(path.basename(file)).trim();
  const numbered = stem.replace(/^\d{1,3}[\s._-]+(?=\S)/, '').trim() || stem;
  const parts = numbered.split(/\s+[-–—]\s+/);
  if (parts.length >= 2) {
    return { title: parts[0].trim(), artist: parts.slice(1).join(' - ').trim() };
  }
  return { title: numbered, artist: '' };
}

export function uniqueBy(items, keyFn) {
  const seen = new Set();
  const out = [];
  for (const item of items) {
    const key = keyFn(item);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(item);
  }
  return out;
}

export function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function publicError(error, fallbackCode = 'internal_error') {
  if (error && error.code) return { code: error.code, message: error.message };
  return { code: fallbackCode, message: error?.message ?? String(error) };
}

export class AppError extends Error {
  constructor(code, message, status = 400) {
    super(message);
    this.name = 'AppError';
    this.code = code;
    this.status = status;
  }
}
