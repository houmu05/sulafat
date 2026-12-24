import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { EventEmitter } from 'node:events';
import { browserKind, browserLaunchArgs, findBrowsers, openApp } from '../src/launcher.js';

function tempDir(label) {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'lilt-' + label + '-'));
}

function fakeChild(tag) {
  const child = new EventEmitter();
  child.tag = tag;
  child.unref = () => {};
  return child;
}

function health(dataDir, connected = false) {
  return {
    ok: true,
    app: 'lilt',
    dataDir,
    ui: { connected, view: 'home', controls: connected ? 71 : 0 },
  };
}

function healthFetch(getState) {
  const calls = [];
  const impl = async (url) => {
    calls.push(String(url));
    return { ok: true, json: async () => getState() };
  };
  impl.calls = calls;
  return impl;
}

function sleepBrief(ms) {
  return new Promise((resolve) => setTimeout(resolve, Math.min(ms, 5)));
}

test('launcher browser discovery keeps one record shape for override and fallback', () => {
  const override = 'C:\\Portable\\Chrome\\chrome.exe';
  const explicit = findBrowsers({ LILT_BROWSER: override }, (candidate) => candidate === override);
  assert.deepEqual(explicit, [{ key: 'chrome', exe: override }]);
  assert.deepEqual(findBrowsers({ LILT_BROWSER: 'C:\\missing.exe' }, () => false), []);
  const edge = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
  const chrome = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
  assert.deepEqual(findBrowsers({}, (candidate) => candidate === edge || candidate === chrome), [
    { key: 'edge', exe: edge },
    { key: 'chrome', exe: chrome },
  ]);
  assert.equal(browserKind('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe'), 'chrome');
  assert.equal(browserKind('msedge.exe'), 'edge');
});

test('launcher args isolate the profile and suppress first-run sync/autoplay friction', () => {
  const args = browserLaunchArgs('http://127.0.0.1:43110', 'C:\\data\\edge-profile', 'edge', { width: 1672, height: 941 });
  assert.ok(args.includes('--app=http://127.0.0.1:43110/?desktop=1'));
  assert.ok(args.includes('--user-data-dir=C:\\data\\edge-profile'));
  assert.ok(args.includes('--autoplay-policy=no-user-gesture-required'));
  assert.ok(args.includes('--disable-sync'));
  assert.ok(args.includes('--no-first-run'));
  assert.ok(args.some((arg) => arg.startsWith('--disable-features=') && arg.includes('msEdgeFirstRunExperience')));
});

test('openApp falls back after a browser exits and reports the successful attempt', async () => {
  const dataDir = tempDir('launcher-fallback');
  try {
    const spawnCalls = [];
    const spawnImpl = (exe, args) => {
      const child = fakeChild(exe);
      spawnCalls.push({ exe, args });
      if (exe.endsWith('msedge.exe')) {
        setImmediate(() => child.emit('exit', 21, null));
      }
      return child;
    };
    const fetchImpl = healthFetch(() => health(dataDir, spawnCalls.some((call) => call.exe.endsWith('chrome.exe'))));
    const result = await openApp({
      demo: true,
      dataDir,
      apiUrl: 'http://127.0.0.1:43999',
      env: {},
      fetchImpl,
      spawnImpl,
      sleepImpl: sleepBrief,
      browserTimeoutMs: 300,
      browsers: [
        { key: 'edge', exe: 'C:\\edge\\msedge.exe' },
        { key: 'chrome', exe: 'C:\\chrome\\chrome.exe' },
      ],
    });
    assert.equal(result.ok, true);
    assert.equal(result.uiConnected, true);
    assert.equal(result.browser, 'chrome.exe');
    assert.equal(result.browserKey, 'chrome');
    assert.equal(result.browserAttempts.length, 2);
    assert.equal(result.browserAttempts[0].connected, false);
    assert.equal(result.browserAttempts[0].exit, 'exit code 21');
    assert.equal(result.browserAttempts[1].connected, true);
    assert.equal(spawnCalls.length, 2);
    assert.ok(fs.existsSync(path.join(dataDir, 'edge-profile')));
    assert.ok(fs.existsSync(path.join(dataDir, 'chrome-profile')));
    const log = fs.readFileSync(path.join(dataDir, 'service.out.log'), 'utf8');
    assert.match(log, /browser exited \(edge, exit code 21\)/);
    assert.match(log, /browser launched \(chrome, chrome.exe, 1672x941\)/);
  } finally {
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
});

test('openApp fails with ui_not_connected instead of claiming success when no UI connects', async () => {
  const dataDir = tempDir('launcher-failure');
  try {
    const spawnImpl = (exe) => {
      const child = fakeChild(exe);
      setImmediate(() => child.emit('exit', 7, null));
      return child;
    };
    const fetchImpl = healthFetch(() => health(dataDir, false));
    await assert.rejects(
      () => openApp({
        dataDir,
        apiUrl: 'http://127.0.0.1:43998',
        env: {},
        fetchImpl,
        spawnImpl,
        sleepImpl: sleepBrief,
        browserTimeoutMs: 300,
        browsers: [
          { key: 'edge', exe: 'C:\\edge\\msedge.exe' },
          { key: 'chrome', exe: 'C:\\chrome\\chrome.exe' },
        ],
      }),
      (error) => {
        assert.equal(error.code, 'ui_not_connected');
        assert.equal(error.status, 504);
        assert.equal(error.details.uiConnected, false);
        assert.equal(error.details.browserAttempts.length, 2);
        assert.equal(error.details.browserAttempts[0].exit, 'exit code 7');
        assert.match(error.message, /msedge\.exe: exit code 7/);
        assert.match(error.message, /chrome\.exe: exit code 7/);
        return true;
      },
    );
    const log = fs.readFileSync(path.join(dataDir, 'service.out.log'), 'utf8');
    assert.match(log, /browser exited \(chrome, exit code 7\)/);
  } finally {
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
});

test('openApp reuses a connected UI without spawning a browser', async () => {
  const dataDir = tempDir('launcher-reuse');
  try {
    let spawned = 0;
    const fetchImpl = healthFetch(() => health(dataDir, true));
    const result = await openApp({
      dataDir,
      apiUrl: 'http://127.0.0.1:43997',
      env: {},
      fetchImpl,
      spawnImpl: () => { spawned++; return fakeChild('unexpected'); },
    });
    assert.equal(result.alreadyRunning, true);
    assert.equal(result.browserLaunched, false);
    assert.equal(result.uiConnected, true);
    assert.equal(spawned, 0);
  } finally {
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
});
