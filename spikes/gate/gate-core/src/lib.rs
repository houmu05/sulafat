//! The engine of Gate: the business logic, in plain Rust. It knows
//! nothing about windows, so it is tested without one.

use bern::CommandError;
use gate_protocol::gate::{self, Row, State};

pub struct GateEngine {
    state: State,
}

const TOTAL: usize = 5000;
const PAGE_SIZE: usize = 60;

fn page_rows(page: usize) -> Vec<Row> {
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(TOTAL);
    (start..end)
        .map(|i| Row {
            id: format!("track-{i:05}"),
            title: format!("{:05} · 夜航收藏的一段很长很长的曲名（第 {} 页）", i + 1, i / 12 + 1),
            artist: format!("林间乐团 / 周三 / 海岸合唱团 {}", i % 37),
            album: format!("折页唱片第 {} 辑", i % 211),
            duration: format!("{}:{:02}", 2 + i % 5, (i * 7) % 60),
        })
        .collect()
}

impl Default for GateEngine {
    fn default() -> Self {
        Self {
            state: State {
                rows: page_rows(0),
                total: TOTAL as i64,
                page: 1,
                pages: ((TOTAL + PAGE_SIZE - 1) / PAGE_SIZE) as i64,
                page_size: PAGE_SIZE as i64,
                status: format!("第 1 / {} 页 · 共 {TOTAL} 条", (TOTAL + PAGE_SIZE - 1) / PAGE_SIZE),
                count: 0,
            },
        }
    }
}

impl gate::Commands for GateEngine {
    fn add_one(&mut self) -> Result<(), CommandError> {
        self.state.count += 1;
        Ok(())
    }

    fn reset(&mut self) -> Result<(), CommandError> {
        self.state.count = 0;
        Ok(())
    }

    fn next_page(&mut self) -> Result<(), CommandError> {
        let pages = (TOTAL + PAGE_SIZE - 1) / PAGE_SIZE;
        self.state.page = (self.state.page as usize + 1).min(pages) as i64;
        self.state.rows = page_rows(self.state.page as usize - 1);
        self.state.status = format!("第 {} / {} 页 · 共 {TOTAL} 条", self.state.page, pages);
        Ok(())
    }

    fn previous_page(&mut self) -> Result<(), CommandError> {
        self.state.page = (self.state.page - 1).max(1);
        self.state.rows = page_rows(self.state.page as usize - 1);
        let pages = (TOTAL + PAGE_SIZE - 1) / PAGE_SIZE;
        self.state.status = format!("第 {} / {} 页 · 共 {TOTAL} 条", self.state.page, pages);
        Ok(())
    }
}

impl gate::Engine for GateEngine {
    fn state(&self) -> &State {
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gate::Commands;

    #[test]
    fn the_button_counts_and_reset_starts_over() {
        let mut engine = GateEngine::default();
        engine.add_one().unwrap();
        engine.add_one().unwrap();
        assert_eq!(engine.state.count, 2);
        engine.reset().unwrap();
        assert_eq!(engine.state.count, 0);
    }
}
