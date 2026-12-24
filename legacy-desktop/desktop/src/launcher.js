import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { AppError, sleep } from './util.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DESKTOP_DIR = path.resolve(__dirname, '..');
const ROOT_DIR = path.resolve(DESKTOP_DIR, '..');
const SERVER_SCRIPT = path.join(DESKTOP_DIR, 'src', 'server.js');
const DEFAULT_PORT = 43110;

function defaultDataDir(env = process.env) {
  if (env.LILT_DATA_DIR) return path.resolve(env.LILT_DATA_DIR);
  const base = env.LOCALAPPDATA || env.APPDATA || path.join(env.HOME || os.homedir(), '.local', 'share');
  return path.join(base, 'Lilt');
}

export function browserKind(exe) {
  return path.basename(String(exe || '')).toLowerCase().includes('chrome') ? 'chrome' : 'edge';
}

/**
 * Return { key, exe } records in preference order. An explicit LILT_BROWSER
 * override is the only candidate. It must use the same record shape as the
 * built-in candidates so the launch loop can derive a profile and report.
 */
export function findBrowsers(env = process.env, existsSync = fs.existsSync) {
  const candidates = [
    env.LILT_BROWSER,
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    '/usr/bin/microsoft-edge',
    '/usr/bin/google-chrome',
    '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
  ].filter(Boolean);
  const unique = [];
  const seen = new Set();
  for (const candidate of candidates) {
    if (!existsSync(candidate)) continue;
    const key = browserKind(candidate);
    if (env.LILT_BROWSER) {
      unique.push({ key, exe: candidate });
      break;
    }
    if (seen.has(key)) continue;
    seen.add(key);
    unique.push({ key, exe: candidate });
  }
  return unique;
}

export function browserLaunchArgs(apiUrl, profileDir, key, options = {}) {
  const width = Number(options.width) || 1672;
  const height = Number(options.height) || 941;
  return [
    '--app=' + apiUrl + '/?desktop=1',
    '--user-data-dir=' + profileDir,
    '--window-size=' + width + ',' + height,
    '--window-position=84,28',
    '--force-device-scale-factor=1',
    '--autoplay-policy=no-user-gesture-required',
    '--disable-sync',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-mode',
    // A fresh Edge profile can inherit the Windows account and show a
    // blocking "sync your browsing data" dialog before the app is usable.
    '--disable-features=msEdgeFirstRunExperience,msEdgeSidebarV2,msEdgeCollections,msEdgeSyncPromo,EdgeSync,msSyncPromo,msPersonalityDesktopNudge,FirstRunExperience',
    '--hide-crash-restore-bubble',
  ];
}

function launchLog(dataDir, message) {
  try {
    fs.appendFileSync(path.join(dataDir, 'service.out.log'), '[' + new Date().toISOString() + '] launcher: ' + message + '\n');
  } catch {
    // Diagnostics must never hide the launch result.
  }
}

function describeExit(state) {
  if (!state) return '';
  if (state.error) return 'error: ' + state.error;
  if (state.signal) return 'signal ' + state.signal;
  const code = Number(state.code);
  if (Number.isInteger(code) && (code < 0 || code >= 2147483648)) {
    return 'exit code ' + String(code) + ' (0x' + (code >>> 0).toString(16).toUpperCase().padStart(8, '0') + ')';
  }
  return 'exit code ' + String(state.code);
}

async function fetchHealth(apiUrl, timeoutMs, fetchImpl = fetch) {
  try {
    const response = await fetchImpl(apiUrl + '/api/health', { signal: AbortSignal.timeout(timeoutMs) });
    if (!response.ok) return null;
    const health = await response.json();
    return health && health.app === 'lilt' ? health : null;
  } catch {
    return null;
  }
}

async function waitForHealth(apiUrl, label, timeoutMs = 12000, fetchImpl = fetch, exitCheck = null) {
  const deadline = Date.now() + timeoutMs;
  let last = null;
  while (Date.now() < deadline) {
    const exited = exitCheck ? exitCheck() : null;
    if (exited) {
      throw new AppError('server_exited', label + ' 提前退出（' + describeExit(exited) + '），请查看服务日志', 500);
    }
    last = await fetchHealth(apiUrl, 800, fetchImpl);
    if (last) return last;
    await sleep(160);
  }
  throw new AppError('startup_timeout', label + ' 没有在 ' + Math.round(timeoutMs / 1000) + ' 秒内就绪', 504);
}

/**
 * Start the local service if needed, then open the app window using Edge's
 * or Chrome's --app mode with an isolated profile. No extra runtime is needed.
 * Injected dependencies are optional and used by the launcher tests.
 */
export async function openApp(options = {}) {
  const env = options.env || process.env;
  const spawnImpl = options.spawnImpl || spawn;
  const fetchImpl = options.fetchImpl || fetch;
  const sleepImpl = options.sleepImpl || sleep;
  const existsSync = options.existsSync || fs.existsSync;
  const browserTimeoutMs = Number(options.browserTimeoutMs) || 0;
  const demo = Boolean(options.demo);
  const port = Number(options.port || env.LILT_PORT || DEFAULT_PORT);
  const apiUrl = String(options.apiUrl == null ? (env.LILT_API || 'http://127.0.0.1:' + port) : options.apiUrl).replace(/\/+$/, '');
  const explicitDataDir = options.dataDir || env.LILT_DATA_DIR || '';
  const dataDir = explicitDataDir
    ? path.resolve(explicitDataDir)
    : demo
      ? path.join(ROOT_DIR, '.lilt-demo', 'data')
      : defaultDataDir(env);
  const libraryDir = demo
    ? path.join(ROOT_DIR, '.lilt-demo', 'library')
    : env.LILT_LIBRARY_DIR
      ? path.resolve(env.LILT_LIBRARY_DIR)
      : undefined;

  if (demo && !fs.existsSync(libraryDir)) {
    throw new AppError('demo_library_missing', '示例曲库还不存在；先运行 scripts\\setup-demo.ps1，或直接运行 sulafat open 打开你的 Music 文件夹', 404);
  }
  fs.mkdirSync(dataDir, { recursive: true });

  let health = await fetchHealth(apiUrl, 900, fetchImpl);
  let serverStarted = false;
  if (health) {
    const actual = path.resolve(String(health.dataDir || ''));
    if (path.resolve(dataDir) !== actual && (demo || options.dataDir || env.LILT_DATA_DIR)) {
      throw new AppError('another_instance', '端口 ' + port + ' 上已有另一个 Sulafat / 天琴 实例（数据目录：' + health.dataDir + '）。先运行 sulafat stop，或换一个 --port。', 409);
    }
  } else {
    const childEnv = {
      ...env,
      LILT_PORT: String(port),
      LILT_DATA_DIR: dataDir,
    };
    if (libraryDir) childEnv.LILT_LIBRARY_DIR = libraryDir;
    if (!childEnv.LILT_APP_DIR) childEnv.LILT_APP_DIR = ROOT_DIR;
    const logFile = path.join(dataDir, 'service.out.log');
    const fd = fs.openSync(logFile, 'a');
    let child;
    try {
      child = spawnImpl(process.execPath, [SERVER_SCRIPT], {
        cwd: DESKTOP_DIR,
        env: childEnv,
        detached: true,
        windowsHide: true,
        stdio: ['ignore', fd, fd],
      });
    } finally {
      fs.closeSync(fd);
    }
    let serverExit = null;
    child.on('error', (error) => {
      serverExit = { error: error.message };
      launchLog(dataDir, 'server spawn error: ' + error.message);
    });
    child.once('exit', (code, signal) => {
      if (!serverExit) serverExit = { code, signal };
      launchLog(dataDir, 'server exited (' + describeExit({ code, signal }) + ')');
    });
    child.unref();
    serverStarted = true;
    health = await waitForHealth(apiUrl, 'Sulafat / 天琴 本地服务', 12000, fetchImpl, () => serverExit);
    // For a fresh service waitForHealth only accepts a real Sulafat payload
    // (app: "lilt" is the kept internal id).
  }

  if (options.noBrowser) {
    return {
      ok: true,
      apiUrl,
      dataDir,
      demo,
      serverStarted,
      browserLaunched: false,
      alreadyRunning: Boolean(health && health.ui && health.ui.connected),
      uiConnected: Boolean(health && health.ui && health.ui.connected),
    };
  }
  if (health && health.ui && health.ui.connected) {
    return {
      ok: true,
      apiUrl,
      dataDir,
      demo,
      serverStarted,
      browserLaunched: false,
      alreadyRunning: true,
      uiConnected: true,
      note: 'Sulafat / 天琴 窗口已经在线，没有重复打开。',
    };
  }

  const browsers = options.browsers || findBrowsers(env, existsSync);
  if (!browsers.length) {
    throw new AppError('browser_missing', '找不到 Microsoft Edge 或 Chrome。设置 LILT_BROWSER 指向浏览器可执行文件后重试。', 500);
  }
  const rawSize = String(env.LILT_WINDOW_SIZE || '1672,941').split(',').map((value) => Number(value.trim()) || 0);
  const width = rawSize[0] || 1672;
  const height = rawSize[1] || 941;
  const attempts = [];
  let connected = false;
  let launchedName = '';
  let launchedKey = '';
  for (const browserInfo of browsers) {
    const profileDir = path.join(dataDir, browserInfo.key === 'chrome' ? 'chrome-profile' : 'edge-profile');
    fs.mkdirSync(profileDir, { recursive: true });
    const browserName = path.basename(browserInfo.exe);
    const args = browserLaunchArgs(apiUrl, profileDir, browserInfo.key, { width, height });
    const attempt = { browser: browserName, key: browserInfo.key, connected: false };
    const exitState = { exited: false };
    let browser;
    try {
      browser = spawnImpl(browserInfo.exe, args, {
        cwd: DESKTOP_DIR,
        detached: true,
        windowsHide: false,
        stdio: 'ignore',
      });
    } catch (error) {
      attempt.error = error.message;
      attempt.exit = 'error: ' + error.message;
      launchLog(dataDir, 'browser spawn error (' + browserInfo.key + '): ' + error.message);
      attempts.push(attempt);
      continue;
    }
    browser.once('error', (error) => {
      exitState.exited = true;
      exitState.error = error.message;
      attempt.exit = 'error: ' + error.message;
      launchLog(dataDir, 'browser error (' + browserInfo.key + '): ' + error.message);
    });
    browser.once('exit', (code, signal) => {
      exitState.exited = true;
      exitState.code = code;
      exitState.signal = signal;
      attempt.exit = describeExit(exitState);
      launchLog(dataDir, 'browser exited (' + browserInfo.key + ', ' + attempt.exit + ')');
    });
    browser.unref();
    launchLog(dataDir, 'browser launched (' + browserInfo.key + ', ' + browserName + ', ' + width + 'x' + height + ')');
    const limit = browserTimeoutMs || (browsers.length > 1 ? 9000 : 12000);
    const deadline = Date.now() + limit;
    while (Date.now() < deadline) {
      await sleepImpl(180);
      if (exitState.exited) {
        // Some browser shims hand off to a background process and exit. Give
        // that process one last chance to connect before moving on.
        const lastChance = await fetchHealth(apiUrl, 700, fetchImpl);
        if (lastChance && lastChance.ui && lastChance.ui.connected) {
          connected = true;
          health = lastChance;
        }
        break;
      }
      const now = await fetchHealth(apiUrl, 700, fetchImpl);
      if (now && now.ui && now.ui.connected) {
        connected = true;
        health = now;
        break;
      }
    }
    attempt.connected = connected;
    if (!connected && !attempt.exit) {
      attempt.exit = 'timeout';
      launchLog(dataDir, 'browser timed out before UI heartbeat (' + browserInfo.key + ')');
    }
    attempts.push(attempt);
    if (connected) {
      launchedName = browserName;
      launchedKey = browserInfo.key;
      break;
    }
  }
  if (!connected) {
    const details = attempts.map((item) => item.browser + ': ' + (item.exit || 'no UI heartbeat')).join('；');
    const failure = new AppError(
      'ui_not_connected',
      '窗口进程已启动，但界面没有在规定时间内连回（' + details + '）。本地服务仍在运行；请查看 ' + path.join(dataDir, 'service.out.log') + '，或先处理浏览器首次运行提示后重试。',
      504,
    );
    failure.details = { apiUrl, dataDir, demo, serverStarted, browserLaunched: attempts.length > 0, uiConnected: false, browserAttempts: attempts };
    throw failure;
  }
  return {
    ok: true,
    apiUrl,
    dataDir,
    demo,
    serverStarted,
    browserLaunched: true,
    browser: launchedName,
    browserKey: launchedKey,
    browserAttempts: attempts,
    alreadyRunning: false,
    uiConnected: true,
    note: 'Sulafat / 天琴 窗口已上线。',
  };
}
