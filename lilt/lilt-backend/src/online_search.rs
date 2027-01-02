//! Search-result deduplication and similarity grouping.
//!
//! Online search results from one gateway may repeat the same remote id;
//! those exact duplicates are merged. Results from different gateways (or
//! different remote ids of the same gateway) are never deleted: they can be
//! different recordings or quality variants. Songs that share a normalized
//! title and artist credit are only labelled as one group so the UI can show
//! that relationship without hiding any version.

use super::{OnlineSong, OnlineTrackRow, format_duration};
use std::collections::{HashMap, HashSet};

/// Remove exact duplicates inside the same plugin (`plugin_id` + `remote_id`),
/// keeping the first occurrence. Cross-plugin entries and distinct remote ids
/// are preserved.
pub(super) fn dedupe_online_songs(songs: impl IntoIterator<Item = OnlineSong>) -> Vec<OnlineSong> {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    songs
        .into_iter()
        .filter(|song| seen.insert((song.plugin_id.clone(), song.remote_id.clone())))
        .collect()
}

/// Normalized title + artist identity used only for display grouping.
fn similarity_key(song: &OnlineSong) -> Option<String> {
    let title = lilt_domain::normalize(&song.title);
    if title.is_empty() {
        return None;
    }
    let artist = lilt_domain::normalize(&song.artist);
    Some(format!("{title}\u{1f}{artist}"))
}

/// Build display rows for search results. Every input song gets its own row;
/// songs sharing a normalized title and artist receive a shared
/// `group_label` such as `同曲 · 3 个版本`.
pub(super) fn search_track_rows(songs: &[OnlineSong]) -> Vec<OnlineTrackRow> {
    let keys: Vec<Option<String>> = songs.iter().map(similarity_key).collect();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for key in keys.iter().flatten() {
        *counts.entry(key.clone()).or_default() += 1;
    }
    songs
        .iter()
        .enumerate()
        .map(|(index, song)| {
            let group_label = keys[index]
                .as_ref()
                .and_then(|key| counts.get(key))
                .filter(|count| **count > 1)
                .map(|count| format!("同曲 · {count} 个版本"))
                .unwrap_or_default();
            OnlineTrackRow {
                id: song.id.clone(),
                index: format!("{:02}", index + 1),
                title: song.title.clone(),
                artist: song.artist.clone(),
                album: song.album.clone(),
                duration: format_duration(song.duration_ms),
                source: song.source_name.clone(),
                group_label,
            }
        })
        .collect()
}
