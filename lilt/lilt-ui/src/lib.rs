//! The native Bern interface for Lilt.

use bern::prelude::*;
use lilt_protocol::lilt;

#[bern::session]
pub struct LiltDraft {
    /// Rows selected in the native Table; row keys are stable local track ids.
    pub chosen: Vec<String>,
    /// Folder to scan. Empty means the default music folder.
    pub folder: String,
    /// Search text, applied with the Search button or Return.
    pub search: String,
}

#[component]
pub fn app(app: lilt::Client, windows: AppWindows, #[session] draft: LiltDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(
                id: main,
                title: tr! { "zh-Hans" => "Lilt · 本地音乐", "en" => "Lilt · Local Music" },
                initial: open,
                width: 1180,
                height: 800,
                min_width: 860,
                min_height: 620
            ) {
                Column(gap: 10, padding: 18) {
                    Row(gap: 12, align: center) {
                        Column(gap: 2) {
                            Text(content: tr! { "zh-Hans" => "资料库", "en" => "Library" }, style: title)
                            Text(content: tr! { "zh-Hans" => "本地音乐 · 原生表按页装载，曲库与队列留在引擎中。", "en" => "Local music · the native table loads pages while the library and queue stay in the engine." }, style: caption, emphasis: secondary)
                        }
                        Spacer
                        Text(content: tr! { "zh-Hans" => "Lilt", "en" => "Lilt" }, style: headline, color: accent)
                    }
                    Row(gap: 8, align: center) {
                        TextInput(
                            id: folder,
                            label: tr! { "zh-Hans" => "音乐文件夹", "en" => "Music folder" },
                            label_hidden: true,
                            value: draft.folder,
                            prompt: tr! { "zh-Hans" => "音乐文件夹（留空用默认 Music 文件夹）", "en" => "Music folder (blank uses the default Music folder)" }
                        )
                        Button(
                            id: scan,
                            label: tr! { "zh-Hans" => "扫描音乐", "en" => "Scan music" },
                            prominence: prominent,
                            enabled: !app.scanning
                        ) => app.scan(draft.folder)
                    }
                    Row(gap: 8, align: center) {
                        TextInput(
                            id: search,
                            label: tr! { "zh-Hans" => "搜索", "en" => "Search" },
                            label_hidden: true,
                            value: draft.search,
                            prompt: tr! { "zh-Hans" => "搜索曲名、歌手、专辑或拼音首字母", "en" => "Search title, artist, album or pinyin initials" },
                            submit: clear
                        ) => app.search(draft.search)
                        Button(id: search_button, label: tr! { "zh-Hans" => "搜索", "en" => "Search" }) => app.search(draft.search)
                        Button(id: clear_search, label: tr! { "zh-Hans" => "清除", "en" => "Clear" }) => app.clear_search()
                        Spacer
                        Text(content: app.status, style: caption, emphasis: secondary)
                    }
                    Row(gap: 8, align: center) {
                        Button(
                            id: previous_page,
                            label: tr! { "zh-Hans" => "上一页", "en" => "Previous page" }
                        ) => app.previous_page()
                        Button(
                            id: next_page,
                            label: tr! { "zh-Hans" => "下一页", "en" => "Next page" }
                        ) => app.next_page()
                        Spacer
                        Button(
                            id: play_chosen,
                            label: tr! { "zh-Hans" => "播放所选", "en" => "Play selected" },
                            prominence: prominent
                        ) => app.play(draft.chosen)
                        Button(
                            id: play_first,
                            label: tr! { "zh-Hans" => "从第一首播放", "en" => "Play from first" }
                        ) => app.play_first()
                    }
                    Table(
                        id: tracks,
                        label: tr! { "zh-Hans" => "本地曲目", "en" => "Local tracks" },
                        items: app.tracks,
                        key: id,
                        selection: draft.chosen
                    ) |track| {
                        TableColumn(title: tr! { "zh-Hans" => "曲目", "en" => "Title" }, width: 500) {
                            Text(content: track.title, lines: 1)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, width: 300) {
                            Text(content: track.artist, lines: 1, emphasis: secondary)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "专辑", "en" => "Album" }, width: 240) {
                            Text(content: track.album, lines: 1, emphasis: secondary)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "时长", "en" => "Time" }, width: 72) {
                            Text(content: track.duration, lines: 1, emphasis: secondary)
                        }
                    } => app.play(draft.chosen)
                    if app.feedback != "" {
                        Text(content: app.feedback, style: caption, emphasis: secondary)
                    }
                    Divider
                    if app.has_current {
                        Row(gap: 12, align: center) {
                            Column(gap: 2, width: 260) {
                                Text(content: app.current_title, style: headline, lines: 1)
                                Text(content: app.current_artist, style: caption, emphasis: secondary, lines: 1)
                            }
                            Button(id: previous_track, label: tr! { "zh-Hans" => "上一首", "en" => "Previous" }) => app.previous_track()
                            Button(
                                id: toggle_pause,
                                label: tr! { "zh-Hans" => "播放 / 暂停", "en" => "Play / Pause" },
                                prominence: prominent
                            ) => app.toggle_pause()
                            Button(id: next_track, label: tr! { "zh-Hans" => "下一首", "en" => "Next" }) => app.next_track()
                            Column(gap: 2) {
                                Slider(
                                    id: seek,
                                    label: tr! { "zh-Hans" => "播放进度", "en" => "Playback position" },
                                    label_hidden: true,
                                    current: app.progress,
                                    min: 0,
                                    max: 1000,
                                    step: 1
                                ) => app.seek(app.progress)
                                Row(gap: 8) {
                                    Text(content: app.position_label, style: caption, emphasis: secondary)
                                    Spacer
                                    Text(content: app.duration_label, style: caption, emphasis: secondary)
                                }
                            }
                            Button(id: cycle_mode, label: tr! { "zh-Hans" => "切换模式", "en" => "Change mode" }) => app.cycle_mode()
                            Text(content: app.mode_label, style: caption)
                        }
                        Row(gap: 10, align: center) {
                            Text(content: tr! { "zh-Hans" => "音量", "en" => "Volume" }, style: caption, emphasis: secondary)
                            Slider(
                                id: volume,
                                label: tr! { "zh-Hans" => "音量", "en" => "Volume" },
                                label_hidden: true,
                                current: app.volume,
                                min: 0,
                                max: 100,
                                step: 1
                            ) => app.set_volume(app.volume)
                            Spacer
                            Text(
                                content: tr! { "zh-Hans" => "原生 Table 翻页窗口 · 每次 40 行 · 队列由引擎持有", "en" => "Native paged Table · 40 rows per page · queue owned by the engine" },
                                style: caption,
                                emphasis: secondary
                            )
                        }
                    } else {
                        Row(gap: 8, align: center) {
                            Text(content: tr! { "zh-Hans" => "尚未播放。选择曲目后按“播放所选”，或双击一行。", "en" => "Nothing playing. Select rows and choose Play selected, or double-click a row." }, style: callout, emphasis: secondary)
                        }
                    }
                }
            }
        }
    }
}
