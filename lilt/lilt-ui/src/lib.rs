//! The native Bern interface for Sulafat / 天琴.
//!
//! The visual language follows the Sulafat design: a deep ink shell, one
//! accent that follows the album artwork, a persistent sidebar, album cards,
//! a right-hand queue drawer and a fixed player bar. Every control here is
//! a native Bern control; there is no web view.
use bern::prelude::*;
use lilt_protocol::lilt::{
    self, ConsoleTab, LibraryTab, OnlineQuality, Page, PlaybackMode, SearchTab, SettingsSection,
    SortKey,
};

style! {
    // Shape: every plain button and icon button gets a soft radius instead of
    // the target's square default. Named variants keep their own hierarchy.
    Button {
        corner: 10,
    }
    IconButton {
        corner: 10,
    }
    // PopoverButton deliberately has no solid background override: Bern's
    // material path plus the Lilt runtime patch gives the flyout presenter an
    // in-app acrylic surface, so the page or artwork behind it shows through.

    // Surfaces. The light appearance is warm porcelain and ink; the dark
    // appearance keeps Sulafat's deep ink shell. Accent and on_accent come
    // from the runtime album palette and are contrast-corrected per mode.
    Stack.shell {
        background: color(light: "#F5F1EC", dark: "#111116"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
    }
    Stack.side {
        background: color(light: "#EFE9E3", dark: "#0B0B0F"),
        foreground: color(light: "#2B2422", dark: "#EEE8E2"),
        border: border(color(light: "#E1D8D0", dark: "#1F1F29"), width: 1),
    }
    Stack.panel {
        background: color(light: "#FFFCF8", dark: "#16161D"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#E7DED5", dark: "#272732"), width: 1),
        corner: 16,
    }
    Stack.hero {
        background: color(light: "#F8E9E5", dark: "#1E1419"),
        foreground: color(light: "#2E1B20", dark: "#FAF1EB"),
        border: border(color(light: "#E7C6C0", dark: "#4A2932"), width: 1),
        corner: 22,
        shadow: shadow(24, y: 10, opacity: 0.18),
    }
    Stack.bar {
        background: color(light: "#F2ECE6", dark: "#0D0D12"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#E1D8D0", dark: "#24242F"), width: 1),
    }
    Stack.logo {
        background: color(light: "#F4DEDA", dark: "#2C171E"),
        border: border(color(light: "#E3BBB5", dark: "#5A2C38"), width: 1),
        corner: 13,
    }
    Stack.note {
        background: color(light: "#FAF6F1", dark: "#17141A"),
        foreground: color(light: "#352D2A", dark: "#E6DED8"),
        border: border(color(light: "#E8DFD6", dark: "#2E232D"), width: 1),
        corner: 14,
    }
    Stack.cover_well {
        background: color(light: "#F5E5E1", dark: "#1C1318"),
        foreground: color(light: "#4D2A30", dark: "#F4DDD5"),
        border: border(color(light: "#E8C9C3", dark: "#3B222B"), width: 1),
        corner: 20,
    }
    Stack.cover_hero {
        background: color(light: "#F7E3DF", dark: "#23161C"),
        foreground: color(light: "#43252A", dark: "#F4DDD5"),
        border: border(color(light: "#E8C2BC", dark: "#4A2932"), width: 1),
        corner: 22,
    }
    Stack.thumb_ph {
        background: color(light: "#F1D9D5", dark: "#23161C"),
        foreground: color(light: "#8C2F3C", dark: "#FFB3AF"),
        corner: 9,
    }
    // The now-playing stage swaps cards for atmosphere: the current artwork
    // is blurred behind a reading veil, and adds one restrained accent wash.
    Stack.now_stage {
        background: color(light: "#F5F1EC", dark: "#111116"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
    }
    Stack.swatch {
        background: accent,
        corner: 12,
    }
    // Small rounded accent tile used by the Lazer-inspired settings cards.
    Stack.icon_tile {
        background: accent,
        foreground: on_accent,
        corner: 12,
    }
    Stack.song_title {
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
    }

    // Buttons.
    Button.nav {
        background: color(light: "#EFE9E3", dark: "#0B0B0F"),
        foreground: color(light: "#6D605B", dark: "#A9A3B4"),
        border: border(color(light: "#EFE9E3", dark: "#0B0B0F"), width: 0),
        corner: 11,
        padding: 10,
        hover: background(color(light: "#E5DCD5", dark: "#181821")),
        pressed: background(color(light: "#DDD2CA", dark: "#20202B")),
    }
    // Selection follows the album accent, so the sidebar belongs to the same
    // palette as the player controls instead of keeping a fixed rose tint.
    Button.nav_on {
        background: accent,
        foreground: on_accent,
        border: border(accent, width: 0),
        corner: 11,
        padding: 10,
    }
    IconButton.nav {
        background: color(light: "#EFE9E3", dark: "#0B0B0F"),
        foreground: color(light: "#6D605B", dark: "#A9A3B4"),
        border: border(color(light: "#EFE9E3", dark: "#0B0B0F"), width: 0),
        corner: 11,
        hover: background(color(light: "#E5DCD5", dark: "#181821")),
        pressed: background(color(light: "#DDD2CA", dark: "#20202B")),
    }
    IconButton.nav_on {
        background: accent,
        foreground: on_accent,
        border: border(accent, width: 0),
        corner: 11,
    }
    // Flat window controls integrated into the borderless top strip:
    // transparent at rest with a subtle hover highlight that follows the theme.
    IconButton.winctl {
        foreground: color(light: "#4D4642", dark: "#F3EDE7"),
        corner: 17,
    }
    Button.cardbtn {
        background: color(light: "#FFFCF8", dark: "#16161D"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#E5DBD2", dark: "#262631"), width: 1),
        corner: 16,
        padding: 8,
        hover: background(color(light: "#F9F1EA", dark: "#1F1F2A")),
        pressed: background(color(light: "#F1E4DA", dark: "#282836")),
    }
    Button.trackbtn {
        background: color(light: "#FFFCF8", dark: "#16161D"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#FFFCF8", dark: "#16161D"), width: 0),
        corner: 8,
        padding: 0,
        hover: background(color(light: "#F6EDE5", dark: "#21212D")),
        pressed: background(color(light: "#EEDFD3", dark: "#2A2A39")),
    }
    // Popover menu rows stay transparent over the frosted popover surface;
    // only hover/press and the selected accent wash colour the row.
    Button.menurow {
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        corner: 8,
        padding: 0,
        hover: background(fill.subtle),
        pressed: background(fill.strong),
    }
    Button.rectile {
        background: color(light: "#FFFCF8", dark: "#16161D"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#E7DED5", dark: "#272732"), width: 1),
        corner: 20,
        padding: 0,
        hover: background(color(light: "#F9F1EA", dark: "#1F1F2A")),
        pressed: background(color(light: "#F1E4DA", dark: "#282836")),
    }
    Button.ghost {
        background: color(light: "#FFFCF8", dark: "#17171F"),
        foreground: color(light: "#4D4642", dark: "#C9C4D0"),
        border: border(color(light: "#DDD3CA", dark: "#2C2C38"), width: 1),
        corner: 10,
        padding: 10,
        hover: background(color(light: "#F5EDE6", dark: "#1E1E28")),
        pressed: background(color(light: "#EDE1D8", dark: "#252532")),
    }
    Button.badge_local {
        background: color(light: "#EFE7DF", dark: "#2A2A36"),
        foreground: color(light: "#4D4642", dark: "#D7D2DD"),
        border: border(color(light: "#E3D9CF", dark: "#35323F"), width: 1),
        corner: 10,
        padding: 4,
        hover: background(color(light: "#E7DCD2", dark: "#343040")),
        pressed: background(color(light: "#DFD2C6", dark: "#3B3648")),
    }
    Button.badge_online {
        background: color(light: "#E3F4FB", dark: "#17313B"),
        foreground: color(light: "#176079", dark: "#62CCF7"),
        border: border(color(light: "#C6E8F5", dark: "#224452"), width: 1),
        corner: 10,
        padding: 4,
        hover: background(color(light: "#D5EEF8", dark: "#1E3E4B")),
        pressed: background(color(light: "#C7E6F3", dark: "#264B5A")),
    }
    Button.badge_both {
        background: color(light: "#FCE6E4", dark: "#2B1A20"),
        foreground: color(light: "#A23E47", dark: "#FF8A91"),
        border: border(color(light: "#F5D0CD", dark: "#42242C"), width: 1),
        corner: 10,
        padding: 4,
        hover: background(color(light: "#F9DAD7", dark: "#35202A")),
        pressed: background(color(light: "#F3CBC7", dark: "#3E2530")),
    }
    IconButton.fav {
        foreground: accent,
        corner: 10,
        padding: 10,
        hover: background(color(light: "#F7E3DF", dark: "#2C1B23")),
        pressed: background(color(light: "#F1D3CE", dark: "#35202A")),
    }
    Button.settingscard {
        background: color(light: "#FFFCF8", dark: "#16161D"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#E7DED5", dark: "#272732"), width: 1),
        corner: 16,
        padding: 0,
        hover: background(color(light: "#F9F1EA", dark: "#1F1F2A")),
        pressed: background(color(light: "#F1E4DA", dark: "#282836")),
    }
    IconButton.playbtn {
        background: accent,
        foreground: on_accent,
        corner: 28,
    }
    // Square accent action on phone pages (search, primary row actions).
    IconButton.solid {
        background: accent,
        foreground: on_accent,
        corner: 14,
    }
    // Transparent round back button on the immersive now-playing stage:
    // subtle hover highlight only, icon follows the light/dark theme.
    IconButton.now_back {
        foreground: color(light: "#2B2422", dark: "#F3EDE7"),
        corner: 22,
    }
    // A quiet hit target around the persistent bar's cover. At rest it is the
    // bar colour; hover and pressed states make the new affordance discoverable.
    Button.barcover {
        background: color(light: "#F2ECE6", dark: "#0D0D12"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
        border: border(color(light: "#F2ECE6", dark: "#0D0D12"), width: 0),
        corner: 12,
        padding: 4,
        hover: background(color(light: "#E9E1DA", dark: "#1A1A22")),
        pressed: background(color(light: "#DDD2CA", dark: "#262636")),
    }
    // Inline artist and album links on the now-playing stage: fully
    // transparent at rest so the title block has no chips or borders; only
    // the accent text marks them as clickable, with a quiet hover highlight.
    Button.infolink {
        foreground: accent,
        corner: 8,
        padding: 0,
        hover: background(fill.subtle),
        pressed: background(fill.strong),
    }
    // The quality menu reads as a quiet chip instead of a bare settings label.
    Stack.qualitychip {
        background: fill.subtle,
        border: border(control.border, width: 1),
        corner: 16,
    }
    // Accent wash behind the selected row of a popover menu.
    Stack.menutint {
        background: accent,
        corner: 8,
    }
    // The seek bar draws its own three-state track so the native slider can
    // keep handling input while the visible bar shows played, buffered and
    // still-uncached ranges in one piece.
    Stack.seektrack {
        background: control.track,
        corner: 12,
    }
    Stack.seekplayed {
        background: accent,
    }
    Stack.seekbuffered {
        background: accent,
    }
    Stack.seekthumb {
        background: accent,
        corner: 18,
    }

    // Portrait / phone chrome: the mini player and the five-tab bar are one
    // docked shelf on the page surface (the shell puts a Divider above each).
    // No floating cards and no shadows. The selected tab keeps its slot and
    // only swaps the icon capsule and label to the album accent.
    Stack.mobdock {
        background: color(light: "#FFFCF8", dark: "#17171F"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
    }
    Stack.mobmini {
        background: color(light: "#FFFCF8", dark: "#17171F"),
        foreground: color(light: "#251F1D", dark: "#F3EDE7"),
    }
    Stack.tabpill {
        corner: 15,
    }
    Stack.tabpill_on {
        background: accent,
        foreground: on_accent,
        corner: 15,
    }
    Button.tab {
        background: color(light: "#FFFCF8", dark: "#17171F"),
        foreground: color(light: "#6D605B", dark: "#A9A3B4"),
        border: border(color(light: "#FFFCF8", dark: "#17171F"), width: 0),
        corner: 14,
        padding: 0,
        hover: background(color(light: "#F3EBE4", dark: "#1F1F2A")),
        pressed: background(color(light: "#EAE0D7", dark: "#282836")),
    }
    // Rounded category chips for phone library tabs (wrap with Flow).
    Button.mobchip {
        background: color(light: "#FFFCF8", dark: "#1B1B24"),
        foreground: color(light: "#4D4642", dark: "#C9C4D0"),
        border: border(color(light: "#E1D8D0", dark: "#2C2C38"), width: 1),
        corner: 16,
        padding: 8,
        hover: background(color(light: "#F3EBE4", dark: "#23232F")),
        pressed: background(color(light: "#EAE0D7", dark: "#2B2B39")),
    }
    Button.mobchip_on {
        background: accent,
        foreground: on_accent,
        border: border(accent, width: 0),
        corner: 17,
        padding: 8,
    }
    // Account settings platform chips: inactive stays quiet, selected follows accent.
    Button.plat {
        background: color(light: "#EFE9E3", dark: "#1B1B24"),
        foreground: color(light: "#4D4642", dark: "#C9C4D0"),
        border: border(color(light: "#E1D8D0", dark: "#2C2C38"), width: 1),
        corner: 18,
        padding: 10,
        hover: background(color(light: "#E7DED5", dark: "#23232F")),
        pressed: background(color(light: "#DDD2CA", dark: "#2B2B39")),
    }
    Button.plat_on {
        background: accent,
        foreground: on_accent,
        border: border(accent, width: 0),
        corner: 18,
        padding: 10,
    }
}

#[bern::session]
pub struct LiltDraft {
    /// Rows selected in the native list; kept for compatibility.
    pub chosen: Vec<String>,
    /// Folder to scan. Empty means the default music folder.
    pub folder: String,
    /// Folder chosen with the system folder picker (SAF tree on Android).
    pub picked_folder: MediaSource,
    /// SAF folder chosen for downloads and diagnostic log exports.
    pub picked_download_folder: MediaSource,
    /// Search text, applied with the Search button or Return.
    pub search: String,
    /// Whether the right-hand queue drawer is open.
    pub queue_open: bool,
    /// Name for a new playlist.
    pub new_playlist_name: String,
    /// New name while renaming a playlist.
    pub rename_playlist: String,
    /// Ephemeral secure input for NetEase cookie sign-in. Submitted with
    /// `submit: clear`; never part of Snapshot or BackendEvent.
    pub netease_cookie: String,
    /// Whether the compact bottom-bar volume popover is open.
    pub volume_open: bool,
    /// Lua snippet typed into the Settings > Lua plugins console.
    pub lua_console_code: String,
    /// Track waiting to be added to a playlist (empty closes the picker).
    pub playlist_target: String,
    /// Playlist id waiting for delete confirmation.
    pub delete_playlist_id: String,
    /// Local track id waiting for move-to-trash confirmation.
    pub remove_track_id: String,
    /// Plugin id waiting for uninstall confirmation.
    pub plugin_uninstall_id: String,
    /// Duplicate-file removal confirmation stage: 0 closed, 1 first
    /// confirmation, 2 final irreversible confirmation.
    pub duplicate_remove_stage: i64,
    /// Android only: whether replacing a lower-quality downloaded file with a
    /// higher-quality download was confirmed. Mirrors the irreversible SAF
    /// deletion warning used for duplicate files.
    pub download_upgrade_stage: i64,
    /// Zero-based drag indices written by the queue and playlist reorder lists.
    pub queue_from: i64,
    pub queue_to: i64,
    pub playlist_from: i64,
    pub playlist_to: i64,
    /// Whether the now-playing song info dialog is open.
    pub now_info_open: bool,
    /// Whether the compact now-playing page shows lyrics instead of the cover.
    pub now_lyrics_view: bool,
    /// Whether the compact now-playing "more" popover is open.
    pub now_more_open: bool,
    /// Whether the now-playing play-mode popover is open.
    pub now_mode_open: bool,
    /// Whether the now-playing quality popover is open.
    pub now_quality_open: bool,
    /// Written by the lyrics ScrollView while the user scrolls it by hand.
    pub lyrics_browsing: bool,
    /// Draft value of the seek bar while the user drags it.
    pub now_seek_value: f64,
}

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

#[component]
pub fn app(app: lilt::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, appearance: app.appearance, palette: app.palette) {
            Window(
                id: main,
                title: tr! { "zh-Hans" => "Sulafat · 天琴", "en" => "Sulafat" },
                initial: open,
                width: 1480,
                height: 920,
                min_width: 900,
                min_height: 640
            ) {
                app_shell(app: app)
            }
            Window(
                id: main_borderless,
                title: tr! { "zh-Hans" => "Sulafat · 天琴", "en" => "Sulafat" },
                initial: closed,
                chrome: borderless,
                width: 1480,
                height: 920,
                min_width: 900,
                min_height: 640
            ) {
                borderless_shell(app: app)
            }
            Window(
                id: exit_prompt,
                title: tr! { "zh-Hans" => "退出 Sulafat", "en" => "Quit Sulafat" },
                initial: closed,
                role: utility,
                resizable: none,
                width: 480,
                height: 340
            ) {
                exit_prompt_page(app: app)
            }
            StatusItem(
                icon: "music.note",
                label: tr! { "zh-Hans" => "Sulafat · 天琴", "en" => "Sulafat" },
                shown: app.exit_choice_pending || app.exit_minimize
            ) {
            }
        }
    }
}

#[component]
pub fn exit_prompt_page(app: lilt::Client) -> impl View {
    ui! {
        Stack(variant: shell) {
            Column(gap: 16, padding: 24) {
                Row(gap: 12, align: center) {
                    Stack(variant: icon_tile, width: 42, height: 42) {
                        Column(width: 42, height: 42, align: center, padding_y: 10) {
                            Label(title: tr! { "zh-Hans" => "退出", "en" => "Exit" }, icon: "xmark", display: icon, color: on_accent)
                        }
                    }
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "关闭 Sulafat？", "en" => "Close Sulafat?" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "首次退出需要选择关闭窗口时的行为，之后可在设置 → 外观中更改。", "en" => "Choose what closing the window does. You can change this later in Settings → Appearance." }, style: caption, emphasis: secondary)
                    }
                }
                Stack(variant: panel) {
                    Column(gap: 12, padding: 16) {
                        Column(gap: 2) {
                            Text(content: tr! { "zh-Hans" => "最小化到系统托盘", "en" => "Minimize to system tray" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "窗口关闭后应用继续在后台运行，播放不中断；点击托盘图标可重新打开。", "en" => "The window closes but the app keeps running in the background, playback continues, and the tray icon reopens it." }, style: caption, emphasis: secondary)
                        }
                        Column(gap: 2) {
                            Text(content: tr! { "zh-Hans" => "直接退出", "en" => "Quit directly" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "关闭窗口并结束应用。", "en" => "Close the window and end the app." }, style: caption, emphasis: secondary)
                        }
                    }
                }
                Row(gap: 10, align: center) {
                    Button(id: exit_prompt_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }) => app.cancel_exit_prompt()
                    Spacer
                    Button(id: exit_prompt_quit, label: tr! { "zh-Hans" => "直接退出", "en" => "Quit directly" }) => app.set_exit_minimize(false)
                    Button(id: exit_prompt_minimize, label: tr! { "zh-Hans" => "最小化到系统托盘", "en" => "Minimize to tray" }, prominence: prominent) => app.set_exit_minimize(true)
                }
                Shortcut(key: "escape") => app.cancel_exit_prompt()
            }
        }
    }
}

#[component]
pub fn app_shell(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        shell_frame(app: app, borderless: false)
    }
}

#[component]
pub fn borderless_shell(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        shell_frame(app: app, borderless: true)
    }
}

#[component]
pub fn window_titlebar(app: lilt::Client) -> impl View {
    ui! {
        WindowDragArea {
            Row(height: 56, padding_x: 16, align: center) {
                Spacer
                Row(gap: 8, align: center) {
                    IconButton(id: borderless_minimize, icon: "minus", label: tr! { "zh-Hans" => "最小化", "en" => "Minimize" }, variant: winctl, height: 34, font_size: 15) => app.window_minimize()
                    if app.window_maximized {
                        IconButton(id: borderless_restore, icon: "square.on.square", label: tr! { "zh-Hans" => "还原窗口", "en" => "Restore window" }, variant: winctl, height: 34, font_size: 14) => app.window_toggle_maximize()
                    } else {
                        IconButton(id: borderless_maximize, icon: "square", label: tr! { "zh-Hans" => "最大化", "en" => "Maximize" }, variant: winctl, height: 34, font_size: 14) => app.window_toggle_maximize()
                    }
                    IconButton(id: borderless_close, icon: "xmark", label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, variant: winctl, height: 34, font_size: 15) => app.window_close_main()
                }
            }
        }
    }
}

#[component]
pub fn shell_frame(app: lilt::Client, borderless: bool, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: shell) {
            shell_adaptive(app: app, borderless: borderless)
            Watch(value: app.playlist_add_tick) => draft.playlist_target.set("")
            Watch(value: app.current_id) => draft.download_upgrade_stage.set(0)
            Watch(value: app.download_busy) => draft.download_upgrade_stage.set(0)
            if app.plugin_consent_pending { plugin_consent_modal(app: app) }
            if app.current_upgrade_available && draft.download_upgrade_stage == 1 {
                Alert(
                    title: tr! { "zh-Hans" => "升级下载音质？", "en" => "Upgrade downloaded quality?" },
                    message: tr! { "zh-Hans" => "新音质下载完成后会替换旧的低音质文件。Android SAF 中的旧文件将被永久删除，可能无法恢复；此操作不可撤销。", "en" => "The old lower-quality file is replaced after the new download completes. On Android SAF the old file is permanently deleted and may not be recoverable; this cannot be undone." }
                ) {
                    AlertAction(id: upgrade_download_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.download_upgrade_stage.set(0)
                    AlertAction(id: upgrade_download_accept, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, role: destructive) => app.download_current()
                } => draft.download_upgrade_stage.set(0)
            }
            if app.page == Page::NowPlaying && app.has_current && draft.now_info_open { now_song_info_modal(app: app) }
            if app.source_detail_open { favorite_source_modal(app: app) }
            if draft.playlist_target != "" { add_to_playlist_modal(app: app) }
            if app.can_go_back {
                Shortcut(key: "escape") => app.back()
            }
            if draft.queue_open {
                Shortcut(key: "escape") => draft.queue_open.set(false)
            }
            if draft.playlist_target != "" {
                Shortcut(key: "escape") => draft.playlist_target.set("")
            }
            if app.plugin_consent_pending {
                Shortcut(key: "escape") => app.confirm_plugin_consent()
            }
            if app.source_detail_open {
                Shortcut(key: "escape") => app.close_source_detail()
            }
        }
    }
}

#[component]
pub fn shell_adaptive(
    app: lilt::Client,
    borderless: bool,
    #[session] draft: LiltDraft,
) -> impl View {
    ui! {
        Adaptive(id: root_shell) {
            Layout(size: expanded) {
                if app.page == Page::NowPlaying {
                    Row(gap: 0) {
                        Column(gap: 0) {
                            now_page(app: app, borderless: borderless)
                        }
                        if draft.queue_open { queue_panel(app: app) }
                    }
                } else {
                    Row(gap: 0) {
                        sidebar(app: app)
                        Column(gap: 0) {
                            if borderless { window_titlebar(app: app) }
                            ScrollView(axis: vertical) {
                                Column(gap: 18, padding: 28) {
                                    if app.page == Page::Home { home_page(app: app) }
                                    if app.page == Page::Search { search_page(app: app) }
                                    if app.page == Page::Library { library_page(app: app) }
                                    if app.page == Page::Album { album_detail_page(app: app) }
                                    if app.page == Page::Artist { artist_detail_page(app: app) }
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
            Layout(size: medium) {
                if app.page == Page::NowPlaying {
                    Column(gap: 0) {
                        now_page(app: app, borderless: borderless)
                        if draft.queue_open { queue_sheet(app: app) }
                    }
                } else {
                    medium_shell(app: app, borderless: borderless)
                }
            }
            Layout(size: compact) {
                mobile_shell(app: app)
            }
        }
    }
}

/// First-run per-plugin network consent dialog, modeled on Lazer's plugin
/// permission sheet. Closing saves the switch value; a denied plugin keeps
/// loading offline while its sandbox allow-list stays empty.
#[component]
pub fn plugin_consent_modal(app: lilt::Client) -> impl View {
    ui! {
        Modal(width: 420) {
            Column(gap: 14, padding: 22) {
                Row(gap: 12, align: center) {
                    Stack(variant: icon_tile, width: 42, height: 42) {
                        Column(width: 42, height: 42, align: center, padding_y: 9) {
                            Label(title: app.plugin_consent_name, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                        }
                    }
                    Column(gap: 2) {
                        Text(content: app.plugin_consent_name, style: headline, bold: true)
                        Text(content: app.plugin_consent_meta, style: caption, emphasis: secondary)
                    }
                }
                Divider
                Row(gap: 8, align: center) {
                    Label(title: tr! { "zh-Hans" => "网络访问权限", "en" => "Network access" }, icon: "globe", display: icon, color: accent)
                    Text(content: tr! { "zh-Hans" => "网络访问权限", "en" => "Network access" }, style: body, bold: true)
                }
                Text(content: tr! { "zh-Hans" => "该插件仅限访问以下白名单网络域名：", "en" => "This plugin may only contact these allow-listed hosts:" }, style: caption, emphasis: secondary)
                Stack(variant: note) {
                    Column(gap: 4, padding: 14) {
                        Text(content: app.plugin_consent_hosts, style: body)
                    }
                }
                Column(gap: 8) {
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "允许网络访问", "en" => "Allow network access" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "关闭后该插件无法发起任何 HTTPS 请求；域名白名单仍单独生效。", "en" => "When off this plugin cannot make any HTTPS request; the host allow-list still applies separately." }, style: caption, emphasis: secondary)
                    }
                    Row(gap: 12, align: center) {
                        Text(content: tr! { "zh-Hans" => "此插件允许联网", "en" => "Let this plugin go online" }, style: caption, emphasis: secondary)
                        Spacer
                        Switch(id: plugin_consent_allow, label: tr! { "zh-Hans" => "允许网络访问", "en" => "Allow network access" }, label_hidden: true, checked: app.plugin_consent_allow) => app.set_plugin_consent_allow(app.plugin_consent_allow)
                    }
                }
                Divider
                Row(gap: 8, align: center) {
                    Label(title: tr! { "zh-Hans" => "本地数据存储", "en" => "Local storage" }, icon: "folder", display: icon, color: accent)
                    Text(content: tr! { "zh-Hans" => "本地数据存储", "en" => "Local storage" }, style: body, bold: true)
                }
                if app.plugin_consent_storage {
                    Text(content: tr! { "zh-Hans" => "拥有独立的本地数据存储沙箱（存储于 plugin_data 目录）。", "en" => "Has its own isolated local storage sandbox under plugin_data." }, style: caption, emphasis: secondary)
                } else {
                    Text(content: tr! { "zh-Hans" => "未声明本地存储权限。", "en" => "No local storage permission declared." }, style: caption, emphasis: secondary)
                }
                Button(id: plugin_consent_close, label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, width: fill, prominence: prominent) => app.confirm_plugin_consent()
            }
        }
    }
}

#[component]
pub fn favorite_source_modal(app: lilt::Client) -> impl View {
    ui! {
        Modal(width: 440) {
            Column(gap: 12, padding: 20) {
                Row(gap: 10, align: center) {
                    Label(title: tr! { "zh-Hans" => "来源详情", "en" => "Source details" }, icon: "info.circle", display: icon, color: accent)
                    Text(content: tr! { "zh-Hans" => "来源详情", "en" => "Source details" }, style: headline, bold: true)
                    Spacer
                    IconButton(id: source_detail_close_icon, icon: "xmark", label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, prominence: plain) => app.close_source_detail()
                }
                Divider
                Text(content: app.source_detail_title, style: body, bold: true, lines: 2)
                if app.source_detail_origin != "online" {
                    Stack(variant: note) {
                        Row(gap: 10, padding: 12, align: center) {
                            Label(title: tr! { "zh-Hans" => "本地曲库", "en" => "Local library" }, icon: "folder", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "本地曲库", "en" => "Local library" }, style: body, bold: true)
                                Text(content: app.source_detail_local, style: caption, emphasis: secondary, lines: 2)
                            }
                        }
                    }
                }
                if app.source_detail_origin != "local" {
                    Stack(variant: note) {
                        Row(gap: 10, padding: 12, align: center) {
                            Label(title: tr! { "zh-Hans" => "在线来源", "en" => "Online source" }, icon: "globe", display: icon, color: accent)
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "在线来源", "en" => "Online source" }, style: body, bold: true)
                                Text(content: app.source_detail_online, style: caption, emphasis: secondary, lines: 2)
                            }
                        }
                    }
                }
                if app.source_detail_origin == "both" {
                    Text(content: tr! { "zh-Hans" => "同一首歌已合并为一行，详细来源可在这里查看。", "en" => "The same track is merged into one row; its full origins are shown here." }, style: caption, emphasis: secondary)
                }
                Button(id: source_detail_close, label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, width: fill, prominence: prominent) => app.close_source_detail()
            }
        }
    }
}

#[component]
pub fn add_to_playlist_modal(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Modal(width: 420) {
            Column(gap: 12, padding: 20) {
                Row(gap: 10, align: center) {
                    Label(title: tr! { "zh-Hans" => "加入歌单", "en" => "Add to playlist" }, icon: "music.note.list", display: icon, color: accent)
                    Text(content: tr! { "zh-Hans" => "加入歌单", "en" => "Add to playlist" }, style: headline, bold: true)
                }
                Divider
                if app.has_playlists {
                    Column(gap: 6) {
                        ForEach(items: app.playlists, key: id) |playlist| {
                            Button(id: add_to_playlist_pick, label: playlist.name, width: fill) {
                                Row(gap: 10, padding_x: 6, padding_y: 4, align: center) {
                                    Text(content: playlist.name, style: body, bold: true, lines: 1)
                                    Spacer
                                    Text(content: playlist.count, style: caption, emphasis: secondary)
                                }
                            } => app.add_track_to_playlist(playlist.id, draft.playlist_target)
                        }
                    }
                } else {
                    Text(content: tr! { "zh-Hans" => "还没有歌单，请先到歌单页创建一个。", "en" => "No playlists yet. Create one on the Playlists page first." }, style: body, emphasis: secondary)
                }
                Button(id: add_to_playlist_close, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, width: fill, role: cancel) => draft.playlist_target.set("")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Medium desktop shell (icon rail) and shared navigation rail
// ---------------------------------------------------------------------------

#[component]
pub fn medium_shell(app: lilt::Client, borderless: bool, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 0) {
            Row(gap: 0) {
                nav_rail(app: app)
                Column(gap: 0) {
                    if borderless { window_titlebar(app: app) }
                    if app.page == Page::NowPlaying {
                        now_page(app: app, borderless: borderless)
                    } else {
                        ScrollView(axis: vertical) {
                            Column(gap: 18, padding: 24) {
                                if app.page == Page::Home { home_page(app: app) }
                                if app.page == Page::Search { search_page(app: app) }
                                if app.page == Page::Library { library_page(app: app) }
                                if app.page == Page::Album { album_detail_page(app: app) }
                                if app.page == Page::Artist { artist_detail_page(app: app) }
                                if app.page == Page::Playlists { playlists_page(app: app) }
                                if app.page == Page::PlaylistDetail { playlist_detail_page(app: app) }
                                if app.page == Page::Settings { settings_page(app: app) }
                            }
                        }
                    }
                    if app.page != Page::NowPlaying { player_bar(app: app) }
                }
            }
            if draft.queue_open { queue_sheet(app: app) }
        }
    }
}

#[component]
pub fn nav_rail(app: lilt::Client) -> impl View {
    ui! {
        Stack(variant: side, align: top_leading) {
            Column(gap: 6, padding_x: 12, padding_y: 14, width: 80) {
                Stack(variant: logo, width: 36, height: 36) {
                    Column(width: 36, height: 36, align: center, padding_y: 7) {
                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: body, color: accent, bold: true)
                    }
                }
                Column(gap: 4, padding_y: 10) {
                    if app.page == Page::Home {
                        IconButton(id: nav_home_on, icon: "house", label: tr! { "zh-Hans" => "首页", "en" => "Home" }, variant: nav_on, height: 42, font_size: 18) => app.go(Page::Home)
                    } else {
                        IconButton(id: nav_home, icon: "house", label: tr! { "zh-Hans" => "首页", "en" => "Home" }, variant: nav, height: 42, font_size: 18) => app.go(Page::Home)
                    }
                    if app.page == Page::Search {
                        IconButton(id: nav_search_on, icon: "magnifyingglass", label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, variant: nav_on, height: 42, font_size: 18) => app.go(Page::Search)
                    } else {
                        IconButton(id: nav_search, icon: "magnifyingglass", label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, variant: nav, height: 42, font_size: 18) => app.go(Page::Search)
                    }
                    if app.page == Page::Library && app.library_tab == LibraryTab::Tracks {
                        IconButton(id: nav_library_on, icon: "music.note.list", label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, variant: nav_on, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Tracks)
                    } else {
                        IconButton(id: nav_library, icon: "music.note.list", label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, variant: nav, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Tracks)
                    }
                    if app.page == Page::Library && app.library_tab == LibraryTab::Favorites {
                        IconButton(id: nav_favorites_on, icon: "heart", label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, variant: nav_on, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Favorites)
                    } else {
                        IconButton(id: nav_favorites, icon: "heart", label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, variant: nav, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Favorites)
                    }
                    if (app.page == Page::Library && app.library_tab == LibraryTab::Albums) || app.page == Page::Album {
                        IconButton(id: nav_albums_on, icon: "square.grid.2x2", label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: nav_on, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Albums)
                    } else {
                        IconButton(id: nav_albums, icon: "square.grid.2x2", label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: nav, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Albums)
                    }
                    if (app.page == Page::Library && app.library_tab == LibraryTab::Artists) || app.page == Page::Artist {
                        IconButton(id: nav_artists_on, icon: "person.crop.circle", label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: nav_on, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Artists)
                    } else {
                        IconButton(id: nav_artists, icon: "person.crop.circle", label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: nav, height: 42, font_size: 18) => app.set_library_tab(LibraryTab::Artists)
                    }
                    if app.page == Page::NowPlaying {
                        IconButton(id: nav_now_on, icon: "play.rectangle", label: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, variant: nav_on, height: 42, font_size: 18) => app.go(Page::NowPlaying)
                    } else {
                        IconButton(id: nav_now, icon: "play.rectangle", label: tr! { "zh-Hans" => "正在播放", "en" => "Now Playing" }, variant: nav, height: 42, font_size: 18) => app.go(Page::NowPlaying)
                    }
                    if app.page == Page::Playlists || app.page == Page::PlaylistDetail {
                        IconButton(id: nav_playlists_on, icon: "list.bullet", label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, variant: nav_on, height: 42, font_size: 18) => app.go(Page::Playlists)
                    } else {
                        IconButton(id: nav_playlists, icon: "list.bullet", label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, variant: nav, height: 42, font_size: 18) => app.go(Page::Playlists)
                    }
                }
                Spacer
                if app.page == Page::Settings {
                    IconButton(id: nav_settings_on, icon: "gearshape", label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, variant: nav_on, height: 42, font_size: 18) => app.go(Page::Settings)
                } else {
                    IconButton(id: nav_settings, icon: "gearshape", label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, variant: nav, height: 42, font_size: 18) => app.go(Page::Settings)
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
                Row(gap: 8, align: center, padding_x: 4, padding_y: 8) {
                    Text(content: tr! { "zh-Hans" => "Sulafat", "en" => "Sulafat" }, style: title, font_size: 30, bold: true)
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
                    if app.page == Page::Library && app.library_tab == LibraryTab::Tracks {
                        Button(id: nav_library_on, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon)
                                Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Tracks)
                    } else {
                        Button(id: nav_library, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon)
                                Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Tracks)
                    }
                    if app.page == Page::Library && app.library_tab == LibraryTab::Favorites {
                        Button(id: nav_favorites_on, label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, icon: "heart", display: icon)
                                Text(content: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Favorites)
                    } else {
                        Button(id: nav_favorites, label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, icon: "heart", display: icon)
                                Text(content: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Favorites)
                    }
                    if (app.page == Page::Library && app.library_tab == LibraryTab::Albums) || app.page == Page::Album {
                        Button(id: nav_albums_on, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, icon: "square.grid.2x2", display: icon)
                                Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Albums)
                    } else {
                        Button(id: nav_albums, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, icon: "square.grid.2x2", display: icon)
                                Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Albums)
                    }
                    if (app.page == Page::Library && app.library_tab == LibraryTab::Artists) || app.page == Page::Artist {
                        Button(id: nav_artists_on, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, width: fill, variant: nav_on) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, icon: "person.crop.circle", display: icon)
                                Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Artists)
                    } else {
                        Button(id: nav_artists, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, width: fill, variant: nav) {
                            Row(gap: 10, align: center) {
                                Label(title: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, icon: "person.crop.circle", display: icon)
                                Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: body)
                            }
                        } => app.set_library_tab(LibraryTab::Artists)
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
// Phone shell (compact: portrait phones and narrow windows)
// ---------------------------------------------------------------------------

/// The touch layout: scrolling page content above a mini player strip and a
/// five-tab bar. The queue opens as a bottom sheet instead of the side drawer.
#[component]
pub fn mobile_shell(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 0) {
            if app.page == Page::NowPlaying {
                now_page(app: app, borderless: false)
            } else {
                ScrollView(axis: vertical) {
                    Column(gap: 16, padding_x: 20, padding_y: 8) {
                        if app.page == Page::Home { home_page(app: app) }
                        if app.page == Page::Search { search_page(app: app) }
                        if app.page == Page::Library { library_page(app: app) }
                        if app.page == Page::Album { album_detail_page(app: app) }
                        if app.page == Page::Artist { artist_detail_page(app: app) }
                        if app.page == Page::Playlists { playlists_page(app: app) }
                        if app.page == Page::PlaylistDetail { playlist_detail_page(app: app) }
                        if app.page == Page::Settings { settings_page(app: app) }
                    }
                }
            }
            if app.page != Page::NowPlaying {
                Column(gap: 0) {
                    Divider
                    mini_bar(app: app)
                    Divider
                    tab_bar(app: app)
                }
            } else if !app.has_current {
                Column(gap: 0) {
                    Divider
                    tab_bar(app: app)
                }
            }
            if draft.queue_open { queue_sheet(app: app) }
        }
    }
}

#[component]
pub fn tab_bar(app: lilt::Client) -> impl View {
    ui! {
        Stack(variant: mobdock) {
            Row(gap: 0, padding_x: 6, padding_y: 2, align: center) {
                if app.page == Page::Home {
                    Button(id: tab_home_on, label: tr! { "zh-Hans" => "首页", "en" => "Home" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill_on, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "首页", "en" => "Home" }, icon: "house", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "首页", "en" => "Home" }, style: caption, font_size: 11, color: accent, bold: true)
                        }
                    } => app.go(Page::Home)
                } else {
                    Button(id: tab_home, label: tr! { "zh-Hans" => "首页", "en" => "Home" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "首页", "en" => "Home" }, icon: "house", display: icon)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "首页", "en" => "Home" }, style: caption, font_size: 11, emphasis: secondary)
                        }
                    } => app.go(Page::Home)
                }
                if app.page == Page::Search {
                    Button(id: tab_search_on, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill_on, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: caption, font_size: 11, color: accent, bold: true)
                        }
                    } => app.go(Page::Search)
                } else {
                    Button(id: tab_search, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", display: icon)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: caption, font_size: 11, emphasis: secondary)
                        }
                    } => app.go(Page::Search)
                }
                if app.page == Page::Library || app.page == Page::Album || app.page == Page::Artist {
                    Button(id: tab_library_on, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill_on, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: caption, font_size: 11, color: accent, bold: true)
                        }
                    } => app.go(Page::Library)
                } else {
                    Button(id: tab_library, label: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, icon: "music.note.list", display: icon)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: caption, font_size: 11, emphasis: secondary)
                        }
                    } => app.go(Page::Library)
                }
                if app.page == Page::Playlists || app.page == Page::PlaylistDetail {
                    Button(id: tab_playlists_on, label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill_on, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, icon: "list.bullet", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: caption, font_size: 11, color: accent, bold: true)
                        }
                    } => app.go(Page::Playlists)
                } else {
                    Button(id: tab_playlists, label: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, icon: "list.bullet", display: icon)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: caption, font_size: 11, emphasis: secondary)
                        }
                    } => app.go(Page::Playlists)
                }
                if app.page == Page::Settings {
                    Button(id: tab_settings_on, label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill_on, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "设置", "en" => "Settings" }, icon: "gearshape", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "设置", "en" => "Settings" }, style: caption, font_size: 11, color: accent, bold: true)
                        }
                    } => app.go(Page::Settings)
                } else {
                    Button(id: tab_settings, label: tr! { "zh-Hans" => "设置", "en" => "Settings" }, width: fill, variant: tab) {
                        Column(gap: 2, align: center, padding_y: 4) {
                            Stack(variant: tabpill, width: 50, height: 29) {
                                Column(width: 50, height: 29, align: center, padding_y: 3) {
                                    Label(title: tr! { "zh-Hans" => "设置", "en" => "Settings" }, icon: "gearshape", display: icon)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "设置", "en" => "Settings" }, style: caption, font_size: 11, emphasis: secondary)
                        }
                    } => app.go(Page::Settings)
                }
            }
        }
    }
}

/// The persistent strip above the tab bar: tap the artwork to reach the
/// now-playing stage, controls stay reachable from every page.
#[component]
pub fn mini_bar(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: mobmini) {
            Row(gap: 8, padding_x: 14, padding_y: 9, align: center) {
                if app.has_current {
                    Button(id: mini_open_now, label: tr! { "zh-Hans" => "打开正在播放页：{title}", "en" => "Open now playing: {title}"; title: app.current_title }, variant: trackbtn, width: fill) {
                        Row(gap: 10, align: center) {
                            if app.has_cover {
                                Image(source: app.cover, label: app.current_album, width: 42, height: 42, fit: cover, corner: 10)
                            } else {
                                Stack(variant: thumb_ph, width: 42, height: 42) {
                                    Column(width: 42, height: 42, align: center, padding_y: 10) {
                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent, bold: true)
                                    }
                                }
                            }
                            Column(gap: 1) {
                                Text(content: app.current_title, style: body, bold: true, lines: 1)
                                Text(content: app.current_artist, style: caption, emphasis: secondary, lines: 1)
                            }
                        }
                    } => app.go(Page::NowPlaying)
                } else {
                    Button(id: mini_open_library, label: tr! { "zh-Hans" => "打开音乐库开始播放", "en" => "Open the library to play" }, variant: trackbtn, width: fill) {
                        Row(gap: 10, align: center) {
                            Stack(variant: thumb_ph, width: 42, height: 42) {
                                Column(width: 42, height: 42, align: center, padding_y: 10) {
                                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent, bold: true)
                                }
                            }
                            Column(gap: 1) {
                                Text(content: tr! { "zh-Hans" => "尚未播放", "en" => "Nothing playing" }, style: body, bold: true, lines: 1)
                                Text(content: tr! { "zh-Hans" => "从曲库选一首开始", "en" => "Pick a song from the library" }, style: caption, emphasis: secondary, lines: 1)
                            }
                        }
                    } => app.go(Page::Library)
                }
                if app.playing {
                    IconButton(id: mini_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 36, font_size: 14) => app.toggle_pause()
                } else {
                    IconButton(id: mini_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 36, font_size: 14) => app.toggle_pause()
                }
                IconButton(id: mini_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain) => app.next_track()
                IconButton(id: mini_queue, icon: "list.bullet", label: tr! { "zh-Hans" => "打开播放队列", "en" => "Open the playback queue" }, prominence: plain) => draft.queue_open.toggle()
            }
        }
    }
}

/// The phone queue: a native bottom sheet with the same rows and commands as
/// the desktop drawer. Dismissing (scrim tap or system back) closes it.
#[component]
pub fn queue_sheet(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        BottomSheet(detents: large, drag_indicator: true) {
            Column(gap: 10, padding_x: 16, padding_y: 10) {
                Row(gap: 8, align: center) {
                    Column(gap: 1) {
                        Text(content: tr! { "zh-Hans" => "接下来播放", "en" => "QUEUE" }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "播放队列", "en" => "Play queue" }, style: headline, bold: true)
                    }
                    Spacer
                    Text(content: app.queue_count, style: caption, emphasis: secondary)
                    IconButton(id: queue_sheet_close, icon: "chevron.down", label: tr! { "zh-Hans" => "收起播放队列", "en" => "Collapse the queue" }, prominence: plain) => draft.queue_open.set(false)
                }
                Row(gap: 6, align: center) {
                    Text(content: tr! { "zh-Hans" => "排序", "en" => "Sort by" }, style: caption, emphasis: secondary)
                    Button(id: queue_sort_title, label: tr! { "zh-Hans" => "歌曲名", "en" => "Title" }) => app.sort_queue(SortKey::Title)
                    Button(id: queue_sort_artist, label: tr! { "zh-Hans" => "歌手名", "en" => "Artist" }) => app.sort_queue(SortKey::Artist)
                }
                Divider
                if app.has_queue {
                    Stack(height: 340) {
                        ScrollView(axis: vertical) {
                            Reorderable(
                                id: queue_list,
                                label: tr! { "zh-Hans" => "播放队列", "en" => "Play queue" },
                                items: app.queue_rows,
                                key: id,
                                move_from: draft.queue_from,
                                move_to: draft.queue_to,
                                move_buttons: false
                            ) |row| {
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
                                    IconButton(id: queue_remove, icon: "minus", label: tr! { "zh-Hans" => "从队列移除", "en" => "Remove from queue" }, prominence: plain) => app.remove_queue_at(row.position)
                                }
                            } => app.reorder_queue_page(draft.queue_from, draft.queue_to)
                        }
                    }
                    Row(gap: 8, align: center) {
                        Button(id: queue_prev_page, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.queue_has_prev) => app.queue_previous_page()
                        Text(content: app.queue_page_label, style: caption, emphasis: secondary)
                        Button(id: queue_next_page, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.queue_has_next) => app.queue_next_page()
                    }
                } else {
                    Column(gap: 6, padding_y: 18) {
                        Text(content: tr! { "zh-Hans" => "播放队列是空的", "en" => "The queue is empty" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "从曲库点一首歌，当前列表会加入这里，之后可以拖拽调整顺序、排序或移除。", "en" => "Start a song from the library; the list is added here and can be dragged, sorted or removed." }, style: caption, emphasis: secondary)
                    }
                }
            }
        } => draft.queue_open.set(false)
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
                if window.compact {
                    Text(content: tr! { "zh-Hans" => "首页", "en" => "Home" }, style: title, bold: true)
                } else {
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "SULAFAT · LYRA" }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "发现音乐", "en" => "Discover" }, style: title, bold: true)
                    }
                }
                Spacer
                if app.scanning {
                    Row(gap: 6, align: center) {
                        Label(title: tr! { "zh-Hans" => "正在扫描", "en" => "Scanning" }, icon: "arrow.triangle.2.circlepath", display: icon, color: accent)
                        if !window.compact {
                            Text(content: tr! { "zh-Hans" => "正在扫描音乐文件夹…", "en" => "Scanning your music folder…" }, style: caption, color: accent)
                        }
                    }
                }
                if window.compact {
                    IconButton(id: home_rescan_compact, icon: "arrow.clockwise", label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, prominence: plain, enabled: !app.scanning) => app.rescan()
                } else {
                    Button(id: home_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", enabled: !app.scanning) => app.rescan()
                }
            }
            // Deterministic daily album recommendations, presented as four
            // cover-collage cards. Clicking a card plays that whole group.
            Row(gap: 10, align: center) {
                Column(gap: 1) {
                    Text(content: tr! { "zh-Hans" => "每日推荐", "en" => "Daily picks" }, style: headline, bold: true)
                    if !window.compact {
                        Text(content: tr! { "zh-Hans" => "按本地播放习惯从曲库选出 8 张专辑，每天自动轮换", "en" => "Eight local albums chosen from your listening habits and rotated each day" }, style: caption, emphasis: secondary)
                    }
                }
                Spacer
                Text(content: app.recommend_date, style: caption, emphasis: secondary)
            }
            if app.has_recommendations {
                Adaptive(id: daily_picks) {
                    Layout(size: compact) {
                    Grid(min_width: 160, gap: 12) {
                        if app.has_rec_recent {
                            Button(id: rec_play_recent, label: tr! { "zh-Hans" => "播放近期常听推荐", "en" => "Play recently played picks" }, variant: rectile, width: fill) {
                                Column(gap: 0) {
                                    Grid(min_width: 38, gap: 2) {
                                        ForEach(items: app.recommend_recent, key: id) |album| {
                                            if album.has_cover {
                                                Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover)
                                            } else {
                                                Stack(variant: cover_well) {
                                                    Row(gap: 0, align: center) {
                                                        Column(height: 42, align: center, padding_y: 10) {
                                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent)
                                                        }
                                                        Spacer
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Row(gap: 8, padding: 10, align: center) {
                                        Text(content: tr! { "zh-Hans" => "近期常听", "en" => "Recently played" }, style: body, bold: true, lines: 1)
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                }
                            } => app.play_recommendation_group("recent")
                        }
                        if app.has_rec_rediscover {
                            Button(id: rec_play_rediscover, label: tr! { "zh-Hans" => "播放重温经典推荐", "en" => "Play rediscover picks" }, variant: rectile, width: fill) {
                                Column(gap: 0) {
                                    Grid(min_width: 38, gap: 2) {
                                        ForEach(items: app.recommend_rediscover, key: id) |album| {
                                            if album.has_cover {
                                                Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover)
                                            } else {
                                                Stack(variant: cover_well) {
                                                    Row(gap: 0, align: center) {
                                                        Column(height: 42, align: center, padding_y: 10) {
                                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent)
                                                        }
                                                        Spacer
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Row(gap: 8, padding: 10, align: center) {
                                        Text(content: tr! { "zh-Hans" => "重温经典", "en" => "Rediscover" }, style: body, bold: true, lines: 1)
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                }
                            } => app.play_recommendation_group("rediscover")
                        }
                        if app.has_rec_favorite {
                            Button(id: rec_play_favorite, label: tr! { "zh-Hans" => "播放你的收藏推荐", "en" => "Play favorites picks" }, variant: rectile, width: fill) {
                                Column(gap: 0) {
                                    Grid(min_width: 38, gap: 2) {
                                        ForEach(items: app.recommend_favorite, key: id) |album| {
                                            if album.has_cover {
                                                Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover)
                                            } else {
                                                Stack(variant: cover_well) {
                                                    Row(gap: 0, align: center) {
                                                        Column(height: 42, align: center, padding_y: 10) {
                                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent)
                                                        }
                                                        Spacer
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Row(gap: 8, padding: 10, align: center) {
                                        Text(content: tr! { "zh-Hans" => "你的收藏", "en" => "Your favorites" }, style: body, bold: true, lines: 1)
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                }
                            } => app.play_recommendation_group("favorite")
                        }
                        if app.has_rec_explore {
                            Button(id: rec_play_explore, label: tr! { "zh-Hans" => "播放探索发现推荐", "en" => "Play explore picks" }, variant: rectile, width: fill) {
                                Column(gap: 0) {
                                    Grid(min_width: 38, gap: 2) {
                                        ForEach(items: app.recommend_explore, key: id) |album| {
                                            if album.has_cover {
                                                Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover)
                                            } else {
                                                Stack(variant: cover_well) {
                                                    Row(gap: 0, align: center) {
                                                        Column(height: 42, align: center, padding_y: 10) {
                                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: caption, color: accent)
                                                        }
                                                        Spacer
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Row(gap: 8, padding: 10, align: center) {
                                        Text(content: tr! { "zh-Hans" => "探索发现", "en" => "Explore" }, style: body, bold: true, lines: 1)
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                }
                            } => app.play_recommendation_group("explore")
                        }
                    }
                    }
                    Layout(size: expanded) {
                    Grid(min_width: 250, gap: 16) {
                    if app.has_rec_recent {
                        Button(id: rec_play_recent, label: tr! { "zh-Hans" => "播放近期常听推荐", "en" => "Play recently played picks" }, variant: rectile, width: fill) {
                            Column(gap: 0) {
                                Grid(min_width: 100, gap: 2) {
                                    ForEach(items: app.recommend_recent, key: id) |album| {
                                        if album.has_cover {
                                            Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover, corner: 14)
                                        } else {
                                            Stack(variant: cover_well) {
                                                Row(gap: 0, align: center) {
                                                    Column(height: 118, align: center, gap: 4, padding_y: 30) {
                                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title, color: accent, font_size: 34)
                                                        Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                                    }
                                                    Spacer
                                                }
                                            }
                                        }
                                    }
                                }
                                Column(gap: 3, padding: 12) {
                                    Row(gap: 8, align: center) {
                                        Column(gap: 0) {
                                            Text(content: tr! { "zh-Hans" => "近期常听", "en" => "Recently played" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "根据近期播放行为", "en" => "Based on recent listening" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                    ForEach(items: app.recommend_recent, key: id) |album| {
                                        Row(gap: 8, align: center) {
                                            Text(content: album.title, style: caption, emphasis: secondary, lines: 1)
                                            Spacer
                                            Text(content: album.reason, style: caption, color: accent, lines: 1)
                                        }
                                    }
                                }
                            }
                        } => app.play_recommendation_group("recent")
                    }
                    if app.has_rec_rediscover {
                        Button(id: rec_play_rediscover, label: tr! { "zh-Hans" => "播放重温经典推荐", "en" => "Play rediscover picks" }, variant: rectile, width: fill) {
                            Column(gap: 0) {
                                Grid(min_width: 100, gap: 2) {
                                    ForEach(items: app.recommend_rediscover, key: id) |album| {
                                        if album.has_cover {
                                            Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover, corner: 14)
                                        } else {
                                            Stack(variant: cover_well) {
                                                Row(gap: 0, align: center) {
                                                    Column(height: 118, align: center, gap: 4, padding_y: 30) {
                                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title, color: accent, font_size: 34)
                                                        Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                                    }
                                                    Spacer
                                                }
                                            }
                                        }
                                    }
                                }
                                Column(gap: 3, padding: 12) {
                                    Row(gap: 8, align: center) {
                                        Column(gap: 0) {
                                            Text(content: tr! { "zh-Hans" => "重温经典", "en" => "Rediscover" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "较长时间没有播放", "en" => "Not played for a while" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                    ForEach(items: app.recommend_rediscover, key: id) |album| {
                                        Row(gap: 8, align: center) {
                                            Text(content: album.title, style: caption, emphasis: secondary, lines: 1)
                                            Spacer
                                            Text(content: album.reason, style: caption, color: accent, lines: 1)
                                        }
                                    }
                                }
                            }
                        } => app.play_recommendation_group("rediscover")
                    }
                    if app.has_rec_favorite {
                        Button(id: rec_play_favorite, label: tr! { "zh-Hans" => "播放你的收藏推荐", "en" => "Play favorites picks" }, variant: rectile, width: fill) {
                            Column(gap: 0) {
                                Grid(min_width: 100, gap: 2) {
                                    ForEach(items: app.recommend_favorite, key: id) |album| {
                                        if album.has_cover {
                                            Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover, corner: 14)
                                        } else {
                                            Stack(variant: cover_well) {
                                                Row(gap: 0, align: center) {
                                                    Column(height: 118, align: center, gap: 4, padding_y: 30) {
                                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title, color: accent, font_size: 34)
                                                        Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                                    }
                                                    Spacer
                                                }
                                            }
                                        }
                                    }
                                }
                                Column(gap: 3, padding: 12) {
                                    Row(gap: 8, align: center) {
                                        Column(gap: 0) {
                                            Text(content: tr! { "zh-Hans" => "你的收藏", "en" => "Your favorites" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "收藏及高完成度专辑", "en" => "Favorites and fully-heard albums" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                    ForEach(items: app.recommend_favorite, key: id) |album| {
                                        Row(gap: 8, align: center) {
                                            Text(content: album.title, style: caption, emphasis: secondary, lines: 1)
                                            Spacer
                                            Text(content: album.reason, style: caption, color: accent, lines: 1)
                                        }
                                    }
                                }
                            }
                        } => app.play_recommendation_group("favorite")
                    }
                    if app.has_rec_explore {
                        Button(id: rec_play_explore, label: tr! { "zh-Hans" => "播放探索发现推荐", "en" => "Play explore picks" }, variant: rectile, width: fill) {
                            Column(gap: 0) {
                                Grid(min_width: 100, gap: 2) {
                                    ForEach(items: app.recommend_explore, key: id) |album| {
                                        if album.has_cover {
                                            Image(source: album.cover, label: album.title, aspect: 1.0, fit: cover, corner: 14)
                                        } else {
                                            Stack(variant: cover_well) {
                                                Row(gap: 0, align: center) {
                                                    Column(height: 118, align: center, gap: 4, padding_y: 30) {
                                                        Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title, color: accent, font_size: 34)
                                                        Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                                    }
                                                    Spacer
                                                }
                                            }
                                        }
                                    }
                                }
                                Column(gap: 3, padding: 12) {
                                    Row(gap: 8, align: center) {
                                        Column(gap: 0) {
                                            Text(content: tr! { "zh-Hans" => "探索发现", "en" => "Explore" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "较少播放或尚未探索", "en" => "Rarely played or unexplored" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Label(title: tr! { "zh-Hans" => "播放这组", "en" => "Play group" }, icon: "play.fill", display: icon, color: accent)
                                    }
                                    ForEach(items: app.recommend_explore, key: id) |album| {
                                        Row(gap: 8, align: center) {
                                            Text(content: album.title, style: caption, emphasis: secondary, lines: 1)
                                            Spacer
                                            Text(content: album.reason, style: caption, color: accent, lines: 1)
                                        }
                                    }
                                }
                            }
                        } => app.play_recommendation_group("explore")
                    }
                    }
                }
                }
            } else {
                Stack(variant: note) {
                    Column(gap: 4, padding: 14) {
                        Text(content: tr! { "zh-Hans" => "扫描本地曲库后，这里会按听歌习惯每天推荐 8 张专辑", "en" => "Eight daily album picks appear here after your local library is scanned" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "推荐只使用本地播放统计与曝光记录，按本地日期每天轮换，不上传、不依赖账户。", "en" => "Picks use only local play stats and exposure history, rotate by local date, and never upload or require an account." }, style: caption, emphasis: secondary)
                    }
                }
            }
            // Recently played
            Row(gap: 10, align: center) {
                Column(gap: 1) {
                    Text(content: tr! { "zh-Hans" => "最近播放", "en" => "Recently played" }, style: headline, bold: true)
                    if !window.compact {
                        Text(content: tr! { "zh-Hans" => "回到刚才听过的歌曲", "en" => "Jump back into what you were listening to" }, style: caption, emphasis: secondary)
                    }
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
                        Text(content: tr! { "zh-Hans" => "在曲库或今日推荐中播放专辑，这里会记住你听过的曲目。", "en" => "Play an album from the library or today's picks and it will show up here." }, style: caption, emphasis: secondary)
                    }
                }
            }
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local albums" }, style: headline, bold: true)
                Spacer
                Text(content: app.library_count, style: caption, emphasis: secondary)
            }
            if app.has_albums {
                Grid(min_width: if window.compact { 140 } else { 190 }, gap: if window.compact { 14 } else { 16 }) {
                    ForEach(items: app.albums, key: id) |album| {
                        album_card(app: app, album: album)
                    }
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 8, padding: 24) {
                        Text(content: tr! { "zh-Hans" => "还没有本地专辑", "en" => "No local albums yet" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "把音乐放进媒体库文件夹后点“重新扫描”，或到设置里选择文件夹。", "en" => "Add music to your library folder and rescan, or choose a folder in Settings." }, style: body, emphasis: secondary)
                        Row(gap: 8, align: center) {
                            Button(id: empty_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", prominence: prominent, enabled: !app.scanning) => app.rescan()
                            Button(id: empty_settings, label: tr! { "zh-Hans" => "打开设置", "en" => "Open settings" }, icon: "gearshape") => app.go(Page::Settings)
                        }
                    }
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
                                    if album.online {
                                        Text(content: album.source, style: caption, emphasis: secondary, lines: 1)
                                    } else {
                                        Text(content: tr! { "zh-Hans" => "本地专辑", "en" => "Local album" }, style: caption, emphasis: secondary)
                                    }
                                }
                                Spacer
                            }
                        }
                    }
                }
            } => app.open_album(album.id)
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
            if window.compact {
                Column(gap: 6, padding: 10, align: center) {
                    if artist.has_cover {
                        Image(source: artist.cover, label: artist.name, width: 64, height: 64, fit: cover, corner: 32)
                    } else {
                        Stack(variant: thumb_ph, width: 64, height: 64) {
                            Column(width: 64, height: 64, align: center, padding_y: 18) {
                                Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: body, color: accent, bold: true)
                            }
                        }
                    }
                    Text(content: artist.name, style: body, bold: true, lines: 1)
                    Text(content: artist.count, style: caption, emphasis: secondary)
                }
            } else {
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
                if !window.compact {
                    Text(content: artist.album_count, style: caption, emphasis: secondary)
                }
            }
            }
        } => app.open_artist(artist.name)
    }
}

#[component]
pub fn recent_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Button(id: play_recent, label: track.title, variant: trackbtn, width: fill) {
            Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                Column(width: 34) {
                    if track.id == app.current_id {
                        Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, icon: "speaker.wave.2", display: icon, color: accent)
                    } else {
                        Text(content: track.index, style: caption, emphasis: secondary)
                    }
                }
                Stack(variant: song_title) {
                    if !(window.expanded || window.large) {
                        Column(gap: 1) {
                            if track.id == app.current_id {
                                Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                            } else {
                                Text(content: track.title, style: body, bold: true, lines: 1)
                            }
                            Text(content: track.artist, style: caption, emphasis: secondary, lines: 1)
                        }
                    } else {
                        Column(width: 380) {
                            if track.id == app.current_id {
                                Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                            } else {
                                Text(content: track.title, style: body, bold: true, lines: 1)
                            }
                        }
                    }
                }
                if (window.expanded || window.large) {
                    Column(width: 220) {
                        Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                    }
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
            Adaptive(id: library_header) {
                Layout(size: expanded) {
                    Row(gap: 12, align: center) {
                        Column(gap: 2) {
                            Text(content: tr! { "zh-Hans" => "本地曲库", "en" => "LIBRARY" }, style: caption, emphasis: secondary)
                            Text(content: app.library_tab, style: title, bold: true)
                        }
                        Spacer
                        Button(id: lib_play_all, label: tr! { "zh-Hans" => "播放当前列表", "en" => "Play this list" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                        Button(id: lib_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", variant: ghost, enabled: !app.scanning) => app.rescan()
                    }
                }
                Layout(size: compact) {
                    Column(gap: 10) {
                        Column(gap: 2) {
                            Text(content: tr! { "zh-Hans" => "音乐库", "en" => "Library" }, style: title, bold: true)
                            if app.status != "" {
                                Text(content: app.status, style: caption, emphasis: secondary, lines: 2)
                            }
                        }
                        Row(gap: 8, align: center) {
                            Button(id: lib_play_all, label: tr! { "zh-Hans" => "播放当前列表", "en" => "Play this list" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                            Button(id: lib_rescan, label: tr! { "zh-Hans" => "重新扫描", "en" => "Rescan" }, icon: "arrow.clockwise", variant: ghost, enabled: !app.scanning) => app.rescan()
                            Spacer
                        }
                    }
                }
            }
            if window.compact {
                Flow(gap: 8) {
                    if app.library_tab == LibraryTab::Tracks {
                        Button(id: lib_tab_tracks_on, label: tr! { "zh-Hans" => "本地音乐", "en" => "Local music" }, variant: mobchip_on) {
                            Text(content: tr! { "zh-Hans" => "本地音乐", "en" => "Local music" }, style: caption, bold: true)
                        } => app.set_library_tab(LibraryTab::Tracks)
                    } else {
                        Button(id: lib_tab_tracks, label: tr! { "zh-Hans" => "本地音乐", "en" => "Local music" }, variant: mobchip) {
                            Text(content: tr! { "zh-Hans" => "本地音乐", "en" => "Local music" }, style: caption)
                        } => app.set_library_tab(LibraryTab::Tracks)
                    }
                    if app.library_tab == LibraryTab::Favorites {
                        Button(id: lib_tab_favorites_on, label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, variant: mobchip_on) {
                            Text(content: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, style: caption, bold: true)
                        } => app.set_library_tab(LibraryTab::Favorites)
                    } else {
                        Button(id: lib_tab_favorites, label: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, variant: mobchip) {
                            Text(content: tr! { "zh-Hans" => "我喜欢", "en" => "Favorites" }, style: caption)
                        } => app.set_library_tab(LibraryTab::Favorites)
                    }
                    if app.library_tab == LibraryTab::Albums {
                        Button(id: lib_tab_albums_on, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: mobchip_on) {
                            Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: caption, bold: true)
                        } => app.set_library_tab(LibraryTab::Albums)
                    } else {
                        Button(id: lib_tab_albums, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: mobchip) {
                            Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: caption)
                        } => app.set_library_tab(LibraryTab::Albums)
                    }
                    if app.library_tab == LibraryTab::Artists {
                        Button(id: lib_tab_artists_on, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: mobchip_on) {
                            Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: caption, bold: true)
                        } => app.set_library_tab(LibraryTab::Artists)
                    } else {
                        Button(id: lib_tab_artists, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: mobchip) {
                            Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: caption)
                        } => app.set_library_tab(LibraryTab::Artists)
                    }
                }
            }
            Adaptive(id: library_list_toolbar) {
                Layout(size: expanded) {
                    Row(gap: 10, align: center) {
                        Text(content: app.status, style: caption, emphasis: secondary)
                        Spacer
                        Text(content: tr! { "zh-Hans" => "排序方式", "en" => "Sort by" }, style: caption, emphasis: secondary)
                        Picker(id: library_sort, label: tr! { "zh-Hans" => "排序方式", "en" => "Sort by" }, selected: app.sort_key, style: menu, shape: capsule, height: 32, label_hidden: true) => app.set_sort(app.sort_key)
                    }
                }
                Layout(size: compact) {
                    Row(gap: 8, align: center) {
                        Spacer
                        Picker(id: library_sort, label: tr! { "zh-Hans" => "排序方式", "en" => "Sort by" }, selected: app.sort_key, style: menu, shape: capsule, height: 32, label_hidden: true) => app.set_sort(app.sort_key)
                    }
                }
            }
            if app.feedback != "" {
                Text(content: app.feedback, style: caption, emphasis: secondary)
            }
            if app.library_tab == LibraryTab::Tracks || app.library_tab == LibraryTab::Favorites {
                if app.has_tracks {
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            if !window.compact {
                            Row(gap: 12, padding_x: 16, padding_y: 10, align: center) {
                                Column(width: 34) {
                                    Text(content: tr! { "zh-Hans" => "#", "en" => "#" }, style: caption, emphasis: secondary)
                                }
                                if !(window.expanded || window.large) {
                                    Column {
                                        Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                } else {
                                    Column(width: 200) {
                                        Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                                    }
                                    Column(width: 140) {
                                        Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, emphasis: secondary)
                                    }
                                    Column(width: 150) {
                                        Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                    if app.library_tab == LibraryTab::Favorites {
                                        Column(width: 62) {
                                            Text(content: tr! { "zh-Hans" => "来源", "en" => "Source" }, style: caption, emphasis: secondary)
                                        }
                                    }
                                    Column(width: 52) {
                                        Text(content: tr! { "zh-Hans" => "时长", "en" => "Time" }, style: caption, emphasis: secondary)
                                    }
                                    if app.library_tab == LibraryTab::Favorites {
                                        Column(width: 70) {
                                            Text(content: tr! { "zh-Hans" => "", "en" => "" }, style: caption)
                                        }
                                    }
                                }
                            }
                            Divider
                            }
                            ForEach(items: app.tracks, key: id) |track| {
                                track_row(app: app, track: track)
                            }
                        }
                    }
                } else {
                    Stack(variant: panel) {
                        Column(gap: 8, padding: 28, align: center) {
                            Text(content: tr! { "zh-Hans" => "这里还没有歌曲", "en" => "No songs here yet" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "点红心即可收藏本地歌曲；启用并登录 Lua 在线曲库后，在线喜欢也会出现在这里。", "en" => "Use the heart to favorite local songs; online likes also appear here after enabling and signing in to a Lua online library." }, style: body, emphasis: secondary)
                            Button(id: lib_go_settings, label: tr! { "zh-Hans" => "打开设置", "en" => "Open settings" }, icon: "gearshape") => app.go(Page::Settings)
                        }
                    }
                }
                if !window.compact || app.has_prev || app.has_next {
                    Row(gap: 10, align: center) {
                        Button(id: lib_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                        Text(content: app.page_label, style: caption, emphasis: secondary)
                        Button(id: lib_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                        Spacer
                        if !window.compact {
                            Text(content: tr! { "zh-Hans" => "点选一行即可从这首歌开始播放当前列表", "en" => "Click a row to play the list from that song" }, style: caption, emphasis: secondary)
                        }
                    }
                }
            }
            if app.library_tab == LibraryTab::Albums {
                if app.has_albums {
                    Column(gap: 12) {
                        Grid(min_width: if window.compact { 140 } else { 190 }, gap: if window.compact { 14 } else { 16 }) {
                            ForEach(items: app.albums, key: id) |album| {
                                album_card(app: app, album: album)
                            }
                        }
                        if !window.compact || app.has_prev || app.has_next {
                            Row(gap: 10, align: center) {
                                Button(id: lib_albums_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                                Text(content: app.page_label, style: caption, emphasis: secondary)
                                Button(id: lib_albums_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                            }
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
                    Column(gap: 12) {
                        Grid(min_width: if window.compact { 160 } else { 260 }, gap: if window.compact { 14 } else { 12 }) {
                            ForEach(items: app.artists, key: id) |artist| {
                                artist_card(app: app, artist: artist)
                            }
                        }
                        if !window.compact || app.has_prev || app.has_next {
                            Row(gap: 10, align: center) {
                                Button(id: lib_artists_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                                Text(content: app.page_label, style: caption, emphasis: secondary)
                                Button(id: lib_artists_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                            }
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
pub fn track_row(
    app: lilt::Client,
    track: lilt::TrackRow,
    #[session] draft: LiltDraft,
) -> impl View {
    ui! {
        Stack {
            if track.id == app.current_id {
                Canvas {
                    Shape(kind: rect, fill: accent, opacity: 0.10)
                }
            }
            Row(gap: 2, align: center) {
                Button(id: play_row, label: track.title, variant: trackbtn, width: fill) {
                    Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                        Column(width: 34) {
                            if track.id == app.current_id {
                                Row(gap: 4, align: center) {
                                    Stack(variant: swatch, width: 3, height: 20) {}
                                    Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, icon: "speaker.wave.2", display: icon, color: accent)
                                }
                            } else {
                                Text(content: track.index, style: caption, emphasis: secondary)
                            }
                        }
                        Stack(variant: song_title) {
                            if !(window.expanded || window.large) {
                                Column(gap: 1) {
                                    if track.id == app.current_id {
                                        Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                                    } else {
                                        Text(content: track.title, style: body, bold: true, lines: 1)
                                    }
                                    if app.page == Page::Library && app.library_tab == LibraryTab::Favorites {
                                        Text(content: tr! { "zh-Hans" => "{artist} · {album} · {duration} · {source}", "en" => "{artist} · {album} · {duration} · {source}"; artist: track.artist, album: track.album, duration: track.duration, source: track.source_label }, style: caption, emphasis: secondary, lines: 1)
                                    } else {
                                        Text(content: tr! { "zh-Hans" => "{artist} · {album} · {duration}", "en" => "{artist} · {album} · {duration}"; artist: track.artist, album: track.album, duration: track.duration }, style: caption, emphasis: secondary, lines: 1)
                                    }
                                }
                            } else {
                                Column(width: 200) {
                                    if track.id == app.current_id {
                                        Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                                    } else {
                                        Text(content: track.title, style: body, bold: true, lines: 1)
                                    }
                                }
                            }
                        }
                        if (window.expanded || window.large) {
                            Column(width: 140) {
                                Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                            }
                            Column(width: 150) {
                                Text(content: track.album, style: body, emphasis: secondary, lines: 1)
                            }
                        }
                        Spacer
                        if (window.expanded || window.large) && !(app.page == Page::Library && app.library_tab == LibraryTab::Favorites) {
                            Column(width: 52) {
                                Text(content: track.duration, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    DoubleTap => app.play_track(track.id)
                } => app.play_track(track.id)
                if (window.expanded || window.large) && app.page == Page::Library && app.library_tab == LibraryTab::Favorites {
                    Column(width: 62) {
                        if track.source == "both" {
                            Button(id: source_badge_both, label: tr! { "zh-Hans" => "查看来源详情", "en" => "View source details" }, variant: badge_both) {
                                Text(content: track.source_label, style: caption, font_size: 11)
                            } => app.open_source_detail(track.id)
                        } else if track.source == "online" {
                            Button(id: source_badge_online, label: tr! { "zh-Hans" => "查看来源详情", "en" => "View source details" }, variant: badge_online) {
                                Text(content: track.source_label, style: caption, font_size: 11)
                            } => app.open_source_detail(track.id)
                        } else {
                            Button(id: source_badge_local, label: tr! { "zh-Hans" => "查看来源详情", "en" => "View source details" }, variant: badge_local) {
                                Text(content: track.source_label, style: caption, font_size: 11)
                            } => app.open_source_detail(track.id)
                        }
                    }
                }
                if (window.expanded || window.large) && app.page == Page::Library && app.library_tab == LibraryTab::Favorites {
                    Column(width: 52) {
                        Text(content: track.duration, style: caption, emphasis: secondary)
                    }
                }
                Column(width: 44) {
                    if track.favorite {
                        IconButton(id: track_unfavorite, icon: "heart.fill", label: tr! { "zh-Hans" => "已喜欢 · 取消收藏", "en" => "Liked · remove" }, variant: fav, prominence: plain) => app.toggle_favorite(track.id)
                    } else {
                        IconButton(id: track_favorite, icon: "heart", label: tr! { "zh-Hans" => "喜欢这首", "en" => "Add to favorites" }, variant: fav, prominence: plain) => app.toggle_favorite(track.id)
                    }
                }
                Column(width: 40) {
                    Menu(id: track_menu, label: tr! { "zh-Hans" => "更多操作", "en" => "More actions" }, icon: "ellipsis", style: icon) {
                        MenuItem(id: track_add_queue, label: tr! { "zh-Hans" => "加入播放队列", "en" => "Add to queue" }, icon: "plus", enabled: track.source != "online") => app.add_to_queue(track.id)
                        MenuItem(id: track_add_playlist, label: tr! { "zh-Hans" => "加入歌单…", "en" => "Add to playlist…" }, icon: "music.note.list", enabled: track.source != "online") => draft.playlist_target.set(track.id)
                        MenuItem(id: track_source_detail, label: tr! { "zh-Hans" => "来源详情", "en" => "Source details" }, icon: "info.circle") => app.open_source_detail(track.id)
                        Divider
                        MenuItem(id: track_reveal_file, label: tr! { "zh-Hans" => "在资源管理器中打开", "en" => "Show in File Explorer" }, icon: "folder", enabled: track.source != "online") => app.reveal_track_file(track.id)
                        MenuItem(id: track_delete_file, label: tr! { "zh-Hans" => "删除此文件", "en" => "Delete this file" }, icon: "trash", enabled: track.source != "online") => draft.remove_track_id.set(track.id)
                    }
                }
            }
            ContextMenu {
                MenuItem(id: row_play, label: tr! { "zh-Hans" => "播放", "en" => "Play" }, icon: "play.fill") => app.play_track(track.id)
                MenuItem(id: row_add_queue, label: tr! { "zh-Hans" => "加入播放队列", "en" => "Add to queue" }, icon: "plus", enabled: track.source != "online") => app.add_to_queue(track.id)
                MenuItem(id: row_add_playlist, label: tr! { "zh-Hans" => "加入歌单…", "en" => "Add to playlist…" }, icon: "music.note.list", enabled: track.source != "online") => draft.playlist_target.set(track.id)
                Divider
                MenuItem(id: row_favorite_toggle, label: tr! { "zh-Hans" => "喜欢", "en" => "Liked" }, icon: "heart", checked: track.favorite) => app.toggle_favorite(track.id)
                MenuItem(id: row_source_detail, label: tr! { "zh-Hans" => "来源详情", "en" => "Source details" }, icon: "info.circle") => app.open_source_detail(track.id)
                Divider
                MenuItem(id: row_reveal_file, label: tr! { "zh-Hans" => "在资源管理器中打开", "en" => "Show in File Explorer" }, icon: "folder", enabled: track.source != "online") => app.reveal_track_file(track.id)
                MenuItem(id: row_delete_file, label: tr! { "zh-Hans" => "删除此文件", "en" => "Delete this file" }, icon: "trash", enabled: track.source != "online") => draft.remove_track_id.set(track.id)
            }
            if draft.remove_track_id == track.id {
                Alert(
                    title: tr! { "zh-Hans" => "将此文件移入回收站？", "en" => "Move this file to the trash?" },
                    message: tr! { "zh-Hans" => "“{title}”会移入系统回收站（可恢复），并从曲库、播放队列和本地喜欢中移除。", "en" => "“{title}” moves to the system trash (recoverable) and is removed from the library, playback queue and local likes."; title: track.title }
                ) {
                    AlertAction(id: track_remove_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.remove_track_id.set("")
                    AlertAction(id: track_remove_accept, label: tr! { "zh-Hans" => "移入回收站", "en" => "Move to trash" }, role: destructive) => app.delete_track_file(track.id)
                } => draft.remove_track_id.set("")
            }
        }
    }
}

#[component]
pub fn online_track_row(app: lilt::Client, track: lilt::OnlineTrackRow) -> impl View {
    ui! {
        Button(id: play_row, label: track.title, variant: trackbtn, width: fill) {
            Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                Column(width: 34) {
                    if track.id == app.current_id {
                        Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, icon: "speaker.wave.2", display: icon, color: accent)
                    } else {
                        Text(content: track.index, style: caption, emphasis: secondary)
                    }
                }
                Stack(variant: song_title) {
                    if !(window.expanded || window.large) {
                        Column(gap: 1) {
                            if track.id == app.current_id {
                                Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                            } else {
                                Text(content: track.title, style: body, bold: true, lines: 1)
                            }
                            Text(content: tr! { "zh-Hans" => "{artist} · {album} · {duration}", "en" => "{artist} · {album} · {duration}"; artist: track.artist, album: track.album, duration: track.duration }, style: caption, emphasis: secondary, lines: 1)
                            if track.group_label != "" {
                                Text(content: track.group_label, style: caption, emphasis: secondary, lines: 1)
                            }
                        }
                    } else {
                        Column(width: 200, gap: 1) {
                            if track.id == app.current_id {
                                Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                            } else {
                                Text(content: track.title, style: body, bold: true, lines: 1)
                            }
                            if track.group_label != "" {
                                Text(content: track.group_label, style: caption, emphasis: secondary, lines: 1)
                            }
                        }
                    }
                }
                if (window.expanded || window.large) {
                    Column(width: 140) {
                        Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                    }
                    Column(width: 130) {
                        Text(content: track.album, style: body, emphasis: secondary, lines: 1)
                    }
                }
                Spacer
                Text(content: track.source, style: caption, color: accent)
                if (window.expanded || window.large) {
                    Column(width: 52) {
                        Text(content: track.duration, style: caption, emphasis: secondary)
                    }
                }
            }
        } => app.play_online_track(track.id)
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

#[component]
pub fn search_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 16) {
            if window.compact {
                Column(gap: 2) {
                    Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: title, bold: true)
                    if app.status != "" {
                        Text(content: app.status, style: caption, emphasis: secondary, lines: 2)
                    }
                }
            } else {
                Row(gap: 12, align: center) {
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "查找音乐", "en" => "SEARCH" }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "搜索", "en" => "Search" }, style: title, bold: true)
                    }
                    Spacer
                    Text(content: app.status, style: caption, emphasis: secondary)
                }
            }
            Adaptive(id: search_bar_row) {
                Layout(size: expanded) {
                    Stack(variant: panel) {
                        Column(gap: 10, padding: 16) {
                            Row(gap: 8, align: center) {
                                TextInput(
                                    id: search_input,
                                    label: tr! { "zh-Hans" => "搜索歌曲", "en" => "Search songs" },
                                    label_hidden: true,
                                    value: draft.search,
                                    prompt: tr! { "zh-Hans" => "搜索本地曲库与已启用的在线源", "en" => "Search the local library and enabled online sources" }
                                ) => app.search(draft.search)
                                Button(id: search_button, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", prominence: prominent) => app.search(draft.search)
                                Button(id: clear_search, label: tr! { "zh-Hans" => "清除", "en" => "Clear" }, icon: "xmark") => app.clear_search()
                            }
                            Picker(id: search_tabs, label: tr! { "zh-Hans" => "搜索结果分类", "en" => "Result category" }, selected: app.search_tab, style: chips, shape: capsule, label_hidden: true) => app.set_search_tab(app.search_tab)
                        }
                    }
                }
                Layout(size: compact) {
                    Column(gap: 10) {
                        Row(gap: 8, align: center) {
                            TextInput(
                                id: search_input,
                                label: tr! { "zh-Hans" => "搜索歌曲", "en" => "Search songs" },
                                label_hidden: true,
                                value: draft.search,
                                prompt: tr! { "zh-Hans" => "搜索歌曲、歌手或专辑", "en" => "Search songs, artists or albums" }
                            ) => app.search(draft.search)
                            IconButton(id: search_button, icon: "magnifyingglass", label: tr! { "zh-Hans" => "搜索", "en" => "Search" }, variant: solid, height: 46, font_size: 20) => app.search(draft.search)
                            IconButton(id: clear_search, icon: "xmark", label: tr! { "zh-Hans" => "清除", "en" => "Clear" }, prominence: plain, height: 46, font_size: 18) => app.clear_search()
                        }
                        Flow(gap: 8) {
                            if app.search_tab == SearchTab::All {
                                Button(id: search_tab_all_on, label: tr! { "zh-Hans" => "全部", "en" => "All" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "全部", "en" => "All" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::All)
                            } else {
                                Button(id: search_tab_all, label: tr! { "zh-Hans" => "全部", "en" => "All" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "全部", "en" => "All" }, style: caption)
                                } => app.set_search_tab(SearchTab::All)
                            }
                            if app.search_tab == SearchTab::Songs {
                                Button(id: search_tab_songs_on, label: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::Songs)
                            } else {
                                Button(id: search_tab_songs, label: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, style: caption)
                                } => app.set_search_tab(SearchTab::Songs)
                            }
                            if app.search_tab == SearchTab::Albums {
                                Button(id: search_tab_albums_on, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::Albums)
                            } else {
                                Button(id: search_tab_albums, label: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: caption)
                                } => app.set_search_tab(SearchTab::Albums)
                            }
                            if app.search_tab == SearchTab::Artists {
                                Button(id: search_tab_artists_on, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::Artists)
                            } else {
                                Button(id: search_tab_artists, label: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artists" }, style: caption)
                                } => app.set_search_tab(SearchTab::Artists)
                            }
                            if app.search_tab == SearchTab::Online {
                                Button(id: search_tab_online_on, label: tr! { "zh-Hans" => "在线", "en" => "Online" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "在线", "en" => "Online" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::Online)
                            } else {
                                Button(id: search_tab_online, label: tr! { "zh-Hans" => "在线", "en" => "Online" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "在线", "en" => "Online" }, style: caption)
                                } => app.set_search_tab(SearchTab::Online)
                            }
                            if app.search_tab == SearchTab::Sources {
                                Button(id: search_tab_sources_on, label: tr! { "zh-Hans" => "来源", "en" => "Sources" }, variant: mobchip_on) {
                                    Text(content: tr! { "zh-Hans" => "来源", "en" => "Sources" }, style: caption, bold: true)
                                } => app.set_search_tab(SearchTab::Sources)
                            } else {
                                Button(id: search_tab_sources, label: tr! { "zh-Hans" => "来源", "en" => "Sources" }, variant: mobchip) {
                                    Text(content: tr! { "zh-Hans" => "来源", "en" => "Sources" }, style: caption)
                                } => app.set_search_tab(SearchTab::Sources)
                            }
                        }
                    }
                }
            }
            if window.compact && app.search_tab == SearchTab::All && !app.has_tracks && !app.has_albums && !app.has_artists && !app.has_online_tracks {
                Stack(variant: note) {
                    Column(gap: 10, padding_x: 20, padding_y: 34, align: center) {
                        Stack(variant: logo, width: 56, height: 56) {
                            Column(width: 56, height: 56, align: center, padding_y: 16) {
                                Label(title: tr! { "zh-Hans" => "搜索", "en" => "Search" }, icon: "magnifyingglass", display: icon, color: accent)
                            }
                        }
                        Text(content: tr! { "zh-Hans" => "搜索歌曲、歌手或专辑", "en" => "Search songs, artists or albums" }, style: headline, bold: true)
                        Text(content: tr! { "zh-Hans" => "输入关键词后点“搜索”，本地曲库与已启用的在线来源会一起查询。", "en" => "Enter a query and choose Search: the local library and enabled online sources are queried together." }, style: caption, emphasis: secondary)
                    }
                }
            } else {
                if app.search_tab == SearchTab::All || app.search_tab == SearchTab::Songs {
                    Row(gap: 10, align: center) {
                        Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Songs" }, style: headline, bold: true)
                        Spacer
                        if !window.compact {
                            Text(content: app.page_label, style: caption, emphasis: secondary)
                        }
                    }
                    if app.has_tracks {
                        Stack(variant: panel) {
                            Column(gap: 0) {
                                ForEach(items: app.tracks, key: id) |track| {
                                    track_row(app: app, track: track)
                                }
                            }
                        }
                        if !window.compact || app.has_prev || app.has_next {
                            Row(gap: 10, align: center) {
                                Button(id: search_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                                Text(content: app.page_label, style: caption, emphasis: secondary)
                                Button(id: search_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                            }
                        }
                    } else {
                        Stack(variant: note) {
                            Column(gap: 4, padding: 14) {
                                Text(content: tr! { "zh-Hans" => "没有匹配的歌曲", "en" => "No matching songs" }, style: body, bold: true)
                                Text(content: tr! { "zh-Hans" => "本地搜索支持拼音首字母与全拼；已启用的在线源会在同一搜索中一起查询。", "en" => "Local search understands pinyin initials and full pinyin; enabled online sources are queried by the same search." }, style: caption, emphasis: secondary)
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
                        Grid(min_width: if window.compact { 140 } else { 190 }, gap: if window.compact { 14 } else { 16 }) {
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
                        Grid(min_width: if window.compact { 160 } else { 260 }, gap: if window.compact { 14 } else { 12 }) {
                            ForEach(items: app.artists, key: id) |artist| {
                                artist_card(app: app, artist: artist)
                            }
                        }
                    } else {
                        Text(content: tr! { "zh-Hans" => "没有匹配的艺术家", "en" => "No matching artists" }, style: body, emphasis: secondary)
                    }
                }
                if app.search_tab == SearchTab::Online || app.has_online_tracks {
                    if window.compact {
                        Column(gap: 4) {
                            Text(content: tr! { "zh-Hans" => "在线搜索结果", "en" => "Online results" }, style: headline, bold: true)
                            if app.online_search_status != "" {
                                Text(content: app.online_search_status, style: caption, emphasis: secondary)
                            }
                        }
                    } else {
                        Row(gap: 10, align: center) {
                            Text(content: tr! { "zh-Hans" => "在线搜索结果", "en" => "Online results" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "在线来源", "en" => "Online sources" }, style: caption, color: accent)
                            Spacer
                            Text(content: app.online_search_status, style: caption, emphasis: secondary)
                        }
                    }
                    if app.has_online_tracks {
                        Stack(variant: panel) {
                            Column(gap: 0) {
                                ForEach(items: app.online_tracks, key: id) |track| {
                                    online_track_row(app: app, track: track)
                                }
                            }
                        }
                    } else {
                        Stack(variant: note) {
                            Column(gap: 4, padding: 14) {
                                Text(content: tr! { "zh-Hans" => "在线来源还没有搜索结果", "en" => "No online results yet" }, style: body, bold: true)
                                Text(content: tr! { "zh-Hans" => "在上方输入关键词并点“搜索”，会同时查询所有已启用的在线来源。播放结果时会把音频缓存到本地。", "en" => "Enter a query above and choose Search: every enabled online source is queried alongside the local library. Playing a result caches its audio locally." }, style: caption, emphasis: secondary)
                            }
                        }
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
                Adaptive(id: album_hero) {
                    Layout(size: expanded) {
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
                                Flow(gap: 5) {
                                    ForEach(items: app.detail_artist_parts, key: id) |part| {
                                        if part.clickable {
                                            Button(id: album_open_artist, label: tr! { "zh-Hans" => "查看艺术家：{artist}", "en" => "Open artist: {artist}"; artist: part.artist }, variant: infolink) {
                                                Text(content: part.text, style: headline, color: accent, lines: 1)
                                            } => app.open_artist(part.artist)
                                        } else {
                                            Text(content: part.text, style: headline, emphasis: secondary, lines: 1)
                                        }
                                    }
                                }
                                Text(content: app.detail_meta, style: caption, emphasis: secondary)
                                if !app.detail_is_online {
                                    Row(gap: 10, align: center, padding_y: 4) {
                                        Button(id: detail_play, label: tr! { "zh-Hans" => "播放专辑", "en" => "Play album" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_album(app.detail_id)
                                        Button(id: detail_play_all, label: tr! { "zh-Hans" => "播放全部", "en" => "Play all" }, icon: "music.note.list", enabled: app.has_tracks) => app.play_first()
                                    }
                                }
                            }
                            Spacer
                        }
                    }
                    Layout(size: compact) {
                        Column(gap: 14, padding: 18) {
                            Row(gap: 16, align: center) {
                                if app.detail_has_cover {
                                    Image(source: app.detail_cover, label: app.detail_title, width: 132, height: 132, fit: cover, corner: 16)
                                } else {
                                    Stack(variant: cover_hero, width: 132, height: 132) {
                                        Column(width: 132, height: 132, align: center, padding_y: 34, gap: 4) {
                                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 46)
                                            Text(content: tr! { "zh-Hans" => "SULAFAT", "en" => "SULAFAT" }, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                                Column(gap: 6) {
                                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, color: accent)
                                    Text(content: app.detail_title, style: title2, font_size: 26, bold: true, lines: 2)
                                    Flow(gap: 4) {
                                        ForEach(items: app.detail_artist_parts, key: id) |part| {
                                            if part.clickable {
                                                Button(id: album_open_artist, label: tr! { "zh-Hans" => "查看艺术家：{artist}", "en" => "Open artist: {artist}"; artist: part.artist }, variant: infolink) {
                                                    Text(content: part.text, style: body, color: accent, lines: 1)
                                                } => app.open_artist(part.artist)
                                            } else {
                                                Text(content: part.text, style: body, emphasis: secondary, lines: 1)
                                            }
                                        }
                                    }
                                    Text(content: app.detail_meta, style: caption, emphasis: secondary)
                                }
                            }
                            if !app.detail_is_online {
                                Row(gap: 10, align: center) {
                                    Button(id: detail_play, label: tr! { "zh-Hans" => "播放专辑", "en" => "Play album" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_album(app.detail_id)
                                    Button(id: detail_play_all, label: tr! { "zh-Hans" => "播放全部", "en" => "Play all" }, icon: "music.note.list", enabled: app.has_tracks) => app.play_first()
                                    Spacer
                                }
                            }
                        }
                    }
                }
            }
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "曲目", "en" => "Tracks" }, style: headline, bold: true)
                Spacer
                Text(content: app.page_label, style: caption, emphasis: secondary)
            }
            if app.detail_is_online && app.detail_online_status != "" {
                Text(content: app.detail_online_status, style: caption, emphasis: secondary, lines: 2)
            }
            Stack(variant: panel) {
                if app.detail_is_online {
                    if app.has_detail_online_tracks {
                        Column(gap: 0) {
                            ForEach(items: app.detail_online_tracks, key: id) |track| {
                                online_track_row(app: app, track: track)
                            }
                        }
                    } else {
                        Column(gap: 6, padding: 24) {
                            Text(content: app.detail_online_status, style: body, emphasis: secondary, lines: 3)
                        }
                    }
                } else if app.has_tracks {
                    Column(gap: 0) {
                        Row(gap: 12, padding_x: 16, padding_y: 10, align: center) {
                            Column(width: 34) {
                                Text(content: tr! { "zh-Hans" => "#", "en" => "#" }, style: caption, emphasis: secondary)
                            }
                            if !(window.expanded || window.large) {
                                Column {
                                    Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                            } else {
                                Column(width: 200) {
                                    Text(content: tr! { "zh-Hans" => "曲目", "en" => "Title" }, style: caption, emphasis: secondary)
                                }
                                Column(width: 140) {
                                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, emphasis: secondary)
                                }
                                Column(width: 130) {
                                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Column(width: 52) {
                                    Text(content: tr! { "zh-Hans" => "时长", "en" => "Time" }, style: caption, emphasis: secondary)
                                }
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
                if app.has_artist_cover {
                    Image(source: app.artist_cover, label: app.artist_name, width: 84, height: 84, fit: cover, corner: 13)
                } else {
                    Stack(variant: logo) {
                        Column(width: 84, height: 84, align: center, padding_y: 24) {
                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: title2, color: accent, bold: true)
                        }
                    }
                }
                Column(gap: 4) {
                    Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, color: accent)
                    Text(content: app.artist_name, style: title, bold: true)
                    Text(content: app.artist_meta, style: body, emphasis: secondary)
                    if app.has_tracks {
                        Row(gap: 8, align: center) {
                            Button(id: artist_play_all, label: tr! { "zh-Hans" => "播放本地歌曲", "en" => "Play local songs" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                        }
                    }
                }
                Spacer
            }
            if app.has_albums || app.has_artist_online_albums {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "专辑", "en" => "Albums" }, style: headline, bold: true)
                    Spacer
                }
                ScrollView(axis: horizontal, indicators: mouse, wheel: cross) {
                    Row(gap: 16, align: top) {
                        ForEach(items: app.albums, key: id) |album| {
                            Column(width: 190) {
                                album_card(app: app, album: album)
                            }
                        }
                        ForEach(items: app.artist_online_albums, key: id) |album| {
                            Column(width: 190) {
                                album_card(app: app, album: album)
                            }
                        }
                    }
                }
            }
            if app.has_tracks {
                Row(gap: 10, align: center) {
                    Text(content: tr! { "zh-Hans" => "本地歌曲", "en" => "Local songs" }, style: headline, bold: true)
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
            Row(gap: 10, align: center) {
                Text(content: tr! { "zh-Hans" => "在线歌曲", "en" => "Online songs" }, style: headline, bold: true)
                Spacer
                if app.has_artist_online_tracks {
                    Text(content: app.artist_online_status, style: caption, emphasis: secondary, lines: 2)
                }
            }
            if app.has_artist_online_tracks {
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.artist_online_tracks, key: id) |track| {
                            online_track_row(app: app, track: track)
                        }
                    }
                }
            } else if app.artist_online_status != "" {
                Stack(variant: note) {
                    Column(gap: 4, padding: 14) {
                        Text(content: app.artist_online_status, style: body, emphasis: secondary, lines: 3)
                        Text(content: tr! { "zh-Hans" => "在线歌曲与专辑来自已启用的 Lua 插件网关；点击歌曲会缓存到本地后播放。", "en" => "Online songs and albums come from enabled Lua plugin gateways; playing a song caches its audio locally." }, style: caption, emphasis: secondary)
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
pub fn now_cover(app: lilt::Client) -> impl View {
    ui! {
        if app.has_cover_full {
            Image(source: app.cover_full, label: app.current_album, width: 400, height: 400, fit: cover, corner: 22)
        } else if app.has_cover {
            Image(source: app.cover, label: app.current_album, width: 400, height: 400, fit: cover, corner: 22)
        } else {
            Stack(variant: cover_hero, width: 400, height: 400) {
                Column(width: 400, height: 400, align: center, padding_y: 150, gap: 8) {
                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 88)
                    Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "SULAFAT · LOCAL MUSIC" }, style: caption, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn now_cover_medium(app: lilt::Client) -> impl View {
    ui! {
        if app.has_cover_full {
            Image(source: app.cover_full, label: app.current_album, width: 300, height: 300, fit: cover, corner: 20)
        } else if app.has_cover {
            Image(source: app.cover, label: app.current_album, width: 300, height: 300, fit: cover, corner: 20)
        } else {
            Stack(variant: cover_hero, width: 300, height: 300) {
                Column(width: 300, height: 300, align: center, padding_y: 110, gap: 8) {
                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 72)
                    Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "SULAFAT · LOCAL MUSIC" }, style: caption, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn now_cover_large(app: lilt::Client) -> impl View {
    ui! {
        if app.has_cover_full {
            Image(source: app.cover_full, label: app.current_album, width: 540, height: 540, fit: cover, corner: 28)
        } else if app.has_cover {
            Image(source: app.cover, label: app.current_album, width: 540, height: 540, fit: cover, corner: 28)
        } else {
            Stack(variant: cover_hero, width: 540, height: 540) {
                Column(width: 540, height: 540, align: center, padding_y: 200, gap: 10) {
                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 112)
                    Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "SULAFAT · LOCAL MUSIC" }, style: caption, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn now_cover_compact(app: lilt::Client) -> impl View {
    ui! {
        if app.has_cover_full {
            Image(source: app.cover_full, label: app.current_album, width: 280, height: 280, fit: cover, corner: 22)
        } else if app.has_cover {
            Image(source: app.cover, label: app.current_album, width: 280, height: 280, fit: cover, corner: 22)
        } else {
            Stack(variant: cover_hero, width: 280, height: 280) {
                Column(width: 280, height: 280, align: center, padding_y: 100, gap: 6) {
                    Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 68)
                    Text(content: tr! { "zh-Hans" => "天琴 · 本地音乐", "en" => "SULAFAT · LOCAL MUSIC" }, style: caption, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn now_info(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 6) {
            Text(content: app.current_title, style: title, font_size: 36, line_height: 44, bold: true, lines: 2)
            Flow(gap: 6) {
                if app.current_artist != "" {
                    Flow(gap: 5) {
                        ForEach(items: app.current_artist_parts, key: id) |part| {
                            if part.clickable {
                                Button(id: now_open_artist, label: tr! { "zh-Hans" => "查看艺术家：{artist}", "en" => "Open artist: {artist}"; artist: part.artist }, variant: infolink) {
                                    Text(content: part.text, style: body, font_size: 19, color: accent, lines: 1)
                                } => app.open_artist(part.artist)
                            } else {
                                Text(content: part.text, style: body, font_size: 19, emphasis: secondary, lines: 1)
                            }
                        }
                    }
                }
                if app.current_album != "" {
                    Row(gap: 6, align: center) {
                        if app.current_artist != "" {
                            Text(content: tr! { "zh-Hans" => "·", "en" => "·" }, style: body, font_size: 19, emphasis: secondary)
                        }
                        Button(id: now_open_album_info, label: tr! { "zh-Hans" => "查看专辑：{album}", "en" => "Open album: {album}"; album: app.current_album }, variant: infolink) {
                            Text(content: app.current_album, style: body, font_size: 19, color: accent, lines: 1)
                        } => app.open_album(app.current_album)
                    }
                }
            }
        }
    }
}

#[component]
pub fn now_info_large(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 8) {
            Text(content: app.current_title, style: title, font_size: 50, line_height: 60, bold: true, lines: 2)
            Flow(gap: 8) {
                if app.current_artist != "" {
                    Flow(gap: 6) {
                        ForEach(items: app.current_artist_parts, key: id) |part| {
                            if part.clickable {
                                Button(id: now_open_artist, label: tr! { "zh-Hans" => "查看艺术家：{artist}", "en" => "Open artist: {artist}"; artist: part.artist }, variant: infolink) {
                                    Text(content: part.text, style: body, font_size: 26, color: accent, lines: 1)
                                } => app.open_artist(part.artist)
                            } else {
                                Text(content: part.text, style: body, font_size: 26, emphasis: secondary, lines: 1)
                            }
                        }
                    }
                }
                if app.current_album != "" {
                    Row(gap: 8, align: center) {
                        if app.current_artist != "" {
                            Text(content: tr! { "zh-Hans" => "·", "en" => "·" }, style: body, font_size: 26, emphasis: secondary)
                        }
                        Button(id: now_open_album_info, label: tr! { "zh-Hans" => "查看专辑：{album}", "en" => "Open album: {album}"; album: app.current_album }, variant: infolink) {
                            Text(content: app.current_album, style: body, font_size: 26, color: accent, lines: 1)
                        } => app.open_album(app.current_album)
                    }
                }
            }
        }
    }
}

#[component]
pub fn now_info_compact(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 4) {
            Text(content: app.current_title, style: title, font_size: 28, line_height: 36, bold: true, lines: 2)
            Flow(gap: 6) {
                if app.current_artist != "" {
                    Flow(gap: 4) {
                        ForEach(items: app.current_artist_parts, key: id) |part| {
                            if part.clickable {
                                Button(id: now_open_artist, label: tr! { "zh-Hans" => "查看艺术家：{artist}", "en" => "Open artist: {artist}"; artist: part.artist }, variant: infolink) {
                                    Text(content: part.text, style: body, font_size: 17, color: accent, lines: 1)
                                } => app.open_artist(part.artist)
                            } else {
                                Text(content: part.text, style: body, font_size: 17, emphasis: secondary, lines: 1)
                            }
                        }
                    }
                }
                if app.current_album != "" {
                    Row(gap: 6, align: center) {
                        if app.current_artist != "" {
                            Text(content: tr! { "zh-Hans" => "·", "en" => "·" }, style: body, font_size: 17, emphasis: secondary)
                        }
                        Button(id: now_open_album_info, label: tr! { "zh-Hans" => "查看专辑：{album}", "en" => "Open album: {album}"; album: app.current_album }, variant: infolink) {
                            Text(content: app.current_album, style: body, font_size: 17, color: accent, lines: 1)
                        } => app.open_album(app.current_album)
                    }
                }
            }
        }
    }
}

#[component]
pub fn now_actions(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 8) {
            if window.compact || window.medium {
                now_actions_stacked(app: app)
            } else {
                Row(gap: 8, align: center) {
                    now_quality_menu(app: app)
                    if app.current_online && !app.current_downloaded {
                        if app.current_upgrade_available {
                            if app.storage_android {
                                Stack(variant: qualitychip) {
                                    Button(id: now_upgrade_android, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => draft.download_upgrade_stage.set(1)
                                }
                            } else {
                                Stack(variant: qualitychip) {
                                    Button(id: now_upgrade, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                                }
                            }
                        } else {
                            Stack(variant: qualitychip) {
                                Button(id: now_download, label: tr! { "zh-Hans" => "下载", "en" => "Download" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                            }
                        }
                    }
                    Spacer
                    IconButton(id: now_info_toggle, icon: "info.circle", label: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, prominence: plain, height: 40, font_size: 18) => draft.now_info_open.toggle()
                    if app.current_favorite {
                        IconButton(id: now_unfavorite, icon: "heart.fill", label: tr! { "zh-Hans" => "已喜欢 · 取消收藏", "en" => "Liked · remove" }, variant: fav, prominence: plain, height: 40, font_size: 18, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                    } else {
                        IconButton(id: now_favorite, icon: "heart", label: tr! { "zh-Hans" => "喜欢这首", "en" => "Like this song" }, variant: fav, prominence: plain, height: 40, font_size: 18, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                    }
                }
            }
            if app.download_note != "" {
                Text(content: app.download_note, style: caption, emphasis: secondary, lines: 2)
            }
        }
    }
}

#[component]
pub fn now_actions_stacked(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 8) {
            Row(gap: 8, align: center) {
                now_quality_menu(app: app)
                Spacer
            }
            Row(gap: 6, align: center) {
                if app.current_online && !app.current_downloaded {
                    if app.current_upgrade_available {
                        if app.storage_android {
                            Stack(variant: qualitychip) {
                                Button(id: now_upgrade_android, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => draft.download_upgrade_stage.set(1)
                            }
                        } else {
                            Stack(variant: qualitychip) {
                                Button(id: now_upgrade, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                            }
                        }
                    } else {
                        Stack(variant: qualitychip) {
                            Button(id: now_download, label: tr! { "zh-Hans" => "下载", "en" => "Download" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                        }
                    }
                }
                Spacer
                IconButton(id: now_info_toggle, icon: "info.circle", label: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, prominence: plain) => draft.now_info_open.toggle()
                if app.current_favorite {
                    IconButton(id: now_unfavorite, icon: "heart.fill", label: tr! { "zh-Hans" => "已喜欢 · 取消收藏", "en" => "Liked · remove" }, variant: fav, prominence: plain, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                } else {
                    IconButton(id: now_favorite, icon: "heart", label: tr! { "zh-Hans" => "喜欢这首", "en" => "Like this song" }, variant: fav, prominence: plain, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                }
            }
        }
    }
}

#[component]
pub fn now_song_info_modal(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Modal(width: 460) {
            Column(gap: 12, padding: 20) {
                Row(gap: 10, align: center) {
                    Label(title: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, icon: "info.circle", display: icon, color: accent)
                    Text(content: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, style: headline, bold: true)
                    Spacer
                    IconButton(id: now_info_close_icon, icon: "xmark", label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, prominence: plain) => draft.now_info_open.set(false)
                }
                Divider
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "歌曲", "en" => "Title" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_title, style: body, lines: 2)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_artist, style: body, lines: 2)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "专辑", "en" => "Album" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_album, style: body, lines: 2)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "时长", "en" => "Length" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.duration_label, style: body)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "来源", "en" => "Source" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_source, style: body, lines: 2)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "音质", "en" => "Quality" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_quality, style: body, lines: 2)
                }
                Row(gap: 10, align: top) {
                    Column(width: 56) {
                        Text(content: tr! { "zh-Hans" => "格式", "en" => "Format" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.current_meta, style: body, lines: 2)
                }
                Divider
                Button(id: now_info_close, label: tr! { "zh-Hans" => "关闭", "en" => "Close" }, width: fill, prominence: prominent) => draft.now_info_open.set(false)
            }
        }
    }
}

#[component]
pub fn now_seek_bar(
    app: lilt::Client,
    #[session] draft: LiltDraft,
    label_size: i64,
    left_width: i64,
    right_width: i64,
) -> impl View {
    ui! {
        Column(gap: 4) {
            Timer(interval: 0.2, enabled: !app.seek_preview_active) => draft.now_seek_value.set(app.seek_position)
            Watch(value: draft.now_seek_value) => app.preview_seek(draft.now_seek_value)
            Row(gap: 8, align: center) {
                Column(width: left_width) {
                    if app.seek_preview_active {
                        Text(content: app.seek_preview_label, style: caption, font_size: label_size, color: accent, bold: true)
                    } else {
                        Text(content: app.position_label, style: caption, font_size: label_size, emphasis: secondary)
                    }
                }
                Stack(align: center, height: 48) {
                    ScaleBox(width: 1000, height: 80) {
                        Positioned(x: 0, y: 28, width: 1000, height: 24) {
                            Stack(variant: seektrack, width: 1000, height: 24, align: top_leading) {
                                Row(gap: 0) {
                                    Stack(width: app.seek_played_width, height: 24, variant: seekplayed) {}
                                    Stack(width: app.seek_buffered_width, height: 24, opacity: 0.42, variant: seekbuffered) {}
                                }
                            }
                        }
                        Positioned(x: app.seek_thumb_x, y: app.seek_thumb_y, width: app.seek_thumb_width, height: app.seek_thumb_height, animate: smooth) {
                            Stack(variant: seekthumb, width: app.seek_thumb_width, height: app.seek_thumb_height, animate: smooth) {}
                        }
                    }
                    Slider(id: now_seek, label: tr! { "zh-Hans" => "播放进度", "en" => "Playback position" }, label_hidden: true, value: draft.now_seek_value, min: 0, max: 1000, step: 1, opacity: 0.0) => app.seek_from_bar(draft.now_seek_value)
                }
                Column(width: right_width) {
                    Text(content: app.duration_label, style: caption, font_size: label_size, emphasis: secondary)
                }
            }
        }
    }
}

#[component]
pub fn now_mode_menu(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(opacity: if app.play_mode == PlaybackMode::Sequence { 0.45 } else { 1.0 }, animate: smooth) {
            if app.play_mode == PlaybackMode::Shuffle {
                PopoverButton(id: now_mode_shuffle, label: tr! { "zh-Hans" => "播放模式：{mode}", "en" => "Play mode: {mode}"; mode: app.mode_label }, icon: "shuffle", prominence: plain, shape: capsule, height: 34, placement: above, open: draft.now_mode_open) {
                    now_mode_items(app: app)
                } => draft.now_mode_open.toggle()
            } else if app.play_mode == PlaybackMode::RepeatOne {
                PopoverButton(id: now_mode_repeat_one, label: tr! { "zh-Hans" => "播放模式：{mode}", "en" => "Play mode: {mode}"; mode: app.mode_label }, icon: "repeat.1", prominence: plain, shape: capsule, height: 34, placement: above, open: draft.now_mode_open) {
                    now_mode_items(app: app)
                } => draft.now_mode_open.toggle()
            } else {
                PopoverButton(id: now_mode, label: tr! { "zh-Hans" => "播放模式：{mode}", "en" => "Play mode: {mode}"; mode: app.mode_label }, icon: "repeat", prominence: plain, shape: capsule, height: 34, placement: above, open: draft.now_mode_open) {
                    now_mode_items(app: app)
                } => draft.now_mode_open.toggle()
            }
            Watch(value: app.play_mode) => draft.now_mode_open.set(false)
        }
    }
}

#[component]
pub fn now_mode_items(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 2, width: 200) {
            Button(id: now_mode_all, label: tr! { "zh-Hans" => "列表循环", "en" => "Repeat all" }, variant: menurow, width: fill) {
                Stack(align: top_leading, width: 200) {
                    if app.play_mode == PlaybackMode::RepeatAll {
                        Stack(variant: menutint, width: 200, height: 40, opacity: 0.16) {}
                    }
                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                        Column(width: 22) {
                            if app.play_mode == PlaybackMode::RepeatAll {
                                Label(title: tr! { "zh-Hans" => "当前模式", "en" => "Current mode" }, icon: "checkmark", display: icon, color: accent)
                            }
                        }
                        if app.play_mode == PlaybackMode::RepeatAll {
                            Label(title: tr! { "zh-Hans" => "列表循环", "en" => "Repeat all" }, icon: "repeat", color: accent)
                        } else {
                            Label(title: tr! { "zh-Hans" => "列表循环", "en" => "Repeat all" }, icon: "repeat")
                        }
                    }
                }
            } => app.set_play_mode(PlaybackMode::RepeatAll)
            Button(id: now_mode_one, label: tr! { "zh-Hans" => "单曲循环", "en" => "Repeat one" }, variant: menurow, width: fill) {
                Stack(align: top_leading, width: 200) {
                    if app.play_mode == PlaybackMode::RepeatOne {
                        Stack(variant: menutint, width: 200, height: 40, opacity: 0.16) {}
                    }
                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                        Column(width: 22) {
                            if app.play_mode == PlaybackMode::RepeatOne {
                                Label(title: tr! { "zh-Hans" => "当前模式", "en" => "Current mode" }, icon: "checkmark", display: icon, color: accent)
                            }
                        }
                        if app.play_mode == PlaybackMode::RepeatOne {
                            Label(title: tr! { "zh-Hans" => "单曲循环", "en" => "Repeat one" }, icon: "repeat.1", color: accent)
                        } else {
                            Label(title: tr! { "zh-Hans" => "单曲循环", "en" => "Repeat one" }, icon: "repeat.1")
                        }
                    }
                }
            } => app.set_play_mode(PlaybackMode::RepeatOne)
            Button(id: now_mode_shuffle, label: tr! { "zh-Hans" => "随机播放", "en" => "Shuffle" }, variant: menurow, width: fill) {
                Stack(align: top_leading, width: 200) {
                    if app.play_mode == PlaybackMode::Shuffle {
                        Stack(variant: menutint, width: 200, height: 40, opacity: 0.16) {}
                    }
                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                        Column(width: 22) {
                            if app.play_mode == PlaybackMode::Shuffle {
                                Label(title: tr! { "zh-Hans" => "当前模式", "en" => "Current mode" }, icon: "checkmark", display: icon, color: accent)
                            }
                        }
                        if app.play_mode == PlaybackMode::Shuffle {
                            Label(title: tr! { "zh-Hans" => "随机播放", "en" => "Shuffle" }, icon: "shuffle", color: accent)
                        } else {
                            Label(title: tr! { "zh-Hans" => "随机播放", "en" => "Shuffle" }, icon: "shuffle")
                        }
                    }
                }
            } => app.set_play_mode(PlaybackMode::Shuffle)
            Button(id: now_mode_sequence, label: tr! { "zh-Hans" => "顺序播放", "en" => "Play in order" }, variant: menurow, width: fill) {
                Stack(align: top_leading, width: 200) {
                    if app.play_mode == PlaybackMode::Sequence {
                        Stack(variant: menutint, width: 200, height: 40, opacity: 0.16) {}
                    }
                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                        Column(width: 22) {
                            if app.play_mode == PlaybackMode::Sequence {
                                Label(title: tr! { "zh-Hans" => "当前模式", "en" => "Current mode" }, icon: "checkmark", display: icon, color: accent)
                            }
                        }
                        if app.play_mode == PlaybackMode::Sequence {
                            Label(title: tr! { "zh-Hans" => "顺序播放", "en" => "Play in order" }, icon: "line.3.horizontal", color: accent)
                        } else {
                            Label(title: tr! { "zh-Hans" => "顺序播放", "en" => "Play in order" }, icon: "line.3.horizontal")
                        }
                    }
                }
            } => app.set_play_mode(PlaybackMode::Sequence)
        }
    }
}

#[component]
pub fn now_quality_menu(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: qualitychip) {
            PopoverButton(id: now_quality_picker, label: tr! { "zh-Hans" => "{quality} ▾", "en" => "{quality} ▾"; quality: app.online_quality }, prominence: plain, shape: capsule, height: 32, placement: above, open: draft.now_quality_open) {
                Column(gap: 2, width: 180) {
                    Button(id: now_quality_standard, label: tr! { "zh-Hans" => "标准", "en" => "Standard" }, variant: menurow, width: fill) {
                        Stack(align: top_leading, width: 180) {
                            if app.online_quality == OnlineQuality::Standard {
                                Stack(variant: menutint, width: 180, height: 40, opacity: 0.16) {}
                            }
                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                Column(width: 22) {
                                    if app.online_quality == OnlineQuality::Standard {
                                        Label(title: tr! { "zh-Hans" => "当前音质", "en" => "Current quality" }, icon: "checkmark", display: icon, color: accent)
                                    }
                                }
                                if app.online_quality == OnlineQuality::Standard {
                                    Text(content: tr! { "zh-Hans" => "标准", "en" => "Standard" }, style: body, color: accent, bold: true)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "标准", "en" => "Standard" }, style: body)
                                }
                            }
                        }
                    } => app.set_online_quality(OnlineQuality::Standard)
                    Button(id: now_quality_higher, label: tr! { "zh-Hans" => "较高", "en" => "Higher" }, variant: menurow, width: fill) {
                        Stack(align: top_leading, width: 180) {
                            if app.online_quality == OnlineQuality::Higher {
                                Stack(variant: menutint, width: 180, height: 40, opacity: 0.16) {}
                            }
                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                Column(width: 22) {
                                    if app.online_quality == OnlineQuality::Higher {
                                        Label(title: tr! { "zh-Hans" => "当前音质", "en" => "Current quality" }, icon: "checkmark", display: icon, color: accent)
                                    }
                                }
                                if app.online_quality == OnlineQuality::Higher {
                                    Text(content: tr! { "zh-Hans" => "较高", "en" => "Higher" }, style: body, color: accent, bold: true)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "较高", "en" => "Higher" }, style: body)
                                }
                            }
                        }
                    } => app.set_online_quality(OnlineQuality::Higher)
                    Button(id: now_quality_exhigh, label: tr! { "zh-Hans" => "极高", "en" => "Ex high" }, variant: menurow, width: fill) {
                        Stack(align: top_leading, width: 180) {
                            if app.online_quality == OnlineQuality::Exhigh {
                                Stack(variant: menutint, width: 180, height: 40, opacity: 0.16) {}
                            }
                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                Column(width: 22) {
                                    if app.online_quality == OnlineQuality::Exhigh {
                                        Label(title: tr! { "zh-Hans" => "当前音质", "en" => "Current quality" }, icon: "checkmark", display: icon, color: accent)
                                    }
                                }
                                if app.online_quality == OnlineQuality::Exhigh {
                                    Text(content: tr! { "zh-Hans" => "极高", "en" => "Ex high" }, style: body, color: accent, bold: true)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "极高", "en" => "Ex high" }, style: body)
                                }
                            }
                        }
                    } => app.set_online_quality(OnlineQuality::Exhigh)
                    Button(id: now_quality_lossless, label: tr! { "zh-Hans" => "无损", "en" => "Lossless" }, variant: menurow, width: fill) {
                        Stack(align: top_leading, width: 180) {
                            if app.online_quality == OnlineQuality::Lossless {
                                Stack(variant: menutint, width: 180, height: 40, opacity: 0.16) {}
                            }
                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                Column(width: 22) {
                                    if app.online_quality == OnlineQuality::Lossless {
                                        Label(title: tr! { "zh-Hans" => "当前音质", "en" => "Current quality" }, icon: "checkmark", display: icon, color: accent)
                                    }
                                }
                                if app.online_quality == OnlineQuality::Lossless {
                                    Text(content: tr! { "zh-Hans" => "无损", "en" => "Lossless" }, style: body, color: accent, bold: true)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "无损", "en" => "Lossless" }, style: body)
                                }
                            }
                        }
                    } => app.set_online_quality(OnlineQuality::Lossless)
                    Button(id: now_quality_hires, label: tr! { "zh-Hans" => "Hi-Res", "en" => "Hi-Res" }, variant: menurow, width: fill) {
                        Stack(align: top_leading, width: 180) {
                            if app.online_quality == OnlineQuality::Hires {
                                Stack(variant: menutint, width: 180, height: 40, opacity: 0.16) {}
                            }
                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                Column(width: 22) {
                                    if app.online_quality == OnlineQuality::Hires {
                                        Label(title: tr! { "zh-Hans" => "当前音质", "en" => "Current quality" }, icon: "checkmark", display: icon, color: accent)
                                    }
                                }
                                if app.online_quality == OnlineQuality::Hires {
                                    Text(content: tr! { "zh-Hans" => "Hi-Res", "en" => "Hi-Res" }, style: body, color: accent, bold: true)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "Hi-Res", "en" => "Hi-Res" }, style: body)
                                }
                            }
                        }
                    } => app.set_online_quality(OnlineQuality::Hires)
                }
            } => draft.now_quality_open.toggle()
            Watch(value: app.online_quality) => draft.now_quality_open.set(false)
        }
    }
}

#[component]
pub fn now_controls(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 12) {
            Row(gap: 8, align: center) {
                Spacer
                IconButton(id: now_prev, icon: "backward.fill", label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }, prominence: plain, height: 48, font_size: 24) => app.previous_track()
                if app.playing {
                    IconButton(id: now_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 64, font_size: 26) => app.toggle_pause()
                } else {
                    IconButton(id: now_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 64, font_size: 26) => app.toggle_pause()
                }
                IconButton(id: now_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain, height: 48, font_size: 24) => app.next_track()
                Spacer
            }
            Row(gap: 8, align: center) {
                now_mode_menu(app: app)
                IconButton(id: now_queue, icon: "list.bullet", label: tr! { "zh-Hans" => "播放队列", "en" => "Playback queue" }, prominence: plain, height: 34, font_size: 16) => draft.queue_open.toggle()
                Spacer
                PopoverButton(id: now_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", prominence: plain, shape: capsule, height: 34, placement: above, open: draft.volume_open) {
                    Column(gap: 8, width: 220) {
                        Row(gap: 8, align: center) {
                            Label(title: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", color: accent)
                            Spacer
                            Text(content: tr! { "zh-Hans" => "{volume}%", "en" => "{volume}%"; volume: app.volume }, style: body, color: accent, bold: true)
                        }
                        Slider(id: now_volume_slider, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                    }
                } => draft.volume_open.toggle()
            }
            now_seek_bar(app: app, label_size: 14, left_width: 42, right_width: 34)
        }
    }
}

#[component]
pub fn lyric_line(app: lilt::Client, line: lilt::LyricLine) -> impl View {
    ui! {
        Button(id: lyric_line, label: line.text, width: fill) {
            Column(gap: 6, opacity: if line.distance == 0 { 1.0 } else if (line.distance == 1) || (line.distance == -1) { 0.75 } else { 0.42 }, animate: smooth) {
                Stack(align: top_leading) {
                    Text(content: line.text, style: title3, font_size: 34, line_height: 48, bold: true, emphasis: secondary, opacity: if line.distance == 0 { 0.0 } else { 1.0 }, animate: smooth)
                    Text(content: line.text, style: title3, font_size: 34, line_height: 48, bold: true, color: accent, lit: line.lit, lit_path: line.lit_path, lit_clock: line.lit_clock, lit_since: line.lit_since, opacity: if line.distance == 0 { 1.0 } else { 0.0 }, animate: smooth)
                }
                if app.lyrics_show_translation && line.translation != "" {
                    Text(content: line.translation, style: body, font_size: 20, line_height: 30, emphasis: secondary)
                }
                if app.lyrics_show_romanization && line.romanization != "" {
                    Text(content: line.romanization, style: body, font_size: 17, line_height: 26, emphasis: secondary)
                }
            }
        } => app.seek(line.progress)
    }
}

#[component]
pub fn lyric_line_compact(app: lilt::Client, line: lilt::LyricLine) -> impl View {
    ui! {
        Button(id: lyric_line, label: line.text, width: fill) {
            Column(gap: 4, opacity: if line.distance == 0 { 1.0 } else if (line.distance == 1) || (line.distance == -1) { 0.75 } else { 0.42 }, animate: smooth) {
                Stack(align: top_leading) {
                    Text(content: line.text, style: title3, font_size: 26, line_height: 36, bold: true, emphasis: secondary, opacity: if line.distance == 0 { 0.0 } else { 1.0 }, animate: smooth)
                    Text(content: line.text, style: title3, font_size: 26, line_height: 36, bold: true, color: accent, lit: line.lit, lit_path: line.lit_path, lit_clock: line.lit_clock, lit_since: line.lit_since, opacity: if line.distance == 0 { 1.0 } else { 0.0 }, animate: smooth)
                }
                if app.lyrics_show_translation && line.translation != "" {
                    Text(content: line.translation, style: body, font_size: 16, line_height: 24, emphasis: secondary)
                }
                if app.lyrics_show_romanization && line.romanization != "" {
                    Text(content: line.romanization, style: body, font_size: 14, line_height: 21, emphasis: secondary)
                }
            }
        } => app.seek(line.progress)
    }
}

#[component]
pub fn lyric_line_large(app: lilt::Client, line: lilt::LyricLine) -> impl View {
    ui! {
        Button(id: lyric_line, label: line.text, width: fill) {
            Column(gap: 8, opacity: if line.distance == 0 { 1.0 } else if (line.distance == 1) || (line.distance == -1) { 0.75 } else { 0.42 }, animate: smooth) {
                Stack(align: top_leading) {
                    Text(content: line.text, style: title3, font_size: 46, line_height: 64, bold: true, emphasis: secondary, opacity: if line.distance == 0 { 0.0 } else { 1.0 }, animate: smooth)
                    Text(content: line.text, style: title3, font_size: 46, line_height: 64, bold: true, color: accent, lit: line.lit, lit_path: line.lit_path, lit_clock: line.lit_clock, lit_since: line.lit_since, opacity: if line.distance == 0 { 1.0 } else { 0.0 }, animate: smooth)
                }
                if app.lyrics_show_translation && line.translation != "" {
                    Text(content: line.translation, style: body, font_size: 27, line_height: 40, emphasis: secondary)
                }
                if app.lyrics_show_romanization && line.romanization != "" {
                    Text(content: line.romanization, style: body, font_size: 23, line_height: 34, emphasis: secondary)
                }
            }
        } => app.seek(line.progress)
    }
}

#[component]
pub fn now_actions_compact(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 8) {
            Row(gap: 6, align: center) {
                now_quality_menu(app: app)
                if app.current_online && !app.current_downloaded {
                    if app.current_upgrade_available {
                        if app.storage_android {
                            Stack(variant: qualitychip) {
                                Button(id: now_upgrade_android, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => draft.download_upgrade_stage.set(1)
                            }
                        } else {
                            Stack(variant: qualitychip) {
                                Button(id: now_upgrade, label: tr! { "zh-Hans" => "升级音质", "en" => "Upgrade quality" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                            }
                        }
                    } else {
                        Stack(variant: qualitychip) {
                            Button(id: now_download, label: tr! { "zh-Hans" => "下载", "en" => "Download" }, icon: "arrow.down.circle", prominence: plain, shape: capsule, height: 32, enabled: app.lua_enabled && !app.download_busy) => app.download_current()
                        }
                    }
                }
                Spacer
                if app.current_favorite {
                    IconButton(id: now_unfavorite, icon: "heart.fill", label: tr! { "zh-Hans" => "已喜欢 · 取消收藏", "en" => "Liked · remove" }, variant: fav, prominence: plain, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                } else {
                    IconButton(id: now_favorite, icon: "heart", label: tr! { "zh-Hans" => "喜欢这首", "en" => "Like this song" }, variant: fav, prominence: plain, enabled: !app.current_online || app.lua_enabled) => app.toggle_favorite(app.current_id)
                }
            }
            if app.download_note != "" {
                Text(content: app.download_note, style: caption, emphasis: secondary, lines: 2)
            }
        }
    }
}

#[component]
pub fn now_controls_compact(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Column(gap: 10) {
            now_seek_bar(app: app, label_size: 12, left_width: 34, right_width: 30)
            Row(gap: 6, align: center) {
                now_mode_menu(app: app)
                Spacer
                IconButton(id: now_prev, icon: "backward.fill", label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }, prominence: plain, height: 44, font_size: 22) => app.previous_track()
                if app.playing {
                    IconButton(id: now_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 60, font_size: 24) => app.toggle_pause()
                } else {
                    IconButton(id: now_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 60, font_size: 24) => app.toggle_pause()
                }
                IconButton(id: now_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain, height: 44, font_size: 22) => app.next_track()
                Spacer
                IconButton(id: now_queue, icon: "list.bullet", label: tr! { "zh-Hans" => "播放队列", "en" => "Playback queue" }, prominence: plain, height: 34, font_size: 16) => draft.queue_open.toggle()
            }
        }
    }
}

#[component]
pub fn lyric_preview(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 8, align: center, padding_y: 4) {
            ForEach(items: app.lyric_preview, key: id) |line| {
                Column(gap: 2, align: center) {
                    if line.active {
                        Text(content: line.text, style: title3, font_size: 22, line_height: 30, bold: true, color: accent, align: center, lines: 2)
                    } else {
                        Text(content: line.text, style: body, font_size: 16, line_height: 24, emphasis: secondary, align: center, lines: 2)
                    }
                    if app.lyrics_show_translation && line.translation != "" {
                        Text(content: line.translation, style: caption, font_size: 14, line_height: 20, emphasis: secondary, align: center, lines: 2)
                    }
                    if app.lyrics_show_romanization && line.romanization != "" {
                        Text(content: line.romanization, style: caption, font_size: 13, line_height: 19, emphasis: secondary, align: center, lines: 2)
                    }
                }
            }
        }
    }
}

#[component]
pub fn now_page(app: lilt::Client, borderless: bool, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: now_stage) {
            // Desktop keeps the immersive album atmosphere. The phone stage
            // stays on the same canvas as every other page, so the album art
            // is the only colourful object instead of tinting the whole screen.
            if !window.compact {
                if app.has_current && app.has_cover {
                    Image(source: app.cover, fit: cover, blur: 72)
                }
                Canvas {
                    Shape(kind: rect, fill: surface.canvas, opacity: 0.82)
                }
                Canvas {
                    Shape(kind: rect, fill: accent, opacity: 0.05)
                }
            }
            Column(gap: 0) {
                if borderless {
                    window_titlebar(app: app)
                }
                Watch(value: draft.lyrics_browsing) => app.set_lyrics_browsing(draft.lyrics_browsing)
                Watch(value: draft.now_lyrics_view) => app.follow_lyrics()
                if app.has_current {
                Adaptive(id: now_layout) {
                    Layout(size: expanded) {
                        Stack(align: top) {
                            Row(max_width: 1440, gap: 0, padding_x: 100, padding_y: 32, align: top) {
                                Column(width: 400) {
                                    ScrollView(axis: vertical, indicators: hidden) {
                                        Column(gap: 20) {
                                            now_cover(app: app)
                                            now_info(app: app)
                                            now_actions(app: app)
                                            now_controls(app: app)
                                        }
                                    }
                                }
                                Spacer
                                Column(width: 640) {
                                    if app.has_lyrics {
                                        ScrollView(axis: vertical, indicators: hidden, scroll_to: app.current_lyric_id, scroll_key: app.lyric_scroll_tick, anchor: 0.5, browsing: draft.lyrics_browsing) {
                                            Column(gap: 28, padding_y: 24) {
                                                ForEach(items: app.lyrics, key: id) |line| {
                                                    lyric_line(app: app, line: line)
                                                }
                                                Text(content: tr! { "zh-Hans" => "歌词来源 · {source}", "en" => "Lyrics source · {source}"; source: app.lyric_source }, style: caption, emphasis: secondary)
                                            }
                                        }
                                    } else {
                                        Stack(width: 640, height: 720, align: center) {
                                            Column(gap: 10, align: center) {
                                                if app.lyrics_instrumental {
                                                    Text(content: tr! { "zh-Hans" => "纯音乐", "en" => "Instrumental" }, style: title3, font_size: 22, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "请欣赏~", "en" => "Please enjoy~" }, style: body, emphasis: secondary, align: center, lines: 2)
                                                } else if app.lyrics_lookup_busy {
                                                    Text(content: tr! { "zh-Hans" => "正在查找歌词", "en" => "Looking for lyrics" }, style: title3, font_size: 22, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "正在使用本地歌词与在线歌词源查找匹配内容", "en" => "Looking for a match in local and online lyrics sources" }, style: body, emphasis: secondary, align: center, lines: 2)
                                                } else {
                                                    Text(content: tr! { "zh-Hans" => "未找到歌词", "en" => "No lyrics found" }, style: title3, font_size: 22, bold: true, align: center)
                                                    if app.lyric_note != "" {
                                                        Text(content: app.lyric_note, style: body, emphasis: secondary, align: center, lines: 2)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "本地与在线歌词源都没有提供歌词。", "en" => "Neither local files nor online sources provided lyrics." }, style: body, emphasis: secondary, align: center, lines: 2)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Column(padding_x: 28, padding_y: 22) {
                                Row(gap: 8, align: center) {
                                    IconButton(id: now_collapse_expanded, icon: "chevron.down", label: tr! { "zh-Hans" => "返回", "en" => "Back" }, variant: now_back, height: 44, font_size: 16) => app.back()
                                    Spacer
                                }
                            }
                        }
                    }
                    Layout(size: large) {
                        Stack(align: top) {
                            Row(max_width: 2200, gap: 0, padding_x: 110, padding_y: 42, align: top) {
                                Column(width: 540) {
                                    ScrollView(axis: vertical, indicators: hidden) {
                                        Column(gap: 26) {
                                            now_cover_large(app: app)
                                            now_info_large(app: app)
                                            now_actions(app: app)
                                            now_controls(app: app)
                                        }
                                    }
                                }
                                Spacer
                                Column(width: 960) {
                                    if app.has_lyrics {
                                        ScrollView(axis: vertical, indicators: hidden, scroll_to: app.current_lyric_id, scroll_key: app.lyric_scroll_tick, anchor: 0.5, browsing: draft.lyrics_browsing) {
                                            Column(gap: 38, padding_y: 32) {
                                                ForEach(items: app.lyrics, key: id) |line| {
                                                    lyric_line_large(app: app, line: line)
                                                }
                                                Text(content: tr! { "zh-Hans" => "歌词来源 · {source}", "en" => "Lyrics source · {source}"; source: app.lyric_source }, style: caption, font_size: 15, emphasis: secondary)
                                            }
                                        }
                                    } else {
                                        Stack(width: 960, height: 880, align: center) {
                                            Column(gap: 12, align: center) {
                                                if app.lyrics_instrumental {
                                                    Text(content: tr! { "zh-Hans" => "纯音乐", "en" => "Instrumental" }, style: title3, font_size: 28, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "请欣赏~", "en" => "Please enjoy~" }, style: body, font_size: 20, emphasis: secondary, align: center, lines: 2)
                                                } else if app.lyrics_lookup_busy {
                                                    Text(content: tr! { "zh-Hans" => "正在查找歌词", "en" => "Looking for lyrics" }, style: title3, font_size: 28, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "正在使用本地歌词与在线歌词源查找匹配内容", "en" => "Looking for a match in local and online lyrics sources" }, style: body, font_size: 20, emphasis: secondary, align: center, lines: 2)
                                                } else {
                                                    Text(content: tr! { "zh-Hans" => "未找到歌词", "en" => "No lyrics found" }, style: title3, font_size: 28, bold: true, align: center)
                                                    if app.lyric_note != "" {
                                                        Text(content: app.lyric_note, style: body, font_size: 20, emphasis: secondary, align: center, lines: 2)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "本地与在线歌词源都没有提供歌词。", "en" => "Neither local files nor online sources provided lyrics." }, style: body, font_size: 20, emphasis: secondary, align: center, lines: 2)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Column(padding_x: 36, padding_y: 28) {
                                Row(gap: 8, align: center) {
                                    IconButton(id: now_collapse_large, icon: "chevron.down", label: tr! { "zh-Hans" => "返回", "en" => "Back" }, variant: now_back, height: 50, font_size: 18) => app.back()
                                    Spacer
                                }
                            }
                        }
                    }
                    Layout(size: medium) {
                        Stack(align: top) {
                            Row(max_width: 1120, gap: 0, padding_x: 36, padding_y: 26, align: top) {
                                Column(width: 300) {
                                    ScrollView(axis: vertical, indicators: hidden) {
                                        Column(gap: 16) {
                                            now_cover_medium(app: app)
                                            now_info(app: app)
                                            now_actions(app: app)
                                            now_controls(app: app)
                                        }
                                    }
                                }
                                Spacer
                                Column(width: 480) {
                                    if app.has_lyrics {
                                        ScrollView(axis: vertical, indicators: hidden, scroll_to: app.current_lyric_id, scroll_key: app.lyric_scroll_tick, anchor: 0.5, browsing: draft.lyrics_browsing) {
                                            Column(gap: 20, padding_y: 20) {
                                                ForEach(items: app.lyrics, key: id) |line| {
                                                    lyric_line(app: app, line: line)
                                                }
                                                Text(content: tr! { "zh-Hans" => "歌词来源 · {source}", "en" => "Lyrics source · {source}"; source: app.lyric_source }, style: caption, emphasis: secondary)
                                            }
                                        }
                                    } else {
                                        Stack(width: 480, height: 640, align: center) {
                                            Column(gap: 8, align: center) {
                                                if app.lyrics_instrumental {
                                                    Text(content: tr! { "zh-Hans" => "纯音乐", "en" => "Instrumental" }, style: title3, font_size: 20, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "请欣赏~", "en" => "Please enjoy~" }, style: body, font_size: 15, emphasis: secondary, align: center, lines: 2)
                                                } else if app.lyrics_lookup_busy {
                                                    Text(content: tr! { "zh-Hans" => "正在查找歌词", "en" => "Looking for lyrics" }, style: title3, font_size: 20, bold: true, align: center)
                                                    Text(content: tr! { "zh-Hans" => "正在使用本地歌词与在线歌词源查找匹配内容", "en" => "Looking for a match in local and online lyrics sources" }, style: body, font_size: 15, emphasis: secondary, align: center, lines: 2)
                                                } else {
                                                    Text(content: tr! { "zh-Hans" => "未找到歌词", "en" => "No lyrics found" }, style: title3, font_size: 20, bold: true, align: center)
                                                    if app.lyric_note != "" {
                                                        Text(content: app.lyric_note, style: body, font_size: 15, emphasis: secondary, align: center, lines: 2)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "本地与在线歌词源都没有提供歌词。", "en" => "Neither local files nor online sources provided lyrics." }, style: body, font_size: 15, emphasis: secondary, align: center, lines: 2)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Column(padding_x: 20, padding_y: 18) {
                                Row(gap: 8, align: center) {
                                    IconButton(id: now_collapse_medium, icon: "chevron.down", label: tr! { "zh-Hans" => "返回", "en" => "Back" }, variant: now_back, height: 42, font_size: 16) => app.back()
                                    Spacer
                                }
                            }
                        }
                    }
                    Layout(size: compact) {
                        Column(gap: 0) {
                            Row(gap: 6, align: center, padding_x: 16, padding_y: 6) {
                                IconButton(id: now_collapse, icon: "chevron.down", label: tr! { "zh-Hans" => "返回", "en" => "Back" }, variant: now_back, height: 42, font_size: 16) => app.back()
                                Spacer
                                PopoverButton(id: now_more, label: tr! { "zh-Hans" => "更多", "en" => "More" }, icon: "ellipsis", prominence: plain, shape: capsule, height: 40, placement: below, open: draft.now_more_open) {
                                    Column(gap: 2, width: 220) {
                                        if app.has_lyrics {
                                            Button(id: now_show_cover, label: tr! { "zh-Hans" => "封面", "en" => "Cover" }, variant: menurow, width: fill) {
                                                Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                                    Column(width: 22) {
                                                        if !draft.now_lyrics_view {
                                                            Label(title: tr! { "zh-Hans" => "已选", "en" => "Selected" }, icon: "checkmark", display: icon, color: accent)
                                                        }
                                                    }
                                                    if !draft.now_lyrics_view {
                                                        Text(content: tr! { "zh-Hans" => "封面", "en" => "Cover" }, style: body, color: accent, bold: true)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "封面", "en" => "Cover" }, style: body)
                                                    }
                                                }
                                            } => draft.now_lyrics_view.set(false)
                                            Button(id: now_show_lyrics, label: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, variant: menurow, width: fill) {
                                                Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                                    Column(width: 22) {
                                                        if draft.now_lyrics_view {
                                                            Label(title: tr! { "zh-Hans" => "已选", "en" => "Selected" }, icon: "checkmark", display: icon, color: accent)
                                                        }
                                                    }
                                                    if draft.now_lyrics_view {
                                                        Text(content: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, style: body, color: accent, bold: true)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, style: body)
                                                    }
                                                }
                                            } => draft.now_lyrics_view.set(true)
                                            if app.has_lyrics_translation || app.has_lyrics_romanization {
                                                Divider
                                            }
                                            if app.has_lyrics_translation {
                                                Button(id: now_lyrics_translation, label: tr! { "zh-Hans" => "翻译", "en" => "Translation" }, variant: menurow, width: fill) {
                                                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                                        Column(width: 22) {
                                                            if app.lyrics_show_translation {
                                                                Label(title: tr! { "zh-Hans" => "已开启", "en" => "On" }, icon: "checkmark", display: icon, color: accent)
                                                            }
                                                        }
                                                        if app.lyrics_show_translation {
                                                        Text(content: tr! { "zh-Hans" => "翻译", "en" => "Translation" }, style: body, color: accent, bold: true)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "翻译", "en" => "Translation" }, style: body)
                                                    }
                                                    }
                                                } => app.set_lyrics_translation(!app.lyrics_show_translation)
                                            }
                                            if app.has_lyrics_romanization {
                                                Button(id: now_lyrics_romanization, label: tr! { "zh-Hans" => "罗马音", "en" => "Romanization" }, variant: menurow, width: fill) {
                                                    Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                                        Column(width: 22) {
                                                            if app.lyrics_show_romanization {
                                                                Label(title: tr! { "zh-Hans" => "已开启", "en" => "On" }, icon: "checkmark", display: icon, color: accent)
                                                            }
                                                        }
                                                        if app.lyrics_show_romanization {
                                                        Text(content: tr! { "zh-Hans" => "罗马音", "en" => "Romanization" }, style: body, color: accent, bold: true)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "罗马音", "en" => "Romanization" }, style: body)
                                                    }
                                                    }
                                                } => app.set_lyrics_romanization(!app.lyrics_show_romanization)
                                            }
                                            Divider
                                        }
                                        Button(id: now_info_toggle, label: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, variant: menurow, width: fill) {
                                            Row(gap: 10, padding_x: 12, padding_y: 10, align: center) {
                                                Column(width: 22) {}
                                                Text(content: tr! { "zh-Hans" => "歌曲信息", "en" => "Track info" }, style: body)
                                            }
                                        } => draft.now_info_open.toggle()
                                    }
                                } => draft.now_more_open.toggle()
                            }
                            Watch(value: draft.now_lyrics_view) => draft.now_more_open.set(false)
                            Watch(value: app.lyrics_show_translation) => draft.now_more_open.set(false)
                            Watch(value: app.lyrics_show_romanization) => draft.now_more_open.set(false)
                            Watch(value: draft.now_info_open) => draft.now_more_open.set(false)
                            ScrollView(axis: vertical, indicators: hidden, scroll_to: app.current_lyric_id, scroll_key: app.lyric_scroll_tick, anchor: 0.5, browsing: draft.lyrics_browsing) {
                                if app.has_lyrics && draft.now_lyrics_view {
                                    Column(gap: 16, padding_x: 20, padding_y: 8) {
                                        Text(content: tr! { "zh-Hans" => "歌词", "en" => "Lyrics" }, style: caption, emphasis: secondary)
                                        Column(gap: 18, padding_y: 8) {
                                            ForEach(items: app.lyrics, key: id) |line| {
                                                lyric_line_compact(app: app, line: line)
                                            }
                                        }
                                        Text(content: tr! { "zh-Hans" => "歌词来源 · {source}", "en" => "Lyrics source · {source}"; source: app.lyric_source }, style: caption, emphasis: secondary)
                                    }
                                } else {
                                    Column(gap: 16, padding_x: 20, padding_y: 8) {
                                        Row(gap: 0, align: center) {
                                            Spacer
                                            now_cover_compact(app: app)
                                            Spacer
                                        }
                                        if app.has_lyrics {
                                            lyric_preview(app: app)
                                        }
                                    }
                                }
                            }
                            Column(gap: 10, padding_x: 20, padding_y: 12) {
                                if !(app.has_lyrics && draft.now_lyrics_view) {
                                    now_info_compact(app: app)
                                    now_actions_compact(app: app)
                                }
                                now_controls_compact(app: app)
                            }
                        }
                    }
                }
            } else {
                // Keep a scroll view in this branch too so the stage, not just
                // the empty message, occupies the remaining content height.
                Stack(align: top) {
                    ScrollView(axis: vertical, indicators: hidden) {
                        Column(gap: 12, padding_x: 40, padding_y: 180, align: center) {
                            Text(content: tr! { "zh-Hans" => "♪", "en" => "♪" }, style: large_title, color: accent, font_size: 72)
                            Text(content: tr! { "zh-Hans" => "还没有正在播放的歌曲", "en" => "Nothing is playing yet" }, style: title2, bold: true)
                            Text(content: tr! { "zh-Hans" => "去音乐库挑一首，或从第一首开始播放本地曲库。", "en" => "Pick a song in the library, or play the local library from the top." }, style: body, emphasis: secondary)
                            Button(id: now_play_first, label: tr! { "zh-Hans" => "从第一首播放", "en" => "Play from first" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_first()
                        }
                    }
                    Column(padding_x: 24, padding_y: 20) {
                        Row(gap: 8, align: center) {
                            IconButton(id: now_collapse_empty, icon: "chevron.down", label: tr! { "zh-Hans" => "返回", "en" => "Back" }, variant: now_back, height: 44, font_size: 16) => app.back()
                            Spacer
                        }
                    }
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
                if window.compact {
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: title, bold: true)
                        Text(content: tr! { "zh-Hans" => "本地歌单与在线来源", "en" => "Local playlists and online sources" }, style: caption, emphasis: secondary)
                    }
                } else {
                    Column(gap: 2) {
                        Text(content: tr! { "zh-Hans" => "我的歌单", "en" => "PLAYLISTS" }, style: caption, emphasis: secondary)
                        Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlists" }, style: title, bold: true)
                    }
                }
                Spacer
                if !window.compact {
                    Text(content: app.status, style: caption, emphasis: secondary)
                }
            }
            Stack(variant: panel) {
                Column(gap: 10, padding: 16) {
                    Text(content: tr! { "zh-Hans" => "新建歌单", "en" => "New playlist" }, style: headline, bold: true)
                    Adaptive(id: playlist_compose_row) {
                        Layout(size: expanded) {
                            Row(gap: 8, align: center) {
                                TextInput(
                                    id: new_playlist_input,
                                    label: tr! { "zh-Hans" => "新歌单名称", "en" => "New playlist name" },
                                    label_hidden: true,
                                    value: draft.new_playlist_name,
                                    prompt: tr! { "zh-Hans" => "给新歌单起个名字", "en" => "Name your playlist" },
                                    submit: clear
                                ) => app.create_playlist(draft.new_playlist_name)
                                Button(id: create_playlist, label: tr! { "zh-Hans" => "创建歌单", "en" => "Create playlist" }, icon: "plus", prominence: prominent) => app.create_playlist(draft.new_playlist_name)
                            }
                        }
                        Layout(size: compact) {
                            Column(gap: 8) {
                                TextInput(
                                    id: new_playlist_input,
                                    label: tr! { "zh-Hans" => "新歌单名称", "en" => "New playlist name" },
                                    label_hidden: true,
                                    value: draft.new_playlist_name,
                                    prompt: tr! { "zh-Hans" => "给新歌单起个名字", "en" => "Name your playlist" },
                                    submit: clear
                                ) => app.create_playlist(draft.new_playlist_name)
                                Button(id: create_playlist, label: tr! { "zh-Hans" => "创建歌单", "en" => "Create playlist" }, icon: "plus", prominence: prominent, width: fill) => app.create_playlist(draft.new_playlist_name)
                            }
                        }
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
                                        Column(width: 40, height: 40, align: center, padding_y: 9) {
                                            Label(title: playlist.name, icon: "music.note.list", display: icon, color: accent)
                                        }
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
            remote_playlists_section(app: app)
        }
    }
}

#[component]
pub fn remote_playlists_section(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 10) {
            Row(gap: 10, align: center) {
                Column(gap: 2) {
                    if !window.compact {
                        Text(content: tr! { "zh-Hans" => "LUA 来源", "en" => "LUA SOURCES" }, style: caption, emphasis: secondary)
                    }
                    Text(content: tr! { "zh-Hans" => "远程歌单", "en" => "Remote playlists" }, style: headline, bold: true)
                }
                Spacer
                if app.has_remote_playlist_sources {
                    Button(id: sync_remote_playlists, label: tr! { "zh-Hans" => "同步远程歌单", "en" => "Sync remote playlists" }, icon: "arrow.clockwise", enabled: !app.remote_playlists_syncing) => app.sync_remote_playlists()
                }
            }
            if app.remote_playlists_status != "" {
                Text(content: app.remote_playlists_status, style: caption, emphasis: secondary, lines: 2)
            }
            if app.has_remote_playlist_sources {
                ForEach(items: app.remote_playlist_sources, key: id) |source| {
                    Stack(variant: panel) {
                        Column(gap: 10, padding: 14) {
                            if source.has_playlists {
                                Button(id: toggle_remote_playlist_source, label: tr! { "zh-Hans" => "展开或收起 {source} 的歌单", "en" => "Expand or collapse {source} playlists"; source: source.name }, variant: trackbtn, width: fill) {
                                    Row(gap: 10, padding_x: 12, padding_y: 4, align: center) {
                                        Stack(variant: logo, width: 38, height: 38) {
                                            Column(width: 38, height: 38, align: center, padding_y: 8) {
                                                Label(title: source.name, icon: "music.note.list", display: icon, color: accent)
                                            }
                                        }
                                        Column(gap: 2) {
                                            Text(content: source.name, style: headline, bold: true, lines: 1)
                                            Text(content: source.detail, style: caption, emphasis: secondary, lines: 1)
                                        }
                                        Spacer
                                        Text(content: source.status, style: caption, emphasis: secondary, lines: 2)
                                        if source.collapsed {
                                            if window.compact {
                                                Label(title: tr! { "zh-Hans" => "展开", "en" => "Expand" }, icon: "chevron.down", display: icon)
                                            } else {
                                                Row(gap: 4, align: center) {
                                                    Text(content: tr! { "zh-Hans" => "展开", "en" => "Expand" }, style: caption, emphasis: secondary)
                                                    Label(title: tr! { "zh-Hans" => "展开", "en" => "Expand" }, icon: "chevron.down", display: icon)
                                                }
                                            }
                                        } else {
                                            if window.compact {
                                                Label(title: tr! { "zh-Hans" => "收起", "en" => "Collapse" }, icon: "chevron.up", display: icon)
                                            } else {
                                                Row(gap: 4, align: center) {
                                                    Text(content: tr! { "zh-Hans" => "收起", "en" => "Collapse" }, style: caption, emphasis: secondary)
                                                    Label(title: tr! { "zh-Hans" => "收起", "en" => "Collapse" }, icon: "chevron.up", display: icon)
                                                }
                                            }
                                        }
                                    }
                                } => app.toggle_remote_playlist_source(source.id)
                            } else {
                                Row(gap: 10, align: center) {
                                    Stack(variant: logo, width: 38, height: 38) {
                                        Column(width: 38, height: 38, align: center, padding_y: 8) {
                                            Label(title: source.name, icon: "music.note.list", display: icon, color: accent)
                                        }
                                    }
                                    Column(gap: 2) {
                                        Text(content: source.name, style: headline, bold: true, lines: 1)
                                        Text(content: source.detail, style: caption, emphasis: secondary, lines: 1)
                                    }
                                    Spacer
                                    Text(content: source.status, style: caption, emphasis: secondary, lines: 2)
                                }
                            }
                            if source.has_playlists && !source.collapsed {
                                Column(gap: 6) {
                                    ForEach(items: source.playlists, key: id) |playlist| {
                                        Button(id: open_remote_playlist, label: playlist.name, variant: trackbtn, width: fill) {
                                            Row(gap: 12, padding_x: 12, padding_y: 10, align: center) {
                                                Stack(variant: logo, width: 34, height: 34) {
                                                    Column(width: 34, height: 34, align: center, padding_y: 7) {
                                                        Label(title: playlist.name, icon: "music.note.list", display: icon, color: accent)
                                                    }
                                                }
                                                Column(gap: 2) {
                                                    Text(content: playlist.name, style: body, bold: true, lines: 1)
                                                    Text(content: playlist.description, style: caption, emphasis: secondary, lines: 1)
                                                }
                                                Spacer
                                                Text(content: playlist.count, style: caption, emphasis: secondary)
                                                Label(title: tr! { "zh-Hans" => "打开远程歌单", "en" => "Open remote playlist" }, icon: "chevron.right", display: icon)
                                            }
                                        } => app.open_playlist(playlist.id)
                                    }
                                }
                            }
                            if !source.has_playlists {
                                Text(content: source.empty_note, style: body, emphasis: secondary)
                            }
                        }
                    }
                }
            } else {
                Stack(variant: note) {
                    Column(gap: 8, padding: 16) {
                        if app.lua_enabled {
                            Text(content: tr! { "zh-Hans" => "安装、启用并登录声明歌单能力的 Lua 插件后，远程歌单会按来源显示在这里。", "en" => "Install, enable and sign in to a Lua plugin that declares playlist support; its remote playlists will appear here grouped by source." }, style: body, emphasis: secondary)
                        } else {
                            Text(content: tr! { "zh-Hans" => "启用 Lua 插件并登录在线音乐账号后，远程歌单会按来源显示在这里。", "en" => "Enable Lua plugins and sign in to an online music account; remote playlists will appear here grouped by source." }, style: body, emphasis: secondary)
                        }
                        Button(id: remote_playlists_settings, label: tr! { "zh-Hans" => "打开 Lua 插件设置", "en" => "Open Lua plugin settings" }, icon: "puzzlepiece.extension") => app.go(Page::Settings)
                    }
                }
            }
        }
    }
}

#[component]
pub fn playlist_detail_page(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        if app.playlist_remote {
            remote_playlist_detail_page(app: app)
        } else {
            Column(gap: 16) {
            Row(gap: 10, align: center) {
                Button(id: playlist_back, label: tr! { "zh-Hans" => "返回歌单列表", "en" => "Back to playlists" }, icon: "chevron.left") => app.back()
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            if draft.delete_playlist_id != "" && draft.delete_playlist_id == app.playlist_id {
                Alert(
                    title: tr! { "zh-Hans" => "删除这个歌单？", "en" => "Delete this playlist?" },
                    message: tr! { "zh-Hans" => "“{name}”及其中的曲目列表会被移除，本地歌曲文件不会受到影响。", "en" => "“{name}” and its track list will be removed; your local audio files are untouched."; name: app.playlist_name }
                ) {
                    AlertAction(id: delete_playlist_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.delete_playlist_id.set("")
                    AlertAction(id: delete_playlist_confirm, label: tr! { "zh-Hans" => "删除", "en" => "Delete" }, role: destructive) => app.delete_playlist(app.playlist_id)
                } => draft.delete_playlist_id.set("")
            }
            Stack(variant: hero) {
                Column(gap: 10, padding: 24) {
                    Adaptive(id: playlist_hero_row) {
                        Layout(size: expanded) {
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
                                    Button(id: playlist_delete, label: tr! { "zh-Hans" => "删除歌单", "en" => "Delete playlist" }, icon: "trash", role: destructive) => draft.delete_playlist_id.set(app.playlist_id)
                                }
                            }
                        }
                        Layout(size: compact) {
                            Column(gap: 10) {
                                Column(gap: 4) {
                                    Text(content: tr! { "zh-Hans" => "歌单", "en" => "Playlist" }, style: caption, color: accent)
                                    Text(content: app.playlist_name, style: title, bold: true)
                                    Text(content: app.playlist_description, style: body, emphasis: secondary)
                                    Text(content: app.playlist_count, style: caption, emphasis: secondary)
                                }
                                Flow(gap: 8) {
                                    Button(id: playlist_play, label: tr! { "zh-Hans" => "播放歌单", "en" => "Play playlist" }, icon: "play.fill", prominence: prominent, enabled: app.has_tracks) => app.play_playlist(app.playlist_id)
                                    Button(id: playlist_add_current, label: tr! { "zh-Hans" => "添加当前播放", "en" => "Add current song" }, icon: "plus", enabled: app.has_current) => app.add_current_to_playlist(app.playlist_id)
                                    Button(id: playlist_delete, label: tr! { "zh-Hans" => "删除歌单", "en" => "Delete playlist" }, icon: "trash", role: destructive) => draft.delete_playlist_id.set(app.playlist_id)
                                }
                            }
                        }
                    }
                    Adaptive(id: playlist_rename_row) {
                        Layout(size: expanded) {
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
                        }
                        Layout(size: compact) {
                            Column(gap: 8) {
                                TextInput(
                                    id: playlist_rename_input,
                                    label: tr! { "zh-Hans" => "新歌单名称", "en" => "New playlist name" },
                                    label_hidden: true,
                                    value: draft.rename_playlist,
                                    prompt: tr! { "zh-Hans" => "输入新的歌单名称", "en" => "Enter a new playlist name" },
                                    submit: clear
                                ) => app.rename_playlist(app.playlist_id, draft.rename_playlist)
                                Button(id: playlist_rename, label: tr! { "zh-Hans" => "重命名", "en" => "Rename" }, icon: "square.and.pencil", width: fill) => app.rename_playlist(app.playlist_id, draft.rename_playlist)
                            }
                        }
                    }
                    Text(content: app.feedback, style: caption, emphasis: secondary)
                }
            }
            if app.has_tracks {
                Stack(variant: panel) {
                    Reorderable(
                        id: playlist_list,
                        label: tr! { "zh-Hans" => "歌单曲目", "en" => "Playlist tracks" },
                        items: app.tracks,
                        key: id,
                        move_from: draft.playlist_from,
                        move_to: draft.playlist_to,
                        move_buttons: false
                    ) |track| {
                        playlist_track_row(app: app, track: track)
                    } => app.reorder_playlist(app.playlist_id, draft.playlist_from, draft.playlist_to)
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
}

#[component]
pub fn remote_playlist_detail_page(app: lilt::Client) -> impl View {
    ui! {
        Column(gap: 16) {
            Row(gap: 10, align: center) {
                Button(id: remote_playlist_back, label: tr! { "zh-Hans" => "返回歌单列表", "en" => "Back to playlists" }, icon: "chevron.left") => app.back()
                Spacer
                Text(content: app.status, style: caption, emphasis: secondary)
            }
            Stack(variant: hero) {
                Column(gap: 10, padding: 24) {
                    Text(content: tr! { "zh-Hans" => "远程歌单 · {source}", "en" => "Remote playlist · {source}"; source: app.playlist_source_name }, style: caption, color: accent)
                    Text(content: app.playlist_name, style: title, bold: true)
                    Text(content: app.playlist_description, style: body, emphasis: secondary)
                    Text(content: app.playlist_count, style: caption, emphasis: secondary)
                    Flow(gap: 8) {
                        Button(id: remote_playlist_play, label: tr! { "zh-Hans" => "播放第一首", "en" => "Play first song" }, icon: "play.fill", prominence: prominent, enabled: app.has_remote_playlist_tracks) => app.play_remote_playlist(app.playlist_id)
                        Button(id: remote_playlist_refresh, label: tr! { "zh-Hans" => "刷新曲目", "en" => "Refresh songs" }, icon: "arrow.clockwise", enabled: !app.playlist_online_loading) => app.refresh_remote_playlist(app.playlist_id)
                    }
                    Text(content: app.playlist_online_status, style: caption, emphasis: secondary, lines: 2)
                }
            }
            if app.has_remote_playlist_tracks {
                Stack(variant: panel) {
                    Column(gap: 0) {
                        ForEach(items: app.remote_playlist_tracks, key: id) |track| {
                            online_track_row(app: app, track: track)
                        }
                    }
                }
                Row(gap: 10, align: center) {
                    Button(id: remote_playlist_prev, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.has_prev) => app.previous_page()
                    Text(content: app.page_label, style: caption, emphasis: secondary)
                    Button(id: remote_playlist_next, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.has_next) => app.next_page()
                }
            } else {
                Stack(variant: panel) {
                    Column(gap: 6, padding: 24) {
                        Text(content: tr! { "zh-Hans" => "还没有缓存的远程曲目", "en" => "No remote songs cached yet" }, style: headline, bold: true)
                        Text(content: app.playlist_online_status, style: body, emphasis: secondary, lines: 3)
                    }
                }
            }
        }
    }
}

#[component]
pub fn playlist_track_row(app: lilt::Client, track: lilt::TrackRow) -> impl View {
    ui! {
        Row(gap: 2, align: center) {
            Button(id: playlist_play_row, label: track.title, variant: trackbtn, width: fill) {
                Row(gap: 12, padding_x: 16, padding_y: 9, align: center) {
                    Column(width: 34) {
                        if track.id == app.current_id {
                            Label(title: tr! { "zh-Hans" => "正在播放", "en" => "Now playing" }, icon: "speaker.wave.2", display: icon, color: accent)
                        } else {
                            Text(content: track.index, style: caption, emphasis: secondary)
                        }
                    }
                    Stack(variant: song_title) {
                        if !(window.expanded || window.large) {
                            Column(gap: 1) {
                                if track.id == app.current_id {
                                    Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                                } else {
                                    Text(content: track.title, style: body, bold: true, lines: 1)
                                }
                                Text(content: tr! { "zh-Hans" => "{artist} · {duration}", "en" => "{artist} · {duration}"; artist: track.artist, duration: track.duration }, style: caption, emphasis: secondary, lines: 1)
                            }
                        } else {
                            Column(width: 200) {
                                if track.id == app.current_id {
                                    Text(content: track.title, style: body, bold: true, color: accent, lines: 1)
                                } else {
                                    Text(content: track.title, style: body, bold: true, lines: 1)
                                }
                            }
                        }
                    }
                    if (window.expanded || window.large) {
                        Column(width: 140) {
                            Text(content: track.artist, style: body, emphasis: secondary, lines: 1)
                        }
                        Column(width: 130) {
                            Text(content: track.album, style: body, emphasis: secondary, lines: 1)
                        }
                    }
                    Spacer
                    if (window.expanded || window.large) {
                        Column(width: 52) {
                            Text(content: track.duration, style: caption, emphasis: secondary)
                        }
                    }
                }
            } => app.play_track(track.id)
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
                    if !window.compact {
                        Text(content: tr! { "zh-Hans" => "偏好设置", "en" => "SETTINGS" }, style: caption, emphasis: secondary)
                    }
                    Text(content: app.settings_section, style: title, bold: true)
                }
                Spacer
                if !window.compact {
                    Text(content: tr! { "zh-Hans" => "版本 {version}", "en" => "Version {version}"; version: window.app_version }, style: caption, emphasis: secondary)
                }
            }
            if app.settings_section == SettingsSection::Overview {
                Text(content: tr! { "zh-Hans" => "把播放器调成你的样子：外观、声音、来源与曲库。", "en" => "Tune the player to your taste: appearance, sound, sources and library." }, style: body, emphasis: secondary)
                Text(content: tr! { "zh-Hans" => "浏览设置", "en" => "Browse settings" }, style: caption, emphasis: secondary)
                Grid(min_width: 280, gap: 14) {
                    Button(id: settings_appearance_btn, label: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, icon: "paintpalette", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "外观", "en" => "Appearance" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "显示模式 · 动态专辑色", "en" => "Display mode · album accent" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入外观设置", "en" => "Open appearance" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Appearance)
                    Button(id: settings_audio_btn, label: tr! { "zh-Hans" => "音频", "en" => "Audio" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "音频", "en" => "Audio" }, icon: "waveform", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "音频", "en" => "Audio" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "音量 · 播放模式 · 输出", "en" => "Volume · play mode · output" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入音频设置", "en" => "Open audio" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Audio)
                    Button(id: settings_network_btn, label: tr! { "zh-Hans" => "网络", "en" => "Network" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "网络", "en" => "Network" }, icon: "globe", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "网络", "en" => "Network" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "代理", "en" => "Proxy" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入网络设置", "en" => "Open network" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Network)
                    Button(id: settings_plugins_btn, label: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "单个开关 · 本地插件 · Lua 控制台", "en" => "Per-plugin switches · local plugins · Lua console" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入 Lua 插件设置", "en" => "Open Lua plugins" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Plugins)
                    Button(id: settings_account_btn, label: tr! { "zh-Hans" => "账户与扩展", "en" => "Account and extensions" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "账户与扩展", "en" => "Account and extensions" }, icon: "person.crop.circle", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "账户与扩展", "en" => "Account and extensions" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "音乐平台 · Cookie 登录", "en" => "Music Platform · cookie sign-in" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入账户设置", "en" => "Open account" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Account)
                    Button(id: settings_storage_btn, label: tr! { "zh-Hans" => "存储", "en" => "Storage" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "存储", "en" => "Storage" }, icon: "folder", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "存储", "en" => "Storage" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "音乐文件夹 · 扫描 · 封面缓存", "en" => "Music folder · scanning · cover cache" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入存储设置", "en" => "Open storage" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Storage)
                    Button(id: settings_updates_btn, label: tr! { "zh-Hans" => "更新", "en" => "Updates" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "更新", "en" => "Updates" }, icon: "arrow.down.circle", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "更新", "en" => "Updates" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "Sulafat 主程序 · Lua 插件", "en" => "Sulafat app · Lua plugins" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "进入更新设置", "en" => "Open updates" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::Updates)
                    Button(id: settings_about_btn, label: tr! { "zh-Hans" => "关于 Sulafat", "en" => "About Sulafat" }, variant: settingscard, width: fill) {
                        Row(gap: 14, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 44, height: 44) {
                                Column(width: 44, height: 44, align: center, padding_y: 10) {
                                    Label(title: tr! { "zh-Hans" => "关于 Sulafat", "en" => "About Sulafat" }, icon: "info.circle", display: icon, color: on_accent)
                                }
                            }
                            Column(gap: 2) {
                                Text(content: tr! { "zh-Hans" => "关于 Sulafat", "en" => "About Sulafat" }, style: headline, bold: true)
                                Text(content: tr! { "zh-Hans" => "版本 · 开源信息与边界", "en" => "Version · open-source info and scope" }, style: caption, emphasis: secondary)
                            }
                            Spacer
                            Label(title: tr! { "zh-Hans" => "查看关于", "en" => "Open about" }, icon: "chevron.right", display: icon)
                        }
                    } => app.set_settings_section(SettingsSection::About)
                }
            }
            if app.settings_section == SettingsSection::Appearance {
                Column(gap: 14) {
                    Column(gap: 4) {
                        Text(content: tr! { "zh-Hans" => "外观与主题", "en" => "Appearance and theme" }, style: title, bold: true)
                        Text(content: tr! { "zh-Hans" => "默认跟随系统；也可以为 Sulafat 单独固定浅色或深色。", "en" => "Follow the system by default, or pin Sulafat to light or dark on its own." }, style: body, emphasis: secondary)
                    }
                    Stack(variant: hero) {
                        Row(gap: 18, padding: 20, align: center) {
                            if app.has_cover {
                                Image(source: app.cover, label: app.current_album, width: 72, height: 72, fit: cover, corner: 16)
                            } else {
                                Stack(variant: swatch, width: 72, height: 72) {
                                    Row(gap: 0, align: center) { Spacer }
                                }
                            }
                            Column(gap: 4) {
                                Text(content: tr! { "zh-Hans" => "专辑色调", "en" => "ALBUM PALETTE" }, style: caption, color: accent, bold: true)
                                Text(content: tr! { "zh-Hans" => "此刻的色调", "en" => "The colour right now" }, style: headline, bold: true)
                                if app.has_current {
                                    Text(content: tr! { "zh-Hans" => "封面变色，整座播放器跟着换装。当前：{album}", "en" => "The cover changes colour and the whole player follows. Now playing: {album}"; album: app.current_album }, style: body, emphasis: secondary, lines: 1)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "点一首带封面的歌，按钮、进度条与高亮会一起换色。", "en" => "Play a track with album art and the buttons, progress and highlights will follow its colour." }, style: body, emphasis: secondary, lines: 1)
                                }
                            }
                            Spacer
                        }
                    }
                    Text(content: tr! { "zh-Hans" => "显示", "en" => "Display" }, style: caption, emphasis: secondary)
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            Adaptive(id: appearance_mode_row) {
                                Layout(size: expanded) {
                                    Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "显示模式", "en" => "Display mode" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "跟随系统时，系统切换浅色或深色，Sulafat 立即一起变化。", "en" => "When following the system, Sulafat changes the moment the system switches between light and dark." }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Picker(id: appearance_picker, label: tr! { "zh-Hans" => "显示模式", "en" => "Display mode" }, selected: app.appearance, style: chips, shape: capsule, label_hidden: true) => app.set_appearance(app.appearance)
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 10, padding_x: 16, padding_y: 14) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "显示模式", "en" => "Display mode" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "跟随系统时，系统切换浅色或深色，Sulafat 立即一起变化。", "en" => "When following the system, Sulafat changes the moment the system switches between light and dark." }, style: caption, emphasis: secondary)
                                        }
                                        Picker(id: appearance_picker, label: tr! { "zh-Hans" => "显示模式", "en" => "Display mode" }, selected: app.appearance, style: chips, shape: capsule, label_hidden: true) => app.set_appearance(app.appearance)
                                    }
                                }
                            }
                            if app.borderless_window_supported {
                                Divider
                            }
                            if app.borderless_window_supported {
                                Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                    Column(gap: 2) {
                                        Text(content: tr! { "zh-Hans" => "开启无边框窗口", "en" => "Borderless window" }, style: body, bold: true)
                                        Text(content: tr! { "zh-Hans" => "关闭后使用系统原生窗口边框和标题栏", "en" => "When off, use the system's native window frame and title bar." }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                    Switch(id: borderless_window_toggle, label: tr! { "zh-Hans" => "开启无边框窗口", "en" => "Borderless window" }, label_hidden: true, checked: app.borderless_window) => app.set_borderless_window(app.borderless_window)
                                }
                            }
                            if app.tray_supported {
                                Divider
                            }
                            if app.tray_supported {
                                Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                    Column(gap: 2) {
                                        Text(content: tr! { "zh-Hans" => "退出时最小化", "en" => "Minimize on exit" }, style: body, bold: true)
                                        Text(content: tr! { "zh-Hans" => "关闭主窗口时最小化到系统托盘，而不是直接退出。首次退出时会询问一次，之后可在此更改。", "en" => "Minimize to the system tray when closing the main window instead of quitting. You will be asked once on first exit and can change it here later." }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                    Switch(id: minimize_on_exit_toggle, label: tr! { "zh-Hans" => "退出时最小化", "en" => "Minimize on exit" }, label_hidden: true, checked: app.exit_minimize) => app.set_exit_minimize(app.exit_minimize)
                                }
                            }
                            Divider
                            Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "当前强调色", "en" => "Current accent" }, style: body, bold: true)
                                    if app.has_current {
                                        Text(content: tr! { "zh-Hans" => "来自《{album}》的封面；浅色与深色各有一个对比度校正后的版本。", "en" => "From the cover of {album}; light and dark each get a contrast-corrected version."; album: app.current_album }, style: caption, emphasis: secondary)
                                    } else {
                                        Text(content: tr! { "zh-Hans" => "还没有播放歌曲 · 使用 Sulafat 品牌玫红", "en" => "Nothing playing yet · Sulafat brand rose" }, style: caption, emphasis: secondary)
                                    }
                                }
                                Spacer
                                Text(content: tr! { "zh-Hans" => "随专辑封面变化", "en" => "Follows the album cover" }, style: caption, color: accent)
                                Stack(variant: swatch, width: 54, height: 26) {
                                    Row(gap: 0, align: center) { Spacer }
                                }
                            }
                            Divider
                            Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "字体", "en" => "Typeface" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "界面使用系统字体，中文与英文都由操作系统排版。", "en" => "The interface uses system fonts for both Chinese and English." }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Text(content: tr! { "zh-Hans" => "系统字体", "en" => "System typeface" }, style: caption, color: accent)
                            }
                        }
                    }
                }
            }
            if app.settings_section == SettingsSection::Audio {
                Column(gap: 12) {
                    Text(content: tr! { "zh-Hans" => "播放", "en" => "Playback" }, style: caption, emphasis: secondary)
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            Adaptive(id: settings_volume_row) {
                                Layout(size: expanded) {
                                    Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "音量", "en" => "Volume" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "0–100，更改后自动保存", "en" => "0–100, saved automatically" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Text(content: tr! { "zh-Hans" => "{volume}%", "en" => "{volume}%"; volume: app.volume }, style: body, bold: true)
                                        Column(width: 230) {
                                            Slider(id: settings_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                                        }
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 6, padding_x: 20, padding_y: 16) {
                                        Row(gap: 8, align: center) {
                                            Column(gap: 2) {
                                                Text(content: tr! { "zh-Hans" => "音量", "en" => "Volume" }, style: body, bold: true)
                                                Text(content: tr! { "zh-Hans" => "0–100，更改后自动保存", "en" => "0–100, saved automatically" }, style: caption, emphasis: secondary)
                                            }
                                            Text(content: tr! { "zh-Hans" => "{volume}%", "en" => "{volume}%"; volume: app.volume }, style: body, bold: true)
                                        }
                                        Slider(id: settings_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                                    }
                                }
                            }
                            Divider
                            Adaptive(id: settings_quality_row) {
                                Layout(size: expanded) {
                                    Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "在线音质", "en" => "Online quality" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "实际音质取决于音源与账号会员等级，超出限制时会自动回退到可用档位", "en" => "Actual quality depends on the source and account tier; requests above the limit fall back to an available tier" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Picker(id: online_quality_picker, label: tr! { "zh-Hans" => "在线音质", "en" => "Online quality" }, selected: app.online_quality, style: chips, shape: capsule, label_hidden: true) => app.set_online_quality(app.online_quality)
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 10, padding_x: 16, padding_y: 14) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "在线音质", "en" => "Online quality" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "实际音质取决于音源与账号会员等级，超出限制时会自动回退到可用档位", "en" => "Actual quality depends on the source and account tier; requests above the limit fall back to an available tier" }, style: caption, emphasis: secondary)
                                        }
                                        Picker(id: online_quality_picker, label: tr! { "zh-Hans" => "在线音质", "en" => "Online quality" }, selected: app.online_quality, style: chips, shape: capsule, label_hidden: true) => app.set_online_quality(app.online_quality)
                                    }
                                }
                            }
                            Divider
                            Adaptive(id: settings_mode_row) {
                                Layout(size: expanded) {
                                    Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "播放模式", "en" => "Play mode" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "列表循环、单曲循环、随机播放与顺序播放", "en" => "Repeat all, repeat one, shuffle and play in order" }, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        Text(content: app.mode_label, style: caption, emphasis: secondary)
                                        if app.play_mode == PlaybackMode::Shuffle {
                                            Button(id: settings_cycle_mode_shuffle, label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, icon: "shuffle") => app.cycle_mode()
                                        } else if app.play_mode == PlaybackMode::RepeatOne {
                                            Button(id: settings_cycle_mode_repeat_one, label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, icon: "repeat.1") => app.cycle_mode()
                                        } else if app.play_mode == PlaybackMode::Sequence {
                                            Button(id: settings_cycle_mode_sequence, label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, icon: "line.3.horizontal") => app.cycle_mode()
                                        } else {
                                            Button(id: settings_cycle_mode, label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, icon: "repeat") => app.cycle_mode()
                                        }
                                    }
                                }
                                Layout(size: compact) {
                                    Row(gap: 10, padding_x: 16, padding_y: 14, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "播放模式", "en" => "Play mode" }, style: body, bold: true)
                                            Text(content: tr! { "zh-Hans" => "列表循环、单曲循环、随机播放与顺序播放", "en" => "Repeat all, repeat one, shuffle and play in order" }, style: caption, emphasis: secondary)
                                        }
                                        Text(content: app.mode_label, style: caption, emphasis: secondary)
                                        if app.play_mode == PlaybackMode::Shuffle {
                                            IconButton(id: settings_cycle_mode_shuffle, icon: "shuffle", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                                        } else if app.play_mode == PlaybackMode::RepeatOne {
                                            IconButton(id: settings_cycle_mode_repeat_one, icon: "repeat.1", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                                        } else if app.play_mode == PlaybackMode::Sequence {
                                            IconButton(id: settings_cycle_mode_sequence, icon: "line.3.horizontal", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                                        } else {
                                            IconButton(id: settings_cycle_mode, icon: "repeat", label: tr! { "zh-Hans" => "切换播放模式", "en" => "Change play mode" }, prominence: plain) => app.cycle_mode()
                                        }
                                    }
                                }
                            }
                            Divider
                            Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "音频输出", "en" => "Audio output" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "由 Rust 引擎在本机解码并输出；本测试版没有均衡器或输出设备选择", "en" => "Decoded and played locally by the Rust engine; this beta has no equalizer or output-device picker" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Label(title: tr! { "zh-Hans" => "本机引擎", "en" => "Local engine" }, icon: "waveform", color: accent)
                            }
                        }
                    }
                }
            }
            if app.settings_section == SettingsSection::Network {
                Column(gap: 12) {
                    Stack(variant: panel) {
                        Column(gap: 12, padding: 20) {
                            Text(content: tr! { "zh-Hans" => "网络与代理", "en" => "Network and proxy" }, style: headline, bold: true)
                            Text(content: tr! { "zh-Hans" => "控制插件与应用访问在线服务时的地址校验策略。", "en" => "Controls how requests to online services validate resolved addresses." }, style: caption, emphasis: secondary)
                            Divider
                            Column(gap: 8) {
                                Text(content: tr! { "zh-Hans" => "代理与 Fake-IP", "en" => "Proxy and fake-IP" }, style: body, bold: true)
                                Text(content: tr! { "zh-Hans" => "Clash / Mihomo / sing-box 等代理在 Fake-IP 模式下会把域名解析到 198.18.0.0/15。默认出于安全拒绝该地址段；仅在确认使用 Fake-IP 代理时打开。透明代理（TUN/TProxy）与系统代理均适用。", "en" => "Fake-IP proxies such as Clash, Mihomo and sing-box resolve domains to 198.18.0.0/15. This range is denied by default; enable it only when you use a fake-IP proxy (system proxy, TUN or TProxy)." }, style: caption, emphasis: secondary)
                                Row(gap: 12, align: center) {
                                    Text(content: tr! { "zh-Hans" => "允许 Fake-IP (198.18.0.0/15)", "en" => "Allow fake-IP (198.18.0.0/15)" }, style: body)
                                    Spacer
                                    Switch(id: settings_allow_fake_ip, label: tr! { "zh-Hans" => "允许 Fake-IP", "en" => "Allow fake-IP" }, label_hidden: true, checked: app.allow_fake_ip) => app.set_allow_fake_ip(app.allow_fake_ip)
                                }
                            }
                            Text(content: app.feedback, style: caption, emphasis: secondary)
                        }
                    }
                }
            }
            if app.settings_section == SettingsSection::Plugins {
                Column(gap: 14) {
                    Adaptive(id: plugins_header_row) {
                        Layout(size: expanded) {
                            Row(gap: 12, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "插件管理", "en" => "Plugin manager" }, style: title, bold: true)
                                    Text(content: app.plugin_count, style: body, emphasis: secondary)
                                    if app.plugin_note != "" {
                                        Text(content: app.plugin_note, style: caption, color: accent, lines: 2)
                                    }
                                }
                                Spacer
                                Text(content: tr! { "zh-Hans" => "插件总开关", "en" => "Plugin master switch" }, style: caption, emphasis: secondary)
                                Switch(id: lua_toggle, label: tr! { "zh-Hans" => "启用 Lua 插件", "en" => "Enable Lua plugins" }, label_hidden: true, checked: app.lua_enabled) => app.set_lua(app.lua_enabled)
                            }
                        }
                        Layout(size: compact) {
                            Column(gap: 10) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "插件管理", "en" => "Plugin manager" }, style: title, bold: true)
                                    Text(content: app.plugin_count, style: body, emphasis: secondary)
                                    if app.plugin_note != "" {
                                        Text(content: app.plugin_note, style: caption, color: accent, lines: 2)
                                    }
                                }
                                Row(gap: 8, align: center) {
                                    Text(content: tr! { "zh-Hans" => "插件总开关", "en" => "Plugin master switch" }, style: caption, emphasis: secondary)
                                    Spacer
                                    Switch(id: lua_toggle, label: tr! { "zh-Hans" => "启用 Lua 插件", "en" => "Enable Lua plugins" }, label_hidden: true, checked: app.lua_enabled) => app.set_lua(app.lua_enabled)
                                }
                            }
                        }
                    }
                    Stack(variant: note) {
                        Row(gap: 12, padding: 16, align: center) {
                            Stack(variant: icon_tile, width: 34, height: 34) {
                                Column(width: 34, height: 34, align: center, padding_y: 8) {
                                    Label(title: tr! { "zh-Hans" => "Lua 插件", "en" => "Lua plugins" }, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                                }
                            }
                            Text(content: tr! { "zh-Hans" => "插件在各自的隔离环境中运行，只能访问声明的网络域名、自己的存储和包内资源。关闭总开关会清空在线结果并卸载全部插件；单个插件可单独启用或禁用，禁用后保留文件与自己的数据。可以在下方插件商店安装插件，或把插件文件夹复制到插件目录后重新加载。", "en" => "Plugins run in isolated environments and can only reach allow-listed hosts, their own storage and bundled resources. Turning the master switch off clears online results and unloads every plugin; each plugin can be enabled or disabled on its own while keeping its files and data. Install plugins from the store below, or copy a plugin folder into the plugin folder and reload to install it." }, style: body, emphasis: secondary)
                        }
                    }
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            Adaptive(id: plugin_dir_row) {
                                Layout(size: expanded) {
                                    Row(gap: 8, align: center, padding_x: 16, padding_y: 12) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "插件目录", "en" => "Plugin folder" }, style: body, bold: true)
                                            Text(content: app.plugin_dir, style: caption, emphasis: secondary, lines: 1)
                                        }
                                        Spacer
                                        Button(id: reload_plugins, label: tr! { "zh-Hans" => "重新加载插件", "en" => "Reload plugins" }, icon: "arrow.clockwise", enabled: app.lua_enabled) => app.reload_plugins()
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 8, padding_x: 16, padding_y: 12) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "插件目录", "en" => "Plugin folder" }, style: body, bold: true)
                                            Text(content: app.plugin_dir, style: caption, emphasis: secondary, lines: 1)
                                        }
                                        Button(id: reload_plugins, label: tr! { "zh-Hans" => "重新加载插件", "en" => "Reload plugins" }, icon: "arrow.clockwise", width: fill, enabled: app.lua_enabled) => app.reload_plugins()
                                    }
                                }
                            }
                            Divider
                            Row(gap: 8, align: center, padding_x: 16, padding_y: 10) {
                                Text(content: app.lua_status, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    if app.has_plugins {
                        Column(gap: 10) {
                            ForEach(items: app.plugins, key: id) |plugin| {
                                Column(gap: 10) {
                                    if draft.plugin_uninstall_id == plugin.id {
                                        Alert(
                                            title: tr! { "zh-Hans" => "卸载这个插件？", "en" => "Uninstall this plugin?" },
                                            message: tr! { "zh-Hans" => "将删除“{name}”的插件文件及其本地数据（登录状态、设置与缓存），无法撤销。本地音乐文件不受影响。", "en" => "“{name}”, its plugin files and its local data (sign-in state, settings and cache) will be removed. This cannot be undone; local music files are untouched."; name: plugin.name }
                                        ) {
                                            AlertAction(id: plugin_uninstall_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.plugin_uninstall_id.set("")
                                            AlertAction(id: plugin_uninstall_confirm, label: tr! { "zh-Hans" => "卸载", "en" => "Uninstall" }, role: destructive) => app.uninstall_plugin(plugin.id)
                                        } => draft.plugin_uninstall_id.set("")
                                    }
                                    Stack(variant: note) {
                                        Row(gap: 14, padding: 16, align: center) {
                                            Stack(variant: icon_tile, width: 40, height: 40) {
                                                Column(width: 40, height: 40, align: center, padding_y: 9) {
                                                    Label(title: plugin.name, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                                                }
                                            }
                                            Column(gap: 2) {
                                                Text(content: plugin.name, style: headline, bold: true)
                                                Text(content: tr! { "zh-Hans" => "{id} · Lua · v{version}", "en" => "{id} · Lua · v{version}"; id: plugin.id, version: plugin.version }, style: caption, emphasis: secondary)
                                                Text(content: plugin.permissions, style: caption, emphasis: secondary)
                                                if plugin.network {
                                                    Row(gap: 8, align: center) {
                                                        if plugin.network_allowed {
                                                            Button(id: plugin_network_btn_manage, label: tr! { "zh-Hans" => "网络权限", "en" => "Network access" }, icon: "globe") => app.open_plugin_consent(plugin.id)
                                                        } else {
                                                            Text(content: tr! { "zh-Hans" => "网络访问未授权", "en" => "Network access denied" }, style: caption, emphasis: secondary)
                                                            Button(id: plugin_network_btn_regrant, label: tr! { "zh-Hans" => "重新授权", "en" => "Re-authorize" }, icon: "globe", prominence: prominent) => app.open_plugin_consent(plugin.id)
                                                        }
                                                    }
                                                }
                                                if !plugin.ok {
                                                    Text(content: plugin.status, style: caption, color: status.error)
                                                } else if !plugin.enabled {
                                                    Text(content: tr! { "zh-Hans" => "已禁用", "en" => "Disabled" }, style: caption, emphasis: secondary)
                                                }
                                                if plugin.description != "" {
                                                    Text(content: plugin.description, style: caption, emphasis: secondary, lines: 1)
                                                }
                                            }
                                            Spacer
                                            IconButton(id: plugin_uninstall, icon: "trash", label: tr! { "zh-Hans" => "卸载插件", "en" => "Uninstall plugin" }, color: status.error, prominence: plain, enabled: !app.plugin_store_busy) => draft.plugin_uninstall_id.set(plugin.id)
                                            Switch(id: plugin_toggle, label: plugin.name, label_hidden: true, checked: plugin.enabled) => app.set_plugin_enabled(plugin.id, plugin.enabled)
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Divider
                    Adaptive(id: plugin_store_header) {
                        Layout(size: expanded) {
                            Row(gap: 12, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "插件商店", "en" => "Plugin store" }, style: headline, bold: true)
                                    Text(content: app.plugin_store_status, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Button(id: plugin_store_refresh, label: tr! { "zh-Hans" => "刷新插件商店", "en" => "Refresh store" }, icon: "arrow.clockwise", enabled: !app.plugin_store_busy) => app.refresh_plugin_store()
                            }
                        }
                        Layout(size: compact) {
                            Column(gap: 8) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "插件商店", "en" => "Plugin store" }, style: headline, bold: true)
                                    Text(content: app.plugin_store_status, style: caption, emphasis: secondary)
                                }
                                Button(id: plugin_store_refresh, label: tr! { "zh-Hans" => "刷新插件商店", "en" => "Refresh store" }, icon: "arrow.clockwise", width: fill, enabled: !app.plugin_store_busy) => app.refresh_plugin_store()
                            }
                        }
                    }
                    if app.has_plugin_store {
                        Column(gap: 10) {
                            ForEach(items: app.plugin_store, key: id) |item| {
                                Stack(variant: note) {
                                    Row(gap: 12, padding: 16, align: center) {
                                        Stack(variant: icon_tile, width: 40, height: 40) {
                                            Column(width: 40, height: 40, align: center, padding_y: 9) {
                                                Label(title: item.name, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                                            }
                                        }
                                        Column(gap: 2) {
                                            Text(content: item.name, style: headline, bold: true)
                                            Text(content: tr! { "zh-Hans" => "{id} · v{version}", "en" => "{id} · v{version}"; id: item.id, version: item.version }, style: caption, emphasis: secondary)
                                            if item.description != "" {
                                                Text(content: item.description, style: caption, emphasis: secondary, lines: 2)
                                            }
                                            Text(content: item.permissions, style: caption, emphasis: secondary)
                                            Text(content: item.status, style: caption, emphasis: secondary)
                                        }
                                        Spacer
                                        if item.installed {
                                            Button(id: plugin_store_reinstall, label: tr! { "zh-Hans" => "重新安装", "en" => "Reinstall" }, icon: "arrow.down.circle", enabled: !app.plugin_store_busy) => app.install_store_plugin(item.id)
                                        } else {
                                            Button(id: plugin_store_install, label: tr! { "zh-Hans" => "安装", "en" => "Install" }, icon: "arrow.down.circle", prominence: prominent, enabled: !app.plugin_store_busy) => app.install_store_plugin(item.id)
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        Stack(variant: note) {
                            Column(gap: 4, padding: 14) {
                                Text(content: tr! { "zh-Hans" => "点“刷新插件商店”从官方插件仓库获取可用插件；安装时会校验清单与文件并自动重新加载。", "en" => "Choose Refresh store to fetch available plugins from the official plugin repository; installing validates the manifest and files and reloads plugins automatically." }, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    Text(content: tr! { "zh-Hans" => "也可以把插件整个文件夹复制到插件目录后点“重新加载插件”手动安装。", "en" => "You can also copy a plugin folder into the plugin folder and choose Reload plugins to install it manually." }, style: caption, emphasis: secondary)
                    Divider
                    Stack(variant: panel) {
                        Column(gap: 12, padding: 18) {
                            Row(gap: 12, align: center) {
                                Label(title: tr! { "zh-Hans" => "Lua 开发者控制台", "en" => "Lua developer console" }, icon: "keyboard", display: icon, color: accent)
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "Lua 开发者控制台", "en" => "Lua developer console" }, style: title, bold: true)
                                    Text(content: tr! { "zh-Hans" => "输入 Lua 或 /help；在第一个已启用插件的 Lua 环境中执行，支持 print，受调用预算与 40 秒时限限制。", "en" => "Enter Lua or /help; runs in the first enabled plugin's environment with print, bounded by the call budget and the 40-second limit." }, style: caption, emphasis: secondary)
                                }
                            }
                            Adaptive(id: lua_console_toolbar) {
                                Layout(size: expanded) {
                                    Row(gap: 8, align: center) {
                                        Picker(id: lua_console_tabs, label: tr! { "zh-Hans" => "控制台视图", "en" => "Console view" }, selected: app.lua_console_tab, style: chips, shape: capsule, label_hidden: true) => app.set_lua_console_tab(app.lua_console_tab)
                                        Text(content: app.lua_console_note, style: caption, emphasis: secondary)
                                        Spacer
                                        Button(id: lua_console_help, label: tr! { "zh-Hans" => "指令帮助", "en" => "Command help" }, icon: "info.circle", prominence: plain) => app.run_lua_console("/help")
                                        if app.lua_console_tab == ConsoleTab::Logs {
                                            Button(id: lua_console_refresh_logs, label: tr! { "zh-Hans" => "刷新日志", "en" => "Refresh logs" }, icon: "arrow.clockwise", prominence: plain) => app.refresh_lua_logs()
                                        }
                                        Button(id: lua_console_copy, label: tr! { "zh-Hans" => "复制", "en" => "Copy" }, icon: "doc", prominence: plain) => app.copy_lua_console()
                                        Button(id: lua_console_clear, label: tr! { "zh-Hans" => "清空", "en" => "Clear" }, icon: "trash", prominence: plain) => app.clear_lua_console()
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 8) {
                                        Picker(id: lua_console_tabs, label: tr! { "zh-Hans" => "控制台视图", "en" => "Console view" }, selected: app.lua_console_tab, style: chips, shape: capsule, label_hidden: true) => app.set_lua_console_tab(app.lua_console_tab)
                                        Flow(gap: 8) {
                                            Button(id: lua_console_help, label: tr! { "zh-Hans" => "指令帮助", "en" => "Command help" }, icon: "info.circle", prominence: plain) => app.run_lua_console("/help")
                                            if app.lua_console_tab == ConsoleTab::Logs {
                                                Button(id: lua_console_refresh_logs, label: tr! { "zh-Hans" => "刷新日志", "en" => "Refresh logs" }, icon: "arrow.clockwise", prominence: plain) => app.refresh_lua_logs()
                                            }
                                            Button(id: lua_console_copy, label: tr! { "zh-Hans" => "复制", "en" => "Copy" }, icon: "doc", prominence: plain) => app.copy_lua_console()
                                            Button(id: lua_console_clear, label: tr! { "zh-Hans" => "清空", "en" => "Clear" }, icon: "trash", prominence: plain) => app.clear_lua_console()
                                        }
                                        if app.lua_console_note != "" {
                                            Text(content: app.lua_console_note, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                            }
                            Stack(variant: note, height: 200) {
                                ScrollView(axis: vertical) {
                                    Column(padding: 14) {
                                        if app.lua_console_tab == ConsoleTab::Logs {
                                            if app.lua_console_logs != "" {
                                                Text(content: app.lua_console_logs, style: code, selectable: true)
                                            } else {
                                                Text(content: tr! { "zh-Hans" => "暂无插件日志。插件调用 host.log 后日志会显示在这里。", "en" => "No plugin logs yet. Entries written with host.log appear here." }, style: code, emphasis: secondary)
                                            }
                                        } else {
                                            if app.lua_console_output != "" {
                                                Text(content: app.lua_console_output, style: code, selectable: true)
                                            } else {
                                                Text(content: tr! { "zh-Hans" => "输入 /help 查看指令，或输入 Lua 代码后点右侧按钮执行。", "en" => "Enter /help for commands, or type Lua code and press the button on the right to run it." }, style: code, emphasis: secondary)
                                            }
                                        }
                                    }
                                }
                            }
                            Row(gap: 10, align: center) {
                                TextInput(
                                    id: lua_console_input,
                                    label: tr! { "zh-Hans" => "Lua 开发者控制台", "en" => "Lua developer console" },
                                    label_hidden: true,
                                    value: draft.lua_console_code,
                                    prompt: tr! { "zh-Hans" => "输入 Lua 或指令，例如 print('hello') 或 /help", "en" => "Enter Lua or a command, e.g. print('hello') or /help" }
                                ) => app.run_lua_console(draft.lua_console_code)
                                IconButton(id: lua_console_run, icon: "paperplane", label: tr! { "zh-Hans" => "执行", "en" => "Run" }, variant: playbtn, height: 42, font_size: 17, enabled: app.lua_enabled) => app.run_lua_console(draft.lua_console_code)
                            }
                        }
                    }
                }
            }
            if app.settings_section == SettingsSection::Account {
                Column(gap: 12) {
                    Text(content: tr! { "zh-Hans" => "账户", "en" => "Account" }, style: caption, emphasis: secondary)
                    Stack(variant: panel) {
                        Column(gap: 0) {
                            Adaptive(id: settings_account_row) {
                                Layout(size: expanded) {
                                    Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                        Column(gap: 2) {
                                            Text(content: tr! { "zh-Hans" => "音乐平台", "en" => "Music platform" }, style: body, bold: true)
                                            if app.online_provider != "" {
                                                Text(content: tr! { "zh-Hans" => "{provider} · 在线音乐来源", "en" => "{provider} · online music source"; provider: app.online_provider }, style: caption, emphasis: secondary)
                                            } else {
                                                Text(content: tr! { "zh-Hans" => "在线音乐来源", "en" => "Online music source" }, style: caption, emphasis: secondary)
                                            }
                                        }
                                        Spacer
                                        if app.online_logged_in {
                                            Text(content: tr! { "zh-Hans" => "已登录：{account}", "en" => "Signed in: {account}"; account: app.online_account }, style: caption, color: accent)
                                        } else {
                                            Text(content: tr! { "zh-Hans" => "未登录或会话已失效", "en" => "Signed out or session expired" }, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 6, padding_x: 16, padding_y: 14) {
                                        Text(content: tr! { "zh-Hans" => "音乐平台", "en" => "Music platform" }, style: body, bold: true)
                                        if app.online_provider != "" {
                                            Text(content: tr! { "zh-Hans" => "{provider} · 在线音乐来源", "en" => "{provider} · online music source"; provider: app.online_provider }, style: caption, emphasis: secondary)
                                        } else {
                                            Text(content: tr! { "zh-Hans" => "在线音乐来源", "en" => "Online music source" }, style: caption, emphasis: secondary)
                                        }
                                        if app.online_logged_in {
                                            Text(content: tr! { "zh-Hans" => "已登录：{account}", "en" => "Signed in: {account}"; account: app.online_account }, style: caption, color: accent)
                                        } else {
                                            Text(content: tr! { "zh-Hans" => "未登录或会话已失效", "en" => "Signed out or session expired" }, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                            }
                            if app.show_account_gateway_picker {
                                Divider
                                Adaptive(id: settings_account_gateway_row) {
                                    Layout(size: expanded) {
                                        Row(gap: 16, padding_x: 20, padding_y: 14, align: center) {
                                            Column(gap: 2) {
                                                Text(content: tr! { "zh-Hans" => "登录平台", "en" => "Sign-in platform" }, style: body, bold: true)
                                                Text(content: tr! { "zh-Hans" => "选择用于登录、会话与在线喜欢的平台", "en" => "Choose the platform used for sign-in, sessions and online likes" }, style: caption, emphasis: secondary)
                                            }
                                            Spacer
                                            Flow(gap: 8) {
                                                ForEach(items: app.account_gateways, key: id) |gateway| {
                                                    if gateway.selected {
                                                        Button(id: account_gateway_on, label: gateway.name, variant: plat_on) => app.select_online_gateway(gateway.id)
                                                    } else {
                                                        Button(id: account_gateway, label: gateway.name, variant: plat) => app.select_online_gateway(gateway.id)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Layout(size: compact) {
                                        Column(gap: 8, padding_x: 16, padding_y: 14) {
                                            Column(gap: 2) {
                                                Text(content: tr! { "zh-Hans" => "登录平台", "en" => "Sign-in platform" }, style: body, bold: true)
                                                Text(content: tr! { "zh-Hans" => "选择用于登录、会话与在线喜欢的平台", "en" => "Choose the platform used for sign-in, sessions and online likes" }, style: caption, emphasis: secondary)
                                            }
                                            Flow(gap: 8) {
                                                ForEach(items: app.account_gateways, key: id) |gateway| {
                                                    if gateway.selected {
                                                        Button(id: account_gateway_on, label: gateway.name, variant: plat_on) => app.select_online_gateway(gateway.id)
                                                    } else {
                                                        Button(id: account_gateway, label: gateway.name, variant: plat) => app.select_online_gateway(gateway.id)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Divider
                            if app.online_logged_in {
                                Adaptive(id: settings_session_row) {
                                    Layout(size: expanded) {
                                        Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                            Column(gap: 2) {
                                                Text(content: tr! { "zh-Hans" => "当前会话", "en" => "Current session" }, style: body, bold: true)
                                                Text(content: tr! { "zh-Hans" => "登录凭据保存在插件自己的存储中，不会写入界面状态或日志", "en" => "Credentials stay in the plugin's own storage and never enter snapshots or logs" }, style: caption, emphasis: secondary)
                                            }
                                            Spacer
                                            Button(id: online_refresh_session, label: tr! { "zh-Hans" => "刷新状态", "en" => "Refresh session" }, icon: "arrow.clockwise") => app.refresh_online_session()
                                            Button(id: online_logout, label: tr! { "zh-Hans" => "退出登录", "en" => "Sign out" }, icon: "rectangle.portrait.and.arrow.right") => app.online_logout()
                                        }
                                    }
                                    Layout(size: compact) {
                                        Column(gap: 10, padding_x: 16, padding_y: 14) {
                                            Column(gap: 2) {
                                                Text(content: tr! { "zh-Hans" => "当前会话", "en" => "Current session" }, style: body, bold: true)
                                                Text(content: tr! { "zh-Hans" => "登录凭据保存在插件自己的存储中，不会写入界面状态或日志", "en" => "Credentials stay in the plugin's own storage and never enter snapshots or logs" }, style: caption, emphasis: secondary)
                                            }
                                            Row(gap: 8, align: center) {
                                                Button(id: online_refresh_session, label: tr! { "zh-Hans" => "刷新状态", "en" => "Refresh session" }, icon: "arrow.clockwise") => app.refresh_online_session()
                                                Button(id: online_logout, label: tr! { "zh-Hans" => "退出登录", "en" => "Sign out" }, icon: "rectangle.portrait.and.arrow.right") => app.online_logout()
                                                Spacer
                                            }
                                        }
                                    }
                                }
                            } else {
                                if !app.lua_enabled || app.online_qr_supported {
                                    Stack(variant: panel) {
                                        Adaptive(id: settings_qr_panel) {
                                        Layout(size: expanded) {
                                            Row(gap: 24, padding: 20, align: center) {
                                                if app.qr_has_image {
                                                    Image(source: app.qr_image, label: tr! { "zh-Hans" => "登录二维码", "en" => "Login QR code" }, width: 200, height: 200, fit: contain, corner: 16)
                                                } else {
                                                    Stack(variant: note, width: 200, height: 200) {
                                                        Column(width: 200, height: 200, align: center, padding_y: 68, gap: 8) {
                                                            Label(title: tr! { "zh-Hans" => "登录二维码", "en" => "Login QR code" }, icon: "viewfinder", display: icon, color: accent)
                                                            Text(content: app.qr_status, style: caption, emphasis: secondary, align: center, lines: 2)
                                                        }
                                                    }
                                                }
                                                Column(gap: 8) {
                                                    Row(gap: 10, align: center) {
                                                        Text(content: tr! { "zh-Hans" => "二维码登录", "en" => "QR code sign-in" }, style: headline, bold: true)
                                                        if app.qr_state == "waiting" {
                                                            Text(content: tr! { "zh-Hans" => "等待扫码", "en" => "Waiting for scan" }, style: caption, color: accent, bold: true)
                                                        } else if app.qr_state == "scanned" {
                                                            Text(content: tr! { "zh-Hans" => "等待手机确认", "en" => "Confirm on phone" }, style: caption, color: accent, bold: true)
                                                        } else if app.qr_state == "expired" {
                                                            Text(content: tr! { "zh-Hans" => "二维码已过期", "en" => "QR code expired" }, style: caption, emphasis: secondary)
                                                        } else if app.qr_state == "error" {
                                                            Text(content: tr! { "zh-Hans" => "生成失败", "en" => "Failed" }, style: caption, color: status.error)
                                                        }
                                                    }
                                                    if app.lua_enabled {
                                                        Text(content: app.qr_status, style: body, emphasis: secondary)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "先在设置 → Lua 插件中启用 Lua 并打开在线音乐插件，再生成登录二维码。", "en" => "Enable Lua under Settings > Lua plugins and switch on the online plugin before generating a login QR code." }, style: body, emphasis: secondary)
                                                    }
                                                    Text(content: tr! { "zh-Hans" => "打开手机上的音乐 App 扫描左侧二维码，并在手机上确认登录；扫码后状态会自动更新。", "en" => "Open the music app on your phone, scan the QR code on the left, and confirm the sign-in on the phone; the status updates automatically." }, style: caption, emphasis: secondary)
                                                    Row(gap: 10, align: center) {
                                                        Button(id: qr_refresh, label: tr! { "zh-Hans" => "刷新二维码", "en" => "Refresh QR code" }, icon: "arrow.clockwise", prominence: prominent, enabled: app.lua_enabled && app.qr_state != "loading") => app.start_qr_login()
                                                        Button(id: qr_check_status, label: tr! { "zh-Hans" => "检查登录状态", "en" => "Check session" }, enabled: app.lua_enabled) => app.refresh_online_session()
                                                    }
                                                    Text(content: tr! { "zh-Hans" => "二维码有效期约 5 分钟；过期后请点击“刷新二维码”。", "en" => "The QR code stays valid for about 5 minutes; refresh it after it expires." }, style: caption, emphasis: secondary)
                                                }
                                            }
                                        }
                                        Layout(size: compact) {
                                            Column(gap: 14, padding: 16, align: center) {
                                                if app.qr_has_image {
                                                    Image(source: app.qr_image, label: tr! { "zh-Hans" => "登录二维码", "en" => "Login QR code" }, width: 200, height: 200, fit: contain, corner: 16)
                                                } else {
                                                    Stack(variant: note, width: 200, height: 200) {
                                                        Column(width: 200, height: 200, align: center, padding_y: 68, gap: 8) {
                                                            Label(title: tr! { "zh-Hans" => "登录二维码", "en" => "Login QR code" }, icon: "viewfinder", display: icon, color: accent)
                                                            Text(content: app.qr_status, style: caption, emphasis: secondary, align: center, lines: 2)
                                                        }
                                                    }
                                                }
                                                Column(gap: 8) {
                                                    Row(gap: 10, align: center) {
                                                        Text(content: tr! { "zh-Hans" => "二维码登录", "en" => "QR code sign-in" }, style: headline, bold: true)
                                                        if app.qr_state == "waiting" {
                                                            Text(content: tr! { "zh-Hans" => "等待扫码", "en" => "Waiting for scan" }, style: caption, color: accent, bold: true)
                                                        } else if app.qr_state == "scanned" {
                                                            Text(content: tr! { "zh-Hans" => "等待手机确认", "en" => "Confirm on phone" }, style: caption, color: accent, bold: true)
                                                        } else if app.qr_state == "expired" {
                                                            Text(content: tr! { "zh-Hans" => "二维码已过期", "en" => "QR code expired" }, style: caption, emphasis: secondary)
                                                        } else if app.qr_state == "error" {
                                                            Text(content: tr! { "zh-Hans" => "生成失败", "en" => "Failed" }, style: caption, color: status.error)
                                                        }
                                                    }
                                                    if app.lua_enabled {
                                                        Text(content: app.qr_status, style: body, emphasis: secondary)
                                                    } else {
                                                        Text(content: tr! { "zh-Hans" => "先在设置 → Lua 插件中启用 Lua 并打开在线音乐插件，再生成登录二维码。", "en" => "Enable Lua under Settings > Lua plugins and switch on the online plugin before generating a login QR code." }, style: body, emphasis: secondary)
                                                    }
                                                    Text(content: tr! { "zh-Hans" => "打开手机上的音乐 App 扫描二维码，并确认登录；状态会自动更新。", "en" => "Open the music app on your phone, scan the QR code, and confirm sign-in; the status updates automatically." }, style: caption, emphasis: secondary)
                                                    Row(gap: 8, align: center) {
                                                        Button(id: qr_refresh, label: tr! { "zh-Hans" => "刷新二维码", "en" => "Refresh QR code" }, icon: "arrow.clockwise", prominence: prominent, enabled: app.lua_enabled && app.qr_state != "loading") => app.start_qr_login()
                                                        Button(id: qr_check_status, label: tr! { "zh-Hans" => "检查登录状态", "en" => "Check session" }, enabled: app.lua_enabled) => app.refresh_online_session()
                                                    }
                                                    Text(content: tr! { "zh-Hans" => "二维码有效期约 5 分钟；过期后请点击“刷新二维码”。", "en" => "The QR code stays valid for about 5 minutes; refresh it after it expires." }, style: caption, emphasis: secondary)
                                                }
                                            }
                                        }
                                    }
                                }
                                }
                                if !app.lua_enabled || app.online_cookie_supported {
                                    Text(content: tr! { "zh-Hans" => "其他登录方式", "en" => "Other sign-in methods" }, style: caption, emphasis: secondary)
                                    Stack(variant: panel) {
                                        Column(gap: 0) {
                                            Adaptive(id: settings_cookie_head) {
                                            Layout(size: expanded) {
                                                Row(gap: 16, padding_x: 20, padding_y: 16, align: center) {
                                                    Column(gap: 2) {
                                                        Text(content: tr! { "zh-Hans" => "Cookie 登录", "en" => "Cookie sign-in" }, style: body, bold: true)
                                                        Text(content: tr! { "zh-Hans" => "从网页版复制 Cookie 作为备用登录方式；输入已遮罩，提交后清空，仅交给插件自己的存储", "en" => "Copy the cookie from the website as a fallback sign-in method. Input is masked, cleared on submit, and handed only to the plugin's own storage" }, style: caption, emphasis: secondary)
                                                    }
                                                    Spacer
                                                    Button(id: online_refresh, label: tr! { "zh-Hans" => "检查登录状态", "en" => "Check session" }, icon: "arrow.clockwise") => app.refresh_online_session()
                                                }
                                            }
                                            Layout(size: compact) {
                                                Column(gap: 8, padding_x: 16, padding_y: 14) {
                                                    Column(gap: 2) {
                                                        Text(content: tr! { "zh-Hans" => "Cookie 登录", "en" => "Cookie sign-in" }, style: body, bold: true)
                                                        Text(content: tr! { "zh-Hans" => "从网页版复制 Cookie 作为备用登录方式；输入已遮罩，提交后清空，仅交给插件自己的存储", "en" => "Copy the cookie from the website as a fallback sign-in method. Input is masked, cleared on submit, and handed only to the plugin's own storage" }, style: caption, emphasis: secondary)
                                                    }
                                                    Button(id: online_refresh, label: tr! { "zh-Hans" => "检查登录状态", "en" => "Check session" }, icon: "arrow.clockwise") => app.refresh_online_session()
                                                }
                                            }
                                        }
                                        Divider
                                            Adaptive(id: settings_cookie_input_row) {
                                                Layout(size: expanded) {
                                                    Row(gap: 10, align: center, padding_x: 20, padding_y: 16) {
                                                        TextInput(
                                                            id: online_cookie_input,
                                                            label: tr! { "zh-Hans" => "Cookie", "en" => "Cookie" },
                                                            label_hidden: true,
                                                            value: draft.netease_cookie,
                                                            prompt: tr! { "zh-Hans" => "粘贴网页版 Cookie", "en" => "Paste web cookie" },
                                                            kind: secure,
                                                            submit: clear
                                                        ) => app.online_login(draft.netease_cookie)
                                                        Button(id: online_login, label: tr! { "zh-Hans" => "Cookie 登录", "en" => "Sign in with cookie" }, icon: "person.crop.circle", prominence: prominent, enabled: app.lua_enabled) => app.online_login(draft.netease_cookie)
                                                    }
                                                }
                                                Layout(size: compact) {
                                                    Column(gap: 8, padding_x: 16, padding_y: 14) {
                                                        TextInput(
                                                            id: online_cookie_input,
                                                            label: tr! { "zh-Hans" => "Cookie", "en" => "Cookie" },
                                                            label_hidden: true,
                                                            value: draft.netease_cookie,
                                                            prompt: tr! { "zh-Hans" => "粘贴网页版 Cookie", "en" => "Paste web cookie" },
                                                            kind: secure,
                                                            submit: clear
                                                        ) => app.online_login(draft.netease_cookie)
                                                        Button(id: online_login, label: tr! { "zh-Hans" => "Cookie 登录", "en" => "Sign in with cookie" }, icon: "person.crop.circle", prominence: prominent, enabled: app.lua_enabled) => app.online_login(draft.netease_cookie)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if app.lua_enabled && !app.online_qr_supported && !app.online_cookie_supported {
                                    Text(content: tr! { "zh-Hans" => "当前在线插件没有声明可用的登录方式。", "en" => "The active online plugin declares no supported sign-in method." }, style: caption, emphasis: secondary)
                                }
                            }
                        }
                    }
                    Text(content: tr! { "zh-Hans" => "需要先在设置 → Lua 插件中启用 Lua 并打开在线音乐插件的开关。扫码与 Cookie 登录都通过插件自己的存储保存登录凭据，不会写入界面状态或日志；短信、密码登录与歌单写入暂未接入界面。", "en" => "Enable Lua under Settings > Lua plugins and switch on the online music plugin first. QR and cookie sign-in store credentials only in the plugin's own storage, never in snapshots or logs; SMS and password login plus playlist writes are not wired into the UI yet." }, style: caption, emphasis: secondary)
                    if app.online_search_status != "" {
                        Text(content: app.online_search_status, style: caption, emphasis: secondary)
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
                            if app.folder_label == "" {
                                Text(content: tr! { "zh-Hans" => "尚未选择媒体库文件夹", "en" => "No library folder chosen" }, style: caption, emphasis: secondary, lines: 1)
                            } else {
                                Text(content: app.folder_label, style: caption, emphasis: secondary, lines: 1)
                            }
                        }
                        if app.storage_android {
                            Column(gap: 8) {
                                Text(content: tr! { "zh-Hans" => "通过系统文件夹选择器授权媒体库文件夹（SAF），不需要「所有文件访问」权限；授权在应用重启后保留。", "en" => "Pick the library folder with the system folder picker (SAF). No all-files access is needed and the grant survives restarts." }, style: caption, emphasis: secondary)
                                Button(id: pick_folder, label: tr! { "zh-Hans" => "选择媒体库文件夹", "en" => "Choose library folder" }, icon: "folder", prominence: prominent, width: fill, enabled: !app.scanning, pick: draft.picked_folder, files: "folder") => app.scan_document(draft.picked_folder)
                                Button(id: rescan_folder_android, label: tr! { "zh-Hans" => "重新扫描当前曲库", "en" => "Rescan current library" }, icon: "arrow.clockwise", width: fill, enabled: !app.scanning) => app.rescan()
                            }
                        } else {
                            Adaptive(id: storage_scan_row) {
                                Layout(size: expanded) {
                                    Row(gap: 8, align: center) {
                                        TextInput(
                                            id: folder_input,
                                            label: tr! { "zh-Hans" => "音乐文件夹", "en" => "Music folder" },
                                            label_hidden: true,
                                            value: draft.folder,
                                            prompt: tr! { "zh-Hans" => "输入新的音乐文件夹；留空使用默认 Music 文件夹", "en" => "Enter a music folder; blank uses the default Music folder" }
                                        ) => app.scan(draft.folder)
                                        Button(id: scan_folder, label: tr! { "zh-Hans" => "扫描这个文件夹", "en" => "Scan this folder" }, icon: "folder", prominence: prominent, enabled: !app.scanning) => app.scan(draft.folder)
                                        Button(id: rescan_folder, label: tr! { "zh-Hans" => "重新扫描当前曲库", "en" => "Rescan current library" }, icon: "arrow.clockwise", enabled: !app.scanning) => app.rescan()
                                    }
                                }
                                Layout(size: compact) {
                                    Column(gap: 8) {
                                        TextInput(
                                            id: folder_input,
                                            label: tr! { "zh-Hans" => "音乐文件夹", "en" => "Music folder" },
                                            label_hidden: true,
                                            value: draft.folder,
                                            prompt: tr! { "zh-Hans" => "输入新的音乐文件夹；留空使用默认 Music 文件夹", "en" => "Enter a music folder; blank uses the default Music folder" }
                                        ) => app.scan(draft.folder)
                                        Column(gap: 8) {
                                            Button(id: scan_folder, label: tr! { "zh-Hans" => "扫描这个文件夹", "en" => "Scan this folder" }, icon: "folder", prominence: prominent, width: fill, enabled: !app.scanning) => app.scan(draft.folder)
                                            Button(id: rescan_folder, label: tr! { "zh-Hans" => "重新扫描当前曲库", "en" => "Rescan current library" }, icon: "arrow.clockwise", width: fill, enabled: !app.scanning) => app.rescan()
                                        }
                                    }
                                }
                            }
                        }
                        Divider
                        Column(gap: 8) {
                            Text(content: tr! { "zh-Hans" => "重复歌曲", "en" => "Duplicate songs" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "扫描时先按文件大小分组，只对大小相同的音频计算 SHA-256 内容哈希；文件名不同但内容相同的歌曲会列在这里，每组默认保留文件名更干净的一首。", "en" => "Scanning groups files by size first and hashes only same-size audio with SHA-256. Songs with identical content but different file names are listed here; the cleaner file name is kept in each group." }, style: caption, emphasis: secondary)
                            Text(content: app.duplicate_summary, style: caption, emphasis: secondary)
                            Watch(value: app.has_duplicates) => draft.duplicate_remove_stage.set(0)
                            if app.has_duplicates {
                                if draft.duplicate_remove_stage == 1 {
                                    if app.storage_android {
                                        Alert(
                                            title: tr! { "zh-Hans" => "移除重复文件？", "en" => "Remove duplicate files?" },
                                            message: tr! { "zh-Hans" => "每组只保留文件名最干净的一首，其余重复文件将从 Android 的 SAF 文件夹中删除。此操作可能无法恢复；下一步还会再确认一次。", "en" => "Each group keeps the file with the cleanest name; the other duplicate files will be deleted from the Android SAF folder. This may not be recoverable; you will confirm once more next." }
                                        ) {
                                            AlertAction(id: duplicate_remove_android_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.duplicate_remove_stage.set(0)
                                            AlertAction(id: duplicate_remove_android_continue, label: tr! { "zh-Hans" => "继续", "en" => "Continue" }, role: destructive) => draft.duplicate_remove_stage.set(2)
                                        } => draft.duplicate_remove_stage.set(0)
                                    } else {
                                        Alert(
                                            title: tr! { "zh-Hans" => "将重复文件移入回收站？", "en" => "Move duplicate files to the trash?" },
                                            message: tr! { "zh-Hans" => "每组只保留文件名最干净的一首，其余重复文件会移入系统回收站（可恢复），不会永久删除。", "en" => "Each group keeps the file with the cleanest name; the other duplicate files move to the system trash (recoverable), not permanently deleted." }
                                        ) {
                                            AlertAction(id: duplicate_remove_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.duplicate_remove_stage.set(0)
                                            AlertAction(id: duplicate_remove_accept, label: tr! { "zh-Hans" => "移入回收站", "en" => "Move to trash" }, role: destructive) => app.remove_duplicates()
                                        } => draft.duplicate_remove_stage.set(0)
                                    }
                                }
                                if draft.duplicate_remove_stage == 2 {
                                    Alert(
                                        title: tr! { "zh-Hans" => "确认永久删除重复文件？", "en" => "Permanently delete duplicate files?" },
                                        message: tr! { "zh-Hans" => "Android SAF 文件夹中的文件将被删除，可能无法从系统回收站恢复。此操作不可撤销，请再次确认。", "en" => "Files in the Android SAF folder will be deleted and may not be recoverable from the system trash. This cannot be undone; please confirm again." }
                                    ) {
                                        AlertAction(id: duplicate_remove_final_cancel, label: tr! { "zh-Hans" => "取消", "en" => "Cancel" }, role: cancel) => draft.duplicate_remove_stage.set(0)
                                        AlertAction(id: duplicate_remove_final_accept, label: tr! { "zh-Hans" => "永久删除", "en" => "Delete permanently" }, role: destructive) => app.remove_duplicates()
                                    } => draft.duplicate_remove_stage.set(0)
                                }
                                Stack(variant: note) {
                                    Column(gap: 6, padding: 12) {
                                        ForEach(items: app.duplicate_rows, key: id) |row| {
                                            Row(gap: 8, align: center) {
                                                Column(width: 58) {
                                                    Text(content: row.index, style: caption, emphasis: secondary)
                                                }
                                                Column(gap: 1) {
                                                    Text(content: row.title, style: body, bold: true, lines: 1)
                                                    Text(content: row.detail, style: caption, emphasis: secondary, lines: 1)
                                                }
                                                Spacer
                                                if row.keep {
                                                    Text(content: tr! { "zh-Hans" => "保留", "en" => "Keep" }, style: caption, color: accent, bold: true)
                                                } else {
                                                    Text(content: tr! { "zh-Hans" => "重复", "en" => "Duplicate" }, style: caption, emphasis: secondary)
                                                }
                                            }
                                        }
                                    }
                                }
                                Row(gap: 8, align: center) {
                                    Button(id: duplicates_keep, label: tr! { "zh-Hans" => "保留重复项", "en" => "Keep duplicates" }, icon: "checkmark") => app.keep_duplicates()
                                    if app.duplicates_removable {
                                        Button(id: duplicates_remove, label: tr! { "zh-Hans" => "移除重复项", "en" => "Remove duplicates" }, icon: "trash", role: destructive) => draft.duplicate_remove_stage.set(1)
                                    }
                                    Spacer
                                }
                                if !app.duplicates_removable {
                                    Text(content: tr! { "zh-Hans" => "当前平台暂不支持移入系统回收站，可保留重复项或手动处理。", "en" => "Moving to the system trash is not supported on this platform; keep duplicates or handle them manually." }, style: caption, emphasis: secondary)
                                }
                            }
                            if app.duplicate_note != "" {
                                Text(content: app.duplicate_note, style: caption, emphasis: secondary)
                            }
                        }
                        if app.storage_android {
                            Divider
                            Column(gap: 8) {
                                Text(content: tr! { "zh-Hans" => "下载与缓存导出文件夹", "en" => "Downloads and cache export folder" }, style: body, bold: true)
                                Text(content: tr! { "zh-Hans" => "下载歌曲和导出错误日志会写入这个 SAF 文件夹，普通文件管理器可直接查看；在线播放缓存仍保存在应用私有目录并受下方上限约束。", "en" => "Downloaded songs and exported diagnostic logs go to this SAF folder, visible in the file manager. Online playback cache stays in the app data directory under the quota below." }, style: caption, emphasis: secondary)
                                Row(gap: 8, align: center) {
                                    Text(content: tr! { "zh-Hans" => "当前下载文件夹", "en" => "Current download folder" }, style: caption, emphasis: secondary)
                                    Spacer
                                    if app.download_folder_label == "" {
                                        Text(content: tr! { "zh-Hans" => "尚未选择（使用媒体库 SAF 文件夹）", "en" => "Not selected (uses library SAF folder)" }, style: caption, emphasis: secondary, lines: 1)
                                    } else {
                                        Text(content: app.download_folder_label, style: caption, emphasis: secondary, lines: 1)
                                    }
                                }
                                Button(id: pick_download_folder, label: tr! { "zh-Hans" => "选择下载/缓存导出文件夹", "en" => "Choose download/export folder" }, icon: "folder", prominence: prominent, width: fill, pick: draft.picked_download_folder, files: "folder") => app.set_download_folder(draft.picked_download_folder)
                                if app.download_folder_label != "" {
                                    Button(id: clear_download_folder, label: tr! { "zh-Hans" => "清除已选下载文件夹", "en" => "Clear download folder" }, icon: "xmark", width: fill) => app.clear_download_folder()
                                }
                            }
                        }
                        Divider
                        Column(gap: 8) {
                            Text(content: tr! { "zh-Hans" => "缓存与下载存储上限", "en" => "Cache and download storage limit" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "限制在线播放缓存与临时下载暂存占用的空间；超出时按最近最少使用自动清理，正在播放的缓存会保留。", "en" => "Limits storage used by online playback cache and temporary download staging. Least-recently-used entries are evicted automatically while active playback stays cached." }, style: caption, emphasis: secondary)
                            Row(gap: 8, align: center) {
                                Text(content: tr! { "zh-Hans" => "缓存上限", "en" => "Cache quota" }, style: caption, emphasis: secondary)
                                Spacer
                                Picker(id: settings_cache_limit, label: tr! { "zh-Hans" => "缓存上限", "en" => "Cache quota" }, selected: app.cache_limit, style: chips, shape: capsule, label_hidden: true) => app.set_cache_limit(app.cache_limit)
                            }
                            Text(content: app.cache_usage, style: caption, emphasis: secondary)
                            Row(gap: 8, align: center) {
                                Button(id: settings_clear_cache, label: tr! { "zh-Hans" => "清理在线缓存", "en" => "Clear online cache" }, icon: "trash") => app.clear_stream_cache()
                                Spacer
                            }
                        }
                        Column(gap: 8) {
                            Text(content: tr! { "zh-Hans" => "封面缩略图缓存", "en" => "Cover thumbnail cache" }, style: body, bold: true)
                            Text(content: tr! { "zh-Hans" => "列表与详情中的封面缩略图保存在本机，超出上限后按最近使用时间自动清理；原图封面不受影响。", "en" => "Cover thumbnails for lists and details are stored on this device. Least-recently-used thumbnails are removed above the limit; original covers are not affected." }, style: caption, emphasis: secondary)
                            Row(gap: 8, align: center) {
                                Text(content: tr! { "zh-Hans" => "缩略图缓存上限", "en" => "Thumbnail cache quota" }, style: caption, emphasis: secondary)
                                Spacer
                                Picker(id: settings_thumb_cache_limit, label: tr! { "zh-Hans" => "缩略图缓存上限", "en" => "Thumbnail cache quota" }, selected: app.thumb_cache_limit, style: chips, shape: capsule, label_hidden: true) => app.set_thumb_cache_limit(app.thumb_cache_limit)
                            }
                        }
                        Text(content: app.feedback, style: caption, emphasis: secondary)
                        Row(gap: 8, align: center) {
                            Button(id: settings_go_library, label: tr! { "zh-Hans" => "查看曲库", "en" => "Open library" }, icon: "music.note.list") => app.go(Page::Library)
                            Text(content: app.library_count, style: caption, emphasis: secondary)
                        }
                        Text(content: tr! { "zh-Hans" => "设置、收藏、歌单、播放历史与封面缓存保存在 {dir}。封面目前以原图缓存，不压缩。", "en" => "Settings, favorites, playlists, play history and cover cache live in {dir}. Covers are cached as original images without compression."; dir: app.data_dir }, style: caption, emphasis: secondary)
                    }
                }
            }
            if app.settings_section == SettingsSection::Updates {
                Column(gap: 14) {
                    Stack(variant: panel) {
                        Column(gap: 12, padding: 20) {
                            Row(gap: 12, align: center) {
                                Stack(variant: icon_tile, width: 40, height: 40) {
                                    Column(width: 40, height: 40, align: center, padding_y: 9) {
                                        Label(title: tr! { "zh-Hans" => "软件更新", "en" => "Application update" }, icon: "arrow.down.circle", display: icon, color: on_accent)
                                    }
                                }
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "软件更新", "en" => "Application update" }, style: headline, bold: true)
                                    Text(content: tr! { "zh-Hans" => "Sulafat 主程序 · v{version}", "en" => "Sulafat · v{version}"; version: window.app_version }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                if app.app_update_auto_download {
                                    Text(content: tr! { "zh-Hans" => "自动下载", "en" => "Auto-download" }, style: caption, color: accent)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "手动更新", "en" => "Manual update" }, style: caption, color: accent)
                                }
                            }
                            Text(content: app.app_update_status, style: body, lines: 2)
                            if app.app_update_available {
                                Stack(variant: note) {
                                    Column(gap: 6, padding: 14) {
                                        Row(gap: 8, align: center) {
                                            Text(content: tr! { "zh-Hans" => "新版本 v{version}", "en" => "New version v{version}"; version: app.app_update_latest }, style: body, bold: true)
                                            Spacer
                                        }
                                        if app.app_update_notes != "" {
                                            Text(content: app.app_update_notes, style: caption, emphasis: secondary, lines: 12)
                                        }
                                        if !app.app_update_install_supported {
                                            Text(content: tr! { "zh-Hans" => "请通过官方渠道更新。", "en" => "Update through the official channel." }, style: caption, emphasis: secondary)
                                        }
                                    }
                                }
                            }
                            Divider
                            Row(gap: 12, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "自动检查更新", "en" => "Check for updates automatically" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "启动时在后台检查新版本", "en" => "Check for new versions in the background at startup" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Switch(id: settings_app_update_auto_check, label: tr! { "zh-Hans" => "自动检查更新", "en" => "Check for updates automatically" }, label_hidden: true, checked: app.app_update_auto_check) => app.set_app_update_auto_check(app.app_update_auto_check)
                            }
                            if app.app_update_install_supported {
                                Row(gap: 12, align: center) {
                                    Column(gap: 2) {
                                        Text(content: tr! { "zh-Hans" => "自动下载并安装", "en" => "Download and install automatically" }, style: body, bold: true)
                                        Text(content: tr! { "zh-Hans" => "发现新版本后自动下载，安装前确认", "en" => "Download new versions automatically; confirm before installing" }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                    Switch(id: settings_app_update_auto_download, label: tr! { "zh-Hans" => "自动下载并安装", "en" => "Download and install automatically" }, label_hidden: true, checked: app.app_update_auto_download) => app.set_app_update_auto_download(app.app_update_auto_download)
                                }
                            } else {
                                Text(content: tr! { "zh-Hans" => "请通过官方渠道更新。", "en" => "Update through the official channel." }, style: caption, emphasis: secondary)
                            }
                            Divider
                            Flow(gap: 8) {
                                Button(id: app_update_check, label: tr! { "zh-Hans" => "检查更新", "en" => "Check for updates" }, icon: "arrow.clockwise", enabled: !app.app_update_busy) => app.check_app_update()
                                if app.app_update_downloaded {
                                    Button(id: app_update_install, label: tr! { "zh-Hans" => "安装更新", "en" => "Install update" }, icon: "arrow.down.circle", prominence: prominent) => app.install_app_update()
                                }
                                if app.app_update_auto_download && app.app_update_available && !app.app_update_downloaded && !app.app_update_busy && app.app_update_install_supported {
                                    Button(id: app_update_download, label: tr! { "zh-Hans" => "下载更新", "en" => "Download update" }, icon: "arrow.down.circle") => app.download_app_update()
                                }
                                Button(id: app_update_open_page, label: tr! { "zh-Hans" => "前往官方渠道", "en" => "Open official channel" }, icon: "globe") => app.open_app_update_page()
                            }
                            Text(content: tr! { "zh-Hans" => "更新地址：{url}", "en" => "Update page: {url}"; url: app.app_update_release_url }, style: caption, emphasis: secondary)
                        }
                    }
                    Stack(variant: panel) {
                        Column(gap: 12, padding: 20) {
                            Row(gap: 12, align: center) {
                                Stack(variant: icon_tile, width: 40, height: 40) {
                                    Column(width: 40, height: 40, align: center, padding_y: 9) {
                                        Label(title: tr! { "zh-Hans" => "Lua 插件更新", "en" => "Lua plugin updates" }, icon: "puzzlepiece.extension", display: icon, color: on_accent)
                                    }
                                }
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "Lua 插件更新", "en" => "Lua plugin updates" }, style: headline, bold: true)
                                    Text(content: tr! { "zh-Hans" => "已安装的 Lua 插件", "en" => "Installed Lua plugins" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                if app.plugin_update_auto_update {
                                    Text(content: tr! { "zh-Hans" => "自动更新", "en" => "Automatic update" }, style: caption, color: accent)
                                } else {
                                    Text(content: tr! { "zh-Hans" => "手动更新", "en" => "Manual update" }, style: caption, color: accent)
                                }
                            }
                            Text(content: app.plugin_update_status, style: body, lines: 2)
                            ForEach(items: app.plugin_updates, key: id) |item| {
                                Row(gap: 10, padding_x: 4, padding_y: 6, align: center) {
                                    Column(gap: 2) {
                                        Text(content: item.name, style: body, bold: true)
                                        Text(content: tr! { "zh-Hans" => "已安装 v{installed} · {status}", "en" => "Installed v{installed} · {status}"; installed: item.installed_version, status: item.status }, style: caption, emphasis: secondary)
                                    }
                                    Spacer
                                    if item.updatable {
                                        Button(id: plugin_update_item, label: tr! { "zh-Hans" => "更新", "en" => "Update" }, icon: "arrow.down.circle", enabled: !app.plugin_update_busy) => app.install_store_plugin(item.id)
                                    }
                                }
                            }
                            Divider
                            Row(gap: 12, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "自动检查插件更新", "en" => "Check plugin updates automatically" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "启动时在后台检查插件版本", "en" => "Check plugin versions in the background at startup" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Switch(id: settings_plugin_update_auto_check, label: tr! { "zh-Hans" => "自动检查插件更新", "en" => "Check plugin updates automatically" }, label_hidden: true, checked: app.plugin_update_auto_check) => app.set_plugin_update_auto_check(app.plugin_update_auto_check)
                            }
                            Row(gap: 12, align: center) {
                                Column(gap: 2) {
                                    Text(content: tr! { "zh-Hans" => "自动更新 Lua 插件", "en" => "Update Lua plugins automatically" }, style: body, bold: true)
                                    Text(content: tr! { "zh-Hans" => "发现新版本后自动更新", "en" => "Update plugins automatically when a new version is available" }, style: caption, emphasis: secondary)
                                }
                                Spacer
                                Switch(id: settings_plugin_update_auto_update, label: tr! { "zh-Hans" => "自动更新 Lua 插件", "en" => "Update Lua plugins automatically" }, label_hidden: true, checked: app.plugin_update_auto_update) => app.set_plugin_update_auto_update(app.plugin_update_auto_update)
                            }
                            Divider
                            Flow(gap: 8) {
                                Button(id: plugin_update_check, label: tr! { "zh-Hans" => "检查插件更新", "en" => "Check plugin updates" }, icon: "arrow.clockwise", enabled: !app.plugin_update_busy) => app.check_plugin_updates()
                                Button(id: plugin_update_all, label: tr! { "zh-Hans" => "更新已安装插件", "en" => "Update installed plugins" }, icon: "arrow.down.circle", prominence: prominent, enabled: !app.plugin_update_busy) => app.update_installed_plugins()
                                Button(id: plugin_update_open_page, label: tr! { "zh-Hans" => "打开插件仓库", "en" => "Open plugin repository" }, icon: "globe") => app.open_plugin_update_page()
                            }
                            Text(content: tr! { "zh-Hans" => "插件仓库：{url}", "en" => "Plugin repository: {url}"; url: app.plugin_update_repo_url }, style: caption, emphasis: secondary)
                        }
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
                            Text(content: tr! { "zh-Hans" => "{platform} · 原生测试版", "en" => "{platform} · native beta"; platform: app.platform_label }, style: caption, color: accent)
                        }
                        Divider
                        Text(content: tr! { "zh-Hans" => "导出错误日志会生成一份诊断文本（版本、平台、曲库与插件状态、播放与存储摘要），并自动移除 Cookie、令牌、账号信息、URL 与个人路径。", "en" => "Exporting an error log writes a diagnostic summary (version, platform, library and plugin state, playback and storage) with cookies, tokens, account details, URLs and personal paths redacted." }, style: caption, emphasis: secondary)
                        if app.storage_android {
                            Text(content: tr! { "zh-Hans" => "Android 上日志会导出到 设置 → 存储 选择的 SAF 下载/缓存导出文件夹（未选择时使用媒体库 SAF 文件夹），可在文件管理器中直接打开。", "en" => "On Android the log is exported into the SAF download/cache-export folder chosen in Settings → Storage (or the library SAF folder when unset), so it is visible in the file manager." }, style: caption, emphasis: secondary)
                        }
                        Adaptive(id: about_export_log_row) {
                            Layout(size: expanded) {
                                Row(gap: 10, align: center) {
                                    Button(id: about_export_log, label: tr! { "zh-Hans" => "导出错误日志", "en" => "Export error log" }, icon: "doc") => app.export_error_log(window.app_version)
                                    Text(content: app.log_export_note, style: caption, emphasis: secondary)
                                }
                            }
                            Layout(size: compact) {
                                Column(gap: 8) {
                                    Button(id: about_export_log, label: tr! { "zh-Hans" => "导出错误日志", "en" => "Export error log" }, icon: "doc") => app.export_error_log(window.app_version)
                                    Text(content: app.log_export_note, style: caption, emphasis: secondary)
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
// Persistent player bar and queue drawer
// ---------------------------------------------------------------------------

#[component]
pub fn player_bar(app: lilt::Client, #[session] draft: LiltDraft) -> impl View {
    ui! {
        Stack(variant: bar) {
            Column(gap: 6, padding_x: 22, padding_y: 12) {
                Row(gap: 14, align: center) {
                    Column(width: 230) {
                        if app.has_current {
                            Button(id: bar_open_now, label: tr! { "zh-Hans" => "打开正在播放页：{title}", "en" => "Open now playing: {title}"; title: app.current_title }, variant: barcover, width: fill) {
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
                            } => app.go(Page::NowPlaying)
                        } else {
                            Row(gap: 10, padding_x: 4, align: center) {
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
                    Column(gap: 4) {
                        Row(gap: 6, align: center) {
                            Spacer
                            IconButton(id: bar_prev, icon: "backward.fill", label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }, prominence: plain) => app.previous_track()
                            if app.playing {
                                IconButton(id: bar_pause, icon: "pause.fill", label: tr! { "zh-Hans" => "暂停", "en" => "Pause" }, variant: playbtn, height: 40, font_size: 17) => app.toggle_pause()
                            } else {
                                IconButton(id: bar_play, icon: "play.fill", label: tr! { "zh-Hans" => "播放", "en" => "Play" }, variant: playbtn, height: 40, font_size: 17) => app.toggle_pause()
                            }
                            IconButton(id: bar_next, icon: "forward.fill", label: tr! { "zh-Hans" => "下一首", "en" => "Next" }, prominence: plain) => app.next_track()
                            Spacer
                        }
                        if app.page != Page::NowPlaying {
                            Row(gap: 10, align: center) {
                                Text(content: app.position_label, style: caption, emphasis: secondary)
                                Slider(id: bar_seek, label: tr! { "zh-Hans" => "播放进度", "en" => "Playback position" }, label_hidden: true, current: app.progress, min: 0, max: 1000, step: 1) => app.seek(app.progress)
                                Text(content: app.duration_label, style: caption, emphasis: secondary)
                            }
                        }
                    }
                    Row(gap: 8, align: center, width: 200) {
                        Spacer
                        PopoverButton(id: bar_volume, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", prominence: plain, shape: capsule, height: 36, placement: above, open: draft.volume_open) {
                            // WinUI flyouts are at least 240 DIP wide in Bern 0.7.1.
                            // Fill that width with one deliberate control instead of
                            // leaving a narrow 64px card in an empty square.
                            Column(gap: 8, width: 220) {
                                Row(gap: 8, align: center) {
                                    Label(title: tr! { "zh-Hans" => "音量", "en" => "Volume" }, icon: "speaker.wave.2", color: accent)
                                    Spacer
                                    Text(content: tr! { "zh-Hans" => "{volume}%", "en" => "{volume}%"; volume: app.volume }, style: body, color: accent, bold: true)
                                }
                                Slider(id: bar_volume_slider, label: tr! { "zh-Hans" => "音量", "en" => "Volume" }, label_hidden: true, current: app.volume, min: 0, max: 100, step: 1) => app.set_volume(app.volume)
                            }
                        } => draft.volume_open.toggle()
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
                        Text(content: tr! { "zh-Hans" => "接下来播放", "en" => "QUEUE" }, style: caption, emphasis: secondary)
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
                        Reorderable(
                            id: queue_list,
                            label: tr! { "zh-Hans" => "播放队列", "en" => "Play queue" },
                            items: app.queue_rows,
                            key: id,
                            move_from: draft.queue_from,
                            move_to: draft.queue_to,
                            move_buttons: false
                        ) |row| {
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
                                IconButton(id: queue_remove, icon: "minus", label: tr! { "zh-Hans" => "从队列移除", "en" => "Remove from queue" }, prominence: plain) => app.remove_queue_at(row.position)
                            }
                        } => app.reorder_queue_page(draft.queue_from, draft.queue_to)
                    }
                    Row(gap: 8, align: center) {
                        Button(id: queue_prev_page, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }, icon: "chevron.left", enabled: app.queue_has_prev) => app.queue_previous_page()
                        Text(content: app.queue_page_label, style: caption, emphasis: secondary)
                        Button(id: queue_next_page, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, icon: "chevron.right", enabled: app.queue_has_next) => app.queue_next_page()
                    }
                } else {
                    Column(gap: 6, padding_y: 18) {
                        Text(content: tr! { "zh-Hans" => "播放队列是空的", "en" => "The queue is empty" }, style: body, bold: true)
                        Text(content: tr! { "zh-Hans" => "从曲库点一首歌，当前列表会加入这里，之后可以拖拽调整顺序、排序或移除。", "en" => "Start a song from the library; the list is added here and can be dragged, sorted or removed." }, style: caption, emphasis: secondary)
                    }
                }
            }
        }
    }
}
