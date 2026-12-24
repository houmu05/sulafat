import { EventEmitter } from 'node:events';
import fs from 'node:fs';
import fsp from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import {
  AppError,
  clamp,
  extensionFromMime,
  formatTime,
  normalizeText,
  nowIso,
  readJson,
  sha1,
  shortId,
  sleep,
  uniqueBy,
  writeJson,
} from './util.js';
import { parseLrc, searchFields } from './lyrics.js';
import {
  downloadRemote,
  enrichFromProviders,
  searchItunes,
} from './providers.js';
import { scanFolder } from './scanner.js';
import {
  ONLINE_CACHE_TTL_MS,
  ONLINE_PLAYLIST_DEFS,
  ONLINE_SOURCE,
  ONLINE_TRACKS_PER_PLAYLIST,
} from './online.js';

const APP_ID = 'lilt';
const DEFAULT_VOLUME = 72;
const MAX_SEARCH_LOCAL = 50;
const MAX_SEARCH_ONLINE = 16;
const SEARCH_HISTORY_LIMIT = 8;
const RECENT_LIMIT = 40;
const SCAN_REFRESH_MS = 150;
const ENRICH_REFRESH_MS = 250;

const DYNAMIC_COLLECTIONS = [
  {
    id: 'daily',
    name: '每日推荐',
    subtitle: '今天也要好好听歌',
    description: '每天按日期从本地曲库重新洗一遍牌，明天又是新的顺序。',
  },
  {
    id: 'roam',
    name: '私人漫游',
    subtitle: '从喜欢的歌出发',
    description: '红心、最近播放，再加一点来自本地曲库的意外。',
  },
  {
    id: 'heart',
    name: '心动模式',
    subtitle: '相近的口味，再多一点',
    description: '围绕红心歌曲的歌手与曲风，从你的本地曲库里续上。',
  },
  {
    id: 'repeat',
    name: '反复聆听',
    subtitle: '回到你最爱的歌',
    description: '按本机播放次数排序，把最常被按下的播放键找出来。',
  },
  {
    id: 'night',
    name: '深夜电台',
    subtitle: '在夜晚与音乐相伴',
    description: '有歌词、时长足够的本地歌曲，适合把灯调暗以后听。',
  },
];

function defaultSettings(libraryDir, luaDefault) {
  return {
    version: 1,
    libraryDir,
    luaEnabled: luaDefault,
    volume: DEFAULT_VOLUME,
    mode: 'loop',
    favorites: [],
    playlists: [],
    recentIds: [],
    playCounts: {},
    lastPlayedAt: {},
    lastPlayback: null,
    searchHistory: [],
    searchQuery: '',
    autoScan: true,
    appearance: { lyricsSize: 'standard' },
  };
}

function sanitizeSettings(raw, fallback) {
  const settings = { ...fallback, ...(raw && typeof raw === 'object' ? raw : {}) };
  settings.favorites = Array.isArray(settings.favorites) ? settings.favorites.filter((id) => typeof id === 'string') : [];
  settings.playlists = Array.isArray(settings.playlists)
    ? settings.playlists.filter((item) => item && typeof item.id === 'string' && typeof item.name === 'string')
    : [];
  for (const playlist of settings.playlists) playlist.trackIds = Array.isArray(playlist.trackIds) ? playlist.trackIds : [];
  settings.recentIds = Array.isArray(settings.recentIds) ? settings.recentIds.filter((id) => typeof id === 'string') : [];
  settings.playCounts = settings.playCounts && typeof settings.playCounts === 'object' ? settings.playCounts : {};
  settings.lastPlayedAt = settings.lastPlayedAt && typeof settings.lastPlayedAt === 'object' ? settings.lastPlayedAt : {};
  settings.searchHistory = Array.isArray(settings.searchHistory) ? settings.searchHistory.filter((item) => typeof item === 'string') : [];
  settings.volume = clamp(Number(settings.volume) || DEFAULT_VOLUME, 0, 100);
  settings.mode = ['loop', 'one', 'shuffle'].includes(settings.mode) ? settings.mode : 'loop';
  const lyricsSize = ['standard', 'large', 'xlarge'].includes(settings.appearance?.lyricsSize)
    ? settings.appearance.lyricsSize
    : 'standard';
  settings.appearance = { lyricsSize, accentFollowsAlbum: true };
  return settings;
}

function stateForError(error) {
  if (error instanceof AppError) return error;
  return new AppError('internal_error', error?.message ?? String(error), 500);
}

function ensureInside(base, relative) {
  const resolved = path.resolve(base, relative);
  const root = path.resolve(base) + path.sep;
  if (resolved !== path.resolve(base) && !resolved.startsWith(root)) return null;
  return resolved;
}

function mulberry32(seed) {
  let value = seed >>> 0;
  return () => {
    value += 0x6d2b79f5;
    let t = value;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function seededShuffle(items, seed) {
  const out = [...items];
  const random = mulberry32(seed);
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

function dateSeed(text) {
  return Number.parseInt(sha1(text).slice(0, 8), 16) >>> 0;
}

export class LiltEngine extends EventEmitter {
  constructor(options = {}) {
    super();
    this.dataDir = path.resolve(options.dataDir);
    fs.mkdirSync(this.dataDir, { recursive: true });
    this.settingsFile = path.join(this.dataDir, 'settings.json');
    this.libraryFile = path.join(this.dataDir, 'library.json');
    this.onlineFile = path.join(this.dataDir, 'online.json');
    this.fetchImpl = options.fetchImpl ?? fetch;
    this.isUiConnected = options.isUiConnected ?? (() => false);
    this.collator = new Intl.Collator('zh-Hans-CN', { numeric: true, sensitivity: 'base' });

    const envFolder = options.libraryDirOverride || process.env.LILT_LIBRARY_DIR || '';
    const defaultFolder =
      options.libraryDirOverride ||
      process.env.LILT_LIBRARY_DIR ||
      path.join(os.homedir(), 'Music');
    const rawSettings = readJson(this.settingsFile, null);
    const luaDefault = process.env.LILT_LUA_DEFAULT !== '0';
    const fallback = defaultSettings(defaultFolder, luaDefault);
    this.settings = sanitizeSettings(rawSettings, fallback);
    // An explicit env folder wins for this process only. The normal default
    // leaves whatever the user chose in Settings in place.
    if (envFolder) this.settings.libraryDir = envFolder;
    else if (!this.settings.libraryDir) this.settings.libraryDir = defaultFolder;
    this.saveSettings();

    const library = readJson(this.libraryFile, []);
    this.localTracks = new Map(
      (Array.isArray(library) ? library : [])
        .filter((track) => track?.source === 'local' && track.id)
        .map((track) => [track.id, track]),
    );

    const online = readJson(this.onlineFile, { fetchedAt: 0, playlists: [], tracks: [] });
    this.onlineFetchedAt = Number(online?.fetchedAt) || 0;
    this.onlinePlaylists = Array.isArray(online?.playlists) ? online.playlists : [];
    this.onlineTracks = new Map(
      (Array.isArray(online?.tracks) ? online.tracks : [])
        .filter((track) => track?.id)
        .map((track) => [track.id, track]),
    );
    // Older cache entries stored the full Apple track length, but the public
    // preview stream is roughly 30 seconds. Keep the full length for display
    // metadata and make progress/seek use the playable preview duration.
    for (const track of this.onlineTracks.values()) {
      if (track.preview && track.durationMs > 60000 && !track.fullDurationMs) {
        track.fullDurationMs = track.durationMs;
        track.durationMs = 30000;
      }
    }
    this.onlineError = '';
    this.onlineLoading = false;
    this.onlineRefreshPromise = null;
    this.coverJobs = new Map();

    this.networkAbort = new AbortController();
    this.networkEpoch = 0;
    this.revision = 0;
    this.started = false;
    this.disposed = false;
    this.scanState = { scanning: false, done: 0, total: 0, startedAt: '', error: '' };
    this.scanPromise = Promise.resolve();
    this.enrichmentState = { running: false, done: 0, total: 0, currentTitle: '', errors: 0 };
    this.enrichmentQueue = [];
    this.enrichmentPromise = null;
    this.enrichmentAttempted = new Set();
    this.lastEnrichmentRefresh = 0;

    this.searchState = {
      query: this.settings.searchQuery || '',
      loading: false,
      local: [],
      online: [],
      albums: [],
      artists: [],
      onlineAlbums: [],
      onlineArtists: [],
      sources: [],
      localCount: 0,
      albumCount: 0,
      artistCount: 0,
      onlineError: '',
      updatedAt: '',
    };
    this.searchEpoch = 0;

    this.playNonce = 1;
    this.seekNonce = 0;
    this.currentId = null;
    this.queueIds = [];
    this.queueAt = -1;
    this.desiredPlaying = false;
    this.mode = this.settings.mode;
    this.positionSec = 0;
    this.actual = { trackId: null, playing: false };
    this.playbackError = '';
    this.historyRecordedNonce = -1;
    this.lastPlaybackPersist = 0;

    this.ui = {
      view: 'home',
      collectionId: null,
      albumId: null,
      artistId: null,
      section: '',
      controls: [],
      controlsAt: 0,
      connectedAt: 0,
      lastSeenAt: 0,
      queueOpen: false,
    };

    this.restorePlayback();
  }

  // ---------------------------------------------------------------------------
  // Persistence
  // ---------------------------------------------------------------------------

  saveSettings() {
    try {
      writeJson(this.settingsFile, this.settings);
    } catch (error) {
      this.emit('log', `settings save failed: ${error.message}`);
    }
  }

  saveLibrary() {
    try {
      writeJson(this.libraryFile, [...this.localTracks.values()]);
    } catch (error) {
      this.emit('log', `library save failed: ${error.message}`);
    }
  }

  saveOnlineCache() {
    try {
      writeJson(this.onlineFile, {
        fetchedAt: this.onlineFetchedAt,
        playlists: this.onlinePlaylists,
        tracks: [...this.onlineTracks.values()],
      });
    } catch (error) {
      this.emit('log', `online cache save failed: ${error.message}`);
    }
  }

  persistPlayback(force = false) {
    const now = Date.now();
    if (!force && now - this.lastPlaybackPersist < 3500) return;
    this.lastPlaybackPersist = now;
    this.settings.lastPlayback = this.currentId
      ? {
          trackId: this.currentId,
          queue: [...this.queueIds],
          queueAt: this.queueAt,
          mode: this.mode,
          positionSec: Math.max(0, this.positionSec),
        }
      : null;
    this.saveSettings();
  }

  restorePlayback() {
    const saved = this.settings.lastPlayback;
    if (!saved || typeof saved.trackId !== 'string') return;
    const allowedQueue = (Array.isArray(saved.queue) ? saved.queue : []).filter((id) => this.lookupTrack(id));
    if (!allowedQueue.length || !allowedQueue.includes(saved.trackId)) return;
    this.queueIds = allowedQueue;
    this.queueAt = Math.max(0, allowedQueue.indexOf(saved.trackId));
    this.currentId = saved.trackId;
    this.mode = ['loop', 'one', 'shuffle'].includes(saved.mode) ? saved.mode : this.mode;
    const duration = this.lookupTrack(this.currentId)?.durationMs ?? 0;
    this.positionSec = clamp(Number(saved.positionSec) || 0, 0, Math.max(0, duration / 1000));
    this.desiredPlaying = false;
  }

  bump() {
    this.revision++;
  }

  emitRefresh(scopes = ['all']) {
    this.bump();
    this.emit('refresh', scopes);
  }

  // ---------------------------------------------------------------------------
  // Public track projection and lookup
  // ---------------------------------------------------------------------------

  lookupTrack(id) {
    if (!id) return null;
    const local = this.localTracks.get(id);
    if (local) return local;
    if (this.settings.luaEnabled) return this.onlineTracks.get(id) ?? null;
    return null;
  }

  fileExists(relative) {
    if (!relative) return false;
    const resolved = ensureInside(this.dataDir, relative);
    return Boolean(resolved && fs.existsSync(resolved));
  }

  localCoverFor(track) {
    if (track.source === 'online') {
      return this.settings.luaEnabled && this.fileExists(track.coverRel)
        ? { file: track.coverRel, kind: 'online' }
        : null;
    }
    if (this.fileExists(track.localCover?.file)) return { ...track.localCover, kind: track.localCover.kind || 'embedded' };
    if (this.settings.luaEnabled && this.fileExists(track.matchedCover?.file)) {
      return { ...track.matchedCover, kind: 'matched' };
    }
    return null;
  }

  pickLyrics(track) {
    if (!track || track.source === 'online') return { ...(track?.lyrics ?? { available: false, synced: false, source: 'none', lineCount: 0 }) };
    const local = track.localLyrics ?? { available: false, synced: false, source: 'none', lineCount: 0 };
    const matched = track.matchedLyrics ?? { available: false, synced: false, source: 'none', lineCount: 0 };
    if (!this.settings.luaEnabled) return local;
    if (matched.available) {
      if (!local.available) return matched;
      if (!local.synced && matched.synced) return matched;
      return local;
    }
    return local;
  }

  coverUrl(track) {
    return `/api/tracks/${encodeURIComponent(track.id)}/cover?v=${track.coverVersion || 1}`;
  }

  publicTrack(track) {
    if (!track) return null;
    if (track.source === 'online') {
      if (!this.settings.luaEnabled) return null;
      const cover = this.localCoverFor(track);
      return {
        id: track.id,
        source: 'online',
        provider: 'lua',
        providerLabel: track.providerLabel || ONLINE_SOURCE.provider,
        title: track.title,
        artist: track.artist,
        album: track.album,
        albumArtist: track.albumArtist,
        year: track.year ?? null,
        genre: track.genre ?? '',
        durationMs: track.durationMs || 0,
        duration: formatTime((track.durationMs || 0) / 1000),
        fullDurationMs: track.fullDurationMs ?? track.durationMs ?? 0,
        format: '试听',
        file: '',
        filename: track.title,
        cover: cover ? this.coverUrl(track) : null,
        coverKind: cover?.kind ?? 'none',
        lyrics: { available: false, synced: false, source: 'none', lineCount: 0 },
        favorite: this.settings.favorites.includes(track.id),
        favoriteRank: this.settings.favorites.indexOf(track.id),
        playCount: this.settings.playCounts[track.id] || 0,
        lastPlayedAt: this.settings.lastPlayedAt[track.id] || null,
        enrichment: null,
        preview: true,
        trackViewUrl: track.trackViewUrl || '',
        addedAt: track.addedAt || '',
      };
    }
    const cover = this.localCoverFor(track);
    const lyrics = this.pickLyrics(track);
    const lua = this.settings.luaEnabled;
    return {
      id: track.id,
      source: 'local',
      provider: 'local',
      title: track.title,
      artist: track.artist,
      album: track.album,
      albumArtist: track.albumArtist || track.artist,
      year: track.year ?? null,
      trackNo: track.trackNo ?? null,
      genre: track.genre ?? '',
      durationMs: track.durationMs || 0,
      duration: formatTime((track.durationMs || 0) / 1000),
      format: track.format || path.extname(track.path || '').slice(1).toUpperCase(),
      bitrateKbps: track.bitrateKbps ?? null,
      sampleRate: track.sampleRate ?? null,
      bitsPerSample: track.bitsPerSample ?? null,
      lossless: Boolean(track.lossless),
      file: track.path,
      filename: track.filename,
      size: track.size,
      addedAt: track.addedAt,
      indexedAt: track.indexedAt,
      metadataError: track.metadataError || '',
      cover: cover ? this.coverUrl(track) : null,
      coverKind: cover?.kind ?? 'none',
      coverLocal: this.fileExists(track.localCover?.file),
      lyrics: { ...lyrics },
      favorite: this.settings.favorites.includes(track.id),
      favoriteRank: this.settings.favorites.indexOf(track.id),
      playCount: this.settings.playCounts[track.id] || 0,
      lastPlayedAt: this.settings.lastPlayedAt[track.id] || null,
      enrichment: lua
        ? {
            state: track.enrichment?.state || 'idle',
            provider: track.enrichment?.provider || '',
            sourceId: track.enrichment?.sourceId || '',
            matchedTitle: track.enrichment?.matchedTitle || '',
            matchedArtist: track.enrichment?.matchedArtist || '',
            score: track.enrichment?.score || 0,
            updatedAt: track.enrichment?.updatedAt || '',
            error: track.enrichment?.error || '',
          }
        : { state: 'off', provider: '', sourceId: '', matchedTitle: '', matchedArtist: '', score: 0, updatedAt: '' },
      preview: false,
    };
  }

  getLocalSorted() {
    return [...this.localTracks.values()].sort((a, b) => {
      return (
        this.collator.compare(a.title, b.title) ||
        this.collator.compare(a.artist, b.artist) ||
        a.id.localeCompare(b.id)
      );
    });
  }

  getLocalPublic() {
    return this.getLocalSorted().map((track) => this.publicTrack(track));
  }

  getOnlinePlaylistTracks() {
    if (!this.settings.luaEnabled) return [];
    const ids = [];
    for (const playlist of this.onlinePlaylists) {
      for (const id of playlist.trackIds ?? []) {
        if (this.onlineTracks.has(id)) ids.push(id);
      }
    }
    return uniqueBy(ids, (id) => id).map((id) => this.publicTrack(this.onlineTracks.get(id))).filter(Boolean);
  }

  getFavoritePublic() {
    return this.settings.favorites
      .map((id) => this.publicTrack(this.lookupTrack(id)))
      .filter(Boolean);
  }

  getHistoryPublic() {
    return this.settings.recentIds
      .map((id) => this.publicTrack(this.lookupTrack(id)))
      .filter(Boolean);
  }

  getLibraryTracks(scope = 'all', options = {}) {
    const filter = String(scope ?? 'all').toLowerCase();
    if (filter === 'local') return this.getLocalPublic();
    if (filter === 'online') return this.getOnlinePlaylistTracks();
    if (filter === 'favorites') return this.getFavoritePublic();
    if (filter === 'history') return this.getHistoryPublic();
    return [...this.getLocalPublic(), ...this.getOnlinePlaylistTracks()];
  }

  // ---------------------------------------------------------------------------
  // Home, albums and collections
  // ---------------------------------------------------------------------------

  albumKey(track) {
    return `album-${sha1(`${normalizeText(track.album)}|${normalizeText(track.albumArtist || track.artist)}`).slice(0, 12)}`;
  }

  groupAlbums() {
    const groups = new Map();
    for (const track of this.getLocalSorted()) {
      const key = this.albumKey(track);
      if (!groups.has(key)) {
        groups.set(key, {
          id: key,
          name: track.album || '未知专辑',
          artist: track.albumArtist || track.artist || '未知艺术家',
          year: track.year ?? null,
          tracks: [],
        });
      }
      const group = groups.get(key);
      group.tracks.push(track);
      if (!group.year && track.year) group.year = track.year;
    }
    return [...groups.values()].map((group) => {
      const sorted = [...group.tracks].sort((a, b) => (a.trackNo ?? 9999) - (b.trackNo ?? 9999) || this.collator.compare(a.title, b.title));
      const coverTrack = sorted.find((track) => this.localCoverFor(track)) ?? null;
      return {
        ...group,
        tracks: sorted,
        coverTrack,
        latestAddedAt: sorted.reduce((latest, item) => (item.addedAt > latest ? item.addedAt : latest), ''),
        durationMs: sorted.reduce((total, item) => total + (item.durationMs || 0), 0),
      };
    });
  }

  splitArtistNames(artist) {
    const names = String(artist ?? '')
      .split(/\s*(?:,|，|、|\/|&|\bfeat\.?\b|\bft\.?\b|\bwith\b)\s*/i)
      .map((name) => name.trim())
      .filter(Boolean);
    return [...new Set(names.length ? names : ['未知艺术家'])];
  }

  publicAlbum(group) {
    const coverTrack = group.coverTrack;
    const cover = coverTrack ? this.localCoverFor(coverTrack) : null;
    const formats = [...new Set(group.tracks.map((track) => track.format).filter(Boolean))];
    return {
      id: group.id,
      kind: 'album',
      source: 'local',
      name: group.name,
      artist: group.artist,
      year: group.year ?? null,
      trackCount: group.tracks.length,
      count: group.tracks.length,
      durationMs: group.durationMs,
      durationLabel: formatTime(group.durationMs / 1000),
      cover: cover && coverTrack ? this.coverUrl(coverTrack) : null,
      coverKind: cover?.kind ?? 'none',
      formats,
      addedAt: group.latestAddedAt,
      description: `${group.artist}${group.year ? ` · ${group.year}` : ''} · ${group.tracks.length} 首歌曲`,
    };
  }

  groupArtists() {
    const groups = new Map();
    for (const track of this.getLocalSorted()) {
      for (const name of this.splitArtistNames(track.artist)) {
        const key = normalizeText(name);
        if (!key) continue;
        if (!groups.has(key)) {
          groups.set(key, {
            id: shortId('artist', key, 12),
            name,
            normalized: key,
            tracks: [],
            albumIds: new Set(),
            playCount: 0,
            latestAddedAt: '',
          });
        }
        const group = groups.get(key);
        if (!group.tracks.some((item) => item.id === track.id)) {
          group.tracks.push(track);
          group.albumIds.add(this.albumKey(track));
          group.playCount += this.settings.playCounts[track.id] || 0;
          if ((track.addedAt || '') > group.latestAddedAt) group.latestAddedAt = track.addedAt || '';
        }
      }
    }
    return [...groups.values()].map((group) => {
      const coverTrack = [...group.tracks].sort((a, b) => Number(Boolean(this.localCoverFor(b))) - Number(Boolean(this.localCoverFor(a))) || this.collator.compare(a.title, b.title))[0] ?? null;
      return { ...group, coverTrack, albumCount: group.albumIds.size };
    });
  }

  publicArtist(group) {
    const cover = group.coverTrack ? this.localCoverFor(group.coverTrack) : null;
    return {
      id: group.id,
      kind: 'artist',
      source: 'local',
      name: group.name,
      trackCount: group.tracks.length,
      albumCount: group.albumCount,
      playCount: group.playCount,
      cover: cover && group.coverTrack ? this.coverUrl(group.coverTrack) : null,
      coverKind: cover?.kind ?? 'none',
      addedAt: group.latestAddedAt,
      description: `${group.tracks.length} 首歌曲 · ${group.albumCount} 张专辑`,
    };
  }

  getAlbums() {
    return this.groupAlbums()
      .map((group) => this.publicAlbum(group))
      .sort((a, b) => this.collator.compare(a.name, b.name) || this.collator.compare(a.artist, b.artist));
  }

  getAlbum(id) {
    const group = this.groupAlbums().find((item) => item.id === id);
    if (!group) return null;
    const album = this.publicAlbum(group);
    return {
      ...album,
      tracks: group.tracks.map((track) => this.publicTrack(track)).filter(Boolean),
      trackIds: group.tracks.map((track) => track.id),
    };
  }

  getArtists() {
    return this.groupArtists()
      .map((group) => this.publicArtist(group))
      .sort((a, b) => this.collator.compare(a.name, b.name));
  }

  getArtist(id) {
    const group = this.groupArtists().find((item) => item.id === id);
    if (!group) return null;
    const artist = this.publicArtist(group);
    const albums = this.groupAlbums()
      .filter((album) => group.albumIds.has(album.id))
      .map((album) => this.publicAlbum(album));
    const tracks = [...group.tracks]
      .sort(
        (a, b) =>
          (this.settings.playCounts[b.id] || 0) - (this.settings.playCounts[a.id] || 0) ||
          this.collator.compare(a.title, b.title),
      )
      .map((track) => this.publicTrack(track))
      .filter(Boolean);
    return { ...artist, albums, tracks, trackIds: tracks.map((track) => track.id) };
  }

  resolveDynamicCollection(id) {
    const local = this.getLocalSorted();
    if (!local.length) return [];
    const byId = new Map(local.map((track) => [track.id, track]));
    const favorites = this.settings.favorites.map((trackId) => byId.get(trackId)).filter(Boolean);
    const recent = this.settings.recentIds.map((trackId) => byId.get(trackId)).filter(Boolean);
    const rest = local.filter((track) => !favorites.includes(track) && !recent.includes(track));
    const coverFirst = (a, b) => Number(Boolean(this.localCoverFor(b))) - Number(Boolean(this.localCoverFor(a)));
    if (id === 'daily') {
      const today = new Date().toISOString().slice(0, 10);
      return seededShuffle(local, dateSeed(`daily:${today}`)).slice(0, 24);
    }
    if (id === 'roam') {
      return uniqueBy(
        [...favorites, ...recent, ...seededShuffle(rest, dateSeed(`roam:${new Date().toISOString().slice(0, 10)}`))],
        (track) => track.id,
      ).slice(0, 24);
    }
    if (id === 'heart') {
      const seeds = favorites.length ? favorites : recent.length ? recent : local;
      const seedArtists = new Set(seeds.slice(0, 5).map((track) => normalizeText(track.artist)));
      const seedGenres = new Set(seeds.slice(0, 5).map((track) => normalizeText(track.genre)).filter(Boolean));
      const scored = local
        .map((track) => {
          let score = 0;
          if (seedArtists.has(normalizeText(track.artist))) score += 3;
          if (seedGenres.has(normalizeText(track.genre))) score += 2;
          if (this.settings.favorites.includes(track.id)) score += 4;
          score += Math.min(2, (this.settings.playCounts[track.id] || 0) * 0.5);
          return { track, score };
        })
        .sort((a, b) => b.score - a.score || coverFirst(a.track, b.track) || this.collator.compare(a.track.title, b.track.title));
      return scored.slice(0, 20).map((item) => item.track);
    }
    if (id === 'repeat') {
      return [...local]
        .sort(
          (a, b) =>
            (this.settings.playCounts[b.id] || 0) - (this.settings.playCounts[a.id] || 0) ||
            coverFirst(a, b) ||
            this.collator.compare(a.title, b.title),
        )
        .slice(0, 20);
    }
    if (id === 'night') {
      const calm = local.filter((track) => this.pickLyrics(track).available && track.durationMs >= 150000);
      const pool = calm.length >= 6 ? calm : local;
      return seededShuffle(pool, dateSeed('night')).slice(0, 20);
    }
    return [];
  }

  collectionSummary(collection) {
    const coverTracks = (collection.tracks ?? []).slice(0, 4).map((track) => this.publicTrack(track)).filter(Boolean).filter((track) => track.cover);
    return {
      id: collection.id,
      kind: collection.kind,
      name: collection.name,
      subtitle: collection.subtitle || '',
      description: collection.description || '',
      source: collection.kind === 'online' ? 'Lua 音源' : collection.kind === 'user' ? '我的歌单' : '本地曲库',
      count: collection.tracks.length,
      durationMs: collection.tracks.reduce((total, track) => total + (track.durationMs || 0), 0),
      coverTracks,
      cover: coverTracks[0]?.cover ?? null,
      cleanCover: coverTracks[0] ?? null,
    };
  }

  collectionInternal(id) {
    if (!id) return null;
    const dynamic = DYNAMIC_COLLECTIONS.find((item) => item.id === id);
    if (dynamic) {
      const tracks = this.resolveDynamicCollection(id);
      return { ...dynamic, kind: 'local', tracks };
    }
    if (id.startsWith('album-')) {
      const group = this.groupAlbums().find((item) => item.id === id);
      if (!group) return null;
      return {
        id,
        kind: 'album',
        name: group.name,
        subtitle: group.artist,
        description: `${group.artist}${group.year ? ` · ${group.year}` : ''} · ${group.tracks.length} 首`,
        tracks: group.tracks,
      };
    }
    if (id.startsWith('user-')) {
      const playlist = this.settings.playlists.find((item) => item.id === id);
      if (!playlist) return null;
      return {
        id,
        kind: 'user',
        name: playlist.name,
        subtitle: `${playlist.trackIds.length} 首 · 由你创建`,
        description: playlist.description || '你的私人歌单。',
        tracks: playlist.trackIds.map((trackId) => this.lookupTrack(trackId)).filter(Boolean),
      };
    }
    if (this.settings.luaEnabled && id.startsWith('lua-')) {
      const playlist = this.onlinePlaylists.find((item) => item.id === id);
      if (!playlist) return null;
      return {
        id,
        kind: 'online',
        name: playlist.name,
        subtitle: playlist.subtitle || `${ONLINE_SOURCE.provider} · 试听歌单`,
        description: playlist.description || ONLINE_SOURCE.disclaimer,
        tracks: (playlist.trackIds ?? []).map((trackId) => this.onlineTracks.get(trackId)).filter(Boolean),
      };
    }
    return null;
  }

  resolveCollection(id) {
    const internal = this.collectionInternal(id);
    if (!internal) return null;
    const summary = this.collectionSummary(internal);
    return { ...summary, tracks: internal.tracks.map((track) => this.publicTrack(track)).filter(Boolean) };
  }

  publicOnlinePlaylist(playlist) {
    const tracks = (playlist.trackIds ?? []).map((id) => this.onlineTracks.get(id)).filter(Boolean);
    return this.collectionSummary({ ...playlist, kind: 'online', tracks });
  }

  getHome() {
    const albums = this.groupAlbums();
    const playingLocal = this.currentId ? this.lookupTrack(this.currentId) : null;
    const playingAlbumKey = playingLocal?.source === 'local' ? this.albumKey(playingLocal) : null;
    const albumGroupsWithCover = albums
      .filter((group) => group.coverTrack && group.name !== '未知专辑')
      .sort((a, b) => {
        const aPlaying = a.id === playingAlbumKey ? 1 : 0;
        const bPlaying = b.id === playingAlbumKey ? 1 : 0;
        return bPlaying - aPlaying || this.collator.compare(a.name, b.name);
      });
    let features = albumGroupsWithCover.slice(0, 5).map((group) => {
      const coverTrack = group.coverTrack;
      return {
        id: group.id,
        kind: 'album',
        collectionId: group.id,
        eyebrow: '本地专辑 · 为你精选',
        title: group.name,
        artist: group.artist,
        subtitle: group.artist,
        description: `${group.year ? `${group.year} · ` : ''}${group.tracks.length} 首歌曲`,
        cover: this.coverUrl(coverTrack),
        track: this.publicTrack(coverTrack),
        trackCount: group.tracks.length,
      };
    });
    if (!features.length) {
      features = this.getLocalPublic()
        .filter((track) => track.cover)
        .slice(0, 5)
        .map((track) => ({
          id: track.id,
          kind: 'track',
          collectionId: this.albumKey(this.localTracks.get(track.id)),
          eyebrow: '来自你的本地曲库',
          title: track.title,
          artist: track.artist,
          subtitle: track.artist,
          description: track.album,
          cover: track.cover,
          track,
          trackCount: 1,
        }));
    }
    const collections = DYNAMIC_COLLECTIONS.map((definition) => {
      const internal = {
        ...definition,
        kind: 'local',
        tracks: this.resolveDynamicCollection(definition.id),
      };
      return this.collectionSummary(internal);
    });
    const onlinePlaylists = this.settings.luaEnabled ? this.onlinePlaylists.map((item) => this.publicOnlinePlaylist(item)) : [];
    const userPlaylists = this.settings.playlists.map((item) => {
      const tracks = item.trackIds.map((id) => this.lookupTrack(id)).filter(Boolean);
      return this.collectionSummary({ ...item, kind: 'user', description: item.description || '你的私人歌单。', tracks });
    });
    const recent = this.getHistoryPublic().slice(0, 6);
    const local = this.getLocalPublic();
    const totalMs = [...this.localTracks.values()].reduce((total, track) => total + (track.durationMs || 0), 0);
    const artists = new Map();
    for (const track of this.localTracks.values()) {
      const key = normalizeText(track.artist);
      if (!key || key === 'unknown') continue;
      artists.set(track.artist, (artists.get(track.artist) || 0) + 1);
    }
    const suggestions = [...artists.entries()]
      .sort((a, b) => b[1] - a[1] || this.collator.compare(a[0], b[0]))
      .slice(0, 6)
      .map(([name]) => name);
    const releaseAlbums = albums
      .filter((group) => group.coverTrack)
      .sort((a, b) => (b.latestAddedAt || '').localeCompare(a.latestAddedAt || '') || this.collator.compare(a.name, b.name))
      .slice(0, 12)
      .map((group) => ({
        id: group.id,
        name: group.name,
        artist: group.artist,
        year: group.year,
        cover: this.coverUrl(group.coverTrack),
        count: group.tracks.length,
      }));
    return {
      features,
      collections,
      onlinePlaylists,
      userPlaylists,
      recent,
      releaseAlbums,
      suggestions,
      searchHistory: [...this.settings.searchHistory],
      stats: {
        localCount: local.length,
        onlineCount: this.getOnlinePlaylistTracks().length,
        onlinePlaylistCount: onlinePlaylists.length,
        albumCount: albums.length,
        totalMs,
        localHours: Math.round((totalMs / 3600000) * 10) / 10,
      },
      lua: {
        enabled: this.settings.luaEnabled,
        loading: this.onlineLoading,
        error: this.onlineError,
        fetchedAt: this.onlineFetchedAt,
        source: ONLINE_SOURCE,
        enrichment: { ...this.enrichmentState },
        refreshPending: this.isOnlineRefreshPending(),
      },
      scanning: { ...this.scanState },
    };
  }

  refreshPending() {
    return Math.max(1, Math.floor((Date.now() - this.scanState.lastRefreshAt) / 200));
  }

  isOnlineRefreshPending() {
    if (!this.settings.luaEnabled) return false;
    if (!this.onlineFetchedAt) return true;
    return Date.now() - this.onlineFetchedAt > ONLINE_CACHE_TTL_MS;
  }

  // ---------------------------------------------------------------------------
  // Search
  // ---------------------------------------------------------------------------

  computeLocalSearch(query) {
    const normalized = normalizeText(query);
    if (!normalized) return { results: [], total: 0 };
    const terms = normalized.split(' ').filter(Boolean);
    const matches = [];
    for (const track of this.localTracks.values()) {
      const publicTrack = this.publicTrack(track);
      const haystack = normalizeText(
        [track.title, track.artist, track.album, track.albumArtist, track.genre, track.year, track.format]
          .filter(Boolean)
          .join(' '),
      );
      if (!terms.every((term) => haystack.includes(term))) continue;
      const title = normalizeText(track.title);
      const artist = normalizeText(track.artist);
      const album = normalizeText(track.album);
      let rank = 0;
      if (title === normalized) rank += 120;
      else if (title.startsWith(normalized)) rank += 90;
      else if (title.includes(normalized)) rank += 70;
      if (artist === normalized) rank += 45;
      else if (artist.includes(normalized)) rank += 25;
      if (album.includes(normalized)) rank += 12;
      if (publicTrack.cover) rank += 3;
      matches.push({ track: publicTrack, rank });
    }
    matches.sort((a, b) => b.rank - a.rank || this.collator.compare(a.track.title, b.track.title) || a.track.id.localeCompare(b.track.id));
    return { results: matches.slice(0, MAX_SEARCH_LOCAL).map((item) => item.track), total: matches.length };
  }

  localSearchFacets(query, localResults) {
    const terms = normalizeText(query).split(' ').filter(Boolean);
    if (!terms.length) return { albums: [], artists: [] };
    const matchedIds = new Set(localResults.map((track) => track.id));
    const albums = this.groupAlbums()
      .filter((group) => {
        const haystack = normalizeText([group.name, group.artist, group.year ?? ''].join(' '));
        return terms.every((term) => haystack.includes(term)) || group.tracks.some((track) => matchedIds.has(track.id));
      })
      .slice(0, 36)
      .map((group) => this.publicAlbum(group));
    const artists = this.groupArtists()
      .filter((group) => {
        const haystack = normalizeText(group.name);
        return terms.every((term) => haystack.includes(term)) || group.tracks.some((track) => matchedIds.has(track.id));
      })
      .slice(0, 36)
      .map((group) => this.publicArtist(group));
    return { albums, artists };
  }

  onlineSearchFacets(onlineResults) {
    const albumMap = new Map();
    const artistMap = new Map();
    for (const track of onlineResults) {
      if (!track || track.source !== 'online') continue;
      const albumKey = normalizeText(`${track.album}|${track.artist}`);
      if (!albumMap.has(albumKey)) {
        albumMap.set(albumKey, {
          id: `online-album-${sha1(albumKey).slice(0, 10)}`,
          kind: 'album',
          source: 'online',
          name: track.album || '单曲',
          artist: track.artist,
          year: track.year ?? null,
          cover: track.cover || null,
          coverKind: track.cover ? 'online' : 'none',
          trackCount: 0,
          trackIds: [],
          description: 'Lua 在线音源 · 试听片段',
        });
      }
      const album = albumMap.get(albumKey);
      if (!album.trackIds.includes(track.id)) {
        album.trackIds.push(track.id);
        album.trackCount++;
      }
      const artistKey = normalizeText(track.artist);
      if (!artistMap.has(artistKey)) {
        artistMap.set(artistKey, {
          id: `online-artist-${sha1(artistKey).slice(0, 10)}`,
          kind: 'artist',
          source: 'online',
          name: track.artist,
          cover: track.cover || null,
          coverKind: track.cover ? 'online' : 'none',
          trackCount: 0,
          albumCount: 0,
          albumIds: new Set(),
          trackIds: [],
          description: 'Lua 在线音源 · 试听片段',
        });
      }
      const artist = artistMap.get(artistKey);
      if (!artist.trackIds.includes(track.id)) {
        artist.trackIds.push(track.id);
        artist.trackCount++;
      }
      artist.albumIds.add(album.id);
    }
    return {
      onlineAlbums: [...albumMap.values()],
      onlineArtists: [...artistMap.values()].map((artist) => {
        const { albumIds, ...rest } = artist;
        return { ...rest, albumCount: albumIds.size };
      }),
    };
  }

  buildSearchSources(localCount, localResults, onlineResults, luaEnabled) {
    const sources = [
      {
        id: 'local',
        kind: 'source',
        name: '本地音乐库',
        description: '本机音频文件 · 内嵌或同名封面与歌词',
        count: localCount,
        icon: 'folder',
      },
    ];
    if (luaEnabled) {
      sources.push({
        id: 'online',
        kind: 'source',
        name: 'Lua 在线音源',
        description: 'iTunes Preview 试听歌单与在线搜索结果',
        count: onlineResults.length,
        icon: 'online',
      });
      sources.push({
        id: 'matched',
        kind: 'source',
        name: '音源补全的本地歌曲',
        description: '封面 / 歌词由 NetEase、LRCLIB 等音源匹配',
        count: localResults.filter((track) => track.enrichment?.state === 'matched').length,
        icon: 'sparkles',
      });
    }
    return sources;
  }

  async runSearch(query, options = {}) {
    const record = options.record !== false;
    const text = String(query ?? '').trim();
    const epoch = ++this.searchEpoch;
    this.settings.searchQuery = text;
    const local = this.computeLocalSearch(text);
    const localFacets = this.localSearchFacets(text, local.results);
    this.searchState = {
      query: text,
      loading: Boolean(text) && this.settings.luaEnabled,
      local: local.results,
      online: [],
      albums: localFacets.albums,
      artists: localFacets.artists,
      onlineAlbums: [],
      onlineArtists: [],
      sources: this.buildSearchSources(local.total, local.results, [], this.settings.luaEnabled),
      localCount: local.total,
      onlineError: '',
      updatedAt: nowIso(),
    };
    if (record && text) {
      this.settings.searchHistory = [text, ...this.settings.searchHistory.filter((item) => item !== text)].slice(0, SEARCH_HISTORY_LIMIT);
    }
    this.saveSettings();
    this.emitRefresh(['search', 'ui']);
    if (!text) return this.publicSearchResult();

    if (this.settings.luaEnabled) {
      try {
        const signal = this.networkAbort.signal;
        const live = await searchItunes(text, { fetchImpl: this.fetchImpl, signal, limit: 25 });
        if (epoch !== this.searchEpoch || !this.settings.luaEnabled) return this.publicSearchResult();
        const filtered = live.filter((candidate) => candidate.title || candidate.artist).slice(0, MAX_SEARCH_ONLINE);
        await this.registerItunesTracks(filtered, { signal });
        if (epoch !== this.searchEpoch || !this.settings.luaEnabled) return this.publicSearchResult();
        const onlineIds = filtered.map((candidate) => this.onlineIdFor('itunes', candidate.sourceId));
        // Include previously cached online playlist matches, deduped behind live results.
        const normalized = normalizeText(text);
        const terms = normalized.split(' ').filter(Boolean);
        const cachedMatches = [];
        for (const id of this.onlineTracks.keys()) {
          if (onlineIds.includes(id)) continue;
          const track = this.onlineTracks.get(id);
          const haystack = normalizeText([track.title, track.artist, track.album, track.genre].filter(Boolean).join(' '));
          if (terms.every((term) => haystack.includes(term))) cachedMatches.push(id);
        }
        const ordered = uniqueBy([...onlineIds, ...cachedMatches], (id) => id)
          .map((id) => this.publicTrack(this.onlineTracks.get(id)))
          .filter(Boolean)
          .slice(0, MAX_SEARCH_ONLINE);
        this.searchState.online = ordered;
        const onlineFacets = this.onlineSearchFacets(ordered);
        this.searchState.onlineAlbums = onlineFacets.onlineAlbums;
        this.searchState.onlineArtists = onlineFacets.onlineArtists;
        this.searchState.sources = this.buildSearchSources(local.total, local.results, ordered, true);
        this.searchState.onlineError = '';
      } catch (error) {
        if (error?.code === 'aborted' || error?.name === 'AbortError') return this.publicSearchResult();
        if (epoch === this.searchEpoch) this.searchState.onlineError = error?.message || '在线搜索暂时不可用';
      }
    }
    if (epoch !== this.searchEpoch) return this.publicSearchResult();
    this.searchState.loading = false;
    this.searchState.updatedAt = nowIso();
    this.emitRefresh(['search']);
    return this.publicSearchResult();
  }

  clearSearch() {
    this.searchEpoch++;
    this.settings.searchQuery = '';
    this.searchState = {
      query: '',
      loading: false,
      local: [],
      online: [],
      albums: [],
      artists: [],
      onlineAlbums: [],
      onlineArtists: [],
      sources: [],
      localCount: 0,
      onlineError: '',
      updatedAt: nowIso(),
    };
    this.saveSettings();
    this.emitRefresh(['search', 'ui']);
    return this.publicSearchResult();
  }

  publicSearchResult() {
    const s = this.searchState;
    return {
      query: s.query,
      loading: s.loading,
      localCount: s.localCount,
      local: s.local,
      onlineCount: s.online.length,
      online: s.online,
      results: [...s.local, ...s.online],
      albums: s.albums || [],
      onlineAlbums: s.onlineAlbums || [],
      artists: s.artists || [],
      onlineArtists: s.onlineArtists || [],
      albumCount: (s.albums?.length || 0) + (s.onlineAlbums?.length || 0),
      artistCount: (s.artists?.length || 0) + (s.onlineArtists?.length || 0),
      sources: s.sources || [],
      onlineError: s.onlineError,
      updatedAt: s.updatedAt,
    };
  }

  // ---------------------------------------------------------------------------
  // Online catalogue (iTunes public previews)
  // ---------------------------------------------------------------------------

  onlineIdFor(provider, sourceId) {
    return shortId('online', `${provider}:${sourceId}`, 14);
  }

  ensureOnlineCovers(ids, options = {}) {
    const { signal } = options;
    return Promise.all(
      uniqueBy(ids, (id) => id).map((id) => {
        const track = this.onlineTracks.get(id);
        return track ? this.ensureOnlineCover(track, signal) : null;
      }),
    );
  }

  ensureOnlineCover(track, signal) {
    if (!track) return Promise.resolve();
    if (this.fileExists(track.coverRel)) return Promise.resolve();
    if (this.coverJobs.has(track.id)) return this.coverJobs.get(track.id);
    if (!track.remoteCoverUrl) return Promise.resolve();
    const job = (async () => {
      try {
        const { buffer, contentType } = await downloadRemote(track.remoteCoverUrl, {
          fetchImpl: this.fetchImpl,
          signal,
          timeoutMs: 10000,
          maxBytes: 6 * 1024 * 1024,
        });
        const ext = extensionFromMime(contentType || track.remoteCoverUrl);
        const relative = `covers/${track.id}.${ext}`;
        const resolved = ensureInside(this.dataDir, relative);
        if (!resolved) return;
        await fsp.mkdir(path.dirname(resolved), { recursive: true });
        await fsp.writeFile(resolved, buffer);
        track.coverRel = relative;
        track.coverVersion = (track.coverVersion || 0) + 1;
      } catch (error) {
        if (error?.code === 'aborted' || signal?.aborted) return;
        track.coverError = error?.message || '封面下载失败';
      } finally {
        this.coverJobs.delete(track.id);
      }
    })();
    this.coverJobs.set(track.id, job);
    return job;
  }

  async registerItunesTracks(candidates, options = {}) {
    const { signal, downloadCovers = true } = options;
    const ids = [];
    for (const candidate of candidates) {
      if (!candidate?.sourceId) continue;
      const id = this.onlineIdFor('itunes', candidate.sourceId);
      const existing = this.onlineTracks.get(id);
      const track = existing ?? {
        id,
        source: 'online',
        provider: 'itunes',
        providerLabel: ONLINE_SOURCE.provider,
        addedAt: nowIso(),
        coverVersion: 1,
        coverRel: '',
      };
      Object.assign(track, {
        sourceId: candidate.sourceId,
        title: candidate.title,
        artist: candidate.artist,
        album: candidate.album || '单曲',
        albumArtist: candidate.albumArtist || candidate.artist,
        durationMs: 30000,
        fullDurationMs: candidate.durationMs || 30000,
        genre: candidate.genre || '',
        year: candidate.year ?? null,
        previewUrl: candidate.previewUrl,
        trackViewUrl: candidate.trackViewUrl || '',
        remoteCoverUrl: candidate.coverUrl || track.remoteCoverUrl || '',
        preview: true,
      });
      this.onlineTracks.set(id, track);
      ids.push(id);
    }
    if (downloadCovers) await this.ensureOnlineCovers(ids, { signal });
    return ids;
  }

  ensureOnlineLoaded() {
    if (!this.settings.luaEnabled) return;
    if (this.onlinePlaylists.length && this.onlineFetchedAt && !this.isOnlineRefreshPending()) return;
    this.refreshOnlineCatalog().catch((error) => this.emit('log', `online refresh: ${error.message}`));
  }

  refreshOnlineCatalog() {
    if (!this.settings.luaEnabled) return Promise.resolve();
    if (this.onlineRefreshPromise) return this.onlineRefreshPromise;
    const epoch = this.networkEpoch;
    const signal = this.networkAbort.signal;
    this.onlineLoading = true;
    this.onlineError = '';
    this.emitRefresh(['settings', 'online', 'home']);
    const promise = (async () => {
      const playlists = [];
      let lastError = '';
      for (const definition of ONLINE_PLAYLIST_DEFS) {
        if (epoch !== this.networkEpoch || !this.settings.luaEnabled || signal.aborted) break;
        try {
          const candidates = await searchItunes(definition.query, {
            fetchImpl: this.fetchImpl,
            signal,
            limit: 12,
          });
          const unique = uniqueBy(candidates, (item) => item.sourceId).slice(0, ONLINE_TRACKS_PER_PLAYLIST);
          if (!unique.length) continue;
          const ids = await this.registerItunesTracks(unique, { signal, downloadCovers: true });
          playlists.push({
            id: definition.id,
            name: definition.name,
            subtitle: definition.subtitle,
            description: definition.description,
            query: definition.query,
            trackIds: ids,
          });
          if (epoch === this.networkEpoch) this.emitRefresh(['home', 'online', 'tracks']);
        } catch (error) {
          if (error?.code === 'aborted' || error?.name === 'AbortError' || signal.aborted) return;
          lastError = error?.message || '在线音源加载失败';
        }
      }
      if (epoch !== this.networkEpoch || !this.settings.luaEnabled || signal.aborted) return;
      if (playlists.length) {
        this.onlinePlaylists = playlists;
        this.onlineFetchedAt = Date.now();
        this.onlineError = '';
        this.saveOnlineCache();
      } else if (lastError) {
        this.onlineError = lastError;
      }
    })();
    this.onlineRefreshPromise = promise;
    promise.finally(() => {
      if (epoch !== this.networkEpoch) return;
      this.onlineRefreshPromise = null;
      this.onlineLoading = false;
      this.emitRefresh(['settings', 'online', 'home', 'tracks']);
    });
    return promise;
  }

  // ---------------------------------------------------------------------------
  // Rescanning and enrichment
  // ---------------------------------------------------------------------------

  async start() {
    if (this.started || this.disposed) return;
    this.started = true;
    if (this.settings.luaEnabled) this.ensureOnlineLoaded();
    try {
      await this.rescan();
    } catch (error) {
      this.emit('log', `initial scan: ${error.message}`);
    }
    if (!this.settings.luaEnabled || !this.onlineFetchedAt) {
      if (this.settings.luaEnabled) this.ensureOnlineLoaded();
    }
    if (this.searchState.query) {
      await this.runSearch(this.searchState.query, { record: false }).catch(() => {});
    }
  }

  async rescan(folder) {
    if (this.scanState.scanning) throw new AppError('scanning', '扫描正在进行中', 409);
    let target = String(folder ?? '').trim() || this.settings.libraryDir;
    try {
      const stat = await fsp.stat(target);
      if (!stat.isDirectory()) throw new Error('not a directory');
    } catch {
      throw new AppError('folder_missing', `音乐文件夹不存在：${target}`, 404);
    }
    target = path.resolve(target);
    this.settings.libraryDir = target;
    this.saveSettings();
    this.scanState = { scanning: true, done: 0, total: 0, startedAt: nowIso(), error: '', lastRefreshAt: Date.now() };
    this.emitRefresh(['scan', 'settings', 'ui']);
    const epoch = this.networkEpoch;
    this.scanPromise = (async () => {
      try {
        const result = await scanFolder({
          root: target,
          dataDir: this.dataDir,
          oldTracks: [...this.localTracks.values()],
          onProgress: ({ done, total }) => {
            this.scanState.done = done;
            this.scanState.total = total;
            const now = Date.now();
            if (now - this.scanState.lastRefreshAt >= SCAN_REFRESH_MS || done === total) {
              this.scanState.lastRefreshAt = now;
              this.emitRefresh(['scan']);
            }
          },
        });
        this.localTracks = new Map(result.tracks.map((track) => [track.id, track]));
        this.scanState.done = result.done;
        this.scanState.total = result.total;
        this.scanState.scanning = false;
        this.scanState.error = '';
        // Drop a restored queue/current that no longer exists after a rescan.
        if (this.currentId && !this.lookupTrack(this.currentId)) this.clearPlayback(false);
        if (this.queueIds.length) {
          const old = this.queueIds;
          this.queueIds = old.filter((id) => this.lookupTrack(id));
          if (!this.queueIds.length) this.queueAt = -1;
          else this.queueAt = Math.max(0, this.queueIds.indexOf(this.currentId));
        }
        this.enrichmentAttempted.clear();
        this.saveLibrary();
        this.emitRefresh(['tracks', 'home', 'library', 'playback', 'scan', 'settings']);
        if (this.settings.luaEnabled && epoch === this.networkEpoch) this.ensureEnrichment();
        if (this.searchState.query) {
          this.runSearch(this.searchState.query, { record: false }).catch(() => {});
        }
        return result;
      } catch (error) {
        this.scanState.scanning = false;
        this.scanState.error = error?.message || '扫描失败';
        this.emitRefresh(['scan', 'settings']);
        throw error;
      }
    })();
    return { started: true, folder: target };
  }

  async waitForScan() {
    try {
      return await this.scanPromise;
    } catch {
      return null;
    }
  }

  needsEnrichment(track) {
    if (!track || track.source !== 'local') return false;
    const hasLocalCover = this.fileExists(track.localCover?.file);
    const hasMatchedCover = this.fileExists(track.matchedCover?.file);
    const localSynced = Boolean(track.localLyrics?.available && track.localLyrics?.synced);
    const matchedSynced = Boolean(track.matchedLyrics?.available && track.matchedLyrics?.synced);
    const needCover = !hasLocalCover && !hasMatchedCover;
    const needLyrics = !localSynced && !matchedSynced;
    if (!needCover && !needLyrics) return false;
    const state = track.enrichment?.state || 'idle';
    const updated = Date.parse(track.enrichment?.updatedAt || 0) || 0;
    const age = Date.now() - updated;
    if (state === 'not_found' && age < 7 * 24 * 60 * 60 * 1000) return false;
    if (state === 'error' && age < 60 * 60 * 1000) return false;
    return true;
  }

  ensureEnrichment() {
    if (!this.settings.luaEnabled || this.disposed) return;
    if (this.enrichmentPromise) return;
    const queue = this.getLocalSorted().filter((track) => {
      return !this.enrichmentAttempted.has(track.id) && this.needsEnrichment(track) && !['queued', 'searching'].includes(track.enrichment?.state);
    });
    if (!queue.length) return;
    const epoch = this.networkEpoch;
    const signal = this.networkAbort.signal;
    this.enrichmentQueue = queue;
    this.enrichmentState = { running: true, done: 0, total: queue.length, currentTitle: '', errors: 0 };
    for (const track of queue) {
      track.enrichment = { ...(track.enrichment || {}), state: 'queued', error: '' };
      this.enrichmentAttempted.add(track.id);
    }
    this.emitRefresh(['tracks', 'home', 'settings', 'online']);
    this.enrichmentPromise = this.runEnrichmentQueue(queue, epoch, signal)
      .catch((error) => {
        this.emit('log', `enrich queue: ${error.message}`);
        for (const track of queue) {
          if (['queued', 'searching'].includes(track.enrichment?.state)) {
            track.enrichment = { ...(track.enrichment || {}), state: 'idle', error: '' };
            this.enrichmentAttempted.delete(track.id);
          }
        }
      })
      .finally(() => {
        if (epoch !== this.networkEpoch) return;
        this.enrichmentPromise = null;
        this.enrichmentState.running = false;
        this.enrichmentState.currentTitle = '';
        this.enrichmentQueue = [];
        this.saveLibrary();
        this.emitRefresh(['tracks', 'home', 'settings', 'online']);
        if (this.settings.luaEnabled && !this.disposed) {
          // A rescan may have added new files while this queue was running.
          setTimeout(() => this.ensureEnrichment(), 0);
        }
      });
  }

  async runEnrichmentQueue(queue, epoch, signal) {
    let next = 0;
    const worker = async () => {
      while (next < queue.length) {
        if (signal.aborted || epoch !== this.networkEpoch || !this.settings.luaEnabled) return;
        const track = queue[next++];
        await this.enrichOne(track, epoch, signal);
      }
    };
    await Promise.all([worker(), worker()]);
  }

  async enrichOne(track, epoch, signal) {
    if (signal.aborted || epoch !== this.networkEpoch || !this.settings.luaEnabled) return;
    track.enrichment = { ...(track.enrichment || {}), state: 'searching', error: '' };
    this.enrichmentState.currentTitle = track.title;
    this.scheduleEnrichmentRefresh();
    const hasLocalCover = this.fileExists(track.localCover?.file);
    const hasMatchedCover = this.fileExists(track.matchedCover?.file);
    const localSynced = Boolean(track.localLyrics?.available && track.localLyrics?.synced);
    const matchedSynced = Boolean(track.matchedLyrics?.available && track.matchedLyrics?.synced);
    const needCover = !hasLocalCover && !hasMatchedCover;
    const needLyrics = !localSynced && !matchedSynced;
    try {
      const result = await enrichFromProviders(track, {
        fetchImpl: this.fetchImpl,
        signal,
        needCover,
        needLyrics,
      });
      if (epoch !== this.networkEpoch || !this.settings.luaEnabled) return;
      let gotCover = track.matchedCover?.file && this.fileExists(track.matchedCover.file) ? track.matchedCover : null;
      let gotLyrics = track.matchedLyrics?.available ? track.matchedLyrics : null;
      if (needCover && result.coverUrl) {
        const headers = (result.coverProvider || result.provider) === 'netease' ? { Referer: 'https://music.163.com/' } : {};
        try {
          const { buffer, contentType } = await downloadRemote(result.coverUrl, {
            fetchImpl: this.fetchImpl,
            signal,
            headers,
            timeoutMs: 14000,
            maxBytes: 10 * 1024 * 1024,
          });
          const ext = extensionFromMime(contentType || result.coverUrl);
          const relative = `covers/${track.id}-matched.${ext}`;
          const targetFile = ensureInside(this.dataDir, relative);
          if (targetFile) {
            await fsp.mkdir(path.dirname(targetFile), { recursive: true });
            await fsp.writeFile(targetFile, buffer);
            track.matchedCover = { file: relative, kind: 'matched', provider: result.coverProvider || result.provider || 'netease' };
            track.coverVersion = (track.coverVersion || 0) + 1;
            gotCover = track.matchedCover;
          }
        } catch (error) {
          if (error?.code === 'aborted' || signal.aborted) return;
          track.enrichmentError = error?.message || '';
        }
      }
      if (needLyrics && result.lrc) {
        const parsed = parseLrc(result.lrc, result.translation);
        if (parsed.lines.length) {
          const relative = `lyrics/${track.id}.match.json`;
          const targetFile = ensureInside(this.dataDir, relative);
          if (targetFile) {
            await fsp.mkdir(path.dirname(targetFile), { recursive: true });
            await fsp.writeFile(
              targetFile,
              JSON.stringify({
                synced: parsed.synced,
                lines: parsed.lines,
                source: result.lyricsProvider || result.provider || 'netease',
                savedAt: nowIso(),
              }),
              'utf8',
            );
            track.matchedLyrics = {
              available: true,
              synced: parsed.synced,
              source: result.lyricsProvider || result.provider || 'netease',
              lineCount: parsed.lines.length,
            };
            track.matchedLyricsFile = relative;
            gotLyrics = track.matchedLyrics;
          }
        }
      }
      if (epoch !== this.networkEpoch || !this.settings.luaEnabled) return;
      if (result.provider || gotCover || gotLyrics) {
        track.enrichment = {
          ...(track.enrichment || {}),
          state: 'matched',
          provider: result.provider || result.coverProvider || result.lyricsProvider || 'source',
          sourceId: result.sourceId || '',
          matchedTitle: result.matchedTitle || track.title,
          matchedArtist: result.matchedArtist || track.artist,
          score: result.score || track.enrichment?.score || 0,
          updatedAt: nowIso(),
          error: '',
        };
      } else {
        track.enrichment = {
          ...(track.enrichment || {}),
          state: 'not_found',
          provider: '',
          sourceId: '',
          updatedAt: nowIso(),
          error: '',
        };
      }
    } catch (error) {
      if (error?.code === 'aborted' || error?.name === 'AbortError' || signal.aborted) return;
      track.enrichment = {
        ...(track.enrichment || {}),
        state: 'error',
        updatedAt: nowIso(),
        error: error?.message || '匹配失败',
      };
      this.enrichmentState.errors++;
    } finally {
      if (epoch === this.networkEpoch && this.settings.luaEnabled) {
        this.enrichmentState.done++;
        this.lastEnrichmentRefresh = Date.now();
        this.scheduleEnrichmentRefresh();
        if (this.enrichmentState.done % 3 === 0) this.saveLibrary();
      }
    }
  }

  scheduleEnrichmentRefresh() {
    if (this.disposed) return;
    this.emitRefresh(['tracks', 'home', 'settings']);
  }

  // ---------------------------------------------------------------------------
  // Playback state
  // ---------------------------------------------------------------------------

  publicPlayback() {
    const currentTrack = this.currentId ? this.publicTrack(this.lookupTrack(this.currentId)) : null;
    const currentId = currentTrack ? currentTrack.id : null;
    const queue = this.queueIds.map((id) => this.lookupTrack(id)).filter(Boolean);
    const validQueueIds = queue.map((track) => track.id);
    if (currentId !== this.currentId) {
      // A disabled online track or a removed local file is no longer playable.
    }
    const durationMs = currentTrack?.durationMs ?? 0;
    const positionSec = clamp(this.positionSec || 0, 0, Math.max(0, durationMs / 1000));
    const actualMatches = this.actual.trackId === currentId;
    const playing = Boolean(currentId && actualMatches && this.actual.playing);
    return {
      currentId,
      current: currentTrack,
      queue: queue.map((track) => this.publicTrack(track)).filter(Boolean),
      queueIds: validQueueIds,
      queueAt: validQueueIds.indexOf(currentId),
      mode: this.mode,
      playing,
      desiredPlaying: this.desiredPlaying,
      waitingForUi: Boolean(this.desiredPlaying && !playing),
      positionSec,
      positionMs: Math.round(positionSec * 1000),
      durationMs,
      progress: durationMs > 0 ? clamp(positionSec / (durationMs / 1000), 0, 1) : 0,
      positionLabel: formatTime(positionSec),
      durationLabel: formatTime(durationMs / 1000),
      volume: this.settings.volume,
      playNonce: this.playNonce,
      seekNonce: this.seekNonce,
      error: this.playbackError || '',
      updatedAt: nowIso(),
    };
  }

  clearPlayback(emit = true) {
    this.currentId = null;
    this.queueIds = [];
    this.queueAt = -1;
    this.desiredPlaying = false;
    this.positionSec = 0;
    this.actual = { trackId: null, playing: false };
    this.playbackError = '';
    this.playNonce++;
    this.persistPlayback(true);
    if (emit) this.emitRefresh(['playback', 'home', 'tracks']);
  }

  stopIfCurrentUnavailable() {
    if (!this.currentId) return;
    if (this.currentId && !this.lookupTrack(this.currentId)) {
      this.clearPlayback(false);
    }
  }

  async waitForPlayback(expectPlaying, timeoutMs = 1800) {
    if (!this.isUiConnected()) return;
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      const playback = this.publicPlayback();
      if (expectPlaying ? playback.playing : !playback.playing) return;
      await sleep(55);
    }
  }

  setQueuePosition(index, options = {}) {
    if (index < 0 || index >= this.queueIds.length) throw new AppError('index_out_of_range', `播放队列没有第 ${index} 首`, 400);
    const track = this.lookupTrack(this.queueIds[index]);
    if (!track) throw new AppError('track_not_found', '歌曲已不在曲库中', 404);
    this.queueAt = index;
    this.currentId = track.id;
    this.positionSec = 0;
    this.playNonce++;
    this.seekNonce++;
    this.desiredPlaying = options.playing !== false;
    this.playbackError = '';
    this.actual = { trackId: this.currentId, playing: false };
    this.historyRecordedNonce = -1;
    this.emitRefresh(['playback']);
  }

  sourceList(source, options = {}) {
    const key = String(source ?? '').trim();
    const normalized = key.toLowerCase();
    if (normalized === 'local') return this.getLocalSorted().map((track) => track.id);
    if (normalized === 'search') return [...this.searchState.local, ...this.searchState.online].map((track) => track.id);
    if (normalized === 'favorites') return this.getFavoritePublic().map((track) => track.id);
    if (normalized === 'history') return this.getHistoryPublic().map((track) => track.id);
    if (normalized === 'playlist' || normalized === 'collection') {
      const playlistId = options.playlist || this.ui.collectionId;
      if (!playlistId) throw new AppError('playlist_required', '请用 --playlist 指定歌单，或先打开一个歌单', 400);
      const collection = this.collectionInternal(playlistId);
      if (!collection) throw new AppError('playlist_not_found', `找不到歌单：${playlistId}`, 404);
      return collection.tracks.map((track) => track.id);
    }
    throw new AppError('unknown_source', `不支持的来源：${source}（可用：Search、Local、Favorites、History、Playlist）`, 400);
  }

  async playSource(source, index, options = {}) {
    const list = this.sourceList(source, options);
    const position = Number(index);
    if (!Number.isInteger(position) || position < 0 || position >= list.length) {
      throw new AppError('index_out_of_range', `来源 ${source} 只有 ${list.length} 首，索引 ${index} 无效`, 400);
    }
    const rotated = list.slice(position).concat(list.slice(0, position));
    this.queueIds = rotated;
    this.setQueuePosition(0);
    this.persistPlayback(true);
    this.emitRefresh(['playback', 'home', 'tracks']);
    await this.waitForPlayback(true);
    return { ok: true, source, index: position, count: list.length, ...this.publicPlayback() };
  }

  async playIds(ids, index, clickedId = '') {
    const allowed = uniqueBy(
      (Array.isArray(ids) ? ids : []).filter((id) => this.lookupTrack(id)),
      (id) => id,
    );
    if (!allowed.length) throw new AppError('empty_list', '这份列表里没有可播放的歌曲', 400);
    let position = Number.isInteger(Number(index)) ? Number(index) : Number(clickedId ? allowed.indexOf(clickedId) : 0);
    if (clickedId && allowed.includes(clickedId)) position = Math.max(0, allowed.indexOf(clickedId));
    if (position < 0 || position >= allowed.length) {
      throw new AppError('index_out_of_range', `列表只有 ${allowed.length} 首，索引 ${index} 无效`, 400);
    }
    this.queueIds = allowed.slice(position).concat(allowed.slice(0, position));
    this.setQueuePosition(0);
    this.persistPlayback(true);
    this.emitRefresh(['playback', 'home', 'tracks']);
    await this.waitForPlayback(true);
    return { ok: true, index: position, count: allowed.length, ...this.publicPlayback() };
  }

  async togglePlayback() {
    if (!this.currentId || !this.lookupTrack(this.currentId)) throw new AppError('nothing_playing', '还没有正在播放的歌曲', 400);
    this.desiredPlaying = !this.desiredPlaying;
    if (this.desiredPlaying) {
      const duration = this.lookupTrack(this.currentId)?.durationMs ?? 0;
      if (duration > 0 && this.positionSec >= duration / 1000 - 0.15) {
        this.positionSec = 0;
        this.seekNonce++;
        this.playNonce++;
        this.historyRecordedNonce = -1;
      }
      this.playbackError = '';
    }
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    await this.waitForPlayback(this.desiredPlaying);
    return this.publicPlayback();
  }

  chooseNextIndex(auto) {
    const length = this.queueIds.length;
    if (!length) return -1;
    if (auto && this.mode === 'one') return Math.max(0, this.queueAt);
    if (this.mode === 'shuffle') {
      if (length === 1) return 0;
      let next = this.queueAt;
      for (let tries = 0; tries < 8 && next === this.queueAt; tries++) next = Math.floor(Math.random() * length);
      if (next === this.queueAt) next = (this.queueAt + 1) % length;
      return next;
    }
    return (this.queueAt + 1 + length) % length;
  }

  queueObject() {
    const playback = this.publicPlayback();
    return {
      id: 'main',
      kind: 'queue',
      items: playback.queue,
      trackIds: playback.queueIds,
      currentId: playback.currentId,
      currentIndex: playback.queueAt,
      length: playback.queue.length,
      mode: playback.mode,
    };
  }

  async queueRemove(index) {
    const position = Number(index);
    if (!Number.isInteger(position) || position < 0 || position >= this.queueIds.length) {
      throw new AppError('index_out_of_range', `播放队列没有第 ${index} 首`, 400);
    }
    if (this.queueIds.length === 1) {
      this.clearPlayback(true);
      return this.publicPlayback();
    }
    const wasDesired = this.desiredPlaying;
    if (position === this.queueAt) {
      this.queueIds.splice(position, 1);
      const nextIndex = Math.min(position, this.queueIds.length - 1);
      this.setQueuePosition(nextIndex, { playing: wasDesired });
    } else {
      this.queueIds.splice(position, 1);
      if (position < this.queueAt) this.queueAt = Math.max(0, this.queueAt - 1);
    }
    this.persistPlayback(true);
    this.emitRefresh(['playback', 'home', 'tracks']);
    return this.publicPlayback();
  }

  queueMove(from, to) {
    const source = Number(from);
    const target = Number(to);
    if (!Number.isInteger(source) || !Number.isInteger(target) || source < 0 || source >= this.queueIds.length || target < 0 || target >= this.queueIds.length) {
      throw new AppError('index_out_of_range', `无法把队列第 ${from} 首移动到第 ${to} 首`, 400);
    }
    if (source === target) return this.publicPlayback();
    const [moved] = this.queueIds.splice(source, 1);
    this.queueIds.splice(target, 0, moved);
    this.queueAt = Math.max(0, this.queueIds.indexOf(this.currentId));
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    return this.publicPlayback();
  }

  queueSort(by, direction = 'asc') {
    const key = String(by ?? 'title').toLowerCase();
    const allowed = ['title', 'artist', 'album', 'duration'];
    if (!allowed.includes(key)) throw new AppError('invalid_sort', `不支持的队列排序字段：${by}`, 400);
    const descending = String(direction ?? 'asc').toLowerCase() === 'desc';
    const sign = descending ? -1 : 1;
    const compare = (a, b) => {
      const left = this.lookupTrack(a);
      const right = this.lookupTrack(b);
      let order = 0;
      if (key === 'duration') order = (left?.durationMs || 0) - (right?.durationMs || 0);
      else if (key === 'title') order = this.collator.compare(left?.title || '', right?.title || '');
      else if (key === 'artist') order = this.collator.compare(left?.artist || '', right?.artist || '');
      else order = this.collator.compare(left?.album || '', right?.album || '');
      return sign * (order || this.collator.compare(left?.title || '', right?.title || ''));
    };
    this.queueIds = [...this.queueIds].sort(compare);
    this.queueAt = Math.max(0, this.queueIds.indexOf(this.currentId));
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    return this.publicPlayback();
  }

  queueClear() {
    this.clearPlayback(true);
    return this.publicPlayback();
  }

  async nextTrack(auto = false) {
    if (!this.queueIds.length) throw new AppError('empty_queue', '播放队列是空的', 400);
    if (auto && this.mode === 'one') {
      this.positionSec = 0;
      this.playNonce++;
      this.seekNonce++;
      this.desiredPlaying = true;
      this.historyRecordedNonce = -1;
      this.playbackError = '';
      this.emitRefresh(['playback']);
      await this.waitForPlayback(true);
      return this.publicPlayback();
    }
    const next = this.chooseNextIndex(auto);
    if (next < 0) return this.publicPlayback();
    this.setQueuePosition(next);
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    await this.waitForPlayback(true);
    return this.publicPlayback();
  }

  async previousTrack() {
    if (!this.queueIds.length) throw new AppError('empty_queue', '播放队列是空的', 400);
    const previous = (this.queueAt - 1 + this.queueIds.length) % this.queueIds.length;
    this.setQueuePosition(previous);
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    await this.waitForPlayback(true);
    return this.publicPlayback();
  }

  async seekToFraction(fraction) {
    if (!this.currentId) throw new AppError('nothing_playing', '还没有正在播放的歌曲', 400);
    const value = Number(fraction);
    if (!Number.isFinite(value)) throw new AppError('invalid_progress', '进度必须是 0 到 1 之间的小数', 400);
    const durationMs = this.lookupTrack(this.currentId)?.durationMs ?? 0;
    const target = durationMs > 0 ? clamp(value, 0, 1) * (durationMs / 1000) : 0;
    this.positionSec = target;
    this.seekNonce++;
    this.actual.playing = this.desiredPlaying ? this.actual.playing : false;
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    return this.publicPlayback();
  }

  async seekToSeconds(seconds) {
    const durationMs = this.currentId ? this.lookupTrack(this.currentId)?.durationMs ?? 0 : 0;
    return this.seekToFraction(durationMs > 0 ? Number(seconds) / (durationMs / 1000) : 0);
  }

  setVolume(percent) {
    const value = Number(percent);
    if (!Number.isFinite(value)) throw new AppError('invalid_volume', '音量必须是 0 到 100 的数字', 400);
    this.settings.volume = clamp(value, 0, 100);
    this.saveSettings();
    this.emitRefresh(['playback', 'settings']);
    return this.publicPlayback();
  }

  setMode(mode) {
    const value = String(mode ?? '').toLowerCase();
    if (!['loop', 'one', 'shuffle'].includes(value)) {
      throw new AppError('invalid_mode', `不支持的播放模式：${mode}（可用 loop、one、shuffle）`, 400);
    }
    this.mode = value;
    this.settings.mode = value;
    this.saveSettings();
    this.persistPlayback(true);
    this.emitRefresh(['playback', 'settings']);
    return { mode: this.mode };
  }

  setLyricsSize(size) {
    const value = String(size ?? '').toLowerCase();
    if (!['standard', 'large', 'xlarge'].includes(value)) {
      throw new AppError('invalid_lyrics_size', `不支持的歌词字号：${size}（可用 standard、large、xlarge）`, 400);
    }
    this.settings.appearance.lyricsSize = value;
    this.saveSettings();
    this.emitRefresh(['settings', 'playback']);
    return this.getSettingsObject();
  }

  getSettingsObject() {
    const coversDir = path.join(this.dataDir, 'covers');
    const lyricsDir = path.join(this.dataDir, 'lyrics');
    let coverFiles = 0;
    let lyricFiles = 0;
    try {
      coverFiles = fs.readdirSync(coversDir).length;
    } catch {
      coverFiles = 0;
    }
    try {
      lyricFiles = fs.readdirSync(lyricsDir).filter((name) => name.endsWith('.json')).length;
    } catch {
      lyricFiles = 0;
    }
    return {
      id: 'lilt.settings',
      version: 1,
      appearance: {
        theme: 'dark',
        accentFollowsAlbum: true,
        lyricsSize: this.settings.appearance?.lyricsSize || 'standard',
      },
      audio: {
        volume: this.settings.volume,
        mode: this.mode,
      },
      plugins: {
        luaEnabled: this.settings.luaEnabled,
        source: ONLINE_SOURCE,
        playlistCount: this.settings.luaEnabled ? this.onlinePlaylists.length : 0,
        trackCount: this.settings.luaEnabled ? this.getOnlinePlaylistTracks().length : 0,
      },
      storage: {
        musicFolder: this.settings.libraryDir,
        localCount: this.localTracks.size,
        onlineCount: this.getOnlinePlaylistTracks().length,
        coverFiles,
        lyricFiles,
        cacheDirectory: this.dataDir,
      },
    };
  }

  async updateSettingsPatch(patch) {
    if (!patch || typeof patch !== 'object' || Array.isArray(patch)) {
      throw new AppError('invalid_settings', '设置更新必须是一个对象', 400);
    }
    if (patch.appearance?.lyricsSize !== undefined) this.setLyricsSize(patch.appearance.lyricsSize);
    if (patch.audio?.volume !== undefined) this.setVolume(patch.audio.volume);
    if (patch.audio?.mode !== undefined) this.setMode(patch.audio.mode);
    if (patch.plugins?.luaEnabled !== undefined) await this.setLua(Boolean(patch.plugins.luaEnabled));
    if (patch.storage?.musicFolder !== undefined) {
      const folder = String(patch.storage.musicFolder).trim();
      if (folder && folder !== this.settings.libraryDir) await this.rescan(folder);
    }
    this.emitRefresh(['settings', 'playback']);
    return this.getSettingsObject();
  }

  cycleMode() {
    const order = ['loop', 'one', 'shuffle'];
    this.mode = order[(order.indexOf(this.mode) + 1) % order.length];
    this.settings.mode = this.mode;
    this.saveSettings();
    this.persistPlayback(true);
    this.emitRefresh(['playback']);
    return { mode: this.mode };
  }

  toggleFavorite() {
    if (!this.currentId || !this.lookupTrack(this.currentId)) throw new AppError('nothing_playing', '还没有正在播放的歌曲', 400);
    const id = this.currentId;
    const index = this.settings.favorites.indexOf(id);
    let favorite;
    if (index >= 0) {
      this.settings.favorites.splice(index, 1);
      favorite = false;
    } else {
      this.settings.favorites.unshift(id);
      favorite = true;
    }
    this.saveSettings();
    this.emitRefresh(['playback', 'tracks', 'home', 'favorites']);
    return { trackId: id, favorite };
  }

  setFavorite(trackId, favorite) {
    if (!this.lookupTrack(trackId)) throw new AppError('track_not_found', '找不到这首歌', 404);
    const index = this.settings.favorites.indexOf(trackId);
    if (favorite && index < 0) this.settings.favorites.unshift(trackId);
    if (!favorite && index >= 0) this.settings.favorites.splice(index, 1);
    this.saveSettings();
    this.emitRefresh(['playback', 'tracks', 'home', 'favorites']);
    return { trackId, favorite: Boolean(favorite) };
  }

  recordPlayed(trackId) {
    this.settings.recentIds = [trackId, ...this.settings.recentIds.filter((id) => id !== trackId)].slice(0, RECENT_LIMIT);
    this.settings.playCounts[trackId] = (this.settings.playCounts[trackId] || 0) + 1;
    this.settings.lastPlayedAt[trackId] = nowIso();
    this.saveSettings();
  }

  reportPlayback(payload = {}) {
    const trackId = String(payload.trackId ?? '');
    if (!trackId || trackId !== this.currentId || !this.lookupTrack(trackId)) return { accepted: false };
    if (payload.error) {
      this.playbackError = String(payload.error).slice(0, 500);
      this.actual = { trackId, playing: false };
      this.emitRefresh(['playback']);
      return { accepted: true, error: this.playbackError };
    }
    const durationMs = this.lookupTrack(trackId)?.durationMs ?? 0;
    const seconds = Number(payload.positionSec);
    if (Number.isFinite(seconds)) this.positionSec = clamp(seconds, 0, Math.max(0, durationMs / 1000));
    const playing = Boolean(payload.playing);
    this.actual = { trackId, playing };
    if (playing && !payload.error) this.playbackError = '';
    if (playing && this.historyRecordedNonce !== this.playNonce) {
      this.historyRecordedNonce = this.playNonce;
      this.recordPlayed(trackId);
      this.emitRefresh(['home', 'tracks', 'favorites']);
    }
    this.persistPlayback(false);
    return { accepted: true, playing, positionSec: this.positionSec };
  }

  ended() {
    return this.nextTrack(true);
  }

  // ---------------------------------------------------------------------------
  // Lua switch, settings, playlists and files
  // ---------------------------------------------------------------------------

  luaSummary() {
    return {
      enabled: this.settings.luaEnabled,
      onlineReady: this.settings.luaEnabled && this.onlinePlaylists.length > 0,
      loading: this.onlineLoading,
      error: this.onlineError,
      playlistCount: this.settings.luaEnabled ? this.onlinePlaylists.length : 0,
      trackCount: this.settings.luaEnabled ? this.getOnlinePlaylistTracks().length : 0,
      enrichment: this.settings.luaEnabled ? { ...this.enrichmentState } : { running: false, done: 0, total: 0, currentTitle: '', errors: 0 },
      source: ONLINE_SOURCE,
    };
  }

  async setLua(enabled) {
    const on = Boolean(enabled);
    if (on === this.settings.luaEnabled) return this.luaSummary();
    this.networkEpoch++;
    this.networkAbort.abort();
    this.networkAbort = new AbortController();
    this.onlineRefreshPromise = null;
    this.onlineLoading = false;
    this.onlineError = '';
    this.enrichmentPromise = null;
    this.enrichmentQueue = [];
    this.enrichmentState = { running: false, done: 0, total: 0, currentTitle: '', errors: 0 };
    this.enrichmentAttempted.clear();
    for (const track of this.localTracks.values()) {
      if (['queued', 'searching'].includes(track.enrichment?.state)) {
        track.enrichment = { ...(track.enrichment || {}), state: 'idle', error: '' };
      }
    }
    if (!on) {
      this.searchEpoch++;
      this.searchState = {
        ...this.searchState,
        loading: false,
        online: [],
        onlineAlbums: [],
        onlineArtists: [],
        sources: this.buildSearchSources(
          this.searchState.localCount || 0,
          this.searchState.local || [],
          [],
          false,
        ),
        onlineError: '',
        updatedAt: nowIso(),
      };
      this.toggleOnlineCurrentOff();
    }
    this.settings.luaEnabled = on;
    this.saveSettings();
    this.saveLibrary();
    if (on) {
      this.ensureOnlineLoaded();
      this.ensureEnrichment();
    }
    this.emitRefresh(['settings', 'online', 'tracks', 'home', 'library', 'search', 'playback', 'favorites']);
    if (this.searchState.query) {
      this.runSearch(this.searchState.query, { record: false }).catch(() => {});
    }
    return this.luaSummary();
  }

  toggleOnlineCurrentOff() {
    // Remove online items from the play queue. If the current track was an
    // online preview, playback stops rather than falling through to a network
    // stream while the local-only switch is off.
    const oldCurrent = this.currentId;
    this.queueIds = this.queueIds.filter((id) => this.localTracks.has(id));
    if (oldCurrent && !this.localTracks.has(oldCurrent)) {
      this.clearPlayback(false);
    } else if (oldCurrent) {
      this.queueAt = Math.max(0, this.queueIds.indexOf(oldCurrent));
    }
  }

  async setLibraryFolder(folder) {
    const target = String(folder ?? '').trim();
    if (!target) throw new AppError('folder_missing', '请输入音乐文件夹路径', 400);
    return this.rescan(target);
  }

  createPlaylist(name) {
    const clean = String(name ?? '').trim();
    if (!clean) throw new AppError('invalid_name', '歌单名称不能为空', 400);
    if (clean.length > 40) throw new AppError('invalid_name', '歌单名称最多 40 个字符', 400);
    const nameKey = normalizeText(clean);
    if (this.settings.playlists.some((item) => normalizeText(item.name) === nameKey)) {
      throw new AppError('playlist_exists', '已经有同名歌单了', 409);
    }
    const playlist = {
      id: `user-${sha1(`${clean}:${Date.now()}:${Math.random()}`).slice(0, 10)}`,
      name: clean,
      description: '你的私人歌单。',
      trackIds: [],
      createdAt: nowIso(),
    };
    this.settings.playlists.unshift(playlist);
    this.saveSettings();
    this.emitRefresh(['home', 'playlists', 'tracks']);
    return this.collectionSummary({ ...playlist, kind: 'user', tracks: [] });
  }

  updatePlaylist(id, patch = {}) {
    const playlist = this.settings.playlists.find((item) => item.id === id);
    if (!playlist) throw new AppError('playlist_not_found', '找不到这个歌单', 404);
    let nextName = playlist.name;
    if (patch.name !== undefined) {
      const clean = String(patch.name ?? '').trim();
      if (!clean) throw new AppError('invalid_name', '歌单名称不能为空', 400);
      if (clean.length > 40) throw new AppError('invalid_name', '歌单名称最多 40 个字符', 400);
      const key = normalizeText(clean);
      if (this.settings.playlists.some((item) => item.id !== id && normalizeText(item.name) === key)) {
        throw new AppError('playlist_exists', '已经有同名歌单了', 409);
      }
      nextName = clean;
    }
    let nextDescription = playlist.description || '你的私人歌单。';
    if (patch.description !== undefined) nextDescription = String(patch.description ?? '').trim().slice(0, 240) || '你的私人歌单。';
    playlist.name = nextName;
    playlist.description = nextDescription;
    this.saveSettings();
    this.emitRefresh(['home', 'playlists', 'tracks']);
    const internal = this.collectionInternal(id);
    return internal ? this.collectionSummary(internal) : null;
  }

  movePlaylistTrack(id, trackId, direction = 'up') {
    const playlist = this.settings.playlists.find((item) => item.id === id);
    if (!playlist) throw new AppError('playlist_not_found', '找不到这个歌单', 404);
    const index = playlist.trackIds.indexOf(trackId);
    if (index < 0) throw new AppError('track_not_in_playlist', '这首歌不在该歌单里', 404);
    const dir = String(direction).toLowerCase();
    if (!['up', 'down'].includes(dir)) throw new AppError('invalid_direction', '方向只能是 up 或 down', 400);
    const target = index + (dir === 'up' ? -1 : 1);
    if (target < 0 || target >= playlist.trackIds.length) return this.collectionInternal(id) ? this.resolveCollection(id) : null;
    [playlist.trackIds[index], playlist.trackIds[target]] = [playlist.trackIds[target], playlist.trackIds[index]];
    this.saveSettings();
    this.emitRefresh(['home', 'playlists', 'tracks']);
    return this.resolveCollection(id);
  }

  deletePlaylist(id) {
    const index = this.settings.playlists.findIndex((item) => item.id === id);
    if (index < 0) throw new AppError('playlist_not_found', '找不到这个歌单', 404);
    this.settings.playlists.splice(index, 1);
    this.saveSettings();
    if (this.ui.collectionId === id) this.ui.collectionId = null;
    this.emitRefresh(['home', 'playlists', 'tracks']);
    return { ok: true, id };
  }

  addToPlaylist(playlistId, trackId) {
    const playlist = this.settings.playlists.find((item) => item.id === playlistId);
    if (!playlist) throw new AppError('playlist_not_found', '找不到这个歌单', 404);
    const track = this.lookupTrack(trackId);
    if (!track) throw new AppError('track_not_found', '找不到这首歌', 404);
    if (!playlist.trackIds.includes(trackId)) playlist.trackIds.push(trackId);
    this.saveSettings();
    this.emitRefresh(['home', 'playlists', 'tracks']);
    return { ok: true, playlistId, trackId };
  }

  removeFromPlaylist(playlistId, trackId) {
    const playlist = this.settings.playlists.find((item) => item.id === playlistId);
    if (!playlist) throw new AppError('playlist_not_found', '找不到这个歌单', 404);
    playlist.trackIds = playlist.trackIds.filter((id) => id !== trackId);
    this.saveSettings();
    this.emitRefresh(['home', 'playlists', 'tracks']);
    return { ok: true, playlistId, trackId };
  }

  async getTrackCover(id) {
    const track = this.lookupTrack(id);
    if (!track) return null;
    if (track.source === 'online') {
      const file = ensureInside(this.dataDir, track.coverRel);
      if (!file || !fs.existsSync(file)) return null;
      return { file, mime: mimeForImage(file) };
    }
    const cover = this.localCoverFor(track);
    if (!cover) return null;
    const file = ensureInside(this.dataDir, cover.file);
    if (!file || !fs.existsSync(file)) return null;
    return { file, mime: cover.mime || mimeForImage(file) };
  }

  async getLyrics(id) {
    const track = this.lookupTrack(id);
    if (!track) throw new AppError('track_not_found', '找不到这首歌', 404);
    if (track.source === 'online') {
      return { available: false, synced: false, source: 'none', provider: '', lines: [] };
    }
    const selected = this.pickLyrics(track);
    let relative = '';
    if (selected.available) {
      if (track.localLyrics?.available && selected.source === track.localLyrics.source) relative = track.localLyricsFile;
      else if (track.matchedLyrics?.available) relative = track.matchedLyricsFile;
      if (!relative) {
        // Same source name can appear in both (e.g. "embedded"); choose the file
        // that exists and matches the selected summary's synced flag.
        for (const candidate of [track.localLyricsFile, track.matchedLyricsFile]) {
          if (!candidate) continue;
          const resolved = ensureInside(this.dataDir, candidate);
          if (resolved && fs.existsSync(resolved)) {
            try {
              const doc = JSON.parse(fs.readFileSync(resolved, 'utf8'));
              if (Boolean(doc.synced) === Boolean(selected.synced)) {
                relative = candidate;
                break;
              }
            } catch {
              // fall through
            }
          }
        }
      }
    }
    if (!relative) return { available: false, synced: false, source: 'none', provider: '', lines: [] };
    const file = ensureInside(this.dataDir, relative);
    if (!file) return { available: false, synced: false, source: 'none', provider: '', lines: [] };
    try {
      const doc = JSON.parse(await fsp.readFile(file, 'utf8'));
      return {
        available: Array.isArray(doc.lines) && doc.lines.length > 0,
        synced: Boolean(doc.synced),
        source: doc.source || selected.source || 'none',
        provider: selected.source === 'netease' ? 'NetEase Cloud Music' : selected.source === 'lrclib' ? 'LRCLIB' : selected.source === 'sidecar' ? '同名 LRC' : selected.source === 'embedded' ? '内嵌歌词' : '',
        lines: Array.isArray(doc.lines) ? doc.lines : [],
      };
    } catch {
      return { available: false, synced: false, source: 'none', provider: '', lines: [] };
    }
  }

  // ---------------------------------------------------------------------------
  // Bootstrap/state for the renderer and CLI
  // ---------------------------------------------------------------------------

  async getBootstrap() {
    return {
      app: { id: APP_ID, name: 'Lilt', version: '0.2.0' },
      settings: {
        libraryDir: this.settings.libraryDir,
        luaEnabled: this.settings.luaEnabled,
        volume: this.settings.volume,
        mode: this.mode,
        lyricsSize: this.settings.appearance?.lyricsSize || 'standard',
      },
      lua: this.luaSummary(),
      playback: this.publicPlayback(),
      home: this.getHome(),
      search: this.publicSearchResult(),
      view: this.ui.view,
      collectionId: this.ui.collectionId,
      albumId: this.ui.albumId || null,
      artistId: this.ui.artistId || null,
      section: this.ui.section || '',
      revision: this.revision,
    };
  }

  getState() {
    const local = this.getLocalPublic();
    const playback = this.publicPlayback();
    const search = this.publicSearchResult();
    const online = this.getOnlinePlaylistTracks();
    return {
      revision: this.revision,
      values: {
        lilt: {
          version: '0.2.0',
          local,
          local_count: local.length,
          online_count: online.length,
          scanning: this.scanState.scanning,
          scan_done: this.scanState.done,
          scan_total: this.scanState.total,
          scan_error: this.scanState.error,
          folder: this.settings.libraryDir,
          current: playback.current,
          current_id: playback.currentId ?? '',
          playing: playback.playing,
          desired_playing: playback.desiredPlaying,
          waiting_for_ui: playback.waitingForUi,
          queue: playback.queue,
          queue_ids: playback.queueIds,
          queue_at: playback.queueAt,
          mode: this.mode,
          progress: playback.progress,
          position_ms: playback.positionMs,
          duration_ms: playback.durationMs,
          playback_error: playback.error || '',
          volume: this.settings.volume,
          favorite_ids: [...this.settings.favorites],
          current_favorite: playback.currentId ? this.settings.favorites.includes(playback.currentId) : false,
          history: this.getHistoryPublic(),
          page: this.ui.view,
          collection_id: this.ui.collectionId || '',
          likes: this.settings.favorites.length,
          auto_matching: this.settings.luaEnabled && this.enrichmentState.running,
          match_done: this.enrichmentState.done,
          match_total: this.enrichmentState.total,
          match_current: this.enrichmentState.currentTitle,
          match_errors: this.enrichmentState.errors,
        },
        lua: {
          enabled: this.settings.luaEnabled,
          loading: this.onlineLoading,
          error: this.onlineError,
          fetched_at: this.onlineFetchedAt,
          source: ONLINE_SOURCE,
          playlists: this.settings.luaEnabled ? this.onlinePlaylists.map((item) => this.publicOnlinePlaylist(item)) : [],
          enrichment: this.settings.luaEnabled ? { ...this.enrichmentState } : { running: false, done: 0, total: 0, currentTitle: '', errors: 0 },
        },
        library: {
          folder: this.settings.libraryDir,
          local_count: local.length,
          online_count: online.length,
          albums: this.groupAlbums().length,
          playlists: this.settings.playlists.map((item) => ({ id: item.id, name: item.name, count: item.trackIds.length })),
        },
        search: {
          query: search.query,
          loading: search.loading,
          local_count: search.localCount,
          local: search.local,
          online_count: search.onlineCount,
          online: search.online,
          results: search.results,
          albums: search.albums,
          online_albums: search.onlineAlbums,
          artists: search.artists,
          online_artists: search.onlineArtists,
          album_count: search.albumCount,
          artist_count: search.artistCount,
          sources: search.sources,
          online_error: search.onlineError,
          history: [...this.settings.searchHistory],
        },
        settings: this.getSettingsObject(),
        ui: {
          view: this.ui.view,
          collection_id: this.ui.collectionId || '',
          album_id: this.ui.albumId || '',
          artist_id: this.ui.artistId || '',
          section: this.ui.section || '',
          controls: this.ui.controls.length,
          connected: this.isUiConnected(),
          last_seen_at: this.ui.lastSeenAt,
        },
      },
    };
  }

  dispose() {
    this.disposed = true;
    this.networkEpoch++;
    this.networkAbort.abort();
    this.persistPlayback(true);
    this.saveLibrary();
    this.saveOnlineCache();
  }
}

function mimeForImage(file) {
  const ext = path.extname(file).toLowerCase();
  if (ext === '.png') return 'image/png';
  if (ext === '.webp') return 'image/webp';
  if (ext === '.gif') return 'image/gif';
  return 'image/jpeg';
}
