//! The typed contract between the native Bern interface and Lilt's engine.

#[bern::protocol(namespace = "lilt", version = 1)]
pub mod lilt {
    use bern::prelude::*;

    /// The pages of the Sulafat shell.
    #[value]
    pub enum Page {
        #[label(tr! { "zh-Hans" => "首页", "en" => "Home" })]
        Home,
        #[label(tr! { "zh-Hans" => "搜索", "en" => "Search" })]
        Search,
        #[label(tr! { "zh-Hans" => "曲库", "en" => "Library" })]
        Library,
        #[label(tr! { "zh-Hans" => "专辑", "en" => "Album" })]
        Album,
        #[label(tr! { "zh-Hans" => "艺术家", "en" => "Artist" })]
        Artist,
        #[label(tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" })]
        NowPlaying,
        #[label(tr! { "zh-Hans" => "歌单", "en" => "Playlists" })]
        Playlists,
        #[label(tr! { "zh-Hans" => "歌单详情", "en" => "Playlist" })]
        PlaylistDetail,
        #[label(tr! { "zh-Hans" => "设置", "en" => "Settings" })]
        Settings,
    }

    /// Tabs of the music library.
    #[value]
    pub enum LibraryTab {
        #[label(tr! { "zh-Hans" => "本地音乐", "en" => "Local music" })]
        Tracks,
        #[label(tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" })]
        Favorites,
        #[label(tr! { "zh-Hans" => "专辑", "en" => "Albums" })]
        Albums,
        #[label(tr! { "zh-Hans" => "艺术家", "en" => "Artists" })]
        Artists,
    }

    /// Categories of search results.
    #[value]
    pub enum SearchTab {
        #[label(tr! { "zh-Hans" => "全部", "en" => "All" })]
        All,
        #[label(tr! { "zh-Hans" => "歌曲", "en" => "Songs" })]
        Songs,
        #[label(tr! { "zh-Hans" => "专辑", "en" => "Albums" })]
        Albums,
        #[label(tr! { "zh-Hans" => "艺术家", "en" => "Artists" })]
        Artists,
        #[label(tr! { "zh-Hans" => "来源", "en" => "Sources" })]
        Sources,
        #[label(tr! { "zh-Hans" => "在线", "en" => "Online" })]
        Online,
    }

    /// Sorting of the local library, favorites and the queue.
    #[value]
    pub enum SortKey {
        #[label(tr! { "zh-Hans" => "加入时间", "en" => "Date added" })]
        Added,
        #[label(tr! { "zh-Hans" => "歌曲名", "en" => "Title" })]
        Title,
        #[label(tr! { "zh-Hans" => "歌手名", "en" => "Artist" })]
        Artist,
        #[label(tr! { "zh-Hans" => "收藏时间", "en" => "Date favorited" })]
        FavoriteTime,
    }

    /// Current playback order, rendered with a matching icon in the shell.
    #[value]
    pub enum PlaybackMode {
        #[label(tr! { "zh-Hans" => "顺序播放", "en" => "Play in order" })]
        Sequence,
        #[label(tr! { "zh-Hans" => "列表循环", "en" => "Repeat all" })]
        RepeatAll,
        #[label(tr! { "zh-Hans" => "单曲循环", "en" => "Repeat one" })]
        RepeatOne,
        #[label(tr! { "zh-Hans" => "随机播放", "en" => "Shuffle" })]
        Shuffle,
    }

    /// Sections of Settings.
    #[value]
    pub enum SettingsSection {
        #[label(tr! { "zh-Hans" => "设置", "en" => "Settings" })]
        Overview,
        #[label(tr! { "zh-Hans" => "外观", "en" => "Appearance" })]
        Appearance,
        #[label(tr! { "zh-Hans" => "音频", "en" => "Audio" })]
        Audio,
        #[label(tr! { "zh-Hans" => "网络", "en" => "Network" })]
        Network,
        #[label(tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" })]
        Plugins,
        #[label(tr! { "zh-Hans" => "账户", "en" => "Account" })]
        Account,
        #[label(tr! { "zh-Hans" => "存储", "en" => "Storage" })]
        Storage,
        #[label(tr! { "zh-Hans" => "更新", "en" => "Updates" })]
        Updates,
        #[label(tr! { "zh-Hans" => "关于", "en" => "About" })]
        About,
    }

    /// Views inside the Lua developer console.
    #[value]
    pub enum ConsoleTab {
        #[label(tr! { "zh-Hans" => "控制台", "en" => "Console" })]
        Output,
        #[label(tr! { "zh-Hans" => "插件日志", "en" => "Plugin logs" })]
        Logs,
    }

    /// Appearance preference: follow the system, or keep one mode explicitly.
    #[value]
    pub enum Appearance {
        #[label(tr! { "zh-Hans" => "跟随系统", "en" => "Follow system" })]
        System,
        #[label(tr! { "zh-Hans" => "浅色", "en" => "Light" })]
        Light,
        #[label(tr! { "zh-Hans" => "深色", "en" => "Dark" })]
        Dark,
    }

    /// Preferred quality tier for online playback. Each source clamps the
    /// request by its own account tier and falls back when unsupported.
    #[value]
    pub enum OnlineQuality {
        #[label(tr! { "zh-Hans" => "标准", "en" => "Standard" })]
        Standard,
        #[label(tr! { "zh-Hans" => "较高", "en" => "Higher" })]
        Higher,
        #[label(tr! { "zh-Hans" => "极高", "en" => "Ex high" })]
        Exhigh,
        #[label(tr! { "zh-Hans" => "无损", "en" => "Lossless" })]
        Lossless,
        #[label(tr! { "zh-Hans" => "Hi-Res", "en" => "Hi-Res" })]
        Hires,
    }

    /// Storage quota for the online stream cache (and temporary download
    /// staging). Larger values keep more played tracks for instant replay.
    #[value]
    pub enum CacheLimit {
        #[label(tr! { "zh-Hans" => "256 MB", "en" => "256 MB" })]
        Mb256,
        #[label(tr! { "zh-Hans" => "512 MB", "en" => "512 MB" })]
        Mb512,
        #[label(tr! { "zh-Hans" => "1 GB", "en" => "1 GB" })]
        Gb1,
        #[label(tr! { "zh-Hans" => "2 GB", "en" => "2 GB" })]
        Gb2,
        #[label(tr! { "zh-Hans" => "4 GB", "en" => "4 GB" })]
        Gb4,
    }

    /// Disk quota for generated cover thumbnails (384/768 px). The memory
    /// cache and eviction watermarks stay internal.
    #[value]
    pub enum ThumbCacheLimit {
        #[label(tr! { "zh-Hans" => "32 MB", "en" => "32 MB" })]
        Mb32,
        #[label(tr! { "zh-Hans" => "64 MB", "en" => "64 MB" })]
        Mb64,
        #[label(tr! { "zh-Hans" => "128 MB", "en" => "128 MB" })]
        Mb128,
        #[label(tr! { "zh-Hans" => "256 MB", "en" => "256 MB" })]
        Mb256,
    }

    /// One row of the local library.
    #[value]
    pub struct TrackRow {
        pub id: String,
        #[content]
        pub index: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub album: String,
        #[content]
        pub duration: String,
        pub favorite: bool,
        /// Summary origin of this row: "local", "online" or "both".
        pub source: String,
        /// Short localized label for the source badge.
        #[content]
        pub source_label: String,
        /// Human readable specific origins shown in the source details panel.
        #[content]
        pub source_detail: String,
    }

    /// One online result returned by the backend's Lua gateway. Playback URLs
    /// and stream headers are deliberately absent from this snapshot.
    #[value]
    pub struct OnlineTrackRow {
        pub id: String,
        #[content]
        pub index: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub album: String,
        #[content]
        pub duration: String,
        #[content]
        pub source: String,
        /// Non-empty when several results in the same list share a normalized
        /// title and artist (other sources or other versions), for example
        /// `同曲 · 3 个版本`. The rows themselves are never removed.
        #[content]
        pub group_label: String,
    }

    /// One album card.
    #[value]
    pub struct AlbumCard {
        pub id: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub count: String,
        pub cover: MediaSource,
        pub has_cover: bool,
        /// True for an album resolved through an online Lua gateway.
        pub online: bool,
        /// Gateway display name for online albums; empty for local albums.
        #[content]
        pub source: String,
    }

    /// One album in the deterministic daily recommendation section.
    #[value]
    pub struct RecommendedAlbumRow {
        pub id: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub count: String,
        /// Category key: recent, rediscover, favorite or explore.
        #[content]
        pub category: String,
        /// Human-readable reason shown on the card and hero.
        #[content]
        pub reason: String,
        pub cover: MediaSource,
        pub has_cover: bool,
    }

    /// One artist card.
    #[value]
    pub struct ArtistRow {
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub count: String,
        #[content]
        pub album_count: String,
        pub cover: MediaSource,
        pub has_cover: bool,
    }

    /// One display segment of an artist credit: either a clickable artist name
    /// or the separator shown between names.
    #[value]
    pub struct ArtistCreditPart {
        pub id: String,
        #[content]
        pub text: String,
        #[content]
        pub artist: String,
        pub clickable: bool,
    }

    /// One member of a content-duplicate group in Settings > Storage.
    #[value]
    pub struct DuplicateRow {
        pub id: String,
        #[content]
        pub index: String,
        #[content]
        pub title: String,
        #[content]
        pub detail: String,
        /// True for the file that stays in the library.
        pub keep: bool,
    }

    /// One source row in Search → Sources.
    #[value]
    pub struct SourceRow {
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub detail: String,
        pub active: bool,
    }

    /// One user playlist.
    #[value]
    pub struct PlaylistRow {
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub description: String,
        #[content]
        pub count: String,
    }

    /// One playlist returned by an enabled Lua gateway.
    #[value]
    pub struct RemotePlaylistRow {
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub description: String,
        #[content]
        pub count: String,
        /// Human name of the Lua gateway that returned this playlist.
        #[content]
        pub source: String,
    }

    /// One Lua gateway group of remote playlists. The gateway name and
    /// capabilities come from the plugin itself; the host never hard-codes a
    /// platform name.
    #[value]
    pub struct RemotePlaylistSourceRow {
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub detail: String,
        #[content]
        pub status: String,
        #[content]
        pub empty_note: String,
        pub has_playlists: bool,
        /// Whether this source's playlist list is collapsed on the Playlists page.
        pub collapsed: bool,
        pub playlists: Vec<RemotePlaylistRow>,
    }

    /// One entry of the playback queue.
    #[value]
    pub struct QueueRow {
        pub id: String,
        #[content]
        pub index_label: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub duration: String,
        pub position: i64,
        pub active: bool,
    }

    /// One lyric line, with the time and position the engine keeps for
    /// highlighting and click-to-seek.
    #[value]
    pub struct LyricLine {
        pub id: String,
        #[content]
        pub text: String,
        #[content]
        pub translation: String,
        /// Per-line romanization supplied by the online source, when any.
        #[content]
        pub romanization: String,
        pub active: bool,
        /// Distance from the active line: 0 current, -1 previous, 1 next,
        /// and >= 2 / <= -2 for all other lines. Drives the three-tier
        /// visual weight and opacity of lyrics.
        pub distance: i64,
        /// Position of this line in thousandths of the track duration.
        pub progress: i64,
        /// Karaoke character progress: >= 0 enables the lit overlay,
        /// below zero shows the whole line normally.
        pub lit: f64,
        /// Bern Text lit_path route: alternating seconds and character counts.
        #[content]
        pub lit_path: String,
        /// Playback second captured at `lit_since`.
        pub lit_clock: f64,
        /// Unix seconds when `lit_clock` was captured; zero holds still.
        pub lit_since: f64,
    }

    /// One locally installed Luau plugin, listed in Settings.
    #[value]
    pub struct PluginRow {
        #[content]
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub version: String,
        #[content]
        pub status: String,
        #[content]
        pub permissions: String,
        #[content]
        pub description: String,
        pub ok: bool,
        /// Per-plugin preference; disabled plugins stay listed but are not loaded.
        pub enabled: bool,
        /// Whether the manifest declares a network allow-list.
        pub network: bool,
        /// Whether network access is currently granted (always true without network permissions).
        pub network_allowed: bool,
    }

    /// One plugin offered by the official Lua plugin store.
    #[value]
    pub struct StorePluginRow {
        #[content]
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub version: String,
        #[content]
        pub description: String,
        #[content]
        pub permissions: String,
        /// "未安装" / "已安装" / "已安装 vX，可更新到 vY".
        #[content]
        pub status: String,
        pub installed: bool,
    }

    /// One installed Lua plugin with its version-check result against the
    /// official plugin repository.
    #[value]
    pub struct PluginUpdateRow {
        #[content]
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub installed_version: String,
        #[content]
        pub latest_version: String,
        /// "已是最新版本" / "可更新到 vX" / "官方仓库未收录" and similar.
        #[content]
        pub status: String,
        pub updatable: bool,
    }

    /// One enabled online plugin that supports account sign-in.
    #[value]
    pub struct AccountGatewayRow {
        #[content]
        pub id: String,
        #[content]
        pub name: String,
        #[content]
        pub provider: String,
        pub qr_supported: bool,
        pub cookie_supported: bool,
        /// True for the gateway currently used for sign-in and account sync.
        pub selected: bool,
    }

    /// A complete, immutable view of backend state at one revision.
    ///
    /// The native GUI renders this snapshot. Commands go to the backend, and
    /// the runtime publishes a newer snapshot after a wake-up or command.
    #[state]
    pub struct Snapshot {
        #[keyed(id)]
        pub tracks: Vec<TrackRow>,
        #[keyed(id)]
        pub albums: Vec<AlbumCard>,
        #[keyed(id)]
        pub artists: Vec<ArtistRow>,
        #[keyed(id)]
        pub recent: Vec<TrackRow>,
        #[keyed(id)]
        pub recommend_recent: Vec<RecommendedAlbumRow>,
        #[keyed(id)]
        pub recommend_rediscover: Vec<RecommendedAlbumRow>,
        #[keyed(id)]
        pub recommend_favorite: Vec<RecommendedAlbumRow>,
        #[keyed(id)]
        pub recommend_explore: Vec<RecommendedAlbumRow>,
        #[keyed(id)]
        pub playlists: Vec<PlaylistRow>,
        /// Remote playlists grouped by the Lua gateway that produced them.
        #[keyed(id)]
        pub remote_playlist_sources: Vec<RemotePlaylistSourceRow>,
        pub has_remote_playlist_sources: bool,
        pub remote_playlists_syncing: bool,
        /// Short summary of the most recent remote playlist sync.
        #[content]
        pub remote_playlists_status: String,
        #[keyed(id)]
        pub queue_rows: Vec<QueueRow>,
        #[keyed(id)]
        pub sources: Vec<SourceRow>,
        #[keyed(id)]
        pub lyrics: Vec<LyricLine>,
        /// Two-line preview (current line, next line) for the now-playing cover
        /// view on phones. Empty when the track has no lyrics.
        #[keyed(id)]
        pub lyric_preview: Vec<LyricLine>,
        #[keyed(id)]
        pub plugins: Vec<PluginRow>,
        #[keyed(id)]
        pub plugin_store: Vec<StorePluginRow>,
        #[keyed(id)]
        pub online_tracks: Vec<OnlineTrackRow>,
        /// Enabled online gateways that can be chosen for account sign-in.
        #[keyed(id)]
        pub account_gateways: Vec<AccountGatewayRow>,
        /// True when more than one login-capable gateway is enabled.
        pub show_account_gateway_picker: bool,
        #[content]
        pub status: String,
        #[content]
        pub feedback: String,
        #[content]
        pub folder: String,
        /// Short display label for `folder` (SAF tree URIs are decoded).
        #[content]
        pub folder_label: String,
        #[content]
        pub query: String,
        pub scanning: bool,
        pub page: Page,
        /// Whether `back()` has somewhere to return to (a previous page, or a
        /// settings sub-page going back to the settings overview).
        pub can_go_back: bool,
        pub library_tab: LibraryTab,
        pub search_tab: SearchTab,
        pub sort_key: SortKey,
        pub settings_section: SettingsSection,
        pub has_tracks: bool,
        pub has_albums: bool,
        pub has_artists: bool,
        pub has_recent: bool,
        pub has_recommendations: bool,
        pub has_rec_recent: bool,
        pub has_rec_rediscover: bool,
        pub has_rec_favorite: bool,
        pub has_rec_explore: bool,
        #[content]
        pub recommend_date: String,
        pub has_playlists: bool,
        pub has_queue: bool,
        pub has_current: bool,
        pub has_cover: bool,
        pub has_cover_full: bool,
        pub has_hero_cover: bool,
        pub has_lyrics: bool,
        pub has_lyrics_translation: bool,
        pub has_lyrics_romanization: bool,
        pub has_plugins: bool,
        pub has_plugin_store: bool,
        pub has_online_tracks: bool,
        pub current_favorite: bool,
        /// The album at the head of the home page.
        pub hero_album: String,
        #[content]
        pub hero_title: String,
        #[content]
        pub hero_artist: String,
        #[content]
        pub hero_note: String,
        /// Album detail fields.
        #[content]
        pub detail_id: String,
        #[content]
        pub detail_title: String,
        #[content]
        pub detail_artist: String,
        #[keyed(id)]
        pub detail_artist_parts: Vec<ArtistCreditPart>,
        #[content]
        pub detail_count: String,
        #[content]
        pub detail_meta: String,
        pub detail_cover: MediaSource,
        pub detail_has_cover: bool,
        /// Artist detail fields.
        #[content]
        pub artist_name: String,
        #[content]
        pub artist_meta: String,
        /// Artist avatar: the matched online artist's picture when available,
        /// otherwise a local album cover fallback.
        pub artist_cover: MediaSource,
        pub has_artist_cover: bool,
        /// Status line for the artist page's online (Lua gateway) lookup.
        #[content]
        pub artist_online_status: String,
        pub has_artist_online_tracks: bool,
        /// Songs returned by the enabled Lua gateways for this artist.
        #[keyed(id)]
        pub artist_online_tracks: Vec<OnlineTrackRow>,
        pub has_artist_online_albums: bool,
        /// Albums returned by the enabled Lua gateways for this artist.
        #[keyed(id)]
        pub artist_online_albums: Vec<AlbumCard>,
        /// True when the album detail page is showing an online album.
        pub detail_is_online: bool,
        /// Status line for the online album detail lookup.
        #[content]
        pub detail_online_status: String,
        pub has_detail_online_tracks: bool,
        /// Songs of the online album currently shown in album detail.
        #[keyed(id)]
        pub detail_online_tracks: Vec<OnlineTrackRow>,
        /// Selected playlist fields.
        #[content]
        pub playlist_id: String,
        #[content]
        pub playlist_name: String,
        #[content]
        pub playlist_description: String,
        #[content]
        pub playlist_count: String,
        /// True when the playlist detail page is showing a Lua gateway
        /// playlist rather than a local playlist.
        pub playlist_remote: bool,
        #[content]
        pub playlist_source_name: String,
        /// Status line for refreshing the selected remote playlist's songs.
        #[content]
        pub playlist_online_status: String,
        pub playlist_online_loading: bool,
        pub has_remote_playlist_tracks: bool,
        #[keyed(id)]
        pub remote_playlist_tracks: Vec<OnlineTrackRow>,
        /// The artwork of the current track, when the files carry one.
        pub cover: MediaSource,
        /// The original artwork file for large now-playing covers.
        pub cover_full: MediaSource,
        pub hero_cover: MediaSource,
        pub current_id: String,
        #[content]
        pub current_title: String,
        #[content]
        pub current_artist: String,
        #[keyed(id)]
        pub current_artist_parts: Vec<ArtistCreditPart>,
        #[content]
        pub current_album: String,
        #[content]
        pub current_meta: String,
        /// Where the current track comes from: local library or an online source.
        #[content]
        pub current_source: String,
        /// Format/quality summary of the current track (for example the online
        /// tier that was actually served, or "本地文件" for local tracks).
        #[content]
        pub current_quality: String,
        /// Whether the current track was resolved through an online gateway.
        pub current_online: bool,
        /// Whether the current online track already has a downloaded local copy.
        pub current_downloaded: bool,
        /// Whether a downloaded copy exists at a lower quality than the
        /// currently selected online quality.
        pub current_upgrade_available: bool,
        /// Result line for downloading the current online track.
        #[content]
        pub download_note: String,
        pub download_busy: bool,
        /// Whether the source-details panel is open.
        pub source_detail_open: bool,
        #[content]
        pub source_detail_title: String,
        /// "local", "online" or "both".
        pub source_detail_origin: String,
        #[content]
        pub source_detail_local: String,
        #[content]
        pub source_detail_online: String,
        #[content]
        pub position_label: String,
        #[content]
        pub duration_label: String,
        /// Formatted seek time while dragging; empty when no drag preview is active.
        #[content]
        pub seek_preview_label: String,
        /// Whether the seek bar currently previews a dragged position.
        pub seek_preview_active: bool,
        /// Playback progress as a float in thousandths, for the seek draft.
        pub seek_position: f64,
        /// Played share of the current track in thousandths (0-1000).
        pub seek_played_width: i64,
        /// Cached-but-unplayed share of the current track, in thousandths.
        pub seek_buffered_width: i64,
        /// Thumb placement and size in the seek bar's 1000-unit coordinate space.
        pub seek_thumb_x: i64,
        pub seek_thumb_y: i64,
        pub seek_thumb_width: i64,
        pub seek_thumb_height: i64,
        #[content]
        pub mode_label: String,
        /// Which playback-order icon and label the player controls should show.
        pub play_mode: PlaybackMode,
        /// Light/dark preference; System follows the platform setting.
        pub appearance: Appearance,
        /// Whether the desktop window uses the frameless integrated title bar.
        pub borderless_window: bool,
        /// Whether this platform supports toggling the desktop window chrome.
        pub borderless_window_supported: bool,
        /// Whether the main window is currently maximized.
        pub window_maximized: bool,
        /// Whether closing the main window minimizes to the system tray.
        pub exit_minimize: bool,
        /// True until the user chooses what closing the main window does.
        pub exit_choice_pending: bool,
        /// Whether the system tray and minimize-on-exit choice are available.
        pub tray_supported: bool,
        /// Preferred online audio quality; the gateway clamps it by membership.
        pub online_quality: OnlineQuality,
        /// Storage quota for online cache/download staging.
        pub cache_limit: CacheLimit,
        /// Disk quota for generated cover thumbnails.
        pub thumb_cache_limit: ThumbCacheLimit,
        /// Human-readable current stream cache usage and quota.
        #[content]
        pub cache_usage: String,
        /// Selected SAF folder for downloads/cache exports on Android (short label).
        #[content]
        pub download_folder_label: String,
        /// Explicit opt-in for proxy fake-IP responses (198.18.0.0/15).
        pub allow_fake_ip: bool,
        #[content]
        pub library_count: String,
        #[content]
        pub page_label: String,
        #[content]
        pub queue_count: String,
        /// Current page of the playback queue (rendered at most 50 rows at a time).
        #[content]
        pub queue_page_label: String,
        pub queue_has_prev: bool,
        pub queue_has_next: bool,
        #[content]
        pub lyric_source: String,
        #[content]
        pub lyric_note: String,
        /// True while the current track's missing lyrics are still being looked up.
        pub lyrics_lookup_busy: bool,
        /// True when the lyric source explicitly marked the track as pure music.
        pub lyrics_instrumental: bool,
        /// Id of the active lyric line, used to scroll the lyrics view.
        #[content]
        pub current_lyric_id: String,
        /// Increments whenever the active lyric line changes.
        pub lyric_scroll_tick: i64,
        /// Whether per-line translations are shown in the lyrics views.
        pub lyrics_show_translation: bool,
        /// Whether per-line romanization is shown when the source provides it.
        pub lyrics_show_romanization: bool,
        /// Increments whenever a track is added to a playlist so an open
        /// picker can close.
        pub playlist_add_tick: i64,
        /// JSON semantic palette derived from the current album artwork.
        #[content]
        pub palette: String,
        pub progress: i64,
        pub volume: i64,
        pub playing: bool,
        pub has_prev: bool,
        pub has_next: bool,
        /// Whether the local Luau plugin list is enabled.
        pub lua_enabled: bool,
        /// Header count label such as "3 个插件已安装".
        #[content]
        pub plugin_count: String,
        #[content]
        pub lua_status: String,
        /// Output of the most recent Lua console evaluation.
        #[content]
        pub lua_console_output: String,
        /// Active tab of the Lua console (console output or plugin logs).
        pub lua_console_tab: ConsoleTab,
        /// Captured `host.log` entries from enabled plugins.
        #[content]
        pub lua_console_logs: String,
        /// Short feedback line for console actions (copy/clear/errors).
        #[content]
        pub lua_console_note: String,
        /// First-run network access consent prompt for the next plugin.
        pub plugin_consent_pending: bool,
        #[content]
        pub plugin_consent_id: String,
        #[content]
        pub plugin_consent_name: String,
        #[content]
        pub plugin_consent_meta: String,
        /// Bullet list of allow-listed hosts, one per line.
        #[content]
        pub plugin_consent_hosts: String,
        pub plugin_consent_storage: bool,
        pub plugin_consent_allow: bool,
        #[content]
        pub plugin_dir: String,
        /// Status line for the plugin store (idle hint, refreshing, result or error).
        #[content]
        pub plugin_store_status: String,
        pub plugin_store_busy: bool,
        /// One-shot result line for plugin management actions (for example an uninstall).
        #[content]
        pub plugin_note: String,
        /// Independent Lua plugin update policy (Settings > Updates).
        pub plugin_update_auto_check: bool,
        pub plugin_update_auto_update: bool,
        pub plugin_update_busy: bool,
        #[content]
        pub plugin_update_status: String,
        /// Number of installed plugins that have a newer store version.
        pub plugin_update_available: i64,
        pub has_plugin_updates: bool,
        #[keyed(id)]
        pub plugin_updates: Vec<PluginUpdateRow>,
        #[content]
        pub plugin_update_repo_url: String,
        /// Status line for the online (Lua gateway) search.
        #[content]
        pub online_search_status: String,
        /// Status line for resolving and playing the current online track.
        #[content]
        pub online_play_status: String,
        /// Whether the enabled online gateway reports a signed-in account.
        pub online_logged_in: bool,
        #[content]
        pub online_account: String,
        /// QR sign-in state: "idle", "loading", "waiting", "scanned",
        /// "expired", "success" or "error".
        #[content]
        pub qr_state: String,
        #[content]
        pub qr_status: String,
        pub qr_has_image: bool,
        pub qr_image: MediaSource,
        /// Display name of the active online source, taken from its plugin's
        /// `describe` response (empty when no source is available).
        #[content]
        pub online_provider: String,
        /// Whether the active provider declares QR sign-in support.
        pub online_qr_supported: bool,
        /// Whether the active provider declares cookie sign-in support.
        pub online_cookie_supported: bool,
        /// The resolved application data directory shown on 设置 → 存储.
        #[content]
        pub data_dir: String,
        /// Whether content-duplicate songs were found in the current library.
        pub has_duplicates: bool,
        /// Whether this platform can move duplicate files to the system trash.
        pub duplicates_removable: bool,
        /// Keep / duplicate members of every detected content-duplicate group.
        #[keyed(id)]
        pub duplicate_rows: Vec<DuplicateRow>,
        /// One-line duplicate summary shown on 设置 → 存储.
        #[content]
        pub duplicate_summary: String,
        /// Result line for keeping or trashing duplicate files.
        #[content]
        pub duplicate_note: String,
        /// Build platform label, e.g. "Windows x64" or "Android arm64".
        #[content]
        pub platform_label: String,
        /// True on Android builds, where the library folder is chosen through
        /// the system folder picker (SAF).
        pub storage_android: bool,
        /// Result line for the About page update check (idle, checking,
        /// newest release comparison or a failure summary).
        #[content]
        pub update_note: String,
        /// Independent Sulafat application update policy and status shown in
        /// Settings > Updates. Network checks and file operations stay in the
        /// backend; the UI only renders this state and sends commands.
        pub app_update_auto_check: bool,
        /// Background download of an available release (installation still
        /// waits for an explicit user confirmation).
        pub app_update_auto_download: bool,
        pub app_update_busy: bool,
        pub app_update_downloading: bool,
        #[content]
        pub app_update_status: String,
        #[content]
        pub app_update_latest: String,
        pub app_update_available: bool,
        #[content]
        pub app_update_notes: String,
        #[content]
        pub app_update_repo_url: String,
        #[content]
        pub app_update_release_url: String,
        /// Human-readable official update source for the build's distribution
        /// channel ("Google Play", "第三方应用商店", "GitHub Release").
        #[content]
        pub app_update_source_label: String,
        /// Whether this platform supports in-app download/install of a release.
        pub app_update_install_supported: bool,
        pub app_update_downloaded: bool,
        #[content]
        pub app_update_downloaded_version: String,
        /// Result line for the About page diagnostic log export (path or error).
        #[content]
        pub log_export_note: String,
        /// Monotonic backend revision this snapshot was built from.
        ///
        /// The CLI's outer `revision` is Bern's own publication counter; this
        /// field is the authority revision of the shared backend library.
        pub backend_revision: i64,
    }

    #[commands]
    pub trait Commands {
        /// Switch the visible page.
        fn go(&mut self, page: Page) -> Result<(), CommandError>;
        /// Return one level: album/artist -> library, playlist detail -> playlists.
        fn back(&mut self) -> Result<(), CommandError>;
        fn set_library_tab(&mut self, tab: LibraryTab) -> Result<(), CommandError>;
        fn set_search_tab(&mut self, tab: SearchTab) -> Result<(), CommandError>;
        fn set_sort(&mut self, key: SortKey) -> Result<(), CommandError>;
        fn set_settings_section(&mut self, section: SettingsSection) -> Result<(), CommandError>;
        /// Choose a light/dark appearance or follow the system setting.
        fn set_appearance(&mut self, appearance: Appearance) -> Result<(), CommandError>;
        /// Switch between the frameless integrated window chrome and the native frame.
        fn set_borderless_window(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Minimize the main window.
        fn window_minimize(&mut self) -> Result<(), CommandError>;
        /// Toggle the main window between maximized and restored.
        fn window_toggle_maximize(&mut self) -> Result<(), CommandError>;
        /// Close the main window, honoring the exit behavior.
        fn window_close_main(&mut self) -> Result<(), CommandError>;
        /// Choose whether closing the main window minimizes to the tray or quits.
        fn set_exit_minimize(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Dismiss the first-exit prompt and bring the main window back.
        fn cancel_exit_prompt(&mut self) -> Result<(), CommandError>;
        /// Choose the preferred online audio quality (clamped by account membership).
        fn set_online_quality(&mut self, quality: OnlineQuality) -> Result<(), CommandError>;
        /// Change the online stream cache storage quota.
        fn set_cache_limit(&mut self, limit: CacheLimit) -> Result<(), CommandError>;
        /// Change the disk quota for generated cover thumbnails.
        fn set_thumb_cache_limit(&mut self, limit: ThumbCacheLimit) -> Result<(), CommandError>;
        /// Delete unleased entries from the online stream cache.
        fn clear_stream_cache(&mut self) -> Result<(), CommandError>;
        /// Choose the Android SAF folder used for downloads and log exports.
        fn set_download_folder(&mut self, folder: MediaSource) -> Result<(), CommandError>;
        /// Forget the selected download/cache export folder.
        fn clear_download_folder(&mut self) -> Result<(), CommandError>;
        /// Allow or reject proxy fake-IP DNS answers (198.18.0.0/15).
        fn set_allow_fake_ip(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Start scanning a folder in the background. An empty folder means the default music folder.
        fn scan(&mut self, folder: String) -> Result<(), CommandError>;
        /// Start scanning a folder picked by the system folder picker (SAF on Android).
        fn scan_document(&mut self, folder: MediaSource) -> Result<(), CommandError>;
        /// Scan the folder the engine already holds.
        fn rescan(&mut self) -> Result<(), CommandError>;
        /// Keep the current content-duplicate files in the library and remember
        /// not to offer removing these contents again.
        fn keep_duplicates(&mut self) -> Result<(), CommandError>;
        /// Move the non-kept files of every duplicate group to the system trash.
        fn remove_duplicates(&mut self) -> Result<(), CommandError>;
        /// Reveal a local library track in the system file manager.
        fn reveal_track_file(&mut self, id: String) -> Result<(), CommandError>;
        /// Move a local library track's file to the system trash.
        fn delete_track_file(&mut self, id: String) -> Result<(), CommandError>;
        fn search(&mut self, query: String) -> Result<(), CommandError>;
        fn clear_search(&mut self) -> Result<(), CommandError>;
        fn next_page(&mut self) -> Result<(), CommandError>;
        fn previous_page(&mut self) -> Result<(), CommandError>;
        /// Play the selected tracks in list order.
        fn play(&mut self, ids: Vec<String>) -> Result<(), CommandError>;
        /// Play one row of the current list, queuing the whole visible list.
        fn play_track(&mut self, id: String) -> Result<(), CommandError>;
        /// Append one local track to the playback queue without replacing it.
        fn add_to_queue(&mut self, id: String) -> Result<(), CommandError>;
        /// Play every track of one album, in track order.
        fn play_album(&mut self, album: String) -> Result<(), CommandError>;
        /// Play all currently filtered tracks from the first one.
        fn play_first(&mut self) -> Result<(), CommandError>;
        /// Play one of the recently played tracks, queuing the recent list.
        fn play_recent(&mut self, id: String) -> Result<(), CommandError>;
        /// Play all albums in one daily recommendation group
        /// (recent, rediscover, favorite or explore).
        fn play_recommendation_group(&mut self, category: String) -> Result<(), CommandError>;
        fn toggle_favorite(&mut self, id: String) -> Result<(), CommandError>;
        /// Show the source details panel for a track row.
        fn open_source_detail(&mut self, id: String) -> Result<(), CommandError>;
        fn close_source_detail(&mut self) -> Result<(), CommandError>;
        fn open_album(&mut self, album: String) -> Result<(), CommandError>;
        fn open_artist(&mut self, artist: String) -> Result<(), CommandError>;
        fn create_playlist(&mut self, name: String) -> Result<(), CommandError>;
        fn open_playlist(&mut self, id: String) -> Result<(), CommandError>;
        /// Re-fetch every enabled Lua gateway's remote playlist list.
        fn sync_remote_playlists(&mut self) -> Result<(), CommandError>;
        /// Collapse or expand one Lua gateway's remote playlist group.
        fn toggle_remote_playlist_source(&mut self, id: String) -> Result<(), CommandError>;
        /// Re-fetch the songs of one remote playlist into its cache.
        fn refresh_remote_playlist(&mut self, id: String) -> Result<(), CommandError>;
        /// Play the first cached song of the selected remote playlist.
        fn play_remote_playlist(&mut self, id: String) -> Result<(), CommandError>;
        fn rename_playlist(&mut self, id: String, name: String) -> Result<(), CommandError>;
        fn delete_playlist(&mut self, id: String) -> Result<(), CommandError>;
        fn play_playlist(&mut self, id: String) -> Result<(), CommandError>;
        fn add_current_to_playlist(&mut self, id: String) -> Result<(), CommandError>;
        /// Add one specific local track to a playlist.
        fn add_track_to_playlist(
            &mut self,
            id: String,
            track_id: String,
        ) -> Result<(), CommandError>;
        fn remove_from_playlist(
            &mut self,
            id: String,
            track_id: String,
        ) -> Result<(), CommandError>;
        /// Move a track inside a playlist by -1 (up) or +1 (down).
        fn move_playlist_track(
            &mut self,
            id: String,
            track_id: String,
            delta: i64,
        ) -> Result<(), CommandError>;
        /// Reorder the playback queue by title or artist. The current track keeps playing.
        fn sort_queue(&mut self, key: SortKey) -> Result<(), CommandError>;
        fn play_queue_at(&mut self, position: i64) -> Result<(), CommandError>;
        fn remove_queue_at(&mut self, position: i64) -> Result<(), CommandError>;
        fn move_queue_at(&mut self, position: i64, delta: i64) -> Result<(), CommandError>;
        /// Move a queue item from one zero-based index to another.
        fn reorder_queue(&mut self, from: i64, to: i64) -> Result<(), CommandError>;
        /// Move an item inside the currently rendered queue page; indices are
        /// page-local and the backend adds the page offset.
        fn reorder_queue_page(&mut self, from: i64, to: i64) -> Result<(), CommandError>;
        fn queue_previous_page(&mut self) -> Result<(), CommandError>;
        fn queue_next_page(&mut self) -> Result<(), CommandError>;
        /// Move a playlist item from one zero-based index to another.
        fn reorder_playlist(&mut self, id: String, from: i64, to: i64) -> Result<(), CommandError>;
        fn toggle_pause(&mut self) -> Result<(), CommandError>;
        fn next_track(&mut self) -> Result<(), CommandError>;
        fn previous_track(&mut self) -> Result<(), CommandError>;
        fn cycle_mode(&mut self) -> Result<(), CommandError>;
        /// Choose one playback order directly, for a mode menu.
        fn set_play_mode(&mut self, mode: PlaybackMode) -> Result<(), CommandError>;
        /// Preview a dragged seek position in thousandths without seeking audio yet.
        fn preview_seek(&mut self, permille: f64) -> Result<(), CommandError>;
        /// Commit the draft-backed seek bar's position, in thousandths.
        fn seek_from_bar(&mut self, permille: f64) -> Result<(), CommandError>;
        /// Seek to a position measured in thousandths of the track duration.
        fn seek(&mut self, permille: i64) -> Result<(), CommandError>;
        /// Report whether the user is dragging/scrolling the lyrics list by
        /// hand. True pauses auto-follow; false schedules a delayed resume.
        fn set_lyrics_browsing(&mut self, browsing: bool) -> Result<(), CommandError>;
        /// Resume lyric auto-follow and re-centre the current lyric line.
        fn follow_lyrics(&mut self) -> Result<(), CommandError>;
        /// Show or hide per-line translations in the lyrics views.
        fn set_lyrics_translation(&mut self, visible: bool) -> Result<(), CommandError>;
        /// Show or hide per-line romanization in the lyrics views.
        fn set_lyrics_romanization(&mut self, visible: bool) -> Result<(), CommandError>;
        fn set_volume(&mut self, percent: i64) -> Result<(), CommandError>;
        /// Turn the local Luau plugin loader on or off.
        fn set_lua(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Scan the local plugin folder again while the Lua switch is on.
        fn reload_plugins(&mut self) -> Result<(), CommandError>;
        /// Enable or disable one installed plugin without removing its files.
        fn set_plugin_enabled(&mut self, id: String, enabled: bool) -> Result<(), CommandError>;
        /// Remove an installed plugin folder and its isolated plugin data, then rescan.
        fn uninstall_plugin(&mut self, id: String) -> Result<(), CommandError>;
        /// Change the "allow network access" switch inside the consent prompt
        /// without saving the decision yet.
        fn set_plugin_consent_allow(&mut self, allow: bool) -> Result<(), CommandError>;
        /// Close the current network consent prompt, persisting the selected
        /// allow/deny choice and continuing with the next pending plugin.
        fn confirm_plugin_consent(&mut self) -> Result<(), CommandError>;
        /// Re-open the network consent prompt for an already installed plugin
        /// (for example after the user previously denied network access).
        fn open_plugin_consent(&mut self, id: String) -> Result<(), CommandError>;
        /// Fetch the plugin index from the official plugin repository in the
        /// background; rows and status land in the snapshot.
        fn refresh_plugin_store(&mut self) -> Result<(), CommandError>;
        /// Download, validate and install one plugin from the fetched store
        /// index in the background, then rescan installed plugins.
        fn install_store_plugin(&mut self, id: String) -> Result<(), CommandError>;
        /// Evaluate a Lua snippet (or a `/` console command) in the first
        /// enabled plugin's sandbox and store the printed/returned output in
        /// `lua_console_output`.
        fn run_lua_console(&mut self, code: String) -> Result<(), CommandError>;
        /// Switch the console between the output and plugin-log views.
        fn set_lua_console_tab(&mut self, tab: ConsoleTab) -> Result<(), CommandError>;
        /// Drain newly captured `host.log` entries into `lua_console_logs`.
        fn refresh_lua_logs(&mut self) -> Result<(), CommandError>;
        /// Copy the active console view to the system clipboard.
        fn copy_lua_console(&mut self) -> Result<(), CommandError>;
        /// Clear the active console view.
        fn clear_lua_console(&mut self) -> Result<(), CommandError>;
        /// Search the enabled NetEase gateway (requires the Lua switch and an
        /// enabled NetEase gateway plugin).
        fn search_online(&mut self, query: String) -> Result<(), CommandError>;
        /// Resolve one online result through its plugin at the selected quality,
        /// cache the returned audio
        /// stream locally, and play it through the backend audio worker.
        fn play_online_track(&mut self, id: String) -> Result<(), CommandError>;
        /// Download the currently playing online track at the selected quality
        /// into the library folder. Unavailable when Lua plugins are off or
        /// the current track is local.
        fn download_current(&mut self) -> Result<(), CommandError>;
        /// Sign in to the enabled NetEase gateway by pasting a web Cookie.
        /// The value is forwarded to the plugin's own storage and never enters
        /// a snapshot or event.
        fn online_login(&mut self, cookie: String) -> Result<(), CommandError>;
        /// Choose which enabled login-capable online plugin is used for
        /// sign-in, session checks and account-bound sync.
        fn select_online_gateway(&mut self, id: String) -> Result<(), CommandError>;
        /// Log out of the NetEase gateway and clear the visible account mark.
        fn online_logout(&mut self) -> Result<(), CommandError>;
        /// Generate a new login QR code and start polling it in the background.
        fn start_qr_login(&mut self) -> Result<(), CommandError>;
        /// Stop polling the current login QR code and clear it.
        fn cancel_qr_login(&mut self) -> Result<(), CommandError>;
        /// Ask the gateway for its current account session (read-only).
        fn refresh_online_session(&mut self) -> Result<(), CommandError>;
        /// Fetch the newest published GitHub release in the background and
        /// compare it with `current` (the running app version). The outcome
        /// lands in `update_note`; kept for older front ends.
        fn check_update(&mut self, current: String) -> Result<(), CommandError>;
        /// Turn automatic background update checks for the application on/off.
        fn set_app_update_auto_check(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Allow background downloading of an available release (installing
        /// still requires an explicit user confirmation).
        fn set_app_update_auto_download(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Check the newest Sulafat release in the background.
        fn check_app_update(&mut self) -> Result<(), CommandError>;
        /// Retry the background download of an available release in auto mode.
        fn download_app_update(&mut self) -> Result<(), CommandError>;
        /// Launch the downloaded installer/APK after the user confirms.
        fn install_app_update(&mut self) -> Result<(), CommandError>;
        /// Open the Sulafat releases page in the system browser.
        fn open_app_update_page(&mut self) -> Result<(), CommandError>;
        /// Turn automatic Lua plugin update checks on/off (independent of the
        /// application update policy).
        fn set_plugin_update_auto_check(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Allow automatic versioned updating of installed Lua plugins.
        fn set_plugin_update_auto_update(&mut self, enabled: bool) -> Result<(), CommandError>;
        /// Check installed Lua plugins against the official plugin repository.
        fn check_plugin_updates(&mut self) -> Result<(), CommandError>;
        /// Update every installed Lua plugin that has a newer store version.
        fn update_installed_plugins(&mut self) -> Result<(), CommandError>;
        /// Open the official Lua plugin repository in the system browser.
        fn open_plugin_update_page(&mut self) -> Result<(), CommandError>;
        /// Write a redacted diagnostic log (no cookies, tokens, URLs, account
        /// names or personal paths) under the app logs directory.
        fn export_error_log(&mut self, current: String) -> Result<(), CommandError>;
    }
}
