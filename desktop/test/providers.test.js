import test from 'node:test';
import assert from 'node:assert/strict';
import {
  artistSimilarity,
  enrichFromProviders,
  mapItunesResult,
  pickBestMatch,
  scoreCandidate,
  searchItunes,
} from '../src/providers.js';

const local = {
  title: '夜曲',
  artist: '周杰伦',
  album: '十一月的萧邦',
  durationMs: 226000,
};

test('matching rejects a piano cover by another artist', () => {
  const candidate = {
    title: '夜曲 (钢琴版) [原唱: 周杰伦]',
    artist: '纪钧瀚 (Bryan Chi)',
    album: '钢琴放松轻听 流行轻音乐 华语经典',
    durationMs: 233491,
  };
  assert.ok(artistSimilarity(local.artist, candidate.artist) < 0.3);
  assert.ok(scoreCandidate(local, candidate) < 0.2);
  assert.equal(pickBestMatch(local, [candidate]), null);
});

test('matching accepts the same title/artist with a small duration difference', () => {
  const candidate = {
    title: '夜曲',
    artist: '周杰伦',
    album: '十一月的萧邦',
    durationMs: 227500,
  };
  const match = pickBestMatch(local, [candidate]);
  assert.ok(match);
  assert.ok(match.score > 0.9);
});

test('matching prefers the original over a live version by the same artist', () => {
  const live = {
    title: '夜曲 (Live)',
    artist: '周杰伦',
    album: '世界巡回演唱会',
    durationMs: 230000,
  };
  const studio = {
    title: '夜曲',
    artist: '周杰伦',
    album: '十一月的萧邦',
    durationMs: 226000,
  };
  const match = pickBestMatch(local, [live, studio]);
  assert.equal(match.candidate.title, '夜曲');
});

test('iTunes preview mapping keeps playable preview and upgrades artwork', () => {
  const mapped = mapItunesResult({
    trackId: 42,
    trackName: 'Sample',
    artistName: 'Artist',
    collectionName: 'Album',
    trackTimeMillis: 30000,
    primaryGenreName: 'Pop',
    releaseDate: '2024-01-01T00:00:00Z',
    artworkUrl100: 'https://example.test/art/100x100bb.jpg',
    previewUrl: 'https://example.test/preview.m4a',
    trackViewUrl: 'https://example.test/song',
  });
  assert.equal(mapped.preview, true);
  assert.match(mapped.coverUrl, /600x600bb\.jpg$/);
  assert.equal(mapped.year, 2024);
  assert.equal(mapItunesResult({ trackName: 'No preview' }), null);
});

test('provider pipeline uses NetEase for matched cover and synced lyrics', async () => {
  const requested = [];
  const fakeFetch = async (url) => {
    requested.push(String(url));
    const body = String(url).includes('/api/search/get')
      ? { result: { songs: [{ id: 7, name: '夜曲', artists: [{ name: '周杰伦' }], album: { id: 9, name: '十一月的萧邦' }, duration: 226200 }] } }
      : String(url).includes('/api/song/detail')
        ? { songs: [{ id: 7, name: '夜曲', artists: [{ name: '周杰伦' }], album: { name: '十一月的萧邦', picUrl: 'https://cdn.test/7.jpg' }, duration: 226200 }] }
        : { lrc: { lyric: '[00:01.00]一群嗜血的蚂蚁' }, tlyric: { lyric: '[00:01.00]A swarm of ants' } };
    return { ok: true, status: 200, json: async () => body };
  };
  const result = await enrichFromProviders(local, { fetchImpl: fakeFetch });
  assert.equal(result.matched, true);
  assert.equal(result.provider, 'netease');
  assert.equal(result.coverUrl, 'https://cdn.test/7.jpg');
  assert.equal(result.lyricsProvider, 'netease');
  assert.match(result.lrc, /一群嗜血的蚂蚁/);
  assert.match(result.translation, /A swarm of ants/);
  assert.equal(requested.length, 3);
});

test('provider pipeline falls back to LRCLIB when the match has no lyrics', async () => {
  const fakeFetch = async (url) => {
    const target = String(url);
    if (target.includes('music.163.com/api/search/get')) {
      return { ok: true, status: 200, json: async () => ({ result: { songs: [] } }) };
    }
    if (target.includes('itunes.apple.com')) {
      return { ok: true, status: 200, json: async () => ({ results: [] }) };
    }
    if (target.includes('lrclib.net')) {
      return {
        ok: true,
        status: 200,
        json: async () => [{ id: 1, trackName: '夜曲', artistName: '周杰伦', albumName: '十一月的萧邦', duration: 226, syncedLyrics: '[00:01.00]歌词', plainLyrics: '歌词' }],
      };
    }
    throw new Error(`unexpected URL ${target}`);
  };
  const result = await enrichFromProviders(local, { fetchImpl: fakeFetch, needCover: false });
  assert.equal(result.lyricsProvider, 'lrclib');
  assert.match(result.lrc, /\[00:01.00\]歌词/);
});

test('searchItunes returns only previewable results', async () => {
  const fakeFetch = async () => ({
    ok: true,
    status: 200,
    json: async () => ({
      results: [
        { trackId: 1, trackName: 'A', artistName: 'B', duration: 30000, artworkUrl100: 'https://a/100x100bb.jpg', previewUrl: 'https://a/a.m4a' },
        { trackId: 2, trackName: 'C', artistName: 'D' },
      ],
    }),
  });
  const rows = await searchItunes('anything', { fetchImpl: fakeFetch });
  assert.equal(rows.length, 1);
  assert.equal(rows[0].sourceId, '1');
});
