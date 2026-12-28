//! Pure, UI-independent player rules and text normalisation.

use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub origin: TrackOrigin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackOrigin {
    Local {
        path: String,
    },
    Remote {
        plugin: String,
        provider: String,
        item_id: String,
    },
}

impl Track {
    pub fn display_artist(&self) -> &str {
        if self.artist.trim().is_empty() {
            "未知艺术家"
        } else {
            &self.artist
        }
    }

    pub fn display_album(&self) -> &str {
        if self.album.trim().is_empty() {
            "未知专辑"
        } else {
            &self.album
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayMode {
    Sequence,
    #[default]
    RepeatAll,
    RepeatOne,
    Shuffle,
}

impl PlayMode {
    pub fn next(self) -> Self {
        match self {
            Self::Sequence => Self::RepeatAll,
            Self::RepeatAll => Self::RepeatOne,
            Self::RepeatOne => Self::Shuffle,
            Self::Shuffle => Self::Sequence,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sequence => "顺序播放",
            Self::RepeatAll => "列表循环",
            Self::RepeatOne => "单曲循环",
            Self::Shuffle => "随机播放",
        }
    }
}

/// Where a queue entry came from. This is kept per item so the local
/// recommendation engine can tell deliberate user choices from playback that
/// was queued by an album/playlist or generated automatically.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueOrigin {
    #[default]
    UserAdded,
    AlbumPlayback,
    PlaylistPlayback,
    Recommendation,
    AutoQueue,
}

#[derive(Clone, Debug)]
pub struct Queue {
    items: Vec<Track>,
    origins: Vec<QueueOrigin>,
    current: Option<usize>,
    mode: PlayMode,
    shuffle_remaining: Vec<usize>,
    shuffle_played: Vec<usize>,
    rng: u64,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            origins: Vec::new(),
            current: None,
            mode: PlayMode::default(),
            shuffle_remaining: Vec::new(),
            shuffle_played: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
        }
    }
}

impl Queue {
    pub fn items(&self) -> &[Track] {
        &self.items
    }

    pub fn origins(&self) -> &[QueueOrigin] {
        &self.origins
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|i| self.items.get(i))
    }

    pub fn mode(&self) -> PlayMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: PlayMode) {
        self.mode = mode;
        self.reset_shuffle();
    }

    pub fn cycle_mode(&mut self) -> PlayMode {
        self.set_mode(self.mode.next());
        self.mode
    }

    pub fn replace(&mut self, items: Vec<Track>, start: usize) {
        let origins = vec![QueueOrigin::UserAdded; items.len()];
        self.replace_with_origins(items, origins, start);
    }

    pub fn replace_with_origin(&mut self, items: Vec<Track>, origin: QueueOrigin, start: usize) {
        let origins = vec![origin; items.len()];
        self.replace_with_origins(items, origins, start);
    }

    pub fn replace_with_origins(
        &mut self,
        items: Vec<Track>,
        mut origins: Vec<QueueOrigin>,
        start: usize,
    ) {
        origins.resize(items.len(), QueueOrigin::UserAdded);
        self.items = items;
        self.origins = origins;
        self.current = if start < self.items.len() {
            Some(start)
        } else {
            None
        };
        self.reset_shuffle();
    }

    pub fn append(&mut self, track: Track) {
        self.append_with_origin(track, QueueOrigin::UserAdded);
    }

    pub fn append_with_origin(&mut self, track: Track, origin: QueueOrigin) {
        self.items.push(track);
        self.origins.push(origin);
        self.reset_shuffle();
    }

    pub fn play_index(&mut self, index: usize) -> Option<&Track> {
        if index >= self.items.len() {
            return None;
        }
        self.current = Some(index);
        self.reset_shuffle();
        self.current()
    }

    pub fn stop(&mut self) {
        self.current = None;
    }

    pub fn next_index(&mut self, auto: bool) -> Option<usize> {
        let current = self.current?;
        if auto && self.mode == PlayMode::RepeatOne {
            return Some(current);
        }
        match self.mode {
            PlayMode::Shuffle => {
                if self.shuffle_remaining.is_empty() {
                    self.refill_shuffle();
                }
                let next = self.shuffle_remaining.pop()?;
                self.shuffle_played.push(current);
                self.current = Some(next);
            }
            PlayMode::Sequence | PlayMode::RepeatOne => {
                let next = current + 1;
                if next < self.items.len() {
                    self.current = Some(next);
                } else if auto && self.mode == PlayMode::RepeatOne {
                    return Some(current);
                } else {
                    return None;
                }
            }
            PlayMode::RepeatAll => {
                self.current = Some((current + 1) % self.items.len());
            }
        }
        self.current
    }

    pub fn previous_index(&mut self) -> Option<usize> {
        let current = self.current?;
        match self.mode {
            PlayMode::Shuffle => {
                if let Some(previous) = self.shuffle_played.pop() {
                    self.shuffle_remaining.push(current);
                    self.current = Some(previous);
                    self.current
                } else {
                    Some(current)
                }
            }
            PlayMode::Sequence | PlayMode::RepeatOne => {
                if current == 0 {
                    if self.mode == PlayMode::RepeatOne {
                        Some(current)
                    } else {
                        None
                    }
                } else {
                    self.current = Some(current - 1);
                    self.current
                }
            }
            PlayMode::RepeatAll => {
                self.current = Some((current + self.items.len() - 1) % self.items.len());
                self.current
            }
        }
    }

    pub fn take_next(&mut self) -> Option<Track> {
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
        }
        self.current().cloned()
    }

    fn reset_shuffle(&mut self) {
        self.shuffle_remaining.clear();
        self.shuffle_played.clear();
        if self.mode == PlayMode::Shuffle {
            self.refill_shuffle();
        }
    }

    fn refill_shuffle(&mut self) {
        let mut order: Vec<usize> = (0..self.items.len())
            .filter(|i| Some(*i) != self.current)
            .collect();
        for i in (1..order.len()).rev() {
            self.rng = self
                .rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((self.rng >> 33) as usize) % (i + 1);
            order.swap(i, j);
        }
        self.shuffle_remaining = order;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SearchFields {
    pub title: String,
    pub title_sort: String,
    pub artist_sort: String,
    pub album_sort: String,
    pub search: String,
}

pub fn normalize(input: &str) -> String {
    input
        .nfkc()
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Romanise Han characters for search keys and deterministic Chinese pinyin ordering.
/// Polyphonic characters use the dictionary's preferred reading, which is stable
/// across rescans even when it is not the reading a speaker would prefer.
pub fn romanize(input: &str) -> (String, String) {
    let mut full = String::new();
    let mut initials = String::new();
    for ch in normalize(input).chars() {
        if ch.is_whitespace() {
            full.push(' ');
            continue;
        }
        if !('\u{3400}'..='\u{9fff}').contains(&ch) {
            full.push(ch);
            continue;
        }
        if let Some(py) = ch.to_pinyin() {
            full.push_str(py.plain());
            initials.push_str(py.first_letter());
        } else {
            full.push(ch);
        }
    }
    (full, initials)
}

pub fn search_fields(title: &str, artist: &str, album: &str) -> SearchFields {
    let title_norm = normalize(title);
    let artist_norm = normalize(artist);
    let album_norm = normalize(album);
    let (title_full, title_initials) = romanize(title);
    let (artist_full, artist_initials) = romanize(artist);
    let (album_full, album_initials) = romanize(album);
    SearchFields {
        title: title_norm.clone(),
        title_sort: format!("{} {}", title_full, title_norm),
        artist_sort: format!("{} {}", artist_full, artist_norm),
        album_sort: format!("{} {}", album_full, album_norm),
        search: format!(
            "{} {} {} {} {} {} {} {} {}",
            title_norm,
            artist_norm,
            album_norm,
            title_full,
            title_initials,
            artist_full,
            artist_initials,
            album_full,
            album_initials
        ),
    }
}

pub fn format_duration(ms: u64) -> String {
    let total = ms / 1000;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn format_ms(ms: u64) -> String {
    format_duration(ms)
}

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("track does not exist: {0}")]
    UnknownTrack(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.into(),
            title: id.into(),
            artist: "A".into(),
            album: "B".into(),
            duration_ms: 1000,
            origin: TrackOrigin::Local {
                path: String::new(),
            },
        }
    }

    #[test]
    fn repeat_one_repeats_even_at_end_and_sequence_stops() {
        let mut q = Queue::default();
        q.replace(vec![track("a"), track("b")], 0);
        q.set_mode(PlayMode::Sequence);
        assert_eq!(q.next_index(true), Some(1));
        assert_eq!(q.next_index(true), None);
        q.set_mode(PlayMode::RepeatOne);
        q.play_index(1);
        assert_eq!(q.next_index(true), Some(1));
        q.set_mode(PlayMode::RepeatAll);
        assert_eq!(q.next_index(true), Some(0));
    }

    #[test]
    fn shuffle_visits_each_other_track_once_per_round_and_goes_back() {
        let mut q = Queue::default();
        q.replace(vec![track("0"), track("1"), track("2"), track("3")], 0);
        q.set_mode(PlayMode::Shuffle);
        let first = q.next_index(true).unwrap();
        let second = q.next_index(true).unwrap();
        let third = q.next_index(true).unwrap();
        assert_eq!(
            [first, second, third]
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            [1, 2, 3].into_iter().collect()
        );
        assert_eq!(q.previous_index(), Some(second));
        assert_eq!(q.previous_index(), Some(first));
        assert_eq!(q.previous_index(), Some(0));
        // Refill never repeats current immediately and contains every other index.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..3 {
            seen.insert(q.next_index(true).unwrap());
        }
        assert_eq!(seen, [1, 2, 3].into_iter().collect());
    }

    #[test]
    fn append_adds_to_the_queue_without_replacing_items() {
        let mut q = Queue::default();
        q.replace(vec![track("a")], 0);
        q.append(track("b"));
        assert_eq!(q.len(), 2);
        assert_eq!(q.items()[1].id, "b");
        assert_eq!(q.current_index(), Some(0));
    }

    #[test]
    fn queue_origins_stay_aligned_when_replacing_and_appending() {
        let mut q = Queue::default();
        q.replace_with_origin(vec![track("a"), track("b")], QueueOrigin::AlbumPlayback, 1);
        q.append_with_origin(track("c"), QueueOrigin::UserAdded);
        assert_eq!(
            q.origins(),
            &[
                QueueOrigin::AlbumPlayback,
                QueueOrigin::AlbumPlayback,
                QueueOrigin::UserAdded
            ]
        );
        q.replace(vec![track("x")], 0);
        assert_eq!(q.origins(), &[QueueOrigin::UserAdded]);
    }

    #[test]
    fn chinese_search_and_sort_keys_include_pinyin_and_initials() {
        let f = search_fields("夜曲", "周杰伦", "十一月的萧邦");
        assert!(f.search.contains("夜曲"));
        assert!(f.search.contains("ye"));
        assert!(f.title_sort.starts_with("yequ"));
        assert!(f.artist_sort.starts_with("zhoujielun"));
        assert_eq!(romanize("周杰伦").1, "zjl");
        // ASCII and full-width forms normalise to the same key.
        assert_eq!(normalize("  Ｈｅｌｌｏ   World "), "hello world");
    }
}
