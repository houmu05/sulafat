/**
 * The preview's bundled online source. It uses Apple's public search preview
 * API so every listed online track has a real, playable 30-second preview.
 * These definitions are local editorial playlist recipes, not user data.
 */
export const ONLINE_SOURCE = {
  id: 'lua-preview',
  name: 'Lua 音源',
  provider: 'iTunes Preview',
  disclaimer: '在线曲目为公开试听片段（约 30 秒）。',
};

export const ONLINE_PLAYLIST_DEFS = [
  {
    id: 'lua-ember',
    name: '余烬电台',
    subtitle: 'City pop · 霓虹之后',
    description: '霓虹收进夜色，合成器与贝斯还醒着。',
    query: 'city pop',
  },
  {
    id: 'lua-piano',
    name: '留白时刻',
    subtitle: '钢琴与室内乐',
    description: '给阅读、写字和一杯热茶留一点空白。',
    query: 'piano instrumental',
  },
  {
    id: 'lua-indie',
    name: '独立频率',
    subtitle: '新声与轻摇滚',
    description: '还没被很多人听见的好歌。',
    query: 'indie pop',
  },
  {
    id: 'lua-jazz',
    name: '午夜爵士',
    subtitle: 'Jazz & soul',
    description: '慢下来，再听一杯。',
    query: 'jazz classics',
  },
  {
    id: 'lua-pulse',
    name: '电子脉冲',
    subtitle: 'Electronic / dance',
    description: '把心跳调到同一拍。',
    query: 'electronic dance',
  },
  {
    id: 'lua-dream',
    name: '梦境流行',
    subtitle: 'Dream pop & ambient',
    description: '适合戴上耳机，把世界调低一格。',
    query: 'dream pop',
  },
];

export const ONLINE_TRACKS_PER_PLAYLIST = 6;
export const ONLINE_CACHE_TTL_MS = 12 * 60 * 60 * 1000;
