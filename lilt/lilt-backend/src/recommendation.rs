//! Local, deterministic daily album recommendations.
//!
//! Everything here runs on local playback statistics: no network or account
//! data is involved. The daily selection is seeded by the local date and a
//! persisted installation seed, so re-opening the app on the same day keeps
//! the same eight albums.

use chrono::{Datelike, Local, TimeZone};
use lilt_domain::QueueOrigin;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const DAILY_ALBUM_COUNT: usize = 8;
pub(crate) const CATEGORY_QUOTA: usize = 2;
const RECENT_WINDOW_DAYS: i64 = 14;
const NEW_IMPORT_WINDOW_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const HISTORY_KEEP_DAYS: i64 = 30;
const MIN_WEIGHT: f64 = 1.0;
const SECOND: u64 = 86_400;
const QUEUE_SCORE_WEIGHT: f64 = 0.15;
const QUEUE_DECAY_HALF_LIFE_DAYS: f64 = 2.0;
const IN_QUEUE_PENALTY: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RecommendationCategory {
    Recent,
    Rediscover,
    Favorite,
    Explore,
}

impl RecommendationCategory {
    pub(crate) const ALL: [Self; 4] = [
        Self::Recent,
        Self::Rediscover,
        Self::Favorite,
        Self::Explore,
    ];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Rediscover => "rediscover",
            Self::Favorite => "favorite",
            Self::Explore => "explore",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Recent => "近期常听",
            Self::Rediscover => "重温经典",
            Self::Favorite => "你的收藏",
            Self::Explore => "探索发现",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RecommendationReason {
    RecentlyPlayed,
    LongUnplayed,
    FrequentlyCompleted,
    FavoriteAlbum,
    RarelyPlayed,
    RecentlyImported,
    DailyPick,
}

impl RecommendationReason {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::RecentlyPlayed => "最近播放过",
            Self::LongUnplayed => "很久没听过",
            Self::FrequentlyCompleted => "常完整听完",
            Self::FavoriteAlbum => "已收藏的专辑",
            Self::RarelyPlayed => "较少播放",
            Self::RecentlyImported => "刚加入曲库",
            Self::DailyPick => "每日精选",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DailyEntry {
    pub album_id: String,
    pub category: RecommendationCategory,
    pub reason: RecommendationReason,
    pub score: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DailyCache {
    pub date: String,
    pub entries: Vec<DailyEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct TrackPlayStats {
    #[serde(default)]
    pub play_count: u64,
    #[serde(default)]
    pub completed_count: u64,
    #[serde(default)]
    pub last_played_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ExposureRecord {
    pub album_id: String,
    pub shown_date: String,
    pub day: i64,
    pub slot: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct RecommendationStore {
    #[serde(default)]
    pub user_seed: u64,
    #[serde(default)]
    pub track_stats: HashMap<String, TrackPlayStats>,
    #[serde(default)]
    pub exposures: Vec<ExposureRecord>,
    #[serde(default)]
    pub daily: Option<DailyCache>,
    /// Reserved for the dislike/hide feedback layer; matching albums are
    /// never offered while present.
    #[serde(default)]
    pub excluded_albums: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AlbumCandidate {
    pub album_id: String,
    pub artist: String,
    pub track_count: usize,
    pub favorite_count: usize,
    /// Unix milliseconds when the album first entered the library.
    pub added_at_ms: u64,
    pub play_count: u64,
    pub completed_count: u64,
    /// Unix seconds of the most recent play.
    pub last_played_at: u64,
    pub last_exposed_day: Option<i64>,
}

/// A fresh snapshot of the current playback queue, built when a new daily
/// recommendation batch is generated. Nothing here is persisted as a weight:
/// the cache stores only the resulting daily album ids.
#[derive(Clone, Debug, Default)]
pub(crate) struct QueueSignals {
    pub current_album: Option<String>,
    pub album_scores: HashMap<String, f64>,
    pub artist_scores: HashMap<String, f64>,
    pub queued_albums: HashSet<String>,
    pub age_secs: u64,
    pub shuffle: bool,
}

impl QueueSignals {
    fn decay(&self) -> f64 {
        let days = self.age_secs as f64 / SECOND as f64;
        2f64.powf(-days / QUEUE_DECAY_HALF_LIFE_DAYS)
            .clamp(0.0, 1.0)
    }

    fn score_for(&self, album_id: &str, artist: &str) -> f64 {
        let mut score = 0.0f64;
        if self.current_album.as_deref() == Some(album_id) {
            score = 100.0;
        }
        if let Some(value) = self.album_scores.get(album_id) {
            score = score.max(*value);
        }
        if let Some(value) = self.artist_scores.get(&artist_key(artist)) {
            score = score.max(*value);
        }
        let mut strength = self.decay();
        if self.shuffle {
            strength *= 0.5;
        }
        score * strength
    }

    fn duplicate_factor(&self, album_id: &str) -> f64 {
        if !self.queued_albums.contains(album_id) {
            return 1.0;
        }
        let decay = self.decay();
        1.0 - IN_QUEUE_PENALTY * decay
    }
}

/// Base queue intent by origin. Deliberate manual choices carry the most
/// weight; playback the user started from an album/playlist and system-created
/// entries carry progressively less.
pub(crate) fn queue_origin_base_score(origin: QueueOrigin) -> f64 {
    match origin {
        QueueOrigin::UserAdded => 90.0,
        QueueOrigin::AlbumPlayback => 80.0,
        QueueOrigin::PlaylistPlayback => 70.0,
        QueueOrigin::Recommendation => 50.0,
        QueueOrigin::AutoQueue => 25.0,
    }
}

pub(crate) fn queue_origin_artist_score(origin: QueueOrigin) -> f64 {
    queue_origin_base_score(origin) * (60.0 / 90.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Metrics {
    recent: f64,
    favorite: f64,
    long_unplayed: f64,
    completion: f64,
    explore: f64,
    score: f64,
    new_import: bool,
}

impl RecommendationStore {
    pub(crate) fn load(path: &Path) -> Self {
        let Ok(bytes) = fs::read(path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub(crate) fn save(&self, path: &Path) {
        let Some(parent) = path.parent() else {
            return;
        };
        let _ = fs::create_dir_all(parent);
        let Ok(text) = serde_json::to_string(self) else {
            return;
        };
        let temp = path.with_extension("json.tmp");
        let write_result = (|| -> std::io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            file.sync_all()?;
            crate::stream_cache::atomic_replace(&temp, path)
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&temp);
        }
    }

    pub(crate) fn record_play_start(&mut self, track_id: &str, now_unix: u64) {
        let stats = self.track_stats.entry(track_id.to_string()).or_default();
        stats.play_count = stats.play_count.saturating_add(1);
        stats.last_played_at = now_unix;
    }

    pub(crate) fn record_completed(&mut self, track_id: &str) {
        let stats = self.track_stats.entry(track_id.to_string()).or_default();
        let ceiling = stats.play_count.max(1);
        stats.completed_count = stats.completed_count.saturating_add(1).min(ceiling);
    }

    pub(crate) fn last_exposed_day(&self, album_id: &str) -> Option<i64> {
        self.exposures
            .iter()
            .filter(|record| record.album_id == album_id)
            .map(|record| record.day)
            .max()
    }

    pub(crate) fn record_exposure(&mut self, date: &str, day: i64, entries: &[DailyEntry]) -> bool {
        let mut changed = false;
        for (slot, entry) in entries.iter().enumerate() {
            let already = self
                .exposures
                .iter()
                .any(|record| record.album_id == entry.album_id && record.shown_date == date);
            if !already {
                self.exposures.push(ExposureRecord {
                    album_id: entry.album_id.clone(),
                    shown_date: date.to_string(),
                    day,
                    slot,
                });
                changed = true;
            }
        }
        changed |= self.prune_history(day);
        changed
    }

    fn prune_history(&mut self, today_day: i64) -> bool {
        let before = self.exposures.len();
        self.exposures
            .retain(|record| record.day >= today_day.saturating_sub(HISTORY_KEEP_DAYS));
        self.exposures.len() != before
    }

    pub(crate) fn ensure_daily(
        &mut self,
        now_unix: u64,
        today_date: &str,
        today_day: i64,
        candidates: &[AlbumCandidate],
        queue: &QueueSignals,
    ) -> (Vec<DailyEntry>, bool) {
        let mut changed = false;
        if self.user_seed == 0 {
            self.user_seed = fresh_seed();
            changed = true;
        }
        changed |= self.prune_history(today_day);
        let excluded: HashSet<&str> = self.excluded_albums.iter().map(String::as_str).collect();
        let active: Vec<AlbumCandidate> = candidates
            .iter()
            .filter(|candidate| !excluded.contains(candidate.album_id.as_str()))
            .cloned()
            .collect();
        let target = DAILY_ALBUM_COUNT.min(active.len());
        if target == 0 {
            if self.daily.is_some() {
                self.daily = None;
                changed = true;
            }
            return (Vec::new(), changed);
        }
        let cached_ok = self.daily.as_ref().is_some_and(|cache| {
            let all_categories = target < RecommendationCategory::ALL.len()
                || RecommendationCategory::ALL.iter().all(|category| {
                    cache
                        .entries
                        .iter()
                        .any(|entry| entry.category == *category)
                });
            cache.date == today_date
                && cache.entries.len() == target
                && all_categories
                && cache
                    .entries
                    .iter()
                    .all(|entry| active.iter().any(|item| item.album_id == entry.album_id))
        });
        if cached_ok {
            return (
                self.daily
                    .as_ref()
                    .map(|cache| cache.entries.clone())
                    .unwrap_or_default(),
                changed,
            );
        }
        let entries = generate_daily(
            today_date,
            today_day,
            now_unix,
            &active,
            self.user_seed,
            queue,
        );
        self.daily = Some(DailyCache {
            date: today_date.to_string(),
            entries: entries.clone(),
        });
        (entries, true)
    }
}

/// Local calendar date and a stable day number used by the rotation seed.
pub(crate) fn local_date_and_day(now_unix: u64) -> (String, i64) {
    let datetime = Local
        .timestamp_opt(now_unix as i64, 0)
        .single()
        .unwrap_or_else(Local::now);
    (
        datetime.format("%Y-%m-%d").to_string(),
        datetime.date_naive().num_days_from_ce() as i64,
    )
}

fn fresh_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let mixed = mix64(nanos ^ ((std::process::id() as u64) << 32));
    if mixed == 0 { 1 } else { mixed }
}

fn mix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = value;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn seed_for(seed: u64, date: &str) -> u64 {
    let mut value = seed;
    for byte in date.bytes() {
        value = mix64(value ^ byte as u64);
    }
    value
}

struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

fn days_since(last_played_at: u64, now_unix: u64) -> Option<i64> {
    if last_played_at == 0 {
        return None;
    }
    Some((now_unix.saturating_sub(last_played_at) / SECOND) as i64)
}

fn is_new_import(added_at_ms: u64, now_unix: u64) -> bool {
    added_at_ms > 0
        && now_unix.saturating_mul(1000).saturating_sub(added_at_ms) <= NEW_IMPORT_WINDOW_MS
}

fn compute_metrics(candidate: &AlbumCandidate, now_unix: u64) -> Metrics {
    let elapsed_days = days_since(candidate.last_played_at, now_unix);
    let recent = elapsed_days
        .map(|days| 100.0 * 2f64.powf(-(days as f64) / 7.0))
        .unwrap_or(0.0);
    let favorite_ratio = if candidate.track_count == 0 {
        0.0
    } else {
        candidate.favorite_count as f64 / candidate.track_count as f64
    };
    let favorite = if candidate.favorite_count > 0 {
        (40.0 + favorite_ratio * 60.0).min(100.0)
    } else {
        0.0
    };
    let long_unplayed = elapsed_days
        .map(|days| 100.0 * (1.0 - 2f64.powf(-(days as f64) / 30.0)))
        .unwrap_or(0.0);
    let completion = if candidate.play_count > 0 {
        (candidate.completed_count as f64 / candidate.play_count as f64 * 100.0).min(100.0)
    } else {
        0.0
    };
    let new_import = is_new_import(candidate.added_at_ms, now_unix);
    let explore = 60.0 * (1.0 - candidate.play_count.min(5) as f64 / 5.0)
        + if new_import { 40.0 } else { 0.0 };
    let score =
        0.30 * recent + 0.25 * favorite + 0.20 * long_unplayed + 0.15 * completion + 0.10 * explore;
    Metrics {
        recent,
        favorite,
        long_unplayed,
        completion,
        explore,
        score,
        new_import,
    }
}

fn exposure_penalty(last_exposed_day: Option<i64>, today_day: i64) -> f64 {
    let Some(day) = last_exposed_day else {
        return 1.0;
    };
    let elapsed = today_day.saturating_sub(day);
    if elapsed <= 0 {
        0.0
    } else if elapsed <= 2 {
        0.25
    } else if elapsed <= 6 {
        0.5
    } else if elapsed <= 13 {
        0.75
    } else {
        1.0
    }
}

fn category_fits(
    candidate: &AlbumCandidate,
    category: RecommendationCategory,
    now_unix: u64,
) -> bool {
    let elapsed = days_since(candidate.last_played_at, now_unix);
    match category {
        RecommendationCategory::Recent => {
            candidate.play_count > 0 && elapsed.is_some_and(|days| days <= RECENT_WINDOW_DAYS)
        }
        RecommendationCategory::Rediscover => {
            candidate.play_count > 0 && elapsed.is_some_and(|days| days > RECENT_WINDOW_DAYS)
        }
        RecommendationCategory::Favorite => {
            candidate.favorite_count > 0
                || (candidate.play_count > 0
                    && candidate.completed_count * 100 >= candidate.play_count * 60)
        }
        RecommendationCategory::Explore => candidate.play_count <= 2,
    }
}

fn reason_for(
    candidate: &AlbumCandidate,
    category: RecommendationCategory,
    new_import: bool,
) -> RecommendationReason {
    match category {
        RecommendationCategory::Recent => RecommendationReason::RecentlyPlayed,
        RecommendationCategory::Rediscover => RecommendationReason::LongUnplayed,
        RecommendationCategory::Favorite => {
            if candidate.favorite_count > 0 {
                RecommendationReason::FavoriteAlbum
            } else {
                RecommendationReason::FrequentlyCompleted
            }
        }
        RecommendationCategory::Explore => {
            if new_import {
                RecommendationReason::RecentlyImported
            } else {
                RecommendationReason::RarelyPlayed
            }
        }
    }
}

fn pick_weighted(pool: &[usize], weights: &[f64], rng: &mut SeededRng) -> Option<usize> {
    let total: f64 = pool.iter().map(|&index| weights[index]).sum();
    if total <= 0.0 {
        return None;
    }
    let mut roll = rng.next_f64() * total;
    let mut fallback = None;
    for &index in pool {
        let weight = weights[index];
        if weight <= 0.0 {
            continue;
        }
        fallback = Some(index);
        if roll < weight {
            return Some(index);
        }
        roll -= weight;
    }
    fallback
}

fn make_entry(
    candidate: &AlbumCandidate,
    metrics: &Metrics,
    score: f64,
    category: RecommendationCategory,
) -> DailyEntry {
    DailyEntry {
        album_id: candidate.album_id.clone(),
        category,
        reason: reason_for(candidate, category, metrics.new_import),
        score: score as f32,
    }
}

pub(crate) fn artist_key(artist: &str) -> String {
    artist.trim().to_lowercase()
}

fn generate_daily(
    today_date: &str,
    today_day: i64,
    now_unix: u64,
    candidates: &[AlbumCandidate],
    seed: u64,
    queue: &QueueSignals,
) -> Vec<DailyEntry> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let metrics: Vec<Metrics> = candidates
        .iter()
        .map(|candidate| compute_metrics(candidate, now_unix))
        .collect();
    let merged_scores: Vec<f64> = candidates
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            let queue_score = queue.score_for(&candidate.album_id, &candidate.artist);
            (1.0 - QUEUE_SCORE_WEIGHT) * metrics[index].score + QUEUE_SCORE_WEIGHT * queue_score
        })
        .collect();
    let weights: Vec<f64> = candidates
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            let penalty = exposure_penalty(candidate.last_exposed_day, today_day);
            if penalty <= 0.0 {
                0.0
            } else {
                let base = (merged_scores[index] * penalty).max(MIN_WEIGHT);
                base * queue.duplicate_factor(&candidate.album_id)
            }
        })
        .collect();
    let target = DAILY_ALBUM_COUNT.min(candidates.len());
    let mut rng = SeededRng::new(seed_for(seed, today_date));
    let cold_start = candidates
        .iter()
        .all(|candidate| candidate.play_count == 0 && candidate.favorite_count == 0);

    if cold_start {
        let mut used_artists: HashSet<String> = HashSet::new();
        let mut chosen: Vec<usize> = Vec::new();
        let mut remaining: Vec<usize> = (0..candidates.len())
            .filter(|&index| weights[index] > 0.0)
            .collect();
        while chosen.len() < target && !remaining.is_empty() {
            let preferred: Vec<usize> = remaining
                .iter()
                .copied()
                .filter(|&index| !used_artists.contains(&artist_key(&candidates[index].artist)))
                .collect();
            let pool = if preferred.is_empty() {
                remaining.clone()
            } else {
                preferred
            };
            let Some(index) = pick_weighted(&pool, &weights, &mut rng) else {
                break;
            };
            used_artists.insert(artist_key(&candidates[index].artist));
            chosen.push(index);
            remaining.retain(|&item| item != index);
        }
        if chosen.len() < target {
            for index in 0..candidates.len() {
                if chosen.len() >= target {
                    break;
                }
                if !chosen.contains(&index) {
                    chosen.push(index);
                }
            }
        }
        return chosen
            .into_iter()
            .enumerate()
            .map(|(slot, index)| {
                let category =
                    RecommendationCategory::ALL[slot % RecommendationCategory::ALL.len()];
                DailyEntry {
                    album_id: candidates[index].album_id.clone(),
                    category,
                    reason: RecommendationReason::DailyPick,
                    score: merged_scores[index] as f32,
                }
            })
            .collect();
    }

    let mut selected = vec![false; candidates.len()];
    let mut entries: Vec<DailyEntry> = Vec::new();
    let mut counts = [0usize; 4];
    for (category_index, category) in RecommendationCategory::ALL.iter().copied().enumerate() {
        let mut picked = 0;
        while picked < CATEGORY_QUOTA && entries.len() < target {
            let pool: Vec<usize> = (0..candidates.len())
                .filter(|&index| {
                    !selected[index]
                        && weights[index] > 0.0
                        && category_fits(&candidates[index], category, now_unix)
                })
                .collect();
            let Some(index) = pick_weighted(&pool, &weights, &mut rng) else {
                break;
            };
            selected[index] = true;
            picked += 1;
            counts[category_index] += 1;
            entries.push(make_entry(
                &candidates[index],
                &metrics[index],
                merged_scores[index],
                category,
            ));
        }
    }
    // Guarantee every recommendation section has its quota when enough
    // albums exist, even if a category's strict rule has no candidates: fill
    // the missing slots from the remaining weighted pool first.
    for (category_index, category) in RecommendationCategory::ALL.iter().copied().enumerate() {
        while counts[category_index] < CATEGORY_QUOTA && entries.len() < target {
            let strict: Vec<usize> = (0..candidates.len())
                .filter(|&index| {
                    !selected[index]
                        && weights[index] > 0.0
                        && category_fits(&candidates[index], category, now_unix)
                })
                .collect();
            let pool: Vec<usize> = if strict.is_empty() {
                (0..candidates.len())
                    .filter(|&index| !selected[index] && weights[index] > 0.0)
                    .collect()
            } else {
                strict
            };
            let Some(index) = pick_weighted(&pool, &weights, &mut rng) else {
                break;
            };
            selected[index] = true;
            counts[category_index] += 1;
            entries.push(make_entry(
                &candidates[index],
                &metrics[index],
                merged_scores[index],
                category,
            ));
        }
    }
    let mut cursor = 0usize;
    while entries.len() < target {
        let mut progressed = false;
        for offset in 0..RecommendationCategory::ALL.len() {
            if entries.len() >= target {
                break;
            }
            let category =
                RecommendationCategory::ALL[(cursor + offset) % RecommendationCategory::ALL.len()];
            let pool: Vec<usize> = (0..candidates.len())
                .filter(|&index| {
                    !selected[index]
                        && weights[index] > 0.0
                        && category_fits(&candidates[index], category, now_unix)
                })
                .collect();
            if let Some(index) = pick_weighted(&pool, &weights, &mut rng) {
                selected[index] = true;
                entries.push(make_entry(
                    &candidates[index],
                    &metrics[index],
                    merged_scores[index],
                    category,
                ));
                progressed = true;
            }
        }
        cursor = (cursor + 1) % RecommendationCategory::ALL.len();
        if !progressed {
            let remaining: Vec<usize> = (0..candidates.len())
                .filter(|&index| !selected[index])
                .collect();
            if remaining.is_empty() {
                break;
            }
            let index = remaining[0];
            selected[index] = true;
            entries.push(make_entry(
                &candidates[index],
                &metrics[index],
                merged_scores[index],
                RecommendationCategory::Explore,
            ));
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, artist: &str) -> AlbumCandidate {
        AlbumCandidate {
            album_id: id.into(),
            artist: artist.into(),
            track_count: 10,
            favorite_count: 0,
            added_at_ms: 0,
            play_count: 0,
            completed_count: 0,
            last_played_at: 0,
            last_exposed_day: None,
        }
    }

    fn history_library() -> Vec<AlbumCandidate> {
        let mut items = Vec::new();
        for (index, id) in ["recent-1", "recent-2", "recent-3"].iter().enumerate() {
            let mut item = candidate(id, &format!("Recent Artist {index}"));
            item.play_count = 4;
            item.completed_count = 3;
            item.last_played_at = 5_000_000 - (index as u64 + 1) * SECOND;
            items.push(item);
        }
        for (index, id) in ["old-1", "old-2", "old-3"].iter().enumerate() {
            let mut item = candidate(id, &format!("Old Artist {index}"));
            item.play_count = 3;
            item.completed_count = 2;
            item.last_played_at = 5_000_000 - (20 + index as u64) * SECOND;
            items.push(item);
        }
        for (index, id) in ["fav-1", "fav-2", "fav-3"].iter().enumerate() {
            let mut item = candidate(id, &format!("Favorite Artist {index}"));
            item.favorite_count = 2;
            item.play_count = 2;
            item.completed_count = 2;
            item.last_played_at = 5_000_000 - (index as u64 + 1) * SECOND;
            items.push(item);
        }
        for (index, id) in ["explore-1", "explore-2", "explore-3"].iter().enumerate() {
            let mut item = candidate(id, &format!("Explore Artist {index}"));
            item.play_count = 1;
            item.completed_count = 0;
            item.last_played_at = 5_000_000 - (30 + index as u64) * SECOND;
            items.push(item);
        }
        items
    }

    #[test]
    fn scoring_uses_documented_weights_and_exponential_decay() {
        let mut item = candidate("a", "Artist");
        item.track_count = 10;
        item.favorite_count = 5;
        item.play_count = 5;
        item.completed_count = 3;
        item.last_played_at = 1_000_000 - 7 * SECOND;
        let metrics = compute_metrics(&item, 1_000_000);
        assert!((metrics.recent - 50.0).abs() < 0.001);
        assert!((metrics.favorite - 70.0).abs() < 0.001);
        assert!((metrics.completion - 60.0).abs() < 0.001);
        assert!((metrics.explore - 0.0).abs() < 0.001);
        assert!((metrics.long_unplayed - 100.0 * (1.0 - 2f64.powf(-7.0 / 30.0))).abs() < 0.001);
        let expected = 0.30 * metrics.recent
            + 0.25 * metrics.favorite
            + 0.20 * metrics.long_unplayed
            + 0.15 * metrics.completion
            + 0.10 * metrics.explore;
        assert!((metrics.score - expected).abs() < 0.001);

        item.last_played_at = 5_000_000 - 30 * SECOND;
        let older = compute_metrics(&item, 5_000_000);
        assert!((older.recent - 100.0 * 2f64.powf(-30.0 / 7.0)).abs() < 0.001);
        assert!((older.long_unplayed - 50.0).abs() < 0.001);
    }

    #[test]
    fn new_import_boost_raises_exploration_score() {
        let now = 10_000_000;
        let mut item = candidate("new", "New Artist");
        item.added_at_ms = now * 1000 - 2 * 24 * 60 * 60 * 1000;
        let new_metrics = compute_metrics(&item, now);
        assert!(new_metrics.new_import);
        assert!((new_metrics.explore - 100.0).abs() < 0.001);

        item.added_at_ms = now * 1000 - 30 * 24 * 60 * 60 * 1000;
        let old_metrics = compute_metrics(&item, now);
        assert!(!old_metrics.new_import);
        assert!((old_metrics.explore - 60.0).abs() < 0.001);
    }

    #[test]
    fn same_day_selection_is_deterministic_and_has_no_duplicates() {
        let candidates = history_library();
        let first = generate_daily(
            "2026-12-27",
            20_000,
            5_000_000,
            &candidates,
            42,
            &QueueSignals::default(),
        );
        let second = generate_daily(
            "2026-12-27",
            20_000,
            5_000_000,
            &candidates,
            42,
            &QueueSignals::default(),
        );
        assert_eq!(first, second);
        assert_eq!(first.len(), 8);
        let unique: HashSet<&str> = first.iter().map(|entry| entry.album_id.as_str()).collect();
        assert_eq!(unique.len(), 8);

        let next_day = generate_daily(
            "2026-12-28",
            20_001,
            5_000_000,
            &candidates,
            42,
            &QueueSignals::default(),
        );
        assert_eq!(next_day.len(), 8);
        let next_unique: HashSet<&str> = next_day
            .iter()
            .map(|entry| entry.album_id.as_str())
            .collect();
        assert_eq!(next_unique.len(), 8);
        assert_ne!(first, next_day);
    }

    #[test]
    fn quotas_fill_two_per_category_when_candidates_exist() {
        let candidates = history_library();
        let entries = generate_daily(
            "2026-12-27",
            20_000,
            5_000_000,
            &candidates,
            7,
            &QueueSignals::default(),
        );
        for category in RecommendationCategory::ALL {
            let count = entries
                .iter()
                .filter(|entry| entry.category == category)
                .count();
            assert_eq!(count, CATEGORY_QUOTA, "category {:?}", category);
        }
    }

    #[test]
    fn exposure_penalty_follows_14_day_schedule_and_blocks_today() {
        assert_eq!(exposure_penalty(None, 100), 1.0);
        assert_eq!(exposure_penalty(Some(100), 100), 0.0);
        assert_eq!(exposure_penalty(Some(99), 100), 0.25);
        assert_eq!(exposure_penalty(Some(98), 100), 0.25);
        assert_eq!(exposure_penalty(Some(97), 100), 0.5);
        assert_eq!(exposure_penalty(Some(94), 100), 0.5);
        assert_eq!(exposure_penalty(Some(93), 100), 0.75);
        assert_eq!(exposure_penalty(Some(87), 100), 0.75);
        assert_eq!(exposure_penalty(Some(86), 100), 1.0);

        let mut candidates: Vec<AlbumCandidate> = (0..9)
            .map(|index| candidate(&format!("album-{index}"), &format!("Artist {index}")))
            .collect();
        candidates[0].last_exposed_day = Some(20_000);
        let entries = generate_daily(
            "2026-12-27",
            20_000,
            1_000_000,
            &candidates,
            9,
            &QueueSignals::default(),
        );
        assert_eq!(entries.len(), 8);
        assert!(entries.iter().all(|entry| entry.album_id != "album-0"));
    }

    #[test]
    fn cold_start_samples_eight_and_prefers_distinct_artists() {
        let mut candidates = Vec::new();
        for index in 0..6 {
            candidates.push(candidate(&format!("same-{index}"), "Same Artist"));
        }
        for artist in ["Artist B", "Artist C", "Artist D", "Artist E"] {
            candidates.push(candidate(&format!("other-{artist}"), artist));
        }
        let entries = generate_daily(
            "2026-12-27",
            20_000,
            1_000_000,
            &candidates,
            11,
            &QueueSignals::default(),
        );
        assert_eq!(entries.len(), 8);
        for category in RecommendationCategory::ALL {
            assert_eq!(
                entries
                    .iter()
                    .filter(|entry| entry.category == category)
                    .count(),
                CATEGORY_QUOTA,
                "cold start should present all four sections"
            );
        }
        assert!(
            entries
                .iter()
                .all(|entry| entry.reason == RecommendationReason::DailyPick)
        );
        let artists: HashSet<&str> = entries
            .iter()
            .map(|entry| {
                candidates
                    .iter()
                    .find(|item| item.album_id == entry.album_id)
                    .map(|item| item.artist.as_str())
                    .unwrap()
            })
            .collect();
        assert_eq!(artists.len(), 5);
    }

    #[test]
    fn spare_slots_are_backfilled_into_categories_with_candidates() {
        let mut candidates = Vec::new();
        let mut recent = candidate("recent", "Recent Artist");
        recent.play_count = 2;
        recent.last_played_at = 1_000_000 - SECOND;
        candidates.push(recent);
        for index in 0..9 {
            candidates.push(candidate(
                &format!("unplayed-{index}"),
                &format!("Unplayed Artist {index}"),
            ));
        }
        let entries = generate_daily(
            "2026-12-27",
            20_000,
            1_000_000,
            &candidates,
            13,
            &QueueSignals::default(),
        );
        assert_eq!(entries.len(), 8);
        let unique: HashSet<&str> = entries
            .iter()
            .map(|entry| entry.album_id.as_str())
            .collect();
        assert_eq!(unique.len(), 8);
        let recent_count = entries
            .iter()
            .filter(|entry| entry.category == RecommendationCategory::Recent)
            .count();
        assert_eq!(recent_count, 2);
        for category in RecommendationCategory::ALL {
            assert_eq!(
                entries
                    .iter()
                    .filter(|entry| entry.category == category)
                    .count(),
                CATEGORY_QUOTA,
                "missing sections are filled from the remaining pool"
            );
        }
    }

    #[test]
    fn daily_cache_survives_stat_changes_and_resets_on_new_day() {
        let mut store = RecommendationStore {
            user_seed: 42,
            ..Default::default()
        };
        let mut candidates = history_library();
        let (first, changed) = store.ensure_daily(
            5_000_000,
            "2026-12-27",
            20_000,
            &candidates,
            &QueueSignals::default(),
        );
        assert!(changed);
        assert_eq!(first.len(), 8);
        candidates[0].play_count += 10;
        candidates[0].last_played_at = 5_000_000;
        let (second, changed) = store.ensure_daily(
            5_000_100,
            "2026-12-27",
            20_000,
            &candidates,
            &QueueSignals::default(),
        );
        assert!(!changed);
        assert_eq!(first, second);
        let (next, changed) = store.ensure_daily(
            5_086_400,
            "2026-12-28",
            20_001,
            &candidates,
            &QueueSignals::default(),
        );
        assert!(changed);
        assert_eq!(next.len(), 8);
        assert_eq!(store.daily.as_ref().unwrap().date, "2026-12-28");
    }

    #[test]
    fn exposure_history_deduplicates_per_day_and_prunes_old_entries() {
        let mut store = RecommendationStore::default();
        let entries = vec![DailyEntry {
            album_id: "album-1".into(),
            category: RecommendationCategory::Recent,
            reason: RecommendationReason::RecentlyPlayed,
            score: 50.0,
        }];
        assert!(store.record_exposure("2026-12-27", 20_000, &entries));
        assert!(!store.record_exposure("2026-12-27", 20_000, &entries));
        assert_eq!(store.last_exposed_day("album-1"), Some(20_000));
        store.exposures.push(ExposureRecord {
            album_id: "old".into(),
            shown_date: "2026-11-01".into(),
            day: 19_900,
            slot: 0,
        });
        assert!(store.record_exposure("2026-12-28", 20_001, &entries));
        assert_eq!(store.exposures.len(), 2);
        assert!(
            store
                .exposures
                .iter()
                .all(|record| record.album_id != "old")
        );
    }

    #[test]
    fn play_and_completion_stats_are_recorded_and_capped() {
        let mut store = RecommendationStore::default();
        store.record_completed("track");
        assert_eq!(store.track_stats["track"].completed_count, 1);
        store.record_play_start("track", 123);
        assert_eq!(store.track_stats["track"].play_count, 1);
        assert_eq!(store.track_stats["track"].last_played_at, 123);
        store.record_completed("track");
        store.record_completed("track");
        assert_eq!(store.track_stats["track"].completed_count, 1);
    }

    #[test]
    fn excluded_albums_are_not_recommended() {
        let mut store = RecommendationStore {
            user_seed: 42,
            excluded_albums: vec!["album-0".into()],
            ..Default::default()
        };
        let candidates: Vec<AlbumCandidate> = (0..10)
            .map(|index| candidate(&format!("album-{index}"), &format!("Artist {index}")))
            .collect();
        let (entries, _) = store.ensure_daily(
            5_000_000,
            "2026-12-27",
            20_000,
            &candidates,
            &QueueSignals::default(),
        );
        assert_eq!(entries.len(), 8);
        assert!(entries.iter().all(|entry| entry.album_id != "album-0"));
    }
    #[test]
    fn queue_signal_scores_respect_origin_decay_shuffle_and_duplicate_penalty() {
        let mut queue = QueueSignals {
            current_album: Some("album-a".into()),
            age_secs: 0,
            ..Default::default()
        };
        queue.album_scores.insert("album-b".into(), 90.0);
        queue.artist_scores.insert(artist_key("Band X"), 60.0);
        queue.queued_albums.insert("album-a".into());
        assert_eq!(queue.score_for("album-a", "Band A"), 100.0);
        assert_eq!(queue.score_for("album-b", "Band B"), 90.0);
        assert_eq!(queue.score_for("album-c", "Band X"), 60.0);
        assert_eq!(queue.score_for("album-d", "Band D"), 0.0);
        assert_eq!(queue.duplicate_factor("album-a"), 0.25);
        assert_eq!(queue.duplicate_factor("album-c"), 1.0);

        queue.age_secs = 2 * SECOND;
        assert!((queue.score_for("album-a", "Band A") - 50.0).abs() < 0.001);
        assert!((queue.duplicate_factor("album-a") - 0.625).abs() < 0.001);

        queue.shuffle = true;
        assert!((queue.score_for("album-a", "Band A") - 25.0).abs() < 0.001);
    }

    #[test]
    fn queue_changes_do_not_regenerate_same_day_recommendations() {
        let mut store = RecommendationStore {
            user_seed: 42,
            ..Default::default()
        };
        let candidates = history_library();
        let mut first_queue = QueueSignals {
            current_album: Some("recent-1".into()),
            ..Default::default()
        };
        first_queue.queued_albums.insert("recent-1".into());
        let (first, changed) =
            store.ensure_daily(5_000_000, "2026-12-27", 20_000, &candidates, &first_queue);
        assert!(changed);
        let mut second_queue = QueueSignals {
            current_album: Some("old-1".into()),
            age_secs: 3600,
            shuffle: true,
            ..Default::default()
        };
        second_queue
            .artist_scores
            .insert("old artist 0".into(), 60.0);
        let (second, changed) =
            store.ensure_daily(5_000_100, "2026-12-27", 20_000, &candidates, &second_queue);
        assert!(!changed);
        assert_eq!(first, second);
        let (next, changed) =
            store.ensure_daily(5_086_400, "2026-12-28", 20_001, &candidates, &second_queue);
        assert!(changed);
        assert_eq!(next.len(), 8);
    }
}
