import { icon } from './icons.js';
import { applyPalette, fallbackPalette, hashHue, paletteFromCover } from './theme.js';

/* ------------------------------------------------------------------------- */
/* State                                                                      */
/* ------------------------------------------------------------------------- */

const S = {
  loaded: false,
  loadError: '',
  settings: null,
  settingsObject: null,
  settingsSection: null,
  lua: null,
  home: null,
  albums: [],
  artists: [],
  album: null,
  albumId: null,
  albumLoading: false,
  albumError: '',
  artistDetail: null,
  artistId: null,
  artistLoading: false,
  artistError: '',
  search: {
    query: '',
    loading: false,
    local: [],
    online: [],
    localCount: 0,
    onlineCount: 0,
    albums: [],
    onlineAlbums: [],
    artists: [],
    onlineArtists: [],
    albumCount: 0,
    artistCount: 0,
    sources: [],
    onlineError: '',
  },
  searchDraft: '',
  searchTimer: null,
  searchCategory: 'songs',
  searchSource: 'all',
  allTracks: [],
  byId: new Map(),
  playback: {
    currentId: null,
    current: null,
    queue: [],
    queueIds: [],
    queueAt: -1,
    mode: 'loop',
    playing: false,
    desiredPlaying: false,
    positionSec: 0,
    durationMs: 0,
    durationLabel: '0:00',
    positionLabel: '0:00',
    volume: 72,
    playNonce: 0,
    seekNonce: 0,
    error: '',
  },
  view: 'home',
  collectionId: null,
  collection: null,
  collectionLoading: false,
  collectionError: '',
  backStack: [],
  libraryFilter: 'all',
  libraryTab: 'local',
  librarySort: 'title',
  libraryLimit: 80,
  favorites: [],
  homeFeature: 0,
  homeFeaturePinned: false,
  folderDraft: '',
  playlistDraft: '',
  playlistDraftDescription: '',
  queueSortChoice: '',
  modal: null,
  queueOpen: false,
  toastTimer: null,
  lyrics: new Map(),
  lyricLoading: new Set(),
  lyricDoc: null,
  activeLyric: -2,
  palette: null,
  themeKey: '',
  themeSeq: 0,
  audio: null,
  audioTrackId: null,
  audioLoaded: false,
  pendingStartAt: null,
  lastSeekNonce: 0,
  lastPlayNonce: 0,
  audioErrorReported: false,
  lastReportAt: 0,
  controlsSignature: '',
  controlsScheduled: false,
  refreshScopes: new Set(),
  refreshTimer: null,
  refreshing: false,
  refreshAgain: false,
  eventSource: null,
  heartbeat: null,
  serverStopped: false,
  lastFocusBeforeModal: null,
};

const viewRoot = document.getElementById('view-root');
const sidebarEl = document.getElementById('sidebar');
const topbarEl = document.getElementById('topbar');
const dockEl = document.getElementById('player-dock');
const overlayEl = document.getElementById('overlay-root');
const toastEl = document.getElementById('toast-root');
const audioEl = document.getElementById('audio');
S.audio = audioEl;

/* ------------------------------------------------------------------------- */
/* Small helpers                                                              */
/* ------------------------------------------------------------------------- */

const esc = (value) =>
  String(value ?? '').replace(/[&<>"']/g, (char) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[char]);

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));

function initialOf(text) {
  const clean = String(text ?? '').replace(/^[\s\d.()（）【】\[\]-]+/, '').trim();
  return clean ? Array.from(clean)[0].toUpperCase() : '♪';
}

function fmtTime(seconds) {
  if (!Number.isFinite(Number(seconds)) || Number(seconds) < 0) return '0:00';
  const total = Math.floor(Number(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}

function cover(url, seed, alt = '', extraClass = '') {
  const label = alt || `${seed || 'Sulafat'} 的封面`;
  if (url) {
    return `<img class="cover-img ${extraClass}" src="${esc(url)}" alt="${esc(label)}" data-cover-seed="${esc(seed || label)}" loading="lazy" draggable="false">`;
  }
  return `<div class="cover-img cover-fallback ${extraClass}" style="--fallback-hue:${hashHue(seed || label)}" role="img" aria-label="${esc(label)}"><span>${esc(initialOf(seed || label))}</span></div>`;
}

function trackCover(track, extraClass = '') {
  return cover(track?.cover, track?.title || track?.album || 'lilt', `${track?.title || '歌曲'} 的封面`, extraClass);
}

function eqHtml(playing = true, extraClass = '') {
  return `<span class="eq ${playing ? '' : 'is-paused'} ${extraClass}" aria-hidden="true"><i></i><i></i><i></i><i></i></span>`;
}

function lyricsShort(track) {
  if (!track?.lyrics?.available) return '';
  if (track.lyrics.synced) return track.lyrics.source === 'sidecar' ? 'LRC 同步' : track.lyrics.source === 'embedded' ? '内嵌同步' : '同步歌词';
  return '歌词';
}

function trackTags(track) {
  const tags = [];
  if (track.source === 'online') {
    tags.push('<span class="tag tag-online">Lua 试听</span>');
    if (track.genre) tags.push(`<span class="tag tag-muted">${esc(track.genre)}</span>`);
    return tags.join('');
  }
  tags.push(`<span class="tag">${esc(String(track.format || '本地').toUpperCase())}</span>`);
  const lyric = lyricsShort(track);
  if (lyric) tags.push(`<span class="tag tag-accent" title="${esc(track.lyrics.source || '')}">${esc(lyric)}</span>`);
  else if (track.enrichment?.state === 'matched') tags.push('<span class="tag tag-muted">已匹配音源</span>');
  return tags.join('');
}

function lyricsProviderLabel(doc) {
  if (!doc) return '';
  const source = doc.source || 'none';
  const name =
    doc.provider ||
    (source === 'sidecar' ? '同名 LRC' : source === 'embedded' ? '内嵌歌词' : source === 'netease' ? 'NetEase Cloud Music' : source === 'lrclib' ? 'LRCLIB' : '本地歌词');
  if (source === 'none') return '暂无歌词';
  return `${name} · ${doc.synced ? '逐行同步' : '未同步'}`;
}

function errorMessage(error) {
  return error?.message || String(error || '操作失败');
}

async function api(path, options = {}) {
  const init = { method: options.method || 'GET' };
  if (options.body !== undefined) {
    init.headers = { 'Content-Type': 'application/json' };
    init.body = JSON.stringify(options.body);
  }
  let response;
  try {
    response = await fetch(path, init);
  } catch {
    throw new Error('本地服务连接中断，请确认 Sulafat 仍在运行');
  }
  let data = null;
  try {
    data = await response.json();
  } catch {
    data = null;
  }
  if (!response.ok) {
    const error = new Error(data?.error?.message || `请求失败（HTTP ${response.status}）`);
    error.code = data?.error?.code || 'request_failed';
    throw error;
  }
  return data;
}

/* ------------------------------------------------------------------------- */
/* Data loading and refresh                                                   */
/* ------------------------------------------------------------------------- */

function rememberTracks(tracks) {
  for (const track of tracks || []) {
    if (track?.id) S.byId.set(track.id, track);
  }
}

function setAllTracks(tracks) {
  S.allTracks = Array.isArray(tracks) ? tracks : [];
  S.byId = new Map(S.allTracks.map((track) => [track.id, track]));
  rememberTracks([S.playback.current, ...(S.playback.queue || []), ...S.search.local, ...S.search.online]);
  if (S.collection?.tracks) rememberTracks(S.collection.tracks);
}

function getTrack(id) {
  return S.byId.get(id) || null;
}

function applyAppearance(settings) {
  const size = ['standard', 'large', 'xlarge'].includes(settings?.lyricsSize) ? settings.lyricsSize : 'standard';
  document.documentElement.dataset.lyricsSize = size;
}

function applyBootstrap(bootstrap, initial = false) {
  S.settings = bootstrap.settings;
  applyAppearance(bootstrap.settings);
  S.lua = bootstrap.lua;
  S.home = bootstrap.home;
  S.favorites = bootstrap.home?.userPlaylists || [];
  if (initial) {
    const restorable = ['home', 'search', 'library', 'favorites', 'settings', 'now', 'collection', 'album', 'artist'];
    S.view = restorable.includes(bootstrap.view) ? bootstrap.view : 'home';
    S.collectionId = S.view === 'collection' ? bootstrap.collectionId || null : null;
    S.albumId = S.view === 'album' ? bootstrap.albumId || null : null;
    S.artistId = S.view === 'artist' ? bootstrap.artistId || null : null;
    if (S.view === 'collection' && !S.collectionId) S.view = 'home';
    if (S.view === 'album' && !S.albumId) S.view = 'home';
    if (S.view === 'artist' && !S.artistId) S.view = 'home';
    S.settingsSection = S.view === 'settings' && bootstrap.section ? bootstrap.section : null;
    S.libraryTab = S.settings?.luaEnabled ? 'local' : 'local';
    S.folderDraft = bootstrap.settings.libraryDir || '';
  }
  S.playback.mode = bootstrap.playback.mode;
  S.playback.volume = bootstrap.playback.volume;
  const searchFocused = document.activeElement?.dataset?.input === 'search';
  const previousServerQuery = S.search.query;
  const serverQuery = bootstrap.search?.query || '';
  S.search = bootstrap.search || S.search;
  if (serverQuery !== previousServerQuery) {
    S.searchSource = 'all';
    if (initial || S.searchCategory !== 'songs') S.searchCategory = 'songs';
  }
  if (!searchFocused || (serverQuery && serverQuery !== previousServerQuery)) {
    S.searchDraft = serverQuery;
  }
  const folderFocused = document.activeElement?.dataset?.input === 'folder';
  if (!folderFocused && !initial) {
    // Preserve an unsaved draft only while the field has focus; otherwise
    // reflect the folder that is actually in use.
    S.folderDraft = bootstrap.settings.libraryDir || '';
  }
}

async function loadData(scopes, initial = false) {
  const set = new Set(scopes?.length ? scopes : ['all']);
  const needTracks = initial || ['all', 'tracks', 'library', 'favorites', 'playlists', 'online'].some((scope) => set.has(scope));
  const needObjects = initial || ['all', 'tracks', 'library', 'favorites', 'playlists', 'online', 'albums', 'artists'].some((scope) => set.has(scope));
  const [bootstrap, settingsResponse, trackResponse, albumsResponse, artistsResponse] = await Promise.all([
    api('/api/bootstrap'),
    api('/api/settings'),
    needTracks ? api('/api/tracks?scope=all') : Promise.resolve(null),
    needObjects ? api('/api/albums') : Promise.resolve(null),
    needObjects ? api('/api/artists') : Promise.resolve(null),
  ]);
  applyBootstrap(bootstrap, initial);
  S.settingsObject = settingsResponse;
  if (trackResponse) setAllTracks(trackResponse.tracks);
  if (albumsResponse) S.albums = albumsResponse.albums || [];
  if (artistsResponse) S.artists = artistsResponse.artists || [];
  if (initial && S.view === 'collection') S.collectionId = bootstrap.collectionId || null;
  if ((initial || S.view === 'collection') && S.collectionId) await loadCollection(S.collectionId, { silent: true });
  if (S.view === 'album' && S.albumId) await loadAlbum(S.albumId, { silent: true });
  if (S.view === 'artist' && S.artistId) await loadArtist(S.artistId, { silent: true });
  if (initial) {
    const firstQuery = S.search.query || '';
    if (!firstQuery) {
      S.search = { ...S.search, local: [], online: [] };
    }
  }
  rememberTracks([bootstrap.playback.current, ...(bootstrap.playback.queue || []), ...(bootstrap.search?.local || []), ...(bootstrap.search?.online || [])]);
  if (initial) S.loaded = true;
  applyPlayback(bootstrap.playback);
  await updateThemeForContext();
}

function scheduleRefresh(scopes) {
  for (const scope of scopes || ['all']) S.refreshScopes.add(scope);
  clearTimeout(S.refreshTimer);
  S.refreshTimer = setTimeout(() => flushRefresh(), 65);
}

async function flushRefresh() {
  if (S.refreshing) {
    S.refreshAgain = true;
    return;
  }
  if (!S.refreshScopes.size) return;
  const scopes = [...S.refreshScopes];
  S.refreshScopes.clear();
  S.refreshing = true;
  try {
    await loadData(scopes);
    renderAll();
  } catch (error) {
    if (!S.serverStopped) console.warn('refresh failed', error);
  } finally {
    S.refreshing = false;
    if (S.refreshAgain) {
      S.refreshAgain = false;
      flushRefresh();
    }
  }
}

async function loadCollection(id, options = {}) {
  if (!id) return false;
  S.collectionLoading = true;
  if (!options.silent) S.collectionError = '';
  try {
    const data = await api(`/api/collection/${encodeURIComponent(id)}`);
    if (S.collectionId !== id) return false;
    S.collection = data;
    rememberTracks(data.tracks);
    S.collectionError = '';
    S.collectionLoading = false;
    if (options.render && S.view === 'collection') {
      updateThemeForContext();
      renderAll();
      syncControls();
    }
    return true;
  } catch (error) {
    if (S.collectionId !== id) return false;
    S.collectionLoading = false;
    if (!options.silent) {
      S.collection = null;
      S.collectionError = errorMessage(error);
      if (options.render && S.view === 'collection') {
        renderAll();
        syncControls();
      }
    }
    return false;
  }
}

/* ------------------------------------------------------------------------- */
/* Album-driven theme                                                         */
/* ------------------------------------------------------------------------- */

function getFeatures() {
  return S.home?.features || [];
}

function heroIndex() {
  const features = getFeatures();
  if (!features.length) return -1;
  if (S.homeFeaturePinned) return ((S.homeFeature % features.length) + features.length) % features.length;
  const current = S.playback.current;
  if (current) {
    const byTrack = features.findIndex((feature) => feature.track?.id === current.id);
    if (byTrack >= 0) return byTrack;
    const byAlbum = features.findIndex(
      (feature) =>
        feature.kind === 'album' &&
        feature.title === (current.album || current.title) &&
        (feature.artist === current.albumArtist || feature.artist === current.artist),
    );
    if (byAlbum >= 0) return byAlbum;
  }
  return ((S.homeFeature % features.length) + features.length) % features.length;
}

function heroFeature() {
  const features = getFeatures();
  const index = heroIndex();
  return index >= 0 ? features[index] : null;
}

function themeTrackForView() {
  const current = S.playback.current;
  if (S.view === 'now') return current || heroFeature()?.track || null;
  if (S.view === 'home') return heroFeature()?.track || current || null;
  if (current) return current;
  if (S.view === 'collection' && S.collection?.tracks?.length) {
    return S.collection.tracks.find((track) => track.cover) || S.collection.tracks[0];
  }
  if (S.view === 'album' && S.album?.tracks?.length) {
    return S.album.tracks.find((track) => track.cover) || S.album.tracks[0];
  }
  if (S.view === 'artist' && S.artistDetail?.tracks?.length) {
    return S.artistDetail.tracks.find((track) => track.cover) || S.artistDetail.tracks[0];
  }
  if (S.view === 'search') {
    return S.search.local.find((track) => track.cover) || S.search.online.find((track) => track.cover) || heroFeature()?.track || null;
  }
  return heroFeature()?.track || S.allTracks.find((track) => track.cover) || null;
}

async function updateThemeForContext() {
  const track = themeTrackForView();
  const key = `${track?.id || 'lilt'}|${track?.cover || 'none'}`;
  if (key === S.themeKey) return;
  S.themeKey = key;
  const sequence = ++S.themeSeq;
  const palette = track?.cover
    ? await paletteFromCover(track.cover, track.album || track.title || 'lilt')
    : fallbackPalette(track?.album || track?.title || 'lilt');
  if (sequence !== S.themeSeq) return;
  S.palette = palette;
  applyPalette(palette);
  refreshAccentWidgets();
}

function refreshAccentWidgets() {
  const swatches = document.getElementById('theme-swatches');
  if (swatches && S.palette) {
    swatches.innerHTML = S.palette.swatches.map((color) => `<span class="swatch" style="background:${esc(color)}"></span>`).join('');
  }
  const source = document.getElementById('theme-source');
  if (source && S.palette) {
    source.textContent =
      S.palette.source === 'cover'
        ? `取自《${themeTrackForView()?.album || themeTrackForView()?.title || '当前专辑'}》的封面`
        : '封面为单色或缺失，强调色由专辑名称稳定派生';
  }
  const dot = document.getElementById('dock-accent-dot');
  if (dot && S.palette) dot.style.background = S.palette.accentBright;
}

/* ------------------------------------------------------------------------- */
/* Playback and audio                                                         */
/* ------------------------------------------------------------------------- */

function audioFailureMessage() {
  const code = S.audio.error?.code;
  if (code === 2) return '读取音频失败，请检查文件或网络';
  if (code === 3) return '音频解码失败，文件可能损坏或格式不受支持';
  if (code === 4) return '当前音频格式无法在播放器中解码';
  return '这首歌暂时无法播放';
}

function reportAudioError(message) {
  if (S.audioErrorReported) return;
  S.audioErrorReported = true;
  const trackId = S.audioTrackId;
  if (!trackId || trackId !== S.playback.currentId) return;
  S.playback.playing = false;
  S.playback.error = message;
  showToast(message, 'error', 4500);
  fetch('/api/playback/report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ trackId, error: message }),
  }).catch(() => {});
}

function handlePlayRejection(error) {
  if (!S.audioTrackId) return;
  if (error?.name === 'AbortError') return;
  let message = error?.message || '无法开始播放';
  if (error?.name === 'NotAllowedError') message = '浏览器阻止了自动播放，请点击播放按钮再试一次';
  if (error?.name === 'NotSupportedError') message = '当前音频格式或来源无法播放';
  reportAudioError(message);
}

function applyAudioSeek(positionSec) {
  if (!S.audioTrackId) return;
  if (!S.audioLoaded) {
    S.pendingStartAt = positionSec;
    return;
  }
  const knownDuration = S.audio.duration && Number.isFinite(S.audio.duration) ? S.audio.duration : (S.playback.durationMs || 0) / 1000;
  const target = clamp(positionSec, 0, Math.max(0, knownDuration - 0.04));
  try {
    S.audio.currentTime = target;
  } catch {
    S.pendingStartAt = positionSec;
  }
  if (S.playback.desiredPlaying && S.audio.paused) S.audio.play().catch(handlePlayRejection);
}

function applyPlayback(playback) {
  if (!playback) return;
  const previous = S.playback;
  const wasCurrent = previous.currentId;
  const queueSignature = (playback.queueIds || []).join('|');
  if (S.lastQueueSignature !== undefined && S.lastQueueSignature !== queueSignature) S.queueSortChoice = '';
  S.lastQueueSignature = queueSignature;
  const position = clamp(Number(playback.positionSec) || 0, 0, Math.max(0, (playback.durationMs || 0) / 1000));
  S.playback = {
    ...playback,
    positionSec: position,
    playing: Boolean(playback.playing),
    durationLabel: playback.durationLabel || fmtTime((playback.durationMs || 0) / 1000),
    positionLabel: fmtTime(position),
  };
  rememberTracks([playback.current, ...(playback.queue || [])]);
  S.audio.volume = clamp((Number(playback.volume) || 0) / 100, 0, 1);
  S.audio.muted = Number(playback.volume) === 0;
  if (wasCurrent !== playback.currentId) {
    S.homeFeaturePinned = false;
    S.activeLyric = -2;
    S.lyricDoc = null;
    S.audioErrorReported = false;
    if (playback.currentId) loadLyrics(playback.currentId);
  }
  if (!playback.currentId) {
    if (S.audioTrackId) {
      S.audio.pause();
      S.audio.removeAttribute('src');
      S.audio.load();
    }
    S.audioTrackId = null;
    S.audioLoaded = false;
    S.pendingStartAt = null;
    S.lastSeekNonce = playback.seekNonce;
    S.lastPlayNonce = playback.playNonce;
  } else if (S.audioTrackId !== playback.currentId) {
    S.audioTrackId = playback.currentId;
    S.audio.pause();
    S.audio.src = `/api/tracks/${encodeURIComponent(playback.currentId)}/stream`;
    S.audio.load();
    S.audioLoaded = false;
    S.pendingStartAt = position;
    S.lastSeekNonce = playback.seekNonce;
    S.lastPlayNonce = playback.playNonce;
    S.audioErrorReported = false;
  } else {
    if (Number(playback.seekNonce) !== Number(S.lastSeekNonce)) {
      S.lastSeekNonce = playback.seekNonce;
      applyAudioSeek(position);
    } else if (S.audioLoaded) {
      const drift = Math.abs((S.audio.currentTime || 0) - position);
      if (drift > 0.9 && !S.audio.paused) applyAudioSeek(position);
    }
    S.lastPlayNonce = playback.playNonce;
    if (S.audioLoaded) {
      if (playback.desiredPlaying && S.audio.paused) S.audio.play().catch(handlePlayRejection);
      else if (!playback.desiredPlaying && !S.audio.paused) S.audio.pause();
    }
  }
  updateMediaSession();
  updateThemeForContext();
}

function sendPlaybackReport(force = false) {
  if (!S.audio || !S.audioTrackId || S.audioTrackId !== S.playback.currentId) return;
  const now = Date.now();
  if (!force && now - S.lastReportAt < 430) return;
  S.lastReportAt = now;
  const playing = !S.audio.paused && !S.audio.ended && S.audio.readyState >= 2;
  fetch('/api/playback/report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      trackId: S.audioTrackId,
      positionSec: Number.isFinite(S.audio.currentTime) ? S.audio.currentTime : S.playback.positionSec,
      playing,
    }),
  }).catch(() => {});
}

async function loadLyrics(trackId) {
  if (!trackId || S.lyrics.has(trackId) || S.lyricLoading.has(trackId)) return;
  S.lyricLoading.add(trackId);
  try {
    const documentData = await api(`/api/tracks/${encodeURIComponent(trackId)}/lyrics`);
    S.lyrics.set(trackId, documentData);
    if (S.playback.currentId === trackId) {
      S.lyricDoc = documentData;
      if (S.view === 'now') {
        renderView();
        syncControls();
      }
    }
  } catch {
    if (S.playback.currentId === trackId) {
      S.lyricDoc = { available: false, synced: false, source: 'none', provider: '', lines: [] };
      if (S.view === 'now') renderView();
    }
  } finally {
    S.lyricLoading.delete(trackId);
  }
}

function currentLyricsDoc() {
  const id = S.playback.currentId;
  return id ? S.lyrics.get(id) || null : null;
}

function currentPositionMs() {
  if (S.audio && S.audioTrackId === S.playback.currentId && S.audioLoaded && Number.isFinite(S.audio.currentTime)) {
    return S.audio.currentTime * 1000;
  }
  return (S.playback.positionSec || 0) * 1000;
}

function activeLyricIndex(doc, positionMs) {
  if (!doc?.synced || !Array.isArray(doc.lines) || !doc.lines.length) return -1;
  let low = 0;
  let high = doc.lines.length - 1;
  let found = -1;
  while (low <= high) {
    const mid = (low + high) >> 1;
    if (Number(doc.lines[mid].timeMs) <= positionMs) {
      found = mid;
      low = mid + 1;
    } else high = mid - 1;
  }
  return found;
}

function updateProgressDom() {
  const percent = S.playback.durationMs ? clamp((currentPositionMs() / S.playback.durationMs) * 100, 0, 100) : 0;
  document.querySelectorAll('[data-elapsed-label]').forEach((node) => {
    node.textContent = fmtTime(currentPositionMs() / 1000);
  });
  document.querySelectorAll('[data-total-label]').forEach((node) => {
    node.textContent = fmtTime((S.playback.durationMs || 0) / 1000);
  });
  if (!S.seekingProgress) {
    document.querySelectorAll('[data-progress-range]').forEach((range) => {
      range.value = String(percent);
      range.style.setProperty('--fill', `${percent}%`);
    });
  }
}

function updateLyricsHighlight(scroll = true) {
  if (S.view !== 'now') return;
  const doc = S.lyricDoc || currentLyricsDoc();
  if (!doc?.available || !doc.synced) return;
  const position = currentPositionMs();
  const active = activeLyricIndex(doc, position);
  if (active === S.activeLyric) {
    if (scroll) maybeScrollActiveLyric(false);
    return;
  }
  S.activeLyric = active;
  const lines = document.querySelectorAll('.lyrics-scroll .lyric-line');
  lines.forEach((element, index) => {
    const distance = Math.abs(index - active);
    element.classList.toggle('is-active', index === active);
    element.classList.toggle('is-near', distance === 1);
    element.classList.toggle('is-far', distance > 2 && index !== active);
    if (index === active) element.setAttribute('aria-current', 'true');
    else element.removeAttribute('aria-current');
  });
  if (active >= 0) maybeScrollActiveLyric(true);
}

function maybeScrollActiveLyric(smooth = true) {
  const container = document.getElementById('lyrics-scroll');
  const active = container?.querySelector('.lyric-line.is-active');
  if (!container || !active) return;
  const target = active.offsetTop - container.clientHeight * 0.42 + active.clientHeight / 2;
  const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
  container.scrollTo({ top: Math.max(0, target), behavior: smooth && !reduced ? 'smooth' : 'auto' });
}

function updateMediaSession() {
  if (!('mediaSession' in navigator)) return;
  try {
    const current = S.playback.current;
    if (!current) {
      navigator.mediaSession.metadata = null;
      return;
    }
    navigator.mediaSession.metadata = new MediaMetadata({
      title: current.title,
      artist: current.artist,
      album: current.album || '',
      artwork: current.cover ? [{ src: new URL(current.cover, location.origin).href, sizes: '512x512', type: 'image/jpeg' }] : [],
    });
  } catch {
    // Media Session is an optional OS integration.
  }
}

function bindAudioEvents() {
  audioEl.addEventListener('loadedmetadata', () => {
    S.audioLoaded = true;
    if (S.pendingStartAt !== null) {
      applyAudioSeek(S.pendingStartAt);
      S.pendingStartAt = null;
    }
    if (S.audioTrackId === S.playback.currentId && S.playback.desiredPlaying && audioEl.paused) {
      audioEl.play().catch(handlePlayRejection);
    }
    updateProgressDom();
  });
  audioEl.addEventListener('play', () => {
    if (S.audioTrackId !== S.playback.currentId) return;
    S.playback.playing = true;
    S.playback.error = '';
    sendPlaybackReport(true);
    renderDock();
    markCurrentRows();
    renderOverlaysIfQueue();
    syncControls();
  });
  audioEl.addEventListener('pause', () => {
    if (S.audioTrackId !== S.playback.currentId || audioEl.ended) return;
    S.playback.playing = false;
    sendPlaybackReport(true);
    renderDock();
    markCurrentRows();
    renderOverlaysIfQueue();
    syncControls();
  });
  audioEl.addEventListener('timeupdate', () => {
    if (S.audioTrackId !== S.playback.currentId) return;
    S.playback.positionSec = Number.isFinite(audioEl.currentTime) ? audioEl.currentTime : S.playback.positionSec;
    S.playback.playing = !audioEl.paused && !audioEl.ended;
    updateProgressDom();
    updateLyricsHighlight();
    sendPlaybackReport(false);
  });
  audioEl.addEventListener('ended', async () => {
    const trackId = S.audioTrackId;
    if (!trackId || trackId !== S.playback.currentId) return;
    sendPlaybackReport(true);
    try {
      await api('/api/playback/ended', { method: 'POST', body: { trackId } });
    } catch {
      S.playback.playing = false;
      renderDock();
    }
  });
  audioEl.addEventListener('error', () => {
    if (!audioEl.getAttribute('src')) return;
    if (!S.audioTrackId || S.audioTrackId !== S.playback.currentId) return;
    if (S.audio.error?.code === 1) return;
    reportAudioError(audioFailureMessage());
    renderDock();
    syncControls();
  });
  audioEl.addEventListener('volumechange', () => {
    if (S.audioTrackId !== S.playback.currentId) return;
  });

  if ('mediaSession' in navigator) {
    try {
      navigator.mediaSession.setActionHandler('play', () => {
        if (!S.playback.desiredPlaying || !S.playback.playing) togglePlaybackSmart();
      });
      navigator.mediaSession.setActionHandler('pause', () => {
        if (isEffectivelyPlaying()) togglePlaybackSmart();
      });
      navigator.mediaSession.setActionHandler('previoustrack', () => playerCommand('previous-song'));
      navigator.mediaSession.setActionHandler('nexttrack', () => playerCommand('next-song'));
      navigator.mediaSession.setActionHandler('seekto', (details) => {
        if (Number.isFinite(details.seekTime)) seekToSeconds(details.seekTime);
      });
    } catch {
      // Some actions are not supported by every Chromium build.
    }
  }
}

function markCurrentRows() {
  const currentId = S.playback.currentId;
  document.querySelectorAll('.track-row').forEach((row) => {
    const isCurrent = row.dataset.trackId === currentId;
    row.classList.toggle('is-current', isCurrent);
    row.querySelectorAll('.eq').forEach((eq) => eq.classList.toggle('is-paused', !S.playback.playing));
  });
  document.querySelectorAll('.recent-card').forEach((row) => {
    const isCurrent = row.dataset.recentId === currentId;
    row.classList.toggle('is-current', isCurrent);
    row.querySelectorAll('.eq').forEach((eq) => eq.classList.toggle('is-paused', !S.playback.playing));
  });
}

function renderOverlaysIfQueue() {
  if (!S.modal) {
    renderOverlays();
    syncControls();
  }
}

/* ------------------------------------------------------------------------- */
/* Sidebar and topbar                                                         */
/* ------------------------------------------------------------------------- */

function renderSidebar() {
  const home = S.home || {};
  const luaOn = Boolean(S.settings?.luaEnabled);
  const navItems = [
    { view: 'home', label: '主页', icon: 'home' },
    { view: 'search', label: '搜索', icon: 'search' },
    { view: 'library', label: '曲库', icon: 'library' },
    { view: 'favorites', label: '我喜欢', icon: 'heart' },
  ];
  const nav = navItems
    .map((item) => {
      const active =
        S.view === item.view ||
        (item.view === 'library' && ['album', 'artist'].includes(S.view));
      return `<button type="button" class="nav-item ${active ? 'is-active' : ''}" data-action="navigate" data-page="${item.view}" data-control="main.nav.${item.view}" aria-label="${item.label}" ${active ? 'aria-current="page"' : ''}>${icon(item.icon, 19)}<span>${item.label}</span></button>`;
    })
    .join('');

  const userPlaylists = home.userPlaylists || [];
  const onlinePlaylists = luaOn ? home.onlinePlaylists || [] : [];
  let playlistIndex = 0;
  const playlistHtml = [];
  for (const playlist of userPlaylists) {
    const index = playlistIndex++;
    playlistHtml.push(sidePlaylistHtml(playlist, index, false));
  }
  if (luaOn && onlinePlaylists.length) {
    playlistHtml.push(`<div class="side-online-title"><span class="online-dot"></span><span>LUA 在线歌单</span></div>`);
    for (const playlist of onlinePlaylists) {
      const index = playlistIndex++;
      playlistHtml.push(sidePlaylistHtml(playlist, index, true));
    }
  }
  if (!playlistHtml.length) {
    playlistHtml.push(`<div class="side-empty">${luaOn ? 'Lua 音源正在准备在线歌单；也可以点 + 建一张自己的歌单。' : '纯本地模式。点 + 建一张自己的歌单。'}</div>`);
  }
  sidebarEl.innerHTML = `
    <button type="button" class="brand" data-action="navigate" data-page="home" data-control="main.brand" aria-label="Sulafat 主页">
      <span class="brand-mark">${icon('logo', 31)}</span>
      <span class="brand-name">Sulafat</span>
      <span class="brand-version">天琴</span>
    </button>
    <nav class="nav-list" aria-label="主导航">${nav}</nav>
    <div class="side-playlists">
      <div class="side-section-head">
        <span>歌单</span>
        <button type="button" class="side-add" data-action="new-playlist" data-control="main.playlist.new" aria-label="新建歌单">${icon('plus', 16)}</button>
      </div>
      <div class="side-playlist-list">${playlistHtml.join('')}</div>
    </div>
    <div class="side-bottom">
      <button type="button" class="nav-item ${S.view === 'settings' ? 'is-active' : ''}" data-action="navigate" data-page="settings" data-control="main.nav.settings" aria-label="设置" ${S.view === 'settings' ? 'aria-current="page"' : ''}>${icon('settings', 18)}<span>设置</span></button>
      <button type="button" class="profile-card" data-action="navigate" data-page="settings" data-control="main.sidebar.profile" aria-label="本地听众，打开设置">
        <span class="profile-avatar" aria-hidden="true">L</span>
        <span class="profile-copy">
          <span class="profile-name">本地听众</span>
          <span class="profile-sub">${icon(luaOn ? 'online' : 'offline', 12)}${luaOn ? 'Lua 音源在线' : '纯本地模式'}</span>
        </span>
      </button>
    </div>`;
}

function sidePlaylistHtml(playlist, index, online) {
  const active = S.view === 'collection' && S.collectionId === playlist.id;
  const coverHtml = cover(playlist.cover, playlist.name, `${playlist.name} 封面`, 'mini-cover');
  return `<button type="button" class="side-playlist ${active ? 'is-active' : ''}" data-action="open-collection" data-collection="${esc(playlist.id)}" data-control="main.sidebar.playlist.${index}" aria-label="打开歌单 ${esc(playlist.name)}" ${active ? 'aria-current="page"' : ''}>
    ${coverHtml}
    <span class="side-label">${esc(playlist.name)}</span>
    <span class="side-meta">${online ? 'LUA' : `${playlist.count || 0}`}</span>
  </button>`;
}

function renderTopbar() {
  const showBack =
    !['home', 'search', 'library', 'favorites', 'settings'].includes(S.view) ||
    (S.view === 'settings' && Boolean(S.settingsSection));
  if (!showBack) {
    topbarEl.hidden = true;
    topbarEl.innerHTML = '';
    return;
  }
  topbarEl.hidden = false;
  topbarEl.innerHTML = `
    <button type="button" class="topbar-back" data-action="back" data-control="main.top.back" aria-label="返回上一页">${icon('arrowLeft', 18)}</button>
    <span class="topbar-context">Sulafat <span>·</span> 天琴</span>
    <div class="topbar-spacer"></div>`;
}

function searchFormHtml() {
  const draft = S.searchDraft || '';
  return `<form class="search-form page-search-form" role="search" data-form="search">
    <span aria-hidden="true">${icon('search', 20)}</span>
    <input id="search-page-input" type="search" data-input="search" data-control="main.search.input" aria-label="搜索歌曲、歌手、专辑" placeholder="搜索歌曲、歌手、专辑…" value="${esc(draft)}" autocomplete="off" spellcheck="false" />
    <button type="button" class="search-clear" data-action="clear-search" data-control="main.search.clear" aria-label="清除搜索" style="${draft ? '' : 'visibility:hidden'}">${icon('close', 14)}</button>
    <button type="submit" class="btn btn-primary page-search-submit" data-control="main.search.submit" aria-label="提交搜索">${icon('search', 15)} 搜索</button>
  </form>`;
}

/* ------------------------------------------------------------------------- */
/* Home                                                                       */
/* ------------------------------------------------------------------------- */

function renderHero(feature, index, count) {
  if (!feature) return '';
  const art = feature.cover ? `style="background-image:url('${esc(feature.cover)}')"` : '';
  const dots = Array.from({ length: count }, (_, i) => `<span class="hero-progress-dot ${i === index ? 'is-active' : ''}"></span>`).join('');
  return `<section class="hero" aria-label="精选专辑">
    <div class="hero-art" ${art} aria-hidden="true"></div>
    <div class="hero-content">
      <p class="eyebrow">${esc(feature.eyebrow || '本地专辑 · 为你精选')}</p>
      <h1 class="hero-title">${esc(feature.title)}</h1>
      <p class="hero-artist">${esc(feature.artist)}</p>
      <p class="hero-desc">${esc(feature.description || '')}</p>
      <div class="hero-actions">
        <button type="button" class="btn btn-primary btn-lg" data-action="play-collection" data-collection="${esc(feature.collectionId)}" data-control="main.home.hero.play" aria-label="播放专辑 ${esc(feature.title)}">${icon('play', 15)}<span>播放专辑</span></button>
        <button type="button" class="icon-btn" data-action="open-album" data-album="${esc(feature.collectionId)}" data-control="main.home.hero.open" aria-label="查看专辑 ${esc(feature.title)}">${icon('info', 19)}</button>
        <button type="button" class="icon-btn" data-action="shuffle-collection" data-collection="${esc(feature.collectionId)}" data-control="main.home.hero.shuffle" aria-label="随机播放专辑 ${esc(feature.title)}">${icon('shuffle', 18)}</button>
      </div>
    </div>
    <div class="hero-pager" aria-label="精选切换">
      <span>${dots}</span>
      <span class="hero-pager-count">${index + 1} / ${count}</span>
      <button type="button" class="icon-btn" data-action="hero-prev" data-control="main.home.hero.prev" aria-label="上一张精选专辑">${icon('chevronLeft', 17)}</button>
      <button type="button" class="icon-btn" data-action="hero-next" data-control="main.home.hero.next" aria-label="下一张精选专辑">${icon('chevronRight', 17)}</button>
    </div>
  </section>`;
}

function mixCardHtml(collection, prefix, online = false) {
  const coverHtml = cover(collection.cover, collection.name, `${collection.name} 封面`, 'mix-image');
  return `<article class="mix-card">
    <button type="button" class="mix-open" data-action="open-collection" data-collection="${esc(collection.id)}" data-control="${prefix}.${esc(collection.id)}.open" aria-label="打开${online ? '在线歌单' : '歌单'} ${esc(collection.name)}">
      ${coverHtml}
      <span class="mix-badge">${online ? 'LUA 试听' : collection.kind === 'user' ? '我的歌单' : 'LOCAL MIX'}</span>
      <span class="mix-copy">
        <span class="mix-kicker">${esc(collection.subtitle || (online ? '在线音源' : '本地曲库'))}</span>
        <span class="mix-title">${esc(collection.name)}</span>
        <span class="mix-desc">${esc(collection.description || `${collection.count} 首歌曲`)}</span>
      </span>
    </button>
    <button type="button" class="mix-play" data-action="play-collection" data-collection="${esc(collection.id)}" data-control="${prefix}.${esc(collection.id)}.play" aria-label="播放${online ? '在线歌单' : '歌单'} ${esc(collection.name)}">${icon('play', 14)}</button>
  </article>`;
}

function renderHome() {
  const home = S.home;
  if (!home) return `<div class="loading-page"><span class="spinner"></span>正在整理你的曲库…</div>`;
  const luaOn = Boolean(S.settings?.luaEnabled);
  const features = home.features || [];
  const localCount = home.stats?.localCount || 0;
  const scan = home.scanning || {};
  const onlinePlaylists = luaOn ? home.onlinePlaylists || [] : [];
  const empty = !localCount && !features.length && !onlinePlaylists.length;
  if (empty) return renderEmptyLibrary();

  const html = [];
  if (features.length) {
    const index = heroIndex();
    html.push(renderHero(features[index], index, features.length));
  } else {
    html.push(`<div class="page-head"><div class="page-head-copy"><p class="eyebrow">SULAFAT · LOCAL FIRST</p><h1 class="page-title">今天想听什么？</h1><p class="page-subtitle">本地曲库还是空的。先把音乐文件夹交给 Sulafat，或者打开 Lua 音源听一会儿在线试听。</p></div></div>`);
  }

  const localMixes = (home.collections || []).filter((collection) => collection.count > 0);
  html.push(`<section class="home-section">
    <div class="section-head">
      <div class="section-head-copy"><h2 class="section-title">为你推荐</h2><span class="section-note">从本地曲库长出来的私人歌单</span></div>
      <button type="button" class="section-link" data-action="navigate" data-page="library" data-control="main.home.more.mixes" aria-label="打开曲库查看全部歌曲">查看全部 ${icon('chevronRight', 14)}</button>
    </div>
    <div class="mix-grid">${localMixes.slice(0, 5).map((collection) => mixCardHtml(collection, 'main.home.mix', false)).join('')}</div>
  </section>`);

  if (luaOn) {
    let content = '';
    if (onlinePlaylists.length) {
      content = `<div class="mix-grid cols-6">${onlinePlaylists.slice(0, 6).map((collection) => mixCardHtml(collection, 'main.home.online', true)).join('')}</div>`;
    } else if (home.lua?.error) {
      content = `<div class="notice-card"><span>${icon('info', 17)}</span><span>在线音源暂时没有连上：${esc(home.lua.error)}。本地曲库不受影响。</span><button type="button" class="btn" data-action="refresh-online" data-control="main.home.online.retry" aria-label="重试连接 Lua 在线音源">重试</button></div>`;
    } else {
      content = `<div class="notice-card"><span class="spinner"></span><span>正在连接 Lua 音源，收集在线试听歌单…（第一轮会下载封面）</span></div>`;
    }
    html.push(`<section class="home-section">
      <div class="section-head">
        <div class="section-head-copy"><h2 class="section-title">Lua 在线音源</h2><span class="section-note">${onlinePlaylists.length ? `${onlinePlaylists.length} 张试听歌单 · 约 30 秒片段 · 与本地音乐统一搜索` : 'iTunes Preview · 关闭 Lua 后不触网'}</span></div>
        <button type="button" class="section-link" data-action="refresh-online" data-control="main.home.online.refresh" aria-label="刷新在线歌单">${icon('refresh', 13)} 刷新</button>
      </div>
      ${content}
    </section>`);
  } else {
    html.push(`<section class="home-section"><div class="notice-card"><span>${icon('offline', 18)}</span><span><b>纯本地模式。</b> Lua 在线音源已关闭：不请求网络、不显示在线结果，只播放本地文件与内嵌 / 同名封面歌词。</span><button type="button" class="btn" data-action="navigate" data-page="settings" data-control="main.home.open-settings" aria-label="打开设置管理 Lua 音源">在线音源设置</button></div></section>`);
  }

  const recent = home.recent || [];
  html.push(`<section class="home-section">
    <div class="section-head">
      <div class="section-head-copy"><h2 class="section-title">最近播放</h2><span class="section-note">${recent.length ? '回到刚才的声音' : '播放过的歌会留在这一行'}</span></div>
      ${recent.length ? `<button type="button" class="section-link" data-action="navigate" data-page="favorites" data-control="main.home.more.recent" aria-label="去我喜欢查看收藏">我的收藏 ${icon('chevronRight', 14)}</button>` : ''}
    </div>
    ${
      recent.length
        ? `<div class="recent-grid">${recent
            .map((track, index) => {
              const current = S.playback.currentId === track.id;
              return `<article class="recent-card ${current ? 'is-current' : ''}" data-recent-id="${esc(track.id)}">
                <button type="button" class="recent-main" data-action="play-list" data-context="home-recent" data-index="${index}" data-control="main.home.recent.${index}.play" aria-label="播放 ${esc(track.title)} — ${esc(track.artist)}">
                  <span class="recent-cover">${trackCover(track)}</span>
                  <span class="recent-copy"><span class="recent-title">${esc(track.title)}</span><span class="recent-artist">${esc(track.artist)}</span></span>
                </button>
                <span class="recent-eq">${current ? eqHtml(S.playback.playing) : `<button type="button" class="icon-btn track-more" data-action="track-menu" data-track-id="${esc(track.id)}" data-control="main.home.recent.${index}.more" aria-label="更多操作：${esc(track.title)}">${icon('more', 17)}</button>`}</span>
              </article>`;
            })
            .join('')}</div>`
        : `<div class="notice-card"><span>${icon('clock', 17)}</span><span>还没有播放记录。先放一首，让这个房间有点声音。</span><button type="button" class="btn" data-action="play-first-local" data-control="main.home.recent.playfirst" aria-label="播放本地曲库第一首">播放一首</button></div>`
    }
  </section>`);

  if ((home.releaseAlbums || []).length) {
    html.push(`<section class="home-section">
      <div class="section-head"><div class="section-head-copy"><h2 class="section-title"> ${luaOn ? '本地专辑' : '音乐库里的专辑'}</h2><span class="section-note">按封面成组，点击进入整张专辑</span></div></div>
      <div class="album-row">${home.releaseAlbums
        .slice(0, 6)
        .map(
          (album, index) => `<button type="button" class="album-card" data-action="open-album" data-album="${esc(album.id)}" data-control="main.home.album.${index}" aria-label="打开专辑 ${esc(album.name)} — ${esc(album.artist)}">
            <span class="album-cover">${cover(album.cover, album.name, `${album.name} 封面`)}</span>
            <span class="album-card-name">${esc(album.name)}</span>
            <span class="album-card-artist">${esc(album.artist)} · ${album.count || 1} 首</span>
          </button>`,
        )
        .join('')}</div>
    </section>`);
  }

  if (scan.scanning) {
    const percent = scan.total ? Math.round((scan.done / scan.total) * 100) : 0;
    html.push(`<div class="notice-card" style="margin-top:22px"><span class="spinner"></span><span>正在扫描音乐文件夹并读取标签：${scan.done || 0} / ${scan.total || '…'}（${percent}%）</span></div>`);
  }
  const enrich = home.lua?.enrichment || {};
  const enrichNote =
    luaOn && enrich.running
      ? ` · 正在为 ${enrich.done}/${enrich.total} 首本地歌曲补全封面与歌词`
      : luaOn && enrich.total && !enrich.running
        ? ` · 本次补全 ${enrich.done} 首`
        : '';
  html.push(`<div class="home-footnote">
    <span>${localCount} 首本地歌曲 · ${home.stats.localHours || 0} 小时 · ${home.stats.albumCount || 0} 张专辑${enrichNote}</span>
    <span class="inline-note">${icon(luaOn ? 'online' : 'offline', 13)} ${luaOn ? 'Lua 在线音源已连接' : '纯本地模式 · 零网络请求'} <span style="opacity:.45">/</span> AI 可用 <code style="font-family:monospace;font-size:10px">sulafat state</code></span>
  </div>`);
  return `<section class="home-view">${html.join('')}</section>`;
}

function renderEmptyLibrary() {
  const scan = S.home?.scanning;
  if (scan?.scanning) {
    return `<div class="empty-state"><div class="empty-emblem">${icon('folder', 25)}</div><h2>正在认识你的音乐…</h2><p>正在扫描 ${esc(S.settings?.libraryDir || '音乐文件夹')}。首次扫描会在后台读取标签、封面和歌词，你可以先切到别的页面。</p></div>`;
  }
  return `<div class="empty-state">
    <div class="empty-emblem">${icon('music', 26)}</div>
    <h2>把第一首歌放进来</h2>
    <p>Sulafat 的曲库现在是空的。把音乐文件夹设为 <code>Music</code> 或任何装有 FLAC、MP3、M4A、WAV 的文件夹；开启 Lua 后，没有封面的本地歌曲会自动匹配在线封面和同步歌词。</p>
    <div class="empty-actions">
      <button type="button" class="btn btn-primary" data-action="navigate" data-page="settings" data-control="main.empty.settings" aria-label="去设置音乐文件夹">${icon('folder', 16)} 设置音乐文件夹</button>
      <button type="button" class="btn" data-action="open-ai-modal" data-control="main.empty.ai" aria-label="查看 AI 命令行">${icon('sparkles', 15)} 用 AI 来操作</button>
    </div>
  </div>`;
}

/* ------------------------------------------------------------------------- */
/* Track rows                                                                 */
/* ------------------------------------------------------------------------- */

function trackRow(track, index, options) {
  const { context, prefix, fromPlaylist = '' } = options;
  const current = S.playback.currentId === track.id;
  const playing = current && S.playback.playing;
  const likeLabel = track.favorite ? `取消喜欢 ${track.title}` : `喜欢 ${track.title}`;
  const album = track.album || '未知专辑';
  return `<div class="track-row ${current ? 'is-current' : ''}" data-track-id="${esc(track.id)}">
    <div class="track-index">${current ? eqHtml(playing) : String(index + 1).padStart(2, '0')}</div>
    <button type="button" class="track-cover-btn" data-action="play-list" data-context="${context}" data-index="${index}" tabindex="-1" aria-hidden="true">${trackCover(track)}</button>
    <button type="button" class="track-title-btn" data-action="play-list" data-context="${context}" data-index="${index}" data-control="${prefix}.${index}.play" aria-label="播放 ${esc(track.title)} — ${esc(track.artist)}">
      <span class="track-title">${esc(track.title)}</span>
      <span class="track-artist">${esc(track.artist)}</span>
    </button>
    <div class="track-album" title="${esc(album)}">${esc(album)}</div>
    <div class="track-tags">${trackTags(track)}</div>
    <div class="track-duration">${esc(track.duration || fmtTime((track.durationMs || 0) / 1000))}</div>
    <div class="track-actions">
      <button type="button" class="icon-btn track-like ${track.favorite ? 'is-liked' : ''}" data-action="set-favorite" data-track-id="${esc(track.id)}" data-favorite="${track.favorite ? 'false' : 'true'}" data-control="${prefix}.${index}.like" aria-label="${esc(likeLabel)}" aria-pressed="${track.favorite ? 'true' : 'false'}">${icon(track.favorite ? 'heartFilled' : 'heart', 17)}</button>
      <button type="button" class="icon-btn track-more" data-action="track-menu" data-track-id="${esc(track.id)}" ${fromPlaylist ? `data-from-playlist="${esc(fromPlaylist)}"` : ''} data-control="${prefix}.${index}.more" aria-label="更多操作：${esc(track.title)}">${icon('more', 18)}</button>
    </div>
  </div>`;
}

function renderTrackList(tracks, options) {
  if (!tracks.length) return '';
  return `<div class="track-list">${tracks.map((track, index) => trackRow(track, options.startIndex ? options.startIndex + index : index, options)).join('')}</div>`;
}

/* ------------------------------------------------------------------------- */
/* Search                                                                     */
/* ------------------------------------------------------------------------- */

function renderSearchLanding() {
  const home = S.home || {};
  const suggestions = home.suggestions || [];
  const history = home.searchHistory || [];
  const chips = [...new Set([...history, ...suggestions])].filter(Boolean).slice(0, 12);
  return `<section class="search-view">
    <div class="page-head"><div class="page-head-copy"><p class="eyebrow">SEARCH · 一个曲库，两种来源</p><h1 class="page-title">搜索</h1><p class="page-subtitle">本机 FLAC、MP3 和 Lua 音源的在线歌单放在同一个曲库里搜索。关掉 Lua，只留下你的本地音乐。</p></div></div>
    ${searchFormHtml()}
    <div class="search-landing">
      <p class="eyebrow">FIND YOUR NEXT SOUND</p>
      <h2 class="search-landing-title">今天想听<em>什么</em>？</h2>
      <p class="search-landing-copy">在这个搜索页里输入歌名、歌手或专辑。整台播放器只有这一个搜索框；也可以直接对 AI 说：“用 Sulafat 搜一下夜曲，然后放第一首。”</p>
      <div class="suggest-block">
        <div class="suggest-label">${history.length ? '最近搜过 · 从这里继续' : '从曲库里的歌手开始'}</div>
        <div class="suggest-chips">${chips.length
          ? chips.map((value, index) => `<button type="button" class="suggest-chip" data-action="suggestion" data-query="${esc(value)}" data-control="main.search.suggestion.${index}" aria-label="搜索 ${esc(value)}">${icon('search', 13)} ${esc(value)}</button>`).join('')
          : '<span class="section-note">曲库有歌手后，这里会出现快捷搜索。</span>'}</div>
      </div>
    </div>
  </section>`;
}

function renderSearchLegacy() {
  const search = S.search;
  const luaOn = Boolean(S.settings?.luaEnabled);
  if (!search.query) return renderSearchLanding();
  const local = search.local || [];
  const online = search.online || [];
  const total = (search.localCount || 0) + (search.onlineCount || 0);
  const loading = Boolean(search.loading);
  const html = [];
  html.push(`<div class="page-head">
    <div class="page-head-copy"><p class="eyebrow">SEARCH · 曲库搜索</p><h1 class="page-title">“${esc(search.query)}”</h1><p class="page-subtitle">搜索结果来自同一个曲库：先是本机文件，再是 Lua 在线音源。</p></div>
    <div class="page-actions"><button type="button" class="btn btn-ghost" data-action="clear-search" data-control="main.search.reset" aria-label="清除当前搜索">${icon('close', 15)} 清除</button></div>
  </div>`);
  html.push(`<div class="search-summary">
    ${loading ? '<span class="spinner" aria-label="正在搜索"></span>' : ''}
    <span>为 <strong>“${esc(search.query)}”</strong> 找到</span>
    <span><strong>${search.localCount || 0}</strong> 首本地歌曲</span>
    <span class="dot-sep"></span>
    <span><strong>${luaOn ? search.onlineCount || 0 : 0}</strong> 首在线试听</span>
    ${loading ? '<span class="section-note">正在问 Lua 音源…</span>' : `<span class="section-note">显示 ${local.length + online.length} 条 · 输入会自动更新</span>`}
  </div>`);

  html.push(`<section class="result-section">
    <div class="result-section-head"><h2 class="result-section-title">本地曲库</h2><span class="result-count">${search.localCount || 0} 首${search.localCount > local.length ? ` · 显示前 ${local.length} 首` : ''}</span><span class="tag">本机文件</span></div>
    ${local.length
      ? `<div class="track-list">${local.map((track, index) => trackRow(track, index, { context: 'search', prefix: 'main.search.local' })).join('')}</div>`
      : `<div class="notice-card"><span>${icon('search', 17)}</span><span>本地曲库里没有匹配“${esc(search.query)}”的歌曲。${luaOn ? '可以看看下面的在线结果。' : 'Lua 已关闭，所以这次只搜索了本机。'}</span></div>`}
  </section>`);

  if (luaOn) {
    let content = '';
    if (online.length) {
      content = `<div class="track-list">${online
        .map((track, index) => trackRow(track, local.length + index, { context: 'search', prefix: 'main.search.online' }))
        .join('')}</div>`;
    } else if (loading) {
      content = `<div class="notice-card"><span class="spinner"></span><span>正在向 Lua 音源搜索同一首歌…本地结果已经可以播放。</span></div>`;
    } else if (search.onlineError) {
      content = `<div class="notice-card is-accent"><span>${icon('info', 17)}</span><span>在线搜索暂时不可用：${esc(search.onlineError)}。本地曲库不受影响。</span></div>`;
    } else {
      content = `<div class="notice-card"><span>${icon('search', 17)}</span><span>Lua 音源里没有找到更多匹配的在线试听。</span></div>`;
    }
    html.push(`<section class="result-section">
      <div class="result-section-head"><h2 class="result-section-title">在线音源</h2><span class="result-count">${search.onlineCount || 0} 首试听</span><span class="tag tag-online">Lua · iTunes Preview</span></div>
      ${content}
    </section>`);
  } else {
    html.push(`<section class="result-section"><div class="notice-card"><span>${icon('offline', 18)}</span><span><b>纯本地模式。</b> Lua 在线音源已关闭，本次没有在线搜索，也不会请求网络。</span><button type="button" class="btn" data-action="navigate" data-page="settings" data-control="main.search.open-settings" aria-label="打开设置管理 Lua 音源">Lua 设置</button></div></section>`);
  }
  if (!total && !loading) {
    html.push(`<div class="empty-state"><div class="empty-emblem">${icon('wave', 25)}</div><h2>没有找到这首歌</h2><p>换一个更短的关键词，或者只输入歌手 / 专辑名。也可以让 AI 试着换个拼写：<code>sulafat search search --text "... "</code></p><div class="empty-actions"><button type="button" class="btn" data-action="clear-search" data-control="main.search.empty.clear" aria-label="清除搜索返回推荐">清除搜索</button></div></div>`);
  }
  return `<section class="search-view">${html.join('')}</section>`;
}

/* ------------------------------------------------------------------------- */
/* Library, favorites, collection                                             */
/* ------------------------------------------------------------------------- */

function libraryTracksFor(filter = S.libraryFilter) {
  const luaOn = Boolean(S.settings?.luaEnabled);
  const effective = filter === 'online' && !luaOn ? 'local' : filter;
  if (effective === 'online') return S.allTracks.filter((track) => track.source === 'online');
  if (effective === 'local') return S.allTracks.filter((track) => track.source === 'local');
  return [...S.allTracks.filter((track) => track.source === 'local'), ...S.allTracks.filter((track) => track.source === 'online')];
}

function renderLibraryLegacy() {
  const luaOn = Boolean(S.settings?.luaEnabled);
  const localCount = S.allTracks.filter((track) => track.source === 'local').length;
  const onlineCount = S.allTracks.filter((track) => track.source === 'online').length;
  if (!luaOn && S.libraryFilter === 'online') S.libraryFilter = 'local';
  const filtered = libraryTracksFor(S.libraryFilter);
  const visible = filtered.slice(0, S.libraryLimit);
  const filters = [
    { id: 'all', label: '全部', count: localCount + onlineCount },
    { id: 'local', label: '本地', count: localCount },
    ...(luaOn ? [{ id: 'online', label: '在线', count: onlineCount }] : []),
  ];
  const scan = S.home?.scanning;
  const html = [];
  html.push(`<div class="page-head">
    <div class="page-head-copy"><p class="eyebrow">LIBRARY · 一个曲库</p><h1 class="page-title">我的曲库</h1><p class="page-subtitle">${localCount} 首本地歌曲${luaOn ? `，以及 ${onlineCount} 首来自 Lua 在线歌单的试听` : ' · Lua 在线音源已关闭，这是一个纯本地曲库'}。搜索和播放都从这里出发。</p></div>
    <div class="page-actions">
      <button type="button" class="btn btn-primary" data-action="play-library" data-control="main.library.play" aria-label="播放当前曲库列表第一首">${icon('play', 14)} 播放全部</button>
      <button type="button" class="btn" data-action="shuffle-library" data-control="main.library.shuffle" aria-label="随机播放当前曲库列表">${icon('shuffle', 15)} 随机</button>
      <button type="button" class="btn btn-ghost" data-action="navigate" data-page="settings" data-control="main.library.addfolder" aria-label="去设置添加音乐文件夹">${icon('folder', 15)} 文件夹</button>
    </div>
  </div>`);
  html.push(`<div class="library-toolbar">
    <div class="chip-row">${filters.map((filter) => `<button type="button" class="chip ${S.libraryFilter === filter.id ? 'is-active' : ''}" data-action="set-library-filter" data-filter="${filter.id}" data-control="main.library.filter.${filter.id}" aria-pressed="${S.libraryFilter === filter.id ? 'true' : 'false'}" aria-label="筛选：${filter.label}，${filter.count} 首">${filter.label}<span class="chip-count">${filter.count}</span></button>`).join('')}</div>
    <span class="section-note">${scan?.scanning ? `正在扫描 ${scan.done || 0} / ${scan.total || '…'}` : `按曲名排序 · 共 ${filtered.length} 首 · 本地文件优先播放`}</span>
  </div>`);
  if (!filtered.length) {
    if (S.libraryFilter === 'online' && luaOn) {
      html.push(`<div class="notice-card"><span class="spinner"></span><span>在线歌单还在准备中。Lua 音源连接完成后，在线歌曲会出现在这里。</span></div>`);
    } else {
      html.push(renderEmptyLibrary());
    }
  } else {
    html.push(`<div class="track-list">${visible.map((track, index) => trackRow(track, index, { context: 'library', prefix: 'main.library.track' })).join('')}</div>`);
    if (filtered.length > visible.length) {
      html.push(`<div class="show-more-row"><button type="button" class="btn" data-action="library-more" data-control="main.library.more" aria-label="再显示 80 首歌曲">再显示 80 首（还有 ${filtered.length - visible.length} 首）</button></div>`);
    }
  }
  return `<section class="library-view">${html.join('')}</section>`;
}

/* ----------------------------- library v2 -------------------------------- */

const zhCollator = new Intl.Collator('zh-Hans-CN', { numeric: true, sensitivity: 'base' });

function sortTrackList(tracks, sort) {
  const items = [...(tracks || [])];
  const byTitle = (a, b) => zhCollator.compare(a.title || '', b.title || '') || zhCollator.compare(a.artist || '', b.artist || '');
  switch (sort) {
    case 'artist':
      items.sort((a, b) => zhCollator.compare(a.artist || '', b.artist || '') || byTitle(a, b));
      break;
    case 'album':
      items.sort((a, b) => zhCollator.compare(a.album || '', b.album || '') || byTitle(a, b));
      break;
    case 'added':
      items.sort((a, b) => String(b.addedAt || '').localeCompare(String(a.addedAt || '')) || byTitle(a, b));
      break;
    case 'favorite':
      items.sort((a, b) => {
        const left = Number.isInteger(a.favoriteRank) && a.favoriteRank >= 0 ? a.favoriteRank : Number.MAX_SAFE_INTEGER;
        const right = Number.isInteger(b.favoriteRank) && b.favoriteRank >= 0 ? b.favoriteRank : Number.MAX_SAFE_INTEGER;
        return left - right || byTitle(a, b);
      });
      break;
    default:
      items.sort(byTitle);
  }
  return items;
}

function libraryTabItems(tab = S.libraryTab) {
  const luaOn = Boolean(S.settings?.luaEnabled);
  const effective = tab === 'online' && !luaOn ? 'local' : tab;
  if (effective === 'online') return sortTrackList(S.allTracks.filter((track) => track.source === 'online'), S.librarySort);
  if (effective === 'favorites') return sortTrackList(S.allTracks.filter((track) => track.favorite), S.librarySort);
  if (effective === 'albums' || effective === 'artists') return sortTrackList(S.allTracks.filter((track) => track.source === 'local'), 'title');
  return sortTrackList(S.allTracks.filter((track) => track.source === 'local'), S.librarySort);
}

function librarySortOptions(tab = S.libraryTab) {
  const all = [
    ['title', '歌曲名'],
    ['artist', '歌手名'],
    ['album', '专辑名'],
    ['added', '加入时间'],
    ['favorite', '收藏时间'],
  ];
  if (tab === 'online') return all.filter(([value]) => value !== 'favorite');
  return all;
}

function albumObjectCard(album, options = {}) {
  const online = Boolean(options.online);
  const action = online
    ? `data-action="play-search-group" data-group="onlineAlbums" data-index="${options.index || 0}"`
    : `data-action="open-album" data-album="${esc(album.id)}"`;
  return `<button type="button" class="album-card object-album-card" ${action} data-control="${esc(options.control || '')}" aria-label="${online ? '播放试听专辑' : '打开专辑'} ${esc(album.name)} — ${esc(album.artist)}">
    <span class="album-cover">${cover(album.cover, album.name, `${album.name} 封面`)}${online ? '<span class="object-badge">LUA 试听</span>' : album.year ? `<span class="object-badge">${album.year}</span>` : ''}</span>
    <span class="album-card-name">${esc(album.name)}</span>
    <span class="album-card-artist">${esc(album.artist)} · ${album.trackCount || 1} 首${online ? ' · 试听' : ''}</span>
  </button>`;
}

function artistObjectCard(artist, options = {}) {
  const online = Boolean(options.online);
  const action = online
    ? `data-action="play-search-group" data-group="onlineArtists" data-index="${options.index || 0}"`
    : `data-action="open-artist" data-artist="${esc(artist.id)}"`;
  return `<button type="button" class="artist-card" ${action} data-control="${esc(options.control || '')}" aria-label="${online ? '播放试听：艺术家' : '打开艺术家'} ${esc(artist.name)}">
    <span class="artist-avatar">${cover(artist.cover, artist.name, `${artist.name} 封面`)}</span>
    <span class="artist-card-copy">
      <span class="artist-card-name">${esc(artist.name)}</span>
      <span class="artist-card-meta">${artist.trackCount || 0} 首歌曲 · ${artist.albumCount || 0} 张专辑${online ? ' · Lua 试听' : ''}</span>
    </span>
    <span class="artist-card-arrow">${icon(online ? 'play' : 'chevronRight', 17)}</span>
  </button>`;
}

function renderLibrary() {
  const luaOn = Boolean(S.settings?.luaEnabled);
  const localTracks = S.allTracks.filter((track) => track.source === 'local');
  const onlineTracks = S.allTracks.filter((track) => track.source === 'online');
  const favoriteCount = S.allTracks.filter((track) => track.favorite).length;
  let tab = S.libraryTab || 'local';
  if (!luaOn && tab === 'online') tab = 'local';
  if (!['local', 'online', 'favorites', 'albums', 'artists'].includes(tab)) tab = 'local';
  S.libraryTab = tab;
  const tabs = [
    { id: 'local', label: '本地音乐', icon: 'folder', count: localTracks.length },
    ...(luaOn ? [{ id: 'online', label: '在线试听', icon: 'online', count: onlineTracks.length }] : []),
    { id: 'favorites', label: '我喜欢', icon: 'heart', count: favoriteCount },
    { id: 'albums', label: '专辑', icon: 'disc', count: S.albums.length },
    { id: 'artists', label: '艺术家', icon: 'music', count: S.artists.length },
  ];
  const html = [];
  html.push(`<div class="page-head">
    <div class="page-head-copy"><p class="eyebrow">LIBRARY · 一个曲库</p><h1 class="page-title">我的曲库</h1><p class="page-subtitle">本地音乐、我喜欢、专辑和艺术家，都从同一个曲库出发。${luaOn ? '在线试听也在其中。' : ' Lua 在线音源已关闭，这是一个纯本地曲库。'}</p></div>
    <div class="page-actions">
      <button type="button" class="btn btn-primary" data-action="play-library" data-control="main.library.play" aria-label="播放当前曲库列表第一首">${icon('play', 14)} 播放全部</button>
      <button type="button" class="btn" data-action="shuffle-library" data-control="main.library.shuffle" aria-label="随机播放当前曲库列表">${icon('shuffle', 15)} 随机</button>
      <button type="button" class="btn btn-ghost" data-action="navigate" data-page="settings" data-control="main.library.addfolder" aria-label="去设置管理音乐文件夹">${icon('folder', 15)} 文件夹</button>
    </div>
  </div>`);
  html.push(`<div class="library-toolbar">
    <div class="chip-row library-tab-row">${tabs.map((item) => `<button type="button" class="chip library-tab ${tab === item.id ? 'is-active' : ''}" data-action="set-library-tab" data-tab="${item.id}" data-control="main.library.tab.${item.id}" aria-pressed="${tab === item.id ? 'true' : 'false'}" aria-label="曲库分类：${item.label}，${item.count} 项">${icon(item.icon, 14)} ${item.label}<span class="chip-count">${item.count}</span></button>`).join('')}</div>
    <div class="library-toolbar-right">
      ${['local', 'online', 'favorites'].includes(tab) ? `<label class="sort-control"><span>排序</span><select class="select-control" data-change="library-sort" data-control="main.library.sort" aria-label="曲库排序方式">${librarySortOptions(tab).map(([value, label]) => `<option value="${value}" ${S.librarySort === value ? 'selected' : ''}>${label}</option>`).join('')}</select></label>` : `<span class="section-note">${tab === 'albums' ? '按专辑名排序 · 打开查看曲目与信息' : '按艺术家名排序 · 打开查看专辑与歌曲'}</span>`}
    </div>
  </div>`);

  if (tab === 'albums') {
    if (!S.albums.length) html.push(`<div class="notice-card"><span>${icon('disc', 18)}</span><span>曲库里还没有带专辑信息的本地歌曲。扫描音乐文件夹后，专辑会出现在这里。</span></div>`);
    else html.push(`<div class="object-grid albums-grid">${S.albums.map((album, index) => albumObjectCard(album, { control: `main.library.album.${index}`, index })).join('')}</div>`);
  } else if (tab === 'artists') {
    if (!S.artists.length) html.push(`<div class="notice-card"><span>${icon('music', 18)}</span><span>曲库里还没有艺术家信息。扫描带歌手标签的本地歌曲后，艺术家会出现在这里。</span></div>`);
    else html.push(`<div class="artist-grid">${S.artists.map((artist, index) => artistObjectCard(artist, { control: `main.library.artist.${index}`, index })).join('')}</div>`);
  } else {
    const sorted = libraryTabItems(tab);
    const visible = sorted.slice(0, S.libraryLimit);
    const notes =
      tab === 'favorites'
        ? '红心歌曲 · 可按收藏时间倒序'
        : tab === 'online'
          ? 'Lua 在线音源 · 约 30 秒试听'
          : '按曲名 / 歌手 / 专辑 / 加入或收藏时间排序';
    html.push(`<div class="library-list-note"><span>${notes}</span><span>${sorted.length} 首</span></div>`);
    if (!sorted.length) {
      if (tab === 'favorites') {
        html.push(`<div class="empty-state"><div class="empty-emblem">${icon('heart', 25)}</div><h2>喜欢就会留在这里</h2><p>播放任意一首歌，然后按底部播放条上的心形，或者在歌曲行里点红心。也可以在“我喜欢”里看到它们。</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="play-first-local" data-control="main.library.favorites.playfirst" aria-label="播放一首本地歌曲">${icon('play', 14)} 播放本地歌曲</button></div></div>`);
      } else if (tab === 'online') {
        html.push(`<div class="notice-card"><span class="spinner"></span><span>在线歌单还在准备中。Lua 音源连接完成后，在线试听歌曲会出现在这里。</span></div>`);
      } else {
        html.push(renderEmptyLibrary());
      }
    } else {
      html.push(`<div class="track-list">${visible.map((track, index) => trackRow(track, index, { context: 'library', prefix: 'main.library.track' })).join('')}</div>`);
      if (sorted.length > visible.length) {
        html.push(`<div class="show-more-row"><button type="button" class="btn" data-action="library-more" data-control="main.library.more" aria-label="再显示 80 首歌曲">再显示 80 首（还有 ${sorted.length - visible.length} 首）</button></div>`);
      }
    }
  }
  return `<section class="library-view">${html.join('')}</section>`;
}

/* ----------------------------- album / artist ---------------------------- */

async function loadAlbum(id, options = {}) {
  if (!id) return false;
  S.albumLoading = true;
  if (!options.silent) S.albumError = '';
  try {
    const data = await api(`/api/albums/${encodeURIComponent(id)}`);
    if (S.albumId !== id) return false;
    S.album = data;
    rememberTracks(data.tracks);
    S.albumError = '';
    S.albumLoading = false;
    if (options.render && S.view === 'album') {
      await updateThemeForContext();
      renderAll();
      syncControls();
    }
    return true;
  } catch (error) {
    if (S.albumId !== id) return false;
    S.albumLoading = false;
    if (!options.silent) {
      S.album = null;
      S.albumError = errorMessage(error);
      if (options.render && S.view === 'album') {
        renderAll();
        syncControls();
      }
    }
    return false;
  }
}

async function loadArtist(id, options = {}) {
  if (!id) return false;
  S.artistLoading = true;
  if (!options.silent) S.artistError = '';
  try {
    const data = await api(`/api/artists/${encodeURIComponent(id)}`);
    if (S.artistId !== id) return false;
    S.artistDetail = data;
    rememberTracks(data.tracks);
    S.artistError = '';
    S.artistLoading = false;
    if (options.render && S.view === 'artist') {
      await updateThemeForContext();
      renderAll();
      syncControls();
    }
    return true;
  } catch (error) {
    if (S.artistId !== id) return false;
    S.artistLoading = false;
    if (!options.silent) {
      S.artistDetail = null;
      S.artistError = errorMessage(error);
      if (options.render && S.view === 'artist') {
        renderAll();
        syncControls();
      }
    }
    return false;
  }
}

function renderAlbum() {
  if (S.albumLoading && !S.album) return `<div class="loading-page"><span class="spinner"></span>正在打开专辑…</div>`;
  if (S.albumError || !S.album) {
    return `<div class="empty-state"><div class="empty-emblem">${icon('disc', 25)}</div><h2>这张专辑暂时打不开</h2><p>${esc(S.albumError || '专辑可能已经不在曲库里。')}</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="back" data-control="main.album.error.back" aria-label="返回上一页">返回</button></div></div>`;
  }
  const album = S.album;
  const localArtist = S.artists.find((artist) => artist.name === album.artist) || S.artists.find((artist) => album.artist?.includes(artist.name));
  const tracks = album.tracks || [];
  const yearText = album.year ? String(album.year) : '未标注年份';
  const formats = (album.formats || []).join(' / ') || '—';
  const added = album.addedAt ? new Date(album.addedAt).toLocaleDateString('zh-CN', { year: 'numeric', month: 'short', day: 'numeric' }) : '—';
  return `<section class="album-view">
    <div class="collection-hero album-hero">
      <div class="collection-art">${cover(album.cover, album.name, `${album.name} 封面`)}</div>
      <div class="collection-copy">
        <p class="eyebrow">本地专辑 · ALBUM</p>
        <h1 class="collection-title">${esc(album.name)}</h1>
        <p class="collection-subtitle">${esc(album.artist)}</p>
        <p class="collection-description">${esc(album.description || '来自你的本地曲库。')}${album.year ? ` · ${esc(yearText)}` : ''}</p>
        <div class="collection-actions">
          ${tracks.length ? `<button type="button" class="btn btn-primary btn-lg" data-action="play-collection" data-collection="${esc(album.id)}" data-control="main.album.play" aria-label="播放专辑 ${esc(album.name)}">${icon('play', 14)} 播放专辑</button><button type="button" class="btn" data-action="shuffle-collection" data-collection="${esc(album.id)}" data-control="main.album.shuffle" aria-label="随机播放专辑 ${esc(album.name)}">${icon('shuffle', 15)} 随机</button>` : ''}
          ${localArtist ? `<button type="button" class="btn btn-ghost" data-action="open-artist" data-artist="${esc(localArtist.id)}" data-control="main.album.artist" aria-label="查看艺术家 ${esc(localArtist.name)}">${icon('music', 15)} ${esc(localArtist.name)}</button>` : ''}
          <button type="button" class="btn btn-ghost" data-action="back" data-control="main.album.back" aria-label="返回上一页">${icon('arrowLeft', 15)} 返回</button>
        </div>
      </div>
    </div>
    <div class="album-info-grid" aria-label="专辑信息">
      <div class="album-info-item"><span>发行年份</span><b>${esc(yearText)}</b></div>
      <div class="album-info-item"><span>曲目</span><b>${album.trackCount || tracks.length} 首</b></div>
      <div class="album-info-item"><span>总时长</span><b>${esc(album.durationLabel || fmtTime((album.durationMs || 0) / 1000))}</b></div>
      <div class="album-info-item"><span>音频格式</span><b>${esc(formats)}</b></div>
      <div class="album-info-item"><span>加入曲库</span><b>${esc(added)}</b></div>
    </div>
    <div class="section-head" style="margin-top:24px"><div class="section-head-copy"><h2 class="section-title">曲目</h2><span class="section-note">按专辑曲序排列${tracks.length ? ' · 点击任意一首开始播放整张专辑' : ''}</span></div><span class="tag tag-muted">专辑信息</span></div>
    ${tracks.length ? `<div class="track-list">${tracks.map((track, index) => trackRow(track, index, { context: 'album', prefix: 'main.album.track' })).join('')}</div>` : `<div class="notice-card"><span>这张专辑没有可播放的本地曲目。</span></div>`}
  </section>`;
}

function renderArtist() {
  if (S.artistLoading && !S.artistDetail) return `<div class="loading-page"><span class="spinner"></span>正在打开艺术家…</div>`;
  if (S.artistError || !S.artistDetail) {
    return `<div class="empty-state"><div class="empty-emblem">${icon('music', 25)}</div><h2>暂时找不到这位艺术家</h2><p>${esc(S.artistError || '艺术家可能已经不在曲库里。')}</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="back" data-control="main.artist.error.back" aria-label="返回上一页">返回</button></div></div>`;
  }
  const artist = S.artistDetail;
  const tracks = artist.tracks || [];
  const albums = artist.albums || [];
  return `<section class="artist-view">
    <div class="favorites-hero artist-hero">
      <div class="artist-hero-avatar">${cover(artist.cover, artist.name, `${artist.name} 封面`)}</div>
      <div class="favorites-copy">
        <p class="eyebrow">本地艺术家 · ARTIST</p>
        <h1 class="collection-title">${esc(artist.name)}</h1>
        <p class="collection-description">${artist.trackCount} 首本地歌曲 · ${artist.albumCount} 张专辑${artist.playCount ? ` · 本机累计播放 ${artist.playCount} 次` : ''}${S.settings?.luaEnabled ? '' : ' · 纯本地模式'}</p>
        <div class="favorites-actions">
          ${tracks.length ? `<button type="button" class="btn btn-primary btn-lg" data-action="play-artist" data-control="main.artist.play" aria-label="播放艺术家 ${esc(artist.name)} 的全部歌曲">${icon('play', 14)} 播放全部</button><button type="button" class="btn" data-action="shuffle-artist" data-control="main.artist.shuffle" aria-label="随机播放艺术家 ${esc(artist.name)} 的歌曲">${icon('shuffle', 15)} 随机</button>` : ''}
          <button type="button" class="btn btn-ghost" data-action="back" data-control="main.artist.back" aria-label="返回上一页">${icon('arrowLeft', 15)} 返回</button>
        </div>
      </div>
    </div>
    ${albums.length ? `<div class="section-head"><div class="section-head-copy"><h2 class="section-title">专辑</h2><span class="section-note">${albums.length} 张本地专辑</span></div></div><div class="album-row artist-album-row">${albums.map((album, index) => `<button type="button" class="album-card" data-action="open-album" data-album="${esc(album.id)}" data-control="main.artist.album.${index}" aria-label="打开专辑 ${esc(album.name)}"><span class="album-cover">${cover(album.cover, album.name, `${album.name} 封面`)}</span><span class="album-card-name">${esc(album.name)}</span><span class="album-card-artist">${esc(album.year || album.artist)} · ${album.trackCount} 首</span></button>`).join('')}</div>` : ''}
    <div class="section-head" style="margin-top:25px"><div class="section-head-copy"><h2 class="section-title">歌曲</h2><span class="section-note">按本机播放次数与曲名排列</span></div><span class="tag tag-muted">本地曲库</span></div>
    ${tracks.length ? `<div class="track-list">${tracks.map((track, index) => trackRow(track, index, { context: 'artist', prefix: 'main.artist.track' })).join('')}</div>` : `<div class="notice-card"><span>这位艺术家没有可播放的本地歌曲。</span></div>`}
  </section>`;
}

/* ----------------------------- search v2 --------------------------------- */

function renderSearch() {
  const search = S.search;
  const luaOn = Boolean(S.settings?.luaEnabled);
  if (!search.query) return renderSearchLanding();
  const local = search.local || [];
  const online = luaOn ? search.online || [] : [];
  const localAlbums = search.albums || [];
  const onlineAlbums = luaOn ? search.onlineAlbums || [] : [];
  const localArtists = search.artists || [];
  const onlineArtists = luaOn ? search.onlineArtists || [] : [];
  const sources = luaOn ? search.sources || [] : (search.sources || []).filter((source) => source.id === 'local');
  const songCount = (search.localCount || 0) + (luaOn ? search.onlineCount || 0 : 0);
  const albumCount = localAlbums.length + onlineAlbums.length;
  const artistCount = localArtists.length + onlineArtists.length;
  const loading = Boolean(search.loading);
  let category = S.searchCategory || 'songs';
  if (!['songs', 'albums', 'artists', 'sources'].includes(category)) category = 'songs';
  S.searchCategory = category;
  const tabs = [
    { id: 'songs', label: '歌曲', icon: 'music', count: songCount },
    { id: 'albums', label: '专辑', icon: 'disc', count: albumCount },
    { id: 'artists', label: '艺术家', icon: 'sparkles', count: artistCount },
    { id: 'sources', label: '来源', icon: 'online', count: sources.length },
  ];
  const html = [];
  html.push(`<div class="page-head">
    <div class="page-head-copy"><p class="eyebrow">SEARCH · 曲库搜索</p><h1 class="page-title">“${esc(search.query)}”</h1><p class="page-subtitle">歌曲、专辑、艺术家与来源，都从同一个曲库搜索结果里展开。</p></div>
    <div class="page-actions"><button type="button" class="btn btn-ghost" data-action="clear-search" data-control="main.search.reset" aria-label="清除当前搜索">${icon('close', 15)} 清除</button></div>
  </div>`);
  html.push(searchFormHtml());
  html.push(`<div class="search-summary">
    ${loading ? '<span class="spinner" aria-label="正在搜索"></span>' : ''}
    <span>为 <strong>“${esc(search.query)}”</strong> 找到</span>
    <span><strong>${songCount}</strong> 首歌曲</span><span class="dot-sep"></span>
    <span><strong>${albumCount}</strong> 张专辑</span><span class="dot-sep"></span>
    <span><strong>${artistCount}</strong> 位艺术家</span>
    ${loading ? '<span class="section-note">正在问 Lua 音源…</span>' : `<span class="section-note">输入会自动更新</span>`}
  </div>`);
  html.push(`<div class="search-tabs chip-row" role="tablist" aria-label="搜索结果分类">${tabs.map((tab) => `<button type="button" class="chip search-tab ${category === tab.id ? 'is-active' : ''}" role="tab" aria-selected="${category === tab.id ? 'true' : 'false'}" data-action="set-search-category" data-category="${tab.id}" data-control="main.search.tab.${tab.id}" aria-label="搜索结果：${tab.label}，${tab.count} 项">${icon(tab.icon, 14)} ${tab.label}<span class="chip-count">${tab.count}</span></button>`).join('')}</div>`);

  if (category === 'songs') {
    let visibleLocal = local;
    let visibleOnline = online;
    const sourceFilter = luaOn ? S.searchSource || 'all' : 'local';
    if (sourceFilter === 'local' || sourceFilter === 'matched') visibleOnline = [];
    if (sourceFilter === 'online') visibleLocal = [];
    if (sourceFilter === 'matched') visibleLocal = local.filter((track) => track.enrichment?.state === 'matched');
    const sourceName = sources.find((source) => source.id === sourceFilter)?.name || sourceFilter;
    if (sourceFilter !== 'all') {
      html.push(`<div class="notice-card is-accent" style="margin-bottom:16px"><span>${icon('info', 17)}</span><span>当前只看来源：<b>${esc(sourceName)}</b>。这不会改变搜索词，只筛掉其他来源。</span><button type="button" class="btn" data-action="clear-search-source" data-control="main.search.source.clear" aria-label="清除来源筛选，查看全部结果">查看全部来源</button></div>`);
    }
    if (sourceFilter !== 'online') {
      const items = visibleLocal.map((track) => ({ track, index: local.indexOf(track) })).filter((item) => item.index >= 0);
      html.push(`<section class="result-section">
        <div class="result-section-head"><h2 class="result-section-title">本地曲库</h2><span class="result-count">${sourceFilter === 'matched' ? items.length : search.localCount || 0} 首${sourceFilter === 'all' && search.localCount > local.length ? ` · 显示前 ${local.length} 首` : ''}</span><span class="tag">本机文件</span></div>
        ${items.length
          ? `<div class="track-list">${items.map((item) => trackRow(item.track, item.index, { context: 'search', prefix: 'main.search.local' })).join('')}</div>`
          : `<div class="notice-card"><span>${icon('search', 17)}</span><span>${sourceFilter === 'matched' ? '本地结果里没有由音源补全封面或歌词的歌曲。' : `本地曲库里没有匹配“${esc(search.query)}”的歌曲。`}${luaOn && sourceFilter === 'all' ? '可以看看下面的在线结果。' : ''}</span></div>`}
      </section>`);
    }
    if (luaOn && sourceFilter !== 'local' && sourceFilter !== 'matched') {
      let content = '';
      if (visibleOnline.length) {
        content = `<div class="track-list">${visibleOnline.map((track) => {
          const originalIndex = online.indexOf(track);
          return trackRow(track, local.length + originalIndex, { context: 'search', prefix: 'main.search.online' });
        }).join('')}</div>`;
      } else if (loading) {
        content = `<div class="notice-card"><span class="spinner"></span><span>正在向 Lua 音源搜索同一首歌…本地结果已经可以播放。</span></div>`;
      } else if (search.onlineError) {
        content = `<div class="notice-card is-accent"><span>${icon('info', 17)}</span><span>在线搜索暂时不可用：${esc(search.onlineError)}。本地曲库不受影响。</span></div>`;
      } else {
        content = `<div class="notice-card"><span>${icon('search', 17)}</span><span>Lua 音源里没有找到更多匹配的在线试听。</span></div>`;
      }
      html.push(`<section class="result-section">
        <div class="result-section-head"><h2 class="result-section-title">在线音源</h2><span class="result-count">${search.onlineCount || 0} 首试听</span><span class="tag tag-online">Lua · iTunes Preview</span></div>
        ${content}
      </section>`);
    }
    if (!songCount && !loading) {
      html.push(`<div class="empty-state"><div class="empty-emblem">${icon('wave', 25)}</div><h2>没有找到匹配的歌曲</h2><p>换一个更短的关键词，或者看看上面的“专辑 / 艺术家 / 来源”分类。也可以让 AI 试试：<code>sulafat search search --text "..."</code></p><div class="empty-actions"><button type="button" class="btn" data-action="clear-search" data-control="main.search.empty.clear" aria-label="清除搜索返回推荐">清除搜索</button></div></div>`);
    }
    if (!luaOn) {
      html.push(`<section class="result-section"><div class="notice-card"><span>${icon('offline', 18)}</span><span><b>纯本地模式。</b> Lua 在线音源已关闭，这次只搜索了本机，也不会请求网络。</span><button type="button" class="btn" data-action="open-settings-section" data-section="plugins" data-control="main.search.open-settings" aria-label="打开插件与音源设置">Lua 设置</button></div></section>`);
    }
  } else if (category === 'albums') {
    html.push(`<section class="result-section">
      <div class="result-section-head"><h2 class="result-section-title">本地专辑</h2><span class="result-count">${localAlbums.length} 张</span><span class="tag">专辑对象</span></div>
      ${localAlbums.length ? `<div class="object-grid albums-grid">${localAlbums.map((album, index) => albumObjectCard(album, { control: `main.search.album.${index}`, index })).join('')}</div>` : `<div class="notice-card"><span>${icon('disc', 17)}</span><span>本地曲库里没有匹配“${esc(search.query)}”的专辑。</span></div>`}
    </section>`);
    if (luaOn) {
      html.push(`<section class="result-section">
        <div class="result-section-head"><h2 class="result-section-title">在线试听专辑</h2><span class="result-count">${onlineAlbums.length} 张</span><span class="tag tag-online">Lua · iTunes Preview</span></div>
        ${onlineAlbums.length ? `<div class="object-grid albums-grid">${onlineAlbums.map((album, index) => albumObjectCard(album, { online: true, control: `main.search.online.album.${index}`, index })).join('')}</div>` : `<div class="notice-card"><span>${icon('disc', 17)}</span><span>在线搜索结果里暂时没有可展开的试听专辑。</span></div>`}
      </section>`);
    }
  } else if (category === 'artists') {
    html.push(`<section class="result-section">
      <div class="result-section-head"><h2 class="result-section-title">本地艺术家</h2><span class="result-count">${localArtists.length} 位</span><span class="tag">艺术家对象</span></div>
      ${localArtists.length ? `<div class="artist-grid">${localArtists.map((artist, index) => artistObjectCard(artist, { control: `main.search.artist.${index}`, index })).join('')}</div>` : `<div class="notice-card"><span>${icon('music', 17)}</span><span>本地曲库里没有匹配“${esc(search.query)}”的艺术家。</span></div>`}
    </section>`);
    if (luaOn) {
      html.push(`<section class="result-section">
        <div class="result-section-head"><h2 class="result-section-title">在线试听艺术家</h2><span class="result-count">${onlineArtists.length} 位</span><span class="tag tag-online">Lua · iTunes Preview</span></div>
        ${onlineArtists.length ? `<div class="artist-grid">${onlineArtists.map((artist, index) => artistObjectCard(artist, { online: true, control: `main.search.online.artist.${index}`, index })).join('')}</div>` : `<div class="notice-card"><span>${icon('music', 17)}</span><span>在线搜索结果里暂时没有可展开的试听艺术家。</span></div>`}
      </section>`);
    }
  } else if (category === 'sources') {
    html.push(`<section class="result-section">
      <div class="result-section-head"><h2 class="result-section-title">搜索来源</h2><span class="result-count">${sources.length} 个来源</span><span class="tag">来源对象</span></div>
      <div class="source-grid">${sources.map((source) => `<article class="source-card"><span class="source-icon">${icon(source.icon || 'folder', 22)}</span><div class="source-copy"><h3>${esc(source.name)}</h3><p>${esc(source.description || '')}</p><span class="source-count">${source.count} 条匹配结果</span></div><button type="button" class="btn" data-action="set-search-source" data-source="${source.id}" data-control="main.search.source.${source.id}" aria-label="只看 ${esc(source.name)} 的歌曲结果">只看此来源 ${icon('arrowRight', 14)}</button></article>`).join('')}</div>
      ${luaOn ? `<p class="source-footnote">本地曲库与 Lua 在线音源在同一个搜索里并列；切到“歌曲”后仍可以按来源筛选。关闭 Lua，就只剩本地来源。</p>` : `<div class="notice-card"><span>${icon('offline', 18)}</span><span><b>纯本地模式。</b> 当前只有本地音乐库这一个来源。开启 Lua 后，在线音源与音源补全结果会出现在这里。</span><button type="button" class="btn" data-action="open-settings-section" data-section="plugins" data-control="main.search.sources.enable" aria-label="打开插件与音源设置开启 Lua">开启 Lua</button></div>`}
    </section>`);
  }
  return `<section class="search-view">${html.join('')}</section>`;
}

function renderFavorites() {
  const favorites = S.allTracks.filter((track) => track.favorite);
  const luaOn = Boolean(S.settings?.luaEnabled);
  return `<section class="favorites-view">
    <div class="favorites-hero">
      <div class="favorites-emblem" aria-hidden="true">${icon('heartFilled', 54)}</div>
      <div class="favorites-copy">
        <p class="eyebrow">MY FAVORITES · ${favorites.length} TRACKS</p>
        <h1 class="collection-title">我喜欢的音乐</h1>
        <p class="collection-description">${favorites.length ? '点亮的红心都在这里。无论在本地还是 Lua 音源，听到喜欢的就留下它。' : '还没有点亮的红心。在播放栏或歌曲行里点一下爱心，喜欢的歌会出现在这里。'}${luaOn ? '' : ' 当前是纯本地模式。'}</p>
        ${favorites.length ? `<div class="favorites-actions"><button type="button" class="btn btn-primary btn-lg" data-action="play-list" data-context="favorites" data-index="0" data-control="main.favorites.play" aria-label="播放我喜欢的音乐">${icon('play', 14)} 播放全部</button><button type="button" class="btn" data-action="shuffle-context" data-context="favorites" data-control="main.favorites.shuffle" aria-label="随机播放我喜欢的音乐">${icon('shuffle', 15)} 随机</button></div>` : ''}
      </div>
    </div>
    ${favorites.length ? `<div class="track-list">${favorites.map((track, index) => trackRow(track, index, { context: 'favorites', prefix: 'main.fav.track' })).join('')}</div>` : `<div class="empty-state"><div class="empty-emblem">${icon('heart', 25)}</div><h2>给喜欢留个位置</h2><p>播放任意一首歌，然后按底部播放条上的心形；或者在曲库里点歌曲右侧的红心。</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="play-first-local" data-control="main.favorites.playfirst" aria-label="播放一首本地歌曲">${icon('play', 14)} 播放本地歌曲</button></div></div>`}
  </section>`;
}

function renderCollection() {
  if (S.collectionLoading && !S.collection) return `<div class="loading-page"><span class="spinner"></span>正在打开歌单…</div>`;
  if (S.collectionError || !S.collection) {
    return `<div class="empty-state"><div class="empty-emblem">${icon('info', 25)}</div><h2>这张歌单暂时打不开</h2><p>${esc(S.collectionError || '它可能已被删除，或者 Lua 在线音源现在是关闭状态。')}</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="back" data-control="main.collection.error.back" aria-label="返回上一页">返回</button><button type="button" class="btn" data-action="navigate" data-page="settings" data-control="main.collection.error.settings" aria-label="打开设置">设置</button></div></div>`;
  }
  const collection = S.collection;
  const kindLabel = collection.kind === 'online' ? 'LUA 在线歌单 · 试听' : collection.kind === 'user' ? '我的歌单' : collection.kind === 'album' ? '本地专辑' : '本地精选歌单';
  const coverHtml = cover(collection.cover, collection.name, `${collection.name} 封面`);
  const tracks = collection.tracks || [];
  return `<section class="collection-view">
    <div class="collection-hero">
      <div class="collection-art">${coverHtml}</div>
      <div class="collection-copy">
        <p class="eyebrow">${kindLabel}</p>
        <h1 class="collection-title">${esc(collection.name)}</h1>
        <p class="collection-subtitle">${esc(collection.subtitle || '')}</p>
        <p class="collection-description">${esc(collection.description || '')}</p>
        <div class="collection-actions">
          ${tracks.length ? `<button type="button" class="btn btn-primary btn-lg" data-action="play-collection" data-collection="${esc(collection.id)}" data-control="main.collection.play" aria-label="播放歌单 ${esc(collection.name)}">${icon('play', 14)} 播放全部</button><button type="button" class="btn" data-action="shuffle-collection" data-collection="${esc(collection.id)}" data-control="main.collection.shuffle" aria-label="随机播放歌单 ${esc(collection.name)}">${icon('shuffle', 15)} 随机</button>` : ''}
          ${collection.kind === 'user' ? `<button type="button" class="btn" data-action="edit-playlist" data-playlist-id="${esc(collection.id)}" data-control="main.collection.edit" aria-label="编辑歌单 ${esc(collection.name)}">${icon('settings', 15)} 编辑歌单</button>` : ''}
          <button type="button" class="btn btn-ghost" data-action="back" data-control="main.collection.back" aria-label="返回上一页">${icon('arrowLeft', 15)} 返回</button>
        </div>
      </div>
    </div>
    ${collection.kind === 'online' ? `<div class="notice-card is-accent" style="margin-bottom:12px"><span>${icon('info', 17)}</span><span>${esc(collection.description || 'Lua 在线音源')} · 这些是公开可播放的试听片段（约 30 秒），与本地歌曲在同一个曲库里搜索。</span></div>` : ''}
    ${collection.kind === 'user' && !tracks.length ? `<div class="notice-card"><span>${icon('plus', 17)}</span><span>这是一张空歌单。在曲库或搜索结果里点歌曲右侧的 <b>⋯</b>，选择“添加到歌单”即可把它加进来。</span><button type="button" class="btn" data-action="navigate" data-page="library" data-control="main.collection.empty.library" aria-label="去曲库挑选歌曲">去曲库挑选</button></div>` : ''}
    ${tracks.length ? `<div class="track-list">${tracks.map((track, index) => trackRow(track, index, { context: 'collection', prefix: 'main.collection.track', fromPlaylist: collection.kind === 'user' ? collection.id : '' })).join('')}</div>` : ''}
  </section>`;
}

/* ------------------------------------------------------------------------- */
/* Now playing / lyrics                                                       */
/* ------------------------------------------------------------------------- */

function renderLyricsBody(doc, positionMs) {
  if (!doc) return `<div class="lyrics-loading"><span class="spinner"></span>正在找这首歌的歌词…</div>`;
  if (!doc.available || !Array.isArray(doc.lines) || !doc.lines.length) {
    const online = S.playback.current?.source === 'online';
    const luaOn = Boolean(S.settings?.luaEnabled);
    return `<div class="lyrics-empty">
      <span class="empty-icon">${icon('lyrics', 23)}</span>
      <h3>${online ? '在线试听没有歌词' : '这首歌还没配上歌词'}</h3>
      <p>${online ? '在线试听来自 iTunes Preview，只包含约 30 秒音频与曲目信息。回到搜索结果或曲库，播放同一首歌的本地文件即可看到同步歌词。' : luaOn ? 'Lua 音源这次没有找到同一首歌的同步歌词。可以把同名 <code style="font-size:.92em">.lrc</code> 放在本地音频旁边，或把歌词内嵌到 FLAC / MP3 标签里。' : '现在 Lua 在线音源已关闭，所以 Sulafat 只使用内嵌歌词或同名 .lrc。开启 Lua 后，会用歌名、歌手和时长去音源匹配。'}</p>
    </div>`;
  }
  if (!doc.synced) {
    return doc.lines.map((line, index) => `<div class="lyric-line is-plain" data-index="${index}">${esc(line.text)}${line.translation ? `<span class="translation">${esc(line.translation)}</span>` : ''}</div>`).join('');
  }
  const active = activeLyricIndex(doc, positionMs);
  return doc.lines
    .map((line, index) => {
      const distance = Math.abs(index - active);
      const classes = ['lyric-line'];
      if (index === active) classes.push('is-active');
      else if (distance === 1) classes.push('is-near');
      else if (distance > 2) classes.push('is-far');
      return `<button type="button" class="${classes.join(' ')}" data-action="seek-lyric" data-time-ms="${line.timeMs}" data-index="${index}" data-control="main.now.lyric.${index}" aria-label="跳到歌词：${esc(line.text)}">${esc(line.text)}${line.translation ? `<span class="translation">${esc(line.translation)}</span>` : ''}</button>`;
    })
    .join('');
}

function renderNow() {
  const current = S.playback.current;
  if (!current) {
    return `<div class="empty-state"><div class="empty-emblem">${icon('music', 26)}</div><h2>还没有正在播放的歌</h2><p>从曲库或搜索里挑一首歌，播放后这里会展开大封面、专辑取色和逐行同步的歌词。</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="navigate" data-page="library" data-control="main.now.empty.library" aria-label="去曲库选歌">${icon('library', 15)} 去曲库选歌</button><button type="button" class="btn" data-action="navigate" data-page="home" data-control="main.now.empty.home" aria-label="回到主页">回到主页</button></div></div>`;
  }
  const doc = currentLyricsDoc();
  if (!doc) {
    S.lyricDoc = null;
    loadLyrics(current.id);
  }
  const position = currentPositionMs();
  const nowPercent = S.playback.durationMs ? clamp((position / S.playback.durationMs) * 100, 0, 100) : 0;
  const nowMode = S.playback.mode || 'loop';
  const nowModeLabel = nowMode === 'shuffle' ? '随机播放' : nowMode === 'one' ? '单曲循环' : '列表循环';
  const provider = lyricsProviderLabel(doc);
  const formatParts = [current.format];
  if (current.bitrateKbps) formatParts.push(`${current.bitrateKbps} kbps`);
  if (current.sampleRate) formatParts.push(`${(current.sampleRate / 1000).toFixed(1).replace(/\.0$/, '')} kHz`);
  const tags = [];
  if (current.source === 'online') tags.push('<span class="tag tag-online">Lua 在线试听 · 约 30 秒</span>');
  else tags.push(`<span class="tag">${esc(formatParts.join(' · '))}</span>`);
  const lyric = lyricsShort(current);
  if (lyric) tags.push(`<span class="tag tag-accent">${esc(lyric)}</span>`);
  if (current.enrichment?.provider) tags.push(`<span class="tag">已匹配 ${esc(current.enrichment.provider)}</span>`);
  tags.push(`<span class="tag tag-muted">${current.favorite ? '已喜欢' : '未喜欢'}</span>`);
  return `<section class="now-view">
    <div class="now-head">
      <div class="now-head-left">
        <button type="button" class="topbar-back" data-action="now-back" data-control="main.now.back" aria-label="收起歌词页，返回上一页">${icon('arrowLeft', 18)}</button>
        <span class="eyebrow">NOW PLAYING · 歌词舞台</span>
      </div>
      <span class="now-head-note"><span class="swatch-dot" id="dock-accent-dot"></span>强调色实时取自专辑封面</span>
    </div>
    <div class="now-body">
      <div class="now-art-col">
        <div class="now-cover-frame">${trackCover(current)}</div>
        <div class="now-meta">
          <p class="now-album">${esc(current.album || '未知专辑')}${current.year ? ` · ${current.year}` : ''}</p>
          <h1 class="now-title">${esc(current.title)}</h1>
          <p class="now-artist">${esc(current.artist)}</p>
          <div class="now-tags">${tags.join('')}</div>
          <div class="now-actions">
            <button type="button" class="btn ${current.favorite ? 'btn-primary' : ''}" data-action="toggle-like" data-control="main.now.like" aria-label="${current.favorite ? '取消喜欢' : '喜欢'}正在播放的歌曲">${icon(current.favorite ? 'heartFilled' : 'heart', 15)} ${current.favorite ? '已喜欢' : '喜欢这首歌'}</button>
          </div>
          <div class="now-controls" aria-label="正在播放控制">
            <button type="button" class="icon-btn ${nowMode !== 'loop' ? 'is-active' : ''}" data-action="player-mode" data-control="main.now.mode" aria-label="切换播放模式，当前：${nowModeLabel}" title="${nowModeLabel}">${icon(nowMode === 'shuffle' ? 'shuffle' : nowMode === 'one' ? 'repeatOne' : 'repeat', 18)}</button>
            <button type="button" class="icon-btn" data-action="player-prev" data-control="main.now.prev" aria-label="正在播放：上一首">${icon('previous', 19)}</button>
            <button type="button" class="now-play" data-action="player-toggle" data-control="main.now.toggle" aria-label="${isEffectivelyPlaying() ? '暂停正在播放的歌曲' : '播放正在播放的歌曲'}">${icon(isEffectivelyPlaying() ? 'pause' : 'play', 20)}</button>
            <button type="button" class="icon-btn" data-action="player-next" data-control="main.now.next" aria-label="正在播放：下一首">${icon('next', 19)}</button>
          </div>
          <div class="now-progress">
            <span class="dock-time" data-elapsed-label>${fmtTime(position / 1000)}</span>
            <input class="range" type="range" min="0" max="100" step="0.1" value="${nowPercent}" style="--fill:${nowPercent}%" data-progress-range data-range="progress" data-control="main.now.progress" aria-label="正在播放进度" />
            <span class="dock-time is-end" data-total-label>${esc(S.playback.durationLabel || '0:00')}</span>
          </div>
        </div>
      </div>
      <div class="now-lyrics-col">
        <div class="lyrics-head">
          <span class="lyrics-title">${icon('lyrics', 16)} 歌词</span>
          <span class="lyrics-source">${esc(provider)}</span>
        </div>
        <div class="lyrics-scroll" id="lyrics-scroll" tabindex="0" aria-label="歌词">${renderLyricsBody(doc, position)}</div>
      </div>
    </div>
  </section>`;
}

/* ------------------------------------------------------------------------- */
/* Settings                                                                   */
/* ------------------------------------------------------------------------- */

function settingsExampleRows() {
  return [
    'sulafat state',
    'sulafat search search --text "夜曲"',
    'sulafat play --source Search --index 0',
    'sulafat page --name library',
    'sulafat ui inspect',
    'sulafat ui activate --target main.nav.now',
  ];
}

function renderSettingsLegacy() {
  const luaOn = Boolean(S.settings?.luaEnabled);
  const home = S.home || {};
  const enrich = home.lua?.enrichment || {};
  const stats = home.stats || {};
  const onlinePlaylistCount = home.lua?.playlistCount ?? home.onlinePlaylists?.length ?? 0;
  const onlineTrackCount = home.lua?.trackCount ?? stats.onlineCount ?? 0;
  const percent = enrich.total ? Math.round((enrich.done / enrich.total) * 100) : 0;
  const luaStatus = !luaOn
    ? '已关闭 · 纯本地模式，不发起在线补全、在线搜索或在线播放'
    : home.lua?.loading
      ? '正在连接 Lua 音源并准备在线歌单…'
      : home.lua?.error
        ? `在线音源暂时不可用：${home.lua.error}`
        : onlinePlaylistCount
          ? `已连接 · ${onlinePlaylistCount} 张在线歌单 · ${onlineTrackCount} 首试听`
          : '等待连接…';
  const folderValue = S.folderDraft ?? S.settings?.libraryDir ?? '';
  const swatches = S.palette?.swatches || [];
  const examples = settingsExampleRows();
  return `<div class="page-head"><div class="page-head-copy"><p class="eyebrow">SETTINGS · 让 Sulafat 更像你的播放器</p><h1 class="page-title">设置</h1><p class="page-subtitle">管理本地音乐文件夹、Lua 在线音源和 AI 命令行。所有设置都保存在这台电脑上。</p></div></div>
  <div class="settings-layout">
    <section class="settings-card">
      <div class="settings-card-head"><span class="settings-card-icon">${icon('folder', 19)}</span><div class="settings-card-head-copy"><h2>本地音乐文件夹</h2><p>Sulafat 会递归扫描这个文件夹里的 FLAC、MP3、M4A、AAC、OGG、Opus 和 WAV。内嵌封面、同名图片、内嵌歌词和同名 <code>.lrc</code> 都会在本机读取。</p></div></div>
      <div class="setting-row" style="border-top:0;padding-top:0;display:block">
        <label class="setting-label" for="folder-input">音乐文件夹路径</label>
        <div class="folder-control">
          <input id="folder-input" class="text-input" type="text" data-input="folder" data-control="main.settings.folder" aria-label="音乐文件夹路径" value="${esc(folderValue)}" placeholder="例如 C:\\Users\\你\\Music" spellcheck="false" autocomplete="off" />
          <button type="button" class="btn btn-primary" data-action="save-folder" data-control="main.settings.folder.save" aria-label="保存音乐文件夹并开始扫描">${icon('refresh', 15)} 保存并扫描</button>
          <button type="button" class="btn" data-action="scan-now" data-control="main.settings.rescan" aria-label="重新扫描当前音乐文件夹">重新扫描</button>
        </div>
        <div class="setting-stat-row"><span><b>${stats.localCount || 0}</b> 首本地歌曲</span><span><b>${stats.albumCount || 0}</b> 张本地专辑</span><span><b>${stats.localHours || 0}</b> 小时</span>${home.scanning?.scanning ? `<span>扫描中 <b>${home.scanning.done || 0}/${home.scanning.total || '…'}</b></span>` : ''}</div>
        <div class="setting-stat-row"><span>当前曲库：<b>${esc(S.settings?.libraryDir || '')}</b></span></div>
      </div>
    </section>

    <section class="settings-card">
      <div class="settings-card-head"><span class="settings-card-icon">${icon(luaOn ? 'online' : 'offline', 19)}</span><div class="settings-card-head-copy"><h2>Lua 在线音源</h2><p>开启后，本地歌曲会按歌名、歌手和时长匹配音源里同一首歌的封面与歌词；在线歌单和试听也会出现在曲库搜索里。关闭后，Sulafat 就是一个纯本地播放器。</p></div></div>
      <div class="setting-row">
        <div class="setting-row-copy">
          <span class="setting-label" id="lua-switch-label">Lua 在线音源</span>
          <div class="setting-help">${esc(luaStatus)}</div>
        </div>
        <button type="button" class="switch ${luaOn ? 'is-on' : ''}" role="switch" aria-checked="${luaOn}" aria-labelledby="lua-switch-label" data-action="toggle-lua" data-control="main.settings.lua" aria-label="Lua 在线音源"></button>
      </div>
      <div class="setting-row">
        <div class="setting-row-copy">
          <span class="setting-label">本地歌曲自动补全</span>
          <div class="setting-help">${luaOn ? (enrich.running ? `正在匹配《${esc(enrich.currentTitle || '…')}》 · ${enrich.done}/${enrich.total} 首` : enrich.total ? `本次已处理 ${enrich.done} 首（成功匹配或保留本地媒体）` : '没有需要补全的本地歌曲；内嵌封面与同步歌词会被优先保留。') : '已暂停。关闭 Lua 时不会下载封面或歌词；再次开启会复用已有缓存并继续。'}</div>
        </div>
        ${luaOn && enrich.total ? `<span class="tag tag-accent">${enrich.running ? `进行中 ${percent}%` : '已完成'}</span>` : ''}
      </div>
      ${luaOn && enrich.total ? `<div class="progress-line" aria-hidden="true"><span style="width:${percent}%"></span></div>` : ''}
      <div class="setting-row" style="display:block">
        <p style="margin:0;color:var(--text-3);font-size:10.5px">音源说明：NetEase 用于封面与歌词匹配，LRCLIB 作为歌词回退，iTunes Preview 提供可播放的约 30 秒在线试听歌单。${luaOn ? '' : '关闭状态下，后端不会调用这些服务。'}</p>
        <div class="settings-actions">
          <button type="button" class="btn" data-action="refresh-online" data-control="main.settings.refresh-online" aria-label="刷新在线歌单" ${luaOn ? '' : 'disabled'}>${icon('refresh', 14)} 刷新在线歌单</button>
          <button type="button" class="btn btn-ghost" data-action="toggle-lua" data-control="main.settings.lua.text" aria-label="${luaOn ? '关闭 Lua，切换为纯本地模式' : '开启 Lua 在线音源'}">${icon(luaOn ? 'offline' : 'online', 14)} ${luaOn ? '切换为纯本地模式' : '开启 Lua 在线音源'}</button>
        </div>
      </div>
    </section>

    <section class="settings-card">
      <div class="settings-card-head"><span class="settings-card-icon">${icon('sparkles', 19)}</span><div class="settings-card-head-copy"><h2>AI 控制台</h2><p>内置命令行参考 Enji 的两层结构：引擎命令直接读写正在运行的 Sulafat；<code>ui</code> 命令读取运行中界面的语义控件并激活它们，不截图、不用坐标。</p></div></div>
      <div class="cli-grid">
        ${examples.map((example, index) => `<div class="cli-line"><code>${esc(example)}</code><button type="button" class="icon-btn" data-action="copy-text" data-copy="${esc(example)}" data-control="main.settings.copy.${index}" aria-label="复制命令：${esc(example)}">${icon('copy', 14)}</button></div>`).join('')}
      </div>
      <div class="settings-actions">
        <button type="button" class="btn" data-action="open-ai-modal" data-control="main.settings.ai.open" aria-label="打开 AI 控制台完整说明">${icon('external', 15)} 查看完整说明</button>
        <button type="button" class="btn btn-ghost" data-action="copy-text" data-copy="sulafat ui inspect" data-control="main.settings.ai.inspect" aria-label="复制读取界面控件的命令">${icon('copy', 14)} 复制 ui inspect</button>
      </div>
    </section>

    <section class="settings-card">
      <div class="settings-card-head"><span class="settings-card-icon">${icon('disc', 19)}</span><div class="settings-card-head-copy"><h2>专辑强调色</h2><p>没有固定主题色。Sulafat 会从当前专辑封面里取最鲜明的一组色，实时生成按钮、进度条、导航与氛围背景的强调色；文字对比度会自动校准。</p></div></div>
      <div class="setting-row" style="border-top:0;padding-top:0">
        <div class="setting-row-copy"><span class="setting-label">实时取色</span><div class="setting-help" id="theme-source">${S.palette?.source === 'cover' ? '正在从封面取色' : '封面为单色或缺失时由专辑名称派生'}</div><div class="swatch-row" id="theme-swatches">${swatches.map((color) => `<span class="swatch" style="background:${esc(color)}"></span>`).join('')}</div></div>
        <span class="tag tag-accent">${icon('wave', 12)} 跟随专辑</span>
      </div>
    </section>

    <section class="settings-card">
      <div class="settings-card-head"><span class="settings-card-icon">${icon('info', 19)}</span><div class="settings-card-head-copy"><h2>关于 Sulafat</h2><p>本地优先的音乐播放器预览。</p></div></div>
      <div class="about-line"><span>版本</span><b>Sulafat Desktop 预览 0.2.0</b></div>
      <div class="about-line"><span>桌面壳</span><b>Microsoft Edge 应用窗口 + 本地 Node 服务（仅监听 127.0.0.1）</b></div>
      <div class="about-line"><span>界面字体</span><b>Manrope · Instrument Serif（随应用打包，OFL）</b></div>
      <div class="about-line"><span>旧原型</span><b>Rust / Bern / Luau 工程保留在 lilt/，未被本阶段删除</b></div>
    </section>
  </div>`;
}

/* ------------------------------------------------------------------------- */
/* Dock                                                                       */
/* ------------------------------------------------------------------------- */

/* ----------------------------- settings v2 ------------------------------- */

function settingsCategories() {
  return [
    { id: 'appearance', icon: 'disc', title: '外观与布局', subtitle: '专辑强调色、歌词字号与主题' },
    { id: 'audio', icon: 'volume', title: '音频与播放', subtitle: '音量、播放模式与音频格式' },
    { id: 'plugins', icon: 'online', title: '插件与音源', subtitle: 'Lua 在线音源、自动补全与在线歌单' },
    { id: 'storage', icon: 'folder', title: '存储与曲库', subtitle: '音乐文件夹、扫描与缓存' },
    { id: 'ai', icon: 'sparkles', title: 'AI 控制台', subtitle: '命令行、界面控件与自动化' },
    { id: 'about', icon: 'info', title: '关于 Sulafat', subtitle: '版本、技术栈与旧原型' },
  ];
}

function renderSettings() {
  if (S.settingsSection) return renderSettingsSection(S.settingsSection);
  const cats = settingsCategories();
  const so = S.settingsObject || {};
  const localCount = so.storage?.localCount ?? S.home?.stats?.localCount ?? 0;
  const luaOn = Boolean(S.settings?.luaEnabled);
  return `<section class="settings-view">
    <div class="page-head">
      <div class="page-head-copy"><p class="eyebrow">SETTINGS · 都保存在这台电脑上</p><h1 class="page-title">设置</h1><p class="page-subtitle">外观、音频、插件与存储。选择一个分类，查看或调整它。</p></div>
    </div>
    <div class="settings-grid">
      ${cats.map((cat) => `<button type="button" class="setting-tile" data-action="open-settings-section" data-section="${cat.id}" data-control="main.settings.open.${cat.id}" aria-label="打开设置：${cat.title}，${cat.subtitle}">
        <span class="setting-tile-icon">${icon(cat.icon, 21)}</span>
        <span class="setting-tile-copy"><span class="setting-tile-title">${cat.title}</span><span class="setting-tile-subtitle">${cat.subtitle}</span></span>
        <span class="setting-tile-chevron">${icon('chevronRight', 19)}</span>
      </button>`).join('')}
    </div>
    <div class="settings-overview-strip">
      <span><b>${localCount}</b> 首本地歌曲</span>
      <span class="dot-sep"></span>
      <span>${luaOn ? 'Lua 在线音源在线' : '纯本地模式 · 不触网'}</span>
      <span class="dot-sep"></span>
      <span>强调色跟随专辑封面</span>
    </div>
  </section>`;
}

function renderSettingsSection(section) {
  const cat = settingsCategories().find((item) => item.id === section) || settingsCategories()[0];
  let body = '';
  const so = S.settingsObject || {};
  const luaOn = Boolean(S.settings?.luaEnabled);
  if (cat.id === 'appearance') {
    const size = so.appearance?.lyricsSize || S.settings?.lyricsSize || 'standard';
    const sizes = [
      ['standard', '标准'],
      ['large', '大'],
      ['xlarge', '特大'],
    ];
    const swatches = S.palette?.swatches || [];
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('disc', 19)}</span><div class="settings-card-head-copy"><h2>专辑强调色</h2><p>始终跟随正在展示或播放的专辑封面，不提供固定主题色。Sulafat 会从封面里取最鲜明的一组颜色，并自动保证按钮和文字对比度。</p></div></div>
        <div class="setting-row" style="border-top:0;padding-top:0">
          <div class="setting-row-copy"><span class="setting-label">当前强调色</span><div class="setting-help" id="theme-source">${S.palette?.source === 'cover' ? '取自当前专辑封面' : '封面为单色或缺失时由专辑名称稳定派生'}</div><div class="swatch-row" id="theme-swatches">${swatches.map((color) => `<span class="swatch" style="background:${esc(color)}"></span>`).join('')}</div></div>
          <span class="tag tag-accent">${icon('wave', 12)} 跟随专辑</span>
        </div>
      </section>
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('lyrics', 19)}</span><div class="settings-card-head-copy"><h2>歌词字号</h2><p>影响正在播放页的歌词排版。修改会立即保存，并在下次打开时保持。</p></div></div>
        <div class="setting-row" style="border-top:0;padding-top:0">
          <div class="setting-row-copy"><span class="setting-label">字号</span><div class="setting-help">当前：${sizes.find(([value]) => value === size)?.[1] || '标准'}。歌词行仍会随正在唱的位置逐行放大和滚动。</div></div>
          <div class="choice-row" role="group" aria-label="歌词字号">${sizes.map(([value, label]) => `<button type="button" class="choice-chip ${size === value ? 'is-active' : ''}" data-action="set-lyrics-size" data-size="${value}" data-control="main.settings.lyricsSize.${value}" aria-pressed="${size === value ? 'true' : 'false'}" aria-label="歌词字号：${label}">${label}</button>`).join('')}</div>
        </div>
        <div class="lyric-size-preview" aria-label="歌词字号预览">
          <button type="button" class="lyric-line is-near" tabindex="-1">风会记得，一朵花的香</button>
          <button type="button" class="lyric-line is-active" tabindex="-1">我从远方赶来，恰巧你们也在</button>
          <button type="button" class="lyric-line is-far" tabindex="-1">天边是否有一朵云，替我记得你</button>
        </div>
      </section>`;
  } else if (cat.id === 'audio') {
    const mode = so.audio?.mode || S.playback.mode || 'loop';
    const volume = Math.round(Number(so.audio?.volume ?? S.playback.volume ?? 72));
    const modes = [
      ['loop', '列表循环', 'repeat'],
      ['one', '单曲循环', 'repeatOne'],
      ['shuffle', '随机播放', 'shuffle'],
    ];
    const current = S.playback.current;
    const currentInfo = current
      ? `${current.format || '音频'}${current.bitrateKbps ? ` · ${current.bitrateKbps} kbps` : ''}${current.sampleRate ? ` · ${(current.sampleRate / 1000).toFixed(1).replace(/\.0$/, '')} kHz` : ''}${current.bitsPerSample ? ` · ${current.bitsPerSample} bit` : ''}`
      : '尚未播放歌曲';
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('repeat', 19)}</span><div class="settings-card-head-copy"><h2>播放模式</h2><p>决定一首歌播完后发生什么。修改会立即应用到播放栏和正在播放页。</p></div></div>
        <div class="choice-row" role="group" aria-label="播放模式" style="padding-top:2px">${modes.map(([value, label, name]) => `<button type="button" class="choice-chip choice-chip-wide ${mode === value ? 'is-active' : ''}" data-action="set-play-mode" data-mode="${value}" data-control="main.settings.playMode.${value}" aria-pressed="${mode === value ? 'true' : 'false'}" aria-label="播放模式：${label}">${icon(name, 15)} ${label}</button>`).join('')}</div>
      </section>
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('volume', 19)}</span><div class="settings-card-head-copy"><h2>音量</h2><p>和播放栏共用同一个音量，保存在这台电脑上。</p></div></div>
        <div class="setting-row" style="border-top:0;padding-top:0">
          <div class="setting-row-copy"><span class="setting-label">输出音量</span><div class="setting-help">拖动后立即生效。</div></div>
          <div class="settings-volume"><input class="range" type="range" min="0" max="100" step="1" value="${volume}" style="--fill:${volume}%" data-range="volume" data-control="main.settings.volume" aria-label="设置输出音量" /><span data-volume-label>${volume}%</span></div>
        </div>
      </section>
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('wave', 19)}</span><div class="settings-card-head-copy"><h2>音频格式</h2><p>本地音频由 Chromium 音频管线解码，在线试听为 iTunes Preview 片段。扫描时会写出实际格式、码率、采样率和位深。</p></div></div>
        <div class="about-line"><span>当前歌曲</span><b>${esc(current ? `${current.title} — ${current.artist}` : '尚未播放')}</b></div>
        <div class="about-line"><span>当前格式</span><b>${esc(currentInfo)}</b></div>
        <div class="about-line"><span>支持扫描</span><b>FLAC · MP3 · M4A · AAC · OGG · Opus · WAV</b></div>
      </section>`;
  } else if (cat.id === 'plugins') {
    const enrich = S.home?.lua?.enrichment || {};
    const percent = enrich.total ? Math.round((enrich.done / enrich.total) * 100) : 0;
    const onlinePlaylistCount = so.plugins?.playlistCount ?? S.home?.onlinePlaylists?.length ?? 0;
    const onlineTrackCount = so.plugins?.trackCount ?? S.home?.stats?.onlineCount ?? 0;
    const luaStatus = !luaOn
      ? '已关闭 · 纯本地模式，不发起在线补全、在线搜索或在线播放'
      : S.home?.lua?.loading
        ? '正在连接 Lua 音源并准备在线歌单…'
        : S.home?.lua?.error
          ? `在线音源暂时不可用：${S.home.lua.error}`
          : onlinePlaylistCount
            ? `已连接 · ${onlinePlaylistCount} 张在线歌单 · ${onlineTrackCount} 首试听`
            : '等待连接…';
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon(luaOn ? 'online' : 'offline', 19)}</span><div class="settings-card-head-copy"><h2>Lua 在线音源</h2><p>开启后，本地歌曲会按歌名、歌手和时长匹配音源里同一首歌的封面与歌词；在线歌单和试听也会出现在同一个曲库搜索里。关闭后，Sulafat 就是一个纯本地播放器。</p></div></div>
        <div class="setting-row" style="border-top:0;padding-top:0">
          <div class="setting-row-copy"><span class="setting-label" id="lua-switch-label">Lua 在线音源</span><div class="setting-help">${esc(luaStatus)}</div></div>
          <button type="button" class="switch ${luaOn ? 'is-on' : ''}" role="switch" aria-checked="${luaOn}" aria-labelledby="lua-switch-label" data-action="toggle-lua" data-control="main.settings.lua" aria-label="Lua 在线音源"></button>
        </div>
        <div class="setting-row">
          <div class="setting-row-copy"><span class="setting-label">本地歌曲自动补全</span><div class="setting-help">${luaOn ? (enrich.running ? `正在匹配《${esc(enrich.currentTitle || '…')}》 · ${enrich.done}/${enrich.total} 首` : enrich.total ? `本次已处理 ${enrich.done} 首（成功匹配或保留本地媒体）` : '没有需要补全的本地歌曲；内嵌封面与同步歌词会被优先保留。') : '已暂停。关闭 Lua 时不会下载封面或歌词；再次开启会复用已有缓存并继续。'}</div></div>
          ${luaOn && enrich.total ? `<span class="tag tag-accent">${enrich.running ? `进行中 ${percent}%` : '已完成'}</span>` : ''}
        </div>
        ${luaOn && enrich.total ? `<div class="progress-line" aria-hidden="true"><span style="width:${percent}%"></span></div>` : ''}
        <div class="setting-row" style="display:block">
          <p style="margin:0;color:var(--text-3);font-size:10.5px;line-height:1.7">内置适配器：NetEase 做封面与歌词匹配，LRCLIB 做歌词回退，iTunes Preview 提供可播放的约 30 秒在线试听歌单。${luaOn ? '' : '关闭状态下，后端不会调用这些服务。'} 本预览的在线音源是内置适配器；旧 Rust <code>lilt-lua</code> 沙箱未接入此界面。</p>
          <div class="settings-actions">
            <button type="button" class="btn" data-action="refresh-online" data-control="main.settings.refresh-online" aria-label="刷新在线歌单" ${luaOn ? '' : 'disabled'}>${icon('refresh', 14)} 刷新在线歌单</button>
            <button type="button" class="btn btn-ghost" data-action="toggle-lua" data-control="main.settings.lua.text" aria-label="${luaOn ? '关闭 Lua，切换为纯本地模式' : '开启 Lua 在线音源'}">${icon(luaOn ? 'offline' : 'online', 14)} ${luaOn ? '切换为纯本地模式' : '开启 Lua 在线音源'}</button>
          </div>
        </div>
      </section>`;
  } else if (cat.id === 'storage') {
    const storage = so.storage || {};
    const scan = S.home?.scanning || {};
    const folderValue = S.folderDraft ?? S.settings?.libraryDir ?? '';
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('folder', 19)}</span><div class="settings-card-head-copy"><h2>音乐文件夹</h2><p>Sulafat 会递归扫描这个文件夹里的 FLAC、MP3、M4A、AAC、OGG、Opus 和 WAV。内嵌封面、同名图片、内嵌歌词和同名 <code>.lrc</code> 都会先在本机读取；没有的时候才由 Lua 音源补全。</p></div></div>
        <div class="setting-row" style="border-top:0;padding-top:0;display:block">
          <label class="setting-label" for="folder-input">音乐文件夹路径</label>
          <div class="folder-control">
            <input id="folder-input" class="text-input" type="text" data-input="folder" data-control="main.settings.folder" aria-label="音乐文件夹路径" value="${esc(folderValue)}" placeholder="例如 C:\\Users\\你\\Music" spellcheck="false" autocomplete="off" />
            <button type="button" class="btn btn-primary" data-action="save-folder" data-control="main.settings.folder.save" aria-label="保存音乐文件夹并开始扫描">${icon('refresh', 15)} 保存并扫描</button>
            <button type="button" class="btn" data-action="scan-now" data-control="main.settings.rescan" aria-label="重新扫描当前音乐文件夹">重新扫描</button>
          </div>
          <div class="setting-stat-row"><span><b>${storage.localCount ?? S.home?.stats?.localCount ?? 0}</b> 首本地歌曲</span><span><b>${S.home?.stats?.albumCount || 0}</b> 张本地专辑</span><span><b>${S.home?.stats?.localHours || 0}</b> 小时</span>${scan.scanning ? `<span>扫描中 <b>${scan.done || 0}/${scan.total || '…'}</b></span>` : ''}</div>
          <div class="setting-stat-row"><span>当前曲库：<b>${esc(S.settings?.libraryDir || '')}</b></span></div>
          ${scan.scanning ? `<div class="progress-line" aria-hidden="true"><span style="width:${scan.total ? Math.round((scan.done / scan.total) * 100) : 0}%"></span></div>` : ''}
        </div>
      </section>
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('library', 19)}</span><div class="settings-card-head-copy"><h2>缓存与数据</h2><p>封面、歌词与在线歌单缓存，以及曲库索引和设置，都只保存在这台电脑上。</p></div></div>
        <div class="about-line"><span>本地歌曲</span><b>${storage.localCount ?? S.home?.stats?.localCount ?? 0} 首</b></div>
        <div class="about-line"><span>在线试听（仅 Lua 开启时）</span><b>${storage.onlineCount ?? 0} 首</b></div>
        <div class="about-line"><span>封面缓存</span><b>${storage.coverFiles ?? 0} 个文件</b></div>
        <div class="about-line"><span>歌词缓存</span><b>${storage.lyricFiles ?? 0} 个文件</b></div>
        <div class="about-line"><span>数据目录</span><b class="path-value">${esc(storage.cacheDirectory || '')}</b></div>
      </section>`;
  } else if (cat.id === 'ai') {
    const examples = settingsExampleRows();
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('sparkles', 19)}</span><div class="settings-card-head-copy"><h2>AI 控制台</h2><p>内置命令行参考 Enji 的两层结构：引擎命令直接读写正在运行的 Sulafat；<code>ui</code> 命令读取运行中界面的语义控件并激活它们，不截图、不用坐标。</p></div></div>
        <div class="cli-grid">
          ${examples.map((example, index) => `<div class="cli-line"><code>${esc(example)}</code><button type="button" class="icon-btn" data-action="copy-text" data-copy="${esc(example)}" data-control="main.settings.copy.${index}" aria-label="复制命令：${esc(example)}">${icon('copy', 14)}</button></div>`).join('')}
        </div>
        <div class="settings-actions">
          <button type="button" class="btn" data-action="open-ai-modal" data-control="main.settings.ai.open" aria-label="打开 AI 控制台完整说明">${icon('external', 15)} 查看完整说明</button>
          <button type="button" class="btn btn-ghost" data-action="copy-text" data-copy="sulafat ui inspect" data-control="main.settings.ai.inspect" aria-label="复制读取界面控件的命令">${icon('copy', 14)} 复制 ui inspect</button>
        </div>
        <p class="source-footnote">相关页面：首页、搜索、曲库、专辑、艺术家、歌单、队列、正在播放。命令目录见 <code>sulafat catalog</code> 与 <code>desktop/skills/sulafat/SKILL.md</code>。</p>
      </section>`;
  } else {
    body = `
      <section class="settings-card">
        <div class="settings-card-head"><span class="settings-card-icon">${icon('info', 19)}</span><div class="settings-card-head-copy"><h2>关于 Sulafat</h2><p>本地优先的音乐播放器预览。</p></div></div>
        <div class="about-line"><span>版本</span><b>Sulafat Desktop 预览 0.2.0</b></div>
        <div class="about-line"><span>桌面壳</span><b>Microsoft Edge / Chrome 应用窗口 + 本地 Node 服务（仅监听 127.0.0.1）</b></div>
        <div class="about-line"><span>界面字体</span><b>Manrope · Instrument Serif（随应用打包，OFL）</b></div>
        <div class="about-line"><span>旧原型</span><b>Rust / Bern / Luau 工程保留在 lilt/，未被本阶段删除</b></div>
        <div class="about-line"><span>数据与隐私</span><b>本地曲库、红心、歌单、设置与缓存只保存在本机</b></div>
      </section>`;
  }
  return `<section class="settings-view settings-section-view">
    <div class="page-head settings-section-head">
      <div class="page-head-copy"><p class="eyebrow">设置 · ${esc(cat.title.toUpperCase())}</p><h1 class="page-title">${esc(cat.title)}</h1><p class="page-subtitle">${esc(cat.subtitle)}</p></div>
      <div class="page-actions"><button type="button" class="btn" data-action="settings-back" data-control="main.settings.back" aria-label="返回设置分类">${icon('arrowLeft', 15)} 返回设置</button></div>
    </div>
    <div class="settings-layout">${body}</div>
  </section>`;
}

function renderDock() {
  const current = S.playback.current;
  const volume = clamp(Number(S.playback.volume) || 0, 0, 100);
  const positionPercent = S.playback.durationMs ? clamp((S.playback.positionSec * 1000 / S.playback.durationMs) * 100, 0, 100) : 0;
  const mode = S.playback.mode || 'loop';
  const modeIcon = mode === 'shuffle' ? 'shuffle' : mode === 'one' ? 'repeatOne' : 'repeat';
  const modeLabel = mode === 'shuffle' ? '随机播放' : mode === 'one' ? '单曲循环' : '列表循环';
  const isNow = S.view === 'now';
  const currentTime = S.audio && S.audioTrackId === S.playback.currentId && Number.isFinite(S.audio.currentTime) ? S.audio.currentTime : S.playback.positionSec;
  const left = current
    ? `<div class="dock-now">
        <div class="dock-cover">${trackCover(current)}</div>
        <div class="dock-copy">
          <div class="dock-title" title="${esc(current.title)}">${esc(current.title)}</div>
          <div class="dock-artist" title="${esc(S.playback.error || `${current.artist} · ${current.album}`)}">${S.playback.error ? esc(S.playback.error) : `${esc(current.artist)} · ${esc(current.album || '未知专辑')}`}</div>
        </div>
        <button type="button" class="icon-btn dock-like ${current.favorite ? 'is-liked' : ''}" data-action="toggle-like" data-control="main.player.like" aria-label="${current.favorite ? '取消喜欢' : '喜欢'}正在播放的歌曲" aria-pressed="${current.favorite ? 'true' : 'false'}">${icon(current.favorite ? 'heartFilled' : 'heart', 18)}</button>
      </div>`
    : `<div class="dock-now"><div class="dock-cover">${cover('', 'Sulafat', 'Sulafat')}</div><div class="dock-copy"><div class="dock-empty-title">还没有正在播放的歌</div><div class="dock-empty-sub">从曲库里挑一首，或者让 AI 来放</div></div></div>`;
  const center = `<div class="dock-center">
    <div class="dock-controls">
      <button type="button" class="icon-btn dock-mode ${mode !== 'loop' ? 'is-special' : ''}" data-action="player-mode" data-control="main.player.mode" aria-label="切换播放模式，当前：${modeLabel}" title="${modeLabel}">${icon(modeIcon, 18)}${mode !== 'loop' ? '<span class="dock-random-dot"></span>' : ''}</button>
      <button type="button" class="icon-btn dock-prev" data-action="player-prev" data-control="main.player.prev" aria-label="上一首" ${current ? '' : 'disabled'}>${icon('previous', 19)}</button>
      <button type="button" class="dock-play" data-action="player-toggle" data-control="main.player.toggle" aria-label="${isEffectivelyPlaying() ? '暂停' : '播放'}" ${current ? '' : 'disabled'}>${icon(isEffectivelyPlaying() ? 'pause' : 'play', 20)}</button>
      <button type="button" class="icon-btn dock-next" data-action="player-next" data-control="main.player.next" aria-label="下一首" ${current ? '' : 'disabled'}>${icon('next', 19)}</button>
      <span style="width:10px"></span>
    </div>
    <div class="dock-progress">
      <span class="dock-time" data-elapsed-label>${fmtTime(currentTime)}</span>
      <input id="dock-progress" class="range" type="range" min="0" max="100" step="0.1" value="${positionPercent}" style="--fill:${positionPercent}%" data-progress-range data-range="progress" data-control="main.player.progress" aria-label="播放进度" ${current ? '' : 'disabled'} />
      <span class="dock-time is-end" data-total-label>${esc(S.playback.durationLabel || '0:00')}</span>
    </div>
  </div>`;
  const right = `<div class="dock-right">
    <div class="dock-volume">
      ${icon(volume === 0 ? 'volumeMute' : 'volume', 18)}
      <input class="range" type="range" min="0" max="100" step="1" value="${volume}" style="--fill:${volume}%" data-range="volume" data-control="main.player.volume" aria-label="音量" />
    </div>
    <button type="button" class="icon-btn ${S.queueOpen ? 'is-active' : ''}" data-action="queue-toggle" data-control="main.player.queue" aria-label="播放队列，共 ${S.playback.queue?.length || 0} 首" aria-expanded="${S.queueOpen ? 'true' : 'false'}">${icon('queue', 20)}</button>
    <button type="button" class="icon-btn ${isNow ? 'is-active' : ''}" data-action="toggle-now" data-control="main.player.expand" aria-label="${isNow ? '收起歌词页' : '展开歌词页'}" ${current ? '' : 'disabled'}>${icon(isNow ? 'collapse' : 'expand', 19)}</button>
  </div>`;
  dockEl.innerHTML = `${left}${center}${right}`;
}

/* ------------------------------------------------------------------------- */
/* Overlays: queue, modals, toast                                             */
/* ------------------------------------------------------------------------- */

function renderQueueDrawerLegacy() {
  const queue = S.playback.queue || [];
  return `<aside class="queue-drawer" role="dialog" aria-label="播放队列">
    <div class="queue-head">
      <div><span class="queue-title">接下来播放</span><span class="queue-count">${queue.length} 首</span></div>
      <button type="button" class="icon-btn" data-action="queue-close" data-control="main.queue.close" aria-label="关闭播放队列">${icon('close', 17)}</button>
    </div>
    <div class="queue-list">${queue.length
      ? queue
          .map((track, index) => {
            const current = track.id === S.playback.currentId;
            return `<button type="button" class="queue-row ${current ? 'is-current' : ''}" data-action="play-queue" data-index="${index}" data-control="main.queue.item.${index}" aria-label="播放队列第 ${index + 1} 首：${esc(track.title)} — ${esc(track.artist)}" ${current ? 'aria-current="true"' : ''}>
              <span class="mini-cover">${trackCover(track)}</span>
              <span class="queue-copy"><span class="queue-name">${esc(track.title)}</span><span class="queue-artist">${esc(track.artist)}</span></span>
              <span class="queue-side">${current ? eqHtml(S.playback.playing) : esc(track.duration || '')}</span>
            </button>`;
          })
          .join('')
      : '<div class="notice-card" style="margin:14px"><span>队列是空的。</span></div>'}</div>
    <div class="queue-foot">${S.settings?.luaEnabled ? '本地歌曲播完后，在线试听也可以接在同一个队列里。' : '纯本地队列 · 不会请求任何在线资源。'}</div>
  </aside>`;
}

function renderQueueDrawer() {
  const queue = S.playback.queue || [];
  const sortChoices = [
    ['title', '按歌曲名'],
    ['artist', '按歌手名'],
    ['album', '按专辑名'],
    ['duration', '按时长'],
  ];
  return `<aside class="queue-drawer" role="dialog" aria-label="播放队列">
    <div class="queue-head">
      <div><span class="queue-title">接下来播放</span><span class="queue-count">${queue.length} 首</span></div>
      <div class="queue-head-actions">
        <label class="queue-sort-control"><span>排序</span><select class="select-control select-small" data-change="queue-sort" data-control="main.queue.sort" aria-label="队列排序方式" ${queue.length ? '' : 'disabled'}><option value="" ${S.queueSortChoice ? '' : 'selected'}>手动顺序</option>${sortChoices.map(([value, label]) => `<option value="${value}" ${S.queueSortChoice === value ? 'selected' : ''}>${label}</option>`).join('')}</select></label>
        <button type="button" class="icon-btn" data-action="queue-close" data-control="main.queue.close" aria-label="关闭播放队列">${icon('close', 17)}</button>
      </div>
    </div>
    <div class="queue-list">${queue.length
      ? queue
          .map((track, index) => {
            const current = track.id === S.playback.currentId;
            return `<div class="queue-row ${current ? 'is-current' : ''}">
              <button type="button" class="queue-main" data-action="play-queue" data-index="${index}" data-control="main.queue.item.${index}.play" aria-label="播放队列第 ${index + 1} 首：${esc(track.title)} — ${esc(track.artist)}" ${current ? 'aria-current="true"' : ''}>
                <span class="mini-cover">${trackCover(track)}</span>
                <span class="queue-copy"><span class="queue-name">${esc(track.title)}</span><span class="queue-artist">${esc(track.artist)} · ${esc(track.duration || '')}</span></span>
              </button>
              <div class="queue-row-actions">
                ${current ? eqHtml(S.playback.playing) : ''}
                <button type="button" class="queue-mini" data-action="queue-up" data-index="${index}" data-control="main.queue.item.${index}.up" aria-label="队列中上移：${esc(track.title)}" ${index === 0 ? 'disabled' : ''}>${icon('chevronLeft', 15, 'rotate-up')}</button>
                <button type="button" class="queue-mini" data-action="queue-down" data-index="${index}" data-control="main.queue.item.${index}.down" aria-label="队列中下移：${esc(track.title)}" ${index === queue.length - 1 ? 'disabled' : ''}>${icon('chevronRight', 15, 'rotate-down')}</button>
                <button type="button" class="queue-mini queue-remove" data-action="queue-remove" data-index="${index}" data-control="main.queue.item.${index}.remove" aria-label="从队列移除：${esc(track.title)}">${icon('close', 15)}</button>
              </div>
            </div>`;
          })
          .join('')
      : '<div class="notice-card" style="margin:14px"><span>队列是空的。从曲库播一首歌，或者用 AI 排队。</span></div>'}</div>
    <div class="queue-foot">${S.settings?.luaEnabled ? '本地歌曲与 Lua 在线试听可以接在同一个队列里。排序、上移、下移和移除都不会打断正在播放的歌。' : '纯本地队列 · 不会请求任何在线资源。排序和移除不会打断正在播放的歌。'}</div>
  </aside>`;
}

function renderModal() {
  const modal = S.modal;
  if (!modal) return '';
  const close = `<button type="button" class="icon-btn modal-close" data-action="close-modal" data-control="main.modal.close" aria-label="关闭弹窗">${icon('close', 18)}</button>`;
  if (modal.type === 'ai') {
    const examples = settingsExampleRows();
    return `<div class="modal-layer">
      <div class="modal-scrim" data-action="close-modal"></div>
      <section class="modal is-wide" role="dialog" aria-modal="true" aria-label="AI 控制台">
        ${close}
        <p class="modal-kicker">AI · BUILT-IN COMMAND LINE</p>
        <h2 class="modal-title">让 AI 直接操作 Sulafat</h2>
        <p class="modal-copy">命令行在项目根目录：<code>sulafat.cmd</code>（<code>lilt.cmd</code> 为兼容别名；也可直接 <code>node desktop\\src\\cli.js</code>）。所有命令输出 JSON；退出码 0 成功、1 命令失败、2 用法错误、3 应用未运行。把下面的说明交给 AI，它就能直接搜歌、放歌、切页。</p>
        <div class="ai-explainer">
          <div class="ai-explain-box"><b>引擎命令</b><span><code>sulafat search search --text …</code><br><code>sulafat play --source Search --index 0</code><br><code>sulafat state lilt.current</code><br>直接读写正在运行的引擎，界面通过 SSE 自动跟上。</span></div>
          <div class="ai-explain-box"><b>界面会话命令</b><span><code>sulafat ui inspect</code> 返回当前挂载控件的 target、角色、可访问名、状态与值；<code>sulafat ui activate / edit / submit / set-bool / set-number</code> 只操作这些控件，不截图，也不依赖屏幕坐标。</span></div>
        </div>
        <div class="modal-section-label">从这些命令开始</div>
        <div class="ai-copy"><div class="cli-grid">${examples.map((example, index) => `<div class="cli-line"><code>${esc(example)}</code><button type="button" class="icon-btn" data-action="copy-text" data-copy="${esc(example)}" data-control="main.modal.copy.${index}" aria-label="复制命令：${esc(example)}">${icon('copy', 14)}</button></div>`).join('')}</div></div>
        <div class="ai-foot">示例流程：<code>sulafat search search --text "夜曲"</code> → <code>sulafat play --source Search --index 0</code> → <code>sulafat page --name now</code>。切换页面时，<code>sulafat page</code> 实际激活的是侧栏 / 播放条上的界面控件；如果窗口没开，会返回 <code>requires_ui_session</code>。</div>
      </section>
    </div>`;
  }
  if (modal.type === 'new-playlist') {
    return `<div class="modal-layer">
      <div class="modal-scrim" data-action="close-modal"></div>
      <section class="modal" role="dialog" aria-modal="true" aria-label="新建歌单">
        ${close}
        <p class="modal-kicker">NEW PLAYLIST</p>
        <h2 class="modal-title">新建歌单</h2>
        <p class="modal-copy">${modal.pendingTrackId ? '给歌单起个名字，创建后会自动把刚才那首歌放进去。' : '给这张歌单起个名字。之后可以在曲库或搜索里把歌曲加进来。'}</p>
        <input class="text-input modal-input" type="text" id="playlist-name-input" data-input="new-playlist" data-control="main.playlist.name" data-autofocus aria-label="新歌单名称" placeholder="例如：夜晚循环" value="${esc(S.playlistDraft || '')}" maxlength="40" autocomplete="off" />
        <div class="modal-actions"><button type="button" class="btn btn-ghost" data-action="close-modal" data-control="main.playlist.cancel" aria-label="取消新建歌单">取消</button><button type="button" class="btn btn-primary" data-action="create-playlist" data-control="main.playlist.create" aria-label="创建歌单">创建歌单</button></div>
      </section>
    </div>`;
  }
  if (modal.type === 'edit-playlist') {
    const playlist = (S.home?.userPlaylists || []).find((item) => item.id === modal.playlistId) || S.collection || { name: '', description: '' };
    return `<div class="modal-layer">
      <div class="modal-scrim" data-action="close-modal"></div>
      <section class="modal" role="dialog" aria-modal="true" aria-label="编辑歌单">
        ${close}
        <p class="modal-kicker">EDIT PLAYLIST</p>
        <h2 class="modal-title">编辑歌单</h2>
        <p class="modal-copy">修改名称和说明会立即更新在左侧歌单列表和歌单页上。</p>
        <label class="setting-label" for="edit-playlist-name" style="margin-top:16px">歌单名称</label>
        <input class="text-input modal-input" id="edit-playlist-name" type="text" data-input="new-playlist" data-control="main.playlist.edit.name" data-autofocus aria-label="编辑歌单名称" value="${esc(S.playlistDraft ?? playlist.name ?? '')}" maxlength="40" autocomplete="off" />
        <label class="setting-label" for="edit-playlist-description" style="margin-top:12px">歌单说明</label>
        <textarea class="text-input text-area" id="edit-playlist-description" data-input="playlist-description" data-control="main.playlist.edit.description" aria-label="编辑歌单说明" placeholder="写一句这张歌单的心情" maxlength="240">${esc(S.playlistDraftDescription ?? playlist.description ?? '')}</textarea>
        <div class="modal-actions modal-actions-split">
          <button type="button" class="btn btn-danger-soft" data-action="delete-playlist" data-control="main.playlist.edit.delete" aria-label="${modal.confirmDelete ? '确认删除歌单' : '删除这张歌单'}">${icon('close', 14)} ${modal.confirmDelete ? '确认删除歌单' : '删除歌单'}</button>
          <span class="modal-actions-spacer"></span>
          <button type="button" class="btn btn-ghost" data-action="close-modal" data-control="main.playlist.edit.cancel" aria-label="取消编辑歌单">取消</button>
          <button type="button" class="btn btn-primary" data-action="save-playlist-edit" data-control="main.playlist.edit.save" aria-label="保存歌单修改">保存修改</button>
        </div>
        ${modal.confirmDelete ? '<p class="danger-note">再次点击“确认删除歌单”会移除这张歌单；里面的歌曲仍保留在曲库。</p>' : ''}
      </section>
    </div>`;
  }
  if (modal.type === 'track-actions') {
    const track = getTrack(modal.trackId);
    if (!track) return '';
    const playlists = S.favorites || [];
    const fromUserPlaylist = modal.fromPlaylist ? playlists.find((item) => item.id === modal.fromPlaylist) : null;
    return `<div class="modal-layer">
      <div class="modal-scrim" data-action="close-modal"></div>
      <section class="modal" role="dialog" aria-modal="true" aria-label="歌曲操作：${esc(track.title)}">
        ${close}
        <p class="modal-kicker">TRACK ACTIONS</p>
        <h2 class="modal-title">这首歌要做什么？</h2>
        <div class="modal-track"><span class="modal-track-cover">${trackCover(track)}</span><div class="modal-track-copy"><div class="modal-track-title">${esc(track.title)}</div><div class="modal-track-artist">${esc(track.artist)} · ${esc(track.album || '未知专辑')}</div></div></div>
        <div class="modal-small-actions">
          <button type="button" class="btn btn-primary" data-action="play-single" data-track-id="${esc(track.id)}" data-control="main.modal.track.play" aria-label="立即播放 ${esc(track.title)}">${icon('play', 14)} 立即播放</button>
          <button type="button" class="btn" data-action="set-favorite" data-track-id="${esc(track.id)}" data-favorite="${track.favorite ? 'false' : 'true'}" data-control="main.modal.track.like" aria-label="${track.favorite ? '取消喜欢' : '喜欢'} ${esc(track.title)}">${icon(track.favorite ? 'heartFilled' : 'heart', 14)} ${track.favorite ? '取消喜欢' : '喜欢'}</button>
          ${fromUserPlaylist ? `<button type="button" class="btn" data-action="remove-from-playlist" data-playlist-id="${esc(fromUserPlaylist.id)}" data-track-id="${esc(track.id)}" data-control="main.modal.track.remove" aria-label="从歌单移除 ${esc(track.title)}">${icon('close', 14)} 从此歌单移除</button>` : ''}
          ${fromUserPlaylist ? `<button type="button" class="btn" data-action="move-playlist-track" data-playlist-id="${esc(fromUserPlaylist.id)}" data-track-id="${esc(track.id)}" data-direction="up" data-control="main.modal.track.up" aria-label="在歌单中上移 ${esc(track.title)}">↑ 上移</button><button type="button" class="btn" data-action="move-playlist-track" data-playlist-id="${esc(fromUserPlaylist.id)}" data-track-id="${esc(track.id)}" data-direction="down" data-control="main.modal.track.down" aria-label="在歌单中下移 ${esc(track.title)}">↓ 下移</button>` : ''}
        </div>
        <div class="modal-section-label">添加到歌单</div>
        <div class="modal-playlist-list">${playlists.length
          ? playlists.map((playlist, index) => `<button type="button" class="modal-playlist-row" data-action="add-to-playlist" data-playlist-id="${esc(playlist.id)}" data-track-id="${esc(track.id)}" data-control="main.modal.playlist.${index}" aria-label="添加到歌单 ${esc(playlist.name)}">${cover(playlist.cover, playlist.name, `${playlist.name} 封面`, 'mini-cover')}<span>${esc(playlist.name)}</span><span class="row-count">${playlist.count || 0} 首</span>${icon('plus', 15)}</button>`).join('')
          : '<div class="notice-card"><span>还没有自己的歌单。</span></div>'}</div>
        <div class="modal-small-actions"><button type="button" class="btn" data-action="new-playlist-with-track" data-track-id="${esc(track.id)}" data-control="main.modal.new-playlist" aria-label="新建歌单并添加这首歌">${icon('plus', 14)} 新建歌单并添加</button></div>
      </section>
    </div>`;
  }
  return '';
}

function renderOverlays() {
  overlayEl.innerHTML = `${S.queueOpen ? renderQueueDrawer() : ''}${renderModal()}`;
}

function showToast(message, kind = 'info', duration = 3200) {
  clearTimeout(S.toastTimer);
  const iconName = kind === 'error' ? 'info' : 'check';
  toastEl.innerHTML = `<div class="toast" data-kind="${kind}">${icon(iconName, 15)}<span>${esc(message)}</span></div>`;
  S.toastTimer = setTimeout(() => {
    toastEl.innerHTML = '';
  }, duration);
}

function focusModalSoon() {
  requestAnimationFrame(() => {
    const target = overlayEl.querySelector('[data-autofocus]') || overlayEl.querySelector('.modal .btn-primary') || overlayEl.querySelector('.modal-close');
    target?.focus({ preventScroll: true });
  });
}

/* ------------------------------------------------------------------------- */
/* Rendering root                                                             */
/* ------------------------------------------------------------------------- */

function renderView() {
  if (!S.loaded) {
    viewRoot.innerHTML = `<div class="loading-page"><span class="spinner"></span>正在打开 Sulafat…</div>`;
    return;
  }
  if (S.loadError) {
    viewRoot.innerHTML = `<div class="empty-state"><div class="empty-emblem">${icon('info', 25)}</div><h2>Sulafat 暂时没有准备好</h2><p>${esc(S.loadError)}</p><div class="empty-actions"><button type="button" class="btn btn-primary" data-action="retry-page" data-control="main.error.retry" aria-label="重新加载">重试</button></div></div>`;
    return;
  }
  let html = '';
  if (S.view === 'home') html = renderHome();
  else if (S.view === 'search') html = renderSearch();
  else if (S.view === 'library') html = renderLibrary();
  else if (S.view === 'favorites') html = renderFavorites();
  else if (S.view === 'collection') html = renderCollection();
  else if (S.view === 'album') html = renderAlbum();
  else if (S.view === 'artist') html = renderArtist();
  else if (S.view === 'now') html = renderNow();
  else if (S.view === 'settings') html = renderSettings();
  else html = renderHome();
  viewRoot.innerHTML = html;
  if (S.view === 'now') {
    requestAnimationFrame(() => {
      maybeScrollActiveLyric(false);
      refreshAccentWidgets();
    });
  }
  if (S.view === 'settings') refreshAccentWidgets();
}

function captureFocus() {
  const active = document.activeElement;
  if (!active || !active.dataset?.control) return null;
  return {
    control: active.dataset.control,
    start: typeof active.selectionStart === 'number' ? active.selectionStart : null,
    end: typeof active.selectionEnd === 'number' ? active.selectionEnd : null,
  };
}

function restoreFocus(info) {
  if (!info) return;
  const target = document.querySelector(`[data-control="${cssEscape(info.control)}"]`);
  if (!target || target === document.activeElement) return;
  if (typeof target.focus !== 'function') return;
  target.focus({ preventScroll: true });
  if (info.start !== null && typeof target.setSelectionRange === 'function') {
    try {
      target.setSelectionRange(info.start, info.end ?? info.start);
    } catch {
      // Range inputs do not expose text selection.
    }
  }
}

function cssEscape(value) {
  if (window.CSS?.escape) return window.CSS.escape(value);
  return String(value).replace(/["\\]/g, '\\$&');
}

function renderAll() {
  if (!S.loaded) return;
  const focus = captureFocus();
  renderSidebar();
  renderTopbar();
  renderView();
  renderDock();
  renderOverlays();
  restoreFocus(focus);
  syncControls();
}

/* ------------------------------------------------------------------------- */
/* Accessibility-ready control registry                                       */
/* ------------------------------------------------------------------------- */

function isVisible(element) {
  if (!element || !element.isConnected) return false;
  if (element.closest('[hidden]')) return false;
  const style = getComputedStyle(element);
  if (style.display === 'none' || style.visibility === 'hidden') return false;
  return element.getClientRects().length > 0;
}

function implicitRole(element) {
  const tag = element.tagName.toLowerCase();
  if (tag === 'button') return 'button';
  if (tag === 'a') return 'link';
  if (tag === 'input') {
    const type = (element.getAttribute('type') || 'text').toLowerCase();
    if (type === 'range') return 'slider';
    if (type === 'checkbox') return 'checkbox';
    if (type === 'radio') return 'radio';
    if (type === 'search') return 'searchbox';
    return 'textbox';
  }
  if (tag === 'textarea') return 'textbox';
  if (tag === 'select') return 'combobox';
  return element.getAttribute('role') || 'control';
}

function collectControls() {
  const nodes = [...document.querySelectorAll('[data-control]')];
  const controls = [];
  const seen = new Set();
  for (const element of nodes) {
    if (!isVisible(element)) continue;
    const target = element.dataset.control;
    if (!target || seen.has(target)) continue;
    seen.add(target);
    const role = element.getAttribute('role') || implicitRole(element);
    const label = (element.getAttribute('aria-label') || element.innerText || element.getAttribute('placeholder') || target).replace(/\s+/g, ' ').trim().slice(0, 240);
    const disabled = Boolean(element.disabled) || element.getAttribute('aria-disabled') === 'true';
    const item = { target, role, label, enabled: !disabled };
    if (disabled) item.reason = 'disabled';
    const tag = element.tagName.toLowerCase();
    if (tag === 'input' && ['text', 'search', 'range', 'number'].includes(element.type)) {
      item.value = String(element.value ?? '');
    } else if (tag === 'textarea' || tag === 'select') {
      item.value = String(element.value ?? '');
    } else if (role === 'switch' || role === 'checkbox' || tag === 'input') {
      const checked = element.getAttribute('aria-checked') === 'true' || Boolean(element.checked);
      item.checked = checked;
      item.value = String(checked);
    }
    if (role === 'slider') {
      const min = Number(element.min || 0);
      item.value = String(Number(element.value ?? 0) - min);
    }
    controls.push(item);
  }
  return controls;
}

function syncControls() {
  S.controlsScheduled = false;
  if (!S.loaded) return;
  const controls = collectControls();
  const signature = JSON.stringify(controls);
  if (signature === S.controlsSignature) return;
  S.controlsSignature = signature;
  fetch('/api/ui/controls', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ controls }),
  }).catch(() => {});
}

function syncControlsSoon() {
  if (S.controlsScheduled) return;
  S.controlsScheduled = true;
  requestAnimationFrame(() => syncControls());
}

async function handleUiCommand(command) {
  const result = { id: command.id, ok: false };
  try {
    const selector = `[data-control="${cssEscape(command.target)}"]`;
    const element = document.querySelector(selector);
    if (!element) {
      const error = new Error(`当前界面上没有控件 ${command.target}`);
      error.code = 'target_not_found';
      throw error;
    }
    if (!isVisible(element) || element.disabled || element.getAttribute('aria-disabled') === 'true') {
      const error = new Error(`控件 ${command.target} 当前不可用`);
      error.code = 'target_unavailable';
      throw error;
    }
    const tag = element.tagName.toLowerCase();
    const role = element.getAttribute('role') || implicitRole(element);
    const action = command.action;
    if (action === 'activate') {
      element.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'auto' });
      element.click();
    } else if (action === 'focus') {
      element.focus({ preventScroll: false });
    } else if (action === 'edit') {
      if (!(tag === 'input' || tag === 'textarea' || element.isContentEditable)) {
        const error = new Error('目标控件不是可编辑的文本输入');
        error.code = 'target_unavailable';
        throw error;
      }
      element.focus({ preventScroll: false });
      const prototype = tag === 'textarea' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      const descriptor = Object.getOwnPropertyDescriptor(prototype, 'value');
      if (descriptor?.set) descriptor.set.call(element, String(command.value ?? ''));
      else element.value = String(command.value ?? '');
      element.dispatchEvent(new Event('input', { bubbles: true }));
      element.dispatchEvent(new Event('change', { bubbles: true }));
    } else if (action === 'submit') {
      if (role !== 'textbox' && role !== 'searchbox') {
        const error = new Error('只有文本输入控件可以被提交');
        error.code = 'target_unavailable';
        throw error;
      }
      element.focus({ preventScroll: false });
      const form = element.closest('form');
      if (form) form.requestSubmit();
      else element.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true }));
    } else if (action === 'set-bool') {
      if (!['switch', 'checkbox', 'radio'].includes(role)) {
        const error = new Error('目标控件不是开关或复选框');
        error.code = 'target_unavailable';
        throw error;
      }
      const wanted = Boolean(command.value);
      const current = element.getAttribute('aria-checked') === 'true' || Boolean(element.checked);
      if (current !== wanted) {
        element.click();
        await new Promise((resolve) => setTimeout(resolve, 30));
      }
    } else if (action === 'set-number') {
      if (role !== 'slider' && !(tag === 'input' && element.type === 'number')) {
        const error = new Error('目标控件不是滑块或数值输入');
        error.code = 'target_unavailable';
        throw error;
      }
      const desired = Number(command.value);
      const min = Number(element.min || 0);
      const value = (tag === 'input' && element.type === 'range' && command.target.includes('progress'))
        ? desired
        : Number.isFinite(desired)
          ? desired + (tag === 'input' && element.type === 'range' ? 0 : min)
          : NaN;
      // Our sliders use min=0 with a 0–100 domain; the Enji-compatible
      // control value is the value minus min. Both are zero here.
      element.focus({ preventScroll: false });
      const descriptor = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
      if (descriptor?.set) descriptor.set.call(element, String(clamp(value, Number(element.min || 0), Number(element.max || 100))));
      else element.value = String(value);
      element.dispatchEvent(new Event('input', { bubbles: true }));
      element.dispatchEvent(new Event('change', { bubbles: true }));
    } else {
      const error = new Error(`不支持的界面操作：${action}`);
      error.code = 'unknown_ui_action';
      throw error;
    }
    await new Promise((resolve) => setTimeout(resolve, 55));
    syncControls();
    result.ok = true;
  } catch (error) {
    result.ok = false;
    result.code = error.code || 'ui_action_failed';
    result.error = error.message || String(error);
  }
  fetch('/api/ui/result', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(result),
  }).catch(() => {});
}

/* ------------------------------------------------------------------------- */
/* Navigation and actions                                                     */
/* ------------------------------------------------------------------------- */

function mirrorViewLegacy() {
  fetch('/api/ui/page', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ view: S.view, collectionId: S.view === 'collection' ? S.collectionId : null }),
  }).catch(() => {});
}

function closeQueue() {
  if (!S.queueOpen) return;
  S.queueOpen = false;
  renderOverlays();
  renderDock();
  syncControls();
}

function navigateToLegacy(view, options = {}) {
  if (!['home', 'search', 'library', 'favorites', 'settings', 'now'].includes(view)) return;
  const changed = S.view !== view || S.collectionId !== null;
  if (changed && !options.replace) {
    S.backStack.push({ view: S.view, collectionId: S.collectionId });
    if (S.backStack.length > 24) S.backStack.shift();
  }
  S.view = view;
  S.collectionId = null;
  S.collection = null;
  S.collectionError = '';
  S.queueOpen = false;
  if (view === 'settings') S.folderDraft = S.settings?.libraryDir || '';
  if (view === 'library') S.libraryFilter = S.libraryFilter || 'all';
  if (changed || options.forceRender || options.resetScroll) {
    viewRoot.scrollTop = 0;
  }
  if (changed || options.forceRender || options.resetScroll) {
    mirrorView();
    updateThemeForContext();
    renderAll();
    syncControls();
  }
}

async function goCollectionLegacy(id, options = {}) {
  if (!id) return;
  if (S.view !== 'collection' || S.collectionId !== id) {
    S.backStack.push({ view: S.view, collectionId: S.collectionId });
    if (S.backStack.length > 24) S.backStack.shift();
  }
  S.view = 'collection';
  S.collectionId = id;
  S.collection = null;
  S.collectionError = '';
  S.collectionLoading = true;
  S.queueOpen = false;
  viewRoot.scrollTop = 0;
  mirrorView();
  renderAll();
  syncControls();
  await loadCollection(id, { render: true, silent: options.silent });
}

async function navigateBackLegacy() {
  const previous = S.backStack.pop();
  if (!previous) {
    navigateTo('home', { replace: true });
    return;
  }
  if (previous.view === 'collection' && previous.collectionId) {
    S.view = 'collection';
    S.collectionId = previous.collectionId;
    S.collection = null;
    S.collectionError = '';
    S.collectionLoading = true;
    S.queueOpen = false;
    mirrorView();
    renderAll();
    syncControls();
    await loadCollection(previous.collectionId, { render: true });
  } else {
    S.view = previous.view || 'home';
    S.collectionId = null;
    S.collection = null;
    S.collectionError = '';
    S.queueOpen = false;
    if (S.view === 'settings') S.folderDraft = S.settings?.libraryDir || '';
    viewRoot.scrollTop = 0;
    mirrorView();
    updateThemeForContext();
    renderAll();
    syncControls();
  }
}

function resolveContextIdsLegacy(context) {
  if (context === 'search') return [...(S.search.local || []), ...(S.search.online || [])].map((track) => track.id);
  if (context === 'library') return libraryTracksFor().map((track) => track.id);
  if (context === 'favorites') return S.allTracks.filter((track) => track.favorite).map((track) => track.id);
  if (context === 'collection') return (S.collection?.tracks || []).map((track) => track.id);
  if (context === 'home-recent') return (S.home?.recent || []).map((track) => track.id);
  return [];
}

async function playIdList(ids, index, options = {}) {
  const clean = [...new Set((ids || []).filter(Boolean))];
  if (!clean.length) {
    showToast('这个列表里还没有可播放的歌曲', 'error');
    return false;
  }
  const position = clamp(Number(index) || 0, 0, clean.length - 1);
  try {
    const response = await api('/api/engine/play-id', { method: 'POST', body: { trackId: clean[position], queueIds: clean, index: position } });
    if (response?.currentId !== undefined) {
      applyPlayback(response);
      if (!options.noRender) renderAll();
    }
    return true;
  } catch (error) {
    showToast(errorMessage(error), 'error');
    return false;
  }
}

async function playList(context, index) {
  const ids = resolveContextIds(context);
  await playIdList(ids, index);
}

async function playCollection(id, options = {}) {
  try {
    let data = S.collection && S.collection.id === id ? S.collection : null;
    if (!data) data = await api(`/api/collection/${encodeURIComponent(id)}`);
    let ids = (data.tracks || []).map((track) => track.id);
    if (!ids.length) {
      showToast('这张歌单还是空的，先添加一些歌曲', 'error');
      return;
    }
    if (options.shuffle) {
      for (let i = ids.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [ids[i], ids[j]] = [ids[j], ids[i]];
      }
    }
    await playIdList(ids, 0);
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function playerCommand(command, body = {}) {
  try {
    const response = await api(`/api/engine/${command}`, { method: 'POST', body });
    if (response && response.currentId !== undefined) {
      applyPlayback(response);
      renderAll();
    } else if (command === 'next-mode' && response?.mode) {
      S.playback.mode = response.mode;
      renderAll();
    } else if (command === 'set-volume' && response?.currentId !== undefined) {
      applyPlayback(response);
      renderAll();
    } else {
      const bootstrap = await api('/api/bootstrap');
      applyBootstrap(bootstrap);
      S.playback.volume = bootstrap.playback.volume;
      applyPlayback(bootstrap.playback);
      renderAll();
    }
    return response;
  } catch (error) {
    showToast(errorMessage(error), 'error');
    return null;
  }
}

async function togglePlaybackSmart() {
  const playback = S.playback;
  if (!playback.currentId) return;
  if (!playback.desiredPlaying) {
    // Start the already-loaded audio inside the click/key gesture. This still
    // works when a browser applies a stricter autoplay policy than the app
    // launcher's `--autoplay-policy=no-user-gesture-required`.
    let immediate = null;
    if (S.audioTrackId === playback.currentId && S.audioLoaded) immediate = S.audio.play();
    await playerCommand('toggle');
    if (immediate) immediate.catch(handlePlayRejection);
    return;
  }
  if (!playback.playing) {
    try {
      await S.audio.play();
      playback.error = '';
      S.audioErrorReported = false;
      sendPlaybackReport(true);
      renderDock();
      renderView();
      syncControls();
    } catch (error) {
      handlePlayRejection(error);
      renderDock();
    }
    return;
  }
  await playerCommand('toggle');
}

function isEffectivelyPlaying() {
  return Boolean(S.playback.playing || (S.playback.desiredPlaying && !S.playback.error));
}

async function seekToSeconds(seconds) {
  const response = await playerCommand('seek', { positionSec: seconds });
  if (response) {
    S.pendingStartAt = null;
    applyAudioSeek(seconds);
    updateProgressDom();
    updateLyricsHighlight(false);
  }
}

async function toggleCurrentLike() {
  if (!S.playback.currentId) {
    showToast('还没有正在播放的歌曲', 'error');
    return;
  }
  try {
    const result = await api('/api/engine/toggle-like', { method: 'POST', body: {} });
    showToast(result.favorite ? '已加入我喜欢的音乐' : '已取消喜欢');
    await flushScopesNow(['playback', 'tracks', 'home', 'favorites']);
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function flushScopesNow(scopes) {
  try {
    await loadData(scopes);
    renderAll();
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function toggleLua() {
  const next = !S.settings?.luaEnabled;
  try {
    await api('/api/engine/set-lua', { method: 'POST', body: { on: next } });
    showToast(next ? 'Lua 在线音源已开启：自动补全与在线搜索将恢复' : 'Lua 已关闭：现在是纯本地播放器', 'info', 3600);
    await loadData(['all']);
    renderAll();
    syncControls();
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function saveFolder() {
  const input = document.querySelector('[data-control="main.settings.folder"]');
  const folder = (input?.value ?? S.folderDraft ?? '').trim();
  if (!folder) {
    showToast('请输入音乐文件夹路径', 'error');
    input?.focus();
    return;
  }
  try {
    S.folderDraft = folder;
    await api('/api/engine/set-library-folder', { method: 'POST', body: { folder } });
    showToast('已切换音乐文件夹，开始扫描…', 'info', 3600);
    document.activeElement?.blur?.();
    await flushScopesNow(['all']);
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function createPlaylistFromModal() {
  const input = document.querySelector('#playlist-name-input');
  const name = (input?.value ?? S.playlistDraft ?? '').trim();
  if (!name) {
    showToast('给歌单起个名字吧', 'error');
    input?.focus();
    return;
  }
  try {
    const created = await api('/api/playlists', { method: 'POST', body: { name } });
    const pendingTrackId = S.modal?.pendingTrackId || '';
    if (pendingTrackId) {
      await api(`/api/playlists/${encodeURIComponent(created.id)}/tracks`, { method: 'POST', body: { trackId: pendingTrackId } });
    }
    S.playlistDraft = '';
    S.modal = null;
    renderOverlays();
    showToast(pendingTrackId ? '已新建歌单并加入歌曲' : '歌单已创建');
    S.backStack = [];
    await flushScopesNow(['all']);
    await goCollection(created.id);
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

async function copyText(text) {
  try {
    if (navigator.clipboard?.writeText) await navigator.clipboard.writeText(text);
    else throw new Error('clipboard unavailable');
    showToast('命令已复制到剪贴板');
  } catch {
    showToast('无法访问剪贴板，请手动选择文本复制', 'error');
  }
}

/* ------------------------------------------------------------------------- */
/* Event wiring                                                               */
/* ------------------------------------------------------------------------- */

/* ----------------------------- navigation v2 ----------------------------- */

function snapshotLocation() {
  return {
    view: S.view,
    collectionId: S.collectionId,
    albumId: S.albumId,
    artistId: S.artistId,
    settingsSection: S.settingsSection,
    libraryTab: S.libraryTab,
    librarySort: S.librarySort,
    libraryLimit: S.libraryLimit,
  };
}

function pushHistory() {
  S.backStack.push(snapshotLocation());
  if (S.backStack.length > 30) S.backStack.shift();
}

function mirrorView() {
  fetch('/api/ui/page', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      view: S.view,
      collectionId: S.view === 'collection' ? S.collectionId : null,
      albumId: S.view === 'album' ? S.albumId : null,
      artistId: S.view === 'artist' ? S.artistId : null,
      section: S.view === 'settings' ? S.settingsSection || '' : '',
    }),
  }).catch(() => {});
}

function focusSearchBox(selectText = false) {
  const focus = () => {
    const input = document.querySelector('[data-control="main.search.input"]');
    if (!input) return;
    input.focus({ preventScroll: true });
    if (selectText) input.select();
  };
  if (S.view !== 'search') {
    navigateTo('search');
    requestAnimationFrame(focus);
  } else focus();
}

function navigateTo(view, options = {}) {
  if (!['home', 'search', 'library', 'favorites', 'settings', 'now'].includes(view)) return;
  const same =
    S.view === view &&
    S.collectionId === null &&
    S.albumId === null &&
    S.artistId === null &&
    (view !== 'settings' || (!S.settingsSection && !options.keepSettingsSection));
  if (!same && !options.replace) pushHistory();
  S.view = view;
  S.collectionId = null;
  S.collection = null;
  S.collectionError = '';
  S.albumId = null;
  S.album = null;
  S.albumError = '';
  S.artistId = null;
  S.artistDetail = null;
  S.artistError = '';
  if (view !== 'settings' || !options.keepSettingsSection) S.settingsSection = null;
  S.queueOpen = false;
  if (view === 'settings') S.folderDraft = S.settings?.libraryDir || '';
  if (view === 'library' && S.libraryTab === 'online' && !S.settings?.luaEnabled) S.libraryTab = 'local';
  viewRoot.scrollTop = 0;
  mirrorView();
  updateThemeForContext();
  renderAll();
  syncControls();
  if (view === 'search') requestAnimationFrame(() => focusSearchBox(false));
}

function openSettingsSection(section) {
  if (!section) return;
  if (S.view === 'settings' && S.settingsSection === section) return;
  pushHistory();
  S.view = 'settings';
  S.settingsSection = section;
  S.collectionId = null;
  S.collection = null;
  S.albumId = null;
  S.album = null;
  S.artistId = null;
  S.artistDetail = null;
  S.queueOpen = false;
  S.folderDraft = S.settings?.libraryDir || '';
  viewRoot.scrollTop = 0;
  mirrorView();
  updateThemeForContext();
  renderAll();
  syncControls();
}

function closeSettingsSection() {
  const top = S.backStack[S.backStack.length - 1];
  if (top && top.view === 'settings' && !top.settingsSection) S.backStack.pop();
  S.view = 'settings';
  S.settingsSection = null;
  S.queueOpen = false;
  viewRoot.scrollTop = 0;
  mirrorView();
  updateThemeForContext();
  renderAll();
  syncControls();
}

async function openAlbum(id, options = {}) {
  if (!id) return;
  if (S.view !== 'album' || S.albumId !== id) pushHistory();
  S.view = 'album';
  S.albumId = id;
  S.album = null;
  S.albumError = '';
  S.albumLoading = true;
  S.collectionId = null;
  S.collection = null;
  S.artistId = null;
  S.artistDetail = null;
  S.settingsSection = null;
  S.queueOpen = false;
  viewRoot.scrollTop = 0;
  mirrorView();
  renderAll();
  syncControls();
  await loadAlbum(id, { render: true, silent: options.silent });
}

async function openArtist(id, options = {}) {
  if (!id) return;
  if (S.view !== 'artist' || S.artistId !== id) pushHistory();
  S.view = 'artist';
  S.artistId = id;
  S.artistDetail = null;
  S.artistError = '';
  S.artistLoading = true;
  S.collectionId = null;
  S.collection = null;
  S.albumId = null;
  S.album = null;
  S.settingsSection = null;
  S.queueOpen = false;
  viewRoot.scrollTop = 0;
  mirrorView();
  renderAll();
  syncControls();
  await loadArtist(id, { render: true, silent: options.silent });
}

async function goCollection(id, options = {}) {
  if (!id) return;
  if (S.view !== 'collection' || S.collectionId !== id) pushHistory();
  S.view = 'collection';
  S.collectionId = id;
  S.collection = null;
  S.collectionError = '';
  S.collectionLoading = true;
  S.albumId = null;
  S.album = null;
  S.artistId = null;
  S.artistDetail = null;
  S.settingsSection = null;
  S.queueOpen = false;
  viewRoot.scrollTop = 0;
  mirrorView();
  renderAll();
  syncControls();
  await loadCollection(id, { render: true, silent: options.silent });
}

async function navigateBack() {
  const previous = S.backStack.pop();
  if (!previous) {
    navigateTo('home', { replace: true });
    return;
  }
  S.queueOpen = false;
  if (previous.view === 'collection' && previous.collectionId) {
    S.view = 'collection';
    S.collectionId = previous.collectionId;
    S.collection = null;
    S.collectionError = '';
    S.collectionLoading = true;
    S.albumId = null;
    S.album = null;
    S.artistId = null;
    S.artistDetail = null;
    S.settingsSection = null;
    viewRoot.scrollTop = 0;
    mirrorView();
    renderAll();
    syncControls();
    await loadCollection(previous.collectionId, { render: true });
    return;
  }
  if (previous.view === 'album' && previous.albumId) {
    S.view = 'album';
    S.albumId = previous.albumId;
    S.album = null;
    S.albumError = '';
    S.albumLoading = true;
    S.collectionId = null;
    S.collection = null;
    S.artistId = null;
    S.artistDetail = null;
    S.settingsSection = null;
    viewRoot.scrollTop = 0;
    mirrorView();
    renderAll();
    syncControls();
    await loadAlbum(previous.albumId, { render: true });
    return;
  }
  if (previous.view === 'artist' && previous.artistId) {
    S.view = 'artist';
    S.artistId = previous.artistId;
    S.artistDetail = null;
    S.artistError = '';
    S.artistLoading = true;
    S.collectionId = null;
    S.collection = null;
    S.albumId = null;
    S.album = null;
    S.settingsSection = null;
    viewRoot.scrollTop = 0;
    mirrorView();
    renderAll();
    syncControls();
    await loadArtist(previous.artistId, { render: true });
    return;
  }
  S.view = previous.view || 'home';
  S.collectionId = null;
  S.collection = null;
  S.albumId = null;
  S.album = null;
  S.artistId = null;
  S.artistDetail = null;
  S.settingsSection = previous.view === 'settings' ? previous.settingsSection ?? null : null;
  if (previous.libraryTab) S.libraryTab = previous.libraryTab;
  if (previous.librarySort) S.librarySort = previous.librarySort;
  if (previous.libraryLimit) S.libraryLimit = previous.libraryLimit;
  if (S.view === 'settings') S.folderDraft = S.settings?.libraryDir || '';
  viewRoot.scrollTop = 0;
  mirrorView();
  updateThemeForContext();
  renderAll();
  syncControls();
}

function resolveContextIds(context) {
  if (context === 'search') {
    const local = S.search.local || [];
    const online = S.settings?.luaEnabled ? S.search.online || [] : [];
    return [...local, ...online].map((track) => track.id);
  }
  if (context === 'library') return libraryTabItems().map((track) => track.id);
  if (context === 'favorites') return S.allTracks.filter((track) => track.favorite).map((track) => track.id);
  if (context === 'collection') return (S.collection?.tracks || []).map((track) => track.id);
  if (context === 'album') return (S.album?.trackIds || S.album?.tracks?.map((track) => track.id) || []).filter(Boolean);
  if (context === 'artist') return (S.artistDetail?.trackIds || S.artistDetail?.tracks?.map((track) => track.id) || []).filter(Boolean);
  if (context === 'home-recent') return (S.home?.recent || []).map((track) => track.id);
  return [];
}

async function handleClick(event) {
  const target = event.target.closest('[data-action]');
  if (!target) return;
  const action = target.dataset.action;
  if (!action) return;
  if (target.tagName === 'A') event.preventDefault();
  try {
    switch (action) {
      case 'navigate':
        navigateTo(target.dataset.page || 'home');
        break;
      case 'back':
      case 'now-back':
        await navigateBack();
        break;
      case 'toggle-now':
        if (S.view === 'now') await navigateBack();
        else navigateTo('now');
        break;
      case 'open-collection':
        await goCollection(target.dataset.collection);
        break;
      case 'open-album':
        await openAlbum(target.dataset.album);
        break;
      case 'open-artist':
        await openArtist(target.dataset.artist);
        break;
      case 'open-settings-section':
        openSettingsSection(target.dataset.section || '');
        break;
      case 'settings-back':
        closeSettingsSection();
        break;
      case 'hero-prev':
      case 'hero-next': {
        const features = getFeatures();
        if (features.length) {
          const current = heroIndex();
          S.homeFeature = (current + (action === 'hero-next' ? 1 : -1) + features.length) % features.length;
          S.homeFeaturePinned = true;
          updateThemeForContext();
          renderAll();
          syncControls();
        }
        break;
      }
      case 'play-collection':
        await playCollection(target.dataset.collection, { shuffle: false });
        break;
      case 'shuffle-collection':
        await playCollection(target.dataset.collection, { shuffle: true });
        break;
      case 'play-list':
        await playList(target.dataset.context, Number(target.dataset.index));
        break;
      case 'shuffle-context': {
        const ids = resolveContextIds(target.dataset.context);
        for (let i = ids.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [ids[i], ids[j]] = [ids[j], ids[i]];
        }
        await playIdList(ids, 0);
        break;
      }
      case 'play-first-local': {
        const ids = S.allTracks.filter((track) => track.source === 'local').map((track) => track.id);
        if (!ids.length) showToast('本地曲库为空，先去设置音乐文件夹', 'error');
        else await playIdList(ids, 0);
        break;
      }
      case 'play-library': {
        const ids = libraryTabItems().map((track) => track.id);
        await playIdList(ids, 0);
        break;
      }
      case 'shuffle-library': {
        const ids = libraryTabItems().map((track) => track.id);
        for (let i = ids.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [ids[i], ids[j]] = [ids[j], ids[i]];
        }
        await playIdList(ids, 0);
        break;
      }
      case 'library-more':
        S.libraryLimit += 80;
        renderView();
        syncControls();
        break;
      case 'set-library-tab':
        S.libraryTab = target.dataset.tab || 'local';
        S.libraryLimit = 80;
        renderAll();
        syncControls();
        break;
      case 'suggestion': {
        const query = target.dataset.query || '';
        S.searchDraft = query;
        syncTopbarInput();
        await submitSearch(query, { typing: false });
        break;
      }
      case 'clear-search': {
        clearTimeout(S.searchTimer);
        S.searchDraft = '';
        try {
          const response = await api('/api/search/clear', { method: 'POST' });
          S.search = response;
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        if (S.view !== 'search') navigateTo('search'); else renderAll();
        syncControls();
        break;
      }
      case 'set-search-category':
        S.searchCategory = target.dataset.category || 'songs';
        renderView();
        syncControls();
        break;
      case 'set-search-source': {
        S.searchSource = target.dataset.source || 'all';
        S.searchCategory = 'songs';
        renderView();
        syncControls();
        break;
      }
      case 'clear-search-source':
        S.searchSource = 'all';
        renderView();
        syncControls();
        break;
      case 'play-search-group': {
        const groupName = target.dataset.group || '';
        const group = (S.search[groupName] || [])[Number(target.dataset.index)];
        if (group?.trackIds?.length) {
          await playIdList(group.trackIds, 0);
        } else showToast('这组在线结果暂时不可播放', 'error');
        break;
      }
      case 'play-artist': {
        const ids = resolveContextIds('artist');
        if (ids.length) await playIdList(ids, 0);
        break;
      }
      case 'shuffle-artist': {
        const ids = resolveContextIds('artist');
        for (let i = ids.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [ids[i], ids[j]] = [ids[j], ids[i]];
        }
        await playIdList(ids, 0);
        break;
      }
      case 'toggle-lua':
        await toggleLua();
        break;
      case 'refresh-online':
        try {
          await api('/api/engine/refresh-online', { method: 'POST', body: {} });
          showToast('正在刷新在线歌单与封面…');
          scheduleRefresh(['online', 'home', 'settings']);
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      case 'toggle-like':
        await toggleCurrentLike();
        break;
      case 'set-favorite': {
        const trackId = target.dataset.trackId;
        const favorite = target.dataset.favorite === 'true';
        try {
          await api('/api/engine/set-favorite', { method: 'POST', body: { trackId, favorite } });
          showToast(favorite ? '已加入我喜欢的音乐' : '已取消喜欢');
          await flushScopesNow(['playback', 'tracks', 'home', 'favorites']);
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'track-menu':
        S.modal = { type: 'track-actions', trackId: target.dataset.trackId, fromPlaylist: target.dataset.fromPlaylist || null, pendingTrackId: '' };
        renderOverlays();
        focusModalSoon();
        syncControls();
        break;
      case 'play-single': {
        const trackId = target.dataset.trackId;
        S.modal = null;
        renderOverlays();
        await playIdList([trackId], 0);
        break;
      }
      case 'add-to-playlist': {
        const playlistId = target.dataset.playlistId;
        const trackId = target.dataset.trackId;
        try {
          await api(`/api/playlists/${encodeURIComponent(playlistId)}/tracks`, { method: 'POST', body: { trackId } });
          S.modal = null;
          renderOverlays();
          showToast('已添加到歌单');
          await flushScopesNow(['all']);
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'remove-from-playlist': {
        const playlistId = target.dataset.playlistId;
        const trackId = target.dataset.trackId;
        try {
          await api(`/api/playlists/${encodeURIComponent(playlistId)}/tracks/${encodeURIComponent(trackId)}`, { method: 'DELETE' });
          S.modal = null;
          renderOverlays();
          showToast('已从歌单移除');
          await flushScopesNow(['all']);
          if (S.view === 'collection' && S.collectionId === playlistId) await loadCollection(playlistId, { render: true });
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'edit-playlist': {
        const playlistId = target.dataset.playlistId || S.collectionId;
        const playlist = (S.home?.userPlaylists || []).find((item) => item.id === playlistId);
        S.modal = { type: 'edit-playlist', playlistId, confirmDelete: false };
        S.playlistDraft = playlist?.name || S.collection?.name || '';
        S.playlistDraftDescription = playlist?.description || S.collection?.description || '';
        renderOverlays();
        focusModalSoon();
        syncControls();
        break;
      }
      case 'save-playlist-edit': {
        const playlistId = S.modal?.playlistId;
        if (!playlistId) break;
        const name = document.querySelector('#edit-playlist-name')?.value ?? S.playlistDraft ?? '';
        const description = document.querySelector('#edit-playlist-description')?.value ?? S.playlistDraftDescription ?? '';
        try {
          await api(`/api/playlists/${encodeURIComponent(playlistId)}`, { method: 'PATCH', body: { name, description } });
          S.modal = null;
          renderOverlays();
          showToast('歌单信息已更新');
          await flushScopesNow(['all']);
          if (S.view === 'collection' && S.collectionId === playlistId) await loadCollection(playlistId, { render: true });
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'delete-playlist': {
        const modalState = S.modal;
        if (!modalState?.playlistId) break;
        if (!modalState.confirmDelete) {
          S.modal = { ...modalState, confirmDelete: true };
          renderOverlays();
          syncControls();
          break;
        }
        try {
          const playlistId = modalState.playlistId;
          await api(`/api/playlists/${encodeURIComponent(playlistId)}`, { method: 'DELETE' });
          S.modal = null;
          renderOverlays();
          showToast('歌单已删除，歌曲仍保留在曲库');
          await flushScopesNow(['all']);
          if (S.view === 'collection' && S.collectionId === playlistId) {
            S.view = 'library';
            S.collectionId = null;
            S.collection = null;
            viewRoot.scrollTop = 0;
            mirrorView();
            renderAll();
            syncControls();
          }
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'move-playlist-track': {
        const playlistId = target.dataset.playlistId;
        const trackId = target.dataset.trackId;
        const direction = target.dataset.direction || 'up';
        try {
          await api(`/api/playlists/${encodeURIComponent(playlistId)}/reorder`, { method: 'POST', body: { trackId, direction } });
          showToast(direction === 'up' ? '已在歌单中上移' : '已在歌单中下移');
          await flushScopesNow(['all']);
          if (S.view === 'collection' && S.collectionId === playlistId) await loadCollection(playlistId, { render: true });
          if (S.modal?.type === 'track-actions') {
            // Keep the modal if the track is still in the list; refresh its content.
            renderOverlays();
            syncControls();
          }
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'set-play-mode': {
        const mode = target.dataset.mode || 'loop';
        const response = await playerCommand('set-mode', { mode });
        if (response) {
          showToast(mode === 'loop' ? '播放模式：列表循环' : mode === 'one' ? '播放模式：单曲循环' : '播放模式：随机播放');
          await flushScopesNow(['settings', 'playback']);
        }
        break;
      }
      case 'set-lyrics-size': {
        const size = target.dataset.size || 'standard';
        try {
          await api('/api/engine/set-lyrics-size', { method: 'POST', body: { size } });
          showToast(size === 'standard' ? '歌词字号：标准' : size === 'large' ? '歌词字号：大' : '歌词字号：特大');
          await flushScopesNow(['settings', 'playback']);
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      }
      case 'new-playlist':
        S.modal = { type: 'new-playlist', pendingTrackId: '' };
        S.playlistDraft = '';
        renderOverlays();
        focusModalSoon();
        syncControls();
        break;
      case 'new-playlist-with-track': {
        const trackId = target.dataset.trackId;
        S.modal = { type: 'new-playlist', pendingTrackId: trackId };
        S.playlistDraft = '';
        renderOverlays();
        focusModalSoon();
        syncControls();
        break;
      }
      case 'create-playlist':
        await createPlaylistFromModal();
        break;
      case 'close-modal':
        S.modal = null;
        renderOverlays();
        syncControls();
        break;
      case 'open-ai-modal':
        S.modal = { type: 'ai' };
        renderOverlays();
        focusModalSoon();
        syncControls();
        break;
      case 'copy-text':
        await copyText(target.dataset.copy || '');
        break;
      case 'player-toggle':
        await togglePlaybackSmart();
        break;
      case 'player-next':
        await playerCommand('next-song');
        break;
      case 'player-prev':
        await playerCommand('previous-song');
        break;
      case 'player-mode':
        await playerCommand('next-mode');
        break;
      case 'queue-toggle':
        S.queueOpen = !S.queueOpen;
        renderOverlays();
        renderDock();
        syncControls();
        break;
      case 'queue-close':
        closeQueue();
        break;
      case 'play-queue':
        await playerCommand('play-queue', { index: Number(target.dataset.index) });
        break;
      case 'queue-up':
      case 'queue-down': {
        const index = Number(target.dataset.index);
        const delta = action === 'queue-up' ? -1 : 1;
        await playerCommand('queue-move', { from: index, to: index + delta });
        S.queueSortChoice = '';
        renderAll();
        syncControls();
        break;
      }
      case 'queue-remove': {
        const index = Number(target.dataset.index);
        await playerCommand('queue-remove', { index });
        S.queueSortChoice = '';
        if (!S.playback.queueIds?.length) S.queueOpen = false;
        renderAll();
        syncControls();
        break;
      }
      case 'seek-lyric': {
        const ms = Number(target.dataset.timeMs);
        if (Number.isFinite(ms)) await seekToSeconds(ms / 1000);
        break;
      }
      case 'save-folder':
        await saveFolder();
        break;
      case 'scan-now':
        try {
          await api('/api/engine/rescan', { method: 'POST', body: {} });
          showToast('已重新开始扫描音乐文件夹');
          scheduleRefresh(['scan', 'settings']);
        } catch (error) {
          showToast(errorMessage(error), 'error');
        }
        break;
      case 'retry-page':
        S.loadError = '';
        await initData();
        break;
      default:
        break;
    }
  } catch (error) {
    showToast(errorMessage(error), 'error');
  }
}

function syncTopbarInput() {
  const input = document.querySelector('[data-control="main.search.input"]');
  if (input) {
    input.value = S.searchDraft;
    const clear = document.querySelector('[data-control="main.search.clear"]');
    if (clear) clear.style.visibility = S.searchDraft ? 'visible' : 'hidden';
  }
}

async function submitSearch(query, options = {}) {
  clearTimeout(S.searchTimer);
  const text = String(query ?? '').trim();
  if (S.view !== 'search') {
    navigateTo('search', { replace: false });
  }
  if (!text) {
    S.searchDraft = '';
    S.searchCategory = 'songs';
    S.searchSource = 'all';
    try {
      const response = await api('/api/search/clear', { method: 'POST' });
      S.search = response;
    } catch (error) {
      showToast(errorMessage(error), 'error');
    }
    renderAll();
    syncControls();
    return;
  }
  const queryChanged = S.search.query !== text;
  if (queryChanged) {
    S.searchCategory = 'songs';
    S.searchSource = 'all';
  }
  S.search = {
    ...S.search,
    query: text,
    loading: Boolean(S.settings?.luaEnabled) || S.search.loading,
    local: queryChanged ? [] : S.search.local,
    online: queryChanged ? [] : S.search.online,
    localCount: queryChanged ? 0 : S.search.localCount,
    onlineCount: queryChanged ? 0 : S.search.onlineCount,
    ...(queryChanged ? { albums: [], onlineAlbums: [], artists: [], onlineArtists: [], sources: [], albumCount: 0, artistCount: 0 } : {}),
  };
  renderView();
  syncControls();
  try {
    const response = await api('/api/search', { method: 'POST', body: { query: text } });
    if (S.searchDraft.trim() === text || S.search.query === text) {
      S.search = response;
      S.searchDraft = response.query;
    }
    renderAll();
    syncControls();
  } catch (error) {
    if (S.search.query === text) S.search = { ...S.search, loading: false, onlineError: errorMessage(error) };
    showToast(errorMessage(error), 'error');
    renderAll();
    syncControls();
  }
}

function handleInput(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  const inputKind = target.dataset.input;
  if (inputKind === 'search') {
    S.searchDraft = target.value;
    const clear = document.querySelector('[data-control="main.search.clear"]');
    if (clear) clear.style.visibility = S.searchDraft ? 'visible' : 'hidden';
    clearTimeout(S.searchTimer);
    S.searchTimer = setTimeout(() => {
      if (S.searchDraft.trim() === (S.search.query || '') && S.search.query) return;
      submitSearch(S.searchDraft, { typing: true });
    }, 320);
    syncControlsSoon();
  } else if (inputKind === 'folder') {
    S.folderDraft = target.value;
    syncControlsSoon();
  } else if (inputKind === 'new-playlist') {
    S.playlistDraft = target.value;
    syncControlsSoon();
  } else if (inputKind === 'playlist-description') {
    S.playlistDraftDescription = target.value;
    syncControlsSoon();
  } else if (target.dataset.range === 'volume') {
    const value = Number(target.value);
    target.style.setProperty('--fill', `${value}%`);
    S.playback.volume = value;
    audioEl.volume = clamp(value / 100, 0, 1);
    audioEl.muted = value === 0;
    document.querySelectorAll('[data-volume-label]').forEach((label) => {
      label.textContent = `${Math.round(value)}%`;
    });
    syncControlsSoon();
  } else if (target.dataset.range === 'progress') {
    S.seekingProgress = true;
    const value = Number(target.value);
    target.style.setProperty('--fill', `${value}%`);
    document.querySelectorAll('[data-elapsed-label]').forEach((label) => {
      label.textContent = fmtTime(((S.playback.durationMs || 0) / 1000) * (value / 100));
    });
    syncControlsSoon();
  }
}

async function handleChange(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  if (target.dataset.change === 'library-sort') {
    S.librarySort = target.value || 'title';
    S.libraryLimit = 80;
    renderView();
    syncControls();
  } else if (target.dataset.change === 'queue-sort') {
    const by = target.value;
    if (!by) {
      S.queueSortChoice = '';
      syncControls();
      return;
    }
    const response = await playerCommand('queue-sort', { by, direction: 'asc' });
    if (response) {
      S.queueSortChoice = by;
      const label = by === 'title' ? '歌曲名' : by === 'artist' ? '歌手名' : by === 'album' ? '专辑名' : '时长';
      showToast(`播放队列已按${label}排序，正在播放的歌保持不动`);
      renderAll();
      syncControls();
    }
  } else if (target.dataset.range === 'volume') {
    const value = Number(target.value);
    S.seekingProgress = false;
    await playerCommand('set-volume', { volume: value });
  } else if (target.dataset.range === 'progress') {
    const value = Number(target.value);
    S.seekingProgress = false;
    const response = await playerCommand('seek', { progress: value / 100 });
    if (response) updateLyricsHighlight(false);
  }
}

function handleSubmit(event) {
  const form = event.target;
  if (!(form instanceof HTMLElement) || form.dataset.form !== 'search') return;
  event.preventDefault();
  clearTimeout(S.searchTimer);
  submitSearch(S.searchDraft, { typing: false });
}

function handleKeydown(event) {
  const target = event.target;
  const isTyping = target instanceof HTMLElement && (['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName) || target.isContentEditable);
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    focusSearchBox(true);
    return;
  }
  if (event.key === 'Escape') {
    if (S.modal) {
      S.modal = null;
      renderOverlays();
      syncControls();
    } else if (S.queueOpen) closeQueue();
    else if (isTyping && target.dataset.input === 'search') target.blur();
    return;
  }
  if (!isTyping && event.code === 'Space' && !event.ctrlKey && !event.altKey && !event.metaKey) {
    if (S.playback.currentId) {
      event.preventDefault();
      togglePlaybackSmart();
    }
  }
  if (!isTyping && (event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    if (S.playback.currentId) {
      event.preventDefault();
      togglePlaybackSmart();
    }
  }
  if (target instanceof HTMLInputElement && target.dataset.input === 'new-playlist' && event.key === 'Enter') {
    event.preventDefault();
    createPlaylistFromModal();
  }
}

let lastFocusedControl = '';
function handleFocusIn(event) {
  const target = event.target;
  if (target instanceof HTMLElement && target.dataset.control) lastFocusedControl = target.dataset.control;
}

function bindDocumentEvents() {
  document.addEventListener('click', handleClick);
  document.addEventListener('input', handleInput);
  document.addEventListener('change', handleChange);
  document.addEventListener('submit', handleSubmit);
  document.addEventListener('keydown', handleKeydown);
  document.addEventListener('focusin', handleFocusIn);
  document.addEventListener(
    'error',
    (event) => {
      const image = event.target;
      if (!(image instanceof HTMLImageElement) || !image.classList.contains('cover-img')) return;
      const seed = image.dataset.coverSeed || image.alt || 'Sulafat';
      const fallback = document.createElement('div');
      fallback.className = 'cover-img cover-fallback';
      fallback.style.setProperty('--fallback-hue', String(hashHue(seed)));
      fallback.setAttribute('role', 'img');
      fallback.setAttribute('aria-label', image.alt || `${seed} 的封面`);
      const span = document.createElement('span');
      span.textContent = initialOf(seed);
      fallback.appendChild(span);
      image.replaceWith(fallback);
    },
    true,
  );
}

/* ------------------------------------------------------------------------- */
/* Event stream, view mirroring, boot                                         */
/* ------------------------------------------------------------------------- */

function connectEvents() {
  if (S.eventSource) S.eventSource.close();
  const source = new EventSource('/api/events');
  S.eventSource = source;
  source.addEventListener('refresh', (event) => {
    try {
      const data = JSON.parse(event.data);
      scheduleRefresh(data.scopes || ['all']);
    } catch {
      scheduleRefresh(['all']);
    }
  });
  source.addEventListener('ui.command', (event) => {
    try {
      handleUiCommand(JSON.parse(event.data));
    } catch {
      // A malformed bridge message must not break the UI.
    }
  });
  source.addEventListener('shutdown', () => {
    S.serverStopped = true;
    showToast('本地服务已停止。可以关闭此窗口。', 'error', 8000);
  });
  source.onopen = () => {
    S.serverStopped = false;
    scheduleRefresh(['all']);
  };
  source.onerror = () => {
    // EventSource reconnects on its own.
  };
}

async function heartbeat() {
  if (S.serverStopped) return;
  try {
    await fetch('/api/ui/heartbeat', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        view: S.view,
        collectionId: S.view === 'collection' ? S.collectionId : null,
        albumId: S.view === 'album' ? S.albumId : null,
        artistId: S.view === 'artist' ? S.artistId : null,
        section: S.view === 'settings' ? S.settingsSection || '' : '',
      }),
    });
  } catch {
    // Keep trying; EventSource reports reconnect state separately.
  }
}

async function initData() {
  try {
    await loadData(['all'], true);
    S.loadError = '';
    if (S.view === 'collection' && S.collectionId) await loadCollection(S.collectionId, { silent: true });
    renderAll();
    syncControls();
    if (!S.heartbeat) {
      heartbeat();
      S.heartbeat = setInterval(heartbeat, 2000);
    }
  } catch (error) {
    S.loadError = errorMessage(error);
    S.loaded = true;
    renderAll();
  }
}

async function boot() {
  bindDocumentEvents();
  bindAudioEvents();
  await initData();
  if (!S.loaded) S.loaded = true;
  connectEvents();
  syncControls();
  // A small delayed refresh keeps the first paint fast even when a large
  // library is still being read in the background.
  setTimeout(() => scheduleRefresh(['scan']), 1200);
}

boot().catch((error) => {
  S.loadError = errorMessage(error);
  S.loaded = true;
  renderAll();
});
