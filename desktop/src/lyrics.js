import { normalizeText } from './util.js';

function timeToMs(minutes, seconds, fraction) {
  const frac = fraction ? Number(`0.${fraction.padEnd(3, '0').slice(0, 3)}`) : 0;
  return Math.round((Number(minutes) * 60 + Number(seconds) + frac) * 1000);
}

const TIME_TAG = /\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;

function cleanText(text) {
  return String(text ?? '')
    .replace(/<[^>]+>/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/**
 * Parse an LRC document into timed lines. A plain text document is accepted
 * too and returned as `synced: false`; timestamps are never invented.
 */
export function parseLrc(raw, translationRaw = '') {
  const text = String(raw ?? '').replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
  const timed = [];
  let offsetMs = 0;
  for (const line of text.split('\n')) {
    const offsetMatch = line.match(/^\s*\[offset:([+-]?\d+)\]\s*$/i);
    if (offsetMatch) {
      offsetMs = Number(offsetMatch[1]);
      continue;
    }
    TIME_TAG.lastIndex = 0;
    const stamps = [];
    let match;
    while ((match = TIME_TAG.exec(line)) !== null) {
      stamps.push({ index: match.index, end: TIME_TAG.lastIndex, ms: timeToMs(match[1], match[2], match[3]) });
    }
    if (!stamps.length) continue;
    // A timed line may begin with several tags ([00:12.00][01:20.00]chorus).
    // Only accept tags that form a contiguous prefix, so a bracket inside the
    // lyric itself is never read as timing information.
    const prefix = [];
    let cursor = 0;
    for (const stamp of stamps) {
      if (stamp.index !== cursor) break;
      prefix.push(stamp);
      cursor = stamp.end;
    }
    if (!prefix.length) continue;
    const value = cleanText(line.slice(cursor));
    for (const stamp of prefix) timed.push({ timeMs: stamp.ms, text: value });
  }

  if (!timed.length) {
    const plain = text
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line && !/^\[[a-zA-Z#]+:[^\]]*\]$/.test(line));
    return { synced: false, lines: plain.map((line) => ({ timeMs: null, text: cleanText(line) })) };
  }

  const translated = new Map();
  if (translationRaw) {
    const tr = parseLrc(translationRaw);
    if (tr.synced) for (const line of tr.lines) translated.set(line.timeMs, line.text);
  }

  const sorted = timed
    .map((line) => ({ ...line, timeMs: Math.max(0, line.timeMs + offsetMs) }))
    .sort((a, b) => a.timeMs - b.timeMs);
  const lines = [];
  for (const line of sorted) {
    if (!line.text) continue;
    const translation = translated.get(line.timeMs - offsetMs) ?? translated.get(line.timeMs) ?? '';
    const last = lines[lines.length - 1];
    if (last && last.timeMs === line.timeMs) {
      // Some Chinese lyrics split one sentence into two timestamps at the
      // same instant; joining keeps the sentence intact.
      last.text = `${last.text}${line.text}`;
      if (translation) last.translation = translation;
      continue;
    }
    const entry = { timeMs: line.timeMs, text: line.text };
    // Translation files often share the timestamp, but if offset was applied
    // above only the raw key exists; look at neighbours for a near match.
    if (translation) entry.translation = translation;
    lines.push(entry);
  }
  if (!lines.length) return { synced: false, lines: [] };
  return { synced: true, lines };
}

/** Find the active timed line for a playback position. */
export function activeLineIndex(lines, positionMs) {
  if (!Array.isArray(lines) || !lines.length) return -1;
  let low = 0;
  let high = lines.length - 1;
  let found = -1;
  while (low <= high) {
    const mid = (low + high) >> 1;
    if (lines[mid].timeMs <= positionMs) {
      found = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }
  return found;
}

/** Metadata search fields for a track. */
export function searchFields(track) {
  return normalizeText(
    [track.title, track.artist, track.album, track.albumArtist, track.genre, track.year, track.format]
      .filter(Boolean)
      .join(' '),
  );
}
