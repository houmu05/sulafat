import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { createLiltServer } from '../src/server.js';
import { runCli } from '../src/cli.js';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..', '..');
const FIXTURE_LIBRARY = path.join(ROOT, 'lilt', 'fixtures', 'music');
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/p9sAAAAASUVORK5CYII=',
  'base64',
);

function tempDir(label) {
  return fs.mkdtempSync(path.join(os.tmpdir(), `lilt-${label}-`));
}

async function waitUntil(check, { timeoutMs = 9000, intervalMs = 40, label = 'condition' } = {}) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await check()) return;
    await new Promise((resolve) => setTimeout(resolve, intervalMs));
  }
  throw new Error(`Timed out waiting for ${label}`);
}

function responseJson(value, status = 200) {
  return new Response(JSON.stringify(value), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

function makeFakeFetch() {
  const calls = [];
  const local = {
    夜曲: { id: 101, title: '夜曲', artist: '周杰伦', album: '十一月的萧邦', durationMs: 4000, lrc: '[00:00.50]一群嗜血的蚂蚁\n[00:01.50]被腐肉所吸引\n[00:02.50]我面无表情 看孤独的风景' },
    晴天: { id: 102, title: '晴天', artist: '周杰伦', album: '叶惠美', durationMs: 3000, lrc: '[00:00.40]故事的小黄花\n[00:01.40]从出生那年就飘着' },
    海阔天空: { id: 103, title: '海阔天空', artist: 'Beyond', album: '乐与怒', durationMs: 5000, lrc: '[00:00.60]今天我 寒夜里看雪飘过\n[00:02.00]怀着冷却了的心窝漂远方' },
  };
  const onlineQueries = new Map(
    ['city pop', 'piano instrumental', 'indie pop', 'jazz classics', 'electronic dance', 'dream pop'].map((term, index) => [term, index + 1]),
  );

  const fakeFetch = async (url, options = {}) => {
    const target = String(url);
    calls.push({ url: target, signal: options.signal });
    const parsed = new URL(target);
    if (parsed.hostname === 'music.163.com' && parsed.pathname === '/api/search/get/web') {
      const query = parsed.searchParams.get('s') ?? '';
      const songs = Object.values(local)
        .filter((item) => query.includes(item.title))
        .map((item) => ({
          id: item.id,
          name: item.title,
          artists: [{ name: item.artist }],
          album: { id: item.id * 10, name: item.album },
          duration: item.durationMs,
          status: 1,
        }));
      return responseJson({ result: { songs } });
    }
    if (parsed.hostname === 'music.163.com' && parsed.pathname === '/api/song/detail/') {
      const id = Number(parsed.searchParams.get('id'));
      const item = Object.values(local).find((value) => value.id === id);
      if (!item) return responseJson({ songs: [] });
      return responseJson({
        songs: [
          {
            id,
            name: item.title,
            artists: [{ name: item.artist }],
            album: { id, name: item.album, picUrl: `https://fake.test/netease/${id}.png` },
            duration: item.durationMs,
          },
        ],
      });
    }
    if (parsed.hostname === 'music.163.com' && parsed.pathname === '/api/song/lyric') {
      const id = Number(parsed.searchParams.get('id'));
      const item = Object.values(local).find((value) => value.id === id);
      return responseJson({ lrc: { lyric: item?.lrc ?? '' }, tlyric: { lyric: '' } });
    }
    if (parsed.hostname === 'lrclib.net') return responseJson([]);
    if (parsed.hostname === 'itunes.apple.com') {
      const term = parsed.searchParams.get('term') ?? '';
      const matchedQuery = [...onlineQueries.keys()].find((query) => term.includes(query));
      if (matchedQuery) {
        const queryBase = onlineQueries.get(matchedQuery);
        const results = Array.from({ length: 7 }, (_, index) => ({
          wrapperType: 'track',
          kind: 'song',
          trackId: 9000 + queryBase * 100 + index,
          trackName: `${term} · Track ${index + 1}`,
          artistName: 'Lua Preview Artist',
          collectionName: 'Lua Preview Album',
          trackTimeMillis: 30000,
          primaryGenreName: 'Pop',
          releaseDate: '2025-03-01T00:00:00Z',
          artworkUrl100: `https://fake.test/art/${encodeURIComponent(term)}-${index}.jpg/100x100bb.png`,
          previewUrl: `https://fake.test/preview/${encodeURIComponent(term)}-${index}.m4a`,
          trackViewUrl: 'https://music.apple.com/fake',
        }));
        return responseJson({ results });
      }
      if (term.includes('Search') || term.includes('在线')) {
        return responseJson({
          results: [
            {
              kind: 'song',
              trackId: 88001,
              trackName: 'Search Preview',
              artistName: 'Lua Search Artist',
              collectionName: 'Online Album',
              trackTimeMillis: 30000,
              primaryGenreName: 'Pop',
              releaseDate: '2024-01-01T00:00:00Z',
              artworkUrl100: 'https://fake.test/art/search.png/100x100bb.png',
              previewUrl: 'https://fake.test/preview/search.m4a',
            },
          ],
        });
      }
      return responseJson({ results: [] });
    }
    if (parsed.hostname === 'fake.test' && (parsed.pathname.startsWith('/netease/') || parsed.pathname.startsWith('/art/') || parsed.pathname.includes('100x100bb'))) {
      return new Response(PNG, { status: 200, headers: { 'Content-Type': 'image/png' } });
    }
    throw new Error(`Unexpected provider URL in test: ${target}`);
  };
  return { fakeFetch, calls, local };
}

async function openServer({ luaEnabled = false, fake = makeFakeFetch(), dataDir = tempDir('srv') } = {}) {
  const server = await createLiltServer({
    dataDir,
    libraryDirOverride: FIXTURE_LIBRARY,
    luaEnabled,
    fetchImpl: fake.fakeFetch,
    verbose: false,
  });
  const base = await server.start({ port: 0, waitForEngine: true });
  await server.engine.waitForScan();
  return { server, base, fake, dataDir };
}

async function get(base, pathname, options) {
  const response = await fetch(base + pathname, options);
  const type = response.headers.get('content-type') || '';
  const body = type.includes('application/json') ? await response.json() : await response.arrayBuffer();
  return { status: response.status, headers: response.headers, body };
}

async function post(base, pathname, body) {
  return get(base, pathname, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body ?? {}) });
}

test('local-only server: scan, search, stream range and playback state', async () => {
  const { server, base, fake } = await openServer({ luaEnabled: false });
  try {
    const bootstrap = await get(base, '/api/bootstrap');
    assert.equal(bootstrap.status, 200);
    assert.equal(bootstrap.body.lua.enabled, false);
    assert.equal(bootstrap.body.home.stats.localCount, 3);
    assert.equal(bootstrap.body.home.stats.onlineCount, 0);
    assert.deepEqual(bootstrap.body.home.featured, undefined);
    assert.equal(bootstrap.body.home.features.length, 0, 'fixtures have no covers');
    assert.equal(bootstrap.body.playback.currentId, null);

    const all = await get(base, '/api/tracks?scope=all');
    assert.equal(all.body.tracks.length, 3);
    const local = all.body.tracks.find((track) => track.title === '夜曲');
    assert.ok(local);
    assert.equal(local.artist, '周杰伦');
    assert.equal(local.lyrics.available, false);
    assert.equal(local.enrichment.state, 'off');

    const search = await post(base, '/api/engine/search', { text: '夜曲' });
    assert.equal(search.status, 200);
    assert.equal(search.body.localCount, 1);
    assert.equal(search.body.local[0].title, '夜曲');
    assert.equal(search.body.onlineCount, 0);
    assert.equal(search.body.results.length, 1);
    assert.equal(fake.calls.length, 0, 'Lua off must not make provider requests');

    const stream = await fetch(`${base}/api/tracks/${local.id}/stream`, { headers: { Range: 'bytes=0-99' } });
    assert.equal(stream.status, 206);
    assert.match(stream.headers.get('content-range'), /^bytes 0-99\/\d+$/);
    assert.equal((await stream.arrayBuffer()).byteLength, 100);
    const fullHead = await fetch(`${base}/api/tracks/${local.id}/stream`, { method: 'HEAD' });
    assert.equal(fullHead.status, 200);
    assert.equal(fullHead.headers.get('accept-ranges'), 'bytes');

    const lyrics = await get(base, `/api/tracks/${local.id}/lyrics`);
    assert.equal(lyrics.body.available, false);

    const play = await post(base, '/api/engine/play', { source: 'Search', index: 0 });
    assert.equal(play.status, 200);
    assert.equal(play.body.current.title, '夜曲');
    assert.equal(play.body.desiredPlaying, true);
    assert.equal(play.body.playing, false, 'no UI session: real playback has not started yet');

    // A UI-equivalent playback report makes the state honest.
    const report = await post(base, '/api/playback/report', { trackId: local.id, positionSec: 1.25, playing: true });
    assert.equal(report.body.accepted, true);
    const state = await get(base, '/api/state');
    assert.equal(state.body.values.lilt.current.title, '夜曲');
    assert.equal(state.body.values.lilt.playing, true);
    assert.equal(state.body.values.lilt.position_ms, 1250);
    assert.equal(state.body.values.lilt.history[0].title, '夜曲');

    const seek = await post(base, '/api/engine/seek', { progress: 0.5 });
    assert.equal(seek.body.positionSec, 2);
    const pause = await post(base, '/api/engine/toggle', {});
    assert.equal(pause.body.desiredPlaying, false);
    assert.equal(pause.body.playing, true, 'actual audio pauses after the UI receives the command');

    const fav = await post(base, '/api/engine/toggle-like', {});
    assert.equal(fav.body.favorite, true);
  } finally {
    await server.shutdown('test');
  }
});

test('Lua on: local enrichment, online playlists, unified search, and zero-network local mode', async () => {
  const fake = makeFakeFetch();
  const { server, base } = await openServer({ luaEnabled: true, fake });
  const engine = server.engine;
  try {
    await waitUntil(() => engine.onlinePlaylists.length === 6 && !engine.onlineLoading, { label: 'online catalogue' });
    assert.equal(engine.onlinePlaylists.length, 6);
    for (const playlist of engine.onlinePlaylists) assert.equal(playlist.trackIds.length, 6);
    await waitUntil(() => engine.enrichmentState.total === 3 && !engine.enrichmentState.running, { label: 'enrichment' });

    const localTracks = engine.getLocalPublic();
    assert.equal(localTracks.length, 3);
    for (const track of localTracks) {
      assert.ok(track.cover, `${track.title} should have a matched cover; ${JSON.stringify(track)}`);
      assert.equal(track.lyrics.available, true, `${track.title} should have matched lyrics; ${JSON.stringify(track)}`);
      assert.equal(track.lyrics.synced, true);
      assert.equal(track.lyrics.source, 'netease');
      assert.notEqual(track.enrichment.state, 'not_found');
    }
    const night = localTracks.find((track) => track.title === '夜曲');
    const cover = await fetch(`${base}/api/tracks/${night.id}/cover`);
    assert.equal(cover.status, 200);
    assert.equal(cover.headers.get('content-type'), 'image/png');
    assert.deepEqual(Buffer.from(await cover.arrayBuffer()), PNG);
    const lyrics = await get(base, `/api/tracks/${night.id}/lyrics`);
    assert.equal(lyrics.body.synced, true);
    assert.equal(lyrics.body.source, 'netease');
    assert.match(lyrics.body.lines[0].text, /一群嗜血的蚂蚁/);

    const all = await get(base, '/api/tracks?scope=all');
    assert.equal(all.body.tracks.length, 3 + 36);
    assert.equal(all.body.tracks.filter((track) => track.source === 'online').length, 36);
    assert.equal(all.body.tracks.filter((track) => track.source === 'online').every((track) => track.preview), true);

    const globalSearch = await post(base, '/api/engine/search', { text: '夜曲' });
    assert.equal(globalSearch.body.localCount, 1);
    assert.equal(globalSearch.body.local[0].coverKind, 'matched');
    assert.equal(globalSearch.body.onlineCount, 0);

    await post(base, '/api/engine/search', { text: 'Search' });
    await waitUntil(() => engine.searchState.online.length === 1 && !engine.searchState.loading, { label: 'online search' });
    const result = engine.publicSearchResult();
    assert.equal(result.onlineCount, 1);
    assert.equal(result.results.length, result.localCount > 0 ? 1 : 1);
    const onlineIndex = result.local.length;
    const played = await post(base, '/api/engine/play', { source: 'Search', index: onlineIndex });
    assert.equal(played.body.current.source, 'online');
    assert.equal(played.body.current.preview, true);
    assert.equal(played.body.desiredPlaying, true);
    assert.ok(engine.currentId.startsWith('online-'));

    const before = fake.calls.length;
    const off = await post(base, '/api/engine/set-lua', { on: false });
    assert.equal(off.body.enabled, false);
    assert.equal(engine.currentId, null, 'an online track stops when Lua is switched off');
    assert.equal(engine.getLibraryTracks('all').every((track) => track.source === 'local'), true);
    assert.equal(engine.getLibraryTracks('online').length, 0);
    for (const track of engine.getLocalPublic()) {
      assert.equal(track.cover, null, 'local fixture has no local cover and Lua is off');
      assert.equal(track.lyrics.available, false, 'local fixture has no local lyrics and Lua is off');
    }
    const localOnly = await post(base, '/api/engine/search', { text: 'Search' });
    assert.equal(localOnly.body.onlineCount, 0);
    assert.equal(localOnly.body.localCount, 0);
    const onlineId = result.online[0].id;
    const blocked = await fetch(`${base}/api/tracks/${onlineId}/stream`);
    assert.equal(blocked.status, 404);
    await new Promise((resolve) => setTimeout(resolve, 400));
    assert.equal(fake.calls.length, before, 'no network request may start after Lua is off');

    const on = await post(base, '/api/engine/set-lua', { on: true });
    assert.equal(on.body.enabled, true);
    await waitUntil(() => engine.onlinePlaylists.length === 6, { label: 'online cache restored' });
  } finally {
    await server.shutdown('test');
  }
});

test('CLI mirrors Enji: engine commands are JSON, ui inspect requires a live session', async () => {
  const { server, base } = await openServer({ luaEnabled: false });
  const out = [];
  const err = [];
  const io = { apiUrl: base, stdout: (s) => out.push(s), stderr: (s) => err.push(s) };
  try {
    assert.equal(await runCli(['search', 'search', '--text', '夜曲'], io), 0);
    const search = JSON.parse(out.pop());
    assert.equal(search.localCount, 1);
    const playCode = await runCli(['play', '--source', 'Search', '--index', '0'], io);
    assert.equal(playCode, 0, err.join(''));
    const play = JSON.parse(out.pop());
    assert.equal(play.current.title, '夜曲');
    assert.equal(await runCli(['state', 'lilt.current', 'lilt.playing'], io), 0);
    const state = JSON.parse(out.pop());
    assert.equal(state.values.lilt.current.title, '夜曲');
    assert.equal(state.values.lilt.playing, false);
    assert.equal(await runCli(['ui', 'inspect'], io), 1);
    assert.match(err.pop(), /error\[requires_ui_session\]/);
    assert.equal(await runCli(['ui', 'activate', '--target', 'main.nav.library'], io), 1);
    assert.match(err.pop(), /error\[requires_ui_session\]/);
    assert.equal(await runCli(['frobnicate'], io), 2);
    assert.match(err.pop(), /error\[usage\]/);
    assert.equal(await runCli(['play', '--source', 'Search', '--index', 'not-a-number'], io), 2);
    assert.match(err.pop(), /error\[usage\]/);
    assert.equal(await runCli(['sessions'], io), 0);
    assert.deepEqual(JSON.parse(out.pop()), []);
    assert.equal(await runCli(['page', '--name', 'library'], io), 1);
    assert.match(err.pop(), /error\[requires_ui_session\]/);
  } finally {
    await server.shutdown('test');
  }
});

test('stable object API: albums/artists, search facets, queue objects, playlist editing and settings', async () => {
  const { server, base } = await openServer({ luaEnabled: false });
  try {
    const albumsResponse = await get(base, '/api/albums');
    assert.equal(albumsResponse.status, 200);
    assert.equal(albumsResponse.body.albums.length, 2, 'two 周杰伦 fixtures share 未知专辑');
    assert.ok(albumsResponse.body.albums.every((album) => album.kind === 'album' && album.trackCount >= 1));

    const artistsResponse = await get(base, '/api/artists');
    assert.equal(artistsResponse.body.artists.length, 2);
    const jay = artistsResponse.body.artists.find((artist) => artist.name === '周杰伦');
    assert.ok(jay);
    assert.equal(jay.trackCount, 2);
    assert.equal(jay.albumCount, 1);
    const artistDetail = await get(base, `/api/artists/${jay.id}`);
    assert.equal(artistDetail.status, 200);
    assert.equal(artistDetail.body.tracks.length, 2);
    assert.equal(artistDetail.body.albums.length, 1);
    assert.ok(artistDetail.body.trackIds.every((id) => typeof id === 'string'));

    const jayAlbum = albumsResponse.body.albums.find((album) => album.artist === '周杰伦');
    const albumDetail = await get(base, `/api/albums/${jayAlbum.id}`);
    assert.equal(albumDetail.status, 200);
    assert.equal(albumDetail.body.trackCount, 2);
    assert.equal(albumDetail.body.tracks.length, 2);
    assert.equal(albumDetail.body.tracks.some((track) => track.title === '夜曲'), true);
    assert.equal((await get(base, '/api/albums/album-does-not-exist')).status, 404);
    assert.equal((await get(base, '/api/artists/artist-does-not-exist')).status, 404);

    const search = await post(base, '/api/engine/search', { text: '夜曲' });
    assert.equal(search.body.localCount, 1);
    assert.equal(search.body.albums.length, 1);
    assert.equal(search.body.onlineAlbums.length, 0);
    assert.equal(search.body.artists.some((artist) => artist.name === '周杰伦'), true);
    assert.equal(search.body.sources[0].id, 'local');
    assert.equal(search.body.sources.length, 1, 'Lua off lists only the local source');
    const searchText = await get(base, '/api/state');
    assert.equal(searchText.body.values.search.sources[0].count, 1);
    assert.equal(searchText.body.values.settings.appearance.accentFollowsAlbum, true);

    // Queue: move current without interrupting it, sort, remove, and clear.
    const play = await post(base, '/api/engine/play', { source: 'Local', index: 0 });
    const firstId = play.body.currentId;
    const initialQueue = await get(base, '/api/queue');
    assert.equal(initialQueue.body.kind, 'queue');
    assert.equal(initialQueue.body.items.length, 3);
    assert.equal(initialQueue.body.currentIndex, 0);
    const moved = await post(base, '/api/engine/queue-move', { from: 0, to: 2 });
    assert.equal(moved.body.currentId, firstId);
    assert.equal(moved.body.queueAt, 2);
    const sorted = await post(base, '/api/engine/queue-sort', { by: 'title', direction: 'asc' });
    assert.equal(sorted.body.currentId, firstId);
    assert.equal(sorted.body.queueAt, 0, '海阔天空 sorts first by zh-Hans pinyin collation');
    assert.deepEqual(sorted.body.queue.map((track) => track.title), ['海阔天空', '晴天', '夜曲']);
    const removedOther = await post(base, '/api/engine/queue-remove', { index: 2 });
    assert.equal(removedOther.body.queue.length, 2);
    assert.equal(removedOther.body.currentId, firstId);
    const currentIndex = removedOther.body.queueAt;
    const removedCurrent = await post(base, '/api/engine/queue-remove', { index: currentIndex });
    assert.equal(removedCurrent.body.queue.length, 1);
    assert.notEqual(removedCurrent.body.currentId, firstId);
    assert.equal(removedCurrent.body.desiredPlaying, true);
    const cleared = await post(base, '/api/engine/queue-clear', {});
    assert.equal(cleared.body.currentId, null);
    assert.equal(cleared.body.queue.length, 0);

    // Settings are one resource, PATCHed by namespace; existing fields stay.
    const settings0 = await get(base, '/api/settings');
    assert.equal(settings0.body.id, 'lilt.settings');
    assert.equal(settings0.body.appearance.lyricsSize, 'standard');
    const patched = await get(base, '/api/settings', {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ appearance: { lyricsSize: 'large' }, audio: { volume: 55, mode: 'shuffle' } }),
    });
    assert.equal(patched.status, 200);
    assert.equal(patched.body.appearance.lyricsSize, 'large');
    assert.equal(patched.body.audio.volume, 55);
    assert.equal(patched.body.audio.mode, 'shuffle');
    assert.equal(server.engine.settings.mode, 'shuffle');
    const invalidSettings = await get(base, '/api/settings', {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ appearance: { lyricsSize: 'gigantic' } }),
    });
    assert.equal(invalidSettings.status, 400);
    assert.equal(invalidSettings.body.error.code, 'invalid_lyrics_size');

    // Playlist editing: rename/description, reorder, remove, delete.
    const created = await post(base, '/api/playlists', { name: '夜间驾驶' });
    const playlistId = created.body.id;
    const allLocal = (await get(base, '/api/tracks?scope=local')).body.tracks;
    await post(base, `/api/playlists/${playlistId}/tracks`, { trackId: allLocal[0].id });
    await post(base, `/api/playlists/${playlistId}/tracks`, { trackId: allLocal[1].id });
    const updated = await get(base, `/api/playlists/${playlistId}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: 'Night Drive', description: '城市灯光，沿着高架往前。' }),
    });
    assert.equal(updated.status, 200);
    assert.equal(updated.body.name, 'Night Drive');
    assert.equal(updated.body.description, '城市灯光，沿着高架往前。');
    const reordered = await post(base, `/api/playlists/${playlistId}/reorder`, { trackId: allLocal[1].id, direction: 'up' });
    assert.equal(reordered.status, 200);
    assert.equal(reordered.body.tracks[0].id, allLocal[1].id);
    assert.equal(reordered.body.tracks[1].id, allLocal[0].id);
    const afterRemove = await get(base, `/api/playlists/${playlistId}/tracks/${allLocal[0].id}`, { method: 'DELETE' });
    assert.equal(afterRemove.status, 200);
    const collection = await get(base, `/api/collection/${playlistId}`);
    assert.equal(collection.body.tracks.length, 1);
    const deleted = await get(base, `/api/playlists/${playlistId}`, { method: 'DELETE' });
    assert.equal(deleted.status, 200);
    assert.equal((await get(base, `/api/collection/${playlistId}`)).status, 404);
  } finally {
    await server.shutdown('test');
  }
});
