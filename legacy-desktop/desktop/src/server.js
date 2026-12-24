import http from 'node:http';
import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { LiltEngine } from './engine.js';
import { AppError, clamp, nowIso, readJson, sha1 } from './util.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PUBLIC_DIR = path.resolve(__dirname, '..', 'public');
const VERSION = '0.2.0';

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2',
  '.ico': 'image/x-icon',
};

const AUDIO_MIME = {
  '.flac': 'audio/flac',
  '.mp3': 'audio/mpeg',
  '.wav': 'audio/wav',
  '.m4a': 'audio/mp4',
  '.aac': 'audio/aac',
  '.ogg': 'audio/ogg',
  '.oga': 'audio/ogg',
  '.opus': 'audio/ogg',
};

function sendJson(res, status, data) {
  const body = Buffer.from(JSON.stringify(data));
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Length': body.length,
    'Cache-Control': 'no-store',
  });
  res.end(body);
}

function sendError(res, error) {
  const status = Number(error?.status) || 500;
  const code = error?.code || 'internal_error';
  const message = error?.message || String(error);
  sendJson(res, status, { error: { code, message } });
}

async function readJsonBody(req, limitBytes = 2 * 1024 * 1024) {
  const chunks = [];
  let length = 0;
  for await (const chunk of req) {
    length += chunk.length;
    if (length > limitBytes) throw new AppError('body_too_large', '请求体过大', 413);
    chunks.push(chunk);
  }
  if (!length) return {};
  try {
    return JSON.parse(Buffer.concat(chunks).toString('utf8'));
  } catch {
    throw new AppError('invalid_json', '请求体不是有效的 JSON', 400);
  }
}

function parseRange(header, total) {
  if (!header) return null;
  const match = /^bytes=(\d*)-(\d*)$/.exec(String(header).trim());
  if (!match) return null;
  if (total <= 0) return { start: 0, end: 0, invalid: true };
  let start = match[1] === '' ? null : Number(match[1]);
  let end = match[2] === '' ? null : Number(match[2]);
  if (start === null && end === null) return null;
  if (start === null) {
    const suffix = Math.min(total, end);
    start = total - suffix;
    end = total - 1;
  } else if (end === null || end >= total) {
    end = total - 1;
  }
  if (!Number.isFinite(start) || !Number.isFinite(end) || start > end || start >= total || start < 0) {
    return { invalid: true };
  }
  return { start, end };
}

async function serveLocalAudio(req, res, file, ext) {
  let stat;
  try {
    stat = await fsp.stat(file);
  } catch {
    throw new AppError('track_file_missing', '本地音频文件已被移动或删除', 404);
  }
  if (!stat.isFile()) throw new AppError('track_file_missing', '本地音频文件不可用', 404);
  const total = stat.size;
  const mime = AUDIO_MIME[ext] || 'application/octet-stream';
  const range = parseRange(req.headers.range, total);
  if (range?.invalid) {
    res.writeHead(416, { 'Content-Range': `bytes */${total}` });
    res.end();
    return;
  }
  const start = range?.start ?? 0;
  const end = range?.end ?? Math.max(0, total - 1);
  const headers = {
    'Content-Type': mime,
    'Accept-Ranges': 'bytes',
    'Cache-Control': 'no-store',
    'Content-Length': end - start + 1,
  };
  if (range) headers['Content-Range'] = `bytes ${start}-${end}/${total}`;
  res.writeHead(range ? 206 : 200, headers);
  if (req.method === 'HEAD') {
    res.end();
    return;
  }
  await pipeline(fs.createReadStream(file, { start, end }), res);
}

async function serveRemoteAudio(req, res, engine, track) {
  if (!engine.settings.luaEnabled || !track.previewUrl) {
    throw new AppError('not_found', '在线音源已关闭或该曲目不可播放', 404);
  }
  const controller = new AbortController();
  res.on('close', () => controller.abort());
  const headers = { 'User-Agent': 'Mozilla/5.0 Lilt/0.2' };
  if (req.headers.range) headers.Range = req.headers.range;
  let upstream;
  try {
    upstream = await fetch(track.previewUrl, { headers, signal: controller.signal, redirect: 'follow' });
  } catch (error) {
    if (controller.signal.aborted) return;
    throw new AppError('provider_unreachable', '在线试听暂时不可用', 502);
  }
  if (!upstream.ok) {
    throw new AppError('provider_http_error', `在线试听源返回 HTTP ${upstream.status}`, 502);
  }
  const responseHeaders = {
    'Content-Type': upstream.headers.get('content-type') || 'audio/mp4',
    'Accept-Ranges': upstream.headers.get('accept-ranges') || 'bytes',
    'Cache-Control': 'no-store',
  };
  if (upstream.headers.get('content-length')) responseHeaders['Content-Length'] = upstream.headers.get('content-length');
  if (upstream.headers.get('content-range')) responseHeaders['Content-Range'] = upstream.headers.get('content-range');
  res.writeHead(upstream.status === 206 ? 206 : 200, responseHeaders);
  if (req.method === 'HEAD' || !upstream.body) {
    res.end();
    return;
  }
  try {
    await pipeline(Readable.fromWeb(upstream.body), res);
  } catch {
    // The player closes its range request when the user seeks or switches
    // tracks; that is a normal aborted response, not an HTTP failure.
  }
}

function defaultDataDir() {
  if (process.env.LILT_DATA_DIR) return path.resolve(process.env.LILT_DATA_DIR);
  const base = process.env.LOCALAPPDATA || process.env.APPDATA || path.join(process.env.HOME || process.cwd(), '.local', 'share');
  return path.join(base, 'Lilt');
}

export async function createLiltServer(options = {}) {
  const dataDir = path.resolve(options.dataDir || defaultDataDir());
  fs.mkdirSync(dataDir, { recursive: true });
  const logFile = path.join(dataDir, 'server.log');
  const log = (line) => {
    const text = `${nowIso()} ${line}`;
    try {
      fs.appendFileSync(logFile, text + '\n', 'utf8');
    } catch {
      // A log write failure must not fail a request.
    }
    if (options.verbose !== false) console.error(text);
  };
  let engine = options.engine ?? null;
  const sseClients = new Set();
  const pendingUi = new Map();
  let uiCommandSeq = 0;
  let server = null;
  let baseUrl = '';
  let closing = false;

  function isUiConnected() {
    return Date.now() - engine.ui.lastSeenAt < 8500;
  }

  function broadcast(event, data) {
    const payload = `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
    for (const client of sseClients) {
      try {
        client.write(payload);
      } catch {
        sseClients.delete(client);
      }
    }
  }

  engine = engine ?? new LiltEngine({
    dataDir,
    fetchImpl: options.fetchImpl ?? fetch,
    libraryDirOverride: options.libraryDirOverride,
    isUiConnected,
  });
  if (options.luaEnabled !== undefined && engine.settings.luaEnabled !== Boolean(options.luaEnabled)) {
    // Applied without a network start; createLiltServer's caller may start later.
    engine.settings.luaEnabled = Boolean(options.luaEnabled);
    engine.saveSettings();
  }

  const onRefresh = (scopes) => {
    broadcast('refresh', { scopes, revision: engine.revision });
  };
  engine.on('refresh', onRefresh);
  engine.on('log', (message) => log(message));

  function resolveUiPending(id, payload) {
    const pending = pendingUi.get(id);
    if (!pending) return;
    clearTimeout(pending.timer);
    pendingUi.delete(id);
    if (payload.ok) pending.resolve(payload.value ?? { ok: true });
    else pending.reject(new AppError(payload.code || 'ui_action_failed', payload.error || '界面未能完成操作', 409));
  }

  function dispatchUiCommand(target, action, value) {
    if (!isUiConnected()) throw new AppError('requires_ui_session', '没有正在运行的 Sulafat / 天琴 界面，请先运行 sulafat open', 409);
    const control = engine.ui.controls.find((item) => item.target === target);
    if (!control) throw new AppError('target_not_found', `当前界面上没有控件 ${target}`, 404);
    if (control.enabled === false) {
      throw new AppError('target_unavailable', `控件 ${target} 当前不可用（${control.reason || 'disabled'}）`, 409);
    }
    const id = `uicmd-${++uiCommandSeq}`;
    const promise = new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        pendingUi.delete(id);
        reject(new AppError('ui_timeout', `界面没有在限定时间内完成 ${action}（${target}）`, 504));
      }, Number(options.uiTimeoutMs) || 5000);
      pendingUi.set(id, { resolve, reject, timer });
    });
    const command = { id, target, action, value: value ?? null, sentAt: Date.now() };
    engine.ui.lastSeenAt = Date.now();
    broadcast('ui.command', command);
    return promise;
  }

  async function waitForUiView(view, timeoutMs = 1400) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      if (engine.ui.view === view) return true;
      await new Promise((resolve) => setTimeout(resolve, 35));
    }
    return engine.ui.view === view;
  }

  function pageTarget(name) {
    if (name === 'now') return 'main.player.expand';
    if (name === 'back') {
      if (engine.ui.controls.some((item) => item.target === 'main.top.back')) return 'main.top.back';
      if (engine.ui.view === 'now') return 'main.player.expand';
      if (engine.ui.view === 'collection') return 'main.collection.back';
      return 'main.nav.home';
    }
    const allowed = ['home', 'search', 'library', 'favorites', 'settings'];
    if (!allowed.includes(name)) throw new AppError('unknown_page', `未知页面：${name}`, 400);
    return `main.nav.${name}`;
  }

  async function handleEngineCommand(command, body) {
    switch (command) {
      case 'search': {
        const text = String(body.text ?? '').trim();
        const result = await engine.runSearch(text);
        let uiNotice = '';
        if (isUiConnected() && engine.ui.view !== 'search') {
          try {
            await dispatchUiCommand('main.nav.search', 'activate');
            await waitForUiView('search');
          } catch (error) {
            uiNotice = error.message;
          }
        }
        return { ...result, uiNotice };
      }
      case 'clear-search':
        return engine.clearSearch();
      case 'play': {
        const source = String(body.source ?? '');
        const index = Number(body.index ?? 0);
        const options = body.playlist ? { playlist: String(body.playlist) } : {};
        return engine.playSource(source, index, options);
      }
      case 'play-id': {
        if (!body.trackId) throw new AppError('missing_parameter', '缺少 trackId 参数', 400);
        return engine.playIds(body.queueIds ?? [body.trackId], Number(body.index ?? 0), String(body.trackId));
      }
      case 'play-queue':
        if (!Number.isInteger(Number(body.index))) throw new AppError('invalid_index', '队列索引无效', 400);
        engine.setQueuePosition(Number(body.index));
        engine.persistPlayback(true);
        engine.emitRefresh(['playback']);
        await engine.waitForPlayback(true);
        return engine.publicPlayback();
      case 'queue-remove':
        return engine.queueRemove(Number(body.index));
      case 'queue-move':
        return engine.queueMove(Number(body.from), Number(body.to));
      case 'queue-sort':
        return engine.queueSort(String(body.by ?? 'title'), String(body.direction ?? 'asc'));
      case 'queue-clear':
        return engine.queueClear();
      case 'toggle':
        return { ...(await engine.togglePlayback()) };
      case 'next-song':
        return { ...(await engine.nextTrack(false)) };
      case 'previous-song':
        return { ...(await engine.previousTrack()) };
      case 'next-mode':
        return engine.cycleMode();
      case 'set-mode':
        return engine.setMode(body.mode);
      case 'set-lyrics-size':
        return engine.setLyricsSize(body.size);
      case 'seek':
        if (body.positionSec !== undefined) return engine.seekToSeconds(Number(body.positionSec));
        return engine.seekToFraction(Number(body.progress));
      case 'set-volume':
        return engine.setVolume(Number(body.volume));
      case 'toggle-like':
        return engine.toggleFavorite();
      case 'set-favorite':
        return engine.setFavorite(String(body.trackId ?? ''), Boolean(body.favorite));
      case 'set-lua':
        if (body.on === undefined) throw new AppError('missing_parameter', '缺少 on 参数', 400);
        return engine.setLua(Boolean(body.on));
      case 'refresh-online':
        if (!engine.settings.luaEnabled) throw new AppError('lua_disabled', 'Lua 在线音源已关闭，纯本地模式下不会请求网络', 409);
        engine.refreshOnlineCatalog().catch((error) => log(`online refresh: ${error.message}`));
        return { started: true };
      case 'rescan': {
        const started = await engine.rescan(body.folder ? String(body.folder) : undefined);
        return started;
      }
      case 'set-library-folder':
        return engine.setLibraryFolder(String(body.folder ?? ''));
      case 'page': {
        const requested = String(body.name ?? body.page ?? '').trim();
        const beforeView = engine.ui.view;
        const beforeSection = engine.ui.section || '';
        const target = pageTarget(requested);
        await dispatchUiCommand(target, 'activate');
        if (requested === 'back') {
          const deadline = Date.now() + 1400;
          while (Date.now() < deadline && engine.ui.view === beforeView && (engine.ui.section || '') === beforeSection) {
            await new Promise((resolve) => setTimeout(resolve, 35));
          }
          const changed = engine.ui.view !== beforeView || (engine.ui.section || '') !== beforeSection;
          return { ok: true, page: requested, view: engine.ui.view, section: engine.ui.section || '', changed };
        }
        const expected = requested === 'now' ? 'now' : requested;
        const changed = await waitForUiView(expected);
        return { ok: true, page: requested, view: engine.ui.view, changed };
      }
      default:
        throw new AppError('unknown_command', `未知引擎命令：${command}`, 404);
    }
  }

  async function handleRequest(req, res) {
    const url = new URL(req.url, 'http://127.0.0.1');
    const pathname = decodeURIComponent(url.pathname);
    const method = req.method || 'GET';

    if (pathname === '/api/health' && method === 'GET') {
      return sendJson(res, 200, {
        ok: true,
        app: 'lilt',
        version: VERSION,
        pid: process.pid,
        dataDir,
        ui: { connected: isUiConnected(), view: engine.ui.view, controls: engine.ui.controls.length },
      });
    }

    if (pathname === '/api/events' && method === 'GET') {
      res.writeHead(200, {
        'Content-Type': 'text/event-stream; charset=utf-8',
        'Cache-Control': 'no-cache, no-transform',
        Connection: 'keep-alive',
        'X-Accel-Buffering': 'no',
      });
      res.write('event: hello\ndata: {"ok":true}\n\n');
      res.write(`event: refresh\ndata: ${JSON.stringify({ scopes: ['all'], revision: engine.revision })}\n\n`);
      sseClients.add(res);
      const heartbeat = setInterval(() => {
        try {
          res.write(': heartbeat\n\n');
        } catch {
          clearInterval(heartbeat);
        }
      }, 15000);
      req.on('close', () => {
        clearInterval(heartbeat);
        sseClients.delete(res);
      });
      return;
    }

    if (pathname === '/api/bootstrap' && method === 'GET') {
      return sendJson(res, 200, await engine.getBootstrap());
    }
    if (pathname === '/api/home' && method === 'GET') {
      return sendJson(res, 200, engine.getHome());
    }
    if (pathname === '/api/state' && method === 'GET') {
      return sendJson(res, 200, engine.getState());
    }
    if (pathname === '/api/settings' && method === 'GET') {
      return sendJson(res, 200, engine.getSettingsObject());
    }
    if (pathname === '/api/settings' && method === 'PATCH') {
      const body = await readJsonBody(req);
      return sendJson(res, 200, await engine.updateSettingsPatch(body));
    }
    if (pathname === '/api/albums' && method === 'GET') {
      return sendJson(res, 200, { albums: engine.getAlbums() });
    }
    if (pathname === '/api/artists' && method === 'GET') {
      return sendJson(res, 200, { artists: engine.getArtists() });
    }
    if (pathname === '/api/queue' && method === 'GET') {
      return sendJson(res, 200, engine.queueObject());
    }
    if (pathname === '/api/tracks' && method === 'GET') {
      const scope = url.searchParams.get('scope') || 'all';
      return sendJson(res, 200, { scope, tracks: engine.getLibraryTracks(scope) });
    }
    if (pathname === '/api/lyrics' && method === 'GET') {
      const id = url.searchParams.get('id') || '';
      return sendJson(res, 200, await engine.getLyrics(id));
    }
    if (pathname === '/api/search' && method === 'POST') {
      const body = await readJsonBody(req);
      return sendJson(res, 200, await engine.runSearch(String(body.query ?? '')));
    }
    if (pathname === '/api/search/clear' && method === 'POST') {
      return sendJson(res, 200, engine.clearSearch());
    }
    if (pathname === '/api/playback/report' && method === 'POST') {
      const body = await readJsonBody(req);
      return sendJson(res, 200, engine.reportPlayback(body));
    }
    if (pathname === '/api/playback/ended' && method === 'POST') {
      const body = await readJsonBody(req);
      if (body.trackId && body.trackId !== engine.currentId) return sendJson(res, 200, { accepted: false });
      return sendJson(res, 200, { accepted: true, playback: await engine.ended() });
    }

    if (pathname.startsWith('/api/engine/') && method === 'POST') {
      const command = pathname.slice('/api/engine/'.length);
      const body = await readJsonBody(req);
      const result = await handleEngineCommand(command, body);
      return sendJson(res, 200, { ok: true, ...result });
    }

    if (pathname === '/api/playlists' && method === 'POST') {
      const body = await readJsonBody(req);
      return sendJson(res, 200, engine.createPlaylist(body.name));
    }
    {
      const match = /^\/api\/playlists\/([^/]+)$/.exec(pathname);
      if (match && method === 'DELETE') {
        return sendJson(res, 200, engine.deletePlaylist(match[1]));
      }
      const tracksMatch = /^\/api\/playlists\/([^/]+)\/tracks(?:\/([^/]+))?$/.exec(pathname);
      if (tracksMatch) {
        if (method === 'POST' && !tracksMatch[2]) {
          const body = await readJsonBody(req);
          return sendJson(res, 200, engine.addToPlaylist(tracksMatch[1], String(body.trackId ?? '')));
        }
        if (method === 'DELETE' && tracksMatch[2]) {
          return sendJson(res, 200, engine.removeFromPlaylist(tracksMatch[1], tracksMatch[2]));
        }
      }
      const reorderMatch = /^\/api\/playlists\/([^/]+)\/reorder$/.exec(pathname);
      if (reorderMatch && method === 'POST') {
        const body = await readJsonBody(req);
        return sendJson(res, 200, engine.movePlaylistTrack(reorderMatch[1], String(body.trackId ?? ''), String(body.direction ?? 'up')));
      }
      const playlistMatch = /^\/api\/playlists\/([^/]+)$/.exec(pathname);
      if (playlistMatch && method === 'PATCH') {
        const body = await readJsonBody(req);
        return sendJson(res, 200, engine.updatePlaylist(playlistMatch[1], body));
      }
    }

    if (pathname === '/api/ui/page' && method === 'POST') {
      const body = await readJsonBody(req);
      const view = typeof body.view === 'string' && body.view ? body.view : engine.ui.view;
      const section = typeof body.section === 'string' ? body.section : '';
      const albumId = body.albumId ?? null;
      const artistId = body.artistId ?? null;
      let changed = false;
      if (
        engine.ui.view !== view ||
        engine.ui.collectionId !== (body.collectionId ?? null) ||
        (engine.ui.albumId ?? null) !== albumId ||
        (engine.ui.artistId ?? null) !== artistId ||
        (engine.ui.section || '') !== section
      ) {
        changed = true;
      }
      engine.ui.view = view;
      engine.ui.collectionId = body.collectionId ?? null;
      engine.ui.albumId = albumId;
      engine.ui.artistId = artistId;
      engine.ui.section = section;
      engine.ui.lastSeenAt = Date.now();
      engine.ui.connectedAt ||= engine.ui.lastSeenAt;
      if (changed) engine.emitRefresh(['ui']);
      return sendJson(res, 200, { ok: true, view });
    }
    if (pathname === '/api/ui/controls' && method === 'POST') {
      const body = await readJsonBody(req);
      const controls = Array.isArray(body.controls) ? body.controls.slice(0, 4000) : [];
      engine.ui.controls = controls
        .filter((item) => item && typeof item.target === 'string')
        .map((item) => ({
          target: item.target,
          window: 'main',
          role: String(item.role || 'control'),
          label: String(item.label || ''),
          enabled: item.enabled !== false,
          value: item.value === undefined || item.value === null ? undefined : String(item.value),
          checked: item.checked === undefined ? undefined : Boolean(item.checked),
          reason: item.reason ? String(item.reason) : undefined,
        }));
      engine.ui.controlsAt = Date.now();
      engine.ui.lastSeenAt = engine.ui.controlsAt;
      engine.ui.connectedAt ||= engine.ui.controlsAt;
      return sendJson(res, 200, { ok: true, count: engine.ui.controls.length });
    }
    if (pathname === '/api/ui/heartbeat' && method === 'POST') {
      const body = await readJsonBody(req);
      engine.ui.lastSeenAt = Date.now();
      if (body.view) engine.ui.view = body.view;
      if (body.collectionId !== undefined) engine.ui.collectionId = body.collectionId;
      if (body.albumId !== undefined) engine.ui.albumId = body.albumId;
      if (body.artistId !== undefined) engine.ui.artistId = body.artistId;
      if (body.section !== undefined) engine.ui.section = String(body.section || '');
      engine.ui.connectedAt ||= engine.ui.lastSeenAt;
      return sendJson(res, 200, { ok: true, sessions: isUiConnected() ? 1 : 0 });
    }
    if (pathname === '/api/ui/result' && method === 'POST') {
      const body = await readJsonBody(req);
      resolveUiPending(String(body.id ?? ''), body);
      return sendJson(res, 200, { ok: true });
    }
    if (pathname === '/api/ui/sessions' && method === 'GET') {
      return sendJson(res, 200, isUiConnected()
        ? [{ id: 'main', kind: 'main', title: 'Sulafat · 天琴', windows: ['main'], connected: true, lastSeenAt: engine.ui.lastSeenAt, controls: engine.ui.controls.length }]
        : []);
    }
    if (pathname === '/api/ui/inspect' && method === 'GET') {
      if (!isUiConnected()) throw new AppError('requires_ui_session', '没有正在运行的 Sulafat / 天琴 界面，请先运行 sulafat open', 409);
      return sendJson(res, 200, engine.ui.controls.map(({ target, window, role, label, enabled, value, checked, reason }) => {
        const item = { target, window, role, label, enabled };
        if (value !== undefined) item.value = value;
        if (checked !== undefined) item.checked = checked;
        if (reason) item.reason = reason;
        return item;
      }));
    }
    if (pathname === '/api/ui/action' && method === 'POST') {
      const body = await readJsonBody(req);
      const action = String(body.action ?? 'activate');
      const allowed = ['activate', 'edit', 'submit', 'set-bool', 'set-number', 'focus'];
      if (!allowed.includes(action)) throw new AppError('unknown_ui_action', `不支持的界面操作：${action}`, 400);
      const value = await dispatchUiCommand(String(body.target ?? ''), action, body.value);
      return sendJson(res, 200, { ok: true, ...value });
    }
    if (pathname === '/api/ui/command' && method === 'POST') {
      // Internal API used by the renderer's accessibility bridge. Not needed
      // by external callers; exposed for scripting UI sessions directly.
      const body = await readJsonBody(req);
      const value = await dispatchUiCommand(String(body.target ?? ''), String(body.action ?? 'activate'), body.value);
      return sendJson(res, 200, { ok: true, ...value });
    }

    {
      const match = /^\/api\/tracks\/([^/]+)\/(cover|lyrics|stream)$/.exec(pathname);
      if (match) {
        const id = match[1];
        const kind = match[2];
        if (kind === 'cover') {
          const cover = await engine.getTrackCover(id);
          if (!cover) throw new AppError('cover_not_found', '这首歌没有封面', 404);
          let stat;
          try {
            stat = await fsp.stat(cover.file);
          } catch {
            throw new AppError('cover_not_found', '封面文件已不存在', 404);
          }
          const headers = {
            'Content-Type': cover.mime || MIME[path.extname(cover.file).toLowerCase()] || 'image/jpeg',
            'Content-Length': stat.size,
            'Cache-Control': 'private, max-age=300',
          };
          res.writeHead(200, headers);
          if (method === 'HEAD') return res.end();
          return pipeline(fs.createReadStream(cover.file), res);
        }
        if (kind === 'lyrics') {
          return sendJson(res, 200, await engine.getLyrics(id));
        }
        if (kind === 'stream') {
          const track = engine.lookupTrack(id);
          if (!track) throw new AppError('track_not_found', '歌曲已不在当前曲库中', 404);
          if (track.source === 'online') return serveRemoteAudio(req, res, engine, track);
          return serveLocalAudio(req, res, track.path, path.extname(track.path).toLowerCase());
        }
      }
    }

    {
      const match = /^\/api\/collection\/(.+)$/.exec(pathname);
      if (match && method === 'GET') {
        const collection = engine.resolveCollection(match[1]);
        if (!collection) throw new AppError('collection_not_found', '找不到这个歌单或专辑', 404);
        return sendJson(res, 200, collection);
      }
    }
    {
      const albumMatch = /^\/api\/albums\/([^/]+)$/.exec(pathname);
      if (albumMatch && method === 'GET') {
        const album = engine.getAlbum(albumMatch[1]);
        if (!album) throw new AppError('album_not_found', '找不到这张专辑', 404);
        return sendJson(res, 200, album);
      }
      const artistMatch = /^\/api\/artists\/([^/]+)$/.exec(pathname);
      if (artistMatch && method === 'GET') {
        const artist = engine.getArtist(artistMatch[1]);
        if (!artist) throw new AppError('artist_not_found', '找不到这位艺术家', 404);
        return sendJson(res, 200, artist);
      }
    }

    if (pathname === '/api/catalog' && method === 'GET') {
      try {
        const { COMMANDS, UI_COMMANDS, QUERIES } = await import('./catalog.js');
        return sendJson(res, 200, { version: VERSION, commands: COMMANDS, queries: QUERIES, uiCommands: UI_COMMANDS });
      } catch (error) {
        return sendJson(res, 200, { version: VERSION, commands: [], queries: [], uiCommands: [] });
      }
    }
    if (pathname === '/api/shutdown' && method === 'POST') {
      sendJson(res, 200, { ok: true, closing: true });
      setTimeout(() => shutdown('api'), 40);
      return;
    }

    // Static frontend files and bundled fonts. There is no directory listing.
    if (method === 'GET' || method === 'HEAD') {
      let relative = pathname === '/' ? 'index.html' : pathname.replace(/^\/+/, '');
      const resolved = path.resolve(PUBLIC_DIR, relative);
      if (resolved !== PUBLIC_DIR && !resolved.startsWith(PUBLIC_DIR + path.sep)) {
        throw new AppError('not_found', '页面不存在', 404);
      }
      let stat = null;
      try {
        stat = await fsp.stat(resolved);
      } catch {
        stat = null;
      }
      if (stat?.isFile()) {
        res.writeHead(200, {
          'Content-Type': MIME[path.extname(resolved).toLowerCase()] || 'application/octet-stream',
          'Content-Length': stat.size,
          'Cache-Control': path.extname(resolved) === '.woff2' ? 'public, max-age=86400' : 'no-cache',
        });
        if (method === 'HEAD') return res.end();
        return pipeline(fs.createReadStream(resolved), res);
      }
    }
    throw new AppError('not_found', `没有这个接口或页面：${method} ${pathname}`, 404);
  }

  server = http.createServer((req, res) => {
    handleRequest(req, res).catch((error) => {
      if (error instanceof AppError && error.code === 'internal_error') log(`request failed: ${req.method} ${req.url}: ${error.stack || error.message}`);
      else if (!(error instanceof AppError)) log(`request failed: ${req.method} ${req.url}: ${error?.stack || error}`);
      if (!res.headersSent) sendError(res, error);
      else {
        try {
          res.end();
        } catch {
          // ignore
        }
      }
    });
  });

  async function listen(port = 0, host = '127.0.0.1') {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen(port, host, () => resolve());
    });
    const address = server.address();
    baseUrl = `http://${host}:${address.port}`;
    return baseUrl;
  }

  async function shutdown(reason = 'manual') {
    if (closing) return;
    closing = true;
    for (const pending of pendingUi.values()) {
      clearTimeout(pending.timer);
      pending.reject(new AppError('ui_closed', '界面已关闭', 503));
    }
    pendingUi.clear();
    for (const client of sseClients) {
      try {
        client.write(`event: shutdown\ndata: ${JSON.stringify({ reason })}\n\n`);
        client.end();
      } catch {
        // ignore
      }
    }
    sseClients.clear();
    engine.off('refresh', onRefresh);
    engine.dispose();
    await new Promise((resolve) => server.close(() => resolve()));
  }

  async function start(optionsStart = {}) {
    await listen(optionsStart.port ?? 0, optionsStart.host ?? '127.0.0.1');
    const engineStart = engine.start();
    if (optionsStart.waitForEngine) await engineStart;
    else engineStart.catch((error) => log(`engine start: ${error.stack || error.message}`));
    return baseUrl;
  }

  return {
    server,
    engine,
    start,
    listen,
    shutdown,
    broadcast,
    get baseUrl() {
      return baseUrl;
    },
    get dataDir() {
      return dataDir;
    },
    logFile,
  };
}

async function main() {
  const port = Number(process.env.LILT_PORT || 43110);
  const app = await createLiltServer();
  app.server.once('error', (error) => {
    console.error(`Sulafat could not listen on 127.0.0.1:${port}: ${error.message}`);
    process.exitCode = 1;
  });
  await app.start({ port });
  console.log(`Sulafat / 天琴 local service listening on ${app.baseUrl} (data: ${app.dataDir})`);
  const stop = () => {
    app.shutdown('signal').finally(() => process.exit(0));
  };
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error?.stack || error);
    process.exitCode = 1;
  });
}
