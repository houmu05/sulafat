import test from 'node:test';
import assert from 'node:assert/strict';
import { activeLineIndex, parseLrc, searchFields } from '../src/lyrics.js';

test('LRC: multiple timestamps, translation and word tags', () => {
  const parsed = parseLrc(
    [
      '[ti:夜曲]',
      '[ar:周杰伦]',
      '[00:01.20][00:12.50]一群嗜血的蚂蚁',
      '[00:04.5]被腐肉所吸引',
      '[00:08.25]<00:08.25>我面无表情 <00:09.00>看孤独的风景',
      '[00:15.000]',
    ].join('\n'),
    '[00:01.20]A swarm of bloodthirsty ants\n[00:04.50]Attracted by rotting flesh',
  );
  assert.equal(parsed.synced, true);
  assert.equal(parsed.lines.length, 4);
  assert.equal(parsed.lines[0].timeMs, 1200);
  assert.equal(parsed.lines[0].text, '一群嗜血的蚂蚁');
  assert.equal(parsed.lines[0].translation, 'A swarm of bloodthirsty ants');
  assert.equal(parsed.lines[1].text, '被腐肉所吸引');
  assert.equal(parsed.lines[2].text, '我面无表情 看孤独的风景');
  // The timed line at [00:12.50] repeats the chorus; the empty 15.0s cue is silent
  // and therefore not rendered as a lyric.
  assert.equal(parsed.lines[3].timeMs, 12500);
  assert.equal(parsed.lines[3].text, '一群嗜血的蚂蚁');
});

test('LRC: plain lyrics are never marked as synced', () => {
  const parsed = parseLrc('第一行\n\n第二行\n');
  assert.equal(parsed.synced, false);
  assert.deepEqual(parsed.lines.map((line) => line.text), ['第一行', '第二行']);
  assert.equal(parsed.lines[0].timeMs, null);
});

test('LRC: activeLineIndex follows playback time with binary search', () => {
  const lines = [
    { timeMs: 1000, text: 'a' },
    { timeMs: 3000, text: 'b' },
    { timeMs: 5000, text: 'c' },
  ];
  assert.equal(activeLineIndex(lines, 0), -1);
  assert.equal(activeLineIndex(lines, 1000), 0);
  assert.equal(activeLineIndex(lines, 4999), 1);
  assert.equal(activeLineIndex(lines, 9000), 2);
  assert.equal(activeLineIndex([], 5000), -1);
});

test('searchFields includes the metadata users expect to search', () => {
  const fields = searchFields({
    title: '夜曲',
    artist: '周杰伦',
    album: '十一月的萧邦',
    genre: '华语流行',
    year: 2005,
    format: 'FLAC',
  });
  assert.match(fields, /夜曲/);
  assert.match(fields, /周杰伦/);
  assert.match(fields, /十一月的萧邦/);
  assert.match(fields, /flac/);
});
