import { baseTitle, diceCoefficient, normalizeText, overlapCoefficient } from './util.js';

const UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Lilt/0.2';
const NETEASE_HEADERS = { Referer: 'https://music.163.com/', Origin: 'https://music.163.com' };

export class ProviderError extends Error {
  constructor(code, message) {
    super(message);
    this.name = 'ProviderError';
    this.code = code;
  }
}

function combineSignals(signal, timeoutMs) {
  const timeout = AbortSignal.timeout(timeoutMs);
  if (!signal) return timeout;
  if (typeof AbortSignal.any === 'function') return AbortSignal.any([signal, timeout]);
  return signal;
}

async function getJson(fetchImpl, url, options = {}) {
  const { signal, timeoutMs = 9000, headers = {} } = options;
  let response;
  try {
    response = await fetchImpl(url, {
      headers: { 'User-Agent': UA, Accept: 'application/json', ...headers },
      signal: combineSignals(signal, timeoutMs),
    });
  } catch (error) {
    if (signal?.aborted) throw new ProviderError('aborted', '请求已取消');
    throw new ProviderError('network_error', error?.message ?? '网络请求失败');
  }
  if (!response.ok) throw new ProviderError('provider_http_error', `${new URL(url).hostname} 返回 HTTP ${response.status}`);
  try {
    return await response.json();
  } catch {
    throw new ProviderError('provider_bad_response', `${new URL(url).hostname} 返回的不是有效 JSON`);
  }
}

export function textSimilarity(a, b) {
  const af = normalizeText(a);
  const bf = normalizeText(b);
  if (!af || !bf) return 0;
  if (af === bf) return 1;
  const ab = baseTitle(a);
  const bb = baseTitle(b);
  if (ab && bb && ab === bb) return 1;
  let best = 0;
  for (const [left, right] of [[af, bf], [ab, bb]]) {
    if (!left || !right) continue;
    if (left.includes(right) || right.includes(left)) {
      const ratio = Math.min(left.length, right.length) / Math.max(left.length, right.length);
      best = Math.max(best, ratio >= 0.55 ? 0.94 : 0.82);
    }
    best = Math.max(best, diceCoefficient(left.replace(/\s+/g, ''), right.replace(/\s+/g, '')));
    best = Math.max(best, overlapCoefficient(left, right) * 0.9);
  }
  return Math.min(1, best);
}

export function artistSimilarity(localArtist, candidateArtist) {
  if (!normalizeText(localArtist)) return 0.55; // Unknown local artist: title + length have to carry the match.
  const left = normalizeText(localArtist);
  const right = normalizeText(candidateArtist);
  if (!right) return 0;
  if (left === right || left.includes(right) || right.includes(left)) return 1;
  const lparts = left.split(/\s+(?:feat|ft|and|x)\s+|\s*[,，、/&]\s*/).filter(Boolean);
  const rparts = right.split(/\s+(?:feat|ft|and|x)\s+|\s*[,，、/&]\s*/).filter(Boolean);
  let best = diceCoefficient(left.replace(/\s+/g, ''), right.replace(/\s+/g, ''));
  for (const a of lparts.length ? lparts : [left]) {
    for (const b of rparts.length ? rparts : [right]) {
      if (a === b || a.includes(b) || b.includes(a)) best = Math.max(best, 0.97);
      best = Math.max(best, diceCoefficient(a.replace(/\s+/g, ''), b.replace(/\s+/g, '')));
    }
  }
  return Math.min(1, best);
}

const VERSION_MARKER =
  /(live|remix|dj|串烧|伴奏|纯音乐|钢琴|吉他|翻唱|现场|片尾|片头|配乐|演奏|karaoke|instrumental|cover|acoustic|slowed|reverb|nightcore|sped\s*up|edit|demo|mix|version|版)/i;

function hasVersionMarker(title) {
  return VERSION_MARKER.test(String(title ?? ''));
}

function durationScore(localMs, candidateMs) {
  if (!localMs || !candidateMs) return 0.5;
  const diff = Math.abs(localMs - candidateMs);
  const close = Math.max(3500, localMs * 0.025);
  const acceptable = Math.max(9000, localMs * 0.065);
  if (diff <= 3000) return 1;
  if (diff <= close) return 0.92;
  if (diff <= acceptable) return 0.65;
  return 0;
}

/**
 * Score a candidate music source result against a local track. Both objects
 * use provider-neutral names: title, artist, album, durationMs.
 */
export function scoreCandidate(local, candidate) {
  const title = textSimilarity(local.title, candidate.title);
  if (title < 0.8) return 0;
  const artist = artistSimilarity(local.artist, candidate.artist);
  if (normalizeText(local.artist) && artist < 0.42) return 0;
  const duration = durationScore(local.durationMs, candidate.durationMs);
  if (local.durationMs && candidate.durationMs) {
    const acceptable = Math.max(9000, local.durationMs * 0.065);
    if (Math.abs(local.durationMs - candidate.durationMs) > acceptable) return 0;
  }
  const album = local.album && candidate.album ? textSimilarity(local.album, candidate.album) : 0.5;
  let score = title * 0.58 + artist * 0.27 + duration * 0.11 + album * 0.04;
  // A cover/piano/live version must not silently replace the original.
  if (!hasVersionMarker(local.title) && hasVersionMarker(candidate.title)) score -= 0.24;
  if (!normalizeText(local.artist) && artist < 0.5 && duration < 0.9) score -= 0.18;
  return Math.max(0, Math.min(1, score));
}

export function pickBestMatch(local, candidates, threshold = 0.74) {
  let best = null;
  let bestScore = 0;
  for (const candidate of candidates ?? []) {
    const score = scoreCandidate(local, candidate);
    if (score > bestScore) {
      best = candidate;
      bestScore = score;
    }
  }
  return best && bestScore >= threshold ? { candidate: best, score: bestScore } : null;
}

/** NetEase's public catalogue search, used only for matching and metadata. */
export async function searchNetease(local, options = {}) {
  const { fetchImpl = fetch, signal, limit = 12 } = options;
  const query = [local.title, local.artist].filter(Boolean).join(' ');
  const url = `https://music.163.com/api/search/get/web?s=${encodeURIComponent(query)}&type=1&offset=0&limit=${limit}`;
  const data = await getJson(fetchImpl, url, { signal, headers: NETEASE_HEADERS });
  const songs = data?.result?.songs;
  if (!Array.isArray(songs)) return [];
  return songs
    .filter((song) => song && song.id && song.name && song.status !== -1)
    .map((song) => ({
      source: 'netease',
      sourceId: String(song.id),
      title: song.name,
      artist: (song.artists ?? song.ar ?? []).map((item) => item.name).filter(Boolean).join('、'),
      album: song.album?.name ?? song.al?.name ?? '',
      albumId: song.album?.id ?? song.al?.id ?? null,
      durationMs: Number(song.duration ?? song.dt ?? 0),
      coverUrl: song.album?.picUrl ?? song.al?.picUrl ?? '',
    }));
}

export async function fetchNeteaseDetail(sourceId, options = {}) {
  const { fetchImpl = fetch, signal } = options;
  const url = `https://music.163.com/api/song/detail/?id=${encodeURIComponent(sourceId)}&ids=${encodeURIComponent(`[${sourceId}]`)}`;
  const data = await getJson(fetchImpl, url, { signal, headers: NETEASE_HEADERS });
  const song = data?.songs?.[0];
  if (!song) return null;
  return {
    sourceId: String(song.id ?? sourceId),
    title: song.name ?? '',
    artist: (song.artists ?? song.ar ?? []).map((item) => item.name).filter(Boolean).join('、'),
    album: song.album?.name ?? song.al?.name ?? '',
    durationMs: Number(song.duration ?? song.dt ?? 0),
    coverUrl: song.album?.picUrl ?? song.al?.picUrl ?? '',
  };
}

export async function fetchNeteaseLyrics(sourceId, options = {}) {
  const { fetchImpl = fetch, signal } = options;
  const url = `https://music.163.com/api/song/lyric?id=${encodeURIComponent(sourceId)}&lv=1&kv=1&tv=-1`;
  const data = await getJson(fetchImpl, url, { signal, headers: NETEASE_HEADERS });
  if (data?.nolyric || data?.uncollected) return null;
  const lrc = typeof data?.lrc?.lyric === 'string' ? data.lrc.lyric : '';
  if (!lrc.trim()) return null;
  const translation = typeof data?.tlyric?.lyric === 'string' ? data.tlyric.lyric : '';
  return { lrc, translation, provider: 'netease' };
}

/** LRCLIB is a lyrics fallback and never supplies cover art. */
export async function searchLrclib(local, options = {}) {
  const { fetchImpl = fetch, signal } = options;
  const params = new URLSearchParams();
  params.set('track_name', local.title ?? '');
  if (local.artist) params.set('artist_name', local.artist);
  if (local.album) params.set('album_name', local.album);
  const url = `https://lrclib.net/api/search?${params.toString()}`;
  const data = await getJson(fetchImpl, url, { signal, headers: { 'Lrclib-Client': 'Lilt/0.2' } });
  if (!Array.isArray(data)) return null;
  const candidates = data
    .map((item) => ({
      source: 'lrclib',
      sourceId: String(item.id ?? ''),
      title: item.trackName ?? item.name ?? '',
      artist: item.artistName ?? '',
      album: item.albumName ?? '',
      durationMs: Number(item.duration ?? 0) * 1000,
      syncedLyrics: item.syncedLyrics ?? '',
      plainLyrics: item.plainLyrics ?? '',
    }))
    .filter((item) => item.syncedLyrics || item.plainLyrics);
  const match = pickBestMatch(local, candidates, 0.72);
  return match ? { ...match.candidate, score: match.score } : null;
}

function upgradeArtwork(url) {
  if (!url) return '';
  return String(url).replace(/\/\d+x\d+bb\./, '/600x600bb.');
}

export function mapItunesResult(result) {
  if (!result || !result.previewUrl || !result.artworkUrl100) return null;
  const year = result.releaseDate ? Number(String(result.releaseDate).slice(0, 4)) : null;
  return {
    source: 'itunes',
    sourceId: String(result.trackId ?? ''),
    title: result.trackName ?? '',
    artist: result.artistName ?? '',
    album: result.collectionName ?? '',
    albumArtist: result.artistName ?? '',
    durationMs: Number(result.trackTimeMillis ?? 0),
    genre: result.primaryGenreName ?? '',
    year: Number.isFinite(year) ? year : null,
    coverUrl: upgradeArtwork(result.artworkUrl100),
    previewUrl: result.previewUrl,
    trackViewUrl: result.trackViewUrl ?? '',
    preview: true,
  };
}

/**
 * Apple's public search preview is the preview build's online playlist
 * source. It supplies a playable 30-second preview, cover and metadata.
 */
export async function searchItunes(term, options = {}) {
  const { fetchImpl = fetch, signal, limit = 12, country = 'US' } = options;
  const params = new URLSearchParams({ term, entity: 'song', limit: String(limit), country });
  const url = `https://itunes.apple.com/search?${params.toString()}`;
  const data = await getJson(fetchImpl, url, { signal, timeoutMs: 9000 });
  return (data?.results ?? []).map(mapItunesResult).filter(Boolean);
}

export async function downloadRemote(url, options = {}) {
  const { fetchImpl = fetch, signal, headers = {}, timeoutMs = 14000, maxBytes = 12 * 1024 * 1024 } = options;
  let response;
  try {
    response = await fetchImpl(url, {
      headers: { 'User-Agent': UA, ...headers },
      signal: combineSignals(signal, timeoutMs),
      redirect: 'follow',
    });
  } catch (error) {
    if (signal?.aborted) throw new ProviderError('aborted', '请求已取消');
    throw new ProviderError('network_error', error?.message ?? '下载失败');
  }
  if (!response.ok) throw new ProviderError('download_failed', `下载封面失败：HTTP ${response.status}`);
  const length = Number(response.headers.get('content-length') ?? 0);
  if (length > maxBytes) throw new ProviderError('download_too_large', '远程封面过大');
  const buffer = Buffer.from(await response.arrayBuffer());
  if (buffer.length > maxBytes) throw new ProviderError('download_too_large', '远程封面过大');
  return { buffer, contentType: response.headers.get('content-type') ?? '' };
}

export async function enrichFromProviders(track, options = {}) {
  const { fetchImpl = fetch, signal, needCover = true, needLyrics = true } = options;
  const local = {
    title: track.title,
    artist: track.artist,
    album: track.album,
    durationMs: track.durationMs,
  };
  const result = {
    provider: null,
    sourceId: '',
    matchedTitle: '',
    matchedArtist: '',
    matchedAlbum: '',
    coverUrl: '',
    lrc: '',
    translation: '',
    lyricsProvider: '',
    score: 0,
  };

  let candidates = [];
  try {
    candidates = await searchNetease(local, { fetchImpl, signal });
  } catch (error) {
    if (error?.code === 'aborted') throw error;
    candidates = [];
  }
  let match = pickBestMatch(local, candidates);
  let detail = null;
  if (match) {
    result.provider = 'netease';
    result.sourceId = match.candidate.sourceId;
    result.matchedTitle = match.candidate.title;
    result.matchedArtist = match.candidate.artist;
    result.matchedAlbum = match.candidate.album;
    result.score = Number(match.score.toFixed(3));
    if (needCover) {
      if (match.candidate.coverUrl) result.coverUrl = match.candidate.coverUrl;
      else {
        try {
          detail = await fetchNeteaseDetail(match.candidate.sourceId, { fetchImpl, signal });
          result.coverUrl = detail?.coverUrl ?? '';
        } catch (error) {
          if (error?.code === 'aborted') throw error;
        }
      }
    }
    if (needLyrics) {
      try {
        const lyrics = await fetchNeteaseLyrics(match.candidate.sourceId, { fetchImpl, signal });
        if (lyrics) {
          result.lrc = lyrics.lrc;
          result.translation = lyrics.translation;
          result.lyricsProvider = 'netease';
        }
      } catch (error) {
        if (error?.code === 'aborted') throw error;
      }
    }
  }

  if (needCover && !result.coverUrl) {
    try {
      const previews = await searchItunes([local.title, local.artist].filter(Boolean).join(' '), {
        fetchImpl,
        signal,
        limit: 8,
      });
      const coverMatch = pickBestMatch(local, previews);
      if (coverMatch?.candidate.coverUrl) {
        result.coverUrl = coverMatch.candidate.coverUrl;
        result.coverProvider = 'itunes';
      }
    } catch (error) {
      if (error?.code === 'aborted') throw error;
    }
  }

  if (needLyrics && !result.lrc) {
    try {
      const lyricMatch = await searchLrclib(local, { fetchImpl, signal });
      if (lyricMatch) {
        result.lrc = lyricMatch.syncedLyrics || lyricMatch.plainLyrics;
        result.lyricsProvider = 'lrclib';
      }
    } catch (error) {
      if (error?.code === 'aborted') throw error;
    }
  }

  const matched = Boolean(result.provider || result.coverUrl || result.lrc || result.lyricsProvider);
  return { matched, ...result };
}
