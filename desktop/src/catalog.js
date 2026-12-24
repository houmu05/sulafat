/**
 * The command-line catalogue. Its shape mirrors Enji's generated CLI:
 * engine commands separated from commands that operate a live UI's controls.
 * `catalog.js` is also served by the local service at GET /api/catalog.
 */

const param = (name, type, description, required = true) => ({ name, type, description, required });

export const COMMANDS = [
  {
    path: 'search search',
    summary: '同时搜索本地曲库与 Lua 在线音源（关闭 Lua 时只搜本地）。',
    params: [param('text', 'text', '歌曲名、歌手或专辑')],
    endpoint: 'search',
    body: (flags) => ({ text: flags.text ?? '' }),
  },
  {
    path: 'search clear',
    summary: '清空当前搜索，保留搜索历史。',
    params: [],
    endpoint: 'clear-search',
  },
  {
    path: 'play',
    summary: '从列表的第 index 首开始播放；Search 来源包含本地与在线结果。',
    params: [
      param('source', 'Search|Local|Favorites|History|Playlist', '来源。Playlist 还需 --playlist 或先打开一个歌单'),
      param('index', 'int', '从 0 开始的曲目位置'),
      param('playlist', 'text', '集合 id（可选）：daily、roam、heart、repeat、night、album-…、user-…、lua-…', false),
    ],
    endpoint: 'play',
    body: (flags) => ({
      source: flags.source ?? '',
      index: numberFlag(flags.index, 0),
      ...(flags.playlist ? { playlist: flags.playlist } : {}),
    }),
  },
  {
    path: 'play-queue',
    summary: '播放播放队列中第 index 首。',
    params: [param('index', 'int', '队列位置')],
    endpoint: 'play-queue',
    body: (flags) => ({ index: numberFlag(flags.index, -1) }),
  },
  {
    path: 'remove-from-queue',
    summary: '从播放队列移除第 index 首；如果移除的是正在播放的歌，会接着播放队列里的下一首（保持原来的播放/暂停状态）。',
    params: [param('index', 'int', '队列位置，从 0 开始')],
    endpoint: 'queue-remove',
    body: (flags) => ({ index: numberFlag(flags.index, -1) }),
  },
  {
    path: 'move-in-queue',
    summary: '把队列中的一首歌从 from 位置移动到 to 位置，当前歌曲不中断。',
    params: [param('from', 'int', '原位置'), param('to', 'int', '目标位置')],
    endpoint: 'queue-move',
    body: (flags) => ({ from: numberFlag(flags.from, -1), to: numberFlag(flags.to, -1) }),
  },
  {
    path: 'queue-sort',
    summary: '按歌曲名、歌手、专辑或时长重排播放队列，当前播放不中断。',
    params: [
      param('by', 'title|artist|album|duration', '排序字段'),
      param('direction', 'asc|desc', '升序或降序（默认 asc）', false),
    ],
    endpoint: 'queue-sort',
    body: (flags) => ({ by: flags.by ?? 'title', direction: flags.direction ?? 'asc' }),
  },
  {
    path: 'clear-queue',
    summary: '清空播放队列并停止播放。',
    params: [],
    endpoint: 'queue-clear',
  },
  {
    path: 'toggle',
    summary: '暂停，或继续播放；由正在运行的界面执行真实音频播放。',
    params: [],
    endpoint: 'toggle',
  },
  {
    path: 'next-song',
    summary: '下一首（遵循当前播放模式；单曲循环下手动切歌仍前进）。',
    params: [],
    endpoint: 'next-song',
  },
  {
    path: 'previous-song',
    summary: '上一首。',
    params: [],
    endpoint: 'previous-song',
  },
  {
    path: 'next-mode',
    summary: '在列表循环、单曲循环、随机播放之间轮换。',
    params: [],
    endpoint: 'next-mode',
  },
  {
    path: 'set-mode',
    summary: '直接设置播放模式：loop（列表循环）、one（单曲循环）、shuffle（随机播放）。',
    params: [param('mode', 'loop|one|shuffle', '播放模式')],
    endpoint: 'set-mode',
    body: (flags) => ({ mode: flags.mode ?? '' }),
  },
  {
    path: 'set-lyrics-size',
    summary: '设置正在播放页的歌词字号：standard、large 或 xlarge。',
    params: [param('size', 'standard|large|xlarge', '歌词字号')],
    endpoint: 'set-lyrics-size',
    body: (flags) => ({ size: flags.size ?? '' }),
  },
  {
    path: 'seek',
    summary: '跳到歌曲的某个比例位置，例如 0.35 表示 35%。',
    params: [param('progress', 'float', '进度 0–1')],
    endpoint: 'seek',
    body: (flags) => ({ progress: numberFlag(flags.progress, 0) }),
  },
  {
    path: 'set-volume',
    summary: '设置音量百分比（0–100）。',
    params: [param('volume', 'float', '音量 0–100')],
    endpoint: 'set-volume',
    body: (flags) => ({ volume: numberFlag(flags.volume, 72) }),
  },
  {
    path: 'toggle-like',
    summary: '喜欢或取消喜欢正在播放的歌曲。',
    params: [],
    endpoint: 'toggle-like',
  },
  {
    path: 'set-favorite',
    summary: '设置指定歌曲的喜欢状态。',
    params: [param('trackId', 'text', '曲目 id'), param('favorite', 'bool', 'true 或 false')],
    endpoint: 'set-favorite',
    body: (flags) => ({ trackId: flags.trackId ?? '', favorite: boolFlag(flags.favorite, false) }),
  },
  {
    path: 'set-lua',
    summary: '开启或关闭 Lua 在线音源。关闭后不发起在线补全与在线搜索，只保留本地歌曲、内嵌或同名封面/歌词。',
    params: [param('on', 'bool', 'true 或 false')],
    endpoint: 'set-lua',
    body: (flags) => ({ on: boolFlag(flags.on, false) }),
  },
  {
    path: 'rescan',
    summary: '重新扫描当前音乐文件夹（在后台增量进行）。',
    params: [param('folder', 'text', '本次扫描的文件夹（可选）', false)],
    endpoint: 'rescan',
    body: (flags) => (flags.folder ? { folder: flags.folder } : {}),
  },
  {
    path: 'add-folder',
    summary: '把音乐文件夹设为当前曲库并开始扫描（对应设置里的“音乐文件夹”）。',
    params: [param('folder', 'text', '本地音乐文件夹的绝对路径')],
    endpoint: 'set-library-folder',
    body: (flags) => ({ folder: flags.folder ?? '' }),
  },
  {
    path: 'page',
    summary: '通过正在运行的界面激活导航控件来切换页面：home、search、library、favorites、settings、now、back。',
    params: [param('name', 'text', '目标页面')],
    endpoint: 'page',
    body: (flags) => ({ name: flags.name ?? flags.page ?? '' }),
  },
];

export const UI_COMMANDS = [
  {
    path: 'ui inspect',
    summary: '列出运行中界面当前挂载的控件（目标 id、语义角色、可访问名称、状态、值）。',
    params: [],
    inspect: true,
  },
  {
    path: 'ui activate',
    summary: '像用户点击一样激活按钮、链接或导航控件。',
    params: [param('target', 'text', 'ui inspect 返回的控件 target')],
    action: 'activate',
    needsValue: false,
  },
  {
    path: 'ui edit',
    summary: '改写文本输入框的草稿文本；重复执行结果一致。',
    params: [param('target', 'text', '控件 target'), param('value', 'text', '新文本')],
    action: 'edit',
    needsValue: true,
  },
  {
    path: 'ui submit',
    summary: '提交文本输入框（例如提交搜索）。',
    params: [param('target', 'text', '控件 target')],
    action: 'submit',
    needsValue: false,
  },
  {
    path: 'ui set-bool',
    summary: '设置开关或复选框的值。',
    params: [param('target', 'text', '控件 target'), param('value', 'bool', 'true 或 false')],
    action: 'set-bool',
    needsValue: true,
    valueType: 'bool',
  },
  {
    path: 'ui set-number',
    summary: '设置并提交滑块的值（音量以 0–100、播放进度以 0–100 的界面值表示）。',
    params: [param('target', 'text', '控件 target'), param('value', 'float', '新数值')],
    action: 'set-number',
    needsValue: true,
    valueType: 'number',
  },
  {
    path: 'ui focus',
    summary: '把键盘焦点给一个控件。',
    params: [param('target', 'text', '控件 target')],
    action: 'focus',
    needsValue: false,
  },
];

export const QUERIES = [
  {
    path: 'state',
    summary: '读取引擎状态，可只返回指定字段；默认输出 {"revision":…,"values":{…}}。',
    params: [param('path', 'text...', '可选：模块前缀、字段名或点分路径', false)],
  },
  {
    path: 'sessions',
    summary: '列出正在运行并有心跳的界面会话。',
    params: [],
  },
  {
    path: 'catalog',
    summary: '输出整份引擎与界面命令目录（JSON）。',
    params: [],
  },
];

export const SHELL_COMMANDS = [
  { path: 'open', summary: '启动本地服务与 Lilt 桌面窗口；已运行且窗口在线时不会重复打开。' },
  { path: 'stop', summary: '停止本地服务。' },
];

export const EXIT_CODES = {
  ok: 0,
  command_failed: 1,
  usage: 2,
  not_running: 3,
};

function numberFlag(value, fallback) {
  if (value === undefined) return fallback;
  const number = Number(value);
  return Number.isFinite(number) ? number : NaN;
}

function boolFlag(value, fallback) {
  if (value === undefined) return fallback;
  if (typeof value === 'boolean') return value;
  const text = String(value).toLowerCase();
  if (['true', '1', 'yes', 'on'].includes(text)) return true;
  if (['false', '0', 'no', 'off'].includes(text)) return false;
  return Boolean(value);
}

export function findCommand(path) {
  return [...COMMANDS, ...UI_COMMANDS, ...QUERIES].find((item) => item.path === path) ?? null;
}
