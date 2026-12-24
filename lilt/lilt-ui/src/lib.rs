//! The native Bern interface for Sulafat / 天琴.
//!
//! The visual language follows the Sulafat design: a deep ink shell, one
//! accent that follows the album artwork, a persistent sidebar, album cards,
//! a right-hand queue drawer and a fixed player bar. Every control here is
//! a native Bern control; there is no web view.

use bern::prelude::*;
use lilt_protocol::lilt::{self, LibraryTab, Page, SearchTab, SettingsSection, SortKey};

style! {
    // Surfaces. Every colour is written for both appearances because the
    // asset palette is intentionally dark-first; the app pins dark mode.
    Stack.shell {
        background: color(light: "#111116", dark: "#111116"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
    }
    Stack.side {
        background: color(light: "#0B0B0F", dark: "#0B0B0F"),
        foreground: color(light: "#EEE8E2", dark: "#EEE8E2"),
        border: border(color(light: "#1F1F29", dark: "#1F1F29"), width: 1),
    }
    Stack.panel {
        background: color(light: "#16161D", dark: "#16161D"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
        border: border(color(light: "#272732", dark: "#272732"), width: 1),
        corner: 18,
    }
    Stack.hero {
        background: color(light: "#1E1419", dark: "#1E1419"),
        foreground: color(light: "#FAF1EB", dark: "#FAF1EB"),
        border: border(color(light: "#4A2932", dark: "#4A2932"), width: 1),
        corner: 22,
        shadow: shadow(24, y: 10, opacity: 0.22),
    }
    Stack.bar {
        background: color(light: "#0D0D12", dark: "#0D0D12"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
        border: border(color(light: "#24242F", dark: "#24242F"), width: 1),
    }
    Stack.logo {
        background: color(light: "#2C171E", dark: "#2C171E"),
        border: border(color(light: "#5A2C38", dark: "#5A2C38"), width: 1),
        corner: 13,
    }
    Stack.note {
        background: color(light: "#17141A", dark: "#17141A"),
        foreground: color(light: "#E6DED8", dark: "#E6DED8"),
        border: border(color(light: "#2E232D", dark: "#2E232D"), width: 1),
        corner: 14,
    }
    Stack.cover_well {
        background: color(light: "#1C1318", dark: "#1C1318"),
        foreground: color(light: "#F4DDD5", dark: "#F4DDD5"),
        border: border(color(light: "#3B222B", dark: "#3B222B"), width: 1),
        corner: 20,
    }
    Stack.cover_hero {
        background: color(light: "#23161C", dark: "#23161C"),
        foreground: color(light: "#F4DDD5", dark: "#F4DDD5"),
        border: border(color(light: "#4A2932", dark: "#4A2932"), width: 1),
        corner: 22,
    }
    Stack.thumb_ph {
        background: color(light: "#23161C", dark: "#23161C"),
        foreground: color(light: "#FFB3AF", dark: "#FFB3AF"),
        corner: 9,
    }
    Stack.swatch {
        background: accent,
        corner: 12,
    }
    Stack.song_title {
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
    }

    // Buttons.
    Button.nav {
        background: color(light: "#0B0B0F", dark: "#0B0B0F"),
        foreground: color(light: "#A9A3B4", dark: "#A9A3B4"),
        border: border(color(light: "#0B0B0F", dark: "#0B0B0F"), width: 0),
        corner: 11,
        padding: 10,
        hover: background(color(light: "#181821", dark: "#181821")),
        pressed: background(color(light: "#20202B", dark: "#20202B")),
    }
    Button.nav_on {
        background: color(light: "#2E1820", dark: "#2E1820"),
        foreground: color(light: "#FFB5B0", dark: "#FFB5B0"),
        border: border(color(light: "#5E2C39", dark: "#5E2C39"), width: 1),
        corner: 11,
        padding: 10,
    }
    Button.cardbtn {
        background: color(light: "#16161D", dark: "#16161D"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
        border: border(color(light: "#262631", dark: "#262631"), width: 1),
        corner: 16,
        padding: 8,
        hover: background(color(light: "#1F1F2A", dark: "#1F1F2A")),
        pressed: background(color(light: "#282836", dark: "#282836")),
    }
    Button.trackbtn {
        background: color(light: "#16161D", dark: "#16161D"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
        border: border(color(light: "#16161D", dark: "#16161D"), width: 0),
        corner: 8,
        padding: 0,
        hover: background(color(light: "#21212D", dark: "#21212D")),
        pressed: background(color(light: "#2A2A39", dark: "#2A2A39")),
    }
    Button.settingscard {
        background: color(light: "#16161D", dark: "#16161D"),
        foreground: color(light: "#F3EDE7", dark: "#F3EDE7"),
        border: border(color(light: "#272732", dark: "#272732"), width: 1),
        corner: 16,
        padding: 0,
        hover: background(color(light: "#1F1F2A", dark: "#1F1F2A")),
        pressed: background(color(light: "#282836", dark: "#282836")),
    }
    IconButton.playbtn {
        background: accent,
        foreground: on_accent,
        corner: 22,
    }
}

#[bern::session]
pub struct LiltDraft {
    /// Rows selected in the native list; kept for compatibility.
    pub chosen: Vec<String>,
    /// Folder to scan. Empty means the default music folder.
    pub folder: String,
    /// Search text, applied with the Search button or Return.
    pub search: String,
    /// Whether the right-hand queue drawer is open.
    pub queue_open: bool,
    /// Name for a new playlist.
    pub new_playlist_name: String,
    /// New name while renaming a playlist.
    pub rename_playlist: String,
}

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

#[component]
pub fn app(app: lilt::Client, windows: AppWindows, #[session] draft: LiltDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, palette: app.palette) {
            Window(
                id: main,
                title: tr! { "zh-Hans" => "Sulafat · 天琴", "en" => "Sulafat" },
                initial: open,
                width: 1480,
                height: 920,
                min_width: 1360,
                min_height: 740
            ) {
                Stack(variant: shell) {
                    Row(gap: 0) {
                        sidebar(app: app)
                        Column(gap: 0) {
                            ScrollView(axis: vertical) {
                                Column(gap: 18, padding: 28) {
                                    if app.page == Page::Home { home_page(app: app) }
                                    if app.page == Page::Search { search_page(app: app) }
                                    if app.page == Page::Library { library_page(app: app) }
                                    if app.page == Page::Album { album_detail_page(app: app) }
                                    if app.page == Page::Artist { artist_detail_page(app: app) }
                                    if app.page == Page::NowPlaying { now_page(app: app) }
                                    if app.page == Page::Playlists { playlists_page(app: app) }
                                    if app.page == Page::PlaylistDetail { playlist_detail_page(app: app) }
                                    if app.page == Page::Settings { settings_page(app: app) }
                                }
                            }
                            player_bar(app: app)
                        }
                        if draft.queue_open { queue_panel(app: app) }
                    }
                }
            }
        }
    }
}

#[component]
pub fn sidebar(app: lilt::Client) -> impl View {
    ui! {
        Stack(variant: side, align: top_leading) {
            Column(gap: 6, padding: 16, width: 230) {
                Row(gap: 10, align: center, padding_x: 4, padding_y: 8) {
                    Image(source: "assets/sulafat.png", label: tr! { "zh-Hans" => "Sulafat 徽标", "en" => "Sulafat mark" }, width: 42, height: 42, corner: 11)
                    Column(gap: 0) {
                        Text(content: tr! { "zh-Hans" => "Sulafat", "en" => "Sulafat" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "Lyra · local music" }, style: caption, emphasis: secondary)
                    }
                }
                Column(gap: 4, padding_y: 10) {
                    if app.page == Page::Home {
                        Button(id: nav_home_on, label: tr! { "zh-Hans" => "首页", "en" => "Home" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "首页", "en" => "Home" }, icon: "house", display: icon)
                                Text(content: tr! { "zh-Hans" => "首页", "en" => "Home" }, style: body)
                            }
                        } => app.go(Page::Home)
                    } else {
                        Button(id: nav_home, label: tr! { "zh-Hans" => "首页", "en" => "Home" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "首页", "en" => "Home" }, icon: "house", display: icon)
                                Text(content: tr! { "zh-Hans" => "首页", "en" => "Home" }, style: body)
                            }
                        } => app.go(Page::Home)
                    }
                    if app.page == Page::Search {
                        Button(id: nav_search_on, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", display: icon)
                                Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: body)
                            }
                        } => app.go(Page::Search)
                    } else {
                        Button(id: nav_search, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", display: icon)
                                Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: body)
                            }
                        } => app.go(Page::Search)
                    }
                    if app.page == Page::Library || app.page == Page::Album || app.page == Page::Artist {
                        Button(id: nav_library_on, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon)
                                Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: body)
                            }
                        } => app.go(Page::Library)
                    } else {
                        Button(id: nav_library, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon)
                                Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: body)
                            }
                        } => app.go(Page::Library)
                    }
                    if app.page == Page::NowPlaying {
                        Button(id: nav_now_on, label: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, icon: "play.rectangle", display: icon)
                                Text(content: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, style: body)
                            }
                        } => app.go(Page::NowPlaying)
                    } else {
                        Button(id: nav_now, label: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, icon: "play.rectangle", display: icon)
                                Text(content: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, style: body)
                            }
                        } => app.go(Page::NowPlaying)
                    }
                    if app.page == Page::Playlists || app.page == Page::PlaylistDetail {
                        Button(id: nav_playlists_on, label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, icon: "list.bullet", display: icon)
                                Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: body)
                            }
                        } => app.go(Page::Playlists)
                    } else {
                        Button(id: nav_playlists, label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, icon: "list.bullet", display: icon)
                                Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: body)
                            }
                        } => app.go(Page::Playlists)
                    }
                }
                Column(gap: 2, padding_x: 10, padding_y: 6) {
                    Text(content: tr! { "zh-Hans" => "我的曲库", "en" => "My library" }, style: caption, emphasis: secondary)
                    Text(content: app.library_count, style: body, bold: true, lines: 1)
                }
                Spacer
                Stack(variant: note) {
                    Column(gap: 4, padding: 12) {
                        Row(gap: 6, align: center) {
                            Label(title: tr! { "zh-Hans" => "本地优先", "en" => "Local first" }, icon: "sparkles", display: icon, color: accent)
                            Text(content: tr! { "zh-Hans" => "本地优先", "en" => "Local first" }, style: caption, color: accent, bold: true)
                        }
                        Text(content: tr! { "zh-Hans" => "无账号 · 无遥测 · 原生播放", "en" => "No account · no telemetry · native playback" }, style: caption, emphasis: secondary)
                    }
                }
                Column(gap: 4, padding_y: 8) {
                    if app.page == Page::Settings {
                        Button(id: nav_settings_on, label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "设置", "en" => "Settings" }, icon: "gearshape", display: icon)
                                Text(content: tr! { "zh-Hans" => "设置", "en" => "Settings" }, style: body)
                            }
                        } => app.go(Page::Settings)
                    } else {
                        Button(id: nav_settings, label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "设置", "en" => "Settings" }, icon: "gearshape", display: icon)
                                Text(content: tr! { "zh-Hans" => "设置", "en" => "Settings" }, style: body)
                            }
                        } => app.go(Page::Settings)
                    }
                    Row(gap: 8, align: center, padding_x: 8) {
                        Text(content: tr! { "zh-Hans" => "Sulafat", "en" => "Sulafat" }, style: caption, emphasis: secondary)
                        Spacer
                        Text(content: tr! { "zh-Hans" => "v{version}", "en" => "v{version}"; version: window.app_version }, style: caption, emphasis: secondary)
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

#[component]
pub fn home_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 18) {
            Row(gap: 12, align: center) {
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "SULAFAT · 天琴", "en" => "SULAFAT · LYRA" }, style: caption, emphasis: secondary)
                    Text(content: tr! { "zh-Hans" => "发现音乐", "en" => "Discover" }, style: title, bold: true)
                }
                Spacer
                if app.scanning {
                    Row(gap: 6, align: center) {
                        Label(title: tr! { "zh-Hans" => "正在扫描", "en" => "Scanning" }, icon: "arrow.triangle.2.circlepath", display: icon, color: accent)
                        Text(content: tr! { "zh-Hans" => "正在扫描音乐文件夹…", "en" => "Scanning your music folder…" }, style: caption, color: accent)
                    }
                }
                Button(id: home_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", enabled: !app.scanning) => app.rescan()
            }
            Stack(variant: hero) {
                Row(gap: 26, padding: 26, align: center) {
                    if app.has_hero_cover {
                        Image(source: app.hero_cover, label: app.hero_title, width: 210, height: 210, fit: cover, corner: 18)
                    } else {
                        Stack(variant: cover_hero, width: 210, height: 210) {
                            Column(width: 210, height: 210, align: center, padding_y: 54, gap: 4) {
                                Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 72)
                                Text(content: tr! { "zh-Hans" => "SULAFAT", "en" => "SULAFAT" }, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    Column(gap: 10) {
                        Text(content: tr! { "zh-Hans" => "推荐 · 本地专辑", "en" => "Recommended · local album" }, style: caption, color: accent)
                        Text(content: app.hero_title, style: large_title, font_size: 42, bold: true, lines: 1)
                        Text(content: app.hero_artist, style: headline)
                        Text(content: app.hero_note, style: caption, emphasis: secondary)
                        Row(gap: 10, align: center, padding_y: 6) {
                            Button(id: hero_play, label: tr! { "zh-Hans" => "播放专辑", "en" => "Play album" }, icon: "play.fill", prominence: prominent, enabled: app.has_albums) => app.play_album(app.hero_album)
                            Button(id: hero_open_album, label: tr! { "zh-Hans" => "查看专辑", "en" => "Open album" }, icon: "square.grid.2x2", enabled: app.has_albums) => app.open_album(app.hero_album)
                            Button(id: hero_go_now, label: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, icon: "play.rectangle", enabled: app.has_current) => app.go(Page::NowPlaying)
                        }
                    }
                    Spacer
                }
            }
            // Daily picks
            Row(gap: 10, align: center) {
                Column(gap: 1) {
                    Text(content: tr! { "zh-Hans" => "每日推荐", "en" => "Daily picks" }, style: headline, bold: true)
                    Text(content: tr! { "zh-Hans" => "按当天日期从你的本地曲库挑选，每天换一批", "en" => "Chosen from your local library for today; a new batch each day" }, style: caption, emphasis: secondary)
                }
                Spacer
                Text(content: tr! { "zh-Hans" => "今日精选", "en" => "Today's picks" }, style: caption, emphasis: secondary)
            }
            if app.has_daily {
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.daily, key: id) |track| {
                            daily_row(app: app, track: track)
                        }
                    }
                }
            } else {
                Stack(variant: note) {
                    Column(gap: 4, padding: 14) {
                        Text(content: tr! { "zh-Hans" => "每日推荐会在扫描本地曲库后出现", "en" => "Daily picks appear after your local library is scanned" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "把音乐放进 Music 文件夹后重新扫描，或到设置中指定其他文件夹。", "en" => "Put music in your Music folder and rescan, or choose another folder in Settings." }, style: caption, emphasis: secondary)
                    }
                }
            }
            // Recently played
            Row(gap: 10, align: center) {
                Column(gap: 1) {
                    Text(content: tr! { "zh-Hans" => "最近播放", "en" => "Recently played" }, style: headline, bold: true)
                    Text(content: tr! { "zh-Hans" => "回到刚才听过的歌曲", "en" => "Jump back into what you were listening to" }, style: caption, emphasis: secondary)
                }
                Spacer
            }
            if app.has_recent {
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.recent, key: id) |track| {
                            recent_row(app: app, track: track)
                        }
                    }
                }
            } else {
                Stack(variant: note) {
                    Column(gap: 4, padding: 14) {
                        Text(content: tr! { "zh-Hans" => "还没有最近播放记录", "en" => "No recently played tracks yet" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "在曲库或每日推荐中点一首歌开始播放，这里会记住你听过的曲目。", "en" => "Play a song from the library or daily picks and it will show up here." }, style: caption, emphasis: secondary)
                    }
                }
            }
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local albums" }, style: headline, bold: true)
                Spacer
                Text(content: app.library_count, style: caption, emphasis: secondary)
            }
            if app.has_albums {
                Grid(min_width: 190, gap: 16) {
                    ForEach(items: app.albums, key: id) |album| {
                        album_card(app: app, album: album)
                    }
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 8, padding: 24) {
                        Text(content: tr! { "zh-Hans" => "还没有本地专辑", "en" => "No local albums yet" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "默认扫描当前用户的 Music 文件夹。把音乐放进去后点“重新扫描”，或到设置里指定其他文件夹。", "en" => "The default scan reads your Music folder. Add music and rescan, or choose another folder in Settings." }, style: body, emphasis: secondary)
                        Row(gap: 8, align: center) {
                            Button(id: empty_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", prominence: prominent, enabled: !app.scanning) => app.rescan()
                            Button(id: empty_settings, label: tr! { "zh-Hans" => "打开设置", "en" => "Open settings" }, icon: "gearshape") => app.go(Page::Settings)
                        }
                    }
                }
            }
            Stack(variant: panel) {
                Column(gap: 6, padding: 18) {
                    Row(gap: 8, align: center) {
                        Text(content: tr! { "zh-Hans" => "Windows 原生测试版", "en" => "Windows native beta" }, style: caption, color: accent, bold: true)
                        Spacer
                        Text(content: tr! { "zh-Hans" => "版本 {version}", "en" => "Version {version}"; version: window.app_version }, style: caption, emphasis: secondary)
                    }
                    Text(content: tr! { "zh-Hans" => "单二进制 Rust 引擎 + Bern 原生界面。本地曲库、专辑封面、逐行歌词、歌单与队列已接入；Lua 测试版仅加载并展示本地插件，在线音源将在后续版本接入。", "en" => "A single Rust engine with a native Bern interface. Local library, album artwork, synced lyrics, playlists and the queue are included; the Lua beta only loads and lists local plugins, and online sources come later." }, style: caption, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn album_card(app: lilt::Client, album: lilt::AlbumCard) -> impl View {
    ui! {
        Column(gap: 7) {
            Button(id: open_album, label: album.title, variant: cardbtn, width: fill) {
                Column(gap: 0) {
                    if album.has_cover {
                        Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover, corner: 12)
                    } else {
                        Stack(variant: cover_well) {
                            Row(gap: 0, align: center) {
                                Column(height: 196, align: center, gap: 6, padding_y: 56) {
                                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title, color: accent, font_size: 44)
                                    Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                            }
                        }
                    }
                }
            } => app.open_album(album.title)
            Text(content: album.title, style: body, bold: true, lines: 1)
            Row(gap: 8, align: center) {
                Text(content: album.artist, style: caption, emphasis: secondary, lines: 1)
                Spacer
                Text(content: album.count, style: caption, emphasis: secondary)
            }
        }
    }
}

#[component]
pub fn artist_card(app: lilt::Client, artist: lilt::ArtistRow) -> impl View {
    ui! {
        Button(id: open_artist, label: artist.name, variant: cardbtn, width: fill) {
            Row(gap: 12, padding: 6, align: center) {
                if artist.has_cover {
                    Image(source: artist.cover, label: artist.name, width: 52, height: 52, fit: cover, corner: 26)
                } else {
                    Stack(variant: thumb_ph, width: 52, height: 52) {
                        Column(width: 52, height: 52, align: center, padding_y: 13) {
                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: body, color: accent, bold: true)
                        }
                    }
                }
                Column(gap: 2) {
                    Text(content: artist.name, style: body, bold: true, lines: 1)
                    Text(content: artist.count, style: caption, emphasis: secondary)
                }
                Spacer
                Text(content: artist.album_count, style: caption, emphasis: secondary)
            }
        } => app.open_artist(artist.name)
    }
}

#[component]
pub fn daily_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Button(id: play_daily, label: track.title, variant: trackbtn, width: fill) {
            Row(gap: 12, align: center, padding_x: 16, padding_y: 9) {
                Column(width: 34) {
                    Text(content: track.index, style: caption, emphasis: secondary)
                }
                Stack(variant: song_title) {
                    Column(width: 380) {
                        Text(content: track.title, style: body, bold: true, lines: 1)
                    }
                }
                Column(width: 220) {
                    Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                }
                Spacer
                Text(content: track.duration, style: caption, emphasis: secondary)
            }
        } => app.play_daily(track.id)
    }
}

#[component]
pub fn recent_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Button(id: play_recent, label: track.title, variant: trackbtn, width: fill) {
            Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                Column(width: 34) {
                    Text(content: track.index, style: caption, emphasis: secondary)
                }
                Stack(variant: song_title) {
                    Column(width: 380) {
                        Text(content: track.title, style: body, bold: true, lines: 1)
                    }
                }
                Column(width: 220) {
                    Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                }
                Spacer
                Text(content: track.duration, style: caption, emphasis: secondary)
            }
        } => app.play_recent(track.id)
    }
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

#[component]
pub fn library_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 12, align: center) {
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "LIBRARY", "en" => "LIBRARY" }, style: caption, emphasis: secondary)
                    Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: title, bold: true)
                }
                Spacer
                Button(id: lib_play_all, label: tr! { "zh-Hans" => "播放当前列表", "en" => "Play this list" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                Button(id: lib_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", enabled: !app.scanning) => app.rescan()
            }
            Row(gap: 12, align: center) {
                Picker(id: library_tabs, label: tr! { "zh-Hans" => "音乐库分类", "en" => "Library section" }, selected: app.library_tab, style: chips, label_hidden: true) => app.set_library_tab(app.library_tab)
                Spacer
                Text(content: tr! { "zh-Hans" => "排序", "en" => "Sort" }, style: caption, emphasis: secondary)
                Picker(id: library_sort, label: tr! { "zh-Hans" => "排序方式", "en" => "Sort by" }, selected: app.sort_key, style: menu, label_hidden: true) => app.set_sort(app.sort_key)
            }
            Row(gap: 10, align: center) {
                Text(content: app.status, style: caption, emphasis: secondary)
                Spacer
                Text(content: app.feedback, style: caption, emphasis: secondary)
            }
            if app.library_tab == LibraryTab::Tracks || app.library_tab == LibraryTab::Favorites {
                if app.has_tracks {
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            Row(gap: 12, padding_x: 16, padding_y: 10, align: center) {
                                Column(width: 34) {
                                    Text(content: tr! { "zh-Hans" => "#", "en" => "#" }, style: caption, emphasis: secondary)
                                }
                                Column(width: 300) {
                                    Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                                }
                                Column(width: 170) {
                                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, emphasis: secondary)
                                }
                                Column(width: 165) {
                                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Column(width: 52) {
                                    Text(content: tr! { "zh-Hans" => "时长", "en" => "Time" }, style: caption, emphasis: secondary)
                                }
                            }
                            Divider
                            ForEach(items: app.tracks, key: id) |track| {
                                track_row(app: app, track: track)
                            }
                        }
                    }
                } else {
                    Stack(variant: panel) {
                        Column(gap: 8, padding: 28, align: center) {
                            Text(content: tr! { "zh-Hans" => "这里还没有歌曲", "en" => "No songs here yet" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "到设置里指定音乐文件夹并扫描；收藏的歌曲会出现在“我喜欢”。", "en" => "Choose and scan a music folder in Settings; favorited songs appear under Favorites." }, style: body, emphasis: secondary)
                            Button(id: lib_go_settings, label: tr! { "zh-Hans" => "打开设置", "en" => "Open settings" }, icon: "gearshape") => app.go(Page::Settings)
                        }
                    }
                }
                Row(gap: 10, align: center) {
                    Button(id: lib_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                    Text(content: app.page_label, style: caption, emphasis: secondary)
                    Button(id: lib_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                    Spacer
                    Text(content: tr! { "zh-Hans" => "点选一行即可从这首歌开始播放当前列表", "en" => "Click a row to play the list from that song" }, style: caption, emphasis: secondary)
                }
            }
            if app.library_tab == LibraryTab::Albums {
                if app.has_albums {
                    Grid(min_width: 190, gap: 16) {
                        ForEach(items: app.albums, key: id) |album| {
                            album_card(app: app, album: album)
                        }
                    }
                } else {
                    Stack(variant: panel) {
                        Column(gap: 6, padding: 24) {
                            Text(content: tr! { "zh-Hans" => "还没有专辑", "en" => "No albums yet" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "扫描曲库后，专辑会按名称显示在这里。", "en" => "Your albums will appear here after the library is scanned." }, style: body, emphasis: secondary)
                        }
                    }
                }
            }
            if app.library_tab == LibraryTab::Artists {
                if app.has_artists {
                    Grid(min_width: 260, gap: 12) {
                        ForEach(items: app.artists, key: id) |artist| {
                            artist_card(app: app, artist: artist)
                        }
                    }
                } else {
                    Stack(variant: panel) {
                        Column(gap: 6, padding: 24) {
                            Text(content: tr! { "zh-Hans" => "还没有艺术家", "en" => "No artists yet" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "扫描曲库后，艺术家会按名称显示在这里。", "en" => "Your artists will appear here after the library is scanned." }, style: body, emphasis: secondary)
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn track_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Button(id: play_row, label: track.title, variant: trackbtn, width: fill) {
            Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                Column(width: 34) {
                    Text(content: track.index, style: caption, emphasis: secondary)
                }
                Stack(variant: song_title) {
                    Column(width: 300) {
                        Text(content: track.title, style: body, bold: true, lines: 1)
                    }
                }
                Column(width: 170) {
                    Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                }
                Column(width: 165) {
                    Text(content: track.album, style: body, emphasis: secondary, lines: 1)
                }
                Spacer
                if track.favorite {
                    Label(title: tr! { "zh-Hans" => "已喜欢", "en" => "Favorite" }, icon: "heart.fill", display: icon, color: accent)
                }
                Column(width: 52) {
                    Text(content: track.duration, style: caption, emphasis: secondary)
                }
            }
        } => app.play_track(track.id)
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

#[component]
pub fn search_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 16) {
            Column(gap: 2) {
                Text(content: tr! { "zh-Hans" => "SEARCH", "en" => "SEARCH" }, style: caption, emphasis: secondary)
                Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: title, bold: true)
            }
            Stack(variant: panel) {
                Column(gap: 10, padding: 16) {
                    Row(gap: 8, align: center) {
                        TextInput(
                            id: search_input,
                            label: tr! { "zh-Hans" => "搜索歌曲", "en" => "Search songs" },
                            label_hidden: true,
                            value: draft.search,
                            prompt: tr! { "zh-Hans" => "搜索歌曲、专辑、艺术家或拼音首字母", "en" => "Search songs, albums, artists or pinyin initials" },
                            submit: clear
                        ) => app.search(draft.search)
                        Button(id: search_button, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", prominence: prominent) => app.search(draft.search)
                        Button(id: clear_search, label: tr! { "zh-Hans" => "清除", "en" => "Clear" }, icon: "xmark") => app.clear_search()
                    }
                    Row(gap: 10, align: center) {
                        Picker(id: search_tabs, label: tr! { "zh-Hans" => "搜索结果分类", "en" => "Result category" }, selected: app.search_tab, style: chips, label_hidden: true) => app.set_search_tab(app.search_tab)
                        Spacer
                        Text(content: app.status, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.search_tab == SearchTab::All || app.search_tab == SearchTab::Songs {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, style: headline, bold: true)
                    Spacer
                    Text(content: app.page_label, style: caption, emphasis: secondary)
                }
                if app.has_tracks {
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            ForEach(items: app.tracks, key: id) |track| {
                                track_row(app: app, track: track)
                            }
                        }
                    }
                    Row(gap: 10, align: center) {
                        Button(id: search_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                        Text(content: app.page_label, style: caption, emphasis: secondary)
                        Button(id: search_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                    }
                } else {
                    Stack(variant: note) {
                        Column(gap: 4, padding: 14) {
                            Text(content: tr! { "zh-Hans" => "没有匹配的歌曲", "en" => "No matching songs" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "本地搜索完全离线，支持中文拼音首字母与全拼。", "en" => "Local search is fully offline and understands pinyin initials and full pinyin." }, style: caption, emphasis: secondary)
                        }
                    }
                }
            }
            if app.search_tab == SearchTab::All || app.search_tab == SearchTab::Albums {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: headline, bold: true)
                    Spacer
                }
                if app.has_albums {
                    Grid(min_width: 190, gap: 16) {
                        ForEach(items: app.albums, key: id) |album| {
                            album_card(app: app, album: album)
                        }
                    }
                } else {
                    Text(content: tr! { "zh-Hans" => "没有匹配的专辑", "en" => "No matching albums" }, style: body, emphasis: secondary)
                }
            }
            if app.search_tab == SearchTab::All || app.search_tab == SearchTab::Artists {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: headline, bold: true)
                    Spacer
                }
                if app.has_artists {
                    Grid(min_width: 260, gap: 12) {
                        ForEach(items: app.artists, key: id) |artist| {
                            artist_card(app: app, artist: artist)
                        }
                    }
                } else {
                    Text(content: tr! { "zh-Hans" => "没有匹配的艺术家", "en" => "No matching artists" }, style: body, emphasis: secondary)
                }
            }
            if app.search_tab == SearchTab::All || app.search_tab == SearchTab::Sources {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "来源", "en" => "Sources" }, style: headline, bold: true)
                    Spacer
                }
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.sources, key: id) |source| {
                            Row(gap: 12, padding_x: 16, padding_y: 12, align: center) {
                                Column(gap: 2) {
                                    Row(gap: 8, align: center) {
                                        Text(content: source.name, style: body, bold: true)
                                        if source.active {
                                            Text(content: tr! { "zh-Hans" => "当前来源", "en" => "Active source" }, style: caption, color: accent)
                                        }
                                    }
                                    Text(content: source.detail, style: caption, emphasis: secondary)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Album detail & artist detail
// ---------------------------------------------------------------------------

#[component]
pub fn album_detail_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 10, align: center) {
                Button(id: album_back, label: tr! { "zh-Hans" => "返回音乐库", "en" => "Back to library" }, icon: "chevron.left") => app.back()
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            Stack(variant: hero) {
                Row(gap: 24, padding: 24, align: center) {
                    if app.detail_has_cover {
                        Image(source: app.detail_cover, label: app.detail_title, width: 220, height: 220, fit: cover, corner: 18)
                    } else {
                        Stack(variant: cover_hero, width: 220, height: 220) {
                            Column(width: 220, height: 220, align: center, padding_y: 60, gap: 4) {
                                Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 72)
                                Text(content: tr! { "zh-Hans" => "SULAFAT", "en" => "SULAFAT" }, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    Column(gap: 10) {
                        Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, color: accent)
                        Text(content: app.detail_title, style: large_title, font_size: 40, bold: true, lines: 2)
                        Text(content: app.detail_artist, style: headline)
                        Text(content: app.detail_meta, style: caption, emphasis: secondary)
                        Row(gap: 10, align: center, padding_y: 4) {
                            Button(id: detail_play, label: tr! { "zh-Hans" => "播放专辑", "en" => "Play album" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_album(app.detail_id)
                            Button(id: detail_play_all, label: tr! { "zh-Hans" => "播放全部", "en" => "Play all" }, icon: "music.note.list", enabled: app.has_tracks) => app.play_first()
                        }
                    }
                    Spacer
                }
            }
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "曲目", "en" => "Tracks" }, style: headline, bold: true)
                Spacer
                Text(content: app.page_label, style: caption, emphasis: secondary)
            }
            Stack(variant: panel) {
                if app.has_tracks {
                    Column(gap: 0) {
                        Row(gap: 12, padding_x: 16, padding_y: 10, align: center) {
                            Column(width: 34) {
                                Text(content: tr! { "zh-Hans" => "#", "en" => "#" }, style: caption, emphasis: secondary)
                            }
                            Column(width: 300) {
                                Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                            }
                            Column(width: 200) {
                                Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Column(width: 60) {
                                Text(content: tr! { "zh-Hans" => "时长", "en" => "Time" }, style: caption, emphasis: secondary)
                            }
                        }
                        Divider
                        ForEach(items: app.tracks, key: id) |track| {
                            track_row(app: app, track: track)
                        }
                    }
                } else {
                    Column(gap: 6, padding: 24) {
                        Text(content: tr! { "zh-Hans" => "这张专辑暂时没有可显示的曲目", "en" => "This album has no tracks to show" }, style: body, emphasis: secondary)
                    }
                }
            }
        }
    }
}

#[component]
pub fn artist_detail_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 10, align: center) {
                Button(id: artist_back, label: tr! { "zh-Hans" => "返回音乐库", "en" => "Back to library" }, icon: "chevron.left") => app.back()
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            Row(gap: 18, align: center) {
                Stack(variant: logo) {
                    Column(width: 84, height: 84, align: center, padding_y: 24) {
                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title2, color: accent, bold: true)
                    }
                }
                Column(gap: 4) {
                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, color: accent)
                    Text(content: app.artist_name, style: title, bold: true)
                    Text(content: app.artist_meta, style: body, emphasis: secondary)
                    Row(gap: 8, align: center) {
                        Button(id: artist_play_all, label: tr! { "zh-Hans" => "播放这位艺术家的歌曲", "en" => "Play this artist" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                    }
                }
                Spacer
            }
            if app.has_albums {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: headline, bold: true)
                    Spacer
                }
                Grid(min_width: 190, gap: 16) {
                    ForEach(items: app.albums, key: id) |album| {
                        album_card(app: app, album: album)
                    }
                }
            }
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, style: headline, bold: true)
                Spacer
                Text(content: app.page_label, style: caption, emphasis: secondary)
            }
            Stack(variant: panel) {
                Column(gap: 0) {
                    ForEach(items: app.tracks, key: id) |track| {
                        track_row(app: app, track: track)
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Now playing
// ---------------------------------------------------------------------------

#[component]
pub fn now_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 12, align: center) {
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "NOW PLAYING · 歌词舞台", "en" => "NOW PLAYING · LYRICS STAGE" }, style: caption, emphasis: secondary)
                    Text(content: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, style: title, bold: true)
                }
                Spacer
                Row(gap: 8, align: center) {
                    Stack(variant: swatch, width: 22, height: 22) {
                        Row(gap: 0, align: center) { Spacer }
                    }
                    Text(content: tr! { "zh-Hans" => "强调色跟随专辑封面", "en" => "Accent follows the album artwork" }, style: caption, emphasis: secondary)
                }
                Text(content: app.current_meta, style: caption, emphasis: secondary)
            }
            if app.has_current {
                Row(gap: 20, align: top) {
                    Column(gap: 12, width: 360) {
                        if app.has_cover {
                            Image(source: app.cover, label: app.current_album, width: 360, height: 360, fit: cover, corner: 22)
                        } else {
                            Stack(variant: cover_hero, width: 360, height: 360) {
                                Column(width: 360, height: 360, align: center, padding_y: 128, gap: 6) {
                                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 96)
                                    Text(content: tr! { "zh-Hans" => "SULAFAT · 本地音乐", "en" => "SULAFAT · LOCAL MUSIC" }, style: caption, emphasis: secondary)
                                }
                            }
                        }
                        Text(content: app.current_title, style: title, font_size: 36, bold: true, lines: 2)
                        Text(content: app.current_artist, style: headline)
                        Text(content: app.current_album, style: body, emphasis: secondary, lines: 1)
                        Row(gap: 8, align: center) {
                            if app.current_favorite {
                                Button(id: now_unfavorite, label: tr! { "zh-Hans" => "已喜欢 · 取消收藏", "en" => "Liked · remove" }, icon: "heart.fill", prominence: plain) => app.toggle_favorite(app.current_id)
                            } else {
                                Button(id: now_favorite, label: tr! { "zh-Hans" => "喜欢这首", "en" => "Like this song" }, icon: "heart", prominence: plain) => app.toggle_favorite(app.current_id)
                            }
                            Button(id: now_open_album, label: tr! { "zh-Hans" => "查看专辑", "en" => "Open album" }, icon: "square.grid.2x2", prominence: plain) => app.open_album(app.current_album)
                        }
                        Divider
                        Row(gap: 8, align: center) {
                            IconButton(id: now_prev, icon: "backward.fill", label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }, prominence: plain) => app.previous_track()
                            if app.playing {
                                IconButton(id: now_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 42, font_size: 18) => app.toggle_pause()
                            } else {
                                IconButton(id: now_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 42, font_size: 18) => app.toggle_pause()
                            }
                            IconButton(id: now_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain) => app.next_track()
                            IconButton(id: now_mode, icon: "repeat", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                            Text(content: app.mode_label, style: caption, emphasis: secondary)
                        }
                        Slider(id: now_seek, label: tr! { "zh-Hans" => "播放进度", "en" => "Playback position" }, label_hidden: true, current: app.progress, min: 0, max: 1000, step: 1) => app.seek(app.progress)
                        Row(gap: 8, align: center) {
                            Text(content: app.position_label, style: caption, emphasis: secondary)
                            Spacer
                            Text(content: app.duration_label, style: caption, emphasis: secondary)
                        }
                        Stack(variant: note) {
                            Column(gap: 4, padding: 12) {
                                Text(content: tr! { "zh-Hans" => "本地播放 · 播放信息", "en" => "Local playback · track info" }, style: caption, color: accent, bold: true)
                                Text(content: app.current_meta, style: body)
                                Text(content: tr! { "zh-Hans" => "音频在本机解码，播放始终由 Rust 引擎持有；没有账号、没有上传。", "en" => "Audio is decoded on this machine and playback lives in the Rust engine; no account, no upload." }, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    Stack(variant: panel, width: 600) {
                        Column(gap: 12, padding: 22) {
                            Row(gap: 8, align: center) {
                                Label(title: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, icon: "note.text", display: icon, color: accent)
                                Text(content: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, style: headline, bold: true)
                                Spacer
                                Text(content: app.lyric_source, style: caption, emphasis: secondary)
                            }
                            Divider
                            if app.has_lyrics {
                                ForEach(items: app.lyrics, key: id) |line| {
                                    if line.active {
                                        Text(content: line.text, style: headline, color: accent, bold: true)
                                    } else {
                                        Text(content: line.text, style: body, emphasis: secondary)
                                    }
                                }
                            } else {
                                Column(gap: 8, padding_y: 18) {
                                    Text(content: tr! { "zh-Hans" => "这里会显示逐行同步歌词", "en" => "Synced lyrics appear here" }, style: headline, bold: true)
                                    Text(content: app.lyric_note, style: body, emphasis: secondary)
                                    Text(content: tr! { "zh-Hans" => "测试版读取内嵌歌词与同名 .lrc 文件；在线歌词补全将在后续版本接入。", "en" => "This beta reads embedded lyrics and same-name .lrc files; online lyric matching comes later." }, style: caption, emphasis: secondary)
                                }
                            }
                        }
                    }
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 8, padding: 28, align: center) {
                        Text(content: tr! { "zh-Hans" => "还没有正在播放的歌曲", "en" => "Nothing is playing yet" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "去音乐库挑一首，或从第一首开始播放本地曲库。", "en" => "Pick a song in the library, or play the local library from the top." }, style: body, emphasis: secondary)
                        Button(id: now_play_first, label: tr! { "zh-Hans" => "从第一首播放", "en" => "Play from first" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------

#[component]
pub fn playlists_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 12, align: center) {
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "PLAYLISTS", "en" => "PLAYLISTS" }, style: caption, emphasis: secondary)
                    Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: title, bold: true)
                }
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            Stack(variant: panel) {
                Column(gap: 10, padding: 16) {
                    Text(content: tr! { "zh-Hans" => "新建歌单", "en" => "New playlist" }, style: headline, bold: true)
                    Row(gap: 8, align: center) {
                        TextInput(
                            id: new_playlist_input,
                            label: tr! { "zh-Hans" => "新歌单名称", "en" => "New playlist name" },
                            label_hidden: true,
                            value: draft.new_playlist_name,
                            prompt: tr! { "zh-Hans" => "给新歌单起个名字，例如“夜色收藏”", "en" => "Name your playlist, for example Night Favorites" },
                            submit: clear
                        ) => app.create_playlist(draft.new_playlist_name)
                        Button(id: create_playlist, label: tr! { "zh-Hans" => "创建歌单", "en" => "Create playlist" }, icon: "plus", prominence: prominent) => app.create_playlist(draft.new_playlist_name)
                    }
                }
            }
            if app.has_playlists {
                Column(gap: 8) {
                    ForEach(items: app.playlists, key: id) |playlist| {
                        Stack(variant: panel) {
                            Button(id: open_playlist, label: playlist.name, variant: trackbtn, width: fill) {
                                Row(gap: 12, padding_x: 16, padding_y: 14, align: center) {
                                    Stack(variant: logo, width: 40, height: 40) {
                                        Row(gap: 0, align: center) { Spacer }
                                    }
                                    Column(gap: 2) {
                                        Text(content: playlist.name, style: headline, bold: true, lines: 1)
                                        Text(content: playlist.description, style: caption, emphasis: secondary, lines: 1)
                                    }
                                    Spacer
                                    Text(content: playlist.count, style: caption, emphasis: secondary)
                                    Label(title: tr! { "zh-Hans" => "打开歌单", "en" => "Open playlist" }, icon: "chevron.right", display: icon)
                                }
                            } => app.open_playlist(playlist.id)
                        }
                    }
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 8, padding: 26, align: center) {
                        Text(content: tr! { "zh-Hans" => "还没有歌单", "en" => "No playlists yet" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "在上面的输入框里写个名字并点“创建歌单”。打开歌单后可以把当前播放的歌曲加进去，并调整顺序或移除。", "en" => "Type a name above and choose Create playlist. Inside a playlist you can add the current song, reorder and remove tracks." }, style: body, emphasis: secondary)
                    }
                }
            }
        }
    }
}

#[component]
pub fn playlist_detail_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 10, align: center) {
                Button(id: playlist_back, label: tr! { "zh-Hans" => "返回歌单列表", "en" => "Back to playlists" }, icon: "chevron.left") => app.back()
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            Stack(variant: hero) {
                Column(gap: 10, padding: 24) {
                    Row(gap: 12, align: center) {
                        Column(gap: 4) {
                            Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlist" }, style: caption, color: accent)
                            Text(content: app.playlist_name, style: title, bold: true)
                            Text(content: app.playlist_description, style: body, emphasis: secondary)
                            Text(content: app.playlist_count, style: caption, emphasis: secondary)
                        }
                        Spacer
                        Row(gap: 8, align: center) {
                            Button(id: playlist_play, label: tr! { "zh-Hans" => "播放歌单", "en" => "Play playlist" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_playlist(app.playlist_id)
                            Button(id: playlist_add_current, label: tr! { "zh-Hans" => "添加当前播放", "en" => "Add current song" }, icon: "plus", enabled: app.has_current) => app.add_current_to_playlist(app.playlist_id)
                            Button(id: playlist_delete, label: tr! { "zh-Hans" => "删除歌单", "en" => "Delete playlist" }, icon: "trash", role: destructive) => app.delete_playlist(app.playlist_id)
                        }
                    }
                    Row(gap: 8, align: center) {
                        TextInput(
                            id: playlist_rename_input,
                            label: tr! { "zh-Hans" => "新歌单名称", "en" => "New playlist name" },
                            label_hidden: true,
                            value: draft.rename_playlist,
                            prompt: tr! { "zh-Hans" => "输入新的歌单名称", "en" => "Enter a new playlist name" },
                            submit: clear
                        ) => app.rename_playlist(app.playlist_id, draft.rename_playlist)
                        Button(id: playlist_rename, label: tr! { "zh-Hans" => "重命名", "en" => "Rename" }, icon: "square.and.pencil") => app.rename_playlist(app.playlist_id, draft.rename_playlist)
                    }
                    Text(content: app.feedback, style: caption, emphasis: secondary)
                }
            }
            if app.has_tracks {
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.tracks, key: id) |track| {
                            playlist_track_row(app: app, track: track)
                        }
                    }
                }
                Row(gap: 10, align: center) {
                    Button(id: playlist_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                    Text(content: app.page_label, style: caption, emphasis: secondary)
                    Button(id: playlist_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 6, padding: 24) {
                        Text(content: tr! { "zh-Hans" => "歌单里还没有歌曲", "en" => "This playlist is empty" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "先播放一首歌，然后回到这里点“添加当前播放”。", "en" => "Play a song first, then come back and choose Add current song." }, style: body, emphasis: secondary)
                    }
                }
            }
        }
    }
}

#[component]
pub fn playlist_track_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Row(gap: 4, align: center) {
            Button(id: playlist_play_row, label: track.title, variant: trackbtn, width: fill) {
                Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                    Column(width: 34) {
                        Text(content: track.index, style: caption, emphasis: secondary)
                    }
                    Column(width: 380) {
                        Text(content: track.title, style: body, bold: true, lines: 1)
                    }
                    Column(width: 220) {
                        Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                    }
                    Spacer
                    Text(content: track.duration, style: caption, emphasis: secondary)
                }
            } => app.play_track(track.id)
            IconButton(id: playlist_up, icon: "chevron.up", label: tr! { "zh-Hans" => "在歌单中上移", "en" => "Move up in playlist" }, prominence: plain) => app.move_playlist_track(app.playlist_id, track.id, -1)
            IconButton(id: playlist_down, icon: "chevron.down", label: tr! { "zh-Hans" => "在歌单中下移", "en" => "Move down in playlist" }, prominence: plain) => app.move_playlist_track(app.playlist_id, track.id, 1)
            IconButton(id: playlist_remove_track, icon: "minus", label: tr! { "zh-Hans" => "从歌单移除", "en" => "Remove from playlist" }, prominence: plain) => app.remove_from_playlist(app.playlist_id, track.id)
        }
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[component]
pub fn settings_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 12, align: center) {
                if app.settings_section != SettingsSection::Overview {
                    Button(id: settings_back, label: tr! { "zh-Hans" => "返回设置", "en" => "Back to settings" }, icon: "chevron.left") => app.set_settings_section(SettingsSection::Overview)
                }
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "SETTINGS", "en" => "SETTINGS" }, style: caption, emphasis: secondary)
                    Text(content: tr! { "zh-Hans" => "设置", "en" => "Settings" }, style: title, bold: true)
                }
                Spacer
                Text(content: tr! { "zh-Hans" => "本地测试版 · {version}", "en" => "Local beta · {version}"; version: window.app_version }, style: caption, emphasis: secondary)
            }
            if app.settings_section == SettingsSection::Overview {
                Text(content: tr! { "zh-Hans" => "外观、音频、插件与存储", "en" => "Appearance, audio, plugins and storage" }, style: body, emphasis: secondary)
                Grid(min_width: 300, gap: 12) {
                    Button(id: settings_appearance_btn, label: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, variant: settingscard, width: fill) {
                        Row(gap: 12, padding: 16, align: center) {
                            Label(title: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, icon: "paintpalette", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "动态专辑强调色 · Sulafat 深色主题", "en" => "Dynamic album accent · Sulafat dark theme" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入外观设置", "en" => "Open appearance" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Appearance)
                    Button(id: settings_audio_btn, label: tr! { "zh-Hans" => "音频", "en" => "Audio" }, variant: settingscard, width: fill) {
                        Row(gap: 12, padding: 16, align: center) {
                            Label(title: tr! { "zh-Hans" => "音频", "en" => "Audio" }, icon: "waveform", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "音频", "en" => "Audio" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "音量 · 播放模式 · 输出", "en" => "Volume · play mode · output" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入音频设置", "en" => "Open audio" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Audio)
                    Button(id: settings_plugins_btn, label: tr! { "zh-Hans" => "插件", "en" => "Plugins" }, variant: settingscard, width: fill) {
                        Row(gap: 12, padding: 16, align: center) {
                            Label(title: tr! { "zh-Hans" => "插件", "en" => "Plugins" }, icon: "puzzlepiece.extension", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "插件", "en" => "Plugins" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "Lua 开关 · 插件目录 · 本地插件清单", "en" => "Lua switch · plugin folder · local plugin list" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入插件设置", "en" => "Open plugins" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Plugins)
                    Button(id: settings_storage_btn, label: tr! { "zh-Hans" => "存储", "en" => "Storage" }, variant: settingscard, width: fill) {
                        Row(gap: 12, padding: 16, align: center) {
                            Label(title: tr! { "zh-Hans" => "存储", "en" => "Storage" }, icon: "folder", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "存储", "en" => "Storage" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "音乐文件夹 · 扫描 · 封面缓存", "en" => "Music folder · scanning · cover cache" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入存储设置", "en" => "Open storage" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Storage)
                    Button(id: settings_about_btn, label: tr! { "zh-Hans" => "关于", "en" => "About" }, variant: settingscard, width: fill) {
                        Row(gap: 12, padding: 16, align: center) {
                            Label(title: tr! { "zh-Hans" => "关于", "en" => "About" }, icon: "info.circle", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "关于 Sulafat", "en" => "About Sulafat" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "版本 · 原生测试版边界", "en" => "Version · native beta scope" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "查看关于", "en" => "Open about" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::About)
                }
            }
            if app.settings_section == SettingsSection::Appearance {
                Stack(variant: panel) {
                    Column(gap: 12, padding: 20) {
                        Text(content: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, style: headline, bold: true)
                        Row(gap: 10, align: center) {
                            Text(content: tr! { "zh-Hans" => "当前强调色", "en" => "Current accent" }, style: body)
                            Stack(variant: swatch, width: 54, height: 24) {
                                Row(gap: 0, align: center) { Spacer }
                            }
                            Text(content: app.current_album, style: caption, emphasis: secondary)
                        }
                        Text(content: tr! { "zh-Hans" => "Sulafat 使用深墨底与玫红基础强调色。开始播放带内嵌封面的歌曲后，窗口强调色会从当前专辑封面提取主色并自动调整对比度；没有封面时回退到品牌玫红。", "en" => "Sulafat pairs an ink shell with a rose brand accent. While a track with embedded artwork plays, the window accent is derived from the album cover and contrast-checked; without artwork it falls back to the brand rose." }, style: body, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "主题固定为深色；使用系统字体（中文界面字体由系统决定）。", "en" => "The theme is dark only; system fonts are used for both interface languages." }, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.settings_section == SettingsSection::Audio {
                Stack(variant: panel) {
                    Column(gap: 10, padding: 20) {
                        Text(content: tr! { "zh-Hans" => "音频", "en" => "Audio" }, style: headline, bold: true)
                        Row(gap: 12, align: center) {
                            Label(title: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", display: icon)
                            Text(content: tr! { "zh-Hans" => "音量", "en" => "Volume" }, style: body)
                            Column(width: 280) {
                                Slider(id: settings_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                            }
                            Spacer
                            Text(content: app.mode_label, style: caption, emphasis: secondary)
                            Button(id: settings_cycle_mode, label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, icon: "repeat") => app.cycle_mode()
                        }
                        Text(content: tr! { "zh-Hans" => "列表循环、单曲循环、随机播放与顺序播放可在播放栏或这里切换；音量会自动保存。", "en" => "Repeat all, repeat one, shuffle and sequence are available here and in the player bar; volume is saved automatically." }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "音频由 Rust 引擎在本机解码并输出；本测试版没有均衡器或输出设备选择。", "en" => "The Rust engine decodes and plays audio locally; this beta has no equalizer or output-device picker." }, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.settings_section == SettingsSection::Plugins {
                Stack(variant: panel) {
                    Column(gap: 10, padding: 20) {
                        Row(gap: 10, align: center) {
                            Label(title: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, icon: "puzzlepiece.extension", display: icon, color: accent)
                            Text(content: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, style: headline, bold: true)
                            Spacer
                            Switch(id: lua_toggle, label: tr! { "zh-Hans" => "启用 Lua 插件", "en" => "Enable Lua plugins" }, checked: app.lua_enabled) => app.set_lua(app.lua_enabled)
                        }
                        Text(content: tr! { "zh-Hans" => "测试版只加载本地 Luau 插件并展示清单（名称、版本、权限与 describe 结果）；不提供在线搜索、歌词或音频。关闭后应用只使用本地曲库。", "en" => "This beta only loads local Luau plugins and lists them (name, version, permissions and describe result); it does not provide online search, lyrics or audio. When off the app uses only the local library." }, style: caption, emphasis: secondary)
                        Row(gap: 8, align: center) {
                            Text(content: tr! { "zh-Hans" => "插件目录", "en" => "Plugin folder" }, style: body, emphasis: secondary)
                            Text(content: app.plugin_dir, style: caption, emphasis: secondary, lines: 1)
                            Spacer
                            Button(id: reload_plugins, label: tr! { "zh-Hans" => "重新加载插件", "en" => "Reload plugins" }, icon: "arrow.clockwise", enabled: app.lua_enabled) => app.reload_plugins()
                        }
                        Text(content: app.lua_status, style: caption, emphasis: secondary)
                        if app.has_plugins {
                            ForEach(items: app.plugins, key: id) |plugin| {
                                Stack(variant: note) {
                                    Column(gap: 4, padding: 12) {
                                        Row(gap: 8, align: center) {
                                            Text(content: plugin.name, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "v{version}", "en" => "v{version}"; version: plugin.version }, style: caption, emphasis: secondary)
                                            Spacer
                                            if plugin.ok {
                                                Text(content: plugin.status, style: caption, color: accent)
                                            } else {
                                                Text(content: plugin.status, style: caption, color: status.error)
                                            }
                                        }
                                        Row(gap: 8, align: center) {
                                            Text(content: plugin.id, style: code)
                                            Spacer
                                            Text(content: plugin.permissions, style: caption, emphasis: secondary)
                                        }
                                        if plugin.description != "" {
                                            Text(content: plugin.description, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                            }
                        }
                        Text(content: tr! { "zh-Hans" => "示例插件位于发行包的 examples/plugins/sulafat-example；把整个文件夹复制到插件目录后重新加载即可看到清单。", "en" => "An example plugin lives in examples/plugins/sulafat-example in the release; copy the whole folder into the plugin folder and reload to see it listed." }, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.settings_section == SettingsSection::Storage {
                Stack(variant: panel) {
                    Column(gap: 10, padding: 20) {
                        Text(content: tr! { "zh-Hans" => "存储与曲库", "en" => "Storage and library" }, style: headline, bold: true)
                        Row(gap: 8, align: center) {
                            Text(content: tr! { "zh-Hans" => "当前文件夹", "en" => "Current folder" }, style: body, emphasis: secondary)
                            Spacer
                            Text(content: app.folder, style: caption, emphasis: secondary, lines: 1)
                        }
                        Row(gap: 8, align: center) {
                            TextInput(
                                id: folder_input,
                                label: tr! { "zh-Hans" => "音乐文件夹", "en" => "Music folder" },
                                label_hidden: true,
                                value: draft.folder,
                                prompt: tr! { "zh-Hans" => "输入新的音乐文件夹；留空使用默认 Music 文件夹", "en" => "Enter a music folder; blank uses the default Music folder" },
                                submit: clear
                            ) => app.scan(draft.folder)
                            Button(id: scan_folder, label: tr! { "zh-Hans" => "扫描这个文件夹", "en" => "Scan this folder" }, icon: "folder", prominence: prominent, enabled: !app.scanning) => app.scan(draft.folder)
                            Button(id: rescan_folder, label: tr! { "zh-Hans" => "重新扫描当前曲库", "en" => "Rescan current library" }, icon: "arrow.clockwise", enabled: !app.scanning) => app.rescan()
                        }
                        Text(content: app.feedback, style: caption, emphasis: secondary)
                        Row(gap: 8, align: center) {
                            Button(id: settings_go_library, label: tr! { "zh-Hans" => "查看曲库", "en" => "Open library" }, icon: "music.note.list") => app.go(Page::Library)
                            Text(content: app.library_count, style: caption, emphasis: secondary)
                        }
                        Text(content: tr! { "zh-Hans" => "设置、收藏、歌单、播放历史与封面缓存保存在 %LOCALAPPDATA%\\Lilt（可用 LILT_DATA_DIR 重定向）。封面目前以原图缓存，不压缩。", "en" => "Settings, favorites, playlists, play history and cover cache live in %LOCALAPPDATA%\\Lilt (override with LILT_DATA_DIR). Covers are cached as original images without compression." }, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.settings_section == SettingsSection::About {
                Stack(variant: panel) {
                    Column(gap: 8, padding: 20) {
                        Text(content: tr! { "zh-Hans" => "关于 Sulafat / 天琴", "en" => "About Sulafat" }, style: headline, bold: true)
                        Row(gap: 8, align: center) {
                            Text(content: tr! { "zh-Hans" => "版本 {version}", "en" => "Version {version}"; version: window.app_version }, style: body)
                            Spacer
                            Text(content: tr! { "zh-Hans" => "Windows x64 · 原生测试版", "en" => "Windows x64 · native beta" }, style: caption, color: accent)
                        }
                        Text(content: tr! { "zh-Hans" => "Sulafat（天琴）是本地优先的音乐播放器：Rust 引擎负责曲库、音频与歌词，Bern 生成原生界面。没有 Node.js、Chromium 或 WebView。", "en" => "Sulafat is a local-first music player: a Rust engine owns the library, audio and lyrics while Bern generates the native interface. No Node.js, Chromium or WebView." }, style: body, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "测试版边界：固定深色主题；在线音源、在线歌词补全与手动封面匹配尚未接入；Lua 仅支持加载并展示本地插件。", "en" => "Beta limits: dark theme only; online sources, online lyric matching and manual artwork matching are not included; Lua only loads and lists local plugins." }, style: caption, emphasis: secondary)
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Persistent player bar and queue drawer
// ---------------------------------------------------------------------------

#[component]
pub fn player_bar(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: bar) {
            Column(gap: 6, padding_x: 22, padding_y: 12) {
                Row(gap: 14, align: center) {
                    Column(width: 200) {
                        if app.has_current {
                            Row(gap: 10, align: center) {
                                if app.has_cover {
                                    Image(source: app.cover, label: app.current_album, width: 46, height: 46, fit: cover, corner: 9)
                                } else {
                                    Stack(variant: thumb_ph, width: 46, height: 46) {
                                        Column(width: 46, height: 46, align: center, padding_y: 10) {
                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: body, color: accent, bold: true)
                                        }
                                    }
                                }
                                Column(gap: 2) {
                                    Text(content: app.current_title, style: body, bold: true, lines: 1)
                                    Text(content: app.current_artist, style: caption, emphasis: secondary, lines: 1)
                                }
                            }
                        } else {
                            Row(gap: 10, align: center) {
                                Stack(variant: thumb_ph, width: 46, height: 46) {
                                    Column(width: 46, height: 46, align: center, padding_y: 10) {
                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: body, color: accent, bold: true)
                                    }
                                }
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "尚未播放", "en" => "Nothing playing" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "从曲库选一首开始", "en" => "Pick a song from the library" }, style: caption, emphasis: secondary)
                                }
                            }
                        }
                    }
                    Spacer
                    Column(width: 360, gap: 4) {
                        Row(gap: 6, align: center) {
                            Spacer
                            IconButton(id: bar_prev, icon: "backward.fill", label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }, prominence: plain) => app.previous_track()
                            if app.playing {
                                IconButton(id: bar_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 40, font_size: 17) => app.toggle_pause()
                            } else {
                                IconButton(id: bar_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 40, font_size: 17) => app.toggle_pause()
                            }
                            IconButton(id: bar_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain) => app.next_track()
                            IconButton(id: bar_mode, icon: "repeat", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                            Text(content: app.mode_label, style: caption, emphasis: secondary)
                            Spacer
                        }
                        Row(gap: 10, align: center) {
                            Text(content: app.position_label, style: caption, emphasis: secondary)
                            Slider(id: bar_seek, label: tr! { "zh-Hans" => "播放进度", "en" => "Playback position" }, label_hidden: true, current: app.progress, min: 0, max: 1000, step: 1) => app.seek(app.progress)
                            Text(content: app.duration_label, style: caption, emphasis: secondary)
                        }
                    }
                    Spacer
                    Row(gap: 8, align: center) {
                        Label(title: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", display: icon)
                        Column(width: 70) {
                            Slider(id: bar_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                        }
                        IconButton(id: queue_toggle, icon: "list.bullet", label: tr! { "zh-Hans" => "展开或收起播放队列", "en" => "Toggle the playback queue" }, prominence: plain) => draft.queue_open.toggle()
                    }
                }
            }
        }
    }
}

#[component]
pub fn queue_panel(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: side, align: top_leading) {
            Column(gap: 10, padding: 14, width: 300) {
                Row(gap: 8, align: center) {
                    Column(gap: 1) {
                        Text(content: tr! { "zh-Hans" => "QUEUE", "en" => "QUEUE" }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "播放队列", "en" => "Play queue" }, style: headline, bold: true)
                    }
                    Spacer
                    Text(content: app.queue_count, style: caption, emphasis: secondary)
                    IconButton(id: queue_close, icon: "chevron.right", label: tr! { "zh-Hans" => "收起播放队列", "en" => "Collapse the queue" }, prominence: plain) => draft.queue_open.set(false)
                }
                Row(gap: 6, align: center) {
                    Text(content: tr! { "zh-Hans" => "排序", "en" => "Sort by" }, style: caption, emphasis: secondary)
                    Button(id: queue_sort_title, label: tr! { "zh-Hans" => "歌曲名", "en" => "Title" }) => app.sort_queue(SortKey::Title)
                    Button(id: queue_sort_artist, label: tr! { "zh-Hans" => "歌手名", "en" => "Artist" }) => app.sort_queue(SortKey::Artist)
                }
                Divider
                if app.has_queue {
                    ScrollView(axis: vertical) {
                        Column(gap: 4) {
                            ForEach(items: app.queue_rows, key: id) |row| {
                                Row(gap: 2, align: center) {
                                    Button(id: queue_play_row, label: row.title, variant: trackbtn, width: fill) {
                                        Row(gap: 8, padding_x: 8, padding_y: 7, align: center) {
                                            Column(width: 26) {
                                                Text(content: row.index_label, style: caption, emphasis: secondary)
                                            }
                                            Column(gap: 1) {
                                                if row.active {
                                                    Text(content: row.title, style: body, bold: true, color: accent, lines: 1)
                                                } else {
                                                    Text(content: row.title, style: body, bold: true, lines: 1)
                                                }
                                                Text(content: row.artist, style: caption, emphasis: secondary, lines: 1)
                                            }
                                        }
                                    } => app.play_queue_at(row.position)
                                    IconButton(id: queue_up, icon: "chevron.up", label: tr! { "zh-Hans" => "在队列中上移", "en" => "Move up in queue" }, prominence: plain) => app.move_queue_at(row.position, -1)
                                    IconButton(id: queue_down, icon: "chevron.down", label: tr! { "zh-Hans" => "在队列中下移", "en" => "Move down in queue" }, prominence: plain) => app.move_queue_at(row.position, 1)
                                    IconButton(id: queue_remove, icon: "minus", label: tr! { "zh-Hans" => "从队列移除", "en" => "Remove from queue" }, prominence: plain) => app.remove_queue_at(row.position)
                                }
                            }
                        }
                    }
                } else {
                    Column(gap: 6, padding_y: 18) {
                        Text(content: tr! { "zh-Hans" => "播放队列是空的", "en" => "The queue is empty" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "从曲库点一首歌，当前列表会加入这里，之后可以排序、上移、下移或移除。", "en" => "Start a song from the library; the list is added here and can be sorted, moved or removed." }, style: caption, emphasis: secondary)
                    }
                }
            }
        }
    }
}
