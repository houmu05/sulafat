//! The interface of Gate: one window with a counter. Every string is
//! written in every language next to where it is shown, and every button
//! runs a command from the protocol.

use bern::prelude::*;
use gate_protocol::gate;

#[bern::session]
pub struct GateDraft {
    pub chosen: Vec<String>,
}

#[component]
pub fn app(app: gate::Client, windows: AppWindows, #[session] draft: GateDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "zh-Hans" => "Lilt · 阶段 1 列表探测", "en" => "Lilt · Stage 1 list probe" }, initial: open, width: 1100, height: 760) {
                Column(gap: 8, padding: 16) {
                    Row(gap: 10, align: center) {
                        Text(content: tr! { "zh-Hans" => "5,000 条曲目 · 分页窗口探测", "en" => "5,000 tracks · paged window probe" }, style: title)
                        Spacer
                        Button(id: previous_page, label: tr! { "zh-Hans" => "上一页", "en" => "Previous" }) => app.previous_page()
                        Text(content: app.status)
                        Button(id: next_page, label: tr! { "zh-Hans" => "下一页", "en" => "Next" }, prominence: prominent) => app.next_page()
                    }
                    Text(content: tr! { "zh-Hans" => "原生表一次只实现 60 行；5,000 条留在引擎中，翻页替换窗口。", "en" => "The native table realizes only 60 rows; 5,000 remain in the engine and paging replaces the window." }, emphasis: secondary)
                    Table(id: tracks, label: tr! { "zh-Hans" => "曲目", "en" => "Tracks" }, items: app.rows, key: id, selection: draft.chosen) |row| {
                        TableColumn(title: tr! { "zh-Hans" => "曲目", "en" => "Title" }, width: 520) {
                            Text(content: row.title, lines: 1)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "艺术家", "en" => "Artist" }, width: 360) {
                            Text(content: row.artist, lines: 1, emphasis: secondary)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "专辑", "en" => "Album" }, width: 220) {
                            Text(content: row.album, lines: 1, emphasis: secondary)
                        }
                        TableColumn(title: tr! { "zh-Hans" => "时长", "en" => "Time" }, width: 72) {
                            Text(content: row.duration, lines: 1, emphasis: secondary)
                        }
                    }
                }
            }
        }
    }
}
