import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { parseFile } from 'music-metadata';
import { extensionFromMime, fallbackFromFilename, nowIso, shortId } from './util.js';
import { parseLrc } from './lyrics.js';

export const AUDIO_EXTENSIONS = new Set(['flac', 'mp3', 'm4a', 'aac', 'ogg', 'oga', 'opus', 'wav']);
const COVER_NAMES = new Set(['cover.jpg', 'cover.jpeg', 'cover.png', 'cover.webp', 'folder.jpg', 'folder.png', 'front.jpg', 'front.png']);
const SKIP_DIRS = new Set(['node_modules', '$recycle.bin', 'system volume information', 'target', '.git']);

/** Collect supported audio files without following directory symlinks. */
export async function collectAudioFiles(root, options = {}) {
  const out = [];
  const base = path.resolve(root);
  async function walk(dir) {
    let entries;
    try {
      entries = await fsp.readdir(dir, { withFileTypes: true });
    } catch {
      return;
    }
    entries.sort((a, b) => a.name.localeCompare(b.name, 'zh-Hans-CN'));
    for (const entry of entries) {
      if (options.signal?.aborted) return;
      if (entry.isSymbolicLink()) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (SKIP_DIRS.has(entry.name.toLowerCase())) continue;
        await walk(full);
      } else if (entry.isFile()) {
        const ext = path.extname(entry.name).slice(1).toLowerCase();
        if (AUDIO_EXTENSIONS.has(ext)) out.push(full);
      }
    }
  }
  await walk(base);
  return out;
}

function lrcFromEmbedded(tags) {
  if (!Array.isArray(tags)) return '';
  for (const tag of tags) {
    if (!tag) continue;
    const text = typeof tag === 'string' ? tag : tag.text;
    if (typeof text === 'string' && /\[\d{1,3}:\d{1,2}/.test(text)) return text;
    if (typeof tag === 'object' && Array.isArray(tag.syncText) && tag.syncText.length) {
      const timed = tag.syncText.filter((item) => Number.isFinite(item.timestamp));
      if (timed.length) {
        return timed
          .map((item) => {
            const ms = item.timestamp;
            const m = Math.floor(ms / 60000);
            const s = Math.floor((ms % 60000) / 1000);
            const cs = Math.floor((ms % 1000) / 10);
            return `[${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}]${item.text ?? ''}`;
          })
          .join('\n');
      }
    }
    if (typeof text === 'string' && text.trim()) return text;
  }
  return '';
}

function localCoverCandidate(kind, file, mime = '') {
  return { file, mime, kind };
}

async function saveLyrics(dataDir, id, suffix, parsed, source) {
  const relative = `lyrics/${id}.${suffix}.json`;
  const file = path.join(dataDir, relative);
  await fsp.mkdir(path.dirname(file), { recursive: true });
  await fsp.writeFile(
    file,
    JSON.stringify({ synced: parsed.synced, lines: parsed.lines, source, savedAt: nowIso() }),
    'utf8',
  );
  return {
    summary: { available: parsed.lines.length > 0, synced: parsed.synced, source, lineCount: parsed.lines.length },
    relative,
  };
}

async function readLocalMedia(filePath, trackId, siblings, dataDir, common) {
  const baseKey = path.basename(filePath, path.extname(filePath)).toLowerCase();
  let localCover = null;
  let localLyrics = { available: false, synced: false, source: 'none', lineCount: 0 };
  let localLyricsFile = '';
  const coversDir = path.join(dataDir, 'covers');
  await fsp.mkdir(coversDir, { recursive: true });

  const picture = Array.isArray(common.picture) ? common.picture[0] : null;
  if (picture?.data?.length) {
    const ext = extensionFromMime(picture.format);
    const relative = `covers/${trackId}-embedded.${ext}`;
    try {
      await fsp.writeFile(path.join(dataDir, relative), picture.data);
      localCover = localCoverCandidate('embedded', relative, picture.format ?? '');
    } catch {
      localCover = null;
    }
  }

  if (!localCover) {
    let coverName = null;
    for (const ext of ['.jpg', '.jpeg', '.png', '.webp']) {
      if (siblings.has(baseKey + ext)) {
        coverName = siblings.get(baseKey + ext);
        break;
      }
    }
    if (!coverName) {
      for (const name of COVER_NAMES) {
        if (siblings.has(name)) {
          coverName = siblings.get(name);
          break;
        }
      }
    }
    if (coverName) {
      try {
        const data = await fsp.readFile(path.join(path.dirname(filePath), coverName));
        const ext = path.extname(coverName).toLowerCase() || '.jpg';
        const relative = `covers/${trackId}-sidecar${ext}`;
        await fsp.writeFile(path.join(dataDir, relative), data);
        localCover = localCoverCandidate('sidecar', relative);
      } catch {
        localCover = null;
      }
    }
  }

  // A same-basename .lrc wins; otherwise use lyrics embedded in the file.
  let raw = '';
  let lyricsSource = '';
  if (siblings.has(`${baseKey}.lrc`)) {
    try {
      raw = await fsp.readFile(path.join(path.dirname(filePath), siblings.get(`${baseKey}.lrc`)), 'utf8');
      lyricsSource = 'sidecar';
    } catch {
      raw = '';
    }
  }
  if (!raw) {
    raw = lrcFromEmbedded(common.lyrics);
    if (raw) lyricsSource = 'embedded';
  }
  if (raw) {
    const parsed = parseLrc(raw);
    if (parsed.lines.length) {
      const saved = await saveLyrics(dataDir, trackId, 'local', parsed, lyricsSource);
      localLyrics = saved.summary;
      localLyricsFile = saved.relative;
    }
  }
  return { localCover, localLyrics, localLyricsFile };
}

async function inspectAudio(fileInfo, dataDir, siblings) {
  const { file, size, mtimeMs } = fileInfo;
  const ext = path.extname(file).slice(1).toLowerCase();
  const id = shortId('local', file.toLowerCase());
  const fallback = fallbackFromFilename(file);
  let metadata = null;
  try {
    metadata = await parseFile(file, { duration: true, skipCovers: false });
  } catch (error) {
    metadata = null;
  }
  const common = metadata?.common ?? {};
  const formatInfo = metadata?.format ?? {};
  const title = String(common.title ?? '').trim() || fallback.title || '未知曲目';
  const artist =
    String(common.artist ?? '').trim() ||
    (Array.isArray(common.artists) ? common.artists.filter(Boolean).join('、') : '') ||
    fallback.artist ||
    '未知艺术家';
  const album = String(common.album ?? '').trim() || '未知专辑';
  const durationSeconds = Number(common.duration ?? formatInfo.duration ?? 0);
  const rawContainer = String(formatInfo.container ?? formatInfo.codec ?? ext).toUpperCase();
  const displayFormat =
    ['WAVE', 'WAV'].includes(rawContainer) ? 'WAV' : ['MPEG', 'MP3'].includes(rawContainer) ? 'MP3' : rawContainer || ext.toUpperCase();
  const track = {
    id,
    source: 'local',
    title,
    artist,
    album,
    albumArtist: String(common.albumartist ?? '').trim() || artist,
    year: Number.isFinite(Number(common.year)) && Number(common.year) > 0 ? Number(common.year) : null,
    trackNo: common.track?.no ?? null,
    diskNo: common.disk?.no ?? null,
    genre: Array.isArray(common.genre) ? common.genre.join(' / ') : String(common.genre ?? ''),
    durationMs: Number.isFinite(durationSeconds) ? Math.round(durationSeconds * 1000) : 0,
    format: displayFormat,
    codec: formatInfo.codec ?? '',
    bitrateKbps: formatInfo.bitrate ? Math.round(formatInfo.bitrate / 1000) : null,
    sampleRate: formatInfo.sampleRate ?? null,
    bitsPerSample: formatInfo.bitsPerSample ?? null,
    lossless: Boolean(formatInfo.lossless),
    path: file,
    filename: path.basename(file),
    size,
    mtimeMs,
    addedAt: nowIso(),
    indexedAt: nowIso(),
    metadataError: metadata ? '' : '无法读取内嵌标签，已用文件名作为曲目信息',
    localCover: null,
    localLyrics: { available: false, synced: false, source: 'none', lineCount: 0 },
    localLyricsFile: '',
    matchedCover: null,
    matchedLyrics: { available: false, synced: false, source: 'none', lineCount: 0 },
    matchedLyricsFile: '',
    enrichment: { state: 'idle', provider: '', sourceId: '', matchedTitle: '', matchedArtist: '', score: 0, updatedAt: '' },
  };
  const local = await readLocalMedia(file, id, siblings, dataDir, common);
  track.localCover = local.localCover;
  track.localLyrics = local.localLyrics;
  track.localLyricsFile = local.localLyricsFile;
  return track;
}

/**
 * Scan a folder and build local track records. Unchanged files (size + mtime)
 * are reused from `oldTracks`, so a second scan does not re-read tags.
 */
export async function scanFolder(options) {
  const { root, dataDir, oldTracks = [], onProgress, signal } = options;
  const files = await collectAudioFiles(root, { signal });
  const oldByPath = new Map(oldTracks.filter((track) => track?.source === 'local').map((track) => [track.path, track]));
  const results = new Array(files.length);
  const dirCache = new Map();
  const siblingsFor = async (dir) => {
    const key = dir.toLowerCase();
    if (!dirCache.has(key)) {
      const promise = fsp
        .readdir(dir, { withFileTypes: true })
        .then((entries) => {
          const map = new Map();
          for (const entry of entries) if (entry.isFile()) map.set(entry.name.toLowerCase(), entry.name);
          return map;
        })
        .catch(() => new Map());
      dirCache.set(key, promise);
    }
    return dirCache.get(key);
  };
  let next = 0;
  let done = 0;
  let reused = 0;
  async function worker() {
    while (true) {
      if (signal?.aborted) return;
      const index = next++;
      if (index >= files.length) return;
      const file = files[index];
      let stat;
      try {
        stat = await fsp.stat(file);
      } catch {
        done++;
        onProgress?.({ done, total: files.length });
        continue;
      }
      const old = oldByPath.get(file);
      let track;
      if (old && old.size === stat.size && old.mtimeMs === stat.mtimeMs) {
        track = { ...old, indexedAt: nowIso() };
        reused++;
      } else {
        const siblings = await siblingsFor(path.dirname(file));
        try {
          track = await inspectAudio({ file, size: stat.size, mtimeMs: stat.mtimeMs }, dataDir, siblings);
        } catch (error) {
          const fallback = fallbackFromFilename(file);
          track = {
            id: shortId('local', file.toLowerCase()),
            source: 'local',
            title: fallback.title || path.basename(file),
            artist: fallback.artist || '未知艺术家',
            album: '未知专辑',
            albumArtist: fallback.artist || '',
            durationMs: 0,
            format: path.extname(file).slice(1).toUpperCase(),
            path: file,
            filename: path.basename(file),
            size: stat.size,
            mtimeMs: stat.mtimeMs,
            addedAt: nowIso(),
            indexedAt: nowIso(),
            metadataError: error?.message ?? '读取失败',
            localCover: null,
            localLyrics: { available: false, synced: false, source: 'none', lineCount: 0 },
            localLyricsFile: '',
            matchedCover: null,
            matchedLyrics: { available: false, synced: false, source: 'none', lineCount: 0 },
            matchedLyricsFile: '',
            enrichment: { state: 'idle', provider: '', sourceId: '', matchedTitle: '', matchedArtist: '', score: 0, updatedAt: '' },
          };
        }
      }
      results[index] = track;
      done++;
      onProgress?.({ done, total: files.length, title: track.title });
    }
  }
  const workers = Math.max(1, Math.min(4, files.length));
  await Promise.all(Array.from({ length: workers }, () => worker()));
  return {
    tracks: results.filter(Boolean),
    total: files.length,
    done,
    reused,
  };
}

export async function readLyricsDocument(dataDir, relative, localOnly) {
  if (!relative) return { synced: false, lines: [], source: 'none' };
  try {
    return JSON.parse(await fsp.readFile(path.join(dataDir, relative), 'utf8'));
  } catch {
    return { synced: false, lines: [], source: localOnly ? 'none' : 'missing' };
  }
}
