#!/usr/bin/env node
import {
  COMMANDS,
  EXIT_CODES,
  QUERIES,
  SHELL_COMMANDS,
  UI_COMMANDS,
} from './catalog.js';
import { AppError, pickArgs } from './util.js';

export const CLI_VERSION = '0.2.0';
const DEFAULT_PORT = Number(process.env.LILT_PORT || 43110);

class CliFailure extends Error {
  constructor(code, message, exitCode = EXIT_CODES.command_failed) {
    super(message);
    this.code = code;
    this.exitCode = exitCode;
  }
}

function usage(message) {
  return new CliFailure('usage', message, EXIT_CODES.usage);
}

function requireFlag(flags, name) {
  if (!flags.has(name)) throw usage(`缺少 --${name} 参数`);
  return flags.get(name);
}

function parseRequiredBool(flags, name) {
  const raw = requireFlag(flags, name);
  return parseBoolStrict(raw, name);
}

function parseBoolStrict(raw, name) {
  if (typeof raw === 'boolean') return raw;
  const text = String(raw).toLowerCase();
  if (['true', '1', 'yes', 'on'].includes(text)) return true;
  if (['false', '0', 'no', 'off'].includes(text)) return false;
  throw usage(`--${name} 需要 true 或 false，收到：${raw}`);
}

function parseNumberStrict(raw, name) {
  const number = Number(raw);
  if (!Number.isFinite(number)) throw usage(`--${name} 需要数字，收到：${raw}`);
  return number;
}

function apiBase(io) {
  return String(io.apiUrl ?? process.env.LILT_API ?? `http://127.0.0.1:${DEFAULT_PORT}`).replace(/\/+$/, '');
}

async function request(io, path, options = {}) {
  const base = apiBase(io);
  const fetchImpl = io.fetchImpl ?? fetch;
  let response;
  try {
    response = await fetchImpl(base + path, {
      method: options.method ?? 'GET',
      headers: options.body !== undefined ? { 'Content-Type': 'application/json' } : undefined,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
      signal: AbortSignal.timeout(options.timeoutMs ?? 12000),
    });
  } catch {
    throw new CliFailure(
      'engine_not_running',
      `无法连接到运行中的 Sulafat / 天琴（${base}）。请先运行 sulafat open。`,
      EXIT_CODES.not_running,
    );
  }
  let data;
  try {
    data = await response.json();
  } catch {
    throw new CliFailure('invalid_response', 'Sulafat / 天琴 返回了无法解析的响应', EXIT_CODES.command_failed);
  }
  if (!response.ok) {
    const error = data?.error ?? {};
    throw new CliFailure(error.code || 'request_failed', error.message || `请求失败（HTTP ${response.status}）`, EXIT_CODES.command_failed);
  }
  return data;
}

function formatHelp() {
  const lines = [];
  lines.push('sulafat 0.2.0 — 操作正在运行的 Sulafat / 天琴（本地优先音乐播放器）');
  lines.push('');
  lines.push('用法：');
  lines.push('  sulafat [--engine ID|SYSTEM] <command> [--param value]...');
  lines.push('');
  lines.push('命令行直接操作正在运行的引擎，或通过 UI 会话操作界面上的真实控件；');
  lines.push('输出均为 JSON；退出码：0 成功，1 命令失败，2 用法错误，3 应用未运行。');
  lines.push('');
  lines.push('Shell：');
  for (const command of SHELL_COMMANDS) lines.push(`  ${command.path.padEnd(22)} ${command.summary}`);
  lines.push('');
  lines.push('引擎命令（打印 JSON）：');
  for (const command of COMMANDS) {
    lines.push(`  ${command.path.padEnd(22)} ${command.summary}`);
    if (command.params.length) {
      for (const p of command.params) {
        lines.push(`      --${p.name} <${p.type}>${p.required ? '' : ' (可选)'}  ${p.description}`);
      }
    }
  }
  lines.push('');
  lines.push('只读查询：');
  for (const command of QUERIES) lines.push(`  ${command.path.padEnd(22)} ${command.summary}`);
  lines.push('  例：sulafat state sulafat.current sulafat.playing search');
  lines.push('');
  lines.push('界面会话命令（需要运行中的 Sulafat / 天琴 窗口）：');
  for (const command of UI_COMMANDS) {
    lines.push(`  ${command.path.padEnd(22)} ${command.summary}`);
    for (const p of command.params) {
      lines.push(`      --${p.name} <${p.type}>  ${p.description}`);
    }
  }
  lines.push('');
  lines.push('示例：');
  lines.push('  sulafat open');
  lines.push('  sulafat search search --text "夜曲"');
  lines.push('  sulafat play --source Search --index 0');
  lines.push('  sulafat state sulafat.current sulafat.playing sulafat.queue_at');
  lines.push('  sulafat ui inspect');
  lines.push('  sulafat ui activate --target main.nav.library');
  lines.push('  sulafat ui edit --target main.search.input --value "晴天"');
  lines.push('  sulafat ui submit --target main.search.input');
  lines.push('  sulafat page --name now');
  lines.push('  sulafat set-lua --on false');
  lines.push('');
  lines.push('说明：state、search、play 等引擎命令读写的是一份共享状态；界面通过 SSE 更新。');
  lines.push('ui inspect 读取的是运行中界面挂载的语义控件（ARIA 角色、可访问名称、状态、值），');
  lines.push('ui activate/edit/submit 只操作这些控件，不截图，也不使用屏幕坐标。');
  return lines.join('\n') + '\n';
}

function filterState(state, paths) {
  if (!paths.length) return state;
  const values = state.values ?? {};
  const result = {};
  for (const raw of paths) {
    const pathText = String(raw).trim();
    if (!pathText) continue;
    const parts = pathText.split('.').filter(Boolean);
    if (parts.length >= 2) {
      const [moduleName, ...rest] = parts;
      const source = values[moduleName];
      if (source === undefined) continue;
      let value = source;
      let found = true;
      for (const key of rest) {
        if (value && typeof value === 'object' && key in value) value = value[key];
        else {
          found = false;
          break;
        }
      }
      if (!found) continue;
      result[moduleName] ||= {};
      let target = result[moduleName];
      for (let i = 0; i < rest.length - 1; i++) {
        target[rest[i]] ||= {};
        target = target[rest[i]];
      }
      target[rest[rest.length - 1]] = value;
      continue;
    }
    const key = parts[0];
    if (key in values) {
      result[key] = values[key];
      continue;
    }
    let matched = false;
    for (const [moduleName, moduleValue] of Object.entries(values)) {
      if (moduleValue && typeof moduleValue === 'object' && key in moduleValue) {
        result[moduleName] ||= {};
        result[moduleName][key] = moduleValue[key];
        matched = true;
      }
    }
    if (!matched) result[key] = undefined;
  }
  return { ...state, values: result };
}

async function runUiCommand(argv, io) {
  const { positional, flags } = pickArgs(argv);
  const sub = positional[0];
  if (!sub || sub === 'help' || flags.has('help')) {
    const commands = UI_COMMANDS.map((command) => ({
      command: command.path,
      summary: command.summary,
      params: command.params,
    }));
    return { usage: 'sulafat ui <inspect|activate|edit|submit|set-bool|set-number|focus> [--param value]...', commands };
  }
  const entry = UI_COMMANDS.find((item) => item.path === `ui ${sub}`);
  if (!entry) throw usage(`未知的 ui 子命令：${sub}`);
  if (entry.inspect) return request(io, '/api/ui/inspect');
  const target = String(requireFlag(flags, 'target'));
  const body = { target, action: entry.action };
  if (entry.needsValue) {
    const raw = requireFlag(flags, 'value');
    if (entry.valueType === 'bool') body.value = parseBoolStrict(raw, 'value');
    else if (entry.valueType === 'number') body.value = parseNumberStrict(raw, 'value');
    else body.value = String(raw);
  }
  return request(io, '/api/ui/action', { method: 'POST', body, timeoutMs: 9000 });
}

async function runSearchCommand(argv, io) {
  const { positional, flags } = pickArgs(argv);
  let sub = positional[0];
  if (sub === 'help' || flags.has('help')) {
    return {
      usage: 'sulafat search search --text <query> | sulafat search clear',
      commands: COMMANDS.filter((c) => c.path.startsWith('search ')).map((c) => ({ command: c.path, summary: c.summary, params: c.params })),
    };
  }
  if (!sub) {
    // Friendly shorthand: `sulafat search --text "..."` means `search search`.
    sub = 'search';
  }
  if (sub === 'clear') return request(io, '/api/engine/clear-search', { method: 'POST', body: {} });
  if (sub !== 'search') throw usage(`未知的 search 子命令：${sub}`);
  let text = flags.get('text');
  if (typeof text !== 'string') {
    const rest = positional.slice(1).join(' ').trim();
    if (rest) text = rest;
  }
  if (typeof text !== 'string' || !text.trim()) throw usage('缺少 --text 参数');
  return request(io, '/api/engine/search', { method: 'POST', body: { text: text.trim() }, timeoutMs: 20000 });
}

function commandByPath(path) {
  return COMMANDS.find((command) => command.path === path) ?? null;
}

function validateOutputNumbers(body) {
  for (const [key, value] of Object.entries(body ?? {})) {
    if (typeof value === 'number' && Number.isNaN(value)) throw usage(`参数 ${key} 不是有效数字`);
  }
}

export async function runCli(argv, io = {}) {
  const stdout = io.stdout ?? ((text) => process.stdout.write(text));
  const stderr = io.stderr ?? ((text) => process.stderr.write(text));
  const print = (value) => {
    stdout(JSON.stringify(value, null, 2) + '\n');
  };

  // Global flags that can precede the command.
  let args = [...argv];
  while (args.length) {
    if (args[0] === '--engine' || args[0] === '--session') {
      args.splice(0, 2);
    } else if (args[0].startsWith('--json')) {
      args.splice(0, 1);
    } else break;
  }
  if (!args.length || ['help', '-h', '--help'].includes(args[0])) {
    stdout(formatHelp());
    return EXIT_CODES.ok;
  }
  if (['version', '--version', '-V'].includes(args[0])) {
    print({ name: 'sulafat', displayName: 'Sulafat / 天琴', version: CLI_VERSION });
    return EXIT_CODES.ok;
  }

  try {
    const first = args[0];
    if (first === 'open' || first === 'stop') {
      if (args.includes('--help')) {
        const command = SHELL_COMMANDS.find((item) => item.path === first);
        print({ command: `sulafat ${first}`, summary: command.summary });
        return EXIT_CODES.ok;
      }
      if (first === 'open') {
        const { openApp } = await import('./launcher.js');
        const { positional, flags } = pickArgs(args.slice(1));
        const result = await openApp({
          demo: flags.has('demo'),
          port: flags.port ? Number(flags.port) : undefined,
          apiUrl: io.apiUrl,
          quiet: Boolean(io.quiet),
        });
        print(result);
        return EXIT_CODES.ok;
      }
      const result = await request(io, '/api/shutdown', { method: 'POST', body: {} });
      print(result);
      return EXIT_CODES.ok;
    }

    if (first === 'catalog') {
      let remote = null;
      try {
        remote = await request(io, '/api/catalog', { timeoutMs: 2500 });
      } catch (error) {
        if (!(error instanceof CliFailure && error.code === 'engine_not_running')) throw error;
      }
      print(remote ?? { version: CLI_VERSION, commands: COMMANDS, queries: QUERIES, uiCommands: UI_COMMANDS, shellCommands: SHELL_COMMANDS });
      return EXIT_CODES.ok;
    }
    if (first === 'sessions') {
      print(await request(io, '/api/ui/sessions'));
      return EXIT_CODES.ok;
    }
    if (first === 'ui') {
      print(await runUiCommand(args.slice(1), io));
      return EXIT_CODES.ok;
    }
    if (first === 'search') {
      print(await runSearchCommand(args.slice(1), io));
      return EXIT_CODES.ok;
    }

    if (first === 'state') {
      const { positional, flags } = pickArgs(args.slice(1));
      if (flags.has('help')) {
        print({ command: 'sulafat state', summary: QUERIES.find((q) => q.path === 'state').summary, params: QUERIES.find((q) => q.path === 'state').params });
        return EXIT_CODES.ok;
      }
      const paths = [];
      if (flags.has('path')) paths.push(...String(flags.get('path')).split(','));
      if (flags.has('fields')) paths.push(...String(flags.get('fields')).split(','));
      for (const value of positional) paths.push(...String(value).split(','));
      const state = await request(io, '/api/state', { timeoutMs: 15000 });
      print(filterState(state, paths.filter(Boolean)));
      return EXIT_CODES.ok;
    }

    const entry = commandByPath(first) ?? commandByPath(args.slice(0, 2).join(' '));
    if (!entry) throw usage(`未知命令：${args.join(' ')}。运行 sulafat --help 查看可用命令。`);
    let commandArgs = entry.path.split(' ').length === 2 ? args.slice(2) : args.slice(1);
    const { flags } = pickArgs(commandArgs);
    if (flags.has('help')) {
      print({ command: `sulafat ${entry.path}`, summary: entry.summary, params: entry.params });
      return EXIT_CODES.ok;
    }
    if (flags.has('source') && typeof flags.get('source') === 'boolean') throw usage('--source 需要一个值');
    // Validate required params before contacting the engine, so usage errors
    // stay usage errors rather than turning into a generic 400.
    for (const parameter of entry.params ?? []) {
      if (!parameter.required) continue;
      if (!flags.has(parameter.name)) {
        // Convenience defaults: source/search handled separately; index is
        // allowed to default to 0 only for `play` when explicitly omitted by a
        // shorthand caller? Enji requires it, so keep it required.
        throw usage(`命令 ${entry.path} 缺少 --${parameter.name} 参数`);
      }
    }
    if (entry.path === 'search search') {
      const text = flags.get('text');
      if (typeof text !== 'string' || !text.trim()) throw usage('缺少 --text 参数');
    }
    for (const numericName of ['index', 'progress', 'volume', 'favorite', 'from', 'to']) {
      if (flags.has(numericName)) {
        const raw = flags.get(numericName);
        if (numericName === 'favorite') parseBoolStrict(raw, numericName);
        else parseNumberStrict(raw, numericName);
      }
    }
    const flagValues = Object.fromEntries(flags.entries());
    const body = entry.body ? entry.body(flagValues) : {};
    validateOutputNumbers(body);
    const result = await request(io, `/api/engine/${entry.endpoint}`, { method: 'POST', body, timeoutMs: 12000 });
    print(result);
    return EXIT_CODES.ok;
  } catch (error) {
    if (error instanceof CliFailure) {
      stderr(`error[${error.code}]: ${error.message}\n`);
      return error.exitCode;
    }
    if (error instanceof AppError) {
      stderr(`error[${error.code}]: ${error.message}\n`);
      return EXIT_CODES.command_failed;
    }
    stderr(`error[internal_error]: ${error?.message ?? String(error)}\n`);
    return EXIT_CODES.command_failed;
  }
}

export async function main(argv = process.argv.slice(2)) {
  return runCli(argv);
}

if (process.argv[1] && import.meta.url === new URL(`file:///${process.argv[1].replace(/\\/g, '/')}`).href) {
  main()
    .then((code) => {
      process.exitCode = code;
    })
    .catch((error) => {
      process.stderr.write(`error[internal_error]: ${error?.stack || error}\n`);
      process.exitCode = 1;
    });
}
