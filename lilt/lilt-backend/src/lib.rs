//! Sulafat's authoritative backend.
//!
//! This shared Rust library owns the mutable application state: local library,
//! artwork and lyric cache, playlists, queue, playback and plugin host. Front
//! ends never mutate these fields directly. They execute commands and read an
//! immutable [`Snapshot`]; each publication advances a revision that the
//! protocol adapter also exposes as a [`BackendEvent`].

use bern::CommandError;
use bern::media::MediaSource;
use lilt_audio::{AudioEvent, AudioHandle, StreamGate};
use lilt_domain::{
    PlayMode, Queue, QueueOrigin, SearchFields, Track, TrackOrigin, format_duration, search_fields,
};
use lilt_lua::{PluginError, PluginRuntime, PluginSource, RuntimeOptions};
use lilt_protocol::lilt::{
    self, AccountGatewayRow, AlbumCard, Appearance, ArtistCreditPart, ArtistRow, CacheLimit,
    ConsoleTab, DuplicateRow, LibraryTab, LyricLine, OnlineQuality, OnlineTrackRow, Page,
    PlaybackMode, PlaylistRow, PluginRow, PluginUpdateRow, QueueRow, RecommendedAlbumRow,
    RemotePlaylistRow, RemotePlaylistSourceRow, SearchTab, SettingsSection, Snapshot, SortKey,
    SourceRow, StorePluginRow, ThumbCacheLimit, TrackRow,
};
use recommendation::{
    AlbumCandidate, QueueSignals, RecommendationCategory, RecommendationStore, artist_key,
    queue_origin_artist_score, queue_origin_base_score,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use stream_cache::{
    CacheLease, CacheWriter, CancelToken, StreamCache, StreamStoragePolicy, normalize_quality,
};
use walkdir::WalkDir;

mod online_search;
mod plugin_versions;
mod recommendation;
mod stream_cache;
mod thumb_cache;
mod trash;
mod update;

const PAGE_SIZE: usize = 50;
const QUEUE_PAGE_SIZE: usize = 50;
const THUMB_GRID_SIDE: u32 = 384;
const THUMB_DETAIL_SIDE: u32 = 768;
const MAX_ALBUM_CARDS: usize = 12;
const LIBRARY_CARD_PAGE_SIZE: usize = 30;
const MAX_SEARCH_CARDS: usize = 12;
const MAX_RECENT: usize = 50;
const MAX_RECENT_CARDS: usize = 6;
const AUDIO_EXTENSIONS: &[&str] = &["flac", "mp3", "wav", "ogg", "oga", "m4a", "aac"];
const ONLINE_STREAM_TRANSFER_MAX_BYTES: usize = 512 * 1024 * 1024;
const ONLINE_START_BUFFER_MS: u64 = 10_000;
const ONLINE_STREAM_FALLBACK_BYTES: u64 = 256 * 1024;
const ONLINE_STREAM_MIN_BUFFER_BYTES: u64 = 64 * 1024;
const ONLINE_MEDIA_ATTEMPTS: u32 = 3;
const ONLINE_MEDIA_RETRY_DELAY_MS: u64 = 250;
const ONLINE_FAVORITES_PAGE_DELAY_MS: u64 = 400;
const REMOTE_PLAYLIST_PAGE_SIZE: usize = 100;
const REMOTE_PLAYLIST_MAX_PAGES: usize = 20;
const REMOTE_PLAYLIST_SONG_MAX_PAGES: usize = 50;
#[cfg(not(test))]
const REMOTE_PLAYLIST_PAGE_DELAY_MS: u64 = 300;
#[cfg(test)]
const REMOTE_PLAYLIST_PAGE_DELAY_MS: u64 = 0;
const REMOTE_PLAYLIST_REFRESH_SECS: u64 = 300;
/// Capability extension for gateways whose favorites are ordinary playlist
/// folders. The host keeps those folders in the remote playlist list and does
/// not merge them into the separate "My Likes" view.
const FAVORITES_AS_PLAYLISTS_CAPABILITY: &str = "favorites-as-playlists";
/// Capability extension for gateways that can report whether one remote track
/// is currently liked/favorited. The host checks it before writing so a local
/// heart on an already-liked song only records the local association instead of
/// bumping the platform's like time or re-adding it to the default folder.
const FAVORITE_STATE_CAPABILITY: &str = "favoriteState";
const ARTIST_ONLINE_PAGE_SIZE: usize = 100;
const ARTIST_ONLINE_MAX_PAGES: usize = 10;
/// Linked local tracks inspected for their real online artist credit.
const ARTIST_LINK_HINTS_MAX: usize = 3;
/// Maximum bytes downloaded for a cached artist avatar.
const ARTIST_AVATAR_MAX_BYTES: usize = 4 * 1024 * 1024;
const ARTIST_ALBUM_COVER_MAX_BYTES: usize = 4 * 1024 * 1024;

/// Decode workers stay within a small fixed range: enough parallelism for
/// grids without flooding memory/CPU on phones.
fn thumb_decode_workers() -> usize {
    thread::available_parallelism()
        .map(|cores| cores.get())
        .unwrap_or(2)
        .clamp(2, 4)
}
#[cfg(not(test))]
const ARTIST_ONLINE_PAGE_DELAY_MS: u64 = 200;
#[cfg(test)]
const ARTIST_ONLINE_PAGE_DELAY_MS: u64 = 0;
const DOWNLOAD_FOLDER_NAME: &str = "Sulafat Download";
/// Earlier releases used this folder name for local and SAF downloads. Its
/// contents are folded into `Sulafat Download` (and `.lrc` files into
/// `Lyrics`) instead of keeping a second copy of the download folder.
const LEGACY_DOWNLOAD_FOLDER_NAME: &str = "Sulafat Downloads";
const SAF_DOWNLOAD_FOLDER_NAME: &str = "Sulafat Download";
const SAF_LOG_FOLDER_NAME: &str = "Logs";
const SAF_LOCAL_MUSIC_FOLDER_NAME: &str = "Local Music";
const SAF_LYRICS_FOLDER_NAME: &str = "Lyrics";
const SAF_LAYOUT_DIRS: [&str; 4] = [
    SAF_LOG_FOLDER_NAME,
    SAF_DOWNLOAD_FOLDER_NAME,
    SAF_LOCAL_MUSIC_FOLDER_NAME,
    SAF_LYRICS_FOLDER_NAME,
];
const DOWNLOAD_COVER_MAX_BYTES: usize = 4 * 1024 * 1024;
static SAF_EXPORT_LOCK: Mutex<()> = Mutex::new(());

const BRAND_ACCENT: (u8, u8, u8) = (240, 100, 108);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LyricWord {
    start_ms: u64,
    end_ms: u64,
    text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct LyricEntry {
    time_ms: u64,
    end_ms: u64,
    text: String,
    translation: Option<String>,
    /// Per-line romanization from an online lyrics source, when supplied.
    #[serde(default)]
    romanization: Option<String>,
    words: Vec<LyricWord>,
}

#[derive(Clone)]
struct IndexedTrack {
    track: Track,
    fields: SearchFields,
    cover: Option<PathBuf>,
    /// Cover fetched from an online source for a local track that has no
    /// embedded artwork; cleared when Lua plugins are switched off.
    online_cover: Option<PathBuf>,
    lyrics: Vec<LyricEntry>,
    lyric_source: String,
    meta: String,
    track_no: u32,
    year: Option<u32>,
    album_artist: String,
    /// SHA-256 of the audio file when its byte size collides with another file.
    content_hash: String,
    file_size: u64,
}

struct ScannedTrack {
    track: Track,
    cover: Option<PathBuf>,
    lyrics: Vec<LyricEntry>,
    lyric_source: String,
    meta: String,
    track_no: u32,
    year: Option<u32>,
    album_artist: String,
    content_hash: String,
    file_size: u64,
}

#[derive(Clone, Debug)]
struct DuplicateGroup {
    hash: String,
    file_size: u64,
    keeper: String,
    duplicates: Vec<String>,
    members: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct PlaylistRecord {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tracks: Vec<String>,
    #[serde(default)]
    created_at: u64,
}

/// A playlist mirrored from one enabled Lua gateway. Tracks are fetched on
/// demand and cached here; the provider, remote id and gateway name are kept
/// so no platform-specific code has to recognise the source.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct RemotePlaylistRecord {
    #[serde(default)]
    id: String,
    #[serde(default)]
    remote_id: String,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    source_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    owner_name: String,
    #[serde(default)]
    song_count: u64,
    #[serde(default)]
    tracks: Vec<RemotePlaylistTrack>,
    /// Unix seconds of the last successful song-page sync (zero = not loaded).
    #[serde(default)]
    tracks_synced_at: u64,
    /// Unix seconds when the remote playlist list was last fetched.
    #[serde(default)]
    synced_at: u64,
    /// Last song-page refresh failure, kept so the detail page can explain
    /// that cached tracks are being shown.
    #[serde(default)]
    load_error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct RemotePlaylistTrack {
    #[serde(default)]
    id: String,
    #[serde(default)]
    remote_id: String,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    source_name: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: u64,
    #[serde(default)]
    cover_url: Option<String>,
}

impl RemotePlaylistTrack {
    fn from_song(song: &OnlineSong) -> Self {
        Self {
            id: song.id.clone(),
            remote_id: song.remote_id.clone(),
            plugin_id: song.plugin_id.clone(),
            provider: song.provider.clone(),
            source_name: song.source_name.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            album: song.album.clone(),
            duration_ms: song.duration_ms,
            cover_url: song.cover_url.clone(),
        }
    }

    fn to_song(&self) -> OnlineSong {
        OnlineSong {
            id: self.id.clone(),
            remote_id: self.remote_id.clone(),
            plugin_id: self.plugin_id.clone(),
            provider: self.provider.clone(),
            source_name: self.source_name.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            cover_url: self.cover_url.clone(),
        }
    }

    fn to_track(&self) -> Track {
        Track {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            origin: TrackOrigin::Remote {
                plugin: self.plugin_id.clone(),
                provider: self.provider.clone(),
                item_id: self.remote_id.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct RemotePlaylistSourceRecord {
    #[serde(default)]
    id: String,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    last_synced_at: u64,
    #[serde(default)]
    last_error: String,
}

/// Internal metadata for one online result. The transient stream URL and its
/// request headers are intentionally not part of this struct or the snapshot.
#[derive(Clone, Debug)]
struct OnlineSong {
    id: String,
    remote_id: String,
    plugin_id: String,
    provider: String,
    /// Human name of the Lua gateway that produced this row.
    source_name: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
    cover_url: Option<String>,
}

/// Lyrics resolved from an enabled Lua gateway for a local track that had no
/// embedded or sidecar lyrics.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct OnlineLyric {
    lines: Vec<LyricEntry>,
    source: String,
    note: String,
    /// The lyric source explicitly marked the track as pure music (`pureMusic`).
    #[serde(default)]
    instrumental: bool,
}

struct LyricLookupResult {
    track_id: String,
    generation: u64,
    cover: Option<PathBuf>,
    lyric: Option<Result<OnlineLyric, String>>,
}

/// Cached metadata for an online track after it has been resolved to a local
/// cache file, so repeat-one and queue replays keep its cover, lyrics and meta.
#[derive(Clone, Debug)]
struct OnlineTrackInfo {
    meta: String,
    cover_path: Option<PathBuf>,
    lyric: Option<OnlineLyric>,
    lyric_note: String,
    song: OnlineSong,
    source_name: String,
    actual_quality: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct OnlineFavoriteRecord {
    #[serde(default)]
    id: String,
    #[serde(default)]
    remote_id: String,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    source_name: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: u64,
    #[serde(default)]
    cover_url: Option<String>,
    #[serde(default)]
    favorited_at: u64,
}

impl OnlineFavoriteRecord {
    fn from_song(song: &OnlineSong, favorited_at: u64) -> Self {
        Self {
            id: song.id.clone(),
            remote_id: song.remote_id.clone(),
            plugin_id: song.plugin_id.clone(),
            provider: song.provider.clone(),
            source_name: song.source_name.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            album: song.album.clone(),
            duration_ms: song.duration_ms,
            cover_url: song.cover_url.clone(),
            favorited_at,
        }
    }

    fn to_song(&self) -> OnlineSong {
        OnlineSong {
            id: self.id.clone(),
            remote_id: self.remote_id.clone(),
            plugin_id: self.plugin_id.clone(),
            provider: self.provider.clone(),
            source_name: self.source_name.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            cover_url: self.cover_url.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
struct LocalOnlineLink {
    #[serde(default)]
    id: String,
    #[serde(default)]
    remote_id: String,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    source_name: String,
}

#[derive(Clone)]
struct FavoriteItem {
    id: String,
    local_index: Option<usize>,
    online: Option<OnlineFavoriteRecord>,
    favorite_time: u64,
}

/// One background online job target: an isolated runtime built from the
/// plugin package with the same effective permissions and storage directory.
#[derive(Clone)]
struct OnlineGateway {
    plugin_id: String,
    provider: String,
    plugin_name: String,
    source: PluginSource,
    options: RuntimeOptions,
}

/// One search request handed to the single-flight search worker. A newer
/// request replaces an unstarted pending one and cancels the running job.
struct SearchJob {
    generation: u64,
    keyword: String,
    gateways: Vec<OnlineGateway>,
    cancel: CancelToken,
}

struct ArtistJob {
    generation: u64,
    artist: String,
    gateways: Vec<OnlineGateway>,
    link_hints: Vec<ArtistLinkHint>,
    cancel: CancelToken,
}

struct LocalMediaJob {
    generation: u64,
    track_id: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
    need_cover: bool,
    need_lyrics: bool,
    need_translation: bool,
    cache_key: Option<String>,
    sidecar_target: Option<LyricSidecarTarget>,
    gateways: Vec<LocalMediaGateway>,
    cancel: CancelToken,
    wants_lyric_error: bool,
}

/// A one-slot pending queue for a single worker scope. Only one runner thread
/// is ever spawned for the scope: fresh requests replace the pending job while
/// the runner drains the newest one after its cancelled current job exits.
struct FlightQueue<J> {
    state: Mutex<FlightQueueState<J>>,
}

struct FlightQueueState<J> {
    running: bool,
    pending: Option<J>,
}

impl<J> FlightQueue<J> {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(FlightQueueState {
                running: false,
                pending: None,
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, FlightQueueState<J>> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Replace any unstarted pending job with `job`. Returns `true` when the
    /// caller must spawn the runner thread; `false` when the existing runner
    /// will pick the job up.
    fn submit(&self, job: J) -> bool {
        let mut state = self.lock();
        state.pending = Some(job);
        if state.running {
            false
        } else {
            state.running = true;
            true
        }
    }

    /// Take the next job, or clear the running flag and stop the runner.
    fn next(&self) -> Option<J> {
        let mut state = self.lock();
        match state.pending.take() {
            Some(job) => Some(job),
            None => {
                state.running = false;
                None
            }
        }
    }

    fn reset_after_spawn_failure(&self) {
        let mut state = self.lock();
        state.running = false;
        state.pending = None;
    }
}

struct OnlineSearchPart {
    songs: Vec<OnlineSong>,
    problem: Option<String>,
}

struct OnlineSearchOutcome {
    keyword: String,
    songs: Vec<OnlineSong>,
    providers: usize,
    problems: Vec<String>,
}

/// One album returned by an online gateway's `artistAlbums` operation.
#[derive(Clone, Debug)]
struct OnlineArtistAlbum {
    /// Composite id (`<plugin>:album:<remote>`) shared with the snapshot card.
    id: String,
    remote_id: String,
    plugin_id: String,
    source_name: String,
    title: String,
    artist: String,
    song_count: u64,
    /// Cover URL reported by the gateway (`coverUrl`).
    cover_url: Option<String>,
    /// Locally cached cover image, when known.
    cover_path: Option<PathBuf>,
}

/// A local track's linked online song, used to recover the real artist credit
/// carried by the gateway when the local tag joins several artists.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ArtistLinkHint {
    plugin_id: String,
    remote_id: String,
}

#[derive(Clone, Debug)]
struct ArtistAlbumCoverJob {
    album_id: String,
    plugin_id: String,
    remote_id: String,
    url: String,
}

/// Result of resolving one artist across every search-capable Lua gateway.
struct ArtistOnlineOutcome {
    artist: String,
    songs: Vec<OnlineSong>,
    albums: Vec<OnlineArtistAlbum>,
    /// Newly downloaded cached avatar for the matched online artist.
    avatar: Option<PathBuf>,
    providers: usize,
    problems: Vec<String>,
    /// True when a page cap stopped a catalog before it ended.
    truncated: bool,
}

struct OnlinePlayAudio {
    song: OnlineSong,
    source_name: String,
    actual_quality: String,
    path: String,
    playing: bool,
    resume_ms: u64,
    stream_gate: Option<StreamGate>,
    lease: Option<CacheLease>,
}

struct OnlineDownloadOutcome {
    path: PathBuf,
    label: String,
    warning: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct DownloadTags {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    year: Option<u32>,
    lyrics: Option<String>,
    cover_url: Option<String>,
}

struct DownloadEnrichment {
    warning: Option<String>,
    lyrics: Option<String>,
}

enum DownloadTarget {
    Folder(PathBuf),
    SafTree {
        tree_uri: String,
        staging_root: PathBuf,
    },
}

/// Where an online lyric resolved for a local track is exported as a sidecar.
enum LyricSidecarTarget {
    SafTree(String),
    Folder(PathBuf),
}

fn download_target_for(folder: &str, download_folder: Option<&str>) -> DownloadTarget {
    if let Some(saf) = download_folder
        .map(str::trim)
        .filter(|value| is_saf_url(value))
    {
        return DownloadTarget::SafTree {
            tree_uri: saf.to_string(),
            staging_root: data_dir().join("downloads"),
        };
    }
    if is_saf_url(folder) {
        DownloadTarget::SafTree {
            tree_uri: folder.trim().to_string(),
            staging_root: data_dir().join("downloads"),
        }
    } else {
        DownloadTarget::Folder(PathBuf::from(folder).join(DOWNLOAD_FOLDER_NAME))
    }
}

struct ResolvedOnlineStream {
    url: String,
    headers: BTreeMap<String, String>,
    suffix: String,
    actual_quality: String,
    bit_rate: u64,
    size: u64,
    storage_policy: StreamStoragePolicy,
}

#[derive(Debug)]
struct OnlineFavoriteOutcome {
    online: OnlineFavoriteRecord,
    desired: bool,
    /// Whether the online state actually had to be written.
    changed: bool,
}

struct RemotePlaylistSourceOutcome {
    source_id: String,
    plugin_id: String,
    provider: String,
    source_name: String,
    synced_at: u64,
    outcome: Result<Vec<RemotePlaylistRecord>, String>,
}

enum QrEvent {
    Ticket(Result<PathBuf, String>),
    Check(i64),
    /// The check missed (network hiccup while the phone slept or the app was
    /// backgrounded); keep the QR alive and keep polling.
    Retrying,
    /// The first valid poll answer after one or more transient failures.
    Recovered,
    /// The polling window ended without any server-confirmed answer.
    PollTimeout,
    Error(String),
}

struct OnlinePlayFailure {
    source_name: String,
    message: String,
}

struct OnlineMediaOutcome {
    track_id: String,
    cover_path: Option<String>,
    lyric: Result<OnlineLyric, String>,
}

enum OnlineTaskResult {
    SearchGateway {
        generation: u64,
        order: usize,
        songs: Vec<OnlineSong>,
        problem: Option<String>,
    },
    SearchFinished {
        generation: u64,
        providers: usize,
        problems: Vec<String>,
        cancelled: bool,
        error: Option<String>,
    },
    Artist {
        generation: u64,
        outcome: ArtistOnlineOutcome,
    },
    ArtistAlbumCovers {
        generation: u64,
        album_ids: Vec<String>,
    },
    AlbumSongs {
        generation: u64,
        album_id: String,
        outcome: Result<Vec<OnlineSong>, String>,
    },
    AlbumLookup {
        generation: u64,
        album_id: String,
        outcome: Result<(OnlineArtistAlbum, Vec<OnlineSong>), String>,
    },
    AlbumCover {
        generation: u64,
        album_id: String,
        cover_path: PathBuf,
    },
    PlayAudio {
        generation: u64,
        outcome: Result<OnlinePlayAudio, OnlinePlayFailure>,
    },
    PlayMedia {
        generation: u64,
        outcome: OnlineMediaOutcome,
    },
    Download {
        track_id: String,
        outcome: Result<OnlineDownloadOutcome, String>,
    },
    FavoriteSet {
        local_id: Option<String>,
        desired: bool,
        outcome: Result<Option<OnlineFavoriteOutcome>, String>,
    },
    FavoritesSync {
        outcome: Result<Vec<OnlineFavoriteRecord>, String>,
    },
    RemotePlaylistsSync {
        outcome: Result<Vec<RemotePlaylistSourceOutcome>, String>,
    },
    RemotePlaylistSongs {
        generation: u64,
        playlist_id: String,
        outcome: Result<Vec<RemotePlaylistTrack>, String>,
    },
    Qr {
        generation: u64,
        event: QrEvent,
    },
    Session {
        generation: u64,
        outcome: Result<Option<String>, String>,
    },
    Login {
        generation: u64,
        outcome: Result<Option<String>, String>,
    },
    Logout {
        generation: u64,
        outcome: Result<(), String>,
    },
}

/// Background workers report a panic as an ordinary failed terminal result so
/// the UI never stays on a loading state when a worker thread unwinds.
fn catch_worker_panic<T>(work: impl FnOnce() -> T) -> Result<T, ()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).map_err(|_| ())
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Persist {
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default)]
    favorite_time: HashMap<String, u64>,
    #[serde(default)]
    added_at: HashMap<String, u64>,
    #[serde(default)]
    recent: Vec<String>,
    #[serde(default)]
    playlists: Vec<PlaylistRecord>,
    /// Remote playlists cached from enabled Lua gateways.
    #[serde(default)]
    remote_playlists: Vec<RemotePlaylistRecord>,
    /// Per-gateway remote playlist sync metadata.
    #[serde(default)]
    remote_playlist_sources: Vec<RemotePlaylistSourceRecord>,
    /// Remote playlist source ids the user collapsed on the Playlists page.
    #[serde(default)]
    collapsed_remote_playlist_sources: Vec<String>,
    #[serde(default)]
    next_playlist_id: u64,
    #[serde(default)]
    volume: Option<i64>,
    #[serde(default)]
    appearance: Option<String>,
    #[serde(default)]
    borderless_window: bool,
    /// None until the first exit asks; true = minimize to tray, false = quit.
    #[serde(default)]
    exit_minimize: Option<bool>,
    #[serde(default)]
    online_quality: Option<String>,
    /// Plugin id chosen for account sign-in when several login-capable
    /// gateways are enabled. `None` keeps the legacy first-capable fallback.
    #[serde(default)]
    account_gateway: Option<String>,
    /// Installed plugin ids the user switched off in Settings > Lua plugins.
    #[serde(default)]
    disabled_plugins: Vec<String>,
    /// Per-plugin first-run network consent: true = allowed, false = denied.
    /// Missing entries are prompted on the next scan.
    #[serde(default)]
    plugin_network_grants: HashMap<String, bool>,
    /// Folder the user last scanned, so a restart keeps it instead of
    /// falling back to the default Music folder.
    #[serde(default)]
    library_folder: Option<String>,
    /// Cached online favorites for the merged "我喜欢" view.
    #[serde(default)]
    online_favorites: Vec<OnlineFavoriteRecord>,
    /// Local library track id -> online song link (created by downloads or
    /// favorite sync matching).
    #[serde(default)]
    local_online_links: HashMap<String, LocalOnlineLink>,
    /// Playback queue restored across sessions. Remote-playlist entries are
    /// kept and re-resolved through their Lua gateway; one-off online
    /// cache-only entries are not persisted.
    #[serde(default)]
    queue_tracks: Vec<Track>,
    #[serde(default)]
    queue_origins: Vec<QueueOrigin>,
    #[serde(default)]
    queue_current: Option<usize>,
    #[serde(default)]
    play_mode: Option<PlayMode>,
    /// Unix seconds when the queue was last changed or advanced; drives the
    /// short-term queue intent decay in recommendations.
    #[serde(default)]
    queue_touched_at: u64,
    /// Online stream cache quota in MiB; missing keeps the platform default.
    #[serde(default)]
    cache_limit_mb: Option<u64>,
    /// Disk quota for generated cover thumbnails in MiB; missing keeps 64.
    #[serde(default)]
    thumb_cache_limit_mb: Option<u64>,
    /// Android SAF tree used for downloads and diagnostic exports.
    #[serde(default)]
    download_folder: Option<String>,
    /// Explicit opt-in for proxy fake-IP DNS answers (198.18.0.0/15).
    #[serde(default)]
    allow_fake_ip: bool,
    /// Hide per-line lyric translations (missing means show them, as before).
    #[serde(default)]
    lyrics_hide_translation: bool,
    /// Show per-line romanization when the online source supplies it.
    #[serde(default)]
    lyrics_show_romanization: bool,
    /// Content hashes of duplicate groups the user chose to keep.
    #[serde(default)]
    kept_duplicate_hashes: Vec<String>,
    /// Application and Lua plugin update policies and the last known app
    /// release. Missing in older state files -> recommended defaults
    /// (automatic checks on, manual download/install).
    #[serde(default)]
    update: update::UpdatePrefs,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

struct ThumbJob {
    dedupe_key: String,
    key: String,
    cover: PathBuf,
    side: u32,
    priority: u8,
    seq: u64,
}

struct ThumbQueueState {
    jobs: Vec<ThumbJob>,
    pending: HashSet<String>,
    next_seq: u64,
}

/// Bounded, prioritized thumbnail scheduler: at most two workers decode
/// covers; visible-page jobs run first, adjacent-page jobs preload, and
/// switching pages cancels jobs for regions that are no longer adjacent.
struct ThumbQueue {
    state: Mutex<ThumbQueueState>,
    ready: Condvar,
}

impl Default for ThumbQueue {
    fn default() -> Self {
        Self {
            state: Mutex::new(ThumbQueueState {
                jobs: Vec::new(),
                pending: HashSet::new(),
                next_seq: 0,
            }),
            ready: Condvar::new(),
        }
    }
}

impl ThumbQueue {
    /// Queue one thumbnail tier unless it is already pending. Returns true when
    /// a new job was added.
    fn enqueue(&self, key: String, side: u32, cover: PathBuf, priority: u8) -> bool {
        let dedupe_key = format!("{key}@{side}");
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.pending.contains(&dedupe_key) {
            return false;
        }
        let seq = state.next_seq;
        state.next_seq = state.next_seq.wrapping_add(1);
        state.pending.insert(dedupe_key.clone());
        state.jobs.push(ThumbJob {
            dedupe_key,
            key,
            cover,
            side,
            priority,
            seq,
        });
        self.ready.notify_one();
        true
    }

    /// Keep only jobs for the given keys (current page, adjacent pages and the
    /// current track) and drop everything else waiting in the queue.
    fn retain(&self, active: &HashSet<String>) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = state.jobs.len();
        state.jobs.retain(|job| active.contains(&job.key));
        state.pending = state.jobs.iter().map(|job| job.key.clone()).collect();
        state.jobs.len() != before
    }

    fn pop(&self) -> ThumbJob {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            if !state.jobs.is_empty() {
                let index = state
                    .jobs
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, job)| (job.priority, job.seq))
                    .map(|(index, _)| index)
                    .unwrap_or(0);
                return state.jobs.remove(index);
            }
            state = self
                .ready
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn finish(&self, key: &str) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.pending.remove(key);
    }
}

struct ThumbDone {
    dedupe_key: String,
}

struct ThumbPlan {
    active: HashSet<String>,
    jobs: Vec<(String, PathBuf, u32, u8)>,
}

impl ThumbPlan {
    fn new() -> Self {
        Self {
            active: HashSet::new(),
            jobs: Vec::new(),
        }
    }

    fn add_track(&mut self, track: &IndexedTrack, side: u32, priority: u8) {
        let Some(cover) = effective_cover(track) else {
            return;
        };
        let Some(key) = cover_hash(cover) else {
            return;
        };
        let dedupe_key = format!("{key}@{side}");
        self.active.insert(dedupe_key);
        // Serving a cached thumbnail refreshes its LRU timestamp; a missing
        // one (never generated or already evicted) is queued for regeneration.
        if served_thumb_path(cover, side).is_none() {
            self.jobs.push((key, cover.to_path_buf(), side, priority));
        }
    }
}

#[derive(Clone)]
struct PluginNetworkInfo {
    meta: String,
    hosts: Vec<String>,
    storage: bool,
}

struct ScannedPlugin {
    id: String,
    name: String,
    version: String,
    description: String,
    api_version: u32,
    permissions: String,
    network_hosts: Vec<String>,
    has_network: bool,
    storage: bool,
    provider: String,
    meta: String,
    needs_consent: bool,
    network_allowed: bool,
    runtime: Option<PluginRuntime>,
    describe_value: Option<serde_json::Value>,
}

/// Source metadata taken from a gateway's `describe` response, so display
/// names and quality labels follow the installed provider instead of a
/// hard-coded service.
#[derive(Clone, Default)]
struct ProviderDescribe {
    name: String,
    quality_labels: HashMap<String, String>,
    auth: Vec<String>,
}

pub struct Backend {
    state: Snapshot,
    library: Vec<IndexedTrack>,
    opened_tracks: Vec<IndexedTrack>,
    filtered: Vec<usize>,
    by_id: HashMap<String, usize>,
    queue: Queue,
    queue_page: usize,
    page: usize,
    thumb_queue: Option<Arc<ThumbQueue>>,
    thumb_rx: Receiver<ThumbDone>,
    thumb_scheduled: bool,
    page_history: Vec<Page>,
    query: String,
    audio: Option<AudioHandle>,
    audio_events: Receiver<AudioEvent>,
    scan_tx: Sender<Result<Vec<ScannedTrack>, String>>,
    scan_rx: Receiver<Result<Vec<ScannedTrack>, String>>,
    duplicate_groups: Vec<DuplicateGroup>,
    update_tx: Sender<UpdateTaskResult>,
    update_rx: Receiver<UpdateTaskResult>,
    update_pending: bool,
    app_update_status_before_check: String,
    store_tx: Sender<StoreTaskResult>,
    store_rx: Receiver<StoreTaskResult>,
    store_entries: Vec<StoreEntry>,
    store_pending: bool,
    store_refresh_reason: StoreRefreshReason,
    store_refresh_manual: bool,
    plugin_update_status_before_check: String,
    lyric_tx: Sender<LyricLookupResult>,
    lyric_rx: Receiver<LyricLookupResult>,
    lyric_lookup_generation: u64,
    lyric_cache: HashMap<String, OnlineLyric>,
    online_task_tx: Sender<OnlineTaskResult>,
    online_task_rx: Receiver<OnlineTaskResult>,
    online_search_generation: u64,
    /// Keyword of the current search, used while progressive gateway events
    /// arrive before the final result summary.
    online_search_keyword: String,
    /// Completed per-gateway search parts keyed by gateway order, so results
    /// are always displayed in gateway order even if events interleave.
    online_search_parts: BTreeMap<usize, OnlineSearchPart>,
    online_search_cancel: Option<CancelToken>,
    search_flight: Arc<FlightQueue<SearchJob>>,
    artist_online_generation: u64,
    artist_online_cancel: Option<CancelToken>,
    artist_flight: Arc<FlightQueue<ArtistJob>>,
    /// Artist key of the current (or last) online artist lookup.
    artist_online_requested: String,
    /// True when the last artist lookup produced no works because it failed.
    /// Re-entering the artist page explicitly clears the requested key so the
    /// failed lookup can be retried without retrying on every rebuild.
    artist_online_failed: bool,
    artist_online_songs: Vec<OnlineSong>,
    artist_online_albums: Vec<OnlineArtistAlbum>,
    online_album_generation: u64,
    online_album_cancel: Option<CancelToken>,
    /// Composite id of the online album currently loaded in album detail.
    online_album_requested: String,
    /// True when the last online album lookup failed. Re-opening the album
    /// clears the requested key once, while plain rebuilds do not retry.
    online_album_failed: bool,
    /// Metadata of the online album selected in album detail.
    online_album_info: Option<OnlineArtistAlbum>,
    online_album_songs: Vec<OnlineSong>,
    online_play_generation: u64,
    online_session_generation: u64,
    online_track_cache: HashMap<String, OnlineTrackInfo>,
    stream_gates: HashMap<String, StreamGate>,
    stream_cache: Option<StreamCache>,
    online_play_cancel: Option<CancelToken>,
    local_media_cancel: Option<CancelToken>,
    local_media_flight: Arc<FlightQueue<LocalMediaJob>>,
    cache_leases: HashMap<PathBuf, CacheLease>,
    current_audio_path: Option<PathBuf>,
    last_published: Option<Snapshot>,
    wake: Option<Waker>,
    base_position_ms: u64,
    current_duration_ms: u64,
    /// First differing drag sample while confirming a real seek preview.
    seek_preview_candidate: Option<(Instant, i64)>,
    volume: f32,
    audio_error: Option<String>,
    initialized: bool,
    current_lyrics: Vec<LyricEntry>,
    lyric_cursor: i64,
    lyric_follow_paused: bool,
    lyric_follow_resume_at: Option<Instant>,
    lua_enabled: bool,
    window_mode_synced: Option<bool>,
    window_sync_scheduled: bool,
    exit_prompt_open: bool,
    main_window_seen_open: bool,
    exit_quit_at: Option<Instant>,
    persist: Persist,
    favorites: HashSet<String>,
    selected_album: String,
    selected_artist: String,
    selected_playlist: String,
    recent_plan: Vec<usize>,
    recommendation: RecommendationStore,
    current_play_completed: bool,
    /// Live Luau VMs owned by the backend. The beta protocol can list and
    /// reload them; future provider UI calls will enter this same collection.
    plugin_runtimes: Vec<PluginRuntime>,
    /// Network metadata captured from each manifest before consent stripping,
    /// so a denied plugin can reopen the consent prompt from Settings.
    plugin_network_info: HashMap<String, PluginNetworkInfo>,
    plugin_provider_info: HashMap<String, ProviderDescribe>,
    online_songs: Vec<OnlineSong>,
    online_query: String,
    favorite_items: Vec<FavoriteItem>,
    favorites_sync_pending: bool,
    favorites_sync_last: Option<Instant>,
    remote_playlists_sync_pending: bool,
    remote_playlists_sync_last: Option<Instant>,
    remote_playlist_generation: u64,
    remote_playlist_loading_id: Option<String>,
    /// Songs of the currently selected remote playlist, in gateway order.
    remote_playlist_songs: Vec<RemotePlaylistTrack>,
    qr_login_generation: u64,
    qr_live_generation: Arc<AtomicU64>,
    /// Recent automatic QR renewals while the account page stayed open;
    /// guards against a gateway that keeps answering "expired" immediately.
    qr_auto_refreshes: u32,
    qr_last_auto_refresh: Option<Instant>,
    /// True between Check(803) and its account-session result, so duplicate
    /// 803 events cannot start a second session refresh.
    qr_session_refreshing: bool,
    lyric_clock_ms: u64,
    lyric_since_unix: f64,
    revision: u64,
}

/// A change notification from the backend.
///
/// A notification carries the revision of the complete snapshot that must be
/// read next. Snapshots are immutable values; events never contain a mutable
/// state reference and never require the GUI and backend to share memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BackendEvent {
    /// A new complete snapshot is available at `revision`.
    SnapshotPublished { revision: u64 },
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn relative_time_label(timestamp: u64) -> String {
    if timestamp == 0 {
        return "尚未同步".into();
    }
    let elapsed = now_secs().saturating_sub(timestamp);
    if elapsed < 60 {
        "刚刚".into()
    } else if elapsed < 3600 {
        format!("{} 分钟前", elapsed / 60)
    } else if elapsed < 86_400 {
        format!("{} 小时前", elapsed / 3600)
    } else {
        format!("{} 天前", elapsed / 86_400)
    }
}

fn now_secs_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// The data directory is resolved once and cached: on Android the answer
/// comes from a host round-trip that only works while the engine owns the
/// thread, and scan/cache workers must see the same path the engine picked.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR.get() {
        return dir.clone();
    }
    let resolved = resolve_data_dir();
    // A resolution that fell through to the relative placeholder (an Android
    // call made outside the engine) must not be cached forever; a later
    // engine-context call gets to fix it.
    let env_override = std::env::var_os("LILT_DATA_DIR").is_some_and(|v| !v.is_empty());
    if env_override || resolved != *".lilt-data" {
        let _ = DATA_DIR.set(resolved.clone());
    }
    resolved
}

fn resolve_cache_root(
    data: &Path,
    data_dir_override: bool,
    platform_cache: Option<PathBuf>,
) -> PathBuf {
    if !data_dir_override && let Some(cache) = platform_cache {
        return cache;
    }
    data.join("cache")
}

/// Root for regenerable data (online stream cache, spool, SAF materialization,
/// cover artwork and online lyric matches). On Android this is the app cache
/// directory, which the system backup and device transfer exclude;
/// `LILT_DATA_DIR` keeps isolated instances inside their redirected directory.
fn cache_root() -> PathBuf {
    // Unit tests must never touch the platform cache either: they run with
    // the per-process test data directory below, so keep the cache inside it.
    #[cfg(test)]
    let data_override = true;
    #[cfg(not(test))]
    let data_override = std::env::var_os("LILT_DATA_DIR").is_some_and(|v| !v.is_empty());
    resolve_cache_root(&data_dir(), data_override, bern::storage::cache_dir())
}

fn covers_root() -> PathBuf {
    cache_root().join("covers")
}

fn lyrics_cache_root() -> PathBuf {
    cache_root().join("lyrics")
}

fn migrate_legacy_cache_dirs(data: &Path, cache: &Path) {
    // Every one of these directories is regenerable cache: streams/spool are
    // refetched, cover copies are re-extracted or downloaded, and online lyric
    // matches are looked up again. Leaving them in the data directory made
    // device backups carry them, so drop the old copies once.
    for name in ["streams", "spool", "covers", "lyrics"] {
        let legacy = data.join(name);
        let target = cache.join(name);
        if legacy != target {
            let _ = fs::remove_dir_all(&legacy);
        }
    }
}

fn resolve_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LILT_DATA_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    // Tests that exercise commands which persist state (remote playlist sync,
    // account sync, plugin consent, ...) used to write straight into the
    // developer's real %LOCALAPPDATA%\Lilt\state.json and wipe personal
    // libraries. Always give the test process its own scratch directory
    // unless LILT_DATA_DIR explicitly selects one above.
    #[cfg(test)]
    {
        return std::env::temp_dir().join(format!("lilt-test-data-{}", std::process::id()));
    }
    #[cfg(not(test))]
    {
        #[cfg(target_os = "android")]
        if let Some(ext) = bern::platform::external_files_dir() {
            return ext.join("lilt");
        }
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("Lilt");
        }
        #[cfg(unix)]
        {
            if let Some(dir) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
                return PathBuf::from(dir).join("lilt");
            }
            if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
                return PathBuf::from(home).join(".local/share/lilt");
            }
        }
        PathBuf::from(".lilt-data")
    }
}

/// Sort bucket for the library: letters first A–Z (including romanised Han),
/// then number/symbol-prefixed names, then unknown/empty entries.
fn sort_rank(text: &str) -> u8 {
    let trimmed = text.trim();
    if trimmed.is_empty() || is_unknown_label(trimmed) {
        return 2;
    }
    match trimmed.chars().find(|c| c.is_alphanumeric()) {
        Some(c) if c.is_alphabetic() => 0,
        Some(_) => 1,
        None => 2,
    }
}

fn starts_with_ascii_ci(bytes: &[u8], at: usize, needle: &[u8]) -> bool {
    bytes.len() >= at + needle.len() && bytes[at..at + needle.len()].eq_ignore_ascii_case(needle)
}

fn redact_windows_paths(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let drive = i + 3 <= bytes.len()
            && bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (i + 2 < bytes.len() && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/'))
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric());
        if drive {
            i += 3;
            while i < bytes.len() {
                let ch = text[i..].chars().next().unwrap();
                if ch.is_whitespace()
                    || matches!(ch, '"' | '\'' | '<' | '>' | ')' | '}' | ']' | ',' | ';')
                    || matches!(ch, '，' | '。' | '；' | '：' | '、' | '（' | '）')
                {
                    break;
                }
                i += ch.len_utf8();
            }
            out.push_str("<REDACTED_PATH>");
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_user_paths(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let matched = ["/home/", "/Users/", "/storage/emulated/0/"]
            .iter()
            .find(|marker| starts_with_ascii_ci(bytes, i, marker.as_bytes()));
        if let Some(marker) = matched {
            i += marker.len();
            while i < bytes.len() {
                let ch = text[i..].chars().next().unwrap();
                if ch.is_whitespace()
                    || matches!(ch, '"' | '\'' | '<' | '>' | ')' | '}' | ']' | ',' | ';')
                    || matches!(ch, '，' | '。' | '；' | '：' | '、')
                {
                    break;
                }
                i += ch.len_utf8();
            }
            out.push_str("<REDACTED_PATH>");
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_urls(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let matched = ["https://", "http://", "file://"]
            .iter()
            .find(|marker| starts_with_ascii_ci(bytes, i, marker.as_bytes()));
        if let Some(marker) = matched {
            i += marker.len();
            while i < bytes.len() {
                let ch = text[i..].chars().next().unwrap();
                if ch.is_whitespace()
                    || matches!(
                        ch,
                        '"' | '\'' | '<' | '>' | ')' | '}' | ']' | '，' | '。' | '；'
                    )
                {
                    break;
                }
                i += ch.len_utf8();
            }
            out.push_str("<REDACTED_URL>");
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_secret_values(text: &str) -> String {
    const MARKERS: &[&str] = &[
        "set-cookie",
        "cookie",
        "music_u",
        "music_a",
        "__csrf",
        "csrf",
        "access_token",
        "refresh_token",
        "authorization",
        "bearer",
        "token",
        "password",
        "passwd",
        "secret",
        "session",
        "api_key",
        "apikey",
    ];
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        let found = if boundary {
            MARKERS
                .iter()
                .find(|marker| starts_with_ascii_ci(bytes, i, marker.as_bytes()))
        } else {
            None
        };
        if let Some(marker) = found {
            let mut j = i + marker.len();
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            let is_bearer = marker.eq_ignore_ascii_case("bearer");
            let separator = j < bytes.len() && (bytes[j] == b'=' || bytes[j] == b':');
            if separator || is_bearer {
                let sep_char = if separator { Some(bytes[j]) } else { None };
                let colon_header = sep_char == Some(b':');
                if separator {
                    j += 1;
                }
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    j += 1;
                }
                while j < bytes.len() {
                    let ch = text[j..].chars().next().unwrap();
                    if ch == '\n' || ch == '\r' || ch == '"' || ch == '\'' {
                        break;
                    }
                    if colon_header {
                        if ch == '&' || ch == ';' {
                            break;
                        }
                    } else if ch.is_whitespace()
                        || matches!(ch, '&' | ';' | ',' | '}' | ']' | ')' | '，' | '。' | '；')
                    {
                        break;
                    }
                    j += ch.len_utf8();
                }
                out.push_str(marker);
                if let Some(sep) = sep_char {
                    out.push(sep as char);
                }
                out.push_str("<REDACTED>");
                i = j;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn sanitize_diagnostic_text(input: &str, roots: &[String]) -> String {
    let mut text = redact_windows_paths(input);
    text = redact_user_paths(&text);
    let mut ordered: Vec<String> = roots
        .iter()
        .filter(|root| !root.trim().is_empty())
        .cloned()
        .collect();
    ordered.sort_by_key(|root| std::cmp::Reverse(root.len()));
    for root in ordered {
        let trimmed = root.trim_end_matches(['\\', '/']);
        if trimmed.len() < 2 {
            continue;
        }
        for variant in [
            trimmed.to_string(),
            trimmed.replace('\\', "/"),
            trimmed.replace('/', "\\"),
        ] {
            if variant.len() >= 2 {
                text = text.replace(&variant, "<REDACTED_PATH>");
            }
        }
    }
    text = redact_urls(&text);
    redact_secret_values(&text)
}

fn favorite_matches_local(track: &Track, record: &OnlineFavoriteRecord) -> bool {
    let local_title = lilt_domain::normalize(&track.title);
    let online_title = lilt_domain::normalize(&record.title);
    if local_title.is_empty() || local_title != online_title {
        return false;
    }
    let local_artist = track.display_artist();
    let local_tokens = artist_tokens(local_artist);
    let online_tokens = artist_tokens(&record.artist);
    let local_artist_norm = lilt_domain::normalize(local_artist);
    let online_artist_norm = lilt_domain::normalize(&record.artist);
    let artist_ok = local_tokens.is_empty()
        || online_tokens.is_empty()
        || !local_tokens.is_disjoint(&online_tokens)
        || (!local_artist_norm.is_empty()
            && (local_artist_norm.contains(&online_artist_norm)
                || online_artist_norm.contains(&local_artist_norm)));
    if !artist_ok {
        return false;
    }
    let duration_ok = track.duration_ms == 0
        || record.duration_ms == 0
        || track.duration_ms.abs_diff(record.duration_ms) <= 3_000;
    let local_album = lilt_domain::normalize(track.display_album());
    let online_album = lilt_domain::normalize(&record.album);
    let album_ok = !local_album.is_empty()
        && local_album == online_album
        && !is_unknown_label(track.display_album())
        && !is_unknown_label(&record.album);
    artist_ok && (duration_ok || album_ok)
}

fn is_unknown_label(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "未知曲目"
            | "未知歌曲"
            | "未知标题"
            | "未知艺术家"
            | "未知专辑"
            | "unknown"
            | "unknown artist"
            | "unknown album"
            | "unknown title"
            | "untitled"
    )
}

fn platform_label() -> String {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    match std::env::consts::OS {
        "windows" => format!("Windows {arch}"),
        "android" => format!("Android {arch}"),
        "macos" => format!("macOS {arch}"),
        "linux" => format!("Linux {arch}"),
        other => other.to_string(),
    }
}

/// Official plugin repository (GitHub) used by the in-app plugin store.
/// The tree API lists every file once; manifests and plugin files are fetched
/// from the raw host, which is not subject to the API request quota.
const STORE_TREE_URL: &str =
    "https://api.github.com/repos/houmu05/sulafat-plugins/git/trees/main?recursive=1";
const STORE_RAW_BASE: &str = "https://raw.githubusercontent.com/houmu05/sulafat-plugins/main/";
const STORE_HOST_ALLOW: &[&str] = &["api.github.com", "raw.githubusercontent.com"];
const STORE_MAX_FILES: usize = 256;
const STORE_MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
const STORE_MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const STORE_ALLOWED_EXTENSIONS: &[&str] = &["json", "lua", "md", "txt", "html", "css", "js", "svg"];

#[derive(Clone, Debug)]
struct StoreFile {
    path: String,
    sha: String,
}

#[derive(Clone, Debug)]
struct StoreEntry {
    id: String,
    dir: String,
    name: String,
    version: String,
    description: String,
    permissions: String,
    files: Vec<StoreFile>,
}

enum StoreTaskResult {
    Refreshed(Result<Vec<StoreEntry>, String>),
    Installed {
        id: String,
        result: Result<(String, String), String>,
    },
    Updated {
        outcomes: Vec<PluginUpdateOutcome>,
    },
}

enum UpdateTaskResult {
    Checked {
        manual: bool,
        result: Result<update::ReleaseInfo, String>,
    },
    Downloaded(Result<update::DownloadedUpdate, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StoreRefreshReason {
    Store,
    CheckUpdates,
    CheckAndUpdate,
}

struct PluginUpdateOutcome {
    id: String,
    result: Result<(String, String), String>,
}

/// Turn transport errors into short, user-facing Chinese messages while
/// leaving already-specific backend messages intact.
fn network_error_text(error: &str) -> String {
    if error.contains("unavailable on this platform") {
        return "当前平台暂不支持联网请求。".into();
    }
    if error.contains("GitHub 返回状态 403") || error.contains("状态 403") {
        return "GitHub 暂时拒绝访问（可能触发了频率限制），请稍后再试。".into();
    }
    if error.contains("HTTP transport failed")
        || error.contains("DNS resolution")
        || error.contains("Android HTTPS")
        || error.contains("non-public address")
        || error.contains("timed out")
        || error.contains("timeout")
    {
        return "网络连接失败，请检查网络或代理设置后重试。".into();
    }
    error.to_string()
}

fn app_github_get(
    url: &str,
    headers: BTreeMap<String, String>,
    max_body: usize,
) -> Result<Vec<u8>, String> {
    let allow: Vec<String> = STORE_HOST_ALLOW
        .iter()
        .map(|host| host.to_string())
        .collect();
    let (status, body) = lilt_lua::app_https_get(url, &allow, headers, max_body)?;
    if status != 200 {
        return Err(format!("GitHub 返回状态 {status}"));
    }
    Ok(body)
}

fn store_request_headers() -> BTreeMap<String, String> {
    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), "Sulafat-plugin-store".to_string());
    headers.insert(
        "accept".to_string(),
        "application/vnd.github+json".to_string(),
    );
    headers
}

/// Fetch every plugin directory from the official plugin repository: the
/// recursive git tree lists the files, each manifest is read from the raw host.
fn fetch_store_entries() -> Result<Vec<StoreEntry>, String> {
    let tree_body = app_github_get(STORE_TREE_URL, store_request_headers(), 2 * 1024 * 1024)?;
    let tree: serde_json::Value =
        serde_json::from_slice(&tree_body).map_err(|_| "插件商店索引不是有效 JSON".to_string())?;
    let grouped = parse_store_tree(&tree)?;
    let mut entries = Vec::new();
    for (dir, files) in grouped {
        let manifest_file = files
            .iter()
            .find(|file| file.path == "manifest.json")
            .ok_or_else(|| format!("{dir} 缺少 manifest.json"))?;
        let manifest_url = format!("{STORE_RAW_BASE}plugins/{dir}/manifest.json");
        let manifest_body = app_github_get(&manifest_url, store_request_headers(), 256 * 1024)
            .map_err(|error| format!("读取 {dir} 的清单失败：{}", network_error_text(&error)))?;
        if github_blob_sha1(&manifest_body) != manifest_file.sha {
            return Err(format!(
                "{dir} 的 manifest.json 校验失败：内容与仓库索引不一致"
            ));
        }
        let manifest: serde_json::Value = serde_json::from_slice(&manifest_body)
            .map_err(|_| format!("{dir} 的 manifest.json 不是有效 JSON"))?;
        let id = manifest
            .get("id")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if !valid_plugin_id(&id) {
            continue;
        }
        let name = manifest
            .get("name")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&id)
            .to_string();
        let version = manifest
            .get("version")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let description = manifest
            .get("description")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let permissions = describe_store_permissions(&manifest);
        entries.push(StoreEntry {
            id,
            dir,
            name,
            version,
            description,
            permissions,
            files,
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

fn github_blob_sha1(data: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", data.len()).as_bytes());
    hasher.update(data);
    let digest = hasher.finalize();
    let mut text = String::with_capacity(40);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut text, "{byte:02x}");
    }
    text
}

fn valid_git_blob_sha(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Group `plugins/<dir>/<rel>` blob paths from the git tree response. Unsafe
/// paths or unsupported file types fail the whole index so nothing outside a
/// plugin package can be written during install. Each file carries the git
/// blob SHA-1 from the tree so downloaded bytes are verified before install.
fn parse_store_tree(value: &serde_json::Value) -> Result<BTreeMap<String, Vec<StoreFile>>, String> {
    if value.get("truncated").and_then(|item| item.as_bool()) == Some(true) {
        return Err("插件仓库目录过大，索引被截断".into());
    }
    let items = value
        .get("tree")
        .and_then(|item| item.as_array())
        .ok_or_else(|| "插件商店索引缺少目录列表".to_string())?;
    let mut grouped: BTreeMap<String, Vec<StoreFile>> = BTreeMap::new();
    for item in items {
        if item.get("type").and_then(|kind| kind.as_str()) != Some("blob") {
            continue;
        }
        let Some(path) = item.get("path").and_then(|path| path.as_str()) else {
            continue;
        };
        let Some(rest) = path.strip_prefix("plugins/") else {
            continue;
        };
        let Some((dir, rel)) = rest.split_once('/') else {
            continue;
        };
        if !valid_store_dir(dir) || !valid_store_file(rel) {
            return Err(format!("插件仓库包含不支持的路径：{path}"));
        }
        let sha = item
            .get("sha")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if !valid_git_blob_sha(sha) {
            return Err(format!("插件仓库索引缺少合法校验和：{path}"));
        }
        grouped.entry(dir.to_string()).or_default().push(StoreFile {
            path: rel.to_string(),
            sha: sha.to_ascii_lowercase(),
        });
    }
    let mut plugins = BTreeMap::new();
    for (dir, mut files) in grouped {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path);
        if !files.iter().any(|file| file.path == "manifest.json") {
            continue;
        }
        if files.len() > STORE_MAX_FILES {
            return Err(format!("插件 {dir} 包含超过 {STORE_MAX_FILES} 个文件"));
        }
        plugins.insert(dir, files);
    }
    Ok(plugins)
}

fn valid_plugin_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let len = id.chars().count();
    (3..=80).contains(&len)
        && first.is_ascii_lowercase()
        && chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
}

fn valid_store_dir(dir: &str) -> bool {
    !dir.is_empty()
        && dir.len() <= 80
        && dir != "."
        && dir != ".."
        && dir
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn valid_store_file(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 200 || rel.starts_with('/') || rel.ends_with('/') {
        return false;
    }
    let mut parts = rel.split('/');
    let last = parts.next_back();
    // Re-iterate every component to reject traversal and odd characters.
    for part in rel.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || !part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        {
            return false;
        }
    }
    let Some(last) = last else {
        return false;
    };
    if last == "LICENSE" {
        return true;
    }
    match last.rsplit_once('.') {
        Some((_, extension)) => STORE_ALLOWED_EXTENSIONS
            .iter()
            .any(|allowed| extension.eq_ignore_ascii_case(allowed)),
        None => false,
    }
}

fn describe_store_permissions(manifest: &serde_json::Value) -> String {
    let permissions = manifest.get("permissions");
    let mut parts = Vec::new();
    let network = permissions
        .and_then(|value| value.get("network"))
        .and_then(|value| value.as_array())
        .map(Vec::len)
        .unwrap_or(0);
    if network > 0 {
        parts.push(format!("网络 {network} 项"));
    }
    if permissions
        .and_then(|value| value.get("storage"))
        .and_then(|value| value.as_bool())
        == Some(true)
    {
        parts.push("存储".into());
    }
    if parts.is_empty() {
        "未声明额外权限".into()
    } else {
        parts.join(" · ")
    }
}

/// Download every file of a store entry into a version-staging directory,
/// validate it with the same package loader used for local plugins, then move
/// it into `<plugins>/<id>/versions/<version>/` and switch the `current`
/// pointer atomically. The previously active version stays on disk for
/// rollback; a failure never overwrites the running copy.
fn install_store_entry(entry: &StoreEntry) -> Result<(String, String), String> {
    if entry.files.is_empty() || entry.files.len() > STORE_MAX_FILES {
        return Err("插件文件数量超出限制".into());
    }
    if !valid_plugin_id(&entry.id) || !valid_store_dir(&entry.dir) {
        return Err("插件商店条目不合法".into());
    }
    let target_root = plugins_dir();
    let container = target_root.join(&entry.id);
    let versions_root = container.join(plugin_versions::VERSIONS_DIR);
    fs::create_dir_all(&versions_root).map_err(|error| format!("无法创建插件版本目录：{error}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let staging = versions_root.join(format!(".staging-{}-{nonce}", std::process::id()));
    let result = (|| -> Result<(String, String), String> {
        fs::create_dir_all(&staging).map_err(|error| format!("无法创建临时目录：{error}"))?;
        let allow: Vec<String> = STORE_HOST_ALLOW
            .iter()
            .map(|host| host.to_string())
            .collect();
        let mut total_bytes = 0usize;
        for file in &entry.files {
            if !valid_store_file(&file.path) {
                return Err(format!("插件包含不支持的路径：{}", file.path));
            }
            let url = format!("{STORE_RAW_BASE}plugins/{}/{}", entry.dir, file.path);
            let (status, body) = lilt_lua::app_https_get(
                &url,
                &allow,
                store_request_headers(),
                STORE_MAX_FILE_BYTES,
            )
            .map_err(|error| format!("下载 {} 失败：{}", file.path, network_error_text(&error)))?;
            if status != 200 {
                return Err(format!("下载 {} 失败：GitHub 返回状态 {status}", file.path));
            }
            if github_blob_sha1(&body) != file.sha {
                return Err(format!(
                    "下载 {} 校验失败：文件内容与仓库索引不一致",
                    file.path
                ));
            }
            total_bytes = total_bytes.saturating_add(body.len());
            if total_bytes > STORE_MAX_TOTAL_BYTES {
                return Err("插件包超过 8 MiB 上限".into());
            }
            let destination = staging.join(&file.path);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("无法创建插件子目录：{error}"))?;
            }
            fs::write(&destination, &body)
                .map_err(|error| format!("无法写入插件文件 {}：{error}", file.path))?;
        }
        let source =
            PluginSource::load_dir(&staging).map_err(|error| format!("插件包校验失败：{error}"))?;
        if source.manifest.id != entry.id {
            return Err("插件清单的 ID 与商店索引不一致".into());
        }
        plugin_versions::publish_staged_version(&container, &source.manifest.version, &staging)
            .map_err(|error| format!("无法发布插件版本：{error}"))?;
        Ok((
            source.manifest.name.clone(),
            source.manifest.version.clone(),
        ))
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

/// Direct child folders of `root` that belong to plugin `id` (by manifest id
/// or, as a fallback for invalid manifests, by folder name).
fn plugin_folders_for(root: &Path, id: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let folder_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if folder_name.starts_with('.') {
            continue;
        }
        let manifest_root =
            plugin_versions::active_plugin_dir(&path).unwrap_or_else(|| path.clone());
        let manifest_id = fs::read_to_string(manifest_root.join("manifest.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| {
                value
                    .get("id")
                    .and_then(|item| item.as_str())
                    .map(str::to_string)
            });
        if manifest_id.as_deref() == Some(id) || folder_name == id {
            out.push(path);
        }
    }
    out.sort();
    out
}

fn safe_plugin_data_component(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[derive(Clone)]
struct InstalledPluginRecord {
    id: String,
    name: String,
    version: String,
}

/// Installed plugins read from their active version directory (`current`
/// pointer when present, otherwise the legacy flat layout).
fn installed_plugin_records() -> Vec<InstalledPluginRecord> {
    let mut records: Vec<InstalledPluginRecord> = Vec::new();
    let mut seen = HashSet::new();
    let Ok(entries) = fs::read_dir(plugins_dir()) else {
        return records;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'))
        {
            continue;
        }
        let Some(active) = plugin_versions::active_plugin_dir(&path) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(active.join("manifest.json")) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(id) = value.get("id").and_then(|item| item.as_str()) else {
            continue;
        };
        if !seen.insert(id.to_string()) {
            continue;
        }
        let name = value
            .get("name")
            .and_then(|item| item.as_str())
            .unwrap_or(id)
            .to_string();
        let version = value
            .get("version")
            .and_then(|item| item.as_str())
            .unwrap_or("")
            .to_string();
        records.push(InstalledPluginRecord {
            id: id.to_string(),
            name,
            version,
        });
    }
    records.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    records
}

fn installed_plugins_on_disk() -> HashMap<String, String> {
    installed_plugin_records()
        .into_iter()
        .map(|record| (record.id, record.version))
        .collect()
}

fn persist_path() -> PathBuf {
    data_dir().join("state.json")
}

fn recommendation_path() -> PathBuf {
    data_dir().join("recommendation.json")
}

fn load_persist() -> Persist {
    load_persist_from(&persist_path())
}

fn load_persist_from(path: &Path) -> Persist {
    let Ok(bytes) = fs::read(path) else {
        return Persist::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(persist) => persist,
        Err(_) => {
            backup_corrupt_persist(path);
            Persist::default()
        }
    }
}

/// Move an unreadable state file aside so the next save cannot overwrite the
/// only remaining copy of the user's playlists and favorites.
fn backup_corrupt_persist(path: &Path) -> Option<PathBuf> {
    let stamp = now_secs();
    let mut backup = path.with_file_name(format!("state.json.corrupt-{stamp}"));
    let mut attempt = 1u32;
    while backup.exists() {
        backup = path.with_file_name(format!("state.json.corrupt-{stamp}-{attempt}"));
        attempt += 1;
    }
    if fs::rename(path, &backup).is_ok() {
        return Some(backup);
    }
    if fs::copy(path, &backup).is_ok() {
        return Some(backup);
    }
    None
}

fn save_persist_to(path: &Path, persist: &Persist) {
    let Some(parent) = path.parent() else {
        return;
    };
    let _ = fs::create_dir_all(parent);
    let Ok(text) = serde_json::to_string(persist) else {
        return;
    };
    let temp = path.with_extension("json.tmp");
    let write_result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        std::io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        stream_cache::atomic_replace(&temp, path)
    })();
    if write_result.is_err() {
        // Keep the previous state.json intact if the replacement fails; the
        // staged temp file is discarded rather than deleting the original.
        let _ = fs::remove_file(&temp);
    }
}

fn cache_limit_mb(limit: &CacheLimit) -> u64 {
    match limit {
        CacheLimit::Mb256 => 256,
        CacheLimit::Mb512 => 512,
        CacheLimit::Gb1 => 1024,
        CacheLimit::Gb2 => 2048,
        CacheLimit::Gb4 => 4096,
    }
}

fn cache_limit_from_mb(mb: u64) -> CacheLimit {
    match mb {
        0..=256 => CacheLimit::Mb256,
        257..=512 => CacheLimit::Mb512,
        513..=1024 => CacheLimit::Gb1,
        1025..=2048 => CacheLimit::Gb2,
        _ => CacheLimit::Gb4,
    }
}

fn default_cache_limit() -> CacheLimit {
    if cfg!(target_os = "android") {
        CacheLimit::Mb256
    } else {
        CacheLimit::Mb512
    }
}

fn thumb_cache_limit_mb(limit: &ThumbCacheLimit) -> u64 {
    match limit {
        ThumbCacheLimit::Mb32 => 32,
        ThumbCacheLimit::Mb64 => 64,
        ThumbCacheLimit::Mb128 => 128,
        ThumbCacheLimit::Mb256 => 256,
    }
}

fn thumb_cache_limit_from_mb(mb: u64) -> ThumbCacheLimit {
    match mb {
        0..=32 => ThumbCacheLimit::Mb32,
        33..=64 => ThumbCacheLimit::Mb64,
        65..=128 => ThumbCacheLimit::Mb128,
        _ => ThumbCacheLimit::Mb256,
    }
}

fn default_thumb_cache_limit() -> ThumbCacheLimit {
    ThumbCacheLimit::Mb64
}

fn appearance_from_key(key: &str) -> Appearance {
    match key {
        "light" => Appearance::Light,
        "dark" => Appearance::Dark,
        _ => Appearance::System,
    }
}

fn appearance_key(appearance: &Appearance) -> &'static str {
    match appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
        Appearance::System => "system",
    }
}

fn online_quality_from_key(key: &str) -> OnlineQuality {
    match key {
        "standard" => OnlineQuality::Standard,
        "higher" => OnlineQuality::Higher,
        "lossless" => OnlineQuality::Lossless,
        "hires" => OnlineQuality::Hires,
        _ => OnlineQuality::Exhigh,
    }
}

fn online_quality_key(quality: &OnlineQuality) -> &'static str {
    match quality {
        OnlineQuality::Standard => "standard",
        OnlineQuality::Higher => "higher",
        OnlineQuality::Exhigh => "exhigh",
        OnlineQuality::Lossless => "lossless",
        OnlineQuality::Hires => "hires",
    }
}

fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    const GIB: u64 = 1024 * MIB;
    if bytes >= GIB {
        format!("{:.1} GB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.0} MB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.0} KB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

fn online_quality_label(key: &str) -> &'static str {
    match key {
        "standard" => "标准 128 kbps",
        "higher" => "较高 192 kbps",
        "exhigh" => "极高 320 kbps",
        "lossless" => "无损 FLAC",
        "hires" => "Hi-Res",
        _ => "标准",
    }
}

fn plugins_dir() -> PathBuf {
    data_dir().join("plugins")
}

fn lua_setting_path() -> PathBuf {
    data_dir().join("lua.enabled")
}

fn read_lua_setting() -> bool {
    fs::read_to_string(lua_setting_path())
        .map(|text| matches!(text.trim(), "1" | "true"))
        .unwrap_or(false)
}

fn default_music_folder() -> String {
    if let Ok(dir) = std::env::var("LILT_LIBRARY_DIR")
        && !dir.trim().is_empty()
    {
        return dir;
    }
    #[cfg(target_os = "android")]
    {
        // Android picks the library through the system document tree picker
        // (SAF); there is no implicit folder without an explicit grant.
        return String::new();
    }
    #[cfg(not(target_os = "android"))]
    {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        #[cfg(unix)]
        let (xdg_music, user_dirs) = {
            let xdg_music = std::env::var_os("XDG_MUSIC_DIR")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
            let config_dir = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .or_else(|| home.as_ref().map(|dir| dir.join(".config")));
            let user_dirs =
                config_dir.and_then(|dir| std::fs::read_to_string(dir.join("user-dirs.dirs")).ok());
            (xdg_music, user_dirs)
        };
        #[cfg(not(unix))]
        let (xdg_music, user_dirs): (Option<PathBuf>, Option<String>) = (None, None);
        resolve_music_folder(
            home.as_deref(),
            xdg_music.as_deref(),
            user_dirs.as_deref(),
            |dir| dir.is_dir(),
        )
    }
}

/// Linux desktops localize the default music folder through XDG user dirs, and
/// Flatpak only exposes `xdg-music`, so follow `XDG_MUSIC_DIR` before the
/// `user-dirs.dirs` entry and `$HOME/Music`, preferring an existing directory.
#[cfg(not(target_os = "android"))]
fn resolve_music_folder(
    home: Option<&Path>,
    xdg_music: Option<&Path>,
    user_dirs: Option<&str>,
    exists: impl Fn(&Path) -> bool,
) -> String {
    let mut raw: Vec<PathBuf> = Vec::new();
    if let Some(dir) = xdg_music {
        raw.push(expand_home_prefix(&dir.to_string_lossy(), home));
    }
    if let Some(dir) = user_dirs.and_then(|text| parse_xdg_music_dir(text, home)) {
        raw.push(dir);
    }
    if let Some(home) = home {
        raw.push(home.join("Music"));
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for candidate in raw {
        if candidate.as_os_str().is_empty()
            || Some(candidate.as_path()) == home
            || candidates.contains(&candidate)
        {
            continue;
        }
        candidates.push(candidate);
    }
    candidates
        .iter()
        .find(|dir| exists(dir))
        .or_else(|| candidates.first())
        .map(|dir| dir.display().to_string())
        .unwrap_or_else(|| "Music".into())
}

#[cfg(not(target_os = "android"))]
fn parse_xdg_music_dir(contents: &str, home: Option<&Path>) -> Option<PathBuf> {
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some(value) = line.strip_prefix("XDG_MUSIC_DIR=") else {
            continue;
        };
        let mut value = value.trim();
        if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
            value = &value[1..value.len() - 1];
        }
        let value = value.replace("\\\"", "\"").replace("\\\\", "\\");
        let path = expand_home_prefix(&value, home);
        if path.as_os_str().is_empty() || Some(path.as_path()) == home {
            continue;
        }
        return Some(path);
    }
    None
}

#[cfg(not(target_os = "android"))]
fn expand_home_prefix(value: &str, home: Option<&Path>) -> PathBuf {
    let trimmed = value.trim();
    let rest = trimmed
        .strip_prefix("${HOME}")
        .or_else(|| trimmed.strip_prefix("$HOME"));
    if let Some(rest) = rest {
        let Some(home) = home else {
            return PathBuf::new();
        };
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        return if rest.is_empty() {
            home.to_path_buf()
        } else {
            home.join(rest)
        };
    }
    PathBuf::from(trimmed)
}

impl Drop for Backend {
    fn drop(&mut self) {
        for token in [
            self.online_play_cancel.take(),
            self.online_search_cancel.take(),
            self.artist_online_cancel.take(),
            self.online_album_cancel.take(),
            self.local_media_cancel.take(),
        ]
        .into_iter()
        .flatten()
        {
            token.cancel();
        }
    }
}

impl Default for Backend {
    fn default() -> Self {
        let (_audio_tx, audio_events) = mpsc::channel();
        let (scan_tx, scan_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let (store_tx, store_rx) = mpsc::channel();
        let (lyric_tx, lyric_rx) = mpsc::channel();
        let (online_task_tx, online_task_rx) = mpsc::channel();
        let (_thumb_tx, thumb_rx) = mpsc::channel();
        let default_folder = default_music_folder();
        Self {
            state: Snapshot {
                tracks: Vec::new(),
                albums: Vec::new(),
                artists: Vec::new(),
                recent: Vec::new(),
                recommend_recent: Vec::new(),
                recommend_rediscover: Vec::new(),
                recommend_favorite: Vec::new(),
                recommend_explore: Vec::new(),
                playlists: Vec::new(),
                remote_playlist_sources: Vec::new(),
                has_remote_playlist_sources: false,
                remote_playlists_syncing: false,
                remote_playlists_status: String::new(),
                queue_rows: Vec::new(),
                sources: Vec::new(),
                lyrics: Vec::new(),
                lyric_preview: Vec::new(),
                plugins: Vec::new(),
                plugin_store: Vec::new(),
                status: "尚未扫描音乐文件夹".into(),
                feedback: String::new(),
                folder_label: folder_label(&default_folder),
                folder: default_folder,
                query: String::new(),
                scanning: false,
                page: Page::Home,
                can_go_back: false,
                library_tab: LibraryTab::Tracks,
                search_tab: SearchTab::All,
                sort_key: SortKey::Title,
                settings_section: SettingsSection::Overview,
                has_tracks: false,
                has_albums: false,
                has_artists: false,
                has_recent: false,
                has_recommendations: false,
                has_rec_recent: false,
                has_rec_rediscover: false,
                has_rec_favorite: false,
                has_rec_explore: false,
                recommend_date: String::new(),
                has_playlists: false,
                has_queue: false,
                has_current: false,
                has_cover: false,
                has_cover_full: false,
                has_hero_cover: false,
                has_lyrics: false,
                has_lyrics_translation: false,
                has_lyrics_romanization: false,
                has_plugins: false,
                has_plugin_store: false,
                current_favorite: false,
                hero_album: String::new(),
                hero_title: "Sulafat".into(),
                hero_artist: "天琴 · 音乐播放器".into(),
                hero_note: "扫描音乐文件夹后，你的专辑会出现在这里。".into(),
                detail_id: String::new(),
                detail_title: String::new(),
                detail_artist: String::new(),
                detail_artist_parts: Vec::new(),
                detail_count: String::new(),
                detail_meta: String::new(),
                detail_cover: MediaSource::new(""),
                detail_has_cover: false,
                artist_name: String::new(),
                artist_meta: String::new(),
                artist_cover: MediaSource::new(""),
                has_artist_cover: false,
                artist_online_status: String::new(),
                has_artist_online_tracks: false,
                artist_online_tracks: Vec::new(),
                has_artist_online_albums: false,
                artist_online_albums: Vec::new(),
                detail_is_online: false,
                detail_online_status: String::new(),
                has_detail_online_tracks: false,
                detail_online_tracks: Vec::new(),
                playlist_id: String::new(),
                playlist_name: String::new(),
                playlist_description: String::new(),
                playlist_count: String::new(),
                playlist_remote: false,
                playlist_source_name: String::new(),
                playlist_online_status: String::new(),
                playlist_online_loading: false,
                has_remote_playlist_tracks: false,
                remote_playlist_tracks: Vec::new(),
                cover: MediaSource::new(""),
                cover_full: MediaSource::new(""),
                hero_cover: MediaSource::new(""),
                current_id: String::new(),
                current_title: String::new(),
                current_artist: String::new(),
                current_artist_parts: Vec::new(),
                current_album: String::new(),
                current_meta: String::new(),
                current_source: String::new(),
                current_quality: String::new(),
                current_online: false,
                download_note: String::new(),
                download_busy: false,
                source_detail_open: false,
                source_detail_title: String::new(),
                source_detail_origin: String::new(),
                source_detail_local: String::new(),
                source_detail_online: String::new(),
                position_label: "0:00".into(),
                duration_label: "0:00".into(),
                seek_preview_label: String::new(),
                seek_preview_active: false,
                seek_position: 0.0,
                seek_played_width: 0,
                seek_buffered_width: 0,
                seek_thumb_x: 0,
                seek_thumb_y: 6,
                seek_thumb_width: 22,
                seek_thumb_height: 48,
                mode_label: "列表循环".into(),
                play_mode: PlaybackMode::RepeatAll,
                appearance: Appearance::System,
                borderless_window: false,
                borderless_window_supported: cfg!(target_os = "windows"),
                window_maximized: false,
                exit_minimize: false,
                exit_choice_pending: false,
                tray_supported: !cfg!(target_os = "android"),
                online_quality: OnlineQuality::Exhigh,
                cache_limit: CacheLimit::Mb512,
                thumb_cache_limit: ThumbCacheLimit::Mb64,
                cache_usage: String::new(),
                download_folder_label: String::new(),
                allow_fake_ip: false,
                library_count: "曲库为空".into(),
                page_label: "第 1 / 1 页".into(),
                queue_count: "0 首".into(),
                queue_page_label: "第 1 / 1 页".into(),
                queue_has_prev: false,
                queue_has_next: false,
                lyric_source: String::new(),
                lyric_note: "本地文件中没有找到逐行歌词。".into(),
                lyrics_lookup_busy: false,
                lyrics_instrumental: false,
                current_lyric_id: String::new(),
                lyric_scroll_tick: 0,
                lyrics_show_translation: true,
                lyrics_show_romanization: false,
                playlist_add_tick: 0,
                palette: make_palette(BRAND_ACCENT),
                progress: 0,
                volume: 80,
                playing: false,
                has_prev: false,
                has_next: false,
                lua_enabled: false,
                plugin_count: "0 个插件已安装".into(),
                lua_status: "Lua 插件已关闭；打开开关后列出本地插件。".into(),
                lua_console_output: String::new(),
                lua_console_tab: ConsoleTab::Output,
                lua_console_logs: String::new(),
                lua_console_note: String::new(),
                plugin_consent_pending: false,
                plugin_consent_id: String::new(),
                plugin_consent_name: String::new(),
                plugin_consent_meta: String::new(),
                plugin_consent_hosts: String::new(),
                plugin_consent_storage: false,
                plugin_consent_allow: true,
                plugin_dir: plugins_dir().display().to_string(),
                plugin_store_status: "尚未加载插件商店。点“刷新”获取可用插件。".into(),
                plugin_store_busy: false,
                plugin_note: String::new(),
                plugin_update_auto_check: true,
                plugin_update_auto_update: false,
                plugin_update_busy: false,
                plugin_update_status: "尚未检查更新。".into(),
                plugin_update_available: 0,
                has_plugin_updates: false,
                plugin_updates: Vec::new(),
                plugin_update_repo_url: update::PLUGIN_REPO_URL.into(),
                online_tracks: Vec::new(),
                has_online_tracks: false,
                account_gateways: Vec::new(),
                show_account_gateway_picker: false,
                online_search_status: "尚未搜索在线来源。".into(),
                online_play_status: String::new(),
                online_provider: String::new(),
                online_qr_supported: false,
                online_cookie_supported: false,
                online_logged_in: false,
                online_account: String::new(),
                qr_state: "idle".into(),
                qr_status: "尚未生成登录二维码".into(),
                qr_has_image: false,
                qr_image: MediaSource::new(""),
                data_dir: String::new(),
                platform_label: platform_label(),
                storage_android: cfg!(target_os = "android"),
                has_duplicates: false,
                duplicates_removable: cfg!(not(target_os = "android")),
                duplicate_rows: Vec::new(),
                duplicate_summary: "尚未扫描曲库。".into(),
                duplicate_note: String::new(),
                update_note: String::new(),
                app_update_auto_check: true,
                app_update_auto_download: false,
                app_update_busy: false,
                app_update_downloading: false,
                app_update_status: "尚未检查更新。".into(),
                app_update_latest: String::new(),
                app_update_available: false,
                app_update_notes: String::new(),
                app_update_repo_url: update::APP_REPO_URL.into(),
                app_update_release_url: update::APP_RELEASES_URL.into(),
                app_update_source_label: update::update_source_label(
                    update::current_distribution_channel(),
                )
                .into(),
                app_update_install_supported: update::app_install_supported(),
                app_update_downloaded: false,
                app_update_downloaded_version: String::new(),
                log_export_note: String::new(),
                backend_revision: 0,
            },
            library: Vec::new(),
            opened_tracks: Vec::new(),
            filtered: Vec::new(),
            by_id: HashMap::new(),
            queue: Queue::default(),
            queue_page: 0,
            page: 0,
            thumb_queue: None,
            thumb_rx,
            thumb_scheduled: false,
            page_history: Vec::new(),
            query: String::new(),
            audio: None,
            audio_events,
            scan_tx,
            scan_rx,
            duplicate_groups: Vec::new(),
            update_tx,
            update_rx,
            update_pending: false,
            app_update_status_before_check: String::new(),
            store_tx,
            store_rx,
            store_entries: Vec::new(),
            store_pending: false,
            store_refresh_reason: StoreRefreshReason::Store,
            store_refresh_manual: true,
            plugin_update_status_before_check: String::new(),
            lyric_tx,
            lyric_rx,
            lyric_lookup_generation: 0,
            lyric_cache: HashMap::new(),
            online_task_tx,
            online_task_rx,
            online_search_generation: 0,
            online_search_keyword: String::new(),
            online_search_parts: BTreeMap::new(),
            online_search_cancel: None,
            search_flight: FlightQueue::new(),
            artist_online_generation: 0,
            artist_online_cancel: None,
            artist_flight: FlightQueue::new(),
            artist_online_requested: String::new(),
            artist_online_failed: false,
            artist_online_songs: Vec::new(),
            artist_online_albums: Vec::new(),
            online_album_generation: 0,
            online_album_cancel: None,
            online_album_requested: String::new(),
            online_album_failed: false,
            online_album_info: None,
            online_album_songs: Vec::new(),
            online_play_generation: 0,
            online_session_generation: 0,
            online_track_cache: HashMap::new(),
            stream_gates: HashMap::new(),
            stream_cache: None,
            online_play_cancel: None,
            local_media_cancel: None,
            local_media_flight: FlightQueue::new(),
            cache_leases: HashMap::new(),
            current_audio_path: None,
            last_published: None,
            wake: None,
            base_position_ms: 0,
            current_duration_ms: 0,
            seek_preview_candidate: None,
            volume: 0.8,
            audio_error: None,
            initialized: false,
            current_lyrics: Vec::new(),
            lyric_cursor: -2,
            lyric_follow_paused: false,
            lyric_follow_resume_at: None,
            lua_enabled: false,
            window_mode_synced: Some(false),
            window_sync_scheduled: false,
            exit_prompt_open: false,
            main_window_seen_open: false,
            exit_quit_at: None,
            persist: Persist::default(),
            favorites: HashSet::new(),
            selected_album: String::new(),
            selected_artist: String::new(),
            selected_playlist: String::new(),
            recent_plan: Vec::new(),
            recommendation: RecommendationStore::default(),
            current_play_completed: false,
            plugin_runtimes: Vec::new(),
            plugin_network_info: HashMap::new(),
            plugin_provider_info: HashMap::new(),
            online_songs: Vec::new(),
            online_query: String::new(),
            favorite_items: Vec::new(),
            favorites_sync_pending: false,
            favorites_sync_last: None,
            remote_playlists_sync_pending: false,
            remote_playlists_sync_last: None,
            remote_playlist_generation: 0,
            remote_playlist_loading_id: None,
            remote_playlist_songs: Vec::new(),
            qr_login_generation: 0,
            qr_live_generation: Arc::new(AtomicU64::new(0)),
            qr_auto_refreshes: 0,
            qr_last_auto_refresh: None,
            qr_session_refreshing: false,
            lyric_clock_ms: 0,
            lyric_since_unix: 0.0,
            revision: 0,
        }
    }
}

impl Backend {
    /// Publish a complete snapshot and advance the backend revision only when
    /// observable state actually changed. The adapter uses
    /// [`publish_if_changed`] so unchanged wake-ups allocate nothing.
    pub fn publish_snapshot(&mut self) -> Snapshot {
        match self.publish_if_changed() {
            Some(snapshot) => snapshot,
            None => self.state.clone(),
        }
    }

    /// Return a new snapshot and bump the authoritative revision only when the
    /// observable state differs from the last published snapshot.
    pub fn publish_if_changed(&mut self) -> Option<Snapshot> {
        self.state.can_go_back = self.has_back_target();
        if self.last_published.as_ref() == Some(&self.state) {
            return None;
        }
        self.revision = self.revision.saturating_add(1);
        self.state.backend_revision = self.revision as i64;
        let snapshot = self.state.clone();
        self.last_published = Some(self.state.clone());
        Some(snapshot)
    }

    fn has_back_target(&self) -> bool {
        (self.state.page == Page::Settings
            && self.state.settings_section != SettingsSection::Overview)
            || !self.page_history.is_empty()
            || self.state.page != Page::Home
    }

    /// Move to `page`, remembering the current page so Back can return to it.
    /// Re-selecting the current page does not add a duplicate history entry.
    fn navigate(&mut self, page: Page) {
        let current = self.state.page.clone();
        if current != page {
            self.page_history.push(current);
            if self.page_history.len() > 32 {
                self.page_history.remove(0);
            }
        }
        if page != Page::NowPlaying {
            self.reset_lyric_follow();
        }
        self.state.page = page;
    }

    /// Pop one history entry without pushing the page being left.
    fn navigate_back(&mut self, page: Page) {
        while self.page_history.last() == Some(&page) {
            self.page_history.pop();
        }
        if page != Page::NowPlaying {
            self.reset_lyric_follow();
        }
        self.state.page = page;
    }

    /// The page Back returns to, or None when already at the root with no
    /// history. A settings sub-page returns to the settings overview first,
    /// keeping the page history for the next Back.
    fn pop_back_target(&mut self) -> Option<Page> {
        if self.state.page == Page::Settings
            && self.state.settings_section != SettingsSection::Overview
        {
            self.state.settings_section = SettingsSection::Overview;
            return Some(self.state.page.clone());
        }
        if let Some(previous) = self.page_history.pop() {
            return Some(previous);
        }
        match self.state.page.clone() {
            Page::Home => None,
            Page::Album | Page::Artist => Some(Page::Library),
            Page::PlaylistDetail => Some(Page::Playlists),
            Page::NowPlaying | Page::Search | Page::Library | Page::Playlists | Page::Settings => {
                Some(Page::Home)
            }
        }
    }

    /// The revision of the latest published snapshot.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Play local files handed to the app by the system (Windows "Open with"
    /// or `[[app.opens]]`). Files outside the scanned library folder stay in
    /// the library for the session and are restored after a rescan.
    pub fn open_files(&mut self, paths: Vec<String>) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mut tracks = Vec::new();
        for raw in paths {
            let path = PathBuf::from(raw.trim());
            let Some(ext) = path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.to_ascii_lowercase())
            else {
                continue;
            };
            if !AUDIO_EXTENSIONS.contains(&ext.as_str()) || !path.is_file() {
                continue;
            }
            let indexed = index_scanned(scan_one(&path, &ext));
            let existing = self
                .library
                .iter()
                .position(|item| same_track_path(&item.track.id, &indexed.track.id));
            let track = if let Some(index) = existing {
                self.library[index].track.clone()
            } else {
                let track = indexed.track.clone();
                let id = track.id.clone();
                self.by_id.insert(id.clone(), self.library.len());
                self.library.push(indexed.clone());
                self.persist
                    .added_at
                    .entry(id)
                    .or_insert_with(|| now_secs().saturating_mul(1000));
                self.opened_tracks.push(indexed);
                track
            };
            if tracks.iter().any(|queued: &Track| queued.id == track.id) {
                continue;
            }
            tracks.push(track);
        }
        if tracks.is_empty() {
            let message = "无法打开：不是受支持的本地音频文件。".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("unsupported_file", message));
        }
        self.queue
            .replace_with_origin(tracks, QueueOrigin::UserAdded, 0);
        self.save_queue_state(true);
        self.navigate(Page::NowPlaying);
        self.rebuild_view();
        let result = self.load_current();
        if let Err(error) = &result {
            self.state.feedback = error.message.clone();
        }
        result
    }

    /// Commands and `wake` run with a host waker installed. Start the worker
    /// threads lazily here: `Default` has no waker and anything started there
    /// could finish without ever waking the engine.
    fn ensure_initialized(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        #[cfg(all(target_os = "windows", not(test)))]
        native_shell::register_audio_thumbnail_handler();
        if let Some(native) = bern::wake::waker() {
            let wake_waker = native.clone();
            self.wake = Some(Arc::new(move || {
                let _ = wake_waker.wake();
            }));
            start_window_watcher(native);
        }
        self.persist = load_persist();
        self.recommendation = RecommendationStore::load(&recommendation_path());
        let cache = cache_root();
        migrate_legacy_cache_dirs(&data_dir(), &cache);
        self.stream_cache = Some(StreamCache::new(&cache));
        self.favorites = self.persist.favorites.iter().cloned().collect();
        self.restore_queue_from_persist();
        if let Some(folder) = self.persist.library_folder.clone() {
            let legacy_android_path = cfg!(target_os = "android")
                && !is_saf_url(&folder)
                && folder.starts_with("/storage/");
            if legacy_android_path {
                // Earlier builds saved a hard-coded shared path that needed
                // all-files access; Android now requires a SAF folder grant.
                self.persist.library_folder = None;
                self.state.folder.clear();
            } else if !folder.trim().is_empty() {
                self.state.folder = folder;
            }
        }
        self.state.data_dir = data_dir().display().to_string();
        self.state.platform_label = platform_label();
        self.state.storage_android = cfg!(target_os = "android");
        self.state.folder_label = folder_label(&self.state.folder);
        self.state.plugin_dir = plugins_dir().display().to_string();
        if let Some(percent) = self.persist.volume {
            let percent = percent.clamp(0, 100);
            self.volume = percent as f32 / 100.0;
            self.state.volume = percent;
        }
        if let Some(key) = self.persist.appearance.as_deref() {
            self.state.appearance = appearance_from_key(key);
        }
        self.state.borderless_window =
            self.persist.borderless_window && self.state.borderless_window_supported;
        if self.state.tray_supported {
            match self.persist.exit_minimize {
                Some(enabled) => {
                    self.state.exit_minimize = enabled;
                    self.state.exit_choice_pending = false;
                }
                None => {
                    self.state.exit_minimize = false;
                    self.state.exit_choice_pending = true;
                }
            }
        } else {
            self.state.exit_minimize = false;
            self.state.exit_choice_pending = false;
        }
        if let Some(key) = self.persist.online_quality.as_deref() {
            self.state.online_quality = online_quality_from_key(key);
        }
        let cache_limit = self
            .persist
            .cache_limit_mb
            .map(cache_limit_from_mb)
            .unwrap_or_else(default_cache_limit);
        if let Some(cache) = &self.stream_cache {
            cache.set_limit_bytes(cache_limit_mb(&cache_limit) * 1024 * 1024);
        }
        self.state.cache_limit = cache_limit;
        let thumb_limit = self
            .persist
            .thumb_cache_limit_mb
            .map(thumb_cache_limit_from_mb)
            .unwrap_or_else(default_thumb_cache_limit);
        thumb_cache::set_limit_bytes(thumb_cache_limit_mb(&thumb_limit) * 1024 * 1024);
        self.state.thumb_cache_limit = thumb_limit;
        self.state.download_folder_label = self
            .persist
            .download_folder
            .as_deref()
            .map(folder_label)
            .unwrap_or_default();
        #[cfg(target_os = "android")]
        {
            let mut trees = Vec::new();
            if is_saf_url(&self.state.folder) {
                trees.push(self.state.folder.clone());
            }
            if let Some(folder) = self
                .persist
                .download_folder
                .as_deref()
                .filter(|folder| is_saf_url(folder))
            {
                trees.push(folder.to_string());
            }
            spawn_saf_layout_setup(trees);
        }
        self.state.allow_fake_ip = self.persist.allow_fake_ip;
        lilt_lua::set_fake_ip_allow_198_18(self.persist.allow_fake_ip);
        self.state.lyrics_show_translation = !self.persist.lyrics_hide_translation;
        self.state.lyrics_show_romanization = self.persist.lyrics_show_romanization;
        self.refresh_cache_state();
        self.start_thumb_workers();
        let (audio_tx, audio_events) = mpsc::channel();
        self.audio_events = audio_events;
        match AudioHandle::start(audio_tx, self.wake.clone()) {
            Ok(handle) => {
                handle.set_volume(self.volume).ok();
                self.audio = Some(handle);
            }
            Err(error) => {
                self.audio_error = Some(format!("音频输出不可用：{error}"));
                self.state.feedback = format!("音频输出不可用：{error}");
            }
        }
        self.lua_enabled = read_lua_setting();
        self.state.lua_enabled = self.lua_enabled;
        if self.lua_enabled {
            self.scan_plugins();
        } else {
            self.state.lua_status = "Lua 插件已关闭；打开开关后列出本地插件。".into();
        }
        if std::env::var("LILT_NO_AUTOSCAN").ok().as_deref() != Some("1") {
            if self.state.folder.trim().is_empty() {
                self.state.feedback =
                    "还没有选择媒体库文件夹：请到 设置 → 存储 点「选择媒体库文件夹」。".into();
            } else if let Err(error) = self.begin_scan(String::new()) {
                self.state.feedback = error.message.clone();
            }
        }
        self.init_update_state();
        self.maybe_start_auto_updates();
        self.rebuild_view();
    }

    fn save_persist(&self) {
        save_persist_to(&persist_path(), &self.persist);
    }

    fn refresh_cache_state(&mut self) {
        let Some(cache) = &self.stream_cache else {
            self.state.cache_usage = "缓存尚未初始化".into();
            return;
        };
        let used = cache.used_bytes();
        let limit = cache.limit_bytes();
        self.state.cache_usage = format!(
            "在线缓存已用 {} · 上限 {}",
            format_bytes(used),
            format_bytes(limit)
        );
    }

    #[cfg(target_os = "android")]
    fn finish_log_export(&mut self, path: PathBuf) {
        let saf_tree = self
            .persist
            .download_folder
            .clone()
            .filter(|folder| is_saf_url(folder))
            .or_else(|| (is_saf_url(&self.state.folder)).then(|| self.state.folder.clone()));
        if let Some(tree_uri) = saf_tree {
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("sulafat-diagnostic.log")
                .to_string();
            let exported = fs::read(&path)
                .map_err(|error| format!("无法读取日志文件：{error}"))
                .and_then(|bytes| {
                    export_saf_file_into_folder(&tree_uri, SAF_LOG_FOLDER_NAME, &file_name, &bytes)
                });
            match exported {
                Ok((_file_uri, label)) => {
                    let _ = fs::remove_file(&path);
                    self.state.log_export_note = format!("已导出错误日志（已脱敏）：{label}");
                    return;
                }
                Err(message) => {
                    self.state.log_export_note = format!(
                        "无法写入 SAF 文件夹（{message}），日志已保存在应用目录：{}",
                        path.display()
                    );
                    return;
                }
            }
        }
        self.state.log_export_note = format!(
            "日志已保存在应用目录：{}；普通文件管理器不可见，请到 设置 → 存储 选择 SAF 下载/缓存导出文件夹后重新导出",
            path.display()
        );
    }

    #[cfg(not(target_os = "android"))]
    fn finish_log_export(&mut self, path: PathBuf) {
        let folder = if self.state.folder.trim().is_empty() {
            self.persist.library_folder.clone().unwrap_or_default()
        } else {
            self.state.folder.clone()
        };
        let root = PathBuf::from(folder.trim());
        if folder.trim().is_empty() || !root.is_dir() {
            self.state.log_export_note = format!(
                "日志已保存在应用目录：{}；请先选择媒体库文件夹后重新导出",
                path.display()
            );
            return;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("sulafat-diagnostic.log")
            .to_string();
        let logs_dir = root.join(SAF_LOG_FOLDER_NAME);
        let exported = fs::create_dir_all(&logs_dir)
            .map_err(|error| format!("无法创建日志目录：{error}"))
            .and_then(|_| {
                let target = numbered_target_path(&logs_dir, &name);
                if fs::rename(&path, &target).is_ok() {
                    return Ok(target);
                }
                fs::copy(&path, &target)
                    .map(|_| {
                        let _ = fs::remove_file(&path);
                        target
                    })
                    .map_err(|error| format!("无法写入日志文件：{error}"))
            });
        match exported {
            Ok(target) => {
                self.state.log_export_note =
                    format!("已导出错误日志（已脱敏）：{}", target.display());
            }
            Err(error) => {
                self.state.log_export_note = format!(
                    "无法写入日志文件夹（{error}），日志已保存在应用目录：{}",
                    path.display()
                );
            }
        }
    }

    fn save_recommendation(&self) {
        self.recommendation.save(&recommendation_path());
    }

    fn record_current_completion(&mut self) {
        if self.current_play_completed {
            return;
        }
        let track_id = self.state.current_id.clone();
        if track_id.is_empty() || !self.by_id.contains_key(&track_id) {
            return;
        }
        self.recommendation.record_completed(&track_id);
        self.current_play_completed = true;
        self.save_recommendation();
    }

    fn maybe_record_listen_completion(&mut self, position_ms: u64) {
        if self.current_play_completed || !self.state.has_current || self.current_duration_ms == 0 {
            return;
        }
        if position_ms.saturating_mul(10) < self.current_duration_ms.saturating_mul(8) {
            return;
        }
        self.record_current_completion();
    }

    fn restore_queue_from_persist(&mut self) {
        let mode = self.persist.play_mode.unwrap_or(PlayMode::RepeatAll);
        self.queue.set_mode(mode);
        self.state.mode_label = mode.label().into();
        self.state.play_mode = match mode {
            PlayMode::Sequence => PlaybackMode::Sequence,
            PlayMode::RepeatAll => PlaybackMode::RepeatAll,
            PlayMode::RepeatOne => PlaybackMode::RepeatOne,
            PlayMode::Shuffle => PlaybackMode::Shuffle,
        };
        if self.persist.queue_tracks.is_empty() {
            return;
        }
        let tracks = self.persist.queue_tracks.clone();
        let origins = self.persist.queue_origins.clone();
        let start = self.persist.queue_current.unwrap_or(tracks.len());
        self.queue.replace_with_origins(tracks, origins, start);
        self.queue_page = self
            .queue
            .current_index()
            .map(|index| index / QUEUE_PAGE_SIZE)
            .unwrap_or(0);
    }

    /// Mirror the queue into persisted state. Local-library tracks and
    /// remote-playlist entries (which re-resolve through their Lua gateway on
    /// demand) are kept; one-off online cache-only entries are dropped so
    /// they never resume across restarts.
    fn sync_queue_snapshot(&mut self, touch: bool) -> bool {
        let current = self.queue.current_index();
        let mut tracks = Vec::new();
        let mut origins = Vec::new();
        let mut current_index = None;
        for (index, (track, origin)) in self
            .queue
            .items()
            .iter()
            .zip(self.queue.origins().iter().copied())
            .enumerate()
        {
            let persistable = self.by_id.contains_key(&track.id)
                || matches!(&track.origin, TrackOrigin::Remote { .. });
            if !persistable {
                continue;
            }
            if Some(index) == current {
                current_index = Some(tracks.len());
            }
            tracks.push(track.clone());
            origins.push(origin);
        }
        let queue_changed = self.persist.queue_tracks != tracks
            || self.persist.queue_origins != origins
            || self.persist.queue_current != current_index;
        let touched = if tracks.is_empty() {
            0
        } else if touch || queue_changed {
            now_secs()
        } else {
            self.persist.queue_touched_at
        };
        let mode = Some(self.queue.mode());
        let changed = queue_changed
            || self.persist.play_mode != mode
            || self.persist.queue_touched_at != touched;
        if changed {
            self.persist.queue_tracks = tracks;
            self.persist.queue_origins = origins;
            self.persist.queue_current = current_index;
            self.persist.play_mode = mode;
            self.persist.queue_touched_at = touched;
        }
        changed
    }

    fn save_queue_state(&mut self, touch: bool) {
        if self.sync_queue_snapshot(touch) {
            self.save_persist();
        }
    }

    fn build_queue_signals(
        &self,
        entries: &[(String, Vec<usize>, AlbumCard)],
        now_unix: u64,
    ) -> QueueSignals {
        let mut signals = QueueSignals::default();
        if self.queue.is_empty() {
            return signals;
        }
        let mut info: HashMap<&str, (&str, &str)> = HashMap::new();
        for (_, indices, card) in entries {
            for &index in indices {
                info.insert(
                    self.library[index].track.id.as_str(),
                    (card.id.as_str(), card.artist.as_str()),
                );
            }
        }
        if let Some(current) = self.queue.current()
            && let Some((album_id, _)) = info.get(current.id.as_str())
        {
            signals.current_album = Some((*album_id).to_string());
        }
        signals.age_secs = now_unix.saturating_sub(self.persist.queue_touched_at);
        signals.shuffle = self.queue.mode() == PlayMode::Shuffle;
        let mut album_best: HashMap<&str, f64> = HashMap::new();
        let mut album_counts: HashMap<&str, usize> = HashMap::new();
        let mut artist_best: HashMap<String, f64> = HashMap::new();
        for (track, origin) in self
            .queue
            .items()
            .iter()
            .zip(self.queue.origins().iter().copied())
        {
            let Some(&(album_id, artist)) = info.get(track.id.as_str()) else {
                continue;
            };
            signals.queued_albums.insert(album_id.to_string());
            *album_counts.entry(album_id).or_insert(0) += 1;
            let base = queue_origin_base_score(origin);
            album_best
                .entry(album_id)
                .and_modify(|value| *value = value.max(base))
                .or_insert(base);
            let artist_score = queue_origin_artist_score(origin);
            artist_best
                .entry(artist_key(artist))
                .and_modify(|value| *value = value.max(artist_score))
                .or_insert(artist_score);
        }
        for (album_id, count) in album_counts {
            if count >= 2 {
                album_best
                    .entry(album_id)
                    .and_modify(|value| *value = value.max(75.0))
                    .or_insert(75.0);
            }
        }
        signals.album_scores = album_best
            .into_iter()
            .map(|(album_id, score)| (album_id.to_string(), score))
            .collect();
        signals.artist_scores = artist_best;
        signals
    }

    fn begin_scan(&mut self, folder: String) -> Result<(), CommandError> {
        if self.state.scanning {
            return Err(CommandError::new("scanning", "扫描正在进行中"));
        }
        let folder = if folder.trim().is_empty() {
            if !self.state.folder.trim().is_empty() {
                self.state.folder.clone()
            } else {
                default_music_folder()
            }
        } else {
            folder.trim().to_string()
        };
        if folder.trim().is_empty() {
            return Err(CommandError::new(
                "library_folder_missing",
                "还没有选择媒体库文件夹：请到 设置 → 存储 点「选择媒体库文件夹」。",
            ));
        }
        let saf = is_saf_url(&folder);
        #[cfg(target_os = "android")]
        if !saf && folder.starts_with("/storage/") {
            return Err(CommandError::new(
                "saf_required",
                "Android 请通过系统文件夹选择器选择媒体库文件夹（无需所有文件访问权限）。",
            ));
        }
        let path = if saf {
            None
        } else {
            let path = PathBuf::from(&folder);
            if !path.is_dir() {
                return Err(CommandError::new(
                    "folder_missing",
                    format!("文件夹不存在：{folder}"),
                ));
            }
            Some(path)
        };
        let label = folder_label(&folder);
        self.persist.library_folder = Some(folder.clone());
        self.save_persist();
        self.state.scanning = true;
        self.state.folder = folder.clone();
        self.state.folder_label = label.clone();
        self.state.feedback = if saf {
            format!("正在扫描媒体库文件夹 {label} …")
        } else {
            format!("正在扫描 {folder} …")
        };
        let tx = self.scan_tx.clone();
        let wake = self.wake.clone();
        let scan_url = folder.clone();
        thread::Builder::new()
            .name("lilt-scan".into())
            .spawn(move || {
                let result = match path {
                    Some(path) => scan_folder(&path),
                    None => {
                        #[cfg(target_os = "android")]
                        let _ = ensure_saf_layout(&scan_url);
                        scan_saf_folder(&scan_url)
                    }
                };
                let _ = tx.send(result);
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|e| CommandError::new("scan_failed", e.to_string()))?;
        Ok(())
    }

    fn apply_scan(&mut self, scanned: Vec<ScannedTrack>) {
        let count = scanned.len();
        self.library = scanned.into_iter().map(index_scanned).collect();
        for extra in &self.opened_tracks {
            if !self
                .library
                .iter()
                .any(|item| same_track_path(&item.track.id, &extra.track.id))
            {
                self.library.push(extra.clone());
            }
        }
        self.by_id = self
            .library
            .iter()
            .enumerate()
            .map(|(i, item)| (item.track.id.clone(), i))
            .collect();
        let base = now_secs() * 1000;
        let mut changed = false;
        for (index, item) in self.library.iter().enumerate() {
            if !self.persist.added_at.contains_key(&item.track.id) {
                self.persist
                    .added_at
                    .insert(item.track.id.clone(), base.saturating_add(index as u64));
                changed = true;
            }
        }
        if changed {
            self.save_persist();
        }
        self.state.duplicate_note.clear();
        self.refresh_duplicates();
        let duplicate_groups = self.duplicate_groups.len();
        self.state.feedback = if duplicate_groups > 0 {
            format!(
                "扫描完成：发现 {count} 首可播放音频；发现 {duplicate_groups} 组内容相同的重复歌曲，可在 设置 → 存储 处理。"
            )
        } else {
            format!("扫描完成：发现 {count} 首可播放音频。")
        };
        self.page = 0;
        self.hydrate_local_online_covers();
        self.rebuild_view();
    }

    fn refresh_duplicates(&mut self) {
        let kept: HashSet<String> = self.persist.kept_duplicate_hashes.iter().cloned().collect();
        self.duplicate_groups = build_duplicate_groups(&self.library, &kept);
        let groups = self.duplicate_groups.clone();
        self.state.duplicate_rows.clear();
        let mut duplicate_files = 0usize;
        let mut reclaimable = 0u64;
        for (group_index, group) in groups.iter().enumerate() {
            let group_label = format!("第 {} 组", group_index + 1);
            for id in &group.members {
                let Some(&index) = self.by_id.get(id) else {
                    continue;
                };
                let item = &self.library[index];
                let keep = *id == group.keeper;
                if !keep {
                    duplicate_files += 1;
                    reclaimable = reclaimable.saturating_add(group.file_size);
                }
                let mut detail = vec![item.track.title.clone()];
                let artist = item.track.display_artist();
                if !artist.is_empty() && artist != "未知艺术家" {
                    detail.push(artist.to_string());
                }
                detail.push(format_bytes(group.file_size));
                detail.push(if keep { "保留" } else { "移入回收站" }.to_string());
                self.state.duplicate_rows.push(DuplicateRow {
                    id: id.clone(),
                    index: group_label.clone(),
                    title: track_file_name(id),
                    detail: detail.join(" · "),
                    keep,
                });
            }
        }
        self.state.has_duplicates = !self.duplicate_groups.is_empty();
        self.state.duplicate_summary = if self.duplicate_groups.is_empty() {
            "未发现内容相同的重复歌曲。".into()
        } else {
            format!(
                "发现 {} 组内容相同的歌曲，{} 个重复文件可移入回收站（约 {}）。",
                self.duplicate_groups.len(),
                duplicate_files,
                format_bytes(reclaimable)
            )
        };
    }

    // -----------------------------------------------------------------------
    // Derived lists
    // -----------------------------------------------------------------------

    fn make_row(&self, index: usize, label_index: usize) -> TrackRow {
        let item = &self.library[index];
        let track = &item.track;
        TrackRow {
            id: track.id.clone(),
            index: format!("{:02}", label_index + 1),
            title: track.title.clone(),
            artist: track.display_artist().into(),
            album: track.display_album().into(),
            duration: format_duration(track.duration_ms),
            favorite: self.favorites.contains(&track.id),
            source: "local".into(),
            source_label: "本地".into(),
            source_detail: "本地曲库".into(),
        }
    }

    fn is_online_favorite(&self, online_id: &str) -> bool {
        self.persist
            .online_favorites
            .iter()
            .any(|record| record.id == online_id)
    }

    fn find_online_record_by_id(&self, id: &str) -> Option<OnlineFavoriteRecord> {
        if let Some(record) = self
            .persist
            .online_favorites
            .iter()
            .find(|record| record.id == id)
        {
            return Some(record.clone());
        }
        if let Some(info) = self.online_track_cache.get(id) {
            return Some(OnlineFavoriteRecord::from_song(&info.song, now_secs()));
        }
        self.online_songs
            .iter()
            .find(|song| song.id == id)
            .map(|song| OnlineFavoriteRecord::from_song(song, now_secs()))
    }

    fn find_online_record_for_local(&self, local_id: &str) -> Option<OnlineFavoriteRecord> {
        if let Some(link) = self.persist.local_online_links.get(local_id)
            && let Some(record) = self
                .persist
                .online_favorites
                .iter()
                .find(|record| record.id == link.id)
        {
            return Some(record.clone());
        }
        let index = self.by_id.get(local_id).copied()?;
        let track = &self.library[index].track;
        self.persist
            .online_favorites
            .iter()
            .find(|record| favorite_matches_local(track, record))
            .cloned()
    }

    fn is_favorite_for_track(&self, track_id: &str) -> bool {
        if self.favorites.contains(track_id) {
            return true;
        }
        if self.by_id.contains_key(track_id) {
            return self
                .find_online_record_for_local(track_id)
                .map(|record| self.is_online_favorite(&record.id))
                .unwrap_or(false);
        }
        self.is_online_favorite(track_id)
    }

    fn build_favorite_items(&self) -> Vec<FavoriteItem> {
        let records = &self.persist.online_favorites;
        let mut used: HashSet<String> = HashSet::new();
        let mut items = Vec::new();
        for (index, item) in self.library.iter().enumerate() {
            let local_id = &item.track.id;
            if !self.favorites.contains(local_id) {
                continue;
            }
            let mut matched: Option<OnlineFavoriteRecord> = None;
            if let Some(link) = self.persist.local_online_links.get(local_id)
                && let Some(record) = records
                    .iter()
                    .find(|record| record.id == link.id && !used.contains(&record.id))
            {
                matched = Some(record.clone());
            }
            if matched.is_none() {
                matched = records
                    .iter()
                    .find(|record| {
                        !used.contains(&record.id) && favorite_matches_local(&item.track, record)
                    })
                    .cloned();
            }
            let local_time = self.favorite_time(local_id);
            if let Some(record) = matched {
                used.insert(record.id.clone());
                items.push(FavoriteItem {
                    id: local_id.clone(),
                    local_index: Some(index),
                    favorite_time: local_time.max(record.favorited_at),
                    online: Some(record),
                });
            } else {
                items.push(FavoriteItem {
                    id: local_id.clone(),
                    local_index: Some(index),
                    online: None,
                    favorite_time: local_time,
                });
            }
        }
        for record in records {
            if used.contains(&record.id) {
                continue;
            }
            items.push(FavoriteItem {
                id: record.id.clone(),
                local_index: None,
                favorite_time: record.favorited_at,
                online: Some(record.clone()),
            });
        }
        items
    }

    fn sort_favorite_items(&self, items: &mut [FavoriteItem], key: SortKey) {
        let info = |item: &FavoriteItem| -> (String, String, String, u64, u64) {
            if let Some(index) = item.local_index {
                let track = &self.library[index].track;
                (
                    track.title.clone(),
                    track.display_artist().to_string(),
                    track.display_album().to_string(),
                    track.duration_ms,
                    self.added_at(&track.id),
                )
            } else if let Some(record) = &item.online {
                (
                    record.title.clone(),
                    record.artist.clone(),
                    record.album.clone(),
                    record.duration_ms,
                    record.favorited_at,
                )
            } else {
                (String::new(), String::new(), String::new(), 0, 0)
            }
        };
        items.sort_by(|a, b| {
            let (ta, aa, ala, _, added_a) = info(a);
            let (tb, ab, alb, _, added_b) = info(b);
            let fa = search_fields(&ta, &aa, &ala);
            let fb = search_fields(&tb, &ab, &alb);
            match key {
                SortKey::Added => added_b
                    .cmp(&added_a)
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort)),
                SortKey::Title => sort_rank(&ta)
                    .cmp(&sort_rank(&tb))
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort))
                    .then_with(|| fa.artist_sort.cmp(&fb.artist_sort)),
                SortKey::Artist => sort_rank(&aa)
                    .cmp(&sort_rank(&ab))
                    .then_with(|| fa.artist_sort.cmp(&fb.artist_sort))
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort)),
                SortKey::FavoriteTime => b
                    .favorite_time
                    .cmp(&a.favorite_time)
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort)),
            }
        });
    }

    fn make_favorite_row(&self, item: &FavoriteItem, label_index: usize) -> TrackRow {
        let (title, artist, album, duration_ms, source, source_label, source_detail) =
            match (item.local_index, &item.online) {
                (Some(index), Some(record)) => {
                    let track = &self.library[index].track;
                    let provider = record.source_name.trim();
                    let provider = if provider.is_empty() {
                        record.provider.as_str()
                    } else {
                        provider
                    };
                    (
                        track.title.clone(),
                        track.display_artist().to_string(),
                        track.display_album().to_string(),
                        track.duration_ms,
                        "both",
                        "双源",
                        format!("本地曲库 + {provider}（在线喜欢）"),
                    )
                }
                (Some(index), None) => {
                    let track = &self.library[index].track;
                    (
                        track.title.clone(),
                        track.display_artist().to_string(),
                        track.display_album().to_string(),
                        track.duration_ms,
                        "local",
                        "本地",
                        "本地曲库".into(),
                    )
                }
                (None, Some(record)) => {
                    let provider = record.source_name.trim();
                    let provider = if provider.is_empty() {
                        record.provider.as_str()
                    } else {
                        provider
                    };
                    (
                        record.title.clone(),
                        record.artist.clone(),
                        record.album.clone(),
                        record.duration_ms,
                        "online",
                        "在线",
                        format!("{provider}（在线喜欢）"),
                    )
                }
                (None, None) => (
                    String::new(),
                    String::new(),
                    String::new(),
                    0,
                    "local",
                    "本地",
                    "本地曲库".into(),
                ),
            };
        TrackRow {
            id: item.id.clone(),
            index: format!("{:02}", label_index + 1),
            title,
            artist,
            album,
            duration: format_duration(duration_ms),
            favorite: true,
            source: source.into(),
            source_label: source_label.into(),
            source_detail,
        }
    }

    fn album_entries(&self) -> Vec<(String, Vec<usize>, AlbumCard)> {
        let mut buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, item) in self.library.iter().enumerate() {
            buckets
                .entry(lilt_domain::normalize(item.track.display_album()))
                .or_default()
                .push(index);
        }
        let mut entries: Vec<(String, Vec<usize>, AlbumCard)> = Vec::new();
        for (title_key, indices) in buckets {
            let title = self.library[indices[0]].track.display_album().to_string();
            let generic_album = is_unknown_label(&title);
            let all_title_tracks = indices.iter().all(|&index| {
                lilt_domain::normalize(&self.library[index].track.title) == title_key
            });
            // A real album/OST/compilation is identified by its album title;
            // only single releases (where every track title equals the album
            // title) and the generic "unknown album" bucket need artist/cover
            // similarity to avoid conflating unrelated songs.
            let groups: Vec<Vec<usize>> = if !generic_album && !all_title_tracks {
                vec![indices]
            } else {
                cluster_same_title(&self.library, &indices)
            };
            for indices in groups {
                let first = &self.library[indices[0]];
                let artist = album_group_artist(&indices, &self.library);
                let cover_index = indices
                    .iter()
                    .copied()
                    .find(|i| full_or_thumb_cover(&self.library[*i], THUMB_GRID_SIDE).is_some());
                let has_cover = cover_index.is_some();
                let cover = cover_index
                    .and_then(|i| full_or_thumb_cover(&self.library[i], THUMB_GRID_SIDE))
                    .map(|path| cover_media_source(&path))
                    .unwrap_or_else(|| MediaSource::new(""));
                let sort_key = format!("{} {}", first.fields.album_sort, first.fields.artist_sort);
                let id = album_key(&title, &artist);
                let card = AlbumCard {
                    id,
                    title: title.clone(),
                    artist,
                    count: format!("{} 首", indices.len()),
                    cover,
                    has_cover,
                    online: false,
                    source: String::new(),
                };
                entries.push((sort_key, indices, card));
            }
        }
        entries.sort_by(|a, b| {
            sort_rank(&a.2.title)
                .cmp(&sort_rank(&b.2.title))
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| sort_rank(&a.2.artist).cmp(&sort_rank(&b.2.artist)))
                .then_with(|| a.2.artist.cmp(&b.2.artist))
                .then_with(|| a.2.title.cmp(&b.2.title))
        });
        entries
    }

    fn resolve_album(&self, album: &str) -> Result<(String, Vec<usize>), CommandError> {
        let entries = self.album_entries();
        if let Some((_, indices, card)) = entries.iter().find(|(_, _, card)| card.id == album) {
            return Ok((card.id.clone(), indices.clone()));
        }
        let title_matches: Vec<_> = entries
            .iter()
            .filter(|(_, _, card)| card.title == album)
            .collect();
        if title_matches.len() == 1 {
            return Ok((title_matches[0].2.id.clone(), title_matches[0].1.clone()));
        }
        if title_matches.len() > 1 {
            if let Some(track) = self.queue.current()
                && track.display_album() == album
                && let Some(index) = self.by_id.get(&track.id)
                && let Some((_, indices, card)) = entries
                    .iter()
                    .find(|(_, indices, card)| card.title == album && indices.contains(index))
            {
                return Ok((card.id.clone(), indices.clone()));
            }
            return Err(CommandError::new(
                "ambiguous_album",
                "有多张同名专辑，请从专辑列表中选择",
            ));
        }
        Err(CommandError::new("unknown_album", "没有找到这张专辑"))
    }

    fn artist_entries(&self) -> Vec<(String, Vec<usize>, ArtistRow)> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, item) in self.library.iter().enumerate() {
            groups
                .entry(artist_group_key(item.track.display_artist()))
                .or_default()
                .push(index);
        }
        let mut entries: Vec<(String, Vec<usize>, ArtistRow)> = Vec::new();
        for (_, indices) in groups {
            let name = artist_display_name(&self.library, &indices);
            let cover_index = indices
                .iter()
                .copied()
                .find(|i| display_cover(&self.library[*i], THUMB_GRID_SIDE).is_some());
            let mut albums: HashSet<String> = HashSet::new();
            for index in &indices {
                albums.insert(self.library[*index].track.display_album().to_string());
            }
            let has_cover = cover_index.is_some();
            let cover = cover_index
                .and_then(|i| display_cover(&self.library[i], THUMB_GRID_SIDE))
                .map(|path| cover_media_source(&path))
                .unwrap_or_else(|| MediaSource::new(""));
            let sort_key = search_fields(&name, "", "").artist_sort;
            entries.push((
                sort_key,
                indices.clone(),
                ArtistRow {
                    id: name.clone(),
                    name,
                    count: format!("{} 首", indices.len()),
                    album_count: format!("{} 张专辑", albums.len()),
                    cover,
                    has_cover,
                },
            ));
        }
        entries.sort_by(|a, b| {
            sort_rank(&a.2.name)
                .cmp(&sort_rank(&b.2.name))
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.2.name.cmp(&b.2.name))
        });
        entries
    }

    fn added_at(&self, id: &str) -> u64 {
        self.persist.added_at.get(id).copied().unwrap_or(0)
    }

    fn favorite_time(&self, id: &str) -> u64 {
        self.persist.favorite_time.get(id).copied().unwrap_or(0)
    }

    fn sort_indices(&self, indices: &mut [usize], key: SortKey) {
        let lib = &self.library;
        indices.sort_by(|&a, &b| {
            let ia = &lib[a];
            let ib = &lib[b];
            match key {
                SortKey::Added => self
                    .added_at(&ib.track.id)
                    .cmp(&self.added_at(&ia.track.id))
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort)),
                SortKey::Title => sort_rank(&ia.track.title)
                    .cmp(&sort_rank(&ib.track.title))
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort))
                    .then_with(|| ia.fields.artist_sort.cmp(&ib.fields.artist_sort)),
                SortKey::Artist => sort_rank(ia.track.display_artist())
                    .cmp(&sort_rank(ib.track.display_artist()))
                    .then_with(|| ia.fields.artist_sort.cmp(&ib.fields.artist_sort))
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort)),
                SortKey::FavoriteTime => self
                    .favorite_time(&ib.track.id)
                    .cmp(&self.favorite_time(&ia.track.id))
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort)),
            }
        });
    }

    fn current_page_count(&self) -> usize {
        match self.state.page {
            Page::Library if self.state.library_tab == LibraryTab::Albums => self
                .album_entries()
                .len()
                .div_ceil(LIBRARY_CARD_PAGE_SIZE)
                .max(1),
            Page::Library if self.state.library_tab == LibraryTab::Artists => self
                .artist_entries()
                .len()
                .div_ceil(LIBRARY_CARD_PAGE_SIZE)
                .max(1),
            Page::Library if self.state.library_tab == LibraryTab::Favorites => {
                self.favorite_items.len().div_ceil(PAGE_SIZE).max(1)
            }
            Page::PlaylistDetail if self.state.playlist_remote => {
                self.remote_playlist_songs.len().div_ceil(PAGE_SIZE).max(1)
            }
            _ => self.filtered.len().div_ceil(PAGE_SIZE).max(1),
        }
    }

    fn show_current_page(&mut self) {
        if self.state.page == Page::Library
            && matches!(
                self.state.library_tab,
                LibraryTab::Albums | LibraryTab::Artists | LibraryTab::Favorites
            )
            || (self.state.page == Page::PlaylistDetail && self.state.playlist_remote)
        {
            self.rebuild_view();
        } else {
            self.refresh_rows_from_filtered();
        }
    }

    fn refresh_rows_from_filtered(&mut self) {
        let pages = self.filtered.len().div_ceil(PAGE_SIZE).max(1);
        self.page = self.page.min(pages - 1);
        let start = self.page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(self.filtered.len());
        let slice: Vec<usize> = self.filtered[start..end].to_vec();
        let rows: Vec<TrackRow> = slice
            .iter()
            .enumerate()
            .map(|(offset, &index)| self.make_row(index, start + offset))
            .collect();
        self.state.has_tracks = !rows.is_empty();
        self.state.tracks = rows;
        self.state.has_prev = self.page > 0;
        self.state.has_next = self.page + 1 < pages;
        self.state.page_label = format!("第 {} / {} 页", self.page + 1, pages);
    }

    fn refresh_detail_rows(&mut self) {
        let indices = self.filtered.clone();
        let rows: Vec<TrackRow> = indices
            .iter()
            .enumerate()
            .map(|(offset, &index)| self.make_row(index, offset))
            .collect();
        self.state.has_tracks = !rows.is_empty();
        self.state.tracks = rows;
        self.state.has_prev = false;
        self.state.has_next = false;
        self.state.page_label = format!("共 {} 首", self.filtered.len());
    }

    fn update_library_summary(&mut self) {
        if self.library.is_empty() {
            self.state.library_count = "曲库为空".into();
            return;
        }
        let albums = self.album_entries().len();
        self.state.library_count = format!("{} 首歌曲 · {} 张专辑", self.library.len(), albums);
    }

    fn clear_list_state(&mut self) {
        self.state.tracks.clear();
        self.state.remote_playlist_tracks.clear();
        self.state.has_remote_playlist_tracks = false;
        self.favorite_items.clear();
        self.state.has_tracks = false;
        self.state.has_prev = false;
        self.state.has_next = false;
        self.state.albums.clear();
        self.state.has_albums = false;
        self.state.artists.clear();
        self.state.has_artists = false;
    }

    fn rebuild_view(&mut self) {
        self.thumb_scheduled = false;
        self.update_library_summary();
        self.refresh_remote_playlist_rows();
        match self.state.page {
            Page::Home => self.build_home(),
            Page::Search => self.build_search(),
            Page::Library => self.build_library(),
            Page::Album => self.build_album_detail(),
            Page::Artist => self.build_artist_detail(),
            Page::Playlists => self.build_playlists(),
            Page::PlaylistDetail => self.build_playlist_detail(),
            Page::NowPlaying | Page::Settings => {}
        }
        if !self.thumb_scheduled {
            let mut plan = ThumbPlan::new();
            self.add_current_to_thumb_plan(&mut plan);
            self.apply_thumb_plan(plan);
        }
        self.refresh_playlist_rows();
        self.refresh_queue_rows();
    }

    fn recommendation_candidates(
        &self,
        entries: &[(String, Vec<usize>, AlbumCard)],
    ) -> Vec<AlbumCandidate> {
        entries
            .iter()
            .map(|(_, indices, card)| {
                let mut favorite_count = 0usize;
                let mut added_at_ms = 0u64;
                let mut play_count = 0u64;
                let mut completed_count = 0u64;
                let mut last_played_at = 0u64;
                for &index in indices {
                    let track = &self.library[index].track;
                    if self.favorites.contains(&track.id) {
                        favorite_count += 1;
                    }
                    if let Some(stats) = self.recommendation.track_stats.get(&track.id) {
                        play_count = play_count.saturating_add(stats.play_count);
                        completed_count = completed_count.saturating_add(stats.completed_count);
                        last_played_at = last_played_at.max(stats.last_played_at);
                    }
                    if let Some(added) = self.persist.added_at.get(&track.id).copied()
                        && added > 0
                        && (added_at_ms == 0 || added < added_at_ms)
                    {
                        added_at_ms = added;
                    }
                }
                AlbumCandidate {
                    album_id: card.id.clone(),
                    artist: card.artist.clone(),
                    track_count: indices.len(),
                    favorite_count,
                    added_at_ms,
                    play_count,
                    completed_count,
                    last_played_at,
                    last_exposed_day: self.recommendation.last_exposed_day(&card.id),
                }
            })
            .collect()
    }

    fn build_home(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let entries = self.album_entries();
        let mut plan = ThumbPlan::new();
        self.add_current_to_thumb_plan(&mut plan);
        self.state.has_albums = !entries.is_empty();

        let now = now_secs();
        let (today_date, today_day) = recommendation::local_date_and_day(now);
        let candidates = self.recommendation_candidates(&entries);
        let queue_signals = self.build_queue_signals(&entries, now);
        let (daily_entries, mut recommendation_changed) = self.recommendation.ensure_daily(
            now,
            &today_date,
            today_day,
            &candidates,
            &queue_signals,
        );
        if !daily_entries.is_empty() {
            recommendation_changed |=
                self.recommendation
                    .record_exposure(&today_date, today_day, &daily_entries);
        }
        if recommendation_changed {
            self.save_recommendation();
        }
        self.state.recommend_date = today_date;
        self.state.has_recommendations = !daily_entries.is_empty();
        self.state.recommend_recent.clear();
        self.state.recommend_rediscover.clear();
        self.state.recommend_favorite.clear();
        self.state.recommend_explore.clear();
        for entry in &daily_entries {
            let Some((_, indices, card)) = entries
                .iter()
                .find(|(_, _, card)| card.id == entry.album_id)
            else {
                continue;
            };
            self.plan_indices_cover(indices, THUMB_GRID_SIDE, 0, &mut plan);
            let row = RecommendedAlbumRow {
                id: card.id.clone(),
                title: card.title.clone(),
                artist: card.artist.clone(),
                count: card.count.clone(),
                category: entry.category.key().to_string(),
                reason: entry.reason.label().to_string(),
                cover: card.cover.clone(),
                has_cover: card.has_cover,
            };
            match entry.category {
                RecommendationCategory::Recent => self.state.recommend_recent.push(row),
                RecommendationCategory::Rediscover => self.state.recommend_rediscover.push(row),
                RecommendationCategory::Favorite => self.state.recommend_favorite.push(row),
                RecommendationCategory::Explore => self.state.recommend_explore.push(row),
            }
        }
        self.state.has_rec_recent = !self.state.recommend_recent.is_empty();
        self.state.has_rec_rediscover = !self.state.recommend_rediscover.is_empty();
        self.state.has_rec_favorite = !self.state.recommend_favorite.is_empty();
        self.state.has_rec_explore = !self.state.recommend_explore.is_empty();

        let hero = daily_entries.first().and_then(|entry| {
            entries
                .iter()
                .find(|(_, _, card)| card.id == entry.album_id)
                .map(|(_, indices, card)| (entry, indices, card))
        });
        if let Some((entry, indices, card)) = hero {
            let hero_cover = indices
                .iter()
                .copied()
                .find_map(|track| display_cover(&self.library[track], THUMB_DETAIL_SIDE));
            self.plan_indices_cover(indices, THUMB_DETAIL_SIDE, 0, &mut plan);
            self.state.hero_album = card.id.clone();
            self.state.hero_title = card.title.clone();
            self.state.hero_artist = card.artist.clone();
            self.state.hero_note = format!(
                "{} · {} · 收录 {} · 原生播放",
                entry.category.label(),
                entry.reason.label(),
                card.count
            );
            self.state.has_hero_cover = hero_cover.is_some();
            self.state.hero_cover = hero_cover
                .map(|path| cover_media_source(&path))
                .unwrap_or_else(|| MediaSource::new(""));
        } else {
            self.state.hero_album.clear();
            self.state.hero_title = "Sulafat".into();
            self.state.hero_artist = "天琴 · 音乐播放器".into();
            self.state.hero_note = if entries.is_empty() {
                "扫描音乐文件夹后，你的专辑会出现在这里。".into()
            } else {
                "当前没有可推荐的本地专辑。".into()
            };
            self.state.has_hero_cover = false;
            self.state.hero_cover = MediaSource::new("");
        }
        for (_, indices, _) in entries.iter().take(MAX_ALBUM_CARDS) {
            self.plan_indices_cover(indices, THUMB_GRID_SIDE, 0, &mut plan);
        }
        self.state.albums = entries
            .into_iter()
            .take(MAX_ALBUM_CARDS)
            .map(|(_, _, card)| card)
            .collect();
        self.apply_thumb_plan(plan);

        // Recently played: the distinct ids persisted by load_current.
        let recent_plan: Vec<usize> = self
            .persist
            .recent
            .iter()
            .filter_map(|id| self.by_id.get(id).copied())
            .take(MAX_RECENT_CARDS)
            .collect();
        let recent_rows: Vec<TrackRow> = recent_plan
            .iter()
            .enumerate()
            .map(|(offset, &index)| self.make_row(index, offset))
            .collect();
        self.state.has_recent = !recent_rows.is_empty();
        self.state.recent = recent_rows;
        self.recent_plan = recent_plan;

        self.state.page_label = "第 1 / 1 页".into();
        self.state.status = if self.library.is_empty() {
            "曲库为空。去设置里选择音乐文件夹，或点“重新扫描”。".into()
        } else {
            format!("今日推荐 · 最近播放 · 共 {} 首本地歌曲", self.library.len())
        };
    }

    fn build_library(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        match self.state.library_tab {
            LibraryTab::Tracks => {
                let mut indices: Vec<usize> = (0..self.library.len()).collect();
                self.sort_indices(&mut indices, self.state.sort_key.clone());
                self.filtered = indices;
                self.refresh_rows_from_filtered();
                self.state.status = if self.library.is_empty() {
                    "曲库为空。去设置里选择音乐文件夹，或点“重新扫描”。".into()
                } else {
                    format!(
                        "本地音乐 · 共 {} 首 · 显示 {} 首",
                        self.library.len(),
                        self.filtered.len()
                    )
                };
            }
            LibraryTab::Favorites => {
                let local_count = self
                    .library
                    .iter()
                    .filter(|item| self.favorites.contains(&item.track.id))
                    .count();
                let online_count = self.persist.online_favorites.len();
                let mut items = self.build_favorite_items();
                let merged_count = items
                    .iter()
                    .filter(|item| item.local_index.is_some() && item.online.is_some())
                    .count();
                self.sort_favorite_items(&mut items, self.state.sort_key.clone());
                let total = items.len();
                let pages = total.div_ceil(PAGE_SIZE).max(1);
                self.page = self.page.min(pages - 1);
                let start = self.page * PAGE_SIZE;
                let end = (start + PAGE_SIZE).min(total);
                self.state.tracks = items
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(end - start)
                    .map(|(offset, item)| self.make_favorite_row(item, start + offset))
                    .collect();
                self.state.has_tracks = total > 0;
                self.state.has_prev = self.page > 0;
                self.state.has_next = self.page + 1 < pages;
                self.state.page_label = format!("第 {} / {} 页", self.page + 1, pages);
                self.favorite_items = items;
                self.state.status = if total == 0 {
                    "还没有喜欢的歌曲。点红心即可收藏本地或在线歌曲。".into()
                } else {
                    format!(
                        "我喜欢 · 共 {total} 首 · 本地 {local_count} · 在线 {online_count} · 已合并 {merged_count} 首"
                    )
                };
            }
            LibraryTab::Albums => {
                let entries = self.album_entries();
                let total = entries.len();
                let pages = total.div_ceil(LIBRARY_CARD_PAGE_SIZE).max(1);
                self.page = self.page.min(pages - 1);
                let start = self.page * LIBRARY_CARD_PAGE_SIZE;
                let end = (start + LIBRARY_CARD_PAGE_SIZE).min(total);
                let mut plan = ThumbPlan::new();
                self.add_current_to_thumb_plan(&mut plan);
                for page in [self.page.saturating_sub(1), self.page, self.page + 1] {
                    if page >= pages || (page != self.page && page > self.page + 1) {
                        continue;
                    }
                    let priority = if page == self.page { 0 } else { 1 };
                    let page_start = page * LIBRARY_CARD_PAGE_SIZE;
                    let page_end = (page_start + LIBRARY_CARD_PAGE_SIZE).min(total);
                    for (_, indices, _) in
                        entries.iter().skip(page_start).take(page_end - page_start)
                    {
                        self.plan_indices_cover(indices, THUMB_GRID_SIDE, priority, &mut plan);
                    }
                }
                self.state.albums = entries
                    .into_iter()
                    .skip(start)
                    .take(end - start)
                    .map(|(_, _, card)| card)
                    .collect();
                self.state.has_albums = !self.state.albums.is_empty();
                self.state.has_prev = self.page > 0;
                self.state.has_next = self.page + 1 < pages;
                self.state.page_label = format!("第 {} / {} 页", self.page + 1, pages);
                self.state.status = if total == 0 {
                    "专辑 · 还没有专辑".into()
                } else {
                    format!(
                        "专辑 · 共 {total} 张 · 第 {} / {} 页 · 点开查看曲目",
                        self.page + 1,
                        pages
                    )
                };
                self.apply_thumb_plan(plan);
            }
            LibraryTab::Artists => {
                let entries = self.artist_entries();
                let total = entries.len();
                let pages = total.div_ceil(LIBRARY_CARD_PAGE_SIZE).max(1);
                self.page = self.page.min(pages - 1);
                let start = self.page * LIBRARY_CARD_PAGE_SIZE;
                let end = (start + LIBRARY_CARD_PAGE_SIZE).min(total);
                let mut plan = ThumbPlan::new();
                self.add_current_to_thumb_plan(&mut plan);
                for page in [self.page.saturating_sub(1), self.page, self.page + 1] {
                    if page >= pages || (page != self.page && page > self.page + 1) {
                        continue;
                    }
                    let priority = if page == self.page { 0 } else { 1 };
                    let page_start = page * LIBRARY_CARD_PAGE_SIZE;
                    let page_end = (page_start + LIBRARY_CARD_PAGE_SIZE).min(total);
                    for (_, indices, _) in
                        entries.iter().skip(page_start).take(page_end - page_start)
                    {
                        self.plan_indices_cover(indices, THUMB_GRID_SIDE, priority, &mut plan);
                    }
                }
                self.state.artists = entries
                    .into_iter()
                    .skip(start)
                    .take(end - start)
                    .map(|(_, _, row)| row)
                    .collect();
                self.state.has_artists = !self.state.artists.is_empty();
                self.state.has_prev = self.page > 0;
                self.state.has_next = self.page + 1 < pages;
                self.state.page_label = format!("第 {} / {} 页", self.page + 1, pages);
                self.state.status = if total == 0 {
                    "艺术家 · 还没有艺术家".into()
                } else {
                    format!(
                        "艺术家 · 共 {total} 位 · 第 {} / {} 页",
                        self.page + 1,
                        pages
                    )
                };
                self.apply_thumb_plan(plan);
            }
        }
    }

    fn build_search(&mut self) {
        self.clear_list_state();
        let query = lilt_domain::normalize(&self.query);
        let terms: Vec<&str> = query.split_whitespace().collect();
        let mut indices: Vec<usize> = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, item)| terms.iter().all(|term| item.fields.search.contains(term)))
            .map(|(index, _)| index)
            .collect();
        self.sort_indices(&mut indices, self.state.sort_key.clone());
        self.filtered = indices;
        self.refresh_rows_from_filtered();

        let mut plan = ThumbPlan::new();
        self.add_current_to_thumb_plan(&mut plan);
        let album_entries: Vec<(Vec<usize>, AlbumCard)> = self
            .album_entries()
            .into_iter()
            .filter(|(_, indices, card)| {
                if terms.is_empty() {
                    return false;
                }
                let haystack = search_fields(&card.title, &card.artist, &card.title).search;
                terms.iter().all(|term| haystack.contains(term)) || {
                    let _ = indices;
                    false
                }
            })
            .take(MAX_SEARCH_CARDS)
            .map(|(_, indices, card)| (indices, card))
            .collect();
        for (indices, _) in &album_entries {
            self.plan_indices_cover(indices, THUMB_GRID_SIDE, 0, &mut plan);
        }
        let albums: Vec<AlbumCard> = album_entries.into_iter().map(|(_, card)| card).collect();
        self.state.has_albums = !albums.is_empty();
        self.state.albums = albums;

        let artist_entries: Vec<(Vec<usize>, ArtistRow)> = self
            .artist_entries()
            .into_iter()
            .filter(|(_, _, row)| {
                if terms.is_empty() {
                    return false;
                }
                let haystack = search_fields(&row.name, &row.name, &row.name).search;
                terms.iter().all(|term| haystack.contains(term))
            })
            .take(MAX_SEARCH_CARDS)
            .map(|(_, indices, row)| (indices, row))
            .collect();
        for (indices, _) in &artist_entries {
            self.plan_indices_cover(indices, THUMB_GRID_SIDE, 0, &mut plan);
        }
        let artists: Vec<ArtistRow> = artist_entries.into_iter().map(|(_, row)| row).collect();
        self.state.has_artists = !artists.is_empty();
        self.state.artists = artists;
        self.apply_thumb_plan(plan);

        let searchable_gateways: Vec<(String, String)> = self
            .searchable_gateway_indexes()
            .into_iter()
            .map(|index| {
                let manifest = self.plugin_runtimes[index].manifest();
                (manifest.id.clone(), manifest.name.clone())
            })
            .collect();
        let mut sources = vec![SourceRow {
            id: "local".into(),
            name: "本地曲库".into(),
            detail: format!("{} 首本地歌曲 · 始终可用", self.library.len()),
            active: true,
        }];
        if self.lua_enabled {
            if searchable_gateways.is_empty() {
                sources.push(SourceRow {
                    id: "lua".into(),
                    name: "在线来源".into(),
                    detail: format!(
                        "已启用 · {} 个插件已加载 · 没有可用的在线搜索插件",
                        self.state.plugins.len()
                    ),
                    active: false,
                });
            } else {
                for (id, name) in &searchable_gateways {
                    sources.push(SourceRow {
                        id: format!("lua:{id}"),
                        name: name.clone(),
                        detail: "已启用的在线搜索插件 · 与本地结果一起查询".into(),
                        active: false,
                    });
                }
            }
        } else {
            sources.push(SourceRow {
                id: "lua".into(),
                name: "在线音源".into(),
                detail: "已关闭 · 纯本地模式：不会请求任何在线来源".into(),
                active: false,
            });
        }
        self.state.sources = sources;
        self.state.status = if self.query.trim().is_empty() {
            "输入关键词，同时搜索本地曲库和已启用的在线来源（本地支持拼音首字母）".into()
        } else if self.filtered.is_empty()
            && self.state.albums.is_empty()
            && self.state.artists.is_empty()
        {
            format!("没有找到匹配“{}”的歌曲、专辑或艺术家。", self.query)
        } else {
            format!(
                "搜索“{}” · {} 首歌曲 · {} 张专辑 · {} 位艺术家",
                self.query,
                self.filtered.len(),
                self.state.albums.len(),
                self.state.artists.len()
            )
        };
    }

    fn build_album_detail(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let entries = self.album_entries();
        let local_entry = entries
            .iter()
            .find(|(_, _, card)| card.id == self.selected_album)
            .cloned();
        if let Some((_, indices, card)) = local_entry {
            self.state.detail_is_online = false;
            self.state.detail_online_status.clear();
            self.state.detail_online_tracks.clear();
            self.state.has_detail_online_tracks = false;
            self.state.detail_id = card.id.clone();
            self.state.detail_title = card.title.clone();
            self.state.detail_artist = card.artist.clone();
            self.state.detail_artist_parts = artist_credit_parts(&self.state.detail_artist);
            self.state.detail_count = card.count.clone();
            let detail_cover = indices
                .iter()
                .copied()
                .find_map(|track| full_or_thumb_cover(&self.library[track], THUMB_DETAIL_SIDE));
            self.state.detail_has_cover = detail_cover.is_some();
            self.state.detail_cover = detail_cover
                .map(|path| cover_media_source(&path))
                .unwrap_or_else(|| MediaSource::new(""));
            let mut plan = ThumbPlan::new();
            self.add_current_to_thumb_plan(&mut plan);
            self.plan_indices_cover(&indices, THUMB_DETAIL_SIDE, 0, &mut plan);
            let mut sorted = indices.clone();
            sorted.sort_by(|&a, &b| {
                let ia = &self.library[a];
                let ib = &self.library[b];
                (ia.track_no, ia.fields.title_sort.as_str())
                    .cmp(&(ib.track_no, ib.fields.title_sort.as_str()))
            });
            let first = &self.library[sorted[0]];
            let total_ms: u64 = sorted
                .iter()
                .map(|&i| self.library[i].track.duration_ms)
                .sum();
            let mut meta_parts: Vec<String> = Vec::new();
            if let Some(year) = first.year {
                meta_parts.push(format!("{year} 年"));
            }
            meta_parts.push(format!("{} 首", sorted.len()));
            meta_parts.push(format_duration(total_ms));
            if !first.meta.is_empty() {
                meta_parts.push(first.meta.clone());
            }
            self.state.detail_meta = meta_parts.join(" · ");
            self.filtered = sorted;
            self.refresh_detail_rows();
            self.state.status = format!("专辑 · {}", self.state.detail_title);
            self.apply_thumb_plan(plan);
            return;
        }
        // Online albums opened from the artist page keep their metadata even
        // when the gateway list is refreshed; the song list is fetched again
        // through the selected gateway.
        if let Some(album) = self
            .online_album_info
            .clone()
            .filter(|album| album.id == self.selected_album)
        {
            self.state.detail_is_online = true;
            self.state.detail_id = album.id.clone();
            self.state.detail_title = album.title.clone();
            self.state.detail_artist = album.artist.clone();
            self.state.detail_artist_parts = artist_credit_parts(&self.state.detail_artist);
            let cover = album
                .cover_path
                .clone()
                .or_else(|| artist_album_cover_path(&album.plugin_id, &album.remote_id));
            self.state.detail_has_cover = cover.is_some();
            self.state.detail_cover = cover
                .as_ref()
                .map(|path| cover_media_source(path))
                .unwrap_or_else(|| MediaSource::new(""));
            self.state.detail_meta = format!("在线专辑 · {}", album.source_name);
            self.ensure_online_album_songs(&album);
            let loaded = self.online_album_songs.len() as u64;
            let count = if loaded > 0 { loaded } else { album.song_count };
            self.state.detail_count = if count > 0 {
                format!("{count} 首")
            } else {
                String::new()
            };
            self.state.detail_online_tracks = online_track_rows(&self.online_album_songs);
            self.state.has_detail_online_tracks = !self.state.detail_online_tracks.is_empty();
            if !self.online_album_songs.is_empty() {
                self.state.detail_online_status = format!(
                    "在线专辑 · {} 首 · 点击播放（在线缓存）",
                    self.online_album_songs.len()
                );
            }
            self.state.status =
                format!("专辑 · {} · {}", self.state.detail_title, album.source_name);
            self.state.page_label = if count > 0 {
                format!("共 {count} 首")
            } else {
                String::new()
            };
            return;
        }
        self.state.detail_title.clear();
        self.state.detail_id.clear();
        self.state.detail_artist.clear();
        self.state.detail_artist_parts.clear();
        self.state.detail_count.clear();
        self.state.detail_meta.clear();
        self.state.detail_has_cover = false;
        self.state.detail_cover = MediaSource::new("");
        self.state.detail_is_online = false;
        self.state.detail_online_status.clear();
        self.state.detail_online_tracks.clear();
        self.state.has_detail_online_tracks = false;
        self.state.status = "所选专辑不在当前曲库中。".into();
    }

    fn build_artist_detail(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let selected_name = self.selected_artist.trim().to_string();
        if selected_name.is_empty() {
            self.state.artist_name.clear();
            self.state.artist_meta.clear();
            self.state.status = "所选艺术家不在当前曲库中。".into();
            return;
        }
        // Kick off the online lookup before composing the snapshot so the
        // loading status and any cached results are shown immediately.
        self.ensure_artist_online(&selected_name);
        let mut indices: Vec<usize> = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, item)| artist_credit_matches(&selected_name, item.track.display_artist()))
            .map(|(index, _)| index)
            .collect();
        self.sort_indices(&mut indices, SortKey::Title);
        let mut albums: HashSet<&str> = HashSet::new();
        for &i in &indices {
            albums.insert(self.library[i].track.display_album());
        }
        self.state.artist_name = selected_name.clone();
        let avatar_key = artist_avatar_cache_key(&self.state.artist_name);
        let online_avatar = self
            .lua_enabled
            .then(|| artist_cover_path(&avatar_key))
            .flatten();
        let avatar = online_avatar.or_else(|| {
            indices
                .iter()
                .copied()
                .find_map(|index| display_cover(&self.library[index], THUMB_GRID_SIDE))
        });
        if let Some(path) = avatar {
            self.state.artist_cover = cover_media_source(&path);
            self.state.has_artist_cover = true;
        }
        let local_meta = if indices.is_empty() {
            String::new()
        } else {
            format!("{} 首歌曲 · {} 张专辑", indices.len(), albums.len())
        };
        let online_songs = self.artist_online_songs.len();
        let online_albums = self.artist_online_albums.len();
        self.state.artist_meta = if online_songs == 0 && online_albums == 0 {
            local_meta
        } else if indices.is_empty() {
            format!("在线 {online_songs} 首歌曲 · {online_albums} 张专辑")
        } else {
            format!("{local_meta} · 在线 {online_songs} 首歌曲 · {online_albums} 张专辑")
        };
        // Albums by this artist, shown as cards above the songs.
        let album_entries: Vec<(Vec<usize>, AlbumCard)> = self
            .album_entries()
            .into_iter()
            .filter(|(_, album_indices, card)| {
                artist_credit_matches(&selected_name, &card.artist)
                    || album_indices.iter().any(|&i| {
                        let item = &self.library[i];
                        artist_credit_matches(&selected_name, item.track.display_artist())
                            || (!item.album_artist.trim().is_empty()
                                && artist_credit_matches(&selected_name, &item.album_artist))
                    })
            })
            .take(MAX_ALBUM_CARDS)
            .map(|(_, indices, card)| (indices, card))
            .collect();
        let mut plan = ThumbPlan::new();
        self.add_current_to_thumb_plan(&mut plan);
        for (track_indices, _) in &album_entries {
            self.plan_indices_cover(track_indices, THUMB_GRID_SIDE, 0, &mut plan);
        }
        let album_cards: Vec<AlbumCard> = album_entries.into_iter().map(|(_, card)| card).collect();
        self.state.has_albums = !album_cards.is_empty();
        self.state.albums = album_cards;
        self.filtered = indices;
        self.refresh_detail_rows();
        self.state.status = format!("艺术家 · {}", self.state.artist_name);
        self.apply_thumb_plan(plan);
    }

    fn refresh_playlist_rows(&mut self) {
        let rows: Vec<PlaylistRow> = self
            .persist
            .playlists
            .iter()
            .map(|record| PlaylistRow {
                id: record.id.clone(),
                name: record.name.clone(),
                description: record.description.clone(),
                count: format!("{} 首", record.tracks.len()),
            })
            .collect();
        self.state.has_playlists = !rows.is_empty();
        self.state.playlists = rows;
    }

    fn build_playlists(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        self.refresh_playlist_rows();
        let remote_count: usize = self
            .state
            .remote_playlist_sources
            .iter()
            .map(|source| source.playlists.len())
            .sum();
        self.state.status = format!(
            "歌单 · 本地 {} 个 · 远程 {} 个",
            self.persist.playlists.len(),
            remote_count
        );
    }

    fn build_playlist_detail(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        self.state.playlist_remote = false;
        self.state.playlist_source_name.clear();
        self.state.playlist_online_loading = false;
        self.state.playlist_online_status.clear();
        self.remote_playlist_songs.clear();
        if let Some(record) = self
            .persist
            .playlists
            .iter()
            .find(|record| record.id == self.selected_playlist)
            .cloned()
        {
            self.state.playlist_id = record.id.clone();
            self.state.playlist_name = record.name.clone();
            self.state.playlist_description = record.description.clone();
            self.state.playlist_count = format!("{} 首", record.tracks.len());
            let indices: Vec<usize> = record
                .tracks
                .iter()
                .filter_map(|id| self.by_id.get(id).copied())
                .collect();
            self.filtered = indices;
            self.refresh_rows_from_filtered();
            self.state.status = format!("歌单 · {}", self.state.playlist_name);
            return;
        }
        let Some(record) = self
            .persist
            .remote_playlists
            .iter()
            .find(|record| record.id == self.selected_playlist)
            .cloned()
        else {
            self.state.playlist_id.clear();
            self.state.playlist_name.clear();
            self.state.playlist_description.clear();
            self.state.playlist_count.clear();
            return;
        };
        let source_name = self.provider_display_name(&record.plugin_id);
        let mut detail_parts = Vec::new();
        if !record.owner_name.is_empty() {
            detail_parts.push(record.owner_name.clone());
        }
        if !record.description.is_empty() {
            detail_parts.push(record.description.clone());
        }
        self.state.playlist_id = record.id.clone();
        self.state.playlist_name = record.name.clone();
        self.state.playlist_description = detail_parts.join(" · ");
        self.state.playlist_count = if record.tracks_synced_at > 0 {
            format!("{} 首", record.tracks.len())
        } else if record.song_count > 0 {
            format!("{} 首", record.song_count)
        } else {
            "曲目待加载".into()
        };
        self.state.playlist_remote = true;
        self.state.playlist_source_name = source_name;
        self.state.playlist_online_loading =
            self.remote_playlist_loading_id.as_deref() == Some(record.id.as_str());
        self.state.playlist_online_status = if self.state.playlist_online_loading {
            "正在刷新曲目…".into()
        } else if !record.load_error.is_empty() {
            format!("曲目刷新失败：{}（显示上次缓存）", record.load_error)
        } else if record.tracks_synced_at > 0 {
            format!(
                "显示缓存曲目 · 上次同步 {}",
                relative_time_label(record.tracks_synced_at)
            )
        } else {
            "尚未加载曲目".into()
        };
        self.remote_playlist_songs = record.tracks;
        self.refresh_remote_playlist_detail_rows();
        self.state.status = format!("歌单 · {}", self.state.playlist_name);
    }

    fn refresh_remote_playlist_detail_rows(&mut self) {
        let total = self.remote_playlist_songs.len();
        let pages = total.div_ceil(PAGE_SIZE).max(1);
        self.page = self.page.min(pages - 1);
        let start = self.page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(total);
        let source_name = self.state.playlist_source_name.clone();
        let rows: Vec<OnlineTrackRow> = self
            .remote_playlist_songs
            .iter()
            .enumerate()
            .skip(start)
            .take(end.saturating_sub(start))
            .map(|(index, track)| OnlineTrackRow {
                id: track.id.clone(),
                index: format!("{:02}", index + 1),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration: format_duration(track.duration_ms),
                source: source_name.clone(),
                group_label: String::new(),
            })
            .collect();
        self.state.has_remote_playlist_tracks = !rows.is_empty();
        self.state.remote_playlist_tracks = rows;
        self.state.has_prev = self.page > 0;
        self.state.has_next = self.page + 1 < pages;
        self.state.page_label = format!("第 {} / {} 页", self.page + 1, pages);
    }

    fn refresh_queue_rows(&mut self) {
        let items = self.queue.items();
        let total = items.len();
        let pages = total.div_ceil(QUEUE_PAGE_SIZE).max(1);
        self.queue_page = self.queue_page.min(pages - 1);
        let start = self.queue_page * QUEUE_PAGE_SIZE;
        let end = (start + QUEUE_PAGE_SIZE).min(total);
        let current = self.queue.current_index();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut rows: Vec<QueueRow> = Vec::new();
        for (index, track) in items.iter().enumerate() {
            let occurrence = seen.entry(track.id.clone()).or_insert(0);
            let id = if *occurrence == 0 {
                format!("q-{}", track.id)
            } else {
                format!("q-{}#{}", track.id, occurrence)
            };
            *occurrence += 1;
            if index < start || index >= end {
                continue;
            }
            rows.push(QueueRow {
                id,
                index_label: format!("{:02}", index + 1),
                title: track.title.clone(),
                artist: track.display_artist().into(),
                duration: format_duration(track.duration_ms),
                position: index as i64,
                active: Some(index) == current,
            });
        }
        self.state.has_queue = total > 0;
        self.state.queue_count = format!("{} 首", total);
        self.state.queue_page_label = format!("第 {} / {} 页", self.queue_page + 1, pages);
        self.state.queue_has_prev = self.queue_page > 0;
        self.state.queue_has_next = self.queue_page + 1 < pages;
        self.state.queue_rows = rows;
    }

    // -----------------------------------------------------------------------
    // Playback and lyrics
    // -----------------------------------------------------------------------

    fn start_thumb_workers(&mut self) {
        // `Image` views receive generated thumbnails through the in-memory
        // cache URL scheme; install it before any snapshot can reference one.
        thumb_cache::install_served(thumb_root());
        // Reclaim leftovers from previous runs (or from a lowered limit) on a
        // background thread so startup is not blocked by cache maintenance.
        let trim_root = thumb_root();
        let _ = thread::Builder::new()
            .name("lilt-thumb-trim".into())
            .spawn(move || {
                thumb_cache::trim(&trim_root, thumb_cache::limit_bytes());
            });
        let queue = Arc::new(ThumbQueue::default());
        let (tx, rx) = mpsc::channel::<ThumbDone>();
        self.thumb_rx = rx;
        let wake = self.wake.clone();
        for worker in 0..thumb_decode_workers() {
            let queue = Arc::clone(&queue);
            let tx = tx.clone();
            let wake = wake.clone();
            let spawned = thread::Builder::new()
                .name(format!("lilt-thumb-{worker}"))
                .spawn(move || {
                    loop {
                        let job = queue.pop();
                        let _ = generate_cover_thumb(&job.cover, &job.key, job.side);
                        let _ = tx.send(ThumbDone {
                            dedupe_key: job.dedupe_key.clone(),
                        });
                        queue.finish(&job.dedupe_key);
                        if let Some(wake) = &wake {
                            wake();
                        }
                    }
                });
            if spawned.is_err() {
                break;
            }
        }
        self.thumb_queue = Some(queue);
    }

    fn apply_thumb_plan(&mut self, plan: ThumbPlan) {
        self.thumb_scheduled = true;
        let Some(queue) = &self.thumb_queue else {
            return;
        };
        queue.retain(&plan.active);
        for (key, cover, side, priority) in plan.jobs {
            queue.enqueue(key, side, cover, priority);
        }
    }

    fn plan_indices_cover(&self, indices: &[usize], side: u32, priority: u8, plan: &mut ThumbPlan) {
        if let Some(&index) = indices
            .iter()
            .find(|&&index| effective_cover(&self.library[index]).is_some())
        {
            plan.add_track(&self.library[index], side, priority);
        }
    }

    fn refresh_current_local_cover(&mut self) {
        let Some(index) = self.by_id.get(&self.state.current_id).copied() else {
            return;
        };
        let item = &self.library[index];
        let full = original_cover_path(item);
        let cover = display_cover(item, THUMB_DETAIL_SIDE).or_else(|| full.clone());
        if let Some(path) = cover {
            self.state.has_cover = true;
            self.state.cover = cover_media_source(&path);
            self.set_palette_for_cover(Some(&path));
        }
        if let Some(path) = full {
            self.state.has_cover_full = true;
            self.state.cover_full = MediaSource::file(&path);
        } else {
            self.state.has_cover_full = false;
            self.state.cover_full = MediaSource::new("");
        }
    }

    fn add_current_to_thumb_plan(&self, plan: &mut ThumbPlan) {
        if let Some(index) = self.by_id.get(&self.state.current_id).copied() {
            plan.add_track(&self.library[index], THUMB_DETAIL_SIDE, 0);
        }
    }

    fn set_palette_for_cover(&mut self, cover: Option<&Path>) {
        let accent = cover
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| accent_from_image(&bytes))
            .unwrap_or(BRAND_ACCENT);
        self.state.palette = make_palette(accent);
    }

    fn load_current(&mut self) -> Result<(), CommandError> {
        self.load_track(true, true)
    }

    fn load_current_with_playback(&mut self, playing: bool) -> Result<(), CommandError> {
        self.load_track(playing, true)
    }

    fn load_track(&mut self, playing: bool, cancel_online_play: bool) -> Result<(), CommandError> {
        let Some(track) = self.queue.current().cloned() else {
            return Ok(());
        };
        if let Some(index) = self.queue.current_index() {
            self.queue_page = index / QUEUE_PAGE_SIZE;
        }
        match &track.origin {
            TrackOrigin::Local { path } => {
                let path = path.clone();
                self.load_local_track(track, &path, playing, cancel_online_play)
            }
            TrackOrigin::Remote {
                plugin,
                provider,
                item_id,
            } => {
                let song = self.online_song_for_queue_track(&track, plugin, provider, item_id);
                self.refresh_queue_rows();
                self.play_online_song(song, playing, 0)
            }
        }
    }

    /// Resolve a queued remote track to the metadata needed by the Lua
    /// gateway. The queue entry itself only persists the composite id,
    /// provider fields and display metadata, so prefer richer cached sources
    /// when they are available and otherwise rebuild the same shape.
    fn online_song_for_queue_track(
        &self,
        track: &Track,
        plugin_id: &str,
        provider: &str,
        item_id: &str,
    ) -> OnlineSong {
        if let Some(info) = self.online_track_cache.get(&track.id) {
            return info.song.clone();
        }
        if let Some(song) = self
            .persist
            .remote_playlists
            .iter()
            .flat_map(|playlist| playlist.tracks.iter())
            .find(|item| item.id == track.id)
            .map(RemotePlaylistTrack::to_song)
        {
            return song;
        }
        if let Some(song) = self
            .online_songs
            .iter()
            .chain(self.artist_online_songs.iter())
            .chain(self.online_album_songs.iter())
            .find(|song| song.id == track.id)
        {
            return song.clone();
        }
        OnlineSong {
            id: track.id.clone(),
            remote_id: item_id.to_string(),
            plugin_id: plugin_id.to_string(),
            provider: provider.to_string(),
            source_name: self.provider_display_name(plugin_id),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_ms: track.duration_ms,
            cover_url: None,
        }
    }

    fn load_local_track(
        &mut self,
        track: Track,
        path: &str,
        playing: bool,
        cancel_online_play: bool,
    ) -> Result<(), CommandError> {
        // Replaying the same online track must keep its in-flight cover/lyrics
        // worker valid; switching to any other track cancels it.
        let same_online_track =
            track.id == self.state.current_id && self.online_track_cache.contains_key(&track.id);
        if cancel_online_play && !same_online_track {
            self.cancel_active_online_stream();
            self.online_play_generation = self.online_play_generation.wrapping_add(1);
        }
        self.bump_lyric_lookup_generation();
        let Some(audio) = &self.audio else {
            return Err(CommandError::new(
                "no_audio",
                self.audio_error
                    .clone()
                    .unwrap_or_else(|| "没有音频输出".into()),
            ));
        };
        let audio_path = if is_saf_url(path) {
            materialize_document(path)?
        } else {
            PathBuf::from(path)
        };
        let stream_gate = self.stream_gates.get(path).cloned();
        self.base_position_ms = 0;
        self.current_duration_ms = track.duration_ms;
        self.current_play_completed = false;
        let mut lease_added = false;
        if let Some(cache) = &self.stream_cache
            && !self.cache_leases.contains_key(&audio_path)
            && let Some(lease) = cache.acquire_lease_for_path(&audio_path)
        {
            self.cache_leases.insert(audio_path.clone(), lease);
            lease_added = true;
        }
        let loaded = if let Some(gate) = stream_gate {
            if gate.snapshot().complete {
                self.stream_gates.remove(path);
                audio.load(&audio_path, 0)
            } else {
                audio.load_stream(&audio_path, 0, gate)
            }
        } else {
            audio.load(&audio_path, 0)
        };
        if let Err(error) = loaded {
            if lease_added {
                self.cache_leases.remove(&audio_path);
            }
            return Err(CommandError::new("audio_failed", error.to_string()));
        }
        self.current_audio_path = Some(audio_path);
        audio.set_volume(self.volume).ok();
        audio
            .set_paused(!playing)
            .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        self.state.has_current = true;
        self.state.current_id = track.id.clone();
        self.state.current_title = track.title.clone();
        self.state.current_artist = track.display_artist().to_string();
        self.state.current_artist_parts = artist_credit_parts(&self.state.current_artist);
        self.state.current_album = track.display_album().to_string();
        self.state.playing = playing;
        self.state.progress = 0;
        self.state.position_label = "0:00".into();
        self.state.duration_label = format_duration(track.duration_ms);
        self.state.seek_preview_active = false;
        self.seek_preview_candidate = None;
        self.state.seek_preview_label.clear();
        self.state.seek_position = 0.0;
        self.update_seek_visuals(0, false);
        self.state.has_cover = false;
        self.state.cover = MediaSource::new("");
        self.state.has_cover_full = false;
        self.state.cover_full = MediaSource::new("");
        self.state.current_meta.clear();
        self.state.current_source.clear();
        self.state.current_quality.clear();
        self.state.current_online = false;
        self.state.download_note.clear();
        self.current_lyrics.clear();
        self.lyric_cursor = -2;
        self.reset_lyric_follow();
        self.state.lyric_source.clear();
        self.state.lyric_note.clear();
        self.state.lyrics_lookup_busy = false;
        self.state.lyrics_instrumental = false;
        self.state.has_lyrics = false;
        self.state.lyrics.clear();
        self.state.lyric_preview.clear();
        self.state.has_lyrics_translation = false;
        self.state.has_lyrics_romanization = false;
        self.state.current_lyric_id.clear();
        self.state.current_favorite = self.is_favorite_for_track(&track.id);
        let online_info = self.online_track_cache.get(&track.id).cloned();
        let online_quality = online_info
            .as_ref()
            .map(|info| self.online_quality_label_for(&info.song.plugin_id, &info.actual_quality));
        let mut cover_path: Option<PathBuf> = None;
        // Recently played: newest first, distinct, persisted.
        self.persist.recent.retain(|id| id != &track.id);
        self.persist.recent.insert(0, track.id.clone());
        self.persist.recent.truncate(MAX_RECENT);
        self.sync_queue_snapshot(true);
        self.save_persist();
        if self.by_id.contains_key(&track.id) {
            self.recommendation.record_play_start(&track.id, now_secs());
            self.save_recommendation();
        }
        if let Some(index) = self.by_id.get(&track.id).copied() {
            let item = &self.library[index];
            let full_cover = original_cover_path(item);
            let local_cover = display_cover(item, THUMB_DETAIL_SIDE).or_else(|| full_cover.clone());
            if let Some(cover) = local_cover {
                self.state.has_cover = true;
                self.state.cover = cover_media_source(&cover);
                cover_path = Some(cover);
            }
            if let Some(cover) = full_cover {
                self.state.has_cover_full = true;
                self.state.cover_full = MediaSource::file(&cover);
            } else {
                self.state.has_cover_full = false;
                self.state.cover_full = MediaSource::new("");
            }
            if let Some(cover) = effective_cover(item)
                && let Some(key) = cover_hash(cover)
                && !thumb_file_exists(&key, THUMB_DETAIL_SIDE)
                && let Some(queue) = &self.thumb_queue
            {
                queue.enqueue(key, THUMB_DETAIL_SIDE, cover.to_path_buf(), 0);
            }
            self.state.current_meta = item.meta.clone();
            self.current_lyrics = item.lyrics.clone();
            self.state.lyric_source = item.lyric_source.clone();
        }
        if let Some(info) = &online_info {
            if let Some(cover) = &info.cover_path
                && cover.is_file()
            {
                let small = small_cover_for_original(cover);
                self.state.has_cover = true;
                self.state.cover = cover_media_source(&small);
                self.state.has_cover_full = true;
                self.state.cover_full = MediaSource::file(cover);
                cover_path = Some(small);
            }
            if !info.meta.is_empty() {
                self.state.current_meta = info.meta.clone();
            }
            if let Some(lyric) = &info.lyric {
                self.current_lyrics = lyric.lines.clone();
                self.state.lyric_source = lyric.source.clone();
                self.state.lyric_note = lyric.note.clone();
                self.state.lyrics_instrumental = lyric.instrumental && lyric.lines.is_empty();
            } else if !info.lyric_note.is_empty() {
                self.state.lyric_note = info.lyric_note.clone();
            }
        }
        if let Some(info) = &online_info {
            self.state.current_source = info.source_name.clone();
        }
        if let Some(label) = online_quality {
            self.state.current_quality = label;
            self.state.current_online = true;
        } else {
            self.state.current_source = "本地曲库".into();
            self.state.current_quality = "本地文件".into();
        }
        self.state.has_lyrics = !self.current_lyrics.is_empty();
        self.refresh_lyric_flags();
        let is_online_track =
            online_info.is_some() || self.online_songs.iter().any(|song| song.id == track.id);
        let has_online_link = !is_online_track
            && self
                .persist
                .local_online_links
                .get(&track.id)
                .is_some_and(|link| !link.remote_id.trim().is_empty());
        if !is_online_track && self.lua_enabled {
            let cache_key = local_media_cache_key(&track);
            let needs_translation =
                self.state.has_lyrics && !self.state.has_lyrics_translation && has_online_link;
            if !self.state.has_lyrics || needs_translation {
                if !self.lyric_cache.contains_key(&track.id)
                    && let Some(lyric) = load_local_online_lyric(&cache_key)
                {
                    self.lyric_cache.insert(track.id.clone(), lyric);
                }
                if let Some(lyric) = self.lyric_cache.get(&track.id).cloned() {
                    if !self.state.has_lyrics {
                        self.apply_online_lyric(lyric);
                    } else if !self.state.has_lyrics_translation {
                        merge_lyric_translations(&mut self.current_lyrics, &lyric.lines);
                    }
                }
            }
            if !self.state.has_cover
                && let Some(index) = self.by_id.get(&track.id).copied()
            {
                if self.library[index].cover.is_none()
                    && self.library[index].online_cover.is_none()
                    && let Some(path) = local_online_cover_path(&cache_key)
                {
                    self.library[index].online_cover = Some(path);
                }
                if self.library[index].cover.is_none()
                    && let Some(path) = self.library[index]
                        .online_cover
                        .clone()
                        .filter(|path| path.is_file())
                {
                    let small = small_cover_for_original(&path);
                    self.state.has_cover = true;
                    self.state.cover = cover_media_source(&small);
                    self.state.has_cover_full = true;
                    self.state.cover_full = MediaSource::file(&path);
                    cover_path = Some(path);
                }
            }
        }
        self.state.has_lyrics = !self.current_lyrics.is_empty();
        self.refresh_lyric_flags();
        let need_cover = !is_online_track
            && self.lua_enabled
            && !self.state.has_cover
            && self
                .by_id
                .get(&track.id)
                .is_some_and(|index| self.library[*index].cover.is_none());
        let need_lyrics = !is_online_track
            && self.lua_enabled
            && !self.state.has_lyrics
            && !self.state.lyrics_instrumental;
        let need_translation = !is_online_track
            && self.lua_enabled
            && self.state.has_lyrics
            && !self.state.has_lyrics_translation
            && has_online_link;
        if need_cover || need_lyrics || need_translation {
            match self.try_start_local_media_lookup(
                &track,
                need_cover,
                need_lyrics,
                need_translation,
            ) {
                Ok(true) | Err(()) => {}
                Ok(false) => {
                    if need_lyrics {
                        self.state.lyric_note = "本地文件中没有找到逐行歌词。".into();
                    }
                }
            }
        } else if !self.state.has_lyrics && !self.state.lyrics_instrumental {
            if is_online_track {
                if self.state.lyric_note.is_empty() {
                    self.state.lyric_note = "正在获取在线歌词…".into();
                }
                // The online media worker resolves lyrics after audio starts.
                self.state.lyrics_lookup_busy = self.lua_enabled
                    && online_info.as_ref().is_none_or(|info| info.lyric.is_none());
            } else {
                self.state.lyric_note = "本地文件中没有找到逐行歌词。".into();
            }
        }
        self.set_palette_for_cover(cover_path.as_deref());
        self.publish_progress();
        self.sync_lyrics(0);
        self.refresh_queue_rows();
        Ok(())
    }

    fn apply_online_lyric(&mut self, lyric: OnlineLyric) {
        self.current_lyrics = lyric.lines;
        self.lyric_cursor = -2;
        self.state.has_lyrics = !self.current_lyrics.is_empty();
        self.state.lyrics_instrumental = lyric.instrumental && self.current_lyrics.is_empty();
        self.state.lyrics_lookup_busy = false;
        self.refresh_lyric_flags();
        self.state.lyric_source = lyric.source;
        self.state.lyric_note = lyric.note;
    }

    fn local_media_gateways(
        &self,
        track: &Track,
        need_cover: bool,
        need_lyrics: bool,
        need_translation: bool,
    ) -> Vec<LocalMediaGateway> {
        let linked = self.persist.local_online_links.get(&track.id);
        let plugin_ids: Vec<String> = self
            .plugin_runtimes
            .iter()
            .map(|runtime| runtime.manifest().id.clone())
            .collect();
        let order =
            local_media_gateway_order(linked.map(|link| link.plugin_id.as_str()), &plugin_ids);
        let mut gateways = Vec::new();
        for index in order {
            let runtime = &self.plugin_runtimes[index];
            let manifest = runtime.manifest();
            let Some(provider) = manifest
                .provider
                .clone()
                .filter(|provider| !provider.is_empty())
            else {
                continue;
            };
            if manifest.permissions.network.is_empty() {
                continue;
            }
            let capabilities = manifest.normalized_capabilities();
            let has_capability =
                |name: &str| capabilities.iter().any(|capability| capability == name);
            let remote_id = linked
                .filter(|link| link.plugin_id == manifest.id && !link.remote_id.trim().is_empty())
                .map(|link| link.remote_id.clone());
            let search = has_capability("search");
            let lyrics = has_capability("lyrics");
            if local_media_gateway_fit(
                need_cover,
                need_lyrics,
                need_translation,
                search,
                lyrics,
                remote_id.is_some(),
            )
            .is_none()
            {
                continue;
            }
            let plugin_id = manifest.id.clone();
            let plugin_name = self.provider_display_name(&plugin_id);
            let source = runtime.source();
            let options = RuntimeOptions {
                data_dir: Some(data_dir().join("plugin_data").join(&plugin_id)),
                ..RuntimeOptions::default()
            };
            gateways.push(LocalMediaGateway {
                source,
                options,
                provider,
                plugin_name,
                linked_remote_id: remote_id,
                search,
                lyrics,
            });
        }
        gateways
    }

    /// Start a background lookup for a local track missing a cover or lyrics.
    /// Returns `Ok(true)` when a worker was started, `Ok(false)` when no
    /// enabled gateway can provide the missing media, and `Err(())` when the
    /// worker thread could not be spawned (the error note is already set and
    /// the busy flag stays false).
    fn try_start_local_media_lookup(
        &mut self,
        track: &Track,
        need_cover: bool,
        need_lyrics: bool,
        need_translation: bool,
    ) -> Result<bool, ()> {
        if !need_cover && !need_lyrics && !need_translation {
            return Ok(false);
        }
        let gateways = self.local_media_gateways(track, need_cover, need_lyrics, need_translation);
        if gateways.is_empty() {
            return Ok(false);
        }
        let title = track.title.clone();
        let artist = track.display_artist().to_string();
        let album = track.display_album().to_string();
        let duration_ms = track.duration_ms;
        let track_id = track.id.clone();
        let cache_key = local_media_cache_key(track);
        let sidecar_target = if is_saf_url(&self.state.folder) && is_saf_url(&track.id) {
            Some(LyricSidecarTarget::SafTree(self.state.folder.clone()))
        } else if !is_saf_url(&self.state.folder)
            && !is_saf_url(&track.id)
            && !self.state.folder.trim().is_empty()
        {
            let root = PathBuf::from(self.state.folder.trim());
            Path::new(&track.id)
                .starts_with(&root)
                .then_some(LyricSidecarTarget::Folder(root))
        } else {
            None
        };
        let generation = self.lyric_lookup_generation;
        if let Some(token) = self.local_media_cancel.take() {
            token.cancel();
        }
        let cancel = CancelToken::new();
        self.local_media_cancel = Some(cancel.clone());
        let tx = self.lyric_tx.clone();
        let wake = self.wake.clone();
        let wants_lyric_error = need_lyrics || need_translation;
        let job = LocalMediaJob {
            generation,
            track_id,
            title,
            artist,
            album,
            duration_ms,
            need_cover,
            need_lyrics,
            need_translation,
            cache_key: Some(cache_key),
            sidecar_target,
            gateways,
            cancel,
            wants_lyric_error,
        };
        let spawned = if self.local_media_flight.submit(job) {
            let flight = Arc::clone(&self.local_media_flight);
            thread::Builder::new()
                .name("lilt-local-media".into())
                .spawn(move || run_local_media_flight(flight, tx, wake))
                .map(|_| ())
        } else {
            // The single runner picks the newest pending job after cancelling
            // the old one at its next checkpoint.
            Ok(())
        };
        match spawned {
            Ok(_) => {
                self.state.lyrics_lookup_busy = need_lyrics || need_translation;
                if need_translation {
                    self.state.lyric_note = "本地歌词缺少翻译，正在查找在线翻译…".into();
                } else if need_lyrics {
                    self.state.lyric_note = "本地文件中没有逐行歌词，正在查找在线歌词…".into();
                }
            }
            Err(error) => {
                if need_translation {
                    self.state.lyric_note =
                        format!("本地歌词缺少翻译，在线翻译查找未能启动：{error}");
                } else if need_lyrics {
                    self.state.lyric_note =
                        format!("本地文件中没有逐行歌词，在线歌词查找未能启动：{error}");
                }
                self.state.lyrics_lookup_busy = false;
                return Err(());
            }
        }
        Ok(true)
    }

    fn publish_progress(&mut self) -> u64 {
        let Some(audio) = &self.audio else {
            return self.base_position_ms;
        };
        let snapshot = audio.snapshot();
        let delta = snapshot.position_ms;
        let upper = self.current_duration_ms.max(delta);
        let position = (self.base_position_ms + delta).min(upper);
        let permille = if self.current_duration_ms > 0 {
            ((position.min(self.current_duration_ms) as i128 * 1000)
                / self.current_duration_ms as i128) as i64
        } else {
            0
        };
        self.state.playing = self.state.has_current && !snapshot.paused;
        if self.state.seek_preview_active {
            // Keep the dragged position on screen until `seek` commits it.
            return position;
        }
        self.state.progress = permille.clamp(0, 1000);
        self.state.seek_position = permille.clamp(0, 1000) as f64;
        self.state.position_label = format_duration(position);
        self.seek_preview_candidate = None;
        self.update_seek_visuals(permille.clamp(0, 1000), false);
        position
    }

    fn current_buffered_permille(&self) -> i64 {
        let Some(path) = &self.current_audio_path else {
            return 1000;
        };
        let key = path.to_string_lossy();
        let Some(gate) = self.stream_gates.get(key.as_ref()) else {
            return 1000;
        };
        let status = gate.snapshot();
        if status.complete {
            return 1000;
        }
        if status.total_bytes == 0 {
            return 0;
        }
        ((status.downloaded.min(status.total_bytes) as u128 * 1000) / status.total_bytes as u128)
            as i64
    }

    fn apply_seek_preview(&mut self, permille: i64) {
        let position =
            (permille.clamp(0, 1000) as i128 * self.current_duration_ms as i128 / 1000) as u64;
        self.state.seek_preview_label = format_duration(position);
        self.update_seek_visuals(permille, true);
    }

    /// Fill the custom seek bar's three states: played, cached-but-unplayed,
    /// and the background that remains uncached. Coordinates are thousandths
    /// of the bar, so the UI can scale the same values to any width.
    fn update_seek_visuals(&mut self, permille: i64, active: bool) {
        let played = permille.clamp(0, 1000);
        let buffered = self.current_buffered_permille();
        let buffered_extra = (buffered - played).max(0);
        let (thumb_width, thumb_height) = if active { (36, 80) } else { (28, 64) };
        let thumb_y = (80 - thumb_height) / 2;
        let thumb_x = (played - thumb_width / 2).clamp(0, 1000 - thumb_width);
        self.state.seek_played_width = played;
        self.state.seek_buffered_width = buffered_extra;
        self.state.seek_thumb_x = thumb_x;
        self.state.seek_thumb_y = thumb_y;
        self.state.seek_thumb_width = thumb_width;
        self.state.seek_thumb_height = thumb_height;
    }

    fn sync_lyrics(&mut self, position_ms: u64) {
        self.sync_lyrics_inner(position_ms, false);
    }

    fn sync_lyrics_forced(&mut self, position_ms: u64) {
        self.sync_lyrics_inner(position_ms, true);
    }

    pub(crate) const LYRIC_FOLLOW_RESUME_DELAY: Duration = Duration::from_secs(3);

    fn reset_lyric_follow(&mut self) {
        self.lyric_follow_paused = false;
        self.lyric_follow_resume_at = None;
    }

    fn center_current_lyric(&mut self) {
        self.reset_lyric_follow();
        if self.state.has_lyrics && !self.state.current_lyric_id.is_empty() {
            self.state.lyric_scroll_tick = self.state.lyric_scroll_tick.saturating_add(1);
        }
    }

    fn expire_lyric_follow_pause(&mut self) {
        if self
            .lyric_follow_resume_at
            .is_some_and(|at| Instant::now() >= at)
        {
            self.lyric_follow_resume_at = None;
            self.lyric_follow_paused = false;
            if self.state.has_lyrics && !self.state.current_lyric_id.is_empty() {
                self.state.lyric_scroll_tick = self.state.lyric_scroll_tick.saturating_add(1);
            }
        }
    }

    fn sync_lyrics_inner(&mut self, position_ms: u64, force: bool) {
        if self.current_lyrics.is_empty() {
            if !self.state.current_lyric_id.is_empty()
                || !self.state.lyrics.is_empty()
                || !self.state.lyric_preview.is_empty()
                || self.state.has_lyrics_translation
                || self.state.has_lyrics_romanization
            {
                self.state.current_lyric_id.clear();
                self.state.lyrics.clear();
                self.state.lyric_preview.clear();
                self.state.has_lyrics_translation = false;
                self.state.has_lyrics_romanization = false;
                self.lyric_cursor = -1;
            }
            return;
        }
        let mut active: Option<usize> = None;
        for (i, line) in self.current_lyrics.iter().enumerate() {
            if line.time_ms <= position_ms + 300 {
                active = Some(i);
            } else {
                break;
            }
        }
        let cursor = active.map(|i| i as i64).unwrap_or(-1);
        let active_id = active.map(|i| format!("line-{i}")).unwrap_or_default();
        let active_changed = cursor != self.lyric_cursor
            || active_id != self.state.current_lyric_id
            || self.state.lyrics.is_empty();
        if !active_changed && !force {
            return;
        }
        self.lyric_cursor = cursor;
        if active_changed {
            self.state.current_lyric_id = active_id;
            if !self.lyric_follow_paused {
                self.state.lyric_scroll_tick = self.state.lyric_scroll_tick.saturating_add(1);
            }
        }
        if active_changed || force {
            self.lyric_clock_ms = position_ms;
            self.lyric_since_unix = if self.state.playing {
                now_secs_f64()
            } else {
                0.0
            };
        }
        let duration = self.current_duration_ms;
        let lit_clock = self.lyric_clock_ms as f64 / 1000.0;
        let lit_since = self.lyric_since_unix;
        let mut rows = Vec::with_capacity(self.current_lyrics.len());
        for (i, line) in self.current_lyrics.iter().enumerate() {
            let is_active = Some(i) == active;
            let distance = match active {
                Some(active_index) => i as i64 - active_index as i64,
                None if i == 0 => 1,
                None => 2,
            };
            let lit_path = if is_active {
                self.lyric_lit_path(i)
            } else {
                String::new()
            };
            rows.push(LyricLine {
                id: format!("line-{i}"),
                text: line.text.clone(),
                translation: line.translation.clone().unwrap_or_default(),
                romanization: line.romanization.clone().unwrap_or_default(),
                active: is_active,
                distance,
                progress: lyric_permille(line.time_ms, duration),
                lit: if is_active { 0.0 } else { -1.0 },
                lit_path,
                lit_clock: if is_active { lit_clock } else { 0.0 },
                lit_since: if is_active { lit_since } else { 0.0 },
            });
        }
        let preview_start = active.unwrap_or(0);
        let preview = rows
            .iter()
            .skip(preview_start)
            .take(4)
            .enumerate()
            .map(|(offset, row)| {
                let mut row = row.clone();
                row.id = format!("preview-{offset}");
                row.active = offset == 0;
                row.distance = offset as i64;
                row
            })
            .collect();
        self.state.lyrics = rows;
        self.state.lyric_preview = preview;
        self.refresh_lyric_flags();
    }

    fn refresh_lyric_flags(&mut self) {
        self.state.has_lyrics_translation = self
            .current_lyrics
            .iter()
            .any(|line| !line.translation.as_deref().unwrap_or("").trim().is_empty());
        self.state.has_lyrics_romanization = self
            .current_lyrics
            .iter()
            .any(|line| !line.romanization.as_deref().unwrap_or("").trim().is_empty());
    }

    fn lyric_lit_path(&self, index: usize) -> String {
        let Some(line) = self.current_lyrics.get(index) else {
            return String::new();
        };
        let total_chars = line.text.chars().count() as f64;
        if total_chars <= 0.0 {
            return String::new();
        }
        let line_start_ms = line.time_ms;
        let mut line_end_ms = line.end_ms;
        if line_end_ms <= line_start_ms {
            line_end_ms = self
                .current_lyrics
                .get(index + 1)
                .map(|next| next.time_ms)
                .filter(|&next| next > line_start_ms)
                .unwrap_or(line_start_ms.saturating_add(5_000));
        }
        let mut points: Vec<(f64, f64)> = Vec::new();
        let mut push = |time: f64, chars: f64| {
            if let Some(last) = points.last() {
                if time <= last.0 && chars <= last.1 {
                    return;
                }
                if chars < last.1 {
                    return;
                }
                let time = if time <= last.0 { last.0 + 0.001 } else { time };
                points.push((time, chars));
            } else {
                points.push((time, chars));
            }
        };
        if !line.words.is_empty() {
            push(line_start_ms as f64 / 1000.0, 0.0);
            let mut chars = 0usize;
            for word in &line.words {
                let start_c = (chars as f64).min(total_chars);
                chars = chars.saturating_add(word.text.chars().count());
                let end_c = (chars as f64).min(total_chars);
                let word_start = word.start_ms.max(line_start_ms) as f64 / 1000.0;
                let word_end = (word.end_ms.max(word.start_ms.saturating_add(1)) as f64 / 1000.0)
                    .max(word_start + 0.01);
                push(word_start, start_c);
                push(word_end, end_c);
            }
            drop(push);
            let last_time = points.last().map(|point| point.0).unwrap_or(0.0);
            let end_time = (line_end_ms as f64 / 1000.0).max(last_time + 0.01);
            points.push((end_time, total_chars));
        } else {
            points.push((line_start_ms as f64 / 1000.0, 0.0));
            points.push((
                line_end_ms.max(line_start_ms.saturating_add(100)) as f64 / 1000.0,
                total_chars,
            ));
        }
        points
            .iter()
            .map(|(time, chars)| format!("{time:.3} {chars:.0}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    // -----------------------------------------------------------------------
    // Plugins (beta: loading and listing only)
    // -----------------------------------------------------------------------

    fn clear_online_results(&mut self) {
        self.cancel_online_lookups();
        self.online_search_generation = self.online_search_generation.wrapping_add(1);
        self.online_search_keyword.clear();
        self.online_search_parts.clear();
        self.online_songs.clear();
        self.state.online_tracks.clear();
        self.state.has_online_tracks = false;
        self.state.online_search_status = "尚未搜索在线来源。".into();
        // Artist and online-album results share the enabled gateway set, so
        // they become stale together with the search results.
        self.artist_online_generation = self.artist_online_generation.wrapping_add(1);
        self.artist_online_requested.clear();
        self.artist_online_failed = false;
        self.artist_online_songs.clear();
        self.artist_online_albums.clear();
        self.state.artist_online_tracks.clear();
        self.state.has_artist_online_tracks = false;
        self.state.artist_online_albums.clear();
        self.state.has_artist_online_albums = false;
        self.state.artist_online_status.clear();
        self.state.artist_cover = MediaSource::new("");
        self.state.has_artist_cover = false;
        self.online_album_generation = self.online_album_generation.wrapping_add(1);
        self.online_album_requested.clear();
        self.online_album_failed = false;
        self.online_album_songs.clear();
        self.state.detail_online_tracks.clear();
        self.state.has_detail_online_tracks = false;
        self.state.detail_is_online = false;
        self.state.detail_online_status.clear();
    }

    /// Cancel every in-flight online lookup (search, artist catalog, album
    /// tracks). Old workers stop at their next cancellation point instead of
    /// paging, retrying and downloading covers only to have results dropped.
    fn cancel_online_lookups(&mut self) {
        for token in [
            self.online_search_cancel.take(),
            self.artist_online_cancel.take(),
            self.online_album_cancel.take(),
        ]
        .into_iter()
        .flatten()
        {
            token.cancel();
        }
    }

    /// Advance the local lyric/cover lookup generation and cancel the
    /// previous worker so it stops paging and downloading for an old track.
    fn bump_lyric_lookup_generation(&mut self) {
        self.lyric_lookup_generation = self.lyric_lookup_generation.wrapping_add(1);
        if let Some(token) = self.local_media_cancel.take() {
            token.cancel();
        }
    }

    /// End an in-flight lyric lookup after its worker was invalidated (Lua was
    /// disabled or plugins were reloaded). Only the current busy flag is
    /// touched, so a newer lookup is never cleared by an older invalidation.
    fn invalidate_lyrics_lookup_state(&mut self, note: &str) {
        if self.state.lyrics_lookup_busy {
            self.state.lyrics_lookup_busy = false;
            self.state.lyric_note = note.to_string();
        }
    }

    /// Start (once per artist) the background online lookup for the artist
    /// currently shown on the artist page.
    fn ensure_artist_online(&mut self, artist: &str) {
        let artist = artist.trim();
        if artist.is_empty() || self.artist_online_requested == artist {
            return;
        }
        self.artist_online_generation = self.artist_online_generation.wrapping_add(1);
        if let Some(token) = self.artist_online_cancel.take() {
            token.cancel();
        }
        self.artist_online_requested = artist.to_string();
        self.artist_online_failed = false;
        self.artist_online_songs.clear();
        self.artist_online_albums.clear();
        self.state.artist_online_tracks.clear();
        self.state.has_artist_online_tracks = false;
        self.state.artist_online_albums.clear();
        self.state.has_artist_online_albums = false;
        self.state.artist_cover = MediaSource::new("");
        self.state.has_artist_cover = false;
        if !self.lua_enabled {
            self.state.artist_online_status = "Lua 插件已关闭，仅显示本地曲库。".into();
            return;
        }
        let gateways = self.search_gateways();
        if gateways.is_empty() {
            self.state.artist_online_status = "未找到可用的在线插件。".into();
            return;
        }
        let generation = self.artist_online_generation;
        let artist = artist.to_string();
        let mut link_hints: Vec<ArtistLinkHint> = Vec::new();
        for item in &self.library {
            if !artist_credit_matches(&artist, item.track.display_artist()) {
                continue;
            }
            let Some(link) = self.persist.local_online_links.get(&item.track.id) else {
                continue;
            };
            if link.remote_id.trim().is_empty() {
                continue;
            }
            let hint = ArtistLinkHint {
                plugin_id: link.plugin_id.clone(),
                remote_id: link.remote_id.clone(),
            };
            if link_hints.contains(&hint) {
                continue;
            }
            link_hints.push(hint);
            if link_hints.len() >= ARTIST_LINK_HINTS_MAX {
                break;
            }
        }
        self.state.artist_online_status = "正在加载在线来源…".into();
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let cancel = CancelToken::new();
        self.artist_online_cancel = Some(cancel.clone());
        let job = ArtistJob {
            generation,
            artist,
            gateways,
            link_hints,
            cancel,
        };
        let spawned = if self.artist_flight.submit(job) {
            let flight = Arc::clone(&self.artist_flight);
            thread::Builder::new()
                .name("lilt-artist-online".into())
                .spawn(move || run_artist_flight(flight, tx, wake))
                .map(|_| ())
        } else {
            Ok(())
        };
        if let Err(error) = spawned {
            self.artist_flight.reset_after_spawn_failure();
            self.state.artist_online_status = format!("在线来源加载未能启动：{error}");
            self.artist_online_failed = true;
        }
    }

    fn apply_artist_online(&mut self, outcome: ArtistOnlineOutcome) {
        self.artist_online_failed = outcome.songs.is_empty()
            && outcome.albums.is_empty()
            && (outcome.providers == 0 || !outcome.problems.is_empty());
        self.state.artist_online_status = artist_online_status_text(&outcome);
        if let Some(path) = outcome.avatar.as_ref() {
            self.state.artist_cover = cover_media_source(path);
            self.state.has_artist_cover = true;
        }
        self.artist_online_songs = outcome.songs;
        self.artist_online_albums = outcome.albums;
        self.state.artist_online_tracks = online_track_rows(&self.artist_online_songs);
        self.state.has_artist_online_tracks = !self.state.artist_online_tracks.is_empty();
        self.state.artist_online_albums = self
            .artist_online_albums
            .iter()
            .map(online_album_card)
            .collect();
        self.state.has_artist_online_albums = !self.state.artist_online_albums.is_empty();
        if self.state.page == Page::Artist {
            self.rebuild_view();
        }
    }

    /// Start fetching the songs of the online album selected in album detail.
    fn ensure_online_album_songs(&mut self, album: &OnlineArtistAlbum) {
        if self.online_album_requested == album.id {
            return;
        }
        self.online_album_generation = self.online_album_generation.wrapping_add(1);
        if let Some(token) = self.online_album_cancel.take() {
            token.cancel();
        }
        self.online_album_requested = album.id.clone();
        self.online_album_failed = false;
        self.online_album_songs.clear();
        self.state.detail_online_tracks.clear();
        self.state.has_detail_online_tracks = false;
        if !self.lua_enabled {
            self.state.detail_online_status = "Lua 插件已关闭，无法加载在线专辑。".into();
            return;
        }
        let Some(index) = self
            .plugin_runtimes
            .iter()
            .position(|runtime| runtime.manifest().id == album.plugin_id)
        else {
            self.state.detail_online_status =
                format!("未找到可用的{} Lua 插件。", album.source_name);
            return;
        };
        let Some(gateway) = self.gateway_at(index) else {
            self.state.detail_online_status =
                format!("未找到可用的{} Lua 插件。", album.source_name);
            return;
        };
        let generation = self.online_album_generation;
        let album_id = album.id.clone();
        if album.remote_id.is_empty() {
            // The current online song only carries the album title and artist.
            // Resolve the remote album through its own gateway, then fetch its
            // tracks in the same worker.
            self.state.detail_online_status = "正在加载在线专辑…".into();
            let placeholder = album.clone();
            let tx = self.online_task_tx.clone();
            let wake = self.wake.clone();
            let cancel = CancelToken::new();
            self.online_album_cancel = Some(cancel.clone());
            let cover_gateway = gateway.clone();
            let spawned = thread::Builder::new()
                .name("lilt-online-album-lookup".into())
                .spawn(move || {
                    let lookup = catch_worker_panic(|| {
                        run_online_album_lookup_worker(gateway, placeholder, &cancel)
                    });
                    match lookup {
                        Ok(Ok((album, songs))) => {
                            if cancel.is_cancelled() {
                                return;
                            }
                            let _ = tx.send(OnlineTaskResult::AlbumLookup {
                                generation,
                                album_id: album_id.clone(),
                                outcome: Ok((album.clone(), songs)),
                            });
                            if let Some(wake) = &wake {
                                wake();
                            }
                            // The tracks are already shown; the cover is a
                            // separate phase so a slow cover never delays them.
                            if !cancel.is_cancelled()
                                && let Some(path) =
                                    download_online_album_cover(&cover_gateway, &album, &cancel)
                            {
                                let _ = tx.send(OnlineTaskResult::AlbumCover {
                                    generation,
                                    album_id,
                                    cover_path: path,
                                });
                                if let Some(wake) = &wake {
                                    wake();
                                }
                            }
                        }
                        Ok(Err(error)) => {
                            if cancel.is_cancelled() {
                                return;
                            }
                            let _ = tx.send(OnlineTaskResult::AlbumLookup {
                                generation,
                                album_id,
                                outcome: Err(error),
                            });
                            if let Some(wake) = &wake {
                                wake();
                            }
                        }
                        Err(()) => {
                            if cancel.is_cancelled() {
                                return;
                            }
                            let _ = tx.send(OnlineTaskResult::AlbumLookup {
                                generation,
                                album_id,
                                outcome: Err("在线专辑解析后台任务异常终止".into()),
                            });
                            if let Some(wake) = &wake {
                                wake();
                            }
                        }
                    }
                });
            if let Err(error) = spawned {
                self.online_album_cancel = None;
                self.state.detail_online_status = format!("在线专辑加载未能启动：{error}");
                self.online_album_failed = true;
            }
            return;
        }
        let remote_id = album.remote_id.clone();
        self.state.detail_online_status = "正在加载在线专辑…".into();
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let cancel = CancelToken::new();
        self.online_album_cancel = Some(cancel.clone());
        let spawned = thread::Builder::new()
            .name("lilt-online-album".into())
            .spawn(move || {
                let outcome =
                    catch_worker_panic(|| run_album_songs_worker(gateway, remote_id, &cancel))
                        .unwrap_or_else(|()| Err("在线专辑曲目后台任务异常终止".into()));
                if cancel.is_cancelled() {
                    return;
                }
                let _ = tx.send(OnlineTaskResult::AlbumSongs {
                    generation,
                    album_id,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            self.online_album_cancel = None;
            self.state.detail_online_status = format!("在线专辑加载未能启动：{error}");
            self.online_album_failed = true;
        }
    }

    fn apply_online_album_songs(
        &mut self,
        album_id: &str,
        outcome: Result<Vec<OnlineSong>, String>,
    ) {
        if self.online_album_requested != album_id {
            return;
        }
        match outcome {
            Ok(songs) => {
                self.online_album_failed = false;
                let count = songs.len();
                self.online_album_songs = songs;
                self.state.detail_online_tracks = online_track_rows(&self.online_album_songs);
                self.state.has_detail_online_tracks = !self.state.detail_online_tracks.is_empty();
                self.state.detail_online_status = if count == 0 {
                    "在线专辑没有可显示的曲目".into()
                } else {
                    format!("在线专辑 · {count} 首 · 点击播放（在线缓存）")
                };
            }
            Err(error) => {
                self.online_album_failed = true;
                self.online_album_songs.clear();
                self.state.detail_online_tracks.clear();
                self.state.has_detail_online_tracks = false;
                self.state.detail_online_status = format!("在线专辑加载失败：{error}");
            }
        }
        if self.state.page == Page::Album {
            self.rebuild_view();
        }
    }

    fn apply_online_album_lookup(
        &mut self,
        album_id: &str,
        outcome: Result<(OnlineArtistAlbum, Vec<OnlineSong>), String>,
    ) {
        if self.online_album_requested != album_id
            || self
                .online_album_info
                .as_ref()
                .is_none_or(|album| album.id != album_id)
        {
            return;
        }
        match outcome {
            Ok((mut album, songs)) => {
                self.online_album_failed = false;
                album.id = album_id.to_string();
                self.online_album_info = Some(album);
                self.apply_online_album_songs(album_id, Ok(songs));
            }
            Err(error) => {
                self.online_album_failed = true;
                self.online_album_songs.clear();
                self.state.detail_online_tracks.clear();
                self.state.has_detail_online_tracks = false;
                self.state.detail_online_status = format!("在线专辑加载失败：{error}");
                if self.state.page == Page::Album {
                    self.rebuild_view();
                }
            }
        }
    }

    /// Backfill the cover of an online album after its tracks were already
    /// shown. The cover phase runs separately so a slow or failed cover
    /// request never blocks the track list.
    fn apply_online_album_cover(&mut self, album_id: &str, cover_path: PathBuf) {
        let mut changed = false;
        for album in &mut self.artist_online_albums {
            if album.id == album_id && album.cover_path.is_none() {
                album.cover_path = Some(cover_path.clone());
                changed = true;
            }
        }
        if let Some(info) = self
            .online_album_info
            .as_mut()
            .filter(|info| info.id == album_id)
        {
            info.cover_path = Some(cover_path.clone());
        }
        if self.state.page == Page::Album && self.state.detail_id == album_id {
            self.state.detail_cover = cover_media_source(&cover_path);
            self.state.detail_has_cover = true;
        }
        if changed {
            self.state.artist_online_albums = self
                .artist_online_albums
                .iter()
                .map(online_album_card)
                .collect();
            self.state.has_artist_online_albums = !self.state.artist_online_albums.is_empty();
            if self.state.page == Page::Artist {
                self.rebuild_view();
            }
        }
    }

    fn hydrate_local_online_covers(&mut self) {
        if !self.lua_enabled {
            return;
        }
        for item in &mut self.library {
            if item.cover.is_none() && item.online_cover.is_none() {
                let key = local_media_cache_key(&item.track);
                if let Some(path) = local_online_cover_path(&key) {
                    item.online_cover = Some(path);
                }
            }
        }
    }

    /// Hide online-completed covers and lyrics for local tracks when Lua
    /// plugins are switched off (the disk cache stays for later re-enable).
    fn hide_online_local_media(&mut self) {
        for item in &mut self.library {
            item.online_cover = None;
        }
        self.lyric_cache.clear();
        if !self.state.has_current || self.state.current_online {
            return;
        }
        self.state.lyrics_lookup_busy = false;
        if !self.state.has_lyrics {
            self.state.lyrics_instrumental = false;
        }
        let current_id = self.state.current_id.clone();
        if let Some(index) = self.by_id.get(&current_id).copied() {
            let item = &self.library[index];
            if item.cover.is_none() {
                self.state.has_cover = false;
                self.state.cover = MediaSource::new("");
                self.state.has_cover_full = false;
                self.state.cover_full = MediaSource::new("");
                self.set_palette_for_cover(None);
            }
        }
        if self.state.has_lyrics && self.state.lyric_source.starts_with("在线来源") {
            self.current_lyrics.clear();
            self.lyric_cursor = -2;
            self.state.lyrics.clear();
            self.state.lyric_preview.clear();
            self.state.has_lyrics = false;
            self.state.has_lyrics_translation = false;
            self.state.has_lyrics_romanization = false;
            self.state.lyric_source.clear();
            self.state.current_lyric_id.clear();
            self.state.lyric_note = "本地文件中没有找到逐行歌词。".into();
            self.state.lyrics_instrumental = false;
        }
    }

    fn searchable_gateway_indexes(&self) -> Vec<usize> {
        self.plugin_runtimes
            .iter()
            .enumerate()
            .filter_map(|(index, runtime)| {
                let manifest = runtime.manifest();
                let has_provider = manifest.provider.as_deref().is_some_and(|p| !p.is_empty());
                let can_search = manifest
                    .normalized_capabilities()
                    .iter()
                    .any(|capability| capability == "search");
                (has_provider && can_search).then_some(index)
            })
            .collect()
    }

    fn clear_online_account(&mut self) {
        self.online_session_generation = self.online_session_generation.wrapping_add(1);
        self.state.online_logged_in = false;
        self.state.online_account.clear();
    }

    fn gateway_at(&self, index: usize) -> Option<OnlineGateway> {
        let runtime = self.plugin_runtimes.get(index)?;
        let manifest = runtime.manifest();
        Some(OnlineGateway {
            plugin_id: manifest.id.clone(),
            provider: manifest.provider.clone().unwrap_or_default(),
            plugin_name: manifest.name.clone(),
            source: runtime.source(),
            options: RuntimeOptions {
                data_dir: Some(data_dir().join("plugin_data").join(&manifest.id)),
                ..RuntimeOptions::default()
            },
        })
    }

    fn search_gateways(&self) -> Vec<OnlineGateway> {
        self.searchable_gateway_indexes()
            .into_iter()
            .filter_map(|index| self.gateway_at(index))
            .collect()
    }

    fn gateway_with_provider_index(&self) -> Option<usize> {
        self.plugin_runtimes.iter().position(|runtime| {
            runtime
                .manifest()
                .provider
                .as_deref()
                .is_some_and(|provider| !provider.is_empty())
        })
    }

    fn any_gateway_declares_auth(&self) -> bool {
        self.plugin_runtimes.iter().any(|runtime| {
            let manifest = runtime.manifest();
            manifest
                .provider
                .as_deref()
                .is_some_and(|provider| !provider.is_empty())
                && self
                    .plugin_provider_info
                    .get(&manifest.id)
                    .is_some_and(|info| !info.auth.is_empty())
        })
    }

    fn gateway_display_name(&self, index: usize) -> String {
        let manifest = self.plugin_runtimes[index].manifest();
        self.plugin_provider_info
            .get(&manifest.id)
            .map(|info| info.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| manifest.name.clone())
    }

    fn gateway_supports_auth_at(&self, index: usize, method: &str) -> bool {
        let Some(runtime) = self.plugin_runtimes.get(index) else {
            return false;
        };
        let manifest = runtime.manifest();
        if manifest
            .provider
            .as_deref()
            .is_none_or(|provider| provider.is_empty())
        {
            return false;
        }
        let auth = self
            .plugin_provider_info
            .get(&manifest.id)
            .map(|info| info.auth.as_slice())
            .unwrap_or(&[]);
        if auth.is_empty() {
            // Legacy descriptors that declare no auth methods are treated like
            // a single unknown gateway, preserving the old fallback behavior.
            return !self.any_gateway_declares_auth();
        }
        auth.iter().any(|item| item.eq_ignore_ascii_case(method))
    }

    fn gateway_login_capable(&self, index: usize) -> bool {
        let Some(runtime) = self.plugin_runtimes.get(index) else {
            return false;
        };
        let manifest = runtime.manifest();
        if manifest
            .provider
            .as_deref()
            .is_none_or(|provider| provider.is_empty())
        {
            return false;
        }
        let auth = self
            .plugin_provider_info
            .get(&manifest.id)
            .map(|info| info.auth.as_slice())
            .unwrap_or(&[]);
        if auth.is_empty() {
            return !self.any_gateway_declares_auth();
        }
        // Any declared sign-in method (including future ones) makes a gateway
        // selectable; exportCookie is a capability flag, not a sign-in flow.
        auth.iter()
            .any(|method| !method.eq_ignore_ascii_case("exportCookie"))
    }

    fn account_gateway_candidates(&self) -> Vec<usize> {
        let mut candidates = Vec::new();
        for index in 0..self.plugin_runtimes.len() {
            let manifest = self.plugin_runtimes[index].manifest();
            if manifest
                .provider
                .as_deref()
                .is_some_and(|provider| !provider.is_empty())
                && self.gateway_login_capable(index)
            {
                candidates.push(index);
            }
        }
        candidates
    }

    fn account_gateway_index(&self) -> Option<usize> {
        if let Some(selected) = self.persist.account_gateway.as_deref()
            && let Some(index) = self
                .plugin_runtimes
                .iter()
                .position(|runtime| runtime.manifest().id == selected)
            && self.gateway_login_capable(index)
        {
            return Some(index);
        }
        let candidates = self.account_gateway_candidates();
        candidates
            .iter()
            .copied()
            .find(|&index| self.gateway_supports_auth_at(index, "cookie"))
            .or_else(|| {
                candidates
                    .iter()
                    .copied()
                    .find(|&index| self.gateway_supports_auth_at(index, "qr"))
            })
            .or_else(|| candidates.first().copied())
            .or_else(|| self.gateway_with_provider_index())
    }

    fn account_gateway_supports(&self, method: &str) -> bool {
        self.account_gateway_index()
            .is_some_and(|index| self.gateway_supports_auth_at(index, method))
    }

    fn refresh_online_provider_name(&mut self) {
        let active = self.account_gateway_index();
        let mut rows = Vec::new();
        for index in self.account_gateway_candidates() {
            let manifest = self.plugin_runtimes[index].manifest();
            rows.push(AccountGatewayRow {
                id: manifest.id.clone(),
                name: self.gateway_display_name(index),
                provider: manifest.provider.clone().unwrap_or_default(),
                qr_supported: self.gateway_supports_auth_at(index, "qr"),
                cookie_supported: self.gateway_supports_auth_at(index, "cookie"),
                selected: active == Some(index),
            });
        }
        self.state.show_account_gateway_picker = rows.len() > 1;
        self.state.account_gateways = rows;
        let index = active.or_else(|| self.searchable_gateway_indexes().into_iter().next());
        let name = index
            .map(|index| self.gateway_display_name(index))
            .unwrap_or_default();
        self.state.online_provider = name;
        self.state.online_qr_supported =
            active.is_some_and(|index| self.gateway_supports_auth_at(index, "qr"));
        self.state.online_cookie_supported =
            active.is_some_and(|index| self.gateway_supports_auth_at(index, "cookie"));
    }

    fn online_source_name(song: &OnlineSong) -> String {
        let name = song.source_name.trim();
        if name.is_empty() {
            song.provider.clone()
        } else {
            name.to_string()
        }
    }

    fn online_quality_label_for(&self, plugin_id: &str, key: &str) -> String {
        self.plugin_provider_info
            .get(plugin_id)
            .and_then(|info| info.quality_labels.get(key))
            .cloned()
            .unwrap_or_else(|| online_quality_label(key).to_string())
    }

    fn refresh_online_session(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            self.clear_online_account();
            return Ok(());
        }
        let Some(index) = self.account_gateway_index() else {
            self.clear_online_account();
            return Ok(());
        };
        let Some(gateway) = self.gateway_at(index) else {
            self.clear_online_account();
            return Ok(());
        };
        self.online_session_generation = self.online_session_generation.wrapping_add(1);
        let generation = self.online_session_generation;
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let OnlineGateway {
            source, options, ..
        } = gateway;
        let spawned = thread::Builder::new()
            .name("lilt-online-session".into())
            .spawn(move || {
                let outcome = online_session_worker(&source, options);
                let _ = tx.send(OnlineTaskResult::Session {
                    generation,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            return Err(CommandError::new(
                "online_session_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        Ok(())
    }

    fn online_login(&mut self, cookie: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件并安装在线音乐插件",
            ));
        }
        if cookie.trim().is_empty() {
            return Err(CommandError::new("empty_cookie", "请先粘贴 Cookie"));
        }
        let Some(index) = self.account_gateway_index() else {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到可用的在线音乐 Lua 插件",
            ));
        };
        if !self.gateway_supports_auth_at(index, "cookie") {
            return Err(CommandError::new(
                "plugin_auth_unsupported",
                "当前登录平台不支持 Cookie 登录",
            ));
        }
        let Some(gateway) = self.gateway_at(index) else {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到可用的在线音乐 Lua 插件",
            ));
        };
        self.online_session_generation = self.online_session_generation.wrapping_add(1);
        let generation = self.online_session_generation;
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let OnlineGateway {
            source, options, ..
        } = gateway;
        let spawned = thread::Builder::new()
            .name("lilt-online-login".into())
            .spawn(move || {
                let outcome = online_login_worker(&source, options, &cookie);
                let _ = tx.send(OnlineTaskResult::Login {
                    generation,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            return Err(CommandError::new(
                "online_login_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        self.state.feedback = "正在登录在线音乐账号…".into();
        Ok(())
    }

    fn select_online_gateway(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件并安装在线音乐插件",
            ));
        }
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err(CommandError::new("plugin_id_missing", "缺少插件 ID"));
        }
        let Some(index) = self
            .plugin_runtimes
            .iter()
            .position(|runtime| runtime.manifest().id == id)
        else {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到这个在线音乐插件",
            ));
        };
        if !self.gateway_login_capable(index) {
            return Err(CommandError::new(
                "plugin_auth_unsupported",
                "这个插件没有声明可用的登录方式",
            ));
        }
        let already_selected = self.persist.account_gateway.as_deref() == Some(id.as_str())
            && self.account_gateway_index() == Some(index);
        if already_selected {
            return Ok(());
        }
        self.persist.account_gateway = Some(id);
        self.save_persist();
        self.cancel_qr_login_state();
        self.clear_online_account();
        if !self.persist.online_favorites.is_empty() {
            self.persist.online_favorites.clear();
            self.save_persist();
            self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
            self.rebuild_view();
        }
        self.refresh_online_provider_name();
        let _ = self.refresh_online_session();
        if self.state.page == Page::Settings
            && self.state.settings_section == SettingsSection::Account
            && self.gateway_supports_auth_at(index, "qr")
        {
            let _ = self.start_qr_login_internal();
        }
        Ok(())
    }

    fn online_logout(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.cancel_qr_login_state();
        if !self.lua_enabled {
            self.clear_online_account();
            return Ok(());
        }
        let gateway = self
            .account_gateway_index()
            .and_then(|index| self.gateway_at(index));
        // Clear the visible account immediately even if the upstream logout
        // call fails: the plugin clears its own local cookie in that path too.
        self.clear_online_account();
        if !self.persist.online_favorites.is_empty() {
            self.persist.online_favorites.clear();
            self.save_persist();
            self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
            self.rebuild_view();
        }
        let Some(gateway) = gateway else {
            return Ok(());
        };
        let generation = self.online_session_generation;
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let OnlineGateway {
            source, options, ..
        } = gateway;
        let spawned = thread::Builder::new()
            .name("lilt-online-logout".into())
            .spawn(move || {
                let outcome = online_logout_worker(&source, options);
                let _ = tx.send(OnlineTaskResult::Logout {
                    generation,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            return Err(CommandError::new(
                "online_logout_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        Ok(())
    }

    fn artist_names(value: &serde_json::Value) -> String {
        let names: Vec<&str> = value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|artist| artist.get("name").and_then(serde_json::Value::as_str))
            .filter(|name| !name.trim().is_empty())
            .collect();
        if names.is_empty() {
            "未知艺术家".into()
        } else {
            names.join(" / ")
        }
    }

    /// Start a background search across every enabled gateway that declares
    /// the search capability. Only normalized metadata enters the Snapshot;
    /// URLs, headers and cookies never do.
    fn start_online_search(&mut self, keyword: &str) {
        self.clear_online_results();
        let gateways = self.search_gateways();
        if gateways.is_empty() {
            self.state.online_search_status = "未找到可用的在线搜索插件。".into();
            return;
        }
        let generation = self.online_search_generation;
        let keyword = keyword.to_string();
        self.online_search_keyword = keyword.clone();
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        self.state.online_search_status = "正在搜索在线来源…".into();
        let cancel = CancelToken::new();
        self.online_search_cancel = Some(cancel.clone());
        let job = SearchJob {
            generation,
            keyword,
            gateways,
            cancel,
        };
        let spawned = if self.search_flight.submit(job) {
            let flight = Arc::clone(&self.search_flight);
            thread::Builder::new()
                .name("lilt-online-search".into())
                .spawn(move || run_search_flight(flight, tx, wake))
                .map(|_| ())
        } else {
            Ok(())
        };
        if let Err(error) = spawned {
            self.search_flight.reset_after_spawn_failure();
            self.online_search_cancel = None;
            self.state.online_search_status = format!("在线搜索未能启动：{error}");
        }
    }

    fn apply_online_search(&mut self, mut outcome: OnlineSearchOutcome) {
        outcome.songs = online_search::dedupe_online_songs(outcome.songs);
        let count = outcome.songs.len();
        let rows = online_search::search_track_rows(&outcome.songs);
        self.state.has_online_tracks = count > 0;
        self.state.online_tracks = rows;
        self.online_songs = outcome.songs;
        self.online_query = outcome.keyword;
        self.state.online_search_status = if outcome.providers == 0 {
            "未找到可用的在线搜索插件。".into()
        } else if count == 0 && !outcome.problems.is_empty() {
            format!("在线搜索失败：{}", outcome.problems.join("；"))
        } else if !outcome.problems.is_empty() {
            format!(
                "在线返回 {count} 首；部分来源不可用：{}",
                outcome.problems.join("；")
            )
        } else if count == 0 {
            format!("{} 个在线来源没有返回结果。", outcome.providers)
        } else {
            format!(
                "{} 个在线来源返回 {count} 首 · 点击播放（在线缓存）",
                outcome.providers
            )
        };
    }

    /// Merge one gateway's finished search results into the progressive
    /// display. Parts are kept by gateway order so the UI never reorders
    /// results when a slower gateway reports later.
    fn apply_online_search_gateway(
        &mut self,
        order: usize,
        songs: Vec<OnlineSong>,
        problem: Option<String>,
    ) {
        self.online_search_parts
            .insert(order, OnlineSearchPart { songs, problem });
        let merged = self
            .online_search_parts
            .values()
            .flat_map(|part| part.songs.iter().cloned());
        let songs = online_search::dedupe_online_songs(merged);
        let count = songs.len();
        self.state.online_tracks = online_search::search_track_rows(&songs);
        self.state.has_online_tracks = count > 0;
        self.online_songs = songs;
        self.online_query = self.online_search_keyword.clone();
        self.state.online_search_status = format!("正在搜索在线来源… 已返回 {count} 首");
    }

    /// Final search summary after every gateway reported. Partial results
    /// already on screen are preserved for failing sources.
    fn finish_online_search(
        &mut self,
        providers: usize,
        problems: Vec<String>,
        cancelled: bool,
        error: Option<String>,
    ) {
        if let Some(message) = error {
            self.state.online_search_status = format!("在线搜索失败：{message}");
            return;
        }
        if cancelled {
            return;
        }
        let mut all_problems: Vec<String> = Vec::new();
        for part in self.online_search_parts.values() {
            if let Some(problem) = &part.problem
                && !all_problems.contains(problem)
            {
                all_problems.push(problem.clone());
            }
        }
        for problem in problems {
            if !all_problems.contains(&problem) {
                all_problems.push(problem);
            }
        }
        let songs = std::mem::take(&mut self.online_songs);
        self.apply_online_search(OnlineSearchOutcome {
            keyword: self.online_search_keyword.clone(),
            songs,
            providers,
            problems: all_problems,
        });
    }

    fn handle_online_task(&mut self, result: OnlineTaskResult) {
        match result {
            OnlineTaskResult::SearchGateway {
                generation,
                order,
                songs,
                problem,
            } => {
                if generation != self.online_search_generation || !self.lua_enabled {
                    return;
                }
                self.apply_online_search_gateway(order, songs, problem);
            }
            OnlineTaskResult::SearchFinished {
                generation,
                providers,
                problems,
                cancelled,
                error,
            } => {
                if generation != self.online_search_generation || !self.lua_enabled {
                    return;
                }
                self.finish_online_search(providers, problems, cancelled, error);
            }
            OnlineTaskResult::Artist {
                generation,
                outcome,
            } => {
                if generation != self.artist_online_generation
                    || !self.lua_enabled
                    || self.artist_online_requested != outcome.artist
                {
                    return;
                }
                self.apply_artist_online(outcome);
            }
            OnlineTaskResult::ArtistAlbumCovers {
                generation,
                album_ids,
            } => {
                if generation != self.artist_online_generation || !self.lua_enabled {
                    return;
                }
                let mut changed = false;
                for album_id in album_ids {
                    let Some(album) = self
                        .artist_online_albums
                        .iter_mut()
                        .find(|album| album.id == album_id)
                    else {
                        continue;
                    };
                    if album.cover_path.is_none() {
                        album.cover_path =
                            artist_album_cover_path(&album.plugin_id, &album.remote_id);
                    }
                    let Some(path) = album.cover_path.clone() else {
                        continue;
                    };
                    changed = true;
                    if let Some(info) = self
                        .online_album_info
                        .as_mut()
                        .filter(|info| info.id == album_id)
                    {
                        info.cover_path = Some(path.clone());
                    }
                    if self.state.page == Page::Album && self.state.detail_id == album_id {
                        self.state.detail_cover = cover_media_source(&path);
                        self.state.detail_has_cover = true;
                    }
                }
                if changed {
                    self.state.artist_online_albums = self
                        .artist_online_albums
                        .iter()
                        .map(online_album_card)
                        .collect();
                    self.state.has_artist_online_albums =
                        !self.state.artist_online_albums.is_empty();
                    if self.state.page == Page::Artist || self.state.page == Page::Album {
                        self.rebuild_view();
                    }
                }
            }
            OnlineTaskResult::AlbumSongs {
                generation,
                album_id,
                outcome,
            } => {
                if generation != self.online_album_generation || !self.lua_enabled {
                    return;
                }
                self.apply_online_album_songs(&album_id, outcome);
            }
            OnlineTaskResult::AlbumLookup {
                generation,
                album_id,
                outcome,
            } => {
                if generation != self.online_album_generation || !self.lua_enabled {
                    return;
                }
                self.apply_online_album_lookup(&album_id, outcome);
            }
            OnlineTaskResult::AlbumCover {
                generation,
                album_id,
                cover_path,
            } => {
                if generation != self.online_album_generation || !self.lua_enabled {
                    return;
                }
                self.apply_online_album_cover(&album_id, cover_path);
            }
            OnlineTaskResult::PlayAudio {
                generation,
                outcome,
            } => {
                if generation != self.online_play_generation || !self.lua_enabled {
                    return;
                }
                match outcome {
                    Ok(audio) => self.apply_online_audio(audio),
                    Err(failure) => {
                        let message =
                            format!("{} · 播放失败：{}", failure.source_name, failure.message);
                        self.state.online_play_status = message.clone();
                        self.state.feedback = message;
                    }
                }
            }
            OnlineTaskResult::PlayMedia {
                generation,
                outcome,
            } => {
                if generation != self.online_play_generation || !self.lua_enabled {
                    return;
                }
                self.apply_online_media(outcome);
            }
            OnlineTaskResult::Download { track_id, outcome } => {
                self.state.download_busy = false;
                match outcome {
                    Ok(outcome) => {
                        let note = match outcome.warning.as_deref() {
                            Some(warning) => {
                                format!("已下载到 {}（{warning}）", outcome.label)
                            }
                            None => format!("已下载到 {}", outcome.label),
                        };
                        self.state.feedback = note.clone();
                        if self.state.current_id == track_id {
                            self.state.download_note = note;
                        }
                        if let Some(info) = self.online_track_cache.get(&track_id) {
                            let local_id = outcome.path.display().to_string();
                            self.persist.local_online_links.insert(
                                local_id,
                                LocalOnlineLink {
                                    id: info.song.id.clone(),
                                    remote_id: info.song.remote_id.clone(),
                                    plugin_id: info.song.plugin_id.clone(),
                                    provider: info.song.provider.clone(),
                                    source_name: info.song.source_name.clone(),
                                },
                            );
                            self.save_persist();
                        }
                        if !self.state.scanning {
                            let folder = self.state.folder.clone();
                            let _ = self.begin_scan(folder);
                        }
                    }
                    Err(message) => {
                        let note = format!("下载失败：{message}");
                        self.state.feedback = note.clone();
                        if self.state.current_id == track_id {
                            self.state.download_note = note;
                        }
                    }
                }
            }
            OnlineTaskResult::FavoriteSet {
                local_id,
                desired,
                outcome,
            } => match outcome {
                Ok(Some(outcome)) => {
                    let online_id = outcome.online.id.clone();
                    if outcome.desired {
                        if let Some(existing) = self
                            .persist
                            .online_favorites
                            .iter_mut()
                            .find(|record| record.id == online_id)
                        {
                            let favorited_at = if existing.favorited_at > 0 {
                                existing.favorited_at
                            } else {
                                now_secs()
                            };
                            *existing = outcome.online.clone();
                            existing.favorited_at = favorited_at;
                        } else {
                            let mut record = outcome.online.clone();
                            if record.favorited_at == 0 {
                                record.favorited_at = now_secs();
                            }
                            self.persist.online_favorites.push(record);
                        }
                    } else {
                        self.persist
                            .online_favorites
                            .retain(|record| record.id != online_id);
                    }
                    if let Some(local_id) = &local_id {
                        self.persist.local_online_links.insert(
                            local_id.clone(),
                            LocalOnlineLink {
                                id: outcome.online.id.clone(),
                                remote_id: outcome.online.remote_id.clone(),
                                plugin_id: outcome.online.plugin_id.clone(),
                                provider: outcome.online.provider.clone(),
                                source_name: outcome.online.source_name.clone(),
                            },
                        );
                        if outcome.desired && !outcome.changed && outcome.online.favorited_at > 0 {
                            self.persist
                                .favorite_time
                                .insert(local_id.clone(), outcome.online.favorited_at);
                        }
                    }
                    self.save_persist();
                    self.state.current_favorite =
                        self.is_favorite_for_track(&self.state.current_id);
                    self.state.feedback = match (outcome.desired, outcome.changed) {
                        (true, true) => "已同步喜欢到在线账号".into(),
                        (false, true) => "已从在线账号取消喜欢".into(),
                        (true, false) if local_id.is_some() => "在线已喜欢，已建立本地关联".into(),
                        (true, false) => "在线已喜欢，已更新本地记录".into(),
                        (false, false) => "在线本来未喜欢，已更新本地喜欢".into(),
                    };
                    self.rebuild_view();
                }
                Ok(None) => {
                    self.state.feedback = if desired {
                        "未匹配到在线歌曲，仅保存到本地喜欢".into()
                    } else {
                        "未匹配到在线歌曲，已更新本地喜欢".into()
                    };
                }
                Err(message) => {
                    self.state.feedback = format!("在线喜欢同步失败：{message}");
                }
            },
            OnlineTaskResult::FavoritesSync { outcome } => {
                self.favorites_sync_pending = false;
                match outcome {
                    Ok(records) => self.apply_online_favorites(records),
                    Err(message) => {
                        if self.state.online_logged_in {
                            self.state.feedback = format!("在线喜欢同步失败：{message}");
                        }
                    }
                }
            }
            OnlineTaskResult::RemotePlaylistsSync { outcome } => match outcome {
                Ok(outcomes) => self.apply_remote_playlist_sync(outcomes),
                Err(message) => {
                    self.remote_playlists_sync_pending = false;
                    self.state.remote_playlists_syncing = false;
                    self.state.remote_playlists_status = format!("远程歌单同步失败：{message}");
                    self.refresh_remote_playlist_rows();
                    self.rebuild_view();
                }
            },
            OnlineTaskResult::RemotePlaylistSongs {
                generation,
                playlist_id,
                outcome,
            } => {
                if generation != self.remote_playlist_generation {
                    return;
                }
                self.remote_playlist_loading_id = None;
                if self.selected_playlist == playlist_id {
                    self.state.playlist_online_loading = false;
                }
                match outcome {
                    Ok(tracks) => {
                        let now = now_secs();
                        if let Some(record) = self
                            .persist
                            .remote_playlists
                            .iter_mut()
                            .find(|playlist| playlist.id == playlist_id)
                        {
                            record.tracks = tracks;
                            record.tracks_synced_at = now;
                            record.load_error.clear();
                        }
                        self.save_persist();
                        if self.selected_playlist == playlist_id
                            && self.state.page == Page::PlaylistDetail
                        {
                            self.state.feedback = "远程歌单曲目已刷新".into();
                            self.rebuild_view();
                        }
                    }
                    Err(message) => {
                        let short: String = message.chars().take(160).collect();
                        if let Some(record) = self
                            .persist
                            .remote_playlists
                            .iter_mut()
                            .find(|playlist| playlist.id == playlist_id)
                        {
                            record.load_error = short.clone();
                        }
                        self.save_persist();
                        if self.selected_playlist == playlist_id
                            && self.state.page == Page::PlaylistDetail
                        {
                            self.state.playlist_online_status = format!("曲目刷新失败：{short}");
                        }
                        self.state.feedback = format!("远程歌单曲目刷新失败：{short}");
                    }
                }
            }
            OnlineTaskResult::Qr { generation, event } => {
                if generation != self.qr_login_generation || !self.lua_enabled {
                    return;
                }
                let current = self.state.qr_state.clone();
                match event {
                    QrEvent::Ticket(Ok(path)) => {
                        if current != "loading" {
                            return;
                        }
                        self.state.qr_state = "waiting".into();
                        self.state.qr_status = "等待扫码".into();
                        self.state.qr_has_image = true;
                        self.state.qr_image = MediaSource::file(&path);
                    }
                    QrEvent::Ticket(Err(message)) => {
                        if current == "success" {
                            return;
                        }
                        self.state.qr_state = "error".into();
                        self.state.qr_status = format!("二维码生成失败：{message}");
                        self.clear_qr_image();
                    }
                    QrEvent::Check(801) => {
                        if !matches!(current.as_str(), "loading" | "waiting") {
                            return;
                        }
                        self.qr_auto_refreshes = 0;
                        self.qr_last_auto_refresh = None;
                        self.state.qr_state = "waiting".into();
                        self.state.qr_status = "等待扫码".into();
                    }
                    QrEvent::Check(802) => {
                        if !matches!(current.as_str(), "loading" | "waiting" | "scanned") {
                            return;
                        }
                        self.qr_auto_refreshes = 0;
                        self.qr_last_auto_refresh = None;
                        self.state.qr_state = "scanned".into();
                        self.state.qr_status = "已扫码，请在手机上确认登录".into();
                    }
                    QrEvent::Check(803) => {
                        if !matches!(current.as_str(), "loading" | "waiting" | "scanned") {
                            return;
                        }
                        if self.qr_session_refreshing {
                            return;
                        }
                        self.state.qr_state = "success".into();
                        self.state.qr_status = "登录成功，正在读取账号…".into();
                        self.clear_qr_image();
                        self.qr_session_refreshing = true;
                        if let Err(error) = self.refresh_online_session() {
                            self.qr_session_refreshing = false;
                            self.state.qr_state = "error".into();
                            self.state.qr_status =
                                format!("登录成功但读取账号失败：{}", error.message);
                        }
                    }
                    QrEvent::Check(800) => {
                        if !matches!(current.as_str(), "loading" | "waiting" | "scanned") {
                            return;
                        }
                        self.state.qr_state = "expired".into();
                        self.state.qr_status = "二维码已过期或失效，请刷新二维码".into();
                        self.clear_qr_image();
                        self.maybe_auto_refresh_expired_qr();
                    }
                    // NetEase answers 8821 when the scan needs a behavioral
                    // captcha because the request was risk-controlled. It is
                    // a business error, not an expired QR code.
                    QrEvent::Check(8821) => {
                        if !matches!(current.as_str(), "loading" | "waiting" | "scanned") {
                            return;
                        }
                        self.state.qr_state = "error".into();
                        self.state.qr_status =
                            "需要行为验证码验证（触发风控），请改用 Cookie 登录或稍后重试".into();
                        self.clear_qr_image();
                    }
                    QrEvent::Check(code) => {
                        if current == "success" {
                            return;
                        }
                        self.state.qr_state = "error".into();
                        self.state.qr_status =
                            format!("二维码状态异常（代码 {code}），请刷新二维码");
                        self.clear_qr_image();
                    }
                    QrEvent::Retrying => {
                        if matches!(current.as_str(), "waiting" | "scanned") {
                            self.state.qr_status = "网络不稳定，正在重试…".into();
                        }
                    }
                    QrEvent::Recovered => match current.as_str() {
                        "waiting" => self.state.qr_status = "等待扫码".into(),
                        "scanned" => {
                            self.state.qr_status = "已扫码，请在手机上确认登录".into();
                        }
                        _ => {}
                    },
                    QrEvent::PollTimeout => {
                        if !matches!(current.as_str(), "loading" | "waiting" | "scanned") {
                            return;
                        }
                        self.state.qr_state = "unavailable".into();
                        self.state.qr_status =
                            "暂时无法确认登录状态，请检查网络后刷新二维码".into();
                        self.clear_qr_image();
                    }
                    QrEvent::Error(message) => {
                        if current == "success" {
                            return;
                        }
                        self.state.qr_state = "error".into();
                        self.state.qr_status = format!("扫码登录失败：{message}");
                        self.clear_qr_image();
                    }
                }
            }
            OnlineTaskResult::Session {
                generation,
                outcome,
            } => {
                if generation != self.online_session_generation || !self.lua_enabled {
                    return;
                }
                self.qr_session_refreshing = false;
                match outcome {
                    Ok(Some(name)) => {
                        self.state.online_account = name;
                        self.state.online_logged_in = true;
                        self.cancel_qr_login_state();
                        self.start_online_favorites_sync();
                    }
                    Ok(None) => {
                        self.clear_online_account();
                        if self.state.qr_state == "success" {
                            self.state.qr_state = "error".into();
                            self.state.qr_status = "登录成功但读取账号失败，请刷新二维码".into();
                        }
                    }
                    Err(message) => {
                        self.clear_online_account();
                        self.state.feedback = format!("会话查询失败：{message}");
                        if self.state.qr_state == "success" {
                            self.state.qr_state = "error".into();
                            self.state.qr_status = format!("登录成功但读取账号失败：{message}");
                        }
                    }
                }
            }
            OnlineTaskResult::Login {
                generation,
                outcome,
            } => {
                if generation != self.online_session_generation || !self.lua_enabled {
                    return;
                }
                match outcome {
                    Ok(Some(name)) => {
                        self.state.online_account = name;
                        self.state.online_logged_in = true;
                        self.state.feedback = "已登录在线音乐账号".into();
                        self.cancel_qr_login_state();
                        self.start_online_favorites_sync();
                    }
                    Ok(None) => self.clear_online_account(),
                    Err(message) => {
                        self.state.feedback = format!("登录失败：{message}");
                    }
                }
            }
            OnlineTaskResult::Logout {
                generation,
                outcome,
            } => {
                if generation != self.online_session_generation {
                    return;
                }
                if let Err(message) = outcome {
                    self.state.feedback = format!("退出登录失败：{message}");
                }
            }
        }
    }

    fn cancel_active_online_stream(&mut self) {
        if let Some(token) = self.online_play_cancel.take() {
            token.cancel();
        }
        for gate in self.stream_gates.values() {
            if !gate.snapshot().complete {
                gate.cancel();
            }
        }
        self.stream_gates.clear();
    }

    fn release_current_audio_lease(&mut self) {
        if let Some(path) = self.current_audio_path.take() {
            self.cache_leases.remove(&path);
        }
    }

    /// A plugin reload/disable cancels in-flight downloads. If the current
    /// track is still reading a growing stream, stop it cleanly instead of
    /// leaving the audio worker waiting on a gate that will never progress.
    fn stop_streaming_current_before_cancel(&mut self) {
        let Some(path) = self.current_audio_path.clone() else {
            return;
        };
        let key = path.to_string_lossy().to_string();
        let streaming = self
            .stream_gates
            .get(&key)
            .is_some_and(|gate| !gate.snapshot().complete);
        if !streaming {
            return;
        }
        self.current_audio_path = None;
        if let Some(audio) = &self.audio {
            let _ = audio.stop();
        }
        self.queue.stop();
        self.state.has_current = false;
        self.state.playing = false;
        self.save_queue_state(false);
        self.refresh_queue_rows();
    }

    fn apply_online_audio(&mut self, audio: OnlinePlayAudio) {
        let quality_label =
            self.online_quality_label_for(&audio.song.plugin_id, &audio.actual_quality);
        let source_name = audio.source_name;
        if let Some(lease) = audio.lease {
            self.cache_leases.insert(lease.path().to_path_buf(), lease);
        }
        if let Some(gate) = audio.stream_gate {
            self.stream_gates
                .retain(|_, gate| !gate.snapshot().complete);
            self.stream_gates.insert(audio.path.clone(), gate);
        }
        let meta = format!("{source_name} · 在线播放 · {quality_label} 本地缓存");
        let existing = self.online_track_cache.get(&audio.song.id).cloned();
        let info = OnlineTrackInfo {
            meta: meta.clone(),
            cover_path: existing.as_ref().and_then(|info| info.cover_path.clone()),
            lyric: existing.as_ref().and_then(|info| info.lyric.clone()),
            lyric_note: "正在获取在线歌词…".into(),
            song: audio.song.clone(),
            source_name: source_name.clone(),
            actual_quality: audio.actual_quality.clone(),
        };
        let track_id = audio.song.id.clone();
        self.online_track_cache.insert(track_id.clone(), info);
        // A remote playlist queues all of its songs up front. Its current
        // entry keeps the Remote origin so next/previous and persistence can
        // re-resolve through the Lua gateway; resolving audio must not replace
        // that queue with a single AutoQueue item.
        let queued_track = self
            .queue
            .current()
            .filter(|track| {
                track.id == audio.song.id
                    && matches!(
                        &track.origin,
                        TrackOrigin::Remote {
                            plugin,
                            provider,
                            item_id,
                        } if plugin == &audio.song.plugin_id
                            && provider == &audio.song.provider
                            && item_id == &audio.song.remote_id
                    )
            })
            .cloned();
        let track = queued_track.clone().unwrap_or_else(|| Track {
            id: track_id,
            title: audio.song.title.clone(),
            artist: audio.song.artist.clone(),
            album: audio.song.album.clone(),
            duration_ms: audio.song.duration_ms,
            origin: TrackOrigin::Local {
                path: audio.path.clone(),
            },
        });
        let playing = audio.playing;
        let resume_ms = audio.resume_ms;
        if queued_track.is_none() {
            self.queue
                .replace_with_origin(vec![track.clone()], QueueOrigin::AutoQueue, 0);
            self.save_queue_state(false);
        }
        match self.load_local_track(track, &audio.path, playing, false) {
            Ok(()) => {
                if resume_ms > 0 {
                    let target = resume_ms.min(self.current_duration_ms);
                    if let Some(handle) = &self.audio
                        && handle.seek(target).is_ok()
                    {
                        self.base_position_ms = target;
                        self.state.progress = if self.current_duration_ms > 0 {
                            ((target as i128 * 1000) / self.current_duration_ms as i128) as i64
                        } else {
                            0
                        };
                        self.state.position_label = format_duration(target);
                        self.sync_lyrics_forced(target);
                    }
                }
                self.state.online_play_status = format!(
                    "正在播放{source_name} · {} — {} · {quality_label} 缓存",
                    audio.song.title, audio.song.artist
                );
                self.rebuild_view();
            }
            Err(error) => {
                let message = format!("{source_name} · 播放失败：{}", error.message);
                self.state.online_play_status = message.clone();
                self.state.feedback = message;
            }
        }
    }

    fn apply_online_media(&mut self, outcome: OnlineMediaOutcome) {
        let OnlineMediaOutcome {
            track_id,
            cover_path,
            lyric,
        } = outcome;
        let cover_path = cover_path.map(PathBuf::from);
        if let Some(info) = self.online_track_cache.get_mut(&track_id) {
            if let Some(path) = &cover_path {
                info.cover_path = Some(path.clone());
            }
            match &lyric {
                Ok(lyric) => {
                    info.lyric = Some(lyric.clone());
                    info.lyric_note = lyric.note.clone();
                }
                Err(message) => {
                    if info.lyric.is_none() {
                        info.lyric_note = message.clone();
                    }
                }
            }
        }
        if !self.state.has_current || self.state.current_id != track_id {
            return;
        }
        if let Some(path) = &cover_path
            && path.is_file()
        {
            let small = small_cover_for_original(path);
            self.state.has_cover = true;
            self.state.cover = cover_media_source(&small);
            self.state.has_cover_full = true;
            self.state.cover_full = MediaSource::file(path);
            self.set_palette_for_cover(Some(path));
        }
        match lyric {
            Ok(lyric) => {
                self.state.lyrics_lookup_busy = false;
                if !self.state.has_lyrics {
                    self.apply_online_lyric(lyric);
                    self.sync_lyrics_forced(self.base_position_ms);
                }
            }
            Err(message) => {
                self.state.lyrics_lookup_busy = false;
                if !self.state.has_lyrics && !self.state.lyrics_instrumental {
                    self.state.lyric_note = message;
                }
            }
        }
    }

    fn search_online(&mut self, query: String) -> Result<(), CommandError> {
        <Self as lilt::Commands>::search(self, query)?;
        self.state.search_tab = SearchTab::Online;
        self.page = 0;
        Ok(())
    }

    fn online_media_headers(value: &serde_json::Value) -> BTreeMap<String, String> {
        value
            .get("headers")
            .and_then(serde_json::Value::as_object)
            .map(|headers| {
                headers
                    .iter()
                    .filter_map(|(name, value)| {
                        value
                            .as_str()
                            .map(|value| (name.clone(), value.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn provider_display_name(&self, plugin_id: &str) -> String {
        self.plugin_provider_info
            .get(plugin_id)
            .map(|info| info.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                self.plugin_runtimes
                    .iter()
                    .find(|runtime| runtime.manifest().id == plugin_id)
                    .map(|runtime| runtime.manifest().name.clone())
            })
            .unwrap_or_else(|| plugin_id.to_string())
    }

    /// Resolve an online song in the background. Used both for playing a
    /// search result and for re-resolving the current track when its quality
    /// changes; `playing` and `resume_ms` preserve the transport state.
    fn play_online_song(
        &mut self,
        song: OnlineSong,
        playing: bool,
        resume_ms: u64,
    ) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件并安装在线音乐插件，再播放在线歌曲",
            ));
        }
        let source_name = Self::online_source_name(&song);
        let Some(index) = self
            .plugin_runtimes
            .iter()
            .position(|runtime| runtime.manifest().id == song.plugin_id)
        else {
            return Err(CommandError::new(
                "plugin_missing",
                format!("未找到可用的{source_name} Lua 插件"),
            ));
        };
        let Some(gateway) = self.gateway_at(index) else {
            return Err(CommandError::new(
                "plugin_missing",
                format!("未找到可用的{source_name} Lua 插件"),
            ));
        };
        let quality_key = online_quality_key(&self.state.online_quality).to_string();
        let quality_label = self.online_quality_label_for(&song.plugin_id, &quality_key);
        let lyric_name = self.provider_display_name(&song.plugin_id);
        let Some(cache) = self.stream_cache.clone() else {
            return Err(CommandError::new(
                "cache_unavailable",
                "在线缓存尚未初始化，请稍后再试",
            ));
        };
        self.cancel_active_online_stream();
        let cancel = CancelToken::new();
        self.online_play_cancel = Some(cancel.clone());
        self.online_play_generation = self.online_play_generation.wrapping_add(1);
        let generation = self.online_play_generation;
        self.state.online_play_status = format!(
            "{source_name} · 正在加载 {} — {} · {quality_label} …",
            song.title, song.artist
        );
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let OnlineGateway {
            source, options, ..
        } = gateway;
        let spawned = thread::Builder::new()
            .name("lilt-online-play".into())
            .spawn(move || {
                run_online_play_worker(
                    generation,
                    song,
                    source,
                    options,
                    quality_key,
                    source_name,
                    lyric_name,
                    playing,
                    resume_ms,
                    cache,
                    cancel,
                    tx,
                    wake,
                );
            });
        if let Err(error) = spawned {
            self.cancel_active_online_stream();
            self.state.online_play_status = format!("在线播放未能启动：{error}");
            return Err(CommandError::new(
                "online_stream_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        Ok(())
    }

    /// Resolve an online result in the background. The worker downloads the
    /// stream into the local cache, then reports audio readiness and later the
    /// cover/lyrics; both results are applied in `wake`.
    fn play_online_track(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件并安装在线音乐插件，再播放在线歌曲",
            ));
        }
        // Clicking a row in a remote playlist should play that playlist, not
        // just the one row: queue every cached song and start at the clicked
        // index so next/previous stay inside the playlist.
        if self.state.page == Page::PlaylistDetail
            && self.state.playlist_remote
            && let Some(start) = self
                .remote_playlist_songs
                .iter()
                .position(|track| track.id == id)
        {
            let tracks: Vec<Track> = self
                .remote_playlist_songs
                .iter()
                .map(RemotePlaylistTrack::to_track)
                .collect();
            self.queue
                .replace_with_origin(tracks, QueueOrigin::PlaylistPlayback, start);
            self.save_queue_state(true);
            self.refresh_queue_rows();
            return self.load_current();
        }
        // Online rows can come from search results, an artist page or an
        // online album detail; each keeps its own list so a search does not
        // invalidate what the artist page is showing.
        let remote_song = self
            .remote_playlist_songs
            .iter()
            .find(|track| track.id == id)
            .map(RemotePlaylistTrack::to_song);
        let Some(song) = self
            .online_songs
            .iter()
            .chain(self.artist_online_songs.iter())
            .chain(self.online_album_songs.iter())
            .find(|song| song.id == id)
            .cloned()
            .or(remote_song)
        else {
            return Err(CommandError::new(
                "no_online_track",
                "这首歌已不在当前在线列表中，请重新加载",
            ));
        };
        self.play_online_song(song, true, 0)
    }

    /// Download the current online track at the selected quality into the
    /// music library folder so the next scan picks it up.
    fn download_current(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            let message = "先在设置中启用 Lua 在线曲库后再下载在线歌曲".to_string();
            self.state.download_note = message.clone();
            return Err(CommandError::new("lua_disabled", message));
        }
        if self.state.download_busy {
            let message = "已有下载任务正在进行，请稍候".to_string();
            self.state.download_note = message.clone();
            return Err(CommandError::new("download_busy", message));
        }
        if !self.state.has_current || !self.state.current_online {
            let message = "当前播放的是本地歌曲，无需下载".to_string();
            self.state.download_note = message.clone();
            return Err(CommandError::new("not_online_track", message));
        }
        let Some(info) = self.online_track_cache.get(&self.state.current_id).cloned() else {
            let message = "当前在线歌曲的信息已失效，请重新播放后再下载".to_string();
            self.state.download_note = message.clone();
            return Err(CommandError::new("not_online_track", message));
        };
        let source_name = Self::online_source_name(&info.song);
        let Some(index) = self
            .plugin_runtimes
            .iter()
            .position(|runtime| runtime.manifest().id == info.song.plugin_id)
        else {
            let message = format!("未找到可用的{source_name} Lua 插件");
            self.state.download_note = message.clone();
            return Err(CommandError::new("plugin_missing", message));
        };
        let Some(gateway) = self.gateway_at(index) else {
            let message = format!("未找到可用的{source_name} Lua 插件");
            self.state.download_note = message.clone();
            return Err(CommandError::new("plugin_missing", message));
        };
        let folder = if self.state.folder.trim().is_empty() {
            default_music_folder()
        } else {
            self.state.folder.clone()
        };
        let has_saf_download = self
            .persist
            .download_folder
            .as_deref()
            .is_some_and(is_saf_url);
        if folder.trim().is_empty() && !has_saf_download {
            let message =
                "还没有选择媒体库文件夹：请到 设置 → 存储 先选择媒体库文件夹或下载文件夹。"
                    .to_string();
            self.state.download_note = message.clone();
            return Err(CommandError::new("library_folder_missing", message));
        }
        let target = download_target_for(&folder, self.persist.download_folder.as_deref());
        let quality_key = online_quality_key(&self.state.online_quality).to_string();
        let stem = online_download_stem(&info.song);
        let track_id = info.song.id.clone();
        let title = info.song.title.clone();
        self.state.download_busy = true;
        self.state.download_note = format!("正在下载《{title}》…");
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let OnlineGateway {
            source, options, ..
        } = gateway;
        let spawned = thread::Builder::new()
            .name("lilt-online-download".into())
            .spawn(move || {
                let outcome = run_online_download_worker(
                    &source,
                    options,
                    &info.song,
                    &quality_key,
                    &source_name,
                    &target,
                    &stem,
                );
                let _ = tx.send(OnlineTaskResult::Download { track_id, outcome });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            self.state.download_busy = false;
            let message = format!("下载未能启动：{error}");
            self.state.download_note = message.clone();
            return Err(CommandError::new("download_failed", message));
        }
        Ok(())
    }

    fn favorite_gateways(&self, need_search: bool) -> Vec<OnlineGateway> {
        self.plugin_runtimes
            .iter()
            .enumerate()
            .filter_map(|(index, runtime)| {
                let manifest = runtime.manifest();
                if manifest.provider.as_deref().is_none_or(str::is_empty) {
                    return None;
                }
                let capabilities = manifest.normalized_capabilities();
                if !capabilities.iter().any(|item| item == "favorites") {
                    return None;
                }
                if manifest.has_capability(FAVORITES_AS_PLAYLISTS_CAPABILITY) {
                    // This gateway's favorites are ordinary playlist folders
                    // (for example a default favorites folder). They belong
                    // to the remote playlist group, not "My Likes".
                    return None;
                }
                if need_search && !capabilities.iter().any(|item| item == "search") {
                    return None;
                }
                self.gateway_at(index)
            })
            .collect()
    }

    fn remote_playlist_gateways(&self) -> Vec<OnlineGateway> {
        if !self.lua_enabled {
            return Vec::new();
        }
        self.plugin_runtimes
            .iter()
            .enumerate()
            .filter_map(|(index, runtime)| {
                let manifest = runtime.manifest();
                let has_provider = manifest
                    .provider
                    .as_deref()
                    .is_some_and(|provider| !provider.is_empty());
                let can_read_playlists = manifest
                    .normalized_capabilities()
                    .iter()
                    .any(|capability| capability == "playlists");
                (has_provider && can_read_playlists)
                    .then(|| self.gateway_at(index))
                    .flatten()
            })
            .collect()
    }

    fn remote_playlist_gateway(&self, plugin_id: &str, provider: &str) -> Option<OnlineGateway> {
        if !self.lua_enabled {
            return None;
        }
        let index = self.plugin_runtimes.iter().position(|runtime| {
            let manifest = runtime.manifest();
            manifest.id == plugin_id && manifest.provider.as_deref() == Some(provider)
        })?;
        let manifest = self.plugin_runtimes[index].manifest();
        manifest
            .normalized_capabilities()
            .iter()
            .any(|capability| capability == "playlists")
            .then(|| self.gateway_at(index))
            .flatten()
    }

    /// Refresh the remote playlist groups shown on the Playlists page. The
    /// gateway list, names and capabilities all come from the loaded Lua
    /// plugins; cached rows are hidden while their plugin is disabled.
    fn refresh_remote_playlist_rows(&mut self) {
        let mut groups = Vec::new();
        if self.lua_enabled {
            for index in 0..self.plugin_runtimes.len() {
                let manifest = self.plugin_runtimes[index].manifest();
                let Some(provider) = manifest
                    .provider
                    .clone()
                    .filter(|provider| !provider.is_empty())
                else {
                    continue;
                };
                if !manifest
                    .normalized_capabilities()
                    .iter()
                    .any(|capability| capability == "playlists")
                {
                    continue;
                }
                let plugin_id = manifest.id.clone();
                let source_id = remote_playlist_source_id(&plugin_id, &provider);
                let collapsed = self
                    .persist
                    .collapsed_remote_playlist_sources
                    .iter()
                    .any(|id| id == &source_id);
                let name = self.gateway_display_name(index);
                let source_state = self
                    .persist
                    .remote_playlist_sources
                    .iter()
                    .find(|source| source.id == source_id);
                let last_synced_at = source_state
                    .map(|source| source.last_synced_at)
                    .unwrap_or(0);
                let last_error = source_state
                    .map(|source| source.last_error.clone())
                    .unwrap_or_default();
                let playlists: Vec<RemotePlaylistRow> = self
                    .persist
                    .remote_playlists
                    .iter()
                    .filter(|playlist| {
                        playlist.plugin_id == plugin_id && playlist.provider == provider
                    })
                    .map(|playlist| {
                        let count = if playlist.tracks_synced_at > 0 {
                            format!("{} 首", playlist.tracks.len())
                        } else if playlist.song_count > 0 {
                            format!("{} 首", playlist.song_count)
                        } else {
                            "曲目待加载".into()
                        };
                        let mut details = Vec::new();
                        if !playlist.owner_name.is_empty() {
                            details.push(playlist.owner_name.clone());
                        }
                        if !playlist.description.is_empty() {
                            details.push(playlist.description.clone());
                        }
                        let description = if details.is_empty() {
                            format!("来自 {name}")
                        } else {
                            details.join(" · ")
                        };
                        RemotePlaylistRow {
                            id: playlist.id.clone(),
                            name: playlist.name.clone(),
                            description,
                            count,
                            source: name.clone(),
                        }
                    })
                    .collect();
                let status = if self.remote_playlists_sync_pending {
                    "正在同步…".into()
                } else if !last_error.is_empty() {
                    format!("同步失败：{last_error}")
                } else if last_synced_at == 0 {
                    "尚未同步".into()
                } else {
                    format!("已同步 · {}", relative_time_label(last_synced_at))
                };
                let empty_note = if !last_error.is_empty() {
                    "暂时无法读取这个来源的歌单，已保留上次结果。".into()
                } else if last_synced_at == 0 {
                    "尚未同步这个来源的歌单。".into()
                } else {
                    "这个来源还没有返回歌单。".into()
                };
                let detail = if last_synced_at == 0 {
                    format!("{} 个歌单", playlists.len())
                } else {
                    format!(
                        "{} 个歌单 · 上次同步 {}",
                        playlists.len(),
                        relative_time_label(last_synced_at)
                    )
                };
                groups.push(RemotePlaylistSourceRow {
                    id: source_id,
                    name,
                    detail,
                    status,
                    empty_note,
                    has_playlists: !playlists.is_empty(),
                    collapsed,
                    playlists,
                });
            }
        }
        self.state.remote_playlist_sources = groups;
        self.state.has_remote_playlist_sources = !self.state.remote_playlist_sources.is_empty();
        self.state.remote_playlists_syncing = self.remote_playlists_sync_pending;
    }

    fn start_remote_playlists_sync(&mut self) {
        if !self.lua_enabled || self.remote_playlists_sync_pending {
            return;
        }
        let gateways = self.remote_playlist_gateways();
        if gateways.is_empty() {
            self.state.remote_playlists_syncing = false;
            self.state.remote_playlists_status = "没有支持远程歌单的 Lua 插件".into();
            self.refresh_remote_playlist_rows();
            return;
        }
        self.remote_playlists_sync_pending = true;
        self.remote_playlists_sync_last = Some(Instant::now());
        self.state.remote_playlists_syncing = true;
        self.state.remote_playlists_status =
            format!("正在同步 {} 个 Lua 源的歌单…", gateways.len());
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-remote-playlists".into())
            .spawn(move || {
                let outcome = Ok(run_remote_playlists_sync_worker(gateways));
                let _ = tx.send(OnlineTaskResult::RemotePlaylistsSync { outcome });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if spawned.is_err() {
            self.remote_playlists_sync_pending = false;
            self.state.remote_playlists_syncing = false;
            self.state.remote_playlists_status = "无法启动远程歌单同步".into();
        }
    }

    fn maybe_start_remote_playlists_sync(&mut self) {
        if !self.lua_enabled || self.remote_playlists_sync_pending {
            return;
        }
        if self
            .remote_playlists_sync_last
            .is_some_and(|at| at.elapsed() < Duration::from_secs(15))
        {
            return;
        }
        self.start_remote_playlists_sync();
    }

    fn apply_remote_playlist_sync(&mut self, outcomes: Vec<RemotePlaylistSourceOutcome>) {
        let mut succeeded = 0usize;
        let mut failed = 0usize;
        let mut total = 0usize;
        for source in outcomes {
            let short_error = source
                .outcome
                .as_ref()
                .err()
                .map(|error| error.chars().take(160).collect::<String>());
            match source.outcome {
                Ok(mut records) => {
                    for record in &mut records {
                        if let Some(old) = self
                            .persist
                            .remote_playlists
                            .iter()
                            .find(|old| old.id == record.id)
                        {
                            record.tracks = old.tracks.clone();
                            record.tracks_synced_at = old.tracks_synced_at;
                            record.load_error = old.load_error.clone();
                        }
                    }
                    self.persist.remote_playlists.retain(|playlist| {
                        playlist.plugin_id != source.plugin_id
                            || playlist.provider != source.provider
                    });
                    total += records.len();
                    self.persist.remote_playlists.extend(records);
                    succeeded += 1;
                    if let Some(state) = self
                        .persist
                        .remote_playlist_sources
                        .iter_mut()
                        .find(|state| state.id == source.source_id)
                    {
                        state.last_synced_at = source.synced_at;
                        state.last_error.clear();
                        state.name = source.source_name;
                    } else {
                        self.persist
                            .remote_playlist_sources
                            .push(RemotePlaylistSourceRecord {
                                id: source.source_id,
                                plugin_id: source.plugin_id,
                                provider: source.provider,
                                name: source.source_name,
                                last_synced_at: source.synced_at,
                                last_error: String::new(),
                            });
                    }
                }
                Err(_) => {
                    failed += 1;
                    let message = short_error.unwrap_or_default();
                    if let Some(state) = self
                        .persist
                        .remote_playlist_sources
                        .iter_mut()
                        .find(|state| state.id == source.source_id)
                    {
                        state.last_error = message;
                        state.name = source.source_name;
                    } else {
                        self.persist
                            .remote_playlist_sources
                            .push(RemotePlaylistSourceRecord {
                                id: source.source_id,
                                plugin_id: source.plugin_id,
                                provider: source.provider,
                                name: source.source_name,
                                last_synced_at: 0,
                                last_error: message,
                            });
                    }
                }
            }
        }
        self.save_persist();
        self.remote_playlists_sync_pending = false;
        self.state.remote_playlists_syncing = false;
        self.state.remote_playlists_status = if failed > 0 {
            format!("远程歌单已同步 {succeeded} 个来源，{failed} 个失败（保留上次缓存）")
        } else {
            format!("远程歌单已同步 · {succeeded} 个来源 · {total} 个歌单")
        };
        if self.state.page == Page::PlaylistDetail
            && self.state.playlist_remote
            && !self
                .persist
                .remote_playlists
                .iter()
                .any(|playlist| playlist.id == self.selected_playlist)
        {
            self.navigate_back(Page::Playlists);
        }
        self.refresh_remote_playlist_rows();
        self.rebuild_view();
    }

    fn start_remote_playlist_refresh(&mut self, id: &str) {
        let Some(record) = self
            .persist
            .remote_playlists
            .iter()
            .find(|playlist| playlist.id == id)
            .cloned()
        else {
            return;
        };
        if !self.lua_enabled {
            self.set_remote_playlist_status(id, "启用 Lua 插件后才能刷新远程歌单曲目");
            return;
        }
        let Some(gateway) = self.remote_playlist_gateway(&record.plugin_id, &record.provider)
        else {
            self.set_remote_playlist_status(id, "这个远程歌单对应的 Lua 插件当前不可用");
            return;
        };
        if self.remote_playlist_loading_id.as_deref() == Some(id) {
            return;
        }
        self.remote_playlist_generation = self.remote_playlist_generation.wrapping_add(1);
        let generation = self.remote_playlist_generation;
        self.remote_playlist_loading_id = Some(id.to_string());
        if self.selected_playlist == id {
            self.state.playlist_online_loading = true;
            self.state.playlist_online_status = "正在刷新曲目…".into();
        }
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let playlist_id = id.to_string();
        let remote_id = record.remote_id.clone();
        let spawned = thread::Builder::new()
            .name("lilt-remote-playlist".into())
            .spawn(move || {
                let outcome = run_remote_playlist_songs_worker(&gateway, &remote_id);
                let _ = tx.send(OnlineTaskResult::RemotePlaylistSongs {
                    generation,
                    playlist_id,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if spawned.is_err() {
            self.remote_playlist_loading_id = None;
            self.state.playlist_online_loading = false;
            self.set_remote_playlist_status(id, "无法启动远程歌单曲目刷新");
        }
    }

    fn set_remote_playlist_status(&mut self, id: &str, message: &str) {
        if let Some(record) = self
            .persist
            .remote_playlists
            .iter_mut()
            .find(|playlist| playlist.id == id)
        {
            record.load_error = message.chars().take(160).collect();
            self.save_persist();
        }
        if self.selected_playlist == id && self.state.page == Page::PlaylistDetail {
            self.state.playlist_online_loading = false;
            self.state.playlist_online_status = message.to_string();
        }
    }

    fn maybe_start_remote_playlist_refresh(&mut self, id: &str) {
        let Some(record) = self
            .persist
            .remote_playlists
            .iter()
            .find(|playlist| playlist.id == id)
        else {
            return;
        };
        if record.tracks_synced_at > 0
            && now_secs().saturating_sub(record.tracks_synced_at) < REMOTE_PLAYLIST_REFRESH_SECS
        {
            return;
        }
        self.start_remote_playlist_refresh(id);
    }

    /// Drop cached online likes from gateways that no longer provide the
    /// ordinary favorites view (disabled, capability removed, or favorites
    /// represented as playlist folders). Local likes are untouched.
    fn prune_online_favorites_sources(&mut self) -> bool {
        let valid: HashSet<String> = self
            .plugin_runtimes
            .iter()
            .filter_map(|runtime| {
                let manifest = runtime.manifest();
                let has_provider = manifest
                    .provider
                    .as_deref()
                    .is_some_and(|provider| !provider.is_empty());
                let ordinary_favorites = manifest.has_capability("favorites")
                    && !manifest.has_capability(FAVORITES_AS_PLAYLISTS_CAPABILITY);
                (has_provider && ordinary_favorites).then(|| manifest.id.clone())
            })
            .collect();
        let before = self.persist.online_favorites.len();
        self.persist
            .online_favorites
            .retain(|record| valid.contains(&record.plugin_id));
        let changed = self.persist.online_favorites.len() != before;
        if changed {
            self.save_persist();
            self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
        }
        changed
    }

    fn start_online_favorites_sync(&mut self) {
        if !self.lua_enabled {
            return;
        }
        self.prune_online_favorites_sources();
        if self.favorites_sync_pending {
            return;
        }
        let gateways = self.favorite_gateways(false);
        if gateways.is_empty() {
            return;
        }
        self.favorites_sync_pending = true;
        self.favorites_sync_last = Some(Instant::now());
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-online-favorites".into())
            .spawn(move || {
                let mut last_error = None;
                for gateway in gateways {
                    let outcome = run_online_favorites_worker(
                        &gateway.source,
                        gateway.options,
                        &gateway.plugin_id,
                        &gateway.provider,
                        &gateway.plugin_name,
                    );
                    match outcome {
                        Ok(records) => {
                            let _ = tx.send(OnlineTaskResult::FavoritesSync {
                                outcome: Ok(records),
                            });
                            if let Some(wake) = wake {
                                wake();
                            }
                            return;
                        }
                        Err(error) => last_error = Some(error),
                    }
                }
                let outcome = Err(last_error.unwrap_or_else(|| "未找到可用的在线喜欢插件".into()));
                let _ = tx.send(OnlineTaskResult::FavoritesSync { outcome });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if spawned.is_err() {
            self.favorites_sync_pending = false;
        }
    }

    /// Refresh online likes when the merged favorites page is opened, unless
    /// a recent attempt is still pending or just finished.
    fn maybe_start_online_favorites_sync(&mut self) {
        if !self.lua_enabled || self.favorites_sync_pending {
            return;
        }
        if self
            .favorites_sync_last
            .is_some_and(|at| at.elapsed() < Duration::from_secs(15))
        {
            return;
        }
        self.start_online_favorites_sync();
    }

    fn apply_online_favorites(&mut self, records: Vec<OnlineFavoriteRecord>) {
        let previous: HashMap<String, u64> = self
            .persist
            .online_favorites
            .iter()
            .map(|record| (record.id.clone(), record.favorited_at))
            .collect();
        let mut updated = Vec::new();
        for mut record in records {
            if record.favorited_at == 0 {
                record.favorited_at = previous
                    .get(&record.id)
                    .copied()
                    .filter(|&value| value > 0)
                    .unwrap_or_else(now_secs);
            }
            if !updated
                .iter()
                .any(|item: &OnlineFavoriteRecord| item.id == record.id)
            {
                updated.push(record);
            }
        }
        self.persist.online_favorites = updated;
        let online_records = self.persist.online_favorites.clone();
        let mut changed = false;
        for (index, item) in self.library.iter().enumerate() {
            let local_id = item.track.id.clone();
            let matched = online_records.iter().find(|record| {
                favorite_matches_local(&item.track, record)
                    || self
                        .persist
                        .local_online_links
                        .get(&local_id)
                        .is_some_and(|link| link.id == record.id)
            });
            if let Some(record) = matched {
                let link = LocalOnlineLink {
                    id: record.id.clone(),
                    remote_id: record.remote_id.clone(),
                    plugin_id: record.plugin_id.clone(),
                    provider: record.provider.clone(),
                    source_name: record.source_name.clone(),
                };
                if self.persist.local_online_links.get(&local_id) != Some(&link) {
                    self.persist
                        .local_online_links
                        .insert(local_id.clone(), link);
                    changed = true;
                }
                if self.favorites.insert(local_id.clone()) {
                    changed = true;
                }
                if !self.persist.favorite_time.contains_key(&local_id) {
                    self.persist
                        .favorite_time
                        .insert(local_id.clone(), record.favorited_at);
                    changed = true;
                }
                let _ = index;
            }
        }
        if changed {
            self.persist.favorites = self.favorites.iter().cloned().collect();
        }
        self.save_persist();
        self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
        self.rebuild_view();
    }

    fn start_favorite_set(
        &mut self,
        local_id: Option<String>,
        record: &OnlineFavoriteRecord,
        desired: bool,
    ) -> Result<(), CommandError> {
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 在线曲库",
            ));
        }
        let Some(index) = self
            .plugin_runtimes
            .iter()
            .position(|runtime| runtime.manifest().id == record.plugin_id)
        else {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到可用的在线音乐 Lua 插件",
            ));
        };
        let Some(gateway) = self.gateway_at(index) else {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到可用的在线音乐 Lua 插件",
            ));
        };
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let record = record.clone();
        let spawned = thread::Builder::new()
            .name("lilt-online-favorite".into())
            .spawn(move || {
                let outcome =
                    run_online_favorite_worker(&gateway.source, gateway.options, &record, desired)
                        .map(Some);
                let _ = tx.send(OnlineTaskResult::FavoriteSet {
                    local_id,
                    desired,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            return Err(CommandError::new(
                "favorite_sync_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        Ok(())
    }

    fn start_local_favorite_sync(
        &mut self,
        track: &Track,
        local_id: &str,
        desired: bool,
    ) -> Result<(), CommandError> {
        let gateways = self.favorite_gateways(true);
        if gateways.is_empty() {
            return Err(CommandError::new(
                "plugin_missing",
                "未找到支持在线喜欢的 Lua 插件",
            ));
        }
        let local_id = local_id.to_string();
        let title = track.title.clone();
        let artist = track.display_artist().to_string();
        let album = track.display_album().to_string();
        let duration_ms = track.duration_ms;
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-local-favorite".into())
            .spawn(move || {
                let outcome = run_local_favorite_sync_worker(
                    gateways,
                    &title,
                    &artist,
                    &album,
                    duration_ms,
                    desired,
                );
                let _ = tx.send(OnlineTaskResult::FavoriteSet {
                    local_id: Some(local_id),
                    desired,
                    outcome,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        if let Err(error) = spawned {
            return Err(CommandError::new(
                "favorite_sync_failed",
                format!("无法启动后台任务：{error}"),
            ));
        }
        Ok(())
    }

    fn open_source_detail_panel(&mut self, id: &str) -> Result<(), CommandError> {
        let local_index = self.by_id.get(id).copied();
        let record = if local_index.is_some() {
            self.find_online_record_for_local(id)
        } else {
            self.find_online_record_by_id(id)
                .filter(|record| self.is_online_favorite(&record.id))
        };
        if local_index.is_none() && record.is_none() {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        }
        let title = local_index
            .map(|index| self.library[index].track.title.clone())
            .or_else(|| record.as_ref().map(|item| item.title.clone()))
            .unwrap_or_default();
        let origin = match (local_index.is_some(), record.is_some()) {
            (true, true) => "both",
            (true, false) => "local",
            _ => "online",
        };
        let local_detail = local_index
            .map(|index| {
                let path = Path::new(&self.library[index].track.id);
                match path.file_name().and_then(|name| name.to_str()) {
                    Some(name) if !name.is_empty() => format!("本地曲库 · {name}"),
                    _ => "本地曲库 · 已扫描的本地音乐文件".into(),
                }
            })
            .unwrap_or_default();
        let online_detail = record
            .map(|item| {
                let provider = if item.source_name.trim().is_empty() {
                    item.provider
                } else {
                    item.source_name
                };
                if self.state.online_logged_in {
                    format!("{provider} · 在线喜欢 · 账号已登录")
                } else {
                    format!("{provider} · 在线喜欢")
                }
            })
            .unwrap_or_default();
        self.state.source_detail_open = true;
        self.state.source_detail_title = title;
        self.state.source_detail_origin = origin.into();
        self.state.source_detail_local = local_detail;
        self.state.source_detail_online = online_detail;
        Ok(())
    }

    fn qr_gateway_index(&self) -> Option<usize> {
        self.account_gateway_index()
            .filter(|&index| self.gateway_supports_auth_at(index, "qr"))
    }

    fn cancel_qr_login_state(&mut self) {
        self.qr_login_generation = self.qr_login_generation.wrapping_add(1);
        self.qr_live_generation
            .store(self.qr_login_generation, Ordering::Relaxed);
        self.qr_auto_refreshes = 0;
        self.qr_last_auto_refresh = None;
        self.qr_session_refreshing = false;
        self.state.qr_state = "idle".into();
        self.state.qr_status = "尚未生成登录二维码".into();
        self.clear_qr_image();
    }

    fn clear_qr_image(&mut self) {
        self.state.qr_has_image = false;
        self.state.qr_image = MediaSource::new("");
    }

    /// Renew a server-confirmed expired code only while the account page is
    /// showing, at most three times in a row and never in a tight loop.
    fn maybe_auto_refresh_expired_qr(&mut self) {
        const MAX_AUTO_REFRESHES: u32 = 3;
        const MIN_INTERVAL: Duration = Duration::from_secs(5);
        if self.state.page != Page::Settings
            || self.state.settings_section != SettingsSection::Account
            || !self.lua_enabled
            || self.state.online_logged_in
            || !self.account_gateway_supports("qr")
        {
            return;
        }
        if self.qr_auto_refreshes >= MAX_AUTO_REFRESHES {
            return;
        }
        if self
            .qr_last_auto_refresh
            .is_some_and(|last| last.elapsed() < MIN_INTERVAL)
        {
            return;
        }
        self.qr_auto_refreshes += 1;
        self.qr_last_auto_refresh = Some(Instant::now());
        let _ = self.start_qr_login_internal();
    }

    fn start_qr_login_internal(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            let message = "先在设置中启用 Lua 在线曲库后再扫码登录".to_string();
            self.state.qr_state = "error".into();
            self.state.qr_status = message.clone();
            self.state.qr_has_image = false;
            self.state.qr_image = MediaSource::new("");
            return Err(CommandError::new("lua_disabled", message));
        }
        let Some(index) = self.qr_gateway_index() else {
            let message = if self.account_gateway_index().is_some() {
                "当前登录平台不支持二维码登录，请改选支持扫码的平台或使用 Cookie 登录".to_string()
            } else {
                "未找到可用的在线音乐 Lua 插件".to_string()
            };
            self.state.qr_state = "error".into();
            self.state.qr_status = message.clone();
            self.state.qr_has_image = false;
            self.state.qr_image = MediaSource::new("");
            return Err(CommandError::new(
                if self.account_gateway_index().is_some() {
                    "plugin_auth_unsupported"
                } else {
                    "plugin_missing"
                },
                message,
            ));
        };
        let Some(gateway) = self.gateway_at(index) else {
            let message = "未找到可用的在线音乐 Lua 插件".to_string();
            self.state.qr_state = "error".into();
            self.state.qr_status = message.clone();
            self.state.qr_has_image = false;
            self.state.qr_image = MediaSource::new("");
            return Err(CommandError::new("plugin_missing", message));
        };
        // Without an explicit network grant the plugin runtime is built with an
        // empty host allow-list, so qrKey fails with a generic upstream error.
        // Explain the real cause and reopen the consent prompt instead.
        let plugin_id = gateway.plugin_id.clone();
        let grant = self.persist.plugin_network_grants.get(&plugin_id).copied();
        if grant != Some(true) {
            let message = if grant == Some(false) {
                format!(
                    "{} 的联网权限已关闭，请在 设置 → Lua 插件 中开启后重试",
                    gateway.plugin_name
                )
            } else {
                format!(
                    "{} 尚未获得联网权限，请在弹窗中允许联网后重试",
                    gateway.plugin_name
                )
            };
            self.state.qr_state = "error".into();
            self.state.qr_status = message.clone();
            self.state.qr_has_image = false;
            self.state.qr_image = MediaSource::new("");
            let _ = <Backend as lilt::Commands>::open_plugin_consent(self, plugin_id);
            return Err(CommandError::new("plugin_network_required", message));
        }
        self.qr_login_generation = self.qr_login_generation.wrapping_add(1);
        let generation = self.qr_login_generation;
        self.qr_live_generation.store(generation, Ordering::Relaxed);
        self.state.qr_state = "loading".into();
        self.state.qr_status = "正在生成二维码…".into();
        self.clear_qr_image();
        self.qr_session_refreshing = false;
        let tx = self.online_task_tx.clone();
        let wake = self.wake.clone();
        let live = Arc::clone(&self.qr_live_generation);
        let spawned = thread::Builder::new()
            .name("lilt-qr-login".into())
            .spawn(move || {
                run_qr_login_worker(generation, gateway, live, tx, wake);
            });
        if let Err(error) = spawned {
            let message = format!("无法启动二维码登录：{error}");
            self.state.qr_state = "error".into();
            self.state.qr_status = message.clone();
            return Err(CommandError::new("qr_login_failed", message));
        }
        Ok(())
    }

    fn scan_plugins(&mut self) {
        self.state.plugin_note.clear();
        self.bump_lyric_lookup_generation();
        self.stop_streaming_current_before_cancel();
        self.cancel_active_online_stream();
        self.online_play_generation = self.online_play_generation.wrapping_add(1);
        let dir = plugins_dir();
        let _ = fs::create_dir_all(&dir);
        self.state.plugin_dir = dir.display().to_string();
        self.plugin_runtimes.clear();
        self.plugin_provider_info.clear();
        self.clear_online_results();
        self.invalidate_lyrics_lookup_state("在线插件环境已更新，请重新播放以继续查找歌词。");
        self.clear_online_account();
        let mut pending_consent: Option<(String, String, String, String, bool)> = None;
        let mut network_info: HashMap<String, PluginNetworkInfo> = HashMap::new();
        let mut folders: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        folders.sort();
        let mut rows: Vec<PluginRow> = Vec::new();
        let mut failures = 0usize;
        let mut rollback_notes: Vec<String> = Vec::new();
        for folder in folders {
            if folder
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('.'))
            {
                continue;
            }
            let active_dir = match plugin_versions::active_plugin_dir(&folder) {
                Some(active) => active,
                None => {
                    // A broken `current` pointer with a retained previous
                    // version is repaired by rolling back, not dropped.
                    if plugin_versions::read_pointer(&folder, plugin_versions::CURRENT_POINTER)
                        .is_some()
                        && let Some((_, dir)) = plugin_versions::rollback_to_previous(&folder)
                    {
                        dir
                    } else {
                        continue;
                    }
                }
            };
            let fallback_id = folder
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("plugin")
                .to_string();
            let versions_root = folder.join(plugin_versions::VERSIONS_DIR);
            let mut active_dir = active_dir;
            let mut tried_dirs: Vec<PathBuf> = vec![active_dir.clone()];
            let mut last_error: Option<String> = None;
            let mut loaded: Option<ScannedPlugin> = None;
            for _attempt in 0..3 {
                let attempt: Result<ScannedPlugin, String> = (|| {
                    let source = PluginSource::load_dir(&active_dir)
                        .map_err(|error| format!("清单无效：{error}"))?;
                    let id = source.manifest.id.clone();
                    let name = source.manifest.name.clone();
                    let version = source.manifest.version.clone();
                    let description = source.manifest.description.clone();
                    let api_version = source.manifest.api_version;
                    let permissions = describe_permissions(&source.manifest.permissions);
                    let network_hosts = source.manifest.permissions.network.clone();
                    let has_network = !network_hosts.is_empty();
                    let storage = source.manifest.permissions.storage;
                    let provider = source
                        .manifest
                        .provider
                        .clone()
                        .unwrap_or_else(|| "gateway".into());
                    let meta = format!("{id} · v{version} · {provider} · Lua");
                    let grant = self.persist.plugin_network_grants.get(&id).copied();
                    let needs_consent = has_network && grant.is_none();
                    let network_allowed = !has_network || grant.unwrap_or(false);
                    let disabled = self.persist.disabled_plugins.contains(&id);
                    let mut source = source;
                    if !network_allowed {
                        // Until the user grants network access (or after a
                        // denial), the sandbox sees an empty allow-list so
                        // host.http and download_media refuse every host.
                        source.manifest.permissions.network.clear();
                    }
                    let (runtime, describe_value) = if disabled {
                        (None, None)
                    } else {
                        let options = RuntimeOptions {
                            data_dir: Some(data_dir().join("plugin_data").join(&id)),
                            ..RuntimeOptions::default()
                        };
                        let mut runtime = PluginRuntime::with_options(&source, options)
                            .map_err(|error| format!("加载失败：{error}"))?;
                        let value = runtime
                            .describe()
                            .map_err(|error| format!("describe 失败：{error}"))?;
                        (Some(runtime), Some(value))
                    };
                    Ok(ScannedPlugin {
                        id,
                        name,
                        version,
                        description,
                        api_version,
                        permissions,
                        network_hosts,
                        has_network,
                        storage,
                        provider,
                        meta,
                        needs_consent,
                        network_allowed,
                        runtime,
                        describe_value,
                    })
                })();
                match attempt {
                    Ok(plugin) => {
                        loaded = Some(plugin);
                        break;
                    }
                    Err(error) => {
                        last_error = Some(error.clone());
                        let can_rollback =
                            active_dir != folder && active_dir.starts_with(&versions_root);
                        if can_rollback {
                            let previous = plugin_versions::previous_plugin_dir(&folder);
                            if let Some((prev_name, prev_dir)) = previous
                                && !tried_dirs.iter().any(|dir| dir == &prev_dir)
                                && plugin_versions::rollback_to_previous(&folder).is_some()
                            {
                                let failed_name = active_dir
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or("?")
                                    .to_string();
                                rollback_notes.push(format!(
                                    "{fallback_id}：{failed_name} 启动失败，已回滚到 {prev_name}"
                                ));
                                active_dir = prev_dir;
                                tried_dirs.push(active_dir.clone());
                                continue;
                            }
                        }
                        break;
                    }
                }
            }
            let Some(plugin) = loaded else {
                failures += 1;
                let enabled = !self.persist.disabled_plugins.contains(&fallback_id);
                rows.push(PluginRow {
                    id: fallback_id.clone(),
                    name: fallback_id,
                    version: "—".into(),
                    status: last_error.unwrap_or_else(|| "加载失败".into()),
                    permissions: String::new(),
                    description: String::new(),
                    ok: false,
                    enabled,
                    network: false,
                    network_allowed: true,
                });
                continue;
            };
            let id = plugin.id.clone();
            if plugin.has_network {
                network_info.insert(
                    id.clone(),
                    PluginNetworkInfo {
                        meta: plugin.meta.clone(),
                        hosts: plugin.network_hosts.clone(),
                        storage: plugin.storage,
                    },
                );
            }
            let network_allowed = plugin.network_allowed;
            if self.persist.disabled_plugins.contains(&id) {
                rows.push(PluginRow {
                    id,
                    name: plugin.name.clone(),
                    version: plugin.version.clone(),
                    status: "已禁用".into(),
                    permissions: plugin.permissions.clone(),
                    description: plugin.description.clone(),
                    ok: true,
                    enabled: false,
                    network: plugin.has_network,
                    network_allowed,
                });
                continue;
            }
            if plugin.needs_consent && pending_consent.is_none() {
                let hosts = plugin
                    .network_hosts
                    .iter()
                    .map(|host| format!("• {host}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                pending_consent = Some((
                    id.clone(),
                    plugin.name.clone(),
                    plugin.meta.clone(),
                    hosts,
                    plugin.storage,
                ));
            }
            let value = plugin
                .describe_value
                .as_ref()
                .expect("enabled plugins are described");
            if let Some(info) = parse_provider_describe(value, Some(plugin.provider.as_str())) {
                self.plugin_provider_info.insert(id.clone(), info);
            }
            rows.push(PluginRow {
                id,
                name: plugin.name,
                version: plugin.version,
                status: format!("已加载 · API v{}", plugin.api_version),
                permissions: plugin.permissions,
                description: describe_plugin(value),
                ok: true,
                enabled: true,
                network: plugin.has_network,
                network_allowed,
            });
            if let Some(runtime) = plugin.runtime {
                self.plugin_runtimes.push(runtime);
            }
        }
        if let Some((id, name, meta, hosts, storage)) = pending_consent {
            self.state.plugin_consent_pending = true;
            self.state.plugin_consent_id = id;
            self.state.plugin_consent_name = name;
            self.state.plugin_consent_meta = meta;
            self.state.plugin_consent_hosts = hosts;
            self.state.plugin_consent_storage = storage;
            self.state.plugin_consent_allow = true;
        } else {
            self.state.plugin_consent_pending = false;
            self.state.plugin_consent_id.clear();
            self.state.plugin_consent_name.clear();
            self.state.plugin_consent_meta.clear();
            self.state.plugin_consent_hosts.clear();
            self.state.plugin_consent_storage = false;
            self.state.plugin_consent_allow = true;
        }
        self.plugin_network_info = network_info;
        self.refresh_online_provider_name();
        if self.lua_enabled {
            // Stale likes from a gateway that no longer feeds "My Likes"
            // (for example a video platform updated to expose favorites as
            // playlist folders) must disappear as soon as plugins reload,
            // without waiting for the Favorites tab to start a new sync.
            self.prune_online_favorites_sources();
        }
        let count = rows.len();
        self.state.plugin_count = format!("{count} 个插件已安装");
        let loaded = rows.iter().filter(|row| row.ok && row.enabled).count();
        let disabled = rows.iter().filter(|row| !row.enabled).count();
        self.state.has_plugins = count > 0;
        self.state.plugins = rows;
        if !rollback_notes.is_empty() {
            self.state.plugin_note = rollback_notes.join("；");
        }
        self.refresh_plugin_update_rows();
        self.state.lua_status = if count == 0 {
            format!(
                "未发现插件。把含 manifest.json 的插件文件夹放进 {} 后重新加载。",
                dir.display()
            )
        } else if failures == 0 && disabled == 0 {
            format!("已加载 {loaded} 个本地插件 · 全部已启用")
        } else if failures == 0 {
            format!("发现 {count} 个本地插件 · {loaded} 个已启用 · {disabled} 个已禁用")
        } else {
            format!(
                "发现 {count} 个插件，其中 {failures} 个未通过校验 · {loaded} 个已启用 · {disabled} 个已禁用"
            )
        };
        if self.lua_enabled {
            // Online favorites sync is deferred until the Favorites tab is
            // opened (maybe_start_online_favorites_sync) so launch does not
            // burst the gateway with paged favorites requests.
        }
    }

    fn refresh_store_rows(&mut self) {
        let installed = installed_plugins_on_disk();
        let rows: Vec<StorePluginRow> = self
            .store_entries
            .iter()
            .map(|entry| {
                let installed_version = installed.get(&entry.id);
                let status = match installed_version {
                    Some(version) if version == &entry.version => "已安装".to_string(),
                    Some(version) => match update::compare_versions(&entry.version, version) {
                        Some(std::cmp::Ordering::Greater) => {
                            format!("已安装 v{version}，可更新到 v{}", entry.version)
                        }
                        Some(_) => "已安装（高于商店）".to_string(),
                        None => "已安装".to_string(),
                    },
                    None => "未安装".to_string(),
                };
                StorePluginRow {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    version: entry.version.clone(),
                    description: entry.description.clone(),
                    permissions: entry.permissions.clone(),
                    status,
                    installed: installed_version.is_some(),
                }
            })
            .collect();
        self.state.has_plugin_store = !rows.is_empty();
        self.state.plugin_store = rows;
    }

    /// Recompute the installed-plugin update list from the loaded store index
    /// and the active version directories on disk.
    fn refresh_plugin_update_rows(&mut self) {
        let installed = installed_plugin_records();
        let store_known = !self.store_entries.is_empty();
        let mut rows = Vec::with_capacity(installed.len());
        let mut updatable = 0i64;
        for record in &installed {
            let entry = self
                .store_entries
                .iter()
                .find(|entry| entry.id == record.id);
            let (latest, status, can_update) = match entry {
                None if !store_known => (String::new(), "未检查".to_string(), false),
                None => (String::new(), "仓库未收录".to_string(), false),
                Some(entry) => {
                    let order = update::compare_versions(&entry.version, &record.version);
                    let can_update = order == Some(std::cmp::Ordering::Greater);
                    let status = if entry.version == record.version {
                        "已是最新".to_string()
                    } else if can_update {
                        format!("可更新到 v{}", entry.version)
                    } else if order.is_some() {
                        "高于仓库版本".to_string()
                    } else {
                        "无法比较".to_string()
                    };
                    (entry.version.clone(), status, can_update)
                }
            };
            if can_update {
                updatable += 1;
            }
            rows.push(PluginUpdateRow {
                id: record.id.clone(),
                name: record.name.clone(),
                installed_version: record.version.clone(),
                latest_version: latest,
                status,
                updatable: can_update,
            });
        }
        self.state.has_plugin_updates = updatable > 0;
        self.state.plugin_update_available = updatable;
        self.state.plugin_updates = rows;
    }

    fn build_diagnostic_log(&self, current: &str) -> String {
        let mut roots: Vec<String> = Vec::new();
        for var in ["USERPROFILE", "HOME"] {
            if let Some(value) = std::env::var_os(var) {
                let text = value.to_string_lossy().to_string();
                if !text.trim().is_empty() {
                    roots.push(text);
                }
            }
        }
        let data = data_dir().display().to_string();
        roots.push(data.clone());
        roots.push(self.state.folder.clone());
        roots.push(self.state.plugin_dir.clone());
        let clean = |value: &str| sanitize_diagnostic_text(value, &roots);
        let tail_chars = |value: &str, limit: usize| -> String {
            let count = value.chars().count();
            if count <= limit {
                value.to_string()
            } else {
                value.chars().skip(count - limit).collect()
            }
        };
        let mut out = String::new();
        out.push_str("# Sulafat / 天琴 diagnostic log (sensitive values redacted)\n");
        out.push_str(&format!("exported_at_unix: {}\n", now_secs()));
        out.push_str(&format!("app_version: {}\n", clean(current)));
        out.push_str(&format!(
            "platform: {}\n",
            clean(&self.state.platform_label)
        ));
        out.push_str(&format!("data_dir: {}\n", clean(&data)));
        out.push_str(&format!(
            "appearance: {}\n",
            appearance_key(&self.state.appearance)
        ));
        out.push_str(&format!(
            "online_quality: {}\n",
            online_quality_key(&self.state.online_quality)
        ));
        out.push_str(&format!("backend_revision: {}\n", self.revision));
        out.push_str(&format!(
            "library_tracks: {} · albums: {} · artists: {}\n",
            self.library.len(),
            self.album_entries().len(),
            self.artist_entries().len()
        ));
        out.push_str(&format!(
            "queue_items: {} · queue_page: {} · filtered_rows: {} · playlists: {}\n",
            self.queue.len(),
            self.queue_page + 1,
            self.filtered.len(),
            self.persist.playlists.len()
        ));
        out.push_str(&format!(
            "page: {:?} · library_tab: {:?} · settings_section: {:?}\n",
            self.state.page, self.state.library_tab, self.state.settings_section
        ));
        out.push_str(&format!(
            "playing: {} · paused: {} · progress: {} · position: {} · duration: {}\n",
            self.state.playing,
            !self.state.playing && self.state.has_current,
            self.state.progress,
            self.state.position_label,
            self.state.duration_label
        ));
        out.push_str(&format!(
            "volume: {} · mode: {} · scanning: {} · has_lyrics: {} · lyric_source: {}\n",
            self.state.volume,
            self.state.mode_label,
            self.state.scanning,
            self.state.has_lyrics,
            clean(&self.state.lyric_source)
        ));
        out.push_str(&format!(
            "lua_enabled: {} · plugins: {} · plugin_store_busy: {} · consent_pending: {}\n",
            self.lua_enabled,
            self.state.plugins.len(),
            self.state.plugin_store_busy,
            self.state.plugin_consent_pending
        ));
        out.push_str(&format!(
            "storage_android: {} · online_logged_in: {}\n",
            self.state.storage_android, self.state.online_logged_in
        ));
        if let Some(error) = &self.audio_error {
            out.push_str(&format!("audio_error: {}\n", clean(error)));
        }
        for (label, value) in [
            ("status", self.state.status.as_str()),
            ("feedback", self.state.feedback.as_str()),
            (
                "online_search_status",
                self.state.online_search_status.as_str(),
            ),
            ("online_play_status", self.state.online_play_status.as_str()),
            ("online_provider", self.state.online_provider.as_str()),
            ("lyric_note", self.state.lyric_note.as_str()),
            ("update_note", self.state.update_note.as_str()),
            ("plugin_note", self.state.plugin_note.as_str()),
            (
                "plugin_store_status",
                self.state.plugin_store_status.as_str(),
            ),
            ("lua_status", self.state.lua_status.as_str()),
            ("lua_console_note", self.state.lua_console_note.as_str()),
        ] {
            if !value.trim().is_empty() {
                out.push_str(&format!("{label}: {}\n", clean(value)));
            }
        }
        if !self.state.query.trim().is_empty() {
            out.push_str("query: <redacted>\n");
        }
        if !self.state.online_account.trim().is_empty() {
            out.push_str("online_account: <redacted>\n");
        }
        out.push_str("\n[plugins]\n");
        if self.state.plugins.is_empty() {
            out.push_str("(none)\n");
        }
        for row in &self.state.plugins {
            out.push_str(&format!(
                "- {} v{} ok={} enabled={} network={} network_allowed={} status={}\n",
                clean(&row.id),
                clean(&row.version),
                row.ok,
                row.enabled,
                row.network,
                row.network_allowed,
                clean(&row.status)
            ));
        }
        out.push_str("\n[host_rate_limit]\n");
        let rate_metrics = lilt_lua::plugin_rate_limit_snapshot();
        if rate_metrics.is_empty() {
            out.push_str("(none)\n");
        }
        for (plugin_id, metrics) in rate_metrics {
            out.push_str(&format!(
                "- {} requests={} waits={} rejections={} upstream_429={}\n",
                clean(&plugin_id),
                metrics.total_requests,
                metrics.rate_limit_waits,
                metrics.rate_limit_rejections,
                metrics.upstream_429_responses
            ));
        }
        out.push_str("\n[lua_console_output]\n");
        if self.state.lua_console_output.trim().is_empty() {
            out.push_str("(empty)\n");
        } else {
            out.push_str(&clean(&tail_chars(&self.state.lua_console_output, 4_000)));
            out.push('\n');
        }
        out.push_str("\n[plugin_logs_tail]\n");
        if self.state.lua_console_logs.trim().is_empty() {
            out.push_str("(empty)\n");
        } else {
            out.push_str(&clean(&tail_chars(&self.state.lua_console_logs, 8_000)));
            out.push('\n');
        }
        out
    }

    fn drain_plugin_logs(&mut self) {
        let mut blocks = Vec::new();
        for runtime in &mut self.plugin_runtimes {
            let plugin_id = runtime.manifest().id.clone();
            let logs = runtime.take_logs();
            if !logs.is_empty() {
                blocks.push(format_plugin_logs(&plugin_id, logs));
            }
        }
        for block in blocks {
            append_console_logs(&mut self.state.lua_console_logs, &block);
        }
    }
}

fn gateway_error_text(value: &serde_json::Value) -> String {
    let Some(error) = value.get("error") else {
        return "请求失败".into();
    };
    let code = error.get("code").and_then(serde_json::Value::as_i64);
    let http = error.get("httpStatus").and_then(serde_json::Value::as_i64);
    if matches!(code, Some(40 | 41 | 44 | 401)) || http == Some(401) {
        "需要登录，或登录状态已失效".into()
    } else if matches!(code, Some(405 | 406 | 429 | -460)) || http == Some(429) {
        "请求过于频繁，请稍后再试".into()
    } else if matches!(code, Some(500..=599)) || matches!(http, Some(500..=599)) {
        "上游响应异常，请稍后再试".into()
    } else if code == Some(70) {
        "当前歌曲或音质不可用".into()
    } else {
        "上游请求失败".into()
    }
}

fn lyric_search_query(title: &str, artist: &str) -> String {
    let title = title.trim();
    let artist = artist.trim();
    let artist = if artist.is_empty() || artist == "未知艺术家" || artist == "未知专辑" {
        ""
    } else {
        artist
    };
    match (title.is_empty(), artist.is_empty()) {
        (false, false) => format!("{title} {artist}"),
        (false, true) => title.to_string(),
        (true, false) => artist.to_string(),
        (true, true) => String::new(),
    }
}

fn local_media_gateway_order(linked_plugin: Option<&str>, plugin_ids: &[String]) -> Vec<usize> {
    let mut order = Vec::with_capacity(plugin_ids.len());
    if let Some(linked_plugin) = linked_plugin
        && let Some(index) = plugin_ids
            .iter()
            .position(|plugin_id| plugin_id == linked_plugin)
    {
        order.push(index);
    }
    for index in 0..plugin_ids.len() {
        if !order.contains(&index) {
            order.push(index);
        }
    }
    order
}

/// Fill missing translations on existing local lyric lines from an online
/// lyric track. Original timestamps and text are never replaced.
fn merge_lyric_translations(local: &mut [LyricEntry], online: &[LyricEntry]) -> bool {
    let mut changed = false;
    for line in local.iter_mut() {
        if line.time_ms == 0
            || line
                .translation
                .as_deref()
                .is_some_and(|text| !text.trim().is_empty())
        {
            continue;
        }
        if let Some(best) = online
            .iter()
            .filter(|item| item.time_ms > 0)
            .min_by_key(|item| item.time_ms.abs_diff(line.time_ms))
            && best.time_ms.abs_diff(line.time_ms) <= 1_000
            && let Some(translation) = best
                .translation
                .as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
        {
            line.translation = Some(translation.to_string());
            changed = true;
        }
    }
    changed
}

/// Search phrases for completing a local track's missing cover/lyrics, from
/// the existing title+artist query to a title+album or title-only fallback.
/// Gateways may rank covers and live versions above the original, so the
/// caller pages through results and matches them against the local tags.
fn local_media_search_queries(title: &str, artist: &str, album: &str) -> Vec<String> {
    let title = title.trim();
    let artist = artist.trim();
    let album = album.trim();
    let artist = if artist.is_empty() || artist == "未知艺术家" || artist == "未知专辑" {
        ""
    } else {
        artist
    };
    let album = if album.is_empty() || album == "未知专辑" {
        ""
    } else {
        album
    };
    let mut queries = Vec::new();
    let mut push = |query: String| {
        let query = query.trim().to_string();
        if !query.is_empty() && !queries.contains(&query) {
            queries.push(query);
        }
    };
    push(lyric_search_query(title, artist));
    if !title.is_empty() {
        let mut specific = title.to_string();
        if !artist.is_empty() {
            specific.push(' ');
            specific.push_str(artist);
        }
        if !album.is_empty() {
            specific.push(' ');
            specific.push_str(album);
        }
        push(specific);
        if !album.is_empty() {
            push(format!("{title} {album}"));
        }
        push(title.to_string());
    }
    queries
}

fn normalize_lyric_match(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Best search hit for an online lyric lookup: titles must match (exactly or
/// by containment); artist must agree when both sides carry one, and an
/// implausible duration gap (live/remix/cover) is rejected instead of merely
/// scoring lower.
fn pick_online_song_entry(
    songs: &[serde_json::Value],
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Option<serde_json::Value> {
    let title_key = normalize_lyric_match(title);
    if title_key.is_empty() {
        return None;
    }
    let artist_key = if artist.trim() == "未知艺术家" {
        String::new()
    } else {
        normalize_lyric_match(artist)
    };
    let local_artist_tokens = artist_tokens(artist);
    let album_key = if album.trim() == "未知专辑" {
        String::new()
    } else {
        normalize_lyric_match(album)
    };
    let mut best: Option<(i32, usize)> = None;
    for (index, song) in songs.iter().enumerate() {
        let Some(id) = song
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            continue;
        };
        let _ = id;
        let candidate_title = song
            .get("title")
            .and_then(serde_json::Value::as_str)
            .map(normalize_lyric_match)
            .unwrap_or_default();
        if candidate_title.is_empty() {
            continue;
        }
        let mut score = 0i32;
        if candidate_title == title_key {
            score += 30;
        } else if candidate_title.contains(&title_key) || title_key.contains(&candidate_title) {
            score += 10;
        } else {
            continue;
        }
        let candidate_artist = song
            .get("artists")
            .and_then(serde_json::Value::as_array)
            .map(|artists| {
                artists
                    .iter()
                    .filter_map(|item| item.get("name").and_then(serde_json::Value::as_str))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .or_else(|| {
                song.get("artist")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            })
            .map(|names| normalize_lyric_match(&names))
            .unwrap_or_default();
        if !artist_key.is_empty() && !candidate_artist.is_empty() {
            let candidate_tokens = artist_tokens_from_normalized(&candidate_artist);
            let matches = candidate_artist.contains(&artist_key)
                || artist_key.contains(&candidate_artist)
                || (!local_artist_tokens.is_empty()
                    && !candidate_tokens.is_empty()
                    && !local_artist_tokens.is_disjoint(&candidate_tokens));
            if !matches {
                continue;
            }
            score += 12;
        }
        let candidate_album = song
            .get("albumName")
            .and_then(serde_json::Value::as_str)
            .map(normalize_lyric_match)
            .unwrap_or_default();
        if !album_key.is_empty() && candidate_album == album_key {
            score += 3;
        }
        let candidate_duration = song
            .get("durationMs")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if duration_ms > 0 && candidate_duration > 0 {
            let diff = duration_ms.abs_diff(candidate_duration);
            if diff > 10_000 {
                continue;
            }
            score += match diff {
                0..=1_500 => 6,
                1_501..=3_000 => 4,
                3_001..=6_000 => 2,
                _ => 1,
            };
        }
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, index));
        }
    }
    best.map(|(_, index)| songs[index].clone())
}

/// Tokenize an already-normalized artist string (no separators remain), used
/// only to compare multi-artist credits on both sides.
fn artist_tokens_from_normalized(value: &str) -> HashSet<String> {
    let mut tokens = HashSet::new();
    if value.chars().count() >= 2 {
        tokens.insert(value.to_string());
    }
    tokens
}

#[cfg(test)]
fn pick_online_song(
    songs: &[serde_json::Value],
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Option<String> {
    pick_online_song_entry(songs, title, artist, album, duration_ms).and_then(|entry| {
        entry
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    })
}

fn local_media_cache_key(track: &Track) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    track.id.hash(&mut hasher);
    track.title.hash(&mut hasher);
    track.artist.hash(&mut hasher);
    track.duration_ms.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn cover_file_extension(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(&[0xFF, 0xD8]) {
        Some("jpg")
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if data.starts_with(b"RIFF") && data.len() >= 12 && &data[8..12] == b"WEBP" {
        Some("webp")
    } else if data.starts_with(b"GIF8") {
        Some("gif")
    } else if data.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

fn find_cover_file(prefix: &str, key: &str) -> Option<PathBuf> {
    let dir = covers_root();
    for ext in ["jpg", "png", "webp", "gif", "bmp"] {
        let path = dir.join(format!("{prefix}_{key}.{ext}"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn save_cover_file(prefix: &str, key: &str, data: &[u8]) -> Option<PathBuf> {
    if data.is_empty() {
        return None;
    }
    let ext = cover_file_extension(data)?;
    let dir = covers_root();
    fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{prefix}_{key}.{ext}"));
    let temp = dir.join(format!(
        ".{prefix}_{key}.{ext}.tmp-{}-{}",
        std::process::id(),
        NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    if fs::write(&temp, data).is_err() {
        let _ = fs::remove_file(&temp);
        return None;
    }
    if stream_cache::atomic_replace(&temp, &path).is_err() {
        let _ = fs::remove_file(&temp);
        if !path.is_file() {
            return None;
        }
    }
    Some(path)
}

fn local_online_cover_path(key: &str) -> Option<PathBuf> {
    find_cover_file("online_local", key)
}

fn save_local_online_cover(key: &str, data: &[u8]) -> Option<PathBuf> {
    save_cover_file("online_local", key, data)
}

fn artist_avatar_cache_key(artist: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    lilt_domain::normalize(artist).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn artist_cover_path(key: &str) -> Option<PathBuf> {
    find_cover_file("artist_online", key)
}

fn save_artist_cover(key: &str, data: &[u8]) -> Option<PathBuf> {
    save_cover_file("artist_online", key, data)
}

fn artist_album_cover_key(plugin_id: &str, remote_id: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    plugin_id.hash(&mut hasher);
    remote_id.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn artist_album_cover_path(plugin_id: &str, remote_id: &str) -> Option<PathBuf> {
    find_cover_file(
        "online_album",
        &artist_album_cover_key(plugin_id, remote_id),
    )
}

fn save_artist_album_cover(plugin_id: &str, remote_id: &str, data: &[u8]) -> Option<PathBuf> {
    save_cover_file(
        "online_album",
        &artist_album_cover_key(plugin_id, remote_id),
        data,
    )
}

fn local_online_lyric_path(key: &str) -> PathBuf {
    lyrics_cache_root().join(format!("online_local_{key}.json"))
}

fn load_local_online_lyric(key: &str) -> Option<OnlineLyric> {
    let bytes = fs::read(local_online_lyric_path(key)).ok()?;
    let lyric: OnlineLyric = serde_json::from_slice(&bytes).ok()?;
    (!lyric.lines.is_empty()).then_some(lyric)
}

fn save_local_online_lyric(key: &str, lyric: &OnlineLyric) -> bool {
    let path = local_online_lyric_path(key);
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec(lyric) else {
        return false;
    };
    let temp = parent.join(format!(
        ".online_local_{key}.json.tmp-{}-{}",
        std::process::id(),
        NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    if fs::write(&temp, &bytes).is_err() {
        let _ = fs::remove_file(&temp);
        return false;
    }
    if stream_cache::atomic_replace(&temp, &path).is_err() {
        let _ = fs::remove_file(&temp);
        return path.is_file();
    }
    true
}

fn entry_cover_url(entry: &serde_json::Value) -> Option<String> {
    [
        "coverUrl",
        "cover_url",
        "cover",
        "picUrl",
        "pic_url",
        "albumCover",
    ]
    .iter()
    .find_map(|key| {
        entry
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|url| url.starts_with("https://"))
            .map(str::to_string)
    })
}

const LOCAL_MEDIA_SEARCH_PAGE_SIZE: usize = 30;
const LOCAL_MEDIA_SEARCH_MAX_RESULTS: usize = 90;
const LOCAL_MEDIA_SEARCH_PAGE_DELAY_MS: u64 = 300;
const LOCAL_MEDIA_RETRY_ATTEMPTS: usize = 3;
const LOCAL_MEDIA_RETRY_DELAYS_MS: [u64; 2] = [700, 1_800];

#[derive(Debug)]
enum GatewayCallFailure {
    Plugin(PluginError),
    Gateway(serde_json::Value),
    /// The surrounding worker scope was cancelled; callers stop silently.
    Cancelled,
}

impl GatewayCallFailure {
    fn is_transient(&self) -> bool {
        match self {
            Self::Plugin(error) => {
                matches!(error, PluginError::Network(_) | PluginError::Timeout(_))
            }
            Self::Gateway(value) => gateway_error_is_transient(value),
            Self::Cancelled => false,
        }
    }
}

fn gateway_error_is_transient(value: &serde_json::Value) -> bool {
    let Some(error) = value.get("error") else {
        return false;
    };
    let code = error.get("code").and_then(serde_json::Value::as_i64);
    let http = error.get("httpStatus").and_then(serde_json::Value::as_i64);
    if matches!(code, Some(405 | 406 | 429 | -460))
        || http == Some(429)
        || matches!(code, Some(500..=599))
        || matches!(http, Some(500..=599))
    {
        return true;
    }
    code.is_none()
        && http.is_none()
        && error.get("reason").and_then(serde_json::Value::as_str) == Some("Request failed")
}

fn retry_gateway_call<F, S>(call: F, sleep: S) -> Result<serde_json::Value, GatewayCallFailure>
where
    F: FnMut() -> Result<serde_json::Value, PluginError>,
    S: FnMut(Duration),
{
    retry_gateway_call_cancellable(call, sleep, None)
}

/// Retry transient gateway failures while a worker scope is active. Checks
/// cancellation before every attempt and during the backoff wait, returning
/// `GatewayCallFailure::Cancelled` instead of starting another attempt.
fn retry_gateway_call_cancellable<F, S>(
    mut call: F,
    mut sleep: S,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value, GatewayCallFailure>
where
    F: FnMut() -> Result<serde_json::Value, PluginError>,
    S: FnMut(Duration),
{
    let mut attempt = 0usize;
    loop {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(GatewayCallFailure::Cancelled);
        }
        let failure = match call() {
            Ok(value) if value.get("error").is_some() => GatewayCallFailure::Gateway(value),
            Ok(value) => return Ok(value),
            Err(error) => GatewayCallFailure::Plugin(error),
        };
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(GatewayCallFailure::Cancelled);
        }
        if attempt + 1 >= LOCAL_MEDIA_RETRY_ATTEMPTS || !failure.is_transient() {
            return Err(failure);
        }
        if let Some(delay) = LOCAL_MEDIA_RETRY_DELAYS_MS.get(attempt) {
            sleep(Duration::from_millis(*delay));
        }
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(GatewayCallFailure::Cancelled);
        }
        attempt += 1;
    }
}

/// Cancellable retry helper for workers: the backoff wait wakes early when
/// the scope is cancelled.
fn retry_gateway_call_for<F>(
    call: F,
    cancel: &CancelToken,
) -> Result<serde_json::Value, GatewayCallFailure>
where
    F: FnMut() -> Result<serde_json::Value, PluginError>,
{
    retry_gateway_call_cancellable(
        call,
        |delay| {
            cancel.sleep(delay);
        },
        Some(cancel),
    )
}

fn local_media_search_failure_message(failure: GatewayCallFailure) -> String {
    match failure {
        GatewayCallFailure::Plugin(error) => {
            format!("在线搜索失败：{}", network_error_text(&error.to_string()))
        }
        GatewayCallFailure::Gateway(value) => {
            format!("在线搜索失败：{}", gateway_error_text(&value))
        }
        GatewayCallFailure::Cancelled => "已取消".into(),
    }
}

fn local_media_lyrics_failure_message(failure: GatewayCallFailure) -> String {
    match failure {
        GatewayCallFailure::Plugin(error) => format!(
            "在线歌词请求失败：{}",
            network_error_text(&error.to_string())
        ),
        GatewayCallFailure::Gateway(value) => {
            let code = value
                .get("error")
                .and_then(|error| error.get("code"))
                .and_then(serde_json::Value::as_i64);
            if code == Some(70) {
                "在线来源没有提供逐行歌词。".into()
            } else {
                format!("在线歌词请求失败：{}", gateway_error_text(&value))
            }
        }
        GatewayCallFailure::Cancelled => "已取消".into(),
    }
}

/// Search one phrase and page through enough results for strict local-tag
/// matching. Some providers rank covers, piano versions or live recordings
/// above the original release, so the first ten hits are not enough.
#[allow(clippy::too_many_arguments)]
fn search_lyric_song_entry(
    runtime: &mut PluginRuntime,
    provider: &str,
    query: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    cancel: &CancelToken,
) -> Result<Option<serde_json::Value>, String> {
    let mut candidates = Vec::new();
    let mut offset = 0usize;
    // Providers may clamp the requested limit below our page size, so keep
    // advancing until a page is empty (bounded by the total result cap).
    while offset < LOCAL_MEDIA_SEARCH_MAX_RESULTS {
        if cancel.is_cancelled() {
            return Err("已取消".into());
        }
        if offset > 0 && cancel.sleep(Duration::from_millis(LOCAL_MEDIA_SEARCH_PAGE_DELAY_MS)) {
            return Err("已取消".into());
        }
        let value = retry_gateway_call_for(
            || runtime.search_songs(provider, query, LOCAL_MEDIA_SEARCH_PAGE_SIZE, offset),
            cancel,
        )
        .map_err(local_media_search_failure_message)?;
        let Some(songs) = value.get("songs").and_then(serde_json::Value::as_array) else {
            break;
        };
        if songs.is_empty() {
            break;
        }
        let received = songs.len();
        candidates.extend(songs.iter().cloned());
        offset += received;
    }
    Ok(pick_online_song_entry(
        &candidates,
        title,
        artist,
        album,
        duration_ms,
    ))
}

#[derive(Clone)]
struct LocalMediaGateway {
    source: PluginSource,
    options: RuntimeOptions,
    provider: String,
    plugin_name: String,
    linked_remote_id: Option<String>,
    search: bool,
    lyrics: bool,
}

/// Whether a gateway is a candidate for the outstanding needs, and which
/// capabilities it brings. Cover and lyrics are independent: a search-only
/// gateway still supplies a missing cover while another source supplies lyrics.
fn local_media_gateway_fit(
    need_cover: bool,
    need_lyrics: bool,
    need_translation: bool,
    search: bool,
    lyrics: bool,
    has_remote_id: bool,
) -> Option<(bool, bool)> {
    let can_cover = need_cover && search;
    let can_lyrics = (need_lyrics || need_translation) && lyrics && (has_remote_id || search);
    (can_cover || can_lyrics).then_some((can_cover, can_lyrics))
}

fn lyric_has_translation(lyric: &OnlineLyric) -> bool {
    lyric.lines.iter().any(|line| {
        line.translation
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
    })
}

struct LocalMediaOutcome {
    cover: Option<PathBuf>,
    lyric: Option<Result<OnlineLyric, String>>,
}

/// Worker-side local media completion: tries the linked gateway first and
/// falls back to the remaining enabled gateways until every outstanding cover,
/// lyrics or translation need is satisfied. Each gateway is only asked for
/// the needs that remain and that it can actually serve.
#[allow(clippy::too_many_arguments)]
/// Single runner for local cover/lyric lookups. A newer track replaces the
/// pending job and cancels the running one at its next checkpoint.
fn run_local_media_flight(
    flight: Arc<FlightQueue<LocalMediaJob>>,
    tx: Sender<LyricLookupResult>,
    wake: Option<Waker>,
) {
    while let Some(job) = flight.next() {
        if job.cancel.is_cancelled() {
            continue;
        }
        let outcome = catch_worker_panic(|| {
            lookup_local_media_worker(
                &job.gateways,
                &job.title,
                &job.artist,
                &job.album,
                job.duration_ms,
                job.need_cover,
                job.need_lyrics,
                job.need_translation,
                job.cache_key.as_deref(),
                job.sidecar_target.as_ref(),
                &job.cancel,
            )
        })
        .unwrap_or(LocalMediaOutcome {
            cover: None,
            lyric: job
                .wants_lyric_error
                .then(|| Err("在线歌词/封面后台任务异常终止".into())),
        });
        if job.cancel.is_cancelled() {
            continue;
        }
        let _ = tx.send(LyricLookupResult {
            track_id: job.track_id,
            generation: job.generation,
            cover: outcome.cover,
            lyric: outcome.lyric,
        });
        if let Some(wake) = &wake {
            wake();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn lookup_local_media_worker(
    gateways: &[LocalMediaGateway],
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    need_cover: bool,
    need_lyrics: bool,
    need_translation: bool,
    cache_key: Option<&str>,
    sidecar_target: Option<&LyricSidecarTarget>,
    cancel: &CancelToken,
) -> LocalMediaOutcome {
    let mut outcome = LocalMediaOutcome {
        cover: None,
        lyric: None,
    };
    let mut last_error: Option<String> = None;
    let mut want_cover = need_cover;
    let mut want_lyrics = need_lyrics;
    let mut want_translation = need_translation;
    for gateway in gateways {
        if cancel.is_cancelled() {
            return outcome;
        }
        let can_cover = want_cover && gateway.search;
        let can_lyrics = (want_lyrics || want_translation)
            && gateway.lyrics
            && (gateway.linked_remote_id.is_some() || gateway.search);
        if !can_cover && !can_lyrics {
            continue;
        }
        let part = lookup_local_media_gateway(
            &gateway.source,
            gateway.options.clone(),
            &gateway.provider,
            &gateway.plugin_name,
            gateway.linked_remote_id.as_deref(),
            title,
            artist,
            album,
            duration_ms,
            can_cover,
            want_lyrics && can_lyrics,
            want_translation && can_lyrics,
            cache_key,
            sidecar_target,
            cancel,
        );
        if cancel.is_cancelled() {
            return outcome;
        }
        if can_cover && outcome.cover.is_none() {
            outcome.cover = part.cover;
        }
        if want_cover && outcome.cover.is_some() {
            want_cover = false;
        }
        if can_lyrics {
            if want_lyrics {
                match part.lyric {
                    Some(Ok(lyric)) => {
                        outcome.lyric = Some(Ok(lyric));
                        want_lyrics = false;
                    }
                    Some(Err(error)) => last_error = Some(error),
                    None => last_error = Some("没有找到匹配的在线歌词。".into()),
                }
            } else if want_translation {
                match part.lyric {
                    Some(Ok(lyric)) if lyric_has_translation(&lyric) => {
                        outcome.lyric = Some(Ok(lyric));
                        want_translation = false;
                    }
                    Some(Ok(_)) => last_error = Some("在线来源没有提供翻译。".into()),
                    Some(Err(error)) => last_error = Some(error),
                    None => last_error = Some("没有找到匹配的在线歌词。".into()),
                }
            }
        }
        if !want_cover && !want_lyrics && !want_translation {
            break;
        }
    }
    if (want_lyrics || want_translation) && outcome.lyric.is_none() {
        outcome.lyric = Some(Err(
            last_error.unwrap_or_else(|| "没有找到匹配的在线歌词。".into())
        ));
    }
    outcome
}

#[allow(clippy::too_many_arguments)]
fn lookup_local_media_gateway(
    source: &PluginSource,
    options: RuntimeOptions,
    provider: &str,
    plugin_name: &str,
    linked_remote_id: Option<&str>,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    need_cover: bool,
    need_lyrics: bool,
    need_translation: bool,
    cache_key: Option<&str>,
    sidecar_target: Option<&LyricSidecarTarget>,
    cancel: &CancelToken,
) -> LocalMediaOutcome {
    let mut outcome = LocalMediaOutcome {
        cover: None,
        lyric: None,
    };
    let wants_lyrics = need_lyrics || need_translation;
    let mut runtime = match PluginRuntime::with_options(source, options) {
        Ok(runtime) => runtime,
        Err(error) => {
            if wants_lyrics {
                outcome.lyric = Some(Err(format!("无法加载在线歌词插件：{error}")));
            }
            return outcome;
        }
    };
    if cancel.is_cancelled() {
        return outcome;
    }
    let title = title.trim();
    let linked_remote_id = linked_remote_id.map(str::trim).filter(|id| !id.is_empty());
    let mut entry = None;
    let mut search_error: Option<String> = None;
    if need_cover || (wants_lyrics && linked_remote_id.is_none()) {
        let queries = local_media_search_queries(title, artist, album);
        if queries.is_empty() {
            if linked_remote_id.is_none() {
                if wants_lyrics {
                    outcome.lyric = Some(Err("歌曲缺少可用于在线搜索的歌名。".into()));
                }
                return outcome;
            }
        } else {
            match search_lyric_song_entry(
                &mut runtime,
                provider,
                &queries[0],
                title,
                artist,
                album,
                duration_ms,
                cancel,
            ) {
                Ok(found) => entry = found,
                Err(error) => {
                    if cancel.is_cancelled() {
                        return outcome;
                    }
                    search_error = Some(error);
                }
            }
            for query in queries.iter().skip(1) {
                if entry.is_some() || cancel.is_cancelled() {
                    break;
                }
                match search_lyric_song_entry(
                    &mut runtime,
                    provider,
                    query,
                    title,
                    artist,
                    album,
                    duration_ms,
                    cancel,
                ) {
                    Ok(found) => entry = found,
                    Err(error) => {
                        if cancel.is_cancelled() {
                            return outcome;
                        }
                        search_error = Some(error);
                    }
                }
            }
            if let Some(found) = &entry
                && need_cover
                && let Some(url) = entry_cover_url(found)
                && !cancel.is_cancelled()
                && let Ok(bytes) = runtime.download_media(&url, BTreeMap::new(), 4 * 1024 * 1024)
                && let Some(cache_key) = cache_key
                && !cancel.is_cancelled()
            {
                outcome.cover = save_local_online_cover(cache_key, &bytes);
            }
        }
    }
    if wants_lyrics {
        let remote_id = linked_remote_id.map(str::to_string).or_else(|| {
            entry
                .as_ref()
                .and_then(|entry| entry.get("id").and_then(serde_json::Value::as_str))
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
        });
        let Some(remote_id) = remote_id else {
            outcome.lyric = Some(Err(
                search_error.unwrap_or_else(|| "没有找到匹配的在线歌词。".into())
            ));
            return outcome;
        };
        let result = (|| -> Result<OnlineLyric, String> {
            let lyrics = retry_gateway_call_for(|| runtime.lyrics(provider, &remote_id), cancel)
                .map_err(local_media_lyrics_failure_message)?;
            let (lines, instrumental) = interpret_online_lyrics(&lyrics)?;
            Ok(OnlineLyric {
                lines,
                source: format!("在线来源 · {plugin_name}"),
                note: if instrumental {
                    format!("{plugin_name} 标记这首歌为纯音乐，没有歌词。")
                } else {
                    format!("歌词由已启用的插件 {plugin_name} 在线提供。")
                },
                instrumental,
            })
        })();
        if let Ok(lyric) = &result
            && (need_lyrics || lyric_has_translation(lyric))
            && !cancel.is_cancelled()
        {
            if let Some(cache_key) = cache_key {
                save_local_online_lyric(cache_key, lyric);
            }
            if let Some(target) = sidecar_target {
                let lrc = lyric_entries_to_lrc(&lyric.lines);
                let lrc_name = local_lyric_file_name(title, artist);
                match target {
                    LyricSidecarTarget::SafTree(tree_uri) => {
                        let _ = export_saf_lyrics(tree_uri, &lrc_name, &lrc);
                    }
                    LyricSidecarTarget::Folder(root) => {
                        let _ = write_lyric_file_in_folder(
                            &root.join(SAF_LYRICS_FOLDER_NAME),
                            &lrc_name,
                            &lrc,
                        );
                    }
                }
            }
        }
        outcome.lyric = Some(result);
    }
    outcome
}

fn online_song_from_item(
    item: &serde_json::Value,
    plugin_id: &str,
    provider: &str,
    plugin_name: &str,
) -> Option<OnlineSong> {
    let remote_id = item.get("id").and_then(serde_json::Value::as_str)?;
    if remote_id.trim().is_empty() {
        return None;
    }
    let title = item
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("未知歌曲")
        .to_string();
    let artist = Backend::artist_names(&item["artists"]);
    let album = item
        .get("albumName")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("未知专辑")
        .to_string();
    let duration_ms = item
        .get("durationMs")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let cover_url = item
        .get("coverUrl")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    Some(OnlineSong {
        id: format!("{plugin_id}:song:{remote_id}"),
        remote_id: remote_id.to_string(),
        plugin_id: plugin_id.to_string(),
        provider: provider.to_string(),
        source_name: plugin_name.to_string(),
        title,
        artist,
        album,
        duration_ms,
        cover_url,
    })
}

fn online_parse_account(value: &serde_json::Value) -> Option<String> {
    let serde_json::Value::Object(account) = value else {
        return None;
    };
    account
        .get("name")
        .and_then(serde_json::Value::as_str)
        .or_else(|| account.get("id").and_then(serde_json::Value::as_str))
        .map(str::to_string)
}

fn online_track_rows(songs: &[OnlineSong]) -> Vec<OnlineTrackRow> {
    songs
        .iter()
        .enumerate()
        .map(|(index, song)| OnlineTrackRow {
            id: song.id.clone(),
            index: format!("{:02}", index + 1),
            title: song.title.clone(),
            artist: song.artist.clone(),
            album: song.album.clone(),
            duration: format_duration(song.duration_ms),
            source: song.source_name.clone(),
            group_label: String::new(),
        })
        .collect()
}

fn online_album_from_item(
    item: &serde_json::Value,
    plugin_id: &str,
    source_name: &str,
) -> Option<OnlineArtistAlbum> {
    let remote_id = item.get("id").and_then(serde_json::Value::as_str)?;
    if remote_id.trim().is_empty() {
        return None;
    }
    let title = item
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("未知专辑")
        .to_string();
    let artist = Backend::artist_names(&item["artists"]);
    let song_count = item
        .get("songCount")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let cover_url = ["coverUrl", "cover_url", "picUrl"]
        .iter()
        .find_map(|key| item.get(*key).and_then(serde_json::Value::as_str))
        .map(str::trim)
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string);
    let cover_path = artist_album_cover_path(plugin_id, remote_id);
    Some(OnlineArtistAlbum {
        id: format!("{plugin_id}:album:{remote_id}"),
        remote_id: remote_id.to_string(),
        plugin_id: plugin_id.to_string(),
        source_name: source_name.to_string(),
        title,
        artist,
        song_count,
        cover_url,
        cover_path,
    })
}

/// Pick the online album that matches an exact title and the current track's
/// artist credit. A different album by the same artist is left alone.
fn pick_online_album(
    value: &serde_json::Value,
    title: &str,
    artist: &str,
    plugin_id: &str,
    source_name: &str,
) -> Option<OnlineArtistAlbum> {
    let items = value.get("albums").and_then(serde_json::Value::as_array)?;
    let target = lilt_domain::normalize(title);
    if target.is_empty() {
        return None;
    }
    let credits = artist_search_queries(artist);
    let mut best: Option<(u8, OnlineArtistAlbum)> = None;
    for item in items {
        let Some(album) = online_album_from_item(item, plugin_id, source_name) else {
            continue;
        };
        if lilt_domain::normalize(&album.title) != target {
            continue;
        }
        let artist_score = if credits.is_empty() {
            0
        } else {
            credits
                .iter()
                .map(|credit| artist_name_match_score(credit, &album.artist))
                .max()
                .unwrap_or(0)
        };
        if !credits.is_empty() && artist_score == 0 {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| artist_score > *best_score)
        {
            best = Some((artist_score, album));
        }
    }
    best.map(|(_, album)| album)
}

fn online_album_card(album: &OnlineArtistAlbum) -> AlbumCard {
    let cover = album
        .cover_path
        .clone()
        .or_else(|| artist_album_cover_path(&album.plugin_id, &album.remote_id));
    AlbumCard {
        id: album.id.clone(),
        title: album.title.clone(),
        artist: album.artist.clone(),
        count: if album.song_count > 0 {
            format!("{} 首", album.song_count)
        } else {
            String::new()
        },
        cover: cover
            .as_ref()
            .map(|path| cover_media_source(path))
            .unwrap_or_else(|| MediaSource::new("")),
        has_cover: cover.is_some(),
        online: true,
        source: album.source_name.clone(),
    }
}

/// Search phrases for an artist credit. The exact credit is tried first;
/// explicit collaboration separators and parenthesised aliases then provide
/// individual names. Whitespace only separates artists when every part is a
/// standalone Han name (for example "雨良 雨衣"); names such as "Taylor Swift"
/// stay intact.
fn artist_search_queries(artist: &str) -> Vec<String> {
    let full = artist.trim();
    let mut queries: Vec<String> = Vec::new();
    push_artist_query(&mut queries, full);
    let mut current = String::new();
    let mut chars = full.chars().peekable();
    while let Some(ch) = chars.next() {
        if matches!(
            ch,
            ',' | '，' | '、' | '/' | '／' | '&' | '＆' | ';' | '；' | '|' | '｜'
        ) {
            push_artist_credit_queries(&mut queries, &current);
            current.clear();
        } else if matches!(ch, '(' | '（') {
            push_artist_credit_queries(&mut queries, &current);
            current.clear();
            for inner in chars.by_ref() {
                if matches!(inner, ')' | '）') {
                    break;
                }
            }
        } else {
            current.push(ch);
        }
    }
    push_artist_credit_queries(&mut queries, &current);
    queries
}

fn push_artist_query(queries: &mut Vec<String>, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let normalized = lilt_domain::normalize(text);
    if !queries
        .iter()
        .any(|existing| lilt_domain::normalize(existing) == normalized)
    {
        queries.push(text.to_string());
    }
}

fn push_artist_credit_queries(queries: &mut Vec<String>, segment: &str) {
    push_artist_query(queries, segment);
    for part in space_artist_parts(segment) {
        push_artist_query(queries, &part);
    }
}

/// Space-joined credits whose parts are all Han names list separate artists.
/// Two-token credits mixing a Chinese name and a Latin name (for example
/// "张杰 HOYO-MiX") also list separate artists. A single name that merely
/// contains a space ("Taylor Swift") is left alone.
fn space_artist_parts(segment: &str) -> Vec<String> {
    let tokens: Vec<&str> = segment.split_whitespace().collect();
    if !(2..=4).contains(&tokens.len()) {
        return Vec::new();
    }
    let all_han = tokens
        .iter()
        .all(|token| token.chars().count() >= 2 && token.chars().all(is_han_char));
    let mixed_pair = tokens.len() == 2
        && tokens.iter().any(|token| token.chars().any(is_han_char))
        && tokens
            .iter()
            .any(|token| token.chars().any(|ch| ch.is_ascii_alphabetic()));
    if all_han || mixed_pair {
        tokens.into_iter().map(str::to_string).collect()
    } else {
        Vec::new()
    }
}

fn is_han_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2EBEF
            | 0x30000..=0x323AF
    )
}

fn is_artist_credit_separator(ch: char) -> bool {
    matches!(
        ch,
        ',' | '，' | '、' | '/' | '／' | '&' | '＆' | ';' | '；' | '|' | '｜'
    )
}

/// Split an artist credit on explicit collaboration separators while keeping
/// the separator glyph for display.
fn artist_credit_segments(text: &str) -> Vec<(String, Option<char>)> {
    let mut segments = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if is_artist_credit_separator(ch) {
            let segment = current.trim();
            if !segment.is_empty() {
                segments.push((segment.to_string(), Some(ch)));
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    let segment = current.trim();
    if !segment.is_empty() {
        segments.push((segment.to_string(), None));
    }
    segments
}

/// Display segments for an artist credit. Each name is a clickable part that
/// opens that individual artist; the separators between names are not
/// clickable.
fn artist_credit_parts(text: &str) -> Vec<ArtistCreditPart> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut push_part = |text: &str, artist: &str, clickable: bool| {
        let id = format!("artist-credit-{}", parts.len());
        parts.push(ArtistCreditPart {
            id,
            text: text.to_string(),
            artist: artist.to_string(),
            clickable,
        });
    };
    for (segment, separator) in artist_credit_segments(text) {
        let names = space_artist_parts(&segment);
        let names = if names.is_empty() {
            vec![segment]
        } else {
            names
        };
        for name in &names {
            push_part(name, name, true);
        }
        if let Some(separator) = separator {
            let glyph = match separator {
                '/' | '／' => "/",
                '&' | '＆' => "&",
                ',' | '，' => ",",
                '、' => "、",
                ';' | '；' => ";",
                '|' | '｜' => "|",
                _ => "",
            };
            if !glyph.is_empty() {
                push_part(glyph, "", false);
            }
        }
    }
    parts
}

/// Whether `credit` credits `selected` as one of its artists. A single artist
/// page therefore includes collaborations that list that artist.
fn artist_credit_matches(selected: &str, credit: &str) -> bool {
    let selected = selected.trim();
    let credit = credit.trim();
    if selected.is_empty() || credit.is_empty() {
        return false;
    }
    artist_group_key(selected) == artist_group_key(credit)
        || artist_name_match_score(selected, credit) > 0
}

fn artist_name_match_score(query: &str, candidate: &str) -> u8 {
    let target = lilt_domain::normalize(query);
    let name = lilt_domain::normalize(candidate);
    if target.is_empty() || name.is_empty() {
        return 0;
    }
    if target == name {
        return 3;
    }
    let target_key = artist_group_key(query);
    let name_key = artist_group_key(candidate);
    if !target_key.is_empty() && target_key == name_key {
        return 2;
    }
    if target.chars().count() >= 2 && contains_artist_name(&name, &target) {
        return 1;
    }
    0
}

/// Whether `needle` occurs in `haystack` without continuing an adjacent word
/// (so "sia" matches "Sia (Artist)" but not "Siao").
fn contains_artist_name(haystack: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while start < haystack.len() {
        let Some(position) = haystack[start..].find(needle) else {
            return false;
        };
        let at = start + position;
        let before_ok = haystack[..at]
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_alphanumeric());
        let after = at + needle.len();
        let after_ok = haystack[after..]
            .chars()
            .next()
            .is_none_or(|ch| !ch.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        start = after;
    }
    false
}

/// The selected artist and the avatar URL the gateway supplied for it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OnlineArtistPick {
    id: String,
    cover_url: Option<String>,
}

/// Pick the best artist result for one search phrase. Exact names win over
/// reordered collaboration credits, which win over bounded containment.
fn pick_online_artist(value: &serde_json::Value, query: &str) -> Option<OnlineArtistPick> {
    let items = value.get("artists").and_then(serde_json::Value::as_array)?;
    let mut best: Option<(u8, OnlineArtistPick)> = None;
    for item in items {
        let Some(id) = item.get("id").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some(name) = item.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let score = artist_name_match_score(query, name);
        if score == 0 {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            let cover_url = item
                .get("coverUrl")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|url| url.starts_with("https://"))
                .map(str::to_string);
            best = Some((
                score,
                OnlineArtistPick {
                    id: id.to_string(),
                    cover_url,
                },
            ));
        }
    }
    best.map(|(_, pick)| pick)
}

fn gateway_call_failure_text(failure: GatewayCallFailure) -> String {
    match failure {
        GatewayCallFailure::Plugin(error) => network_error_text(&error.to_string()),
        GatewayCallFailure::Gateway(value) => gateway_error_text(&value),
        GatewayCallFailure::Cancelled => "已取消".into(),
    }
}

/// Paged gateway results are normally JSON arrays; tolerate an object wrapper
/// (`{ "songs": [...] }` / `{ "albums": [...] }`) for other plugins.
fn gateway_items<'a>(value: &'a serde_json::Value, key: &str) -> &'a [serde_json::Value] {
    if let Some(items) = value.as_array() {
        return items.as_slice();
    }
    value
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn fetch_artist_songs(
    runtime: &mut PluginRuntime,
    gateway: &OnlineGateway,
    artist_id: &str,
    out: &mut Vec<OnlineSong>,
    truncated: &mut bool,
    cancel: &CancelToken,
) -> Result<(), String> {
    let mut offset = 0usize;
    let mut pages = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err("已取消".into());
        }
        if pages >= ARTIST_ONLINE_MAX_PAGES {
            *truncated = true;
            return Ok(());
        }
        if pages > 0 && cancel.sleep(Duration::from_millis(ARTIST_ONLINE_PAGE_DELAY_MS)) {
            return Err("已取消".into());
        }
        let value = retry_gateway_call_for(
            || {
                runtime.artist_songs(
                    &gateway.provider,
                    artist_id,
                    ARTIST_ONLINE_PAGE_SIZE,
                    offset,
                )
            },
            cancel,
        )
        .map_err(gateway_call_failure_text)?;
        let items = gateway_items(&value, "songs");
        pages += 1;
        for item in items {
            if let Some(song) = online_song_from_item(
                item,
                &gateway.plugin_id,
                &gateway.provider,
                &gateway.plugin_name,
            ) && !out.iter().any(|existing| existing.id == song.id)
            {
                out.push(song);
            }
        }
        if items.len() < ARTIST_ONLINE_PAGE_SIZE {
            return Ok(());
        }
        offset += ARTIST_ONLINE_PAGE_SIZE;
    }
}

fn fetch_artist_albums(
    runtime: &mut PluginRuntime,
    gateway: &OnlineGateway,
    artist_id: &str,
    out: &mut Vec<OnlineArtistAlbum>,
    truncated: &mut bool,
    cancel: &CancelToken,
) -> Result<(), String> {
    let mut offset = 0usize;
    let mut pages = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err("已取消".into());
        }
        if pages >= ARTIST_ONLINE_MAX_PAGES {
            *truncated = true;
            return Ok(());
        }
        if pages > 0 && cancel.sleep(Duration::from_millis(ARTIST_ONLINE_PAGE_DELAY_MS)) {
            return Err("已取消".into());
        }
        let value = retry_gateway_call_for(
            || {
                runtime.artist_albums(
                    &gateway.provider,
                    artist_id,
                    ARTIST_ONLINE_PAGE_SIZE,
                    offset,
                )
            },
            cancel,
        )
        .map_err(gateway_call_failure_text)?;
        let items = gateway_items(&value, "albums");
        pages += 1;
        for item in items {
            if let Some(album) =
                online_album_from_item(item, &gateway.plugin_id, &gateway.plugin_name)
                && !out.iter().any(|existing| existing.id == album.id)
            {
                out.push(album);
            }
        }
        if items.len() < ARTIST_ONLINE_PAGE_SIZE {
            return Ok(());
        }
        offset += ARTIST_ONLINE_PAGE_SIZE;
    }
}

fn fetch_album_songs(
    runtime: &mut PluginRuntime,
    gateway: &OnlineGateway,
    album_remote_id: &str,
    out: &mut Vec<OnlineSong>,
    cancel: &CancelToken,
) -> Result<(), String> {
    let mut offset = 0usize;
    let mut pages = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err("已取消".into());
        }
        if pages >= ARTIST_ONLINE_MAX_PAGES {
            return Ok(());
        }
        if pages > 0 && cancel.sleep(Duration::from_millis(ARTIST_ONLINE_PAGE_DELAY_MS)) {
            return Err("已取消".into());
        }
        let value = retry_gateway_call_for(
            || {
                runtime.album_songs(
                    &gateway.provider,
                    album_remote_id,
                    ARTIST_ONLINE_PAGE_SIZE,
                    offset,
                )
            },
            cancel,
        )
        .map_err(gateway_call_failure_text)?;
        let items = gateway_items(&value, "songs");
        pages += 1;
        for item in items {
            if let Some(song) = online_song_from_item(
                item,
                &gateway.plugin_id,
                &gateway.provider,
                &gateway.plugin_name,
            ) && !out.iter().any(|existing| existing.id == song.id)
            {
                out.push(song);
            }
        }
        if items.len() < ARTIST_ONLINE_PAGE_SIZE {
            return Ok(());
        }
        offset += ARTIST_ONLINE_PAGE_SIZE;
    }
}

fn run_album_songs_worker(
    gateway: OnlineGateway,
    album_remote_id: String,
    cancel: &CancelToken,
) -> Result<Vec<OnlineSong>, String> {
    if cancel.is_cancelled() {
        return Err("已取消".into());
    }
    let mut runtime = PluginRuntime::with_options(&gateway.source, gateway.options.clone())
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let mut songs = Vec::new();
    fetch_album_songs(&mut runtime, &gateway, &album_remote_id, &mut songs, cancel)?;
    Ok(songs)
}

/// Resolve an online album from the title and artist carried by the current
/// online song, then fetch its tracks with the same gateway. The cover is a
/// separate phase (`download_online_album_cover`) so a slow cover request can
/// never delay the track list.
///
/// Real-plugin sampling (2027-01-02) showed `title artist` ranks the exact
/// album first more reliably than a title-only query (9/10 vs 8/10 on
/// NetEase), so the specific query is tried first and the title alone is the
/// fallback.
fn online_album_search_queries(title: &str, artist: &str) -> Vec<String> {
    let title = title.trim();
    if title.is_empty() {
        return Vec::new();
    }
    let artist = artist.trim();
    let mut queries = Vec::new();
    if !artist.is_empty() {
        queries.push(format!("{title} {artist}"));
    }
    queries.push(title.to_string());
    queries
}

fn run_online_album_lookup_worker(
    gateway: OnlineGateway,
    placeholder: OnlineArtistAlbum,
    cancel: &CancelToken,
) -> Result<(OnlineArtistAlbum, Vec<OnlineSong>), String> {
    if cancel.is_cancelled() {
        return Err("已取消".into());
    }
    let mut runtime = PluginRuntime::with_options(&gateway.source, gateway.options.clone())
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let queries = online_album_search_queries(&placeholder.title, &placeholder.artist);
    let mut resolved = None;
    let mut problem = String::new();
    for (index, query) in queries.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err("已取消".into());
        }
        if index > 0 && cancel.sleep(Duration::from_millis(ARTIST_ONLINE_PAGE_DELAY_MS)) {
            return Err("已取消".into());
        }
        match retry_gateway_call_for(
            || runtime.search_albums(&gateway.provider, query, 20, 0),
            cancel,
        ) {
            Ok(value) if value.get("error").is_none() => {
                if let Some(album) = pick_online_album(
                    &value,
                    &placeholder.title,
                    &placeholder.artist,
                    &placeholder.plugin_id,
                    &gateway.plugin_name,
                ) {
                    resolved = Some(album);
                    break;
                }
            }
            Ok(value) => problem = gateway_error_text(&value),
            Err(GatewayCallFailure::Cancelled) => return Err("已取消".into()),
            Err(failure) => problem = gateway_call_failure_text(failure),
        }
    }
    let Some(mut album) = resolved else {
        return Err(if problem.is_empty() {
            "没有找到这张在线专辑".into()
        } else {
            problem
        });
    };
    // Keep the id that the album page was opened with; the remote id is what
    // the gateway's albumSongs operation needs.
    album.id = placeholder.id;
    let mut songs = Vec::new();
    fetch_album_songs(&mut runtime, &gateway, &album.remote_id, &mut songs, cancel)?;
    Ok((album, songs))
}

/// Download and cache one online album cover. Runs after the album's tracks
/// were already handed to the backend; a failed or cancelled download simply
/// returns `None` and never blocks or removes the tracks.
fn download_online_album_cover(
    gateway: &OnlineGateway,
    album: &OnlineArtistAlbum,
    cancel: &CancelToken,
) -> Option<PathBuf> {
    if cancel.is_cancelled() {
        return None;
    }
    if let Some(cached) = album
        .cover_path
        .clone()
        .or_else(|| artist_album_cover_path(&album.plugin_id, &album.remote_id))
    {
        return Some(cached);
    }
    let url = album.cover_url.as_deref()?;
    let runtime = PluginRuntime::with_options(&gateway.source, gateway.options.clone()).ok()?;
    if cancel.is_cancelled() {
        return None;
    }
    let bytes = runtime
        .download_media(url, BTreeMap::new(), ARTIST_ALBUM_COVER_MAX_BYTES)
        .ok()?;
    if cancel.is_cancelled() {
        return None;
    }
    save_artist_album_cover(&album.plugin_id, &album.remote_id, &bytes)
}

/// Recover the remote artist names carried by a linked online song. The
/// gateway's own credit ("雨良 Amala / 雨衣") is more accurate than a guessed
/// split of the local tag ("雨良 雨衣"); only names that still match the local
/// credit are kept, so co-performers do not leak onto the page.
fn linked_artist_queries(
    runtime: &mut PluginRuntime,
    gateway: &OnlineGateway,
    hints: &[ArtistLinkHint],
    artist: &str,
    cancel: &CancelToken,
) -> Vec<String> {
    let credits = artist_search_queries(artist);
    let mut queries: Vec<String> = Vec::new();
    for hint in hints
        .iter()
        .filter(|hint| hint.plugin_id == gateway.plugin_id)
        .take(ARTIST_LINK_HINTS_MAX)
    {
        if cancel.is_cancelled() {
            break;
        }
        let Ok(value) = retry_gateway_call_for(
            || runtime.call("song", serde_json::json!({ "id": hint.remote_id })),
            cancel,
        ) else {
            continue;
        };
        let Some(artists) = value.get("artists").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for item in artists {
            let Some(name) = item.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let name = name.trim();
            if name.is_empty()
                || !credits
                    .iter()
                    .any(|credit| artist_name_match_score(credit, name) > 0)
            {
                continue;
            }
            push_artist_query(&mut queries, name);
        }
        if linked_queries_cover_credit(&queries, &credits) {
            break;
        }
    }
    queries
}

/// Whether the remote names already cover every individual credit part.
fn linked_queries_cover_credit(queries: &[String], credits: &[String]) -> bool {
    let parts: Vec<&String> = if credits.len() > 1 {
        credits.iter().skip(1).collect()
    } else {
        credits.iter().collect()
    };
    !parts.is_empty()
        && parts.iter().all(|part| {
            queries.iter().any(|query| {
                lilt_domain::normalize(query) == lilt_domain::normalize(part)
                    || artist_name_match_score(part, query) > 0
            })
        })
}

/// Resolve one artist across every search-capable gateway: find matching
/// artist ids by name, then page through their songs and albums.
fn run_artist_online_worker(
    gateways: Vec<OnlineGateway>,
    artist: String,
    link_hints: Vec<ArtistLinkHint>,
    cancel: &CancelToken,
) -> ArtistOnlineOutcome {
    let mut songs = Vec::new();
    let mut albums = Vec::new();
    let mut problems = Vec::new();
    let mut providers = 0usize;
    let mut truncated = false;
    let avatar_key = artist_avatar_cache_key(&artist);
    let mut avatar: Option<PathBuf> = None;
    for gateway in gateways {
        if cancel.is_cancelled() {
            break;
        }
        providers += 1;
        let mut runtime =
            match PluginRuntime::with_options(&gateway.source, gateway.options.clone()) {
                Ok(runtime) => runtime,
                Err(error) => {
                    problems.push(format!("{}：{error}", gateway.plugin_name));
                    continue;
                }
            };
        if cancel.is_cancelled() {
            break;
        }
        let linked = linked_artist_queries(&mut runtime, &gateway, &link_hints, &artist, cancel);
        if cancel.is_cancelled() {
            break;
        }
        let queries = if linked.is_empty() {
            artist_search_queries(&artist)
        } else {
            linked
        };
        let mut artist_ids: Vec<String> = Vec::new();
        let mut lookup_failed: Option<String> = None;
        let mut avatar_url: Option<String> = None;
        for (index, query) in queries.iter().enumerate() {
            if cancel.is_cancelled() {
                break;
            }
            if index > 0 && cancel.sleep(Duration::from_millis(ARTIST_ONLINE_PAGE_DELAY_MS)) {
                break;
            }
            match retry_gateway_call_for(
                || runtime.search_artists(&gateway.provider, query, 20, 0),
                cancel,
            ) {
                Ok(value) => {
                    if let Some(pick) = pick_online_artist(&value, query) {
                        if avatar_url.is_none() {
                            avatar_url = pick.cover_url;
                        }
                        if !artist_ids.contains(&pick.id) {
                            artist_ids.push(pick.id);
                        }
                    }
                }
                Err(GatewayCallFailure::Cancelled) => break,
                Err(failure) => lookup_failed = Some(gateway_call_failure_text(failure)),
            }
        }
        if cancel.is_cancelled() {
            break;
        }
        if artist_ids.is_empty() {
            problems.push(format!(
                "{}：{}",
                gateway.plugin_name,
                lookup_failed.unwrap_or_else(|| "未找到匹配的艺术家".into())
            ));
            continue;
        }
        if avatar.is_none()
            && let Some(url) = avatar_url.as_deref()
            && !cancel.is_cancelled()
            && let Ok(bytes) = runtime.download_media(url, BTreeMap::new(), ARTIST_AVATAR_MAX_BYTES)
            && !cancel.is_cancelled()
        {
            avatar = save_artist_cover(&avatar_key, &bytes);
        }
        for id in &artist_ids {
            if cancel.is_cancelled() {
                break;
            }
            if let Err(error) = fetch_artist_songs(
                &mut runtime,
                &gateway,
                id,
                &mut songs,
                &mut truncated,
                cancel,
            ) {
                if !cancel.is_cancelled() {
                    problems.push(format!("{}：{error}", gateway.plugin_name));
                }
                break;
            }
        }
        if cancel.is_cancelled() {
            break;
        }
        // Songs and albums are independent APIs: failing to page songs must
        // not skip this gateway's albums. Songs already collected before the
        // failing page stay in `songs`.
        for id in &artist_ids {
            if cancel.is_cancelled() {
                break;
            }
            if let Err(error) = fetch_artist_albums(
                &mut runtime,
                &gateway,
                id,
                &mut albums,
                &mut truncated,
                cancel,
            ) {
                if !cancel.is_cancelled() {
                    problems.push(format!("{}：{error}", gateway.plugin_name));
                }
                break;
            }
        }
    }
    ArtistOnlineOutcome {
        artist,
        songs,
        albums,
        avatar,
        providers,
        problems,
        truncated,
    }
}

/// Single runner for artist catalog lookups. A newer artist request replaces
/// the pending job and cancels the running one at its next checkpoint.
fn run_artist_flight(
    flight: Arc<FlightQueue<ArtistJob>>,
    tx: Sender<OnlineTaskResult>,
    wake: Option<Waker>,
) {
    while let Some(job) = flight.next() {
        if job.cancel.is_cancelled() {
            continue;
        }
        let worker_artist = job.artist.clone();
        let outcome = catch_worker_panic(|| {
            run_artist_online_worker(
                job.gateways.clone(),
                worker_artist,
                job.link_hints.clone(),
                &job.cancel,
            )
        })
        .unwrap_or_else(|()| ArtistOnlineOutcome {
            artist: job.artist.clone(),
            songs: Vec::new(),
            albums: Vec::new(),
            avatar: None,
            providers: 1,
            problems: vec!["在线来源查找后台任务异常终止".into()],
            truncated: false,
        });
        if job.cancel.is_cancelled() {
            continue;
        }
        let cover_jobs: Vec<ArtistAlbumCoverJob> = outcome
            .albums
            .iter()
            .filter_map(|album| {
                let url = album.cover_url.as_ref()?;
                if album.cover_path.is_some()
                    || artist_album_cover_path(&album.plugin_id, &album.remote_id).is_some()
                {
                    return None;
                }
                Some(ArtistAlbumCoverJob {
                    album_id: album.id.clone(),
                    plugin_id: album.plugin_id.clone(),
                    remote_id: album.remote_id.clone(),
                    url: url.clone(),
                })
            })
            .collect();
        let generation = job.generation;
        let _ = tx.send(OnlineTaskResult::Artist {
            generation,
            outcome,
        });
        if let Some(wake) = &wake {
            wake();
        }
        if !cover_jobs.is_empty() {
            run_artist_album_cover_worker(
                &job.gateways,
                generation,
                cover_jobs,
                &tx,
                &wake,
                &job.cancel,
            );
        }
    }
}

/// Download covers for the online albums of an artist page in the background.
/// Each batch wakes the backend so covers appear as they arrive. Cancellation
/// is checked before every download and before saving the result.
fn run_artist_album_cover_worker(
    gateways: &[OnlineGateway],
    generation: u64,
    jobs: Vec<ArtistAlbumCoverJob>,
    tx: &mpsc::Sender<OnlineTaskResult>,
    wake: &Option<Waker>,
    cancel: &CancelToken,
) {
    for gateway in gateways {
        if cancel.is_cancelled() {
            return;
        }
        let mine: Vec<&ArtistAlbumCoverJob> = jobs
            .iter()
            .filter(|job| job.plugin_id == gateway.plugin_id)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let Ok(runtime) = PluginRuntime::with_options(&gateway.source, gateway.options.clone())
        else {
            continue;
        };
        let mut batch: Vec<String> = Vec::new();
        for job in mine {
            if cancel.is_cancelled() {
                return;
            }
            let cached = artist_album_cover_path(&job.plugin_id, &job.remote_id);
            if cached.is_some() {
                batch.push(job.album_id.clone());
            } else if !cancel.is_cancelled()
                && let Ok(bytes) =
                    runtime.download_media(&job.url, BTreeMap::new(), ARTIST_ALBUM_COVER_MAX_BYTES)
                && !cancel.is_cancelled()
                && save_artist_album_cover(&job.plugin_id, &job.remote_id, &bytes).is_some()
            {
                batch.push(job.album_id.clone());
            }
            if batch.len() >= 4 && !cancel.is_cancelled() {
                let _ = tx.send(OnlineTaskResult::ArtistAlbumCovers {
                    generation,
                    album_ids: std::mem::take(&mut batch),
                });
                if let Some(wake) = wake {
                    wake();
                }
            }
            #[cfg(not(test))]
            if cancel.sleep(Duration::from_millis(80)) {
                return;
            }
        }
        if !batch.is_empty() && !cancel.is_cancelled() {
            let _ = tx.send(OnlineTaskResult::ArtistAlbumCovers {
                generation,
                album_ids: batch,
            });
            if let Some(wake) = wake {
                wake();
            }
        }
    }
}

fn artist_online_status_text(outcome: &ArtistOnlineOutcome) -> String {
    let song_count = outcome.songs.len();
    let album_count = outcome.albums.len();
    let mut parts = Vec::new();
    if outcome.providers == 0 {
        parts.push("未找到可用的在线来源".to_string());
    } else if song_count == 0 && album_count == 0 {
        if outcome.problems.is_empty() {
            parts.push(format!(
                "{} 个在线来源没有找到这位艺术家的作品",
                outcome.providers
            ));
        } else {
            parts.push(format!(
                "在线来源未返回作品：{}",
                outcome.problems.join("；")
            ));
        }
    } else {
        let mut text = format!("在线来源返回 {song_count} 首歌曲 · {album_count} 张专辑");
        if outcome.truncated {
            text.push_str("（结果较多，仅显示前一部分）");
        }
        parts.push(text);
        if !outcome.problems.is_empty() {
            parts.push(format!("部分来源不可用：{}", outcome.problems.join("；")));
        }
    }
    parts.join(" · ")
}

/// Single runner for online searches. Only one search thread exists per
/// backend; a new query replaces the pending job and cancels the running one,
/// which then exits at its next checkpoint and the runner picks the latest.
fn run_search_flight(
    flight: Arc<FlightQueue<SearchJob>>,
    tx: Sender<OnlineTaskResult>,
    wake: Option<Waker>,
) {
    while let Some(job) = flight.next() {
        if job.cancel.is_cancelled() {
            continue;
        }
        let result = catch_worker_panic(|| {
            run_online_search_worker(
                &job.gateways,
                &job.keyword,
                job.generation,
                &job.cancel,
                &tx,
                wake.as_ref(),
            )
        });
        if result.is_err() {
            let _ = tx.send(OnlineTaskResult::SearchFinished {
                generation: job.generation,
                providers: 0,
                problems: Vec::new(),
                cancelled: false,
                error: Some("在线搜索后台任务异常终止".into()),
            });
            if let Some(wake) = &wake {
                wake();
            }
        }
    }
}

/// Query every enabled gateway serially, emitting each gateway's normalized
/// results as soon as it finishes. Transient transport/rate-limit failures are
/// retried with the shared backoff; business errors are not retried. Every
/// attempt and backoff wait is cancellable.
fn run_online_search_worker(
    gateways: &[OnlineGateway],
    keyword: &str,
    generation: u64,
    cancel: &CancelToken,
    tx: &Sender<OnlineTaskResult>,
    wake: Option<&Waker>,
) -> OnlineSearchOutcome {
    let mut songs_all = Vec::new();
    let mut problems = Vec::new();
    let mut providers = 0usize;
    let mut cancelled = false;
    for (order, gateway) in gateways.iter().enumerate() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        providers += 1;
        let mut gateway_songs = Vec::new();
        let mut problem: Option<String> = None;
        match PluginRuntime::with_options(&gateway.source, gateway.options.clone()) {
            Ok(mut runtime) => {
                match retry_gateway_call_for(
                    || runtime.search(&gateway.provider, keyword, 20, 0),
                    cancel,
                ) {
                    Ok(value) => {
                        if let Some(items) =
                            value.get("songs").and_then(serde_json::Value::as_array)
                        {
                            for item in items {
                                if let Some(song) = online_song_from_item(
                                    item,
                                    &gateway.plugin_id,
                                    &gateway.provider,
                                    &gateway.plugin_name,
                                ) {
                                    gateway_songs.push(song);
                                }
                            }
                        }
                    }
                    Err(GatewayCallFailure::Cancelled) => cancelled = true,
                    Err(failure) => {
                        problem = Some(format!(
                            "{}：{}",
                            gateway.plugin_name,
                            gateway_call_failure_text(failure)
                        ));
                    }
                }
            }
            Err(error) => {
                problem = Some(format!("{}：{error}", gateway.plugin_name));
            }
        }
        if cancelled || cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let gateway_songs = online_search::dedupe_online_songs(gateway_songs);
        if let Some(problem) = &problem {
            problems.push(problem.clone());
        }
        songs_all.extend(gateway_songs.iter().cloned());
        let _ = tx.send(OnlineTaskResult::SearchGateway {
            generation,
            order,
            songs: gateway_songs,
            problem,
        });
        if let Some(wake) = wake {
            wake();
        }
    }
    if cancel.is_cancelled() {
        cancelled = true;
    }
    let _ = tx.send(OnlineTaskResult::SearchFinished {
        generation,
        providers,
        problems: problems.clone(),
        cancelled,
        error: None,
    });
    if let Some(wake) = wake {
        wake();
    }
    OnlineSearchOutcome {
        keyword: keyword.to_string(),
        songs: songs_all,
        providers,
        problems,
    }
}

fn online_session_worker(
    source: &PluginSource,
    options: RuntimeOptions,
) -> Result<Option<String>, String> {
    let mut runtime = PluginRuntime::with_options(source, options)
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    match runtime.call("session", serde_json::json!({})) {
        Ok(value) if value.get("error").is_some() => Err(gateway_error_text(&value)),
        Ok(value) => Ok(online_parse_account(&value)),
        Err(error) => Err(error.to_string()),
    }
}

fn online_login_worker(
    source: &PluginSource,
    options: RuntimeOptions,
    cookie: &str,
) -> Result<Option<String>, String> {
    let mut runtime = PluginRuntime::with_options(source, options.clone())
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let value = runtime
        .call("loginCookie", serde_json::json!({ "cookie": cookie }))
        .map_err(|error| error.to_string())?;
    if value.get("error").is_some() {
        return Err(gateway_error_text(&value));
    }
    if let Some(name) = online_parse_account(&value) {
        return Ok(Some(name));
    }
    online_session_worker(source, options)
}

fn online_logout_worker(source: &PluginSource, options: RuntimeOptions) -> Result<(), String> {
    let mut runtime = PluginRuntime::with_options(source, options)
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    runtime
        .call("logout", serde_json::json!({}))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn online_json_u64(value: &serde_json::Value, key: &str) -> u64 {
    value
        .get(key)
        .and_then(|item| {
            item.as_u64().or_else(|| {
                item.as_f64()
                    .filter(|number| *number > 0.0)
                    .map(|n| n as u64)
            })
        })
        .unwrap_or(0)
}

fn resolve_online_stream(
    runtime: &mut PluginRuntime,
    song: &OnlineSong,
    quality_key: &str,
) -> Result<ResolvedOnlineStream, String> {
    let stream = runtime
        .stream(&song.provider, &song.remote_id, quality_key)
        .map_err(|error| error.to_string())?;
    if stream.get("error").is_some() {
        return Err(gateway_error_text(&stream));
    }
    let url = stream
        .get("url")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "没有返回播放地址".to_string())?;
    let actual_quality = stream
        .get("quality")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(quality_key)
        .to_string();
    let suffix = stream
        .get("suffix")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("mp3");
    let suffix: String = suffix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let suffix = if suffix.is_empty() {
        "mp3".into()
    } else {
        suffix
    };
    let headers = Backend::online_media_headers(&stream);
    let storage_policy = StreamStoragePolicy::from_stream_result(&stream);
    Ok(ResolvedOnlineStream {
        url: url.to_string(),
        headers,
        suffix,
        actual_quality,
        bit_rate: online_json_u64(&stream, "bitRate"),
        size: online_json_u64(&stream, "size"),
        storage_policy,
    })
}

fn fetch_online_stream(
    runtime: &mut PluginRuntime,
    song: &OnlineSong,
    quality_key: &str,
) -> Result<ResolvedOnlineStream, String> {
    resolve_online_stream(runtime, song, quality_key)
}

/// Transient transport failures worth retrying; local errors (disk, HTTP
/// status, size caps, cancellation) are excluded.
fn media_transport_retryable(error: &str) -> bool {
    [
        "HTTPS read failed",
        "HTTPS write failed",
        "HTTPS flush failed",
        "HTTPS connect",
        "unexpected end of HTTP response",
        "connection closed inside chunked response body",
        "connection closed after",
        "HTTP transport failed",
        "Android HTTPS",
    ]
    .iter()
    .any(|needle| error.contains(needle))
}

fn content_range_matches(value: Option<&str>, offset: u64, expected_total: Option<u64>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let Some(rest) = value.trim().strip_prefix("bytes ") else {
        return false;
    };
    let Some((range, total)) = rest.split_once('/') else {
        return false;
    };
    let Some((start, end)) = range.split_once('-') else {
        return false;
    };
    let (Ok(start), Ok(end)) = (start.trim().parse::<u64>(), end.trim().parse::<u64>()) else {
        return false;
    };
    if start != offset || end < start {
        return false;
    }
    let total = total.trim();
    if total == "*" {
        return expected_total.is_none();
    }
    let Ok(total) = total.parse::<u64>() else {
        return false;
    };
    end < total && expected_total.is_none_or(|expected| expected == total)
}

fn header_trimmed<'a>(headers: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    headers
        .get(key)
        .map(String::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn strong_etag(etag: Option<&str>) -> Option<&str> {
    let etag = etag?.trim();
    if etag.is_empty()
        || etag
            .as_bytes()
            .get(..2)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"W/"))
    {
        None
    } else {
        Some(etag)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StreamResumeState {
    etag: Option<String>,
    last_modified: Option<String>,
    total_bytes: Option<u64>,
}

impl StreamResumeState {
    fn from_response_headers(headers: &BTreeMap<String, String>) -> Self {
        Self {
            etag: header_trimmed(headers, "etag").map(str::to_string),
            last_modified: header_trimmed(headers, "last-modified").map(str::to_string),
            total_bytes: header_trimmed(headers, "content-length")
                .and_then(|value| value.parse().ok()),
        }
    }

    fn if_range(&self) -> Option<String> {
        if let Some(etag) = strong_etag(self.etag.as_deref()) {
            return Some(etag.to_string());
        }
        self.last_modified.clone()
    }

    fn verify_resume(&self, headers: &BTreeMap<String, String>) -> Result<(), String> {
        let etag = header_trimmed(headers, "etag");
        let last_modified = header_trimmed(headers, "last-modified");
        let etag_match = match (self.etag.as_deref(), etag) {
            (Some(expected), Some(actual)) => Some(expected == actual),
            _ => None,
        };
        let last_modified_match = match (self.last_modified.as_deref(), last_modified) {
            (Some(expected), Some(actual)) => Some(expected == actual),
            _ => None,
        };
        if etag_match == Some(false) || last_modified_match == Some(false) {
            return Err("媒体内容已变更，无法续传".into());
        }
        if self.etag.is_some() || self.last_modified.is_some() {
            if etag_match == Some(true) || last_modified_match == Some(true) {
                Ok(())
            } else {
                Err("媒体续传响应缺少一致的 ETag/Last-Modified".into())
            }
        } else {
            Err("媒体缺少可校验的 ETag/Last-Modified，无法续传".into())
        }
    }
}

/// Stream a resolved media URL directly to `destination` instead of buffering
/// the whole track in memory; only a small chunk buffer is held at once.
fn stream_online_to_file(
    plugin_id: &str,
    permissions: &lilt_lua::Permissions,
    source: &ResolvedOnlineStream,
    destination: &Path,
) -> Result<(), String> {
    use std::io::Write;
    let mut attempt = 0u32;
    loop {
        attempt += 1;
        let result = (|| -> Result<(), String> {
            let mut file = fs::File::create(destination)
                .map_err(|error| format!("无法写入下载文件：{error}"))?;
            let outcome = lilt_lua::download_media_stream_for_plugin(
                plugin_id,
                permissions,
                &source.url,
                source.headers.clone(),
                ONLINE_STREAM_TRANSFER_MAX_BYTES,
                |status, _headers| {
                    if (200..300).contains(&status) {
                        Ok(())
                    } else {
                        Err(format!("媒体请求返回 HTTP {status}"))
                    }
                },
                |chunk| {
                    file.write_all(chunk)
                        .map_err(|error| format!("写入下载文件失败：{error}"))
                },
            );
            if let Err(error) = outcome {
                let _ = fs::remove_file(destination);
                return Err(format!("音频下载失败：{error}"));
            }
            file.sync_all()
                .map_err(|error| format!("刷新下载文件失败：{error}"))?;
            Ok(())
        })();
        match result {
            Ok(()) => return Ok(()),
            Err(error)
                if attempt < ONLINE_MEDIA_ATTEMPTS
                    && media_transport_retryable(&error.to_string()) =>
            {
                thread::sleep(Duration::from_millis(
                    ONLINE_MEDIA_RETRY_DELAY_MS * u64::from(attempt),
                ));
            }
            Err(error) => {
                let _ = fs::remove_file(destination);
                return Err(error);
            }
        }
    }
}

fn online_start_buffer_bytes(song: &OnlineSong, source: &ResolvedOnlineStream) -> u64 {
    let estimate = if song.duration_ms > 0 && source.size > 0 {
        source.size.saturating_mul(ONLINE_START_BUFFER_MS) / song.duration_ms
    } else if source.bit_rate > 0 {
        source.bit_rate.saturating_mul(ONLINE_START_BUFFER_MS) / 8_000
    } else {
        ONLINE_STREAM_FALLBACK_BYTES
    };
    estimate.clamp(
        ONLINE_STREAM_MIN_BUFFER_BYTES,
        ONLINE_STREAM_TRANSFER_MAX_BYTES as u64,
    )
}

fn stream_online_media(
    plugin_id: &str,
    permissions: &lilt_lua::Permissions,
    url: &str,
    headers: BTreeMap<String, String>,
    writer: &mut CacheWriter,
    gate: &StreamGate,
) -> Result<(), String> {
    let cancel = writer.cancel_token();
    let mut written = 0u64;
    let mut attempt = 0u32;
    let mut resume_state: Option<StreamResumeState> = None;
    let mut no_store = false;
    loop {
        attempt += 1;
        if cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let resuming = written > 0;
        let expected_offset = written;
        let mut attempt_headers = headers.clone();
        if resuming {
            let validator = resume_state
                .as_ref()
                .and_then(StreamResumeState::if_range)
                .ok_or_else(|| "媒体缺少可校验的 ETag/Last-Modified，无法安全续传".to_string())?;
            attempt_headers.insert("Range".into(), format!("bytes={written}-"));
            attempt_headers.insert("If-Range".into(), validator);
        }
        let outcome = lilt_lua::download_media_stream_for_plugin(
            plugin_id,
            permissions,
            url,
            attempt_headers,
            ONLINE_STREAM_TRANSFER_MAX_BYTES,
            |status, response_headers| {
                if cancel.is_cancelled() {
                    return Err("cancelled".into());
                }
                if resuming {
                    if status != 206 {
                        return Err(format!("媒体资源已变更或续传不受支持（HTTP {status}）"));
                    }
                    let state = resume_state
                        .as_ref()
                        .ok_or_else(|| "媒体续传缺少响应校验信息".to_string())?;
                    state.verify_resume(response_headers)?;
                    if !content_range_matches(
                        response_headers.get("content-range").map(String::as_str),
                        expected_offset,
                        state.total_bytes,
                    ) {
                        return Err("媒体续传响应的 Content-Range 不匹配".into());
                    }
                } else if !(200..300).contains(&status) {
                    return Err(format!("媒体请求返回 HTTP {status}"));
                }
                if !resuming {
                    resume_state = Some(StreamResumeState::from_response_headers(response_headers));
                }
                if response_headers
                    .get("cache-control")
                    .is_some_and(|value| value.to_ascii_lowercase().contains("no-store"))
                {
                    no_store = true;
                }
                Ok(())
            },
            |chunk| {
                if cancel.is_cancelled() {
                    return Err("cancelled".into());
                }
                writer.write_chunk(chunk)?;
                written = written.saturating_add(chunk.len() as u64);
                if writer.is_persistent() && written > stream_cache::PERSISTENT_TRACK_MAX_BYTES {
                    writer.mark_no_store();
                }
                gate.set_downloaded(written);
                Ok(())
            },
        );
        match outcome {
            Ok(_) => {
                if let Some(state) = &resume_state {
                    if let Some(total) = state.total_bytes
                        && written != total
                    {
                        return Err(format!(
                            "音频下载不完整：已接收 {written} 字节，预期 {total} 字节"
                        ));
                    }
                    writer.set_validators(state.etag.clone(), state.last_modified.clone());
                }
                if no_store {
                    writer.mark_no_store();
                }
                return Ok(());
            }
            Err(_) if cancel.is_cancelled() => return Err("cancelled".into()),
            Err(error)
                if attempt < ONLINE_MEDIA_ATTEMPTS
                    && media_transport_retryable(&error.to_string()) =>
            {
                // Keep the written prefix and resume with Range + If-Range so
                // the decoder's growing file stays contiguous.
                thread::sleep(Duration::from_millis(
                    ONLINE_MEDIA_RETRY_DELAY_MS * u64::from(attempt),
                ));
            }
            Err(error) => return Err(format!("音频下载失败：{error}")),
        }
    }
}

fn spawn_online_stream_download(
    plugin_id: String,
    permissions: lilt_lua::Permissions,
    url: String,
    headers: BTreeMap<String, String>,
    mut writer: CacheWriter,
    gate: StreamGate,
) {
    let thread_gate = gate.clone();
    let spawned = thread::Builder::new()
        .name("lilt-online-stream".into())
        .spawn(move || {
            match stream_online_media(
                &plugin_id,
                &permissions,
                &url,
                headers,
                &mut writer,
                &thread_gate,
            ) {
                Ok(()) => {
                    thread_gate.finish();
                    // Cache commit failures must not turn into playback
                    // failures; dropping the writer cleans up the entry.
                    let _ = writer.commit();
                }
                Err(message) => {
                    if writer.is_cancelled() || message == "cancelled" {
                        thread_gate.cancel();
                    } else {
                        thread_gate.fail(message);
                    }
                }
            }
        });
    if let Err(error) = spawned {
        gate.fail(format!("无法启动流式下载：{error}"));
    }
}

#[allow(clippy::too_many_arguments)]
fn online_play_audio_worker(
    runtime: &mut PluginRuntime,
    cache: &StreamCache,
    cancel: &CancelToken,
    song: &OnlineSong,
    quality_key: &str,
    source_name: &str,
    playing: bool,
    resume_ms: u64,
) -> Result<OnlinePlayAudio, String> {
    if cancel.is_cancelled() {
        return Err("cancelled".into());
    }
    let requested_quality = normalize_quality(quality_key);
    if let Some(hit) = cache.lookup_fast(&song.provider, &song.remote_id, &requested_quality) {
        return Ok(OnlinePlayAudio {
            song: song.clone(),
            source_name: source_name.to_string(),
            actual_quality: normalize_quality(&hit.actual_quality),
            path: hit.path.display().to_string(),
            playing,
            resume_ms,
            stream_gate: None,
            lease: Some(hit.lease),
        });
    }
    let source = resolve_online_stream(runtime, song, quality_key)?;
    let actual_quality = normalize_quality(&source.actual_quality);
    if cancel.is_cancelled() {
        return Err("cancelled".into());
    }
    if let Some(hit) = cache.lookup_exact(
        &song.provider,
        &song.remote_id,
        &requested_quality,
        &actual_quality,
        &source.suffix,
    ) {
        return Ok(OnlinePlayAudio {
            song: song.clone(),
            source_name: source_name.to_string(),
            actual_quality,
            path: hit.path.display().to_string(),
            playing,
            resume_ms,
            stream_gate: None,
            lease: Some(hit.lease),
        });
    }
    let prepared = cache.prepare_download(
        &song.provider,
        &song.remote_id,
        &requested_quality,
        &actual_quality,
        &source.suffix,
        source.storage_policy.admit(source.size),
        cancel.clone(),
    )?;
    let data_path = prepared.data_path.clone();
    let _persistent = prepared.persistent;
    let playback_lease = prepared.playback_lease;
    let writer = prepared.writer;
    if cancel.is_cancelled() {
        drop(playback_lease);
        drop(writer);
        return Err("cancelled".into());
    }
    let target_bytes = online_start_buffer_bytes(song, &source);
    let total_bytes = if source.size > 0 {
        source.size
    } else if source.bit_rate > 0 && song.duration_ms > 0 {
        source.bit_rate.saturating_mul(song.duration_ms) / 8_000
    } else {
        0
    };
    let gate = StreamGate::new();
    gate.set_total_bytes(total_bytes);
    spawn_online_stream_download(
        song.plugin_id.clone(),
        runtime.manifest().permissions.clone(),
        source.url,
        source.headers,
        writer,
        gate.clone(),
    );
    stream_cache::wait_for_buffer(&gate, target_bytes, cancel)?;
    Ok(OnlinePlayAudio {
        song: song.clone(),
        source_name: source_name.to_string(),
        actual_quality,
        path: data_path.display().to_string(),
        playing,
        resume_ms,
        stream_gate: Some(gate),
        lease: Some(playback_lease),
    })
}

fn sanitize_download_component(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    let limited: String = trimmed.chars().take(80).collect();
    limited
        .trim_end_matches(|ch: char| ch == '.' || ch.is_whitespace())
        .to_string()
}

fn online_download_stem(song: &OnlineSong) -> String {
    let title = sanitize_download_component(&song.title);
    let artist = sanitize_download_component(&song.artist);
    let artist = if artist.is_empty() || artist == "未知艺术家" {
        String::new()
    } else {
        artist
    };
    match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} - {title}"),
        (true, false) => title,
        (false, true) => artist,
        (true, true) => {
            let safe: String = song
                .remote_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if safe.is_empty() {
                "sulafat-online".into()
            } else {
                format!("sulafat-online-{safe}")
            }
        }
    }
}

fn unique_download_path(dir: &Path, stem: &str, suffix: &str) -> PathBuf {
    let safe_suffix: String = suffix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let suffix = if safe_suffix.is_empty() {
        "mp3".to_string()
    } else {
        safe_suffix
    };
    let mut candidate = dir.join(format!("{stem}.{suffix}"));
    let mut index = 2u32;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({index}).{suffix}"));
        index += 1;
    }
    candidate
}

/// Write a lyric sidecar into a `Lyrics/` folder. Like Android's SAF export,
/// an existing file with the same name is kept as is.
fn write_lyric_file_in_folder(
    lyrics_dir: &Path,
    file_name: &str,
    lyrics: &str,
) -> Result<(), String> {
    if lyrics.trim().is_empty() {
        return Ok(());
    }
    fs::create_dir_all(lyrics_dir).map_err(|error| format!("无法创建歌词文件夹：{error}"))?;
    let path = lyrics_dir.join(file_name);
    if path.exists() {
        return Ok(());
    }
    let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
    let temp = lyrics_dir.join(format!(".{file_name}.tmp-{nonce}"));
    fs::write(&temp, lyrics.as_bytes()).map_err(|error| format!("写入歌词文件失败：{error}"))?;
    if stream_cache::atomic_replace(&temp, &path).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("保存歌词文件失败".into());
    }
    Ok(())
}

/// The `Lyrics/` folder that belongs to a `Sulafat Download/` folder.
fn download_lyrics_dir(download_dir: &Path) -> PathBuf {
    download_dir
        .parent()
        .unwrap_or(download_dir)
        .join(SAF_LYRICS_FOLDER_NAME)
}

fn numbered_target_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, suffix) = match name.rsplit_once('.') {
        Some((stem, suffix)) if !stem.is_empty() && !suffix.is_empty() => (stem, Some(suffix)),
        _ => (name, None),
    };
    let mut index = 2u32;
    loop {
        let file_name = match suffix {
            Some(suffix) => format!("{stem} ({index}).{suffix}"),
            None => format!("{stem} ({index})"),
        };
        let candidate = dir.join(file_name);
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

fn files_identical(left: &Path, right: &Path) -> bool {
    match (fs::metadata(left), fs::metadata(right)) {
        (Ok(a), Ok(b)) if a.len() == b.len() => fs::read(left).ok() == fs::read(right).ok(),
        _ => false,
    }
}

/// Move a legacy file into a category folder without replacing an existing
/// file: identical content is dropped, different content gets a numbered name.
fn move_legacy_file(source: &Path, target_dir: &Path) -> Option<PathBuf> {
    let name = source.file_name()?.to_str()?.to_string();
    let mut target = target_dir.join(&name);
    if target.exists() {
        if files_identical(source, &target) {
            let _ = fs::remove_file(source);
            return Some(target);
        }
        target = numbered_target_path(target_dir, &name);
    }
    if fs::rename(source, &target).is_ok() {
        return Some(target);
    }
    if fs::copy(source, &target).is_ok() {
        let _ = fs::remove_file(source);
        return Some(target);
    }
    None
}

/// Fold the legacy `Sulafat Downloads/` folder into the current desktop
/// layout: audio and other files go to `Sulafat Download/`, `.lrc` sidecars
/// go to `Lyrics/`. Nothing is overwritten and the legacy folder is removed
/// only once it is empty.
fn migrate_legacy_local_downloads(root: &Path) {
    let legacy = root.join(LEGACY_DOWNLOAD_FOLDER_NAME);
    if !legacy.is_dir() {
        return;
    }
    let download_dir = root.join(DOWNLOAD_FOLDER_NAME);
    let lyrics_dir = root.join(SAF_LYRICS_FOLDER_NAME);
    let mut files: Vec<PathBuf> = WalkDir::new(&legacy)
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.path().to_path_buf())
        .collect();
    files.sort();
    for file in files {
        let is_lyric = file
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"));
        let target_dir = if is_lyric { &lyrics_dir } else { &download_dir };
        let _ = fs::create_dir_all(target_dir);
        let _ = move_legacy_file(&file, target_dir);
    }
    for entry in WalkDir::new(&legacy)
        .follow_links(false)
        .contents_first(true)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_dir() {
            let _ = fs::remove_dir(entry.path());
        }
    }
    let empty = fs::read_dir(&legacy)
        .map(|mut dir| dir.next().is_none())
        .unwrap_or(false);
    if empty {
        let _ = fs::remove_dir(&legacy);
    }
}

/// Create the same category folders Android's SAF layout uses under a desktop
/// library root and fold the legacy download folder into them.
fn ensure_local_layout(root: &Path) {
    for name in SAF_LAYOUT_DIRS {
        let _ = fs::create_dir_all(root.join(name));
    }
    migrate_legacy_local_downloads(root);
}

fn push_unique_lrc(candidates: &mut Vec<String>, name: String) {
    let key = name.to_lowercase();
    if !candidates
        .iter()
        .any(|existing| existing.to_lowercase() == key)
    {
        candidates.push(name);
    }
}

/// `Song (2)` → `Song`; the numbering used by duplicated downloads.
fn strip_numbered_copy_suffix(stem: &str) -> Option<&str> {
    let rest = stem.strip_suffix(')')?;
    let open = rest.rfind(" (")?;
    let number = &rest[open + 2..];
    if number.is_empty()
        || number == "0"
        || number == "1"
        || !number.chars().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let base = rest[..open].trim_end();
    (!base.is_empty()).then_some(base)
}

/// File names a lyric in the library's `Lyrics/` folder may use for a track:
/// the audio file stem, its un-numbered stem, and the metadata-derived
/// `歌手 - 歌名.lrc` written by the online lyric completion.
fn lyrics_candidate_names(title: &str, artist: &str, file_stem: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    push_unique_lrc(&mut candidates, format!("{file_stem}.lrc"));
    if let Some(base) = strip_numbered_copy_suffix(file_stem) {
        push_unique_lrc(&mut candidates, format!("{base}.lrc"));
    }
    push_unique_lrc(&mut candidates, local_lyric_file_name(title, artist));
    candidates
}

fn lyrics_folder_files(dir: &Path) -> HashMap<String, PathBuf> {
    let mut files = HashMap::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file()
                || !path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"))
            {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            files.entry(name.to_lowercase()).or_insert(path);
        }
    }
    files
}

fn apply_lyrics_folder_sidecars_local(root: &Path, tracks: &mut [ScannedTrack]) {
    let lyrics = lyrics_folder_files(&root.join(SAF_LYRICS_FOLDER_NAME));
    if lyrics.is_empty() {
        return;
    }
    for track in tracks.iter_mut().filter(|track| track.lyrics.is_empty()) {
        let stem = Path::new(&track.track.id)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("")
            .to_string();
        for candidate in lyrics_candidate_names(&track.track.title, &track.track.artist, &stem) {
            let Some(path) = lyrics.get(&candidate.to_lowercase()) else {
                continue;
            };
            let lines = fs::read(path)
                .ok()
                .map(|bytes| parse_lrc(&decode_text(&bytes)))
                .unwrap_or_default();
            if !lines.is_empty() {
                track.lyrics = lines;
                track.lyric_source = "Lyrics 文件夹".into();
                break;
            }
        }
    }
}

fn clean_download_tag_text(value: Option<&str>, unknown: &[&str]) -> Option<String> {
    let text = value?.trim();
    if text.is_empty() || unknown.contains(&text) {
        None
    } else {
        Some(text.to_string())
    }
}

fn download_tags_from_song(song: &OnlineSong) -> DownloadTags {
    DownloadTags {
        title: clean_download_tag_text(Some(&song.title), &["未知歌曲"]),
        artist: clean_download_tag_text(Some(&song.artist), &["未知艺术家"]),
        album: clean_download_tag_text(Some(&song.album), &["未知专辑"]),
        album_artist: clean_download_tag_text(Some(&song.artist), &["未知艺术家"]),
        cover_url: song
            .cover_url
            .as_deref()
            .map(str::trim)
            .filter(|url| url.starts_with("https://"))
            .map(str::to_string),
        ..Default::default()
    }
}

fn apply_download_song_value(tags: &mut DownloadTags, value: &serde_json::Value) -> Option<String> {
    if let Some(title) = clean_download_tag_text(
        value.get("title").and_then(serde_json::Value::as_str),
        &["未知歌曲"],
    ) {
        tags.title = Some(title);
    }
    let artists = Backend::artist_names(&value["artists"]);
    if artists != "未知艺术家" {
        tags.artist = Some(artists.clone());
        tags.album_artist = Some(artists);
    }
    if let Some(album) = clean_download_tag_text(
        value.get("albumName").and_then(serde_json::Value::as_str),
        &["未知专辑"],
    ) {
        tags.album = Some(album);
    }
    if let Some(url) = value
        .get("coverUrl")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|url| url.starts_with("https://"))
    {
        tags.cover_url = Some(url.to_string());
    }
    value
        .get("albumId")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

fn download_lyrics_text(value: &serde_json::Value) -> Option<String> {
    let has_lyrics = |entry: &&serde_json::Value| {
        entry.get("lrc").is_some() || entry.get("wordByWord").is_some()
    };
    let entry = if has_lyrics(&value) {
        Some(value)
    } else {
        value.as_array().and_then(|items| {
            items
                .iter()
                .find(|item| {
                    item.get("synced").and_then(serde_json::Value::as_bool) == Some(true)
                        && has_lyrics(item)
                })
                .or_else(|| items.iter().find(has_lyrics))
        })
    }?;
    let lrc = entry
        .get("lrc")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim();
    let translation = entry
        .get("translation")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim();
    if !translation.is_empty() {
        let lines = parse_online_lyrics_value(entry);
        let merged = lyric_entries_to_lrc(&lines);
        let merged = merged.trim_end_matches('\n');
        if !merged.is_empty() {
            return Some(merged.to_string());
        }
    }
    if !lrc.is_empty() {
        return Some(lrc.to_string());
    }
    let lines = parse_online_lyrics_value(entry);
    let text = lyric_entries_to_lrc(&lines);
    let text = text.trim_end_matches('\n');
    (!text.is_empty()).then(|| text.to_string())
}

fn gateway_u64(value: &serde_json::Value, key: &str) -> Option<u64> {
    value.get(key).and_then(|item| {
        item.as_u64()
            .or_else(|| item.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64))
    })
}

fn fetch_download_tags(runtime: &mut PluginRuntime, song: &OnlineSong) -> (DownloadTags, bool) {
    let mut tags = download_tags_from_song(song);
    let song_ok = match retry_gateway_call(
        || runtime.call("song", serde_json::json!({"id": song.remote_id})),
        thread::sleep,
    ) {
        Ok(value) => {
            if let Some(album_id) = apply_download_song_value(&mut tags, &value)
                && let Ok(album) = retry_gateway_call(
                    || runtime.call("album", serde_json::json!({"id": album_id})),
                    thread::sleep,
                )
            {
                if let Some(year) =
                    gateway_u64(&album, "year").filter(|year| (1000..=9999).contains(year))
                {
                    tags.year = Some(year as u32);
                }
                if tags.album.is_none() {
                    tags.album = clean_download_tag_text(
                        album.get("title").and_then(serde_json::Value::as_str),
                        &["未知专辑"],
                    );
                }
                if tags.cover_url.is_none() {
                    tags.cover_url = album
                        .get("coverUrl")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|url| url.starts_with("https://"))
                        .map(str::to_string);
                }
            }
            true
        }
        Err(_) => false,
    };
    if let Ok(value) = retry_gateway_call(
        || runtime.lyrics(&song.provider, &song.remote_id),
        thread::sleep,
    ) {
        tags.lyrics = download_lyrics_text(&value);
    }
    (tags, song_ok)
}

fn detect_cover_mime(data: &[u8]) -> Option<lofty::picture::MimeType> {
    use lofty::picture::MimeType;
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MimeType::Jpeg)
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(MimeType::Png)
    } else if data.starts_with(b"GIF8") {
        Some(MimeType::Gif)
    } else if data.starts_with(b"BM") {
        Some(MimeType::Bmp)
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some(MimeType::Unknown("image/webp".into()))
    } else {
        None
    }
}

fn write_download_tags(
    path: &Path,
    tags: &DownloadTags,
    cover: Option<(&[u8], lofty::picture::MimeType)>,
) -> Result<(), String> {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::picture::{Picture, PictureType};
    use lofty::probe::Probe;
    use lofty::tag::{Accessor, ItemKey, Tag, TagExt};

    let tagged = Probe::open(path)
        .map_err(|error| format!("打开音频文件失败：{error}"))?
        .guess_file_type()
        .map_err(|error| format!("识别音频格式失败：{error}"))?
        .read()
        .map_err(|error| format!("读取音频标签失败：{error}"))?;
    let tag_type = tagged.primary_tag_type();
    let mut tag = tagged
        .primary_tag()
        .cloned()
        .unwrap_or_else(|| Tag::new(tag_type));
    if let Some(title) = tags.title.as_deref() {
        tag.set_title(title.to_string());
    }
    if let Some(artist) = tags.artist.as_deref() {
        tag.set_artist(artist.to_string());
    }
    if let Some(album) = tags.album.as_deref() {
        tag.set_album(album.to_string());
    }
    if let Some(album_artist) = tags.album_artist.as_deref() {
        tag.insert_text(ItemKey::AlbumArtist, album_artist.to_string());
    }
    if let Some(year) = tags.year {
        tag.set_year(year);
    }
    if let Some(lyrics) = tags
        .lyrics
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        tag.insert_text(ItemKey::Lyrics, lyrics.to_string());
    }
    if let Some((data, mime)) = cover
        && !data.is_empty()
    {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(Picture::new_unchecked(
            PictureType::CoverFront,
            Some(mime),
            None,
            data.to_vec(),
        ));
    }
    let mut write_options = WriteOptions::new();
    write_options.use_id3v23(true);
    tag.save_to_path(path, write_options)
        .map_err(|error| format!("写入音频标签失败：{error}"))
}

fn enrich_download_file(
    runtime: &mut PluginRuntime,
    path: &Path,
    song: &OnlineSong,
) -> DownloadEnrichment {
    let (tags, song_ok) = fetch_download_tags(runtime, song);
    let cover = tags.cover_url.as_deref().and_then(|url| {
        let bytes = runtime
            .download_media(url, BTreeMap::new(), DOWNLOAD_COVER_MAX_BYTES)
            .ok()?;
        let mime = detect_cover_mime(&bytes)?;
        Some((bytes, mime))
    });
    let mut warnings = Vec::new();
    if !song_ok {
        warnings.push("在线元数据获取失败".to_string());
    }
    if tags.cover_url.is_some() && cover.is_none() {
        warnings.push("封面获取失败".to_string());
    }
    let cover_ref = cover
        .as_ref()
        .map(|(bytes, mime)| (bytes.as_slice(), mime.clone()));
    if let Err(error) = write_download_tags(path, &tags, cover_ref) {
        warnings.push(format!("标签写入失败：{error}"));
    }
    let lyrics = tags
        .lyrics
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    DownloadEnrichment {
        warning: (!warnings.is_empty()).then(|| warnings.join("；")),
        lyrics,
    }
}

fn lyric_entries_to_lrc(lines: &[LyricEntry]) -> String {
    let mut out = String::new();
    for line in lines {
        append_lrc_line(&mut out, line.time_ms, &line.text);
        if line.time_ms > 0
            && let Some(translation) = line
                .translation
                .as_deref()
                .map(str::trim)
                .filter(|translation| !translation.is_empty())
        {
            append_lrc_line(&mut out, line.time_ms, translation);
        }
    }
    out
}

fn append_lrc_line(out: &mut String, time_ms: u64, text: &str) {
    let text = text.trim_end();
    if text.trim().is_empty() {
        return;
    }
    if time_ms > 0 {
        out.push_str(&format_lrc_timestamp(time_ms));
        out.push_str(text);
    } else {
        out.push_str(text.trim());
    }
    out.push('\n');
}

fn local_lyric_file_name(title: &str, artist: &str) -> String {
    let title = sanitize_download_component(title);
    let artist = sanitize_download_component(artist);
    let artist = if artist.is_empty() || artist == "未知艺术家" {
        String::new()
    } else {
        artist
    };
    let stem = match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} - {title}"),
        (true, false) => title,
        (false, true) => artist,
        (true, true) => "sulafat-lyrics".into(),
    };
    format!("{stem}.lrc")
}

fn saf_exported_file_number(candidate: &str, wanted: &str) -> Option<u32> {
    if candidate == wanted {
        return Some(0);
    }
    let (stem, suffix) = wanted.rsplit_once('.')?;
    let prefix = format!("{stem} (");
    let suffix = format!(").{suffix}");
    candidate
        .strip_prefix(&prefix)?
        .strip_suffix(&suffix)?
        .parse::<u32>()
        .ok()
        .filter(|number| *number >= 2)
}

fn exported_saf_file(folder_uri: &str, file_name: &str) -> (String, String) {
    let mut best: Option<(u32, String, String)> = None;
    if let Ok(entries) = bern::files::list(folder_uri) {
        for entry in entries {
            if entry.folder {
                continue;
            }
            if let Some(number) = saf_exported_file_number(&entry.name, file_name)
                && best
                    .as_ref()
                    .is_none_or(|(current, _, _)| number >= *current)
            {
                best = Some((number, entry.url, entry.name));
            }
        }
    }
    match best {
        Some((_, uri, name)) => (uri, name),
        None => (folder_uri.to_string(), file_name.to_string()),
    }
}

fn saf_export_label(folder_uri: &str, file_uri: &str, file_name: &str) -> String {
    let exported_label = folder_label(file_uri);
    if exported_label.contains('/') {
        exported_label
    } else {
        format!("{}/{}", folder_label(folder_uri), file_name)
    }
}

fn saf_folder_has_file(tree_uri: &str, folder_name: &str, file_name: &str) -> bool {
    let Ok(entries) = bern::files::list(tree_uri) else {
        return false;
    };
    let Some(folder) = entries
        .into_iter()
        .find(|entry| entry.folder && entry.name == folder_name)
    else {
        return false;
    };
    let Ok(files) = bern::files::list(&folder.url) else {
        return false;
    };
    files.iter().any(|entry| {
        !entry.folder
            && (entry.name == file_name
                || saf_exported_file_number(&entry.name, file_name).is_some())
    })
}

fn export_saf_file_into_folder_unlocked(
    tree_uri: &str,
    folder_name: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<(String, String), String> {
    let staging_root = data_dir().join("downloads");
    fs::create_dir_all(&staging_root)
        .map_err(|error| format!("无法创建 SAF 导出暂存目录：{error}"))?;
    let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
    let staging = staging_root.join(format!("export-{}-{nonce}", std::process::id()));
    let written = (|| -> Result<(String, String), String> {
        let export_dir = staging.join(folder_name);
        fs::create_dir_all(&export_dir)
            .map_err(|error| format!("无法创建 SAF 导出暂存目录：{error}"))?;
        fs::write(export_dir.join(file_name), bytes)
            .map_err(|error| format!("无法写入 SAF 导出暂存文件：{error}"))?;
        let folder_uri = bern::platform::export_path(&export_dir, tree_uri)
            .map_err(|error| format!("无法写入 SAF 文件夹：{}", error.message))?;
        let (file_uri, exported_name) = exported_saf_file(&folder_uri, file_name);
        let label = saf_export_label(&folder_uri, &file_uri, &exported_name);
        Ok((file_uri, label))
    })();
    let _ = fs::remove_dir_all(&staging);
    written
}

#[cfg(target_os = "android")]
fn export_saf_file_into_folder(
    tree_uri: &str,
    folder_name: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<(String, String), String> {
    let _guard = SAF_EXPORT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    export_saf_file_into_folder_unlocked(tree_uri, folder_name, file_name, bytes)
}

fn export_saf_lyrics(tree_uri: &str, file_name: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let _guard = SAF_EXPORT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if saf_folder_has_file(tree_uri, SAF_LYRICS_FOLDER_NAME, file_name) {
        return Ok(());
    }
    export_saf_file_into_folder_unlocked(
        tree_uri,
        SAF_LYRICS_FOLDER_NAME,
        file_name,
        text.as_bytes(),
    )
    .map(|_| ())
}

#[cfg(target_os = "android")]
fn ensure_saf_layout(tree_uri: &str) -> Result<(), String> {
    let _guard = SAF_EXPORT_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let staging_root = data_dir().join("downloads");
    fs::create_dir_all(&staging_root)
        .map_err(|error| format!("无法创建 SAF 布局暂存目录：{error}"))?;
    let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
    let staging = staging_root.join(format!("layout-{}-{nonce}", std::process::id()));
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&staging)
            .map_err(|error| format!("无法创建 SAF 布局暂存目录：{error}"))?;
        for name in SAF_LAYOUT_DIRS {
            let dir = staging.join(name);
            fs::create_dir_all(&dir)
                .map_err(|error| format!("无法创建 SAF 分类目录 {name}：{error}"))?;
            bern::platform::export_path(&dir, tree_uri)
                .map_err(|error| format!("无法在 SAF 创建目录 {name}：{}", error.message))?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

#[cfg(target_os = "android")]
fn ensure_saf_layout_for_trees(trees: &[String]) {
    let mut seen = HashSet::new();
    for tree in trees {
        let trimmed = tree.trim();
        if is_saf_url(trimmed) && seen.insert(trimmed.to_string()) {
            let _ = ensure_saf_layout(trimmed);
        }
    }
}

#[cfg(target_os = "android")]
fn spawn_saf_layout_setup(trees: Vec<String>) {
    let trees: Vec<String> = trees
        .into_iter()
        .map(|tree| tree.trim().to_string())
        .filter(|tree| is_saf_url(tree))
        .collect();
    if trees.is_empty() {
        return;
    }
    let _ = thread::Builder::new()
        .name("lilt-saf-layout".into())
        .spawn(move || ensure_saf_layout_for_trees(&trees));
}

fn run_online_download_worker(
    source: &PluginSource,
    options: RuntimeOptions,
    song: &OnlineSong,
    quality_key: &str,
    source_name: &str,
    target: &DownloadTarget,
    stem: &str,
) -> Result<OnlineDownloadOutcome, String> {
    let mut runtime = PluginRuntime::with_options(source, options)
        .map_err(|error| format!("{source_name}：无法加载在线插件：{error}"))?;
    let resolved = fetch_online_stream(&mut runtime, song, quality_key)
        .map_err(|message| format!("{source_name}：{message}"))?;
    let permissions = runtime.manifest().permissions.clone();
    let suffix = resolved.suffix.clone();
    match target {
        DownloadTarget::Folder(dir) => {
            fs::create_dir_all(dir).map_err(|error| format!("无法创建下载目录：{error}"))?;
            let path = unique_download_path(dir, stem, &suffix);
            let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
            let temp = dir.join(format!(".{stem}.tmp-{nonce}"));
            stream_online_to_file(&song.plugin_id, &permissions, &resolved, &temp)?;
            let enrichment = enrich_download_file(&mut runtime, &temp, song);
            if stream_cache::atomic_replace(&temp, &path).is_err() {
                let _ = fs::remove_file(&temp);
                return Err("无法保存下载文件".into());
            }
            let mut warning = enrichment.warning;
            if let Some(lyrics) = enrichment.lyrics.as_deref() {
                let lyrics_name = format!("{stem}.lrc");
                if let Err(error) =
                    write_lyric_file_in_folder(&download_lyrics_dir(dir), &lyrics_name, lyrics)
                {
                    warning = Some(match warning {
                        Some(existing) => format!("{existing}；{error}"),
                        None => error,
                    });
                }
            }
            let label = path.display().to_string();
            Ok(OnlineDownloadOutcome {
                path,
                label,
                warning,
            })
        }
        DownloadTarget::SafTree {
            tree_uri,
            staging_root,
        } => {
            fs::create_dir_all(staging_root)
                .map_err(|error| format!("无法创建下载暂存目录：{error}"))?;
            let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
            let staging = staging_root.join(format!("stage-{}-{nonce}", std::process::id()));
            let written = (|| -> Result<(PathBuf, String, Option<String>), String> {
                let export_dir = staging.join(SAF_DOWNLOAD_FOLDER_NAME);
                fs::create_dir_all(&export_dir)
                    .map_err(|error| format!("无法创建下载暂存目录：{error}"))?;
                let temp = staging.join(format!(".{stem}.part"));
                stream_online_to_file(&song.plugin_id, &permissions, &resolved, &temp)?;
                let enrichment = enrich_download_file(&mut runtime, &temp, song);
                let file_name = format!("{stem}.{suffix}");
                let staged = export_dir.join(&file_name);
                if stream_cache::atomic_replace(&temp, &staged).is_err() {
                    return Err("无法写入下载暂存文件".into());
                }
                let (folder_uri, exported_uri, exported_name) = {
                    let _guard = SAF_EXPORT_LOCK
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    let folder_uri = bern::platform::export_path(&export_dir, tree_uri)
                        .map_err(|error| format!("无法写入媒体库文件夹：{}", error.message))?;
                    let (exported_uri, exported_name) = exported_saf_file(&folder_uri, &file_name);
                    (folder_uri, exported_uri, exported_name)
                };
                let label = saf_export_label(&folder_uri, &exported_uri, &exported_name);
                let mut warning = enrichment.warning;
                if let Some(lyrics) = enrichment.lyrics.as_deref() {
                    let lyrics_name = format!("{stem}.lrc");
                    if export_saf_lyrics(tree_uri, &lyrics_name, lyrics).is_err() {
                        warning = Some(match warning {
                            Some(existing) => format!("{existing}；歌词文件导出失败"),
                            None => "歌词文件导出失败".into(),
                        });
                    }
                }
                Ok((PathBuf::from(exported_uri), label, warning))
            })();
            let _ = fs::remove_dir_all(&staging);
            let (path, label, warning) = written?;
            Ok(OnlineDownloadOutcome {
                path,
                label,
                warning,
            })
        }
    }
}

fn remote_playlist_source_id(plugin_id: &str, provider: &str) -> String {
    format!("{plugin_id}:{provider}")
}

fn remote_playlist_id(plugin_id: &str, provider: &str, remote_id: &str) -> String {
    format!("remote:{plugin_id}:{provider}:{remote_id}")
}

fn json_scalar_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => {
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_string())
        }
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn json_text_field(value: &serde_json::Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(json_scalar_text))
        .unwrap_or_default()
}

fn json_u64_field(value: &serde_json::Value, keys: &[&str]) -> u64 {
    keys.iter()
        .find_map(|key| {
            let field = value.get(*key)?;
            field
                .as_u64()
                .or_else(|| field.as_i64().and_then(|number| u64::try_from(number).ok()))
                .or_else(|| field.as_str().and_then(|text| text.trim().parse().ok()))
        })
        .unwrap_or(0)
}

fn json_owner_name(value: &serde_json::Value) -> String {
    if let Some(owner) = value.get("owner") {
        if let Some(text) = json_scalar_text(owner) {
            // Some gateways put the raw account id in `owner` instead of a
            // human name; never surface that id in the playlist subtitle.
            return if text.chars().all(|ch| ch.is_ascii_digit()) {
                String::new()
            } else {
                text
            };
        }
        let name = json_text_field(owner, &["name", "nickname"]);
        if !name.is_empty() {
            return name;
        }
    }
    json_text_field(value, &["ownerName", "nickname"])
}

fn remote_playlist_from_item(
    item: &serde_json::Value,
    gateway: &OnlineGateway,
    synced_at: u64,
) -> Option<RemotePlaylistRecord> {
    let remote_id = json_text_field(item, &["id", "playlistId"]);
    if remote_id.is_empty() {
        return None;
    }
    let mut name = json_text_field(item, &["name", "title"]);
    if name.is_empty() {
        name = "未命名歌单".into();
    }
    let description = json_text_field(item, &["description", "copywriter", "updateFrequency"]);
    Some(RemotePlaylistRecord {
        id: remote_playlist_id(&gateway.plugin_id, &gateway.provider, &remote_id),
        remote_id,
        plugin_id: gateway.plugin_id.clone(),
        provider: gateway.provider.clone(),
        source_name: gateway.plugin_name.clone(),
        name,
        description,
        owner_name: json_owner_name(item),
        song_count: json_u64_field(item, &["songCount", "trackCount"]),
        synced_at,
        ..RemotePlaylistRecord::default()
    })
}

fn remote_playlist_page_items(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value
        .as_array()
        .or_else(|| value.get("playlists").and_then(serde_json::Value::as_array))
}

fn remote_playlist_song_items(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value
        .as_array()
        .or_else(|| value.get("songs").and_then(serde_json::Value::as_array))
}

fn run_remote_playlists_worker(
    gateway: &OnlineGateway,
) -> Result<Vec<RemotePlaylistRecord>, String> {
    let mut runtime = PluginRuntime::with_options(&gateway.source, gateway.options.clone())
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let synced_at = now_secs();
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut offset = 0usize;
    for page in 0..REMOTE_PLAYLIST_MAX_PAGES {
        if page > 0 {
            thread::sleep(Duration::from_millis(REMOTE_PLAYLIST_PAGE_DELAY_MS));
        }
        let value = retry_gateway_call(
            || runtime.playlists(&gateway.provider, REMOTE_PLAYLIST_PAGE_SIZE, offset),
            thread::sleep,
        )
        .map_err(|failure| match failure {
            GatewayCallFailure::Plugin(error) => error.to_string(),
            GatewayCallFailure::Gateway(value) => gateway_error_text(&value),
            GatewayCallFailure::Cancelled => "已取消".into(),
        })?;
        let items =
            remote_playlist_page_items(&value).ok_or_else(|| "远程歌单列表格式无效".to_string())?;
        if items.is_empty() {
            break;
        }
        let page_len = items.len();
        for item in items {
            if let Some(record) = remote_playlist_from_item(item, gateway, synced_at)
                && seen.insert(record.id.clone())
            {
                records.push(record);
            }
        }
        offset = offset.saturating_add(page_len);
        if page_len < REMOTE_PLAYLIST_PAGE_SIZE {
            break;
        }
    }
    Ok(records)
}

fn run_remote_playlist_songs_worker(
    gateway: &OnlineGateway,
    remote_playlist_id: &str,
) -> Result<Vec<RemotePlaylistTrack>, String> {
    let mut runtime = PluginRuntime::with_options(&gateway.source, gateway.options.clone())
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut offset = 0usize;
    for page in 0..REMOTE_PLAYLIST_SONG_MAX_PAGES {
        if page > 0 {
            thread::sleep(Duration::from_millis(REMOTE_PLAYLIST_PAGE_DELAY_MS));
        }
        let value = retry_gateway_call(
            || {
                runtime.playlist_songs(
                    &gateway.provider,
                    remote_playlist_id,
                    REMOTE_PLAYLIST_PAGE_SIZE,
                    offset,
                )
            },
            thread::sleep,
        )
        .map_err(|failure| match failure {
            GatewayCallFailure::Plugin(error) => error.to_string(),
            GatewayCallFailure::Gateway(value) => gateway_error_text(&value),
            GatewayCallFailure::Cancelled => "已取消".into(),
        })?;
        let items =
            remote_playlist_song_items(&value).ok_or_else(|| "远程歌单曲目格式无效".to_string())?;
        if items.is_empty() {
            break;
        }
        let page_len = items.len();
        for item in items {
            if let Some(song) = online_song_from_item(
                item,
                &gateway.plugin_id,
                &gateway.provider,
                &gateway.plugin_name,
            ) && seen.insert(song.id.clone())
            {
                records.push(RemotePlaylistTrack::from_song(&song));
            }
        }
        offset = offset.saturating_add(page_len);
        if page_len < REMOTE_PLAYLIST_PAGE_SIZE {
            break;
        }
    }
    Ok(records)
}

fn run_remote_playlists_sync_worker(
    gateways: Vec<OnlineGateway>,
) -> Vec<RemotePlaylistSourceOutcome> {
    let mut outcomes = Vec::new();
    for gateway in gateways {
        let source_id = remote_playlist_source_id(&gateway.plugin_id, &gateway.provider);
        let outcome = run_remote_playlists_worker(&gateway);
        outcomes.push(RemotePlaylistSourceOutcome {
            source_id,
            plugin_id: gateway.plugin_id,
            provider: gateway.provider,
            source_name: gateway.plugin_name,
            synced_at: now_secs(),
            outcome,
        });
    }
    outcomes
}

fn run_online_favorites_worker(
    source: &PluginSource,
    options: RuntimeOptions,
    plugin_id: &str,
    provider: &str,
    plugin_name: &str,
) -> Result<Vec<OnlineFavoriteRecord>, String> {
    let mut runtime = PluginRuntime::with_options(source, options)
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    // Gateways clamp one `favorites` page (for example 100 rows), so walk
    // offsets until a short page or the safety ceiling instead of stopping at
    // the first page.
    const PAGE_SIZE: usize = 100;
    const MAX_PAGES: usize = 50;
    let mut records: Vec<OnlineFavoriteRecord> = Vec::new();
    let mut seen = HashSet::new();
    let mut offset = 0usize;
    for page in 0..MAX_PAGES {
        if page > 0 {
            thread::sleep(Duration::from_millis(ONLINE_FAVORITES_PAGE_DELAY_MS));
        }
        let value = retry_gateway_call(
            || {
                runtime.call(
                    "favorites",
                    serde_json::json!({"limit": PAGE_SIZE, "offset": offset}),
                )
            },
            thread::sleep,
        )
        .map_err(|failure| match failure {
            GatewayCallFailure::Plugin(error) => error.to_string(),
            GatewayCallFailure::Gateway(value) => gateway_error_text(&value),
            GatewayCallFailure::Cancelled => "已取消".into(),
        })?;
        let items = value
            .as_array()
            .or_else(|| value.get("songs").and_then(serde_json::Value::as_array))
            .ok_or_else(|| "在线喜欢列表格式无效".to_string())?;
        if items.is_empty() {
            break;
        }
        let page_len = items.len();
        for item in items {
            if let Some(song) = online_song_from_item(item, plugin_id, provider, plugin_name)
                && seen.insert(song.id.clone())
            {
                records.push(OnlineFavoriteRecord::from_song(&song, now_secs()));
            }
        }
        offset = offset.saturating_add(page_len);
        if page_len < PAGE_SIZE {
            break;
        }
    }
    Ok(records)
}

/// Ask a gateway whether one remote track is already liked. Older plugins
/// that do not declare `favoriteState` return `Ok(None)`; the caller then
/// keeps the legacy unconditional write behavior.
fn query_online_favorite_state(
    runtime: &mut PluginRuntime,
    remote_id: &str,
) -> Result<Option<bool>, String> {
    if !runtime.manifest().has_capability(FAVORITE_STATE_CAPABILITY) {
        return Ok(None);
    }
    let value = runtime
        .call("favoriteState", serde_json::json!({"id": remote_id}))
        .map_err(|error| error.to_string())?;
    if value.get("error").is_some() {
        return Err(gateway_error_text(&value));
    }
    if let Some(state) = value.get("favorite").and_then(serde_json::Value::as_bool) {
        return Ok(Some(state));
    }
    match value.as_bool() {
        Some(state) => Ok(Some(state)),
        None => Err("在线喜欢状态格式无效".into()),
    }
}

fn favorite_write_needed(current: Option<bool>, desired: bool) -> bool {
    current.is_none_or(|liked| liked != desired)
}

fn run_online_favorite_worker(
    source: &PluginSource,
    options: RuntimeOptions,
    record: &OnlineFavoriteRecord,
    desired: bool,
) -> Result<OnlineFavoriteOutcome, String> {
    let mut runtime = PluginRuntime::with_options(source, options)
        .map_err(|error| format!("无法加载在线插件：{error}"))?;
    let current = query_online_favorite_state(&mut runtime, &record.remote_id)?;
    let changed = favorite_write_needed(current, desired);
    if changed {
        let value = runtime
            .call(
                "setFavorite",
                serde_json::json!({"id": record.remote_id, "favorite": desired}),
            )
            .map_err(|error| error.to_string())?;
        if value.get("error").is_some() {
            return Err(gateway_error_text(&value));
        }
    }
    let mut online = record.clone();
    if changed && online.favorited_at == 0 {
        online.favorited_at = now_secs();
    }
    Ok(OnlineFavoriteOutcome {
        online,
        desired,
        changed,
    })
}

fn pick_favorite_match_song(
    items: &[serde_json::Value],
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    gateway: &OnlineGateway,
) -> Option<OnlineSong> {
    let target_title = lilt_domain::normalize(title);
    if target_title.is_empty() {
        return None;
    }
    let target_artists = artist_tokens(artist);
    let target_album = lilt_domain::normalize(album);
    let mut best: Option<(i32, OnlineSong)> = None;
    for item in items {
        let Some(song) = online_song_from_item(
            item,
            &gateway.plugin_id,
            &gateway.provider,
            &gateway.plugin_name,
        ) else {
            continue;
        };
        if lilt_domain::normalize(&song.title) != target_title {
            continue;
        }
        let song_artists = artist_tokens(&song.artist);
        let artist_ok = target_artists.is_empty()
            || song_artists.is_empty()
            || !target_artists.is_disjoint(&song_artists);
        if !artist_ok {
            continue;
        }
        let diff = if duration_ms > 0 && song.duration_ms > 0 {
            Some(duration_ms.abs_diff(song.duration_ms))
        } else {
            None
        };
        if diff.is_some_and(|value| value > 5_000) {
            continue;
        }
        let mut score = 10;
        if diff.is_some_and(|value| value <= 3_000) {
            score += 5;
        }
        if !target_album.is_empty()
            && target_album == lilt_domain::normalize(&song.album)
            && !is_unknown_label(&song.album)
        {
            score += 2;
        }
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, song));
        }
    }
    best.map(|(_, song)| song)
}

fn run_local_favorite_sync_worker(
    gateways: Vec<OnlineGateway>,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    desired: bool,
) -> Result<Option<OnlineFavoriteOutcome>, String> {
    let query = lyric_search_query(title, artist);
    if query.trim().is_empty() {
        return Ok(None);
    }
    let mut last_error: Option<String> = None;
    for gateway in gateways {
        let mut runtime =
            match PluginRuntime::with_options(&gateway.source, gateway.options.clone()) {
                Ok(runtime) => runtime,
                Err(error) => {
                    last_error = Some(format!("无法加载在线插件：{error}"));
                    continue;
                }
            };
        let value = match runtime.search(&gateway.provider, &query, 10, 0) {
            Ok(value) => value,
            Err(error) => {
                last_error = Some(error.to_string());
                continue;
            }
        };
        if value.get("error").is_some() {
            last_error = Some(gateway_error_text(&value));
            continue;
        }
        let Some(items) = value.get("songs").and_then(serde_json::Value::as_array) else {
            continue;
        };
        let Some(song) =
            pick_favorite_match_song(items, title, artist, album, duration_ms, &gateway)
        else {
            continue;
        };
        let current = match query_online_favorite_state(&mut runtime, &song.remote_id) {
            Ok(current) => current,
            Err(error) => {
                last_error = Some(error);
                continue;
            }
        };
        let changed = favorite_write_needed(current, desired);
        if changed {
            let set = match runtime.call(
                "setFavorite",
                serde_json::json!({"id": song.remote_id, "favorite": desired}),
            ) {
                Ok(value) => value,
                Err(error) => {
                    last_error = Some(error.to_string());
                    continue;
                }
            };
            if set.get("error").is_some() {
                last_error = Some(gateway_error_text(&set));
                continue;
            }
        }
        return Ok(Some(OnlineFavoriteOutcome {
            online: OnlineFavoriteRecord::from_song(&song, now_secs()),
            desired,
            changed,
        }));
    }
    if let Some(error) = last_error {
        Err(error)
    } else {
        Ok(None)
    }
}

fn send_qr_event(
    tx: &Sender<OnlineTaskResult>,
    wake: &Option<Waker>,
    generation: u64,
    event: QrEvent,
) {
    let _ = tx.send(OnlineTaskResult::Qr { generation, event });
    if let Some(wake) = wake {
        wake();
    }
}

fn extract_qr_text(value: &serde_json::Value) -> String {
    if let Some(text) = value.as_str() {
        return text.trim().to_string();
    }
    for key in ["key", "url", "unikey"] {
        if let Some(text) = value.get(key).and_then(serde_json::Value::as_str) {
            return text.trim().to_string();
        }
    }
    if let Some(text) = value
        .get("data")
        .and_then(|data| {
            data.get("unikey")
                .or_else(|| data.get("key"))
                .or_else(|| data.get("url"))
        })
        .and_then(serde_json::Value::as_str)
    {
        return text.trim().to_string();
    }
    String::new()
}

fn qr_check_code(value: &serde_json::Value) -> Option<i64> {
    if let Some(code) = value.as_i64() {
        return Some(code);
    }
    if let Some(code) = value.as_u64() {
        return Some(code as i64);
    }
    let field = value.get("code").or_else(|| value.get("state"));
    field.and_then(serde_json::Value::as_i64).or_else(|| {
        field
            .and_then(serde_json::Value::as_str)
            .and_then(|text| text.trim().parse::<i64>().ok())
    })
}

#[cfg(test)]
const QR_POLL_INTERVAL: Duration = Duration::from_millis(10);
#[cfg(not(test))]
const QR_POLL_INTERVAL: Duration = Duration::from_secs(2);
#[cfg(test)]
const QR_POLL_TTL: Duration = Duration::from_millis(400);
#[cfg(not(test))]
const QR_POLL_TTL: Duration = Duration::from_secs(300);

/// Only network-ish gateway errors are worth retrying. A structured error
/// with a business code such as 400/70 means the request itself is wrong.
fn qr_check_error_is_retryable(value: &serde_json::Value) -> bool {
    let Some(error) = value.get("error") else {
        return true;
    };
    let code = error.get("code").and_then(serde_json::Value::as_i64);
    let http = error.get("httpStatus").and_then(serde_json::Value::as_i64);
    if code.is_none() && http.is_none() {
        // Transport failures carry no code/status in the plugin envelope.
        return true;
    }
    matches!(code, Some(405 | 406 | 408 | 425 | 429 | -460))
        || matches!(code, Some(500..=599))
        || matches!(http, Some(408 | 425 | 429) | Some(500..=599))
}

/// Sleep in short slices so a refresh/cancel wakes up promptly instead of
/// waiting out the full two-second poll interval.
fn wait_for_qr_poll(live: &AtomicU64, generation: u64, duration: Duration) -> bool {
    let mut remaining = duration;
    while !remaining.is_zero() {
        let chunk = remaining.min(Duration::from_millis(100));
        thread::sleep(chunk);
        if live.load(Ordering::Relaxed) != generation {
            return false;
        }
        remaining = remaining.saturating_sub(chunk);
    }
    true
}

fn run_qr_login_worker(
    generation: u64,
    gateway: OnlineGateway,
    live: Arc<AtomicU64>,
    tx: Sender<OnlineTaskResult>,
    wake: Option<Waker>,
) {
    let mut runtime = match PluginRuntime::with_options(&gateway.source, gateway.options) {
        Ok(runtime) => runtime,
        Err(error) => {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error(format!("无法加载在线插件：{error}")),
            );
            return;
        }
    };
    let key = match runtime.call("qrKey", serde_json::json!({})) {
        Ok(value) if value.get("error").is_some() => {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error(gateway_error_text(&value)),
            );
            return;
        }
        Ok(value) => extract_qr_text(&value),
        Err(error) => {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error(network_error_text(&error.to_string())),
            );
            return;
        }
    };
    if key.is_empty() {
        send_qr_event(
            &tx,
            &wake,
            generation,
            QrEvent::Error("在线插件没有返回二维码 key".into()),
        );
        return;
    }
    if live.load(Ordering::Relaxed) != generation {
        return;
    }
    let url = match runtime.call("qrUrl", serde_json::json!({"key": key})) {
        Ok(value) if value.get("error").is_some() => {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error(gateway_error_text(&value)),
            );
            return;
        }
        Ok(value) => extract_qr_text(&value),
        Err(error) => {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error(network_error_text(&error.to_string())),
            );
            return;
        }
    };
    if url.is_empty() {
        send_qr_event(
            &tx,
            &wake,
            generation,
            QrEvent::Error("在线插件没有返回登录链接".into()),
        );
        return;
    }
    if live.load(Ordering::Relaxed) != generation {
        return;
    }
    let Some(png) = qr_png_bytes(&url) else {
        send_qr_event(
            &tx,
            &wake,
            generation,
            QrEvent::Error("登录链接过长，无法生成二维码".into()),
        );
        return;
    };
    let dir = data_dir().join("qr");
    if fs::create_dir_all(&dir).is_err() {
        send_qr_event(
            &tx,
            &wake,
            generation,
            QrEvent::Error("无法创建二维码目录".into()),
        );
        return;
    }
    let path = dir.join(format!("login_qr_{generation}.png"));
    if live.load(Ordering::Relaxed) != generation {
        return;
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let old_generation = name
                .strip_prefix("login_qr_")
                .and_then(|rest| rest.strip_suffix(".png"))
                .and_then(|number| number.parse::<u64>().ok());
            // Only reap generations older than this worker; a stale worker
            // must never remove the file a newer refresh has just written.
            if old_generation.is_some_and(|old| old < generation) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    if let Err(error) = fs::write(&path, &png) {
        send_qr_event(
            &tx,
            &wake,
            generation,
            QrEvent::Error(format!("无法写入二维码：{error}")),
        );
        return;
    }
    if live.load(Ordering::Relaxed) != generation {
        let _ = fs::remove_file(&path);
        return;
    }
    send_qr_event(&tx, &wake, generation, QrEvent::Ticket(Ok(path)));
    let deadline = Instant::now() + QR_POLL_TTL;
    let mut last_sent: Option<i64> = None;
    let mut transient_failures = 0usize;
    loop {
        if Instant::now() >= deadline {
            send_qr_event(&tx, &wake, generation, QrEvent::PollTimeout);
            return;
        }
        if !wait_for_qr_poll(&live, generation, QR_POLL_INTERVAL) {
            return;
        }
        if Instant::now() >= deadline {
            send_qr_event(&tx, &wake, generation, QrEvent::PollTimeout);
            return;
        }
        let value = match runtime.call("qrCheck", serde_json::json!({"key": key})) {
            Ok(value) => value,
            Err(error) => {
                if live.load(Ordering::Relaxed) != generation {
                    return;
                }
                if !matches!(error, PluginError::Network(_) | PluginError::Timeout(_)) {
                    send_qr_event(
                        &tx,
                        &wake,
                        generation,
                        QrEvent::Error(network_error_text(&error.to_string())),
                    );
                    return;
                }
                // A phone that just locked its screen (or moved to the
                // background) can lose network for a few seconds. The QR code
                // is still valid on the server, so a failed poll must not end
                // the login session; keep polling until the key expires.
                transient_failures += 1;
                if transient_failures == 2 {
                    last_sent = None;
                    send_qr_event(&tx, &wake, generation, QrEvent::Retrying);
                }
                continue;
            }
        };
        if live.load(Ordering::Relaxed) != generation {
            return;
        }
        if value.get("error").is_some() {
            if !qr_check_error_is_retryable(&value) {
                send_qr_event(
                    &tx,
                    &wake,
                    generation,
                    QrEvent::Error(gateway_error_text(&value)),
                );
                return;
            }
            transient_failures += 1;
            if transient_failures == 2 {
                last_sent = None;
                send_qr_event(&tx, &wake, generation, QrEvent::Retrying);
            }
            continue;
        }
        let had_transient = transient_failures > 0;
        transient_failures = 0;
        let Some(code) = qr_check_code(&value) else {
            send_qr_event(
                &tx,
                &wake,
                generation,
                QrEvent::Error("在线插件返回了无效的二维码状态".into()),
            );
            return;
        };
        match code {
            801 | 802 => {
                if had_transient {
                    last_sent = None;
                    send_qr_event(&tx, &wake, generation, QrEvent::Recovered);
                }
                if last_sent != Some(code) {
                    last_sent = Some(code);
                    send_qr_event(&tx, &wake, generation, QrEvent::Check(code));
                }
            }
            803 => {
                send_qr_event(&tx, &wake, generation, QrEvent::Check(803));
                return;
            }
            800 | 8821 => {
                send_qr_event(&tx, &wake, generation, QrEvent::Check(code));
                return;
            }
            other => {
                send_qr_event(&tx, &wake, generation, QrEvent::Check(other));
                return;
            }
        }
    }
}

fn qr_gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut result = 0u8;
    for _ in 0..8 {
        if b & 1 != 0 {
            result ^= a;
        }
        let high = a & 0x80;
        a <<= 1;
        if high != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    result
}

fn qr_gf_pow2(exp: u8) -> u8 {
    let mut result = 1u8;
    let mut base = 2u8;
    let mut exp = exp;
    while exp > 0 {
        if exp & 1 != 0 {
            result = qr_gf_mul(result, base);
        }
        base = qr_gf_mul(base, base);
        exp >>= 1;
    }
    result
}

fn qr_set(
    modules: &mut [Vec<bool>],
    reserved: &mut [Vec<bool>],
    x: isize,
    y: isize,
    dark: bool,
    size: usize,
) {
    if x < 0 || y < 0 || x >= size as isize || y >= size as isize {
        return;
    }
    let x = x as usize;
    let y = y as usize;
    modules[y][x] = dark;
    reserved[y][x] = true;
}

fn qr_reed_solomon(data: &[u8], ecc_len: usize) -> Vec<u8> {
    let mut generator = vec![1u8];
    for i in 0..ecc_len {
        let root = qr_gf_pow2(i as u8);
        let mut next = vec![0u8; generator.len() + 1];
        for (j, &coefficient) in generator.iter().enumerate() {
            next[j] ^= qr_gf_mul(coefficient, root);
            next[j + 1] ^= coefficient;
        }
        generator = next;
    }
    let mut ecc = vec![0u8; ecc_len];
    for &byte in data {
        let factor = byte ^ ecc[0];
        for i in 0..ecc_len - 1 {
            ecc[i] = ecc[i + 1] ^ qr_gf_mul(generator[ecc_len - 1 - i], factor);
        }
        ecc[ecc_len - 1] = qr_gf_mul(generator[0], factor);
    }
    ecc
}

fn qr_generate_matrix(text: &str) -> Option<Vec<Vec<bool>>> {
    // Level-L Reed-Solomon block layout for versions 1..=10:
    // (ecc codewords per block, group1 blocks, group1 data codewords,
    //  group2 blocks, group2 data codewords).
    const QR_L: [(usize, usize, usize, usize, usize); 10] = [
        (7, 1, 19, 0, 0),
        (10, 1, 34, 0, 0),
        (15, 1, 55, 0, 0),
        (20, 1, 80, 0, 0),
        (26, 1, 108, 0, 0),
        (18, 2, 68, 0, 0),
        (20, 2, 78, 0, 0),
        (24, 2, 97, 0, 0),
        (30, 2, 116, 0, 0),
        (18, 2, 68, 2, 69),
    ];
    let bytes = text.as_bytes();
    let version = (1usize..=10).find(|&ver| {
        let (_, g1_blocks, g1_data, g2_blocks, g2_data) = QR_L[ver - 1];
        let data_capacity = g1_blocks * g1_data + g2_blocks * g2_data;
        let count_bits = if ver <= 9 { 8 } else { 16 };
        let count_limit = if ver <= 9 { 255 } else { 65535 };
        bytes.len() <= count_limit && 4 + count_bits + bytes.len() * 8 <= data_capacity * 8
    })?;
    let (ecc_len, g1_blocks, g1_data, g2_blocks, g2_data) = QR_L[version - 1];
    let data_capacity = g1_blocks * g1_data + g2_blocks * g2_data;
    let size = 17 + version * 4;

    let mut bits: Vec<bool> = Vec::new();
    for bit in [0b0, 0b1, 0b0, 0b0] {
        bits.push(bit != 0);
    }
    if version <= 9 {
        for shift in (0..8).rev() {
            bits.push(((bytes.len() >> shift) & 1) != 0);
        }
    } else {
        for shift in (0..16).rev() {
            bits.push(((bytes.len() >> shift) & 1) != 0);
        }
    }
    for &byte in bytes {
        for shift in (0..8).rev() {
            bits.push(((byte >> shift) & 1) != 0);
        }
    }
    let capacity_bits = data_capacity * 8;
    let terminator = (capacity_bits - bits.len()).min(4);
    bits.extend(std::iter::repeat_n(false, terminator));
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut data: Vec<u8> = bits
        .chunks(8)
        .map(|chunk| {
            let mut value = 0u8;
            for &bit in chunk {
                value = (value << 1) | u8::from(bit);
            }
            value
        })
        .collect();
    let mut pad = true;
    while data.len() < data_capacity {
        data.push(if pad { 0xEC } else { 0x11 });
        pad = !pad;
    }

    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut cursor = 0usize;
    for _ in 0..g1_blocks {
        blocks.push(data[cursor..cursor + g1_data].to_vec());
        cursor += g1_data;
    }
    for _ in 0..g2_blocks {
        blocks.push(data[cursor..cursor + g2_data].to_vec());
        cursor += g2_data;
    }
    let ecc_blocks: Vec<Vec<u8>> = blocks
        .iter()
        .map(|block| qr_reed_solomon(block, ecc_len))
        .collect();
    let mut codewords: Vec<u8> = Vec::new();
    let max_data_len = blocks.iter().map(Vec::len).max().unwrap_or(0);
    for offset in 0..max_data_len {
        for block in &blocks {
            if offset < block.len() {
                codewords.push(block[offset]);
            }
        }
    }
    for offset in 0..ecc_len {
        for block in &ecc_blocks {
            codewords.push(block[offset]);
        }
    }

    let mut modules = vec![vec![false; size]; size];
    let mut reserved = vec![vec![false; size]; size];
    for (ox, oy) in [
        (0isize, 0isize),
        (size as isize - 7, 0),
        (0, size as isize - 7),
    ] {
        for dy in -1..=7isize {
            for dx in -1..=7isize {
                let inside = (0..7).contains(&dx) && (0..7).contains(&dy);
                let dark = inside
                    && (dx == 0
                        || dx == 6
                        || dy == 0
                        || dy == 6
                        || ((2..=4).contains(&dx) && (2..=4).contains(&dy)));
                qr_set(&mut modules, &mut reserved, ox + dx, oy + dy, dark, size);
            }
        }
    }
    for i in 8..size - 8 {
        let dark = i % 2 == 0;
        qr_set(&mut modules, &mut reserved, i as isize, 6, dark, size);
        qr_set(&mut modules, &mut reserved, 6, i as isize, dark, size);
    }
    let align_positions: &[isize] = match version {
        1 => &[],
        2 => &[6, 18],
        3 => &[6, 22],
        4 => &[6, 26],
        5 => &[6, 30],
        6 => &[6, 34],
        7 => &[6, 22, 38],
        8 => &[6, 24, 42],
        9 => &[6, 26, 46],
        _ => &[6, 28, 50],
    };
    let last = align_positions.len().saturating_sub(1);
    if align_positions.len() > 1 {
        for i in 0..align_positions.len() {
            for j in 0..align_positions.len() {
                if (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0) {
                    continue;
                }
                let cx = align_positions[i];
                let cy = align_positions[j];
                for dy in -2..=2isize {
                    for dx in -2..=2isize {
                        let dark = dx.abs().max(dy.abs()) != 1;
                        qr_set(&mut modules, &mut reserved, cx + dx, cy + dy, dark, size);
                    }
                }
            }
        }
    }
    if version >= 7 {
        let mut remainder = version as u32;
        for _ in 0..12 {
            remainder = (remainder << 1) ^ ((remainder >> 11) * 0x1F25);
        }
        let version_bits = ((version as u32) << 12) | (remainder & 0xFFF);
        for i in 0..18u32 {
            let dark = ((version_bits >> i) & 1) != 0;
            let a = size as isize - 11 + (i % 3) as isize;
            let b = (i / 3) as isize;
            qr_set(&mut modules, &mut reserved, a, b, dark, size);
            qr_set(&mut modules, &mut reserved, b, a, dark, size);
        }
    }
    let format_data: u16 = 0b01 << 3;
    let mut remainder = format_data;
    for _ in 0..10 {
        remainder = (remainder << 1) ^ ((remainder >> 9) * 0x537);
    }
    let format_bits = ((format_data << 10) | (remainder & 0x3FF)) ^ 0x5412;
    let format_bit = |index: usize| ((format_bits >> index) & 1) != 0;
    for i in 0..=5 {
        qr_set(
            &mut modules,
            &mut reserved,
            8,
            i as isize,
            format_bit(i),
            size,
        );
    }
    qr_set(&mut modules, &mut reserved, 8, 7, format_bit(6), size);
    qr_set(&mut modules, &mut reserved, 8, 8, format_bit(7), size);
    qr_set(&mut modules, &mut reserved, 7, 8, format_bit(8), size);
    for i in 9..15 {
        qr_set(
            &mut modules,
            &mut reserved,
            14 - i as isize,
            8,
            format_bit(i),
            size,
        );
    }
    for i in 0..8 {
        qr_set(
            &mut modules,
            &mut reserved,
            size as isize - 1 - i as isize,
            8,
            format_bit(i),
            size,
        );
    }
    for i in 8..15 {
        qr_set(
            &mut modules,
            &mut reserved,
            8,
            size as isize - 15 + i as isize,
            format_bit(i),
            size,
        );
    }
    qr_set(
        &mut modules,
        &mut reserved,
        8,
        size as isize - 8,
        true,
        size,
    );

    let total_bits = codewords.len() * 8;
    let mut bit_index = 0usize;
    let mut right = size as isize - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        let upward = ((right + 1) & 2) == 0;
        for vert in 0..size {
            let y = if upward { size - 1 - vert } else { vert };
            for offset in 0..2 {
                let x = (right - offset) as usize;
                if reserved[y][x] {
                    continue;
                }
                let mut dark = if bit_index < total_bits {
                    ((codewords[bit_index / 8] >> (7 - bit_index % 8)) & 1) != 0
                } else {
                    false
                };
                if (x + y).is_multiple_of(2) {
                    dark = !dark;
                }
                modules[y][x] = dark;
                bit_index += 1;
            }
        }
        right -= 2;
    }
    Some(modules)
}

fn qr_png_bytes(text: &str) -> Option<Vec<u8>> {
    let modules = qr_generate_matrix(text)?;
    let size = modules.len();
    let scale = 8usize;
    let quiet = 4usize;
    let dimension = (size + quiet * 2) * scale;
    let mut pixels = vec![255u8; dimension * dimension * 3];
    for (y, row) in modules.iter().enumerate() {
        for (x, &dark) in row.iter().enumerate() {
            if !dark {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let px = (quiet + x) * scale + dx;
                    let py = (quiet + y) * scale + dy;
                    let index = (py * dimension + px) * 3;
                    pixels[index] = 0;
                    pixels[index + 1] = 0;
                    pixels[index + 2] = 0;
                }
            }
        }
    }
    encode_png_rgb(dimension, dimension, &pixels)
}

/// Fetch and cache the cover of the current online song. Returns the cached
/// path when the download finished; checks cancellation before the request
/// and before writing the file.
fn online_fetch_cover(
    runtime: &mut PluginRuntime,
    song: &OnlineSong,
    cancel: &CancelToken,
) -> Option<String> {
    song.cover_url.as_deref().and_then(|url| {
        if cancel.is_cancelled() {
            return None;
        }
        let bytes = runtime
            .download_media(url, BTreeMap::new(), 4 * 1024 * 1024)
            .ok()?;
        // A cancelled track switch must not write a stale cover file.
        if bytes.is_empty() || cancel.is_cancelled() {
            return None;
        }
        let cover_dir = covers_root();
        fs::create_dir_all(&cover_dir).ok()?;
        let safe_id: String = song
            .remote_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let path = cover_dir.join(format!("online_{safe_id}.jpg"));
        fs::write(&path, bytes).ok()?;
        if let Some(key) = cover_hash(&path) {
            let _ = generate_cover_thumb(&path, &key, THUMB_DETAIL_SIDE);
        }
        Some(path.display().to_string())
    })
}

/// Fetch the lyrics of the current online song. A cancelled scope returns an
/// error without starting the request.
fn online_fetch_lyrics(
    runtime: &mut PluginRuntime,
    song: &OnlineSong,
    lyric_name: &str,
    cancel: &CancelToken,
) -> Result<OnlineLyric, String> {
    if cancel.is_cancelled() {
        return Err("已取消".into());
    }
    let value = retry_gateway_call_for(|| runtime.lyrics(&song.provider, &song.remote_id), cancel)
        .map_err(local_media_lyrics_failure_message)?;
    let (lines, instrumental) = interpret_online_lyrics(&value)?;
    Ok(OnlineLyric {
        lines,
        source: format!("在线来源 · {lyric_name}"),
        note: if instrumental {
            format!("{lyric_name} 标记这首歌为纯音乐，没有歌词。")
        } else {
            format!("歌词由已启用的插件 {lyric_name} 提供。")
        },
        instrumental,
    })
}

fn online_fetch_media_worker(
    runtime: &mut PluginRuntime,
    song: &OnlineSong,
    lyric_name: &str,
    cancel: &CancelToken,
) -> Option<OnlineMediaOutcome> {
    if cancel.is_cancelled() {
        return None;
    }
    let cover_path = online_fetch_cover(runtime, song, cancel);
    if cancel.is_cancelled() {
        return None;
    }
    let lyric = online_fetch_lyrics(runtime, song, lyric_name, cancel);
    if cancel.is_cancelled() {
        return None;
    }
    Some(OnlineMediaOutcome {
        track_id: song.id.clone(),
        cover_path,
        lyric,
    })
}

#[allow(clippy::too_many_arguments)]
fn run_online_play_worker(
    generation: u64,
    song: OnlineSong,
    source: PluginSource,
    options: RuntimeOptions,
    quality_key: String,
    source_name: String,
    lyric_name: String,
    playing: bool,
    resume_ms: u64,
    cache: StreamCache,
    cancel: CancelToken,
    tx: Sender<OnlineTaskResult>,
    wake: Option<Waker>,
) {
    let mut runtime = match catch_worker_panic(|| PluginRuntime::with_options(&source, options)) {
        Ok(Ok(runtime)) => runtime,
        Ok(Err(error)) => {
            let _ = tx.send(OnlineTaskResult::PlayAudio {
                generation,
                outcome: Err(OnlinePlayFailure {
                    source_name,
                    message: format!("无法加载在线插件：{error}"),
                }),
            });
            if let Some(wake) = wake {
                wake();
            }
            return;
        }
        Err(()) => {
            let _ = tx.send(OnlineTaskResult::PlayAudio {
                generation,
                outcome: Err(OnlinePlayFailure {
                    source_name,
                    message: "在线播放后台任务异常终止".into(),
                }),
            });
            if let Some(wake) = wake {
                wake();
            }
            return;
        }
    };
    let audio_outcome = catch_worker_panic(|| {
        online_play_audio_worker(
            &mut runtime,
            &cache,
            &cancel,
            &song,
            &quality_key,
            &source_name,
            playing,
            resume_ms,
        )
    });
    match audio_outcome {
        Ok(Ok(audio)) => {
            let _ = tx.send(OnlineTaskResult::PlayAudio {
                generation,
                outcome: Ok(audio),
            });
            if let Some(wake) = &wake {
                wake();
            }
            // Cover/lyrics are auxiliary: a cancelled or switched-away track
            // must not start further media requests or write stale covers.
            if cancel.is_cancelled() {
                return;
            }
            match catch_worker_panic(|| {
                online_fetch_media_worker(&mut runtime, &song, &lyric_name, &cancel)
            }) {
                Ok(Some(outcome)) if !cancel.is_cancelled() => {
                    let _ = tx.send(OnlineTaskResult::PlayMedia {
                        generation,
                        outcome,
                    });
                    if let Some(wake) = wake {
                        wake();
                    }
                }
                Err(()) if !cancel.is_cancelled() => {
                    let outcome = OnlineMediaOutcome {
                        track_id: song.id.clone(),
                        cover_path: None,
                        lyric: Err("在线封面/歌词后台任务异常终止".into()),
                    };
                    let _ = tx.send(OnlineTaskResult::PlayMedia {
                        generation,
                        outcome,
                    });
                    if let Some(wake) = wake {
                        wake();
                    }
                }
                _ => {}
            }
        }
        Ok(Err(message)) => {
            if !cancel.is_cancelled() {
                let _ = tx.send(OnlineTaskResult::PlayAudio {
                    generation,
                    outcome: Err(OnlinePlayFailure {
                        source_name,
                        message,
                    }),
                });
            }
            if let Some(wake) = wake {
                wake();
            }
        }
        Err(()) => {
            if !cancel.is_cancelled() {
                let _ = tx.send(OnlineTaskResult::PlayAudio {
                    generation,
                    outcome: Err(OnlinePlayFailure {
                        source_name,
                        message: "在线播放后台任务异常终止".into(),
                    }),
                });
            }
            if let Some(wake) = wake {
                wake();
            }
        }
    }
}

fn console_help_text() -> &'static str {
    "可用指令（在输入框中以 / 开头）：\n\
     /help   显示本帮助\n\
     /clear  清空当前输出或日志\n\
     /logs   切换到“插件日志”并收集最新日志\n\n\
     直接输入 Lua 代码：在第一个已启用插件的 Lua 环境中执行，支持 print 与返回值；受调用预算与 40 秒时限限制。"
}

fn format_plugin_logs(plugin_id: &str, logs: Vec<lilt_lua::LogEntry>) -> String {
    logs.into_iter()
        .map(|entry| {
            let level = entry.level.trim();
            let level = if level.is_empty() { "info" } else { level };
            let message = entry.message.trim_end();
            if entry.data.is_null() {
                format!("[{level}] {plugin_id}: {message}")
            } else {
                format!("[{level}] {plugin_id}: {message} {}", entry.data)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn append_console_logs(target: &mut String, addition: &str) {
    if addition.is_empty() {
        return;
    }
    if !target.is_empty() {
        target.push('\n');
    }
    target.push_str(addition);
    const MAX_CHARS: usize = 12_000;
    let count = target.chars().count();
    if count > MAX_CHARS {
        let skip = count - MAX_CHARS;
        let byte_index = target
            .char_indices()
            .nth(skip)
            .map(|(index, _)| index)
            .unwrap_or(target.len());
        *target = target[byte_index..].to_string();
        if let Some(newline) = target.find('\n')
            && target.len() > newline + 1
        {
            *target = target[newline + 1..].to_string();
        }
    }
}

fn describe_permissions(permissions: &lilt_lua::Permissions) -> String {
    let mut parts = Vec::new();
    if !permissions.network.is_empty() {
        parts.push(format!("网络 {} 项", permissions.network.len()));
    }
    if !permissions.media.is_empty() {
        parts.push(format!("媒体 {} 项", permissions.media.len()));
    }
    if permissions.storage {
        parts.push("存储".into());
    }
    if permissions.filesystem {
        parts.push("文件沙箱（未启用）".into());
    }
    if !permissions.data.is_empty() {
        parts.push(format!("数据权限 {} 项", permissions.data.len()));
    }
    if parts.is_empty() {
        "未声明额外权限".into()
    } else {
        parts.join(" · ")
    }
}

/// Album identity: tracks from one album often carry different per-track
/// artists (compilations, collaborations). Prefer the album-artist tag, then
/// the embedded cover (content-hash filename), and only fall back to the
/// track artist when neither exists so two unrelated same-title albums stay
/// separate.
/// Only served thumbnails or tiny originals reach the UI: a multi-megapixel
/// embedded cover is never decoded just to paint a grid cell.
fn effective_cover(item: &IndexedTrack) -> Option<&Path> {
    item.cover.as_deref().or(item.online_cover.as_deref())
}

fn display_cover(item: &IndexedTrack, side: u32) -> Option<PathBuf> {
    let cover = effective_cover(item)?;
    served_thumb_path(cover, side)
}

/// The generated thumbnail for `cover` when it exists; serving it refreshes
/// its LRU timestamp so recently visible artwork is evicted last.
fn served_thumb_path(cover: &Path, side: u32) -> Option<PathBuf> {
    thumb_cache::serve(&thumb_path_for(cover, side)?)
}

/// Convert a cover path for the UI. Generated thumbnails are served from the
/// in-memory thumbnail cache through the `lilt-thumb:` scheme; originals and
/// online covers stay file URLs.
fn cover_media_source(path: &Path) -> MediaSource {
    match thumb_cache::served_url_for_path(&thumb_root(), path) {
        Some(url) => MediaSource::new(url),
        None => MediaSource::file(path),
    }
}

/// The original artwork file, used by large cover slots (homepage cards,
/// album detail and the main now-playing cover). Small slots keep using the
/// generated thumbnails so they do not decode a multi-megapixel source.
fn original_cover_path(item: &IndexedTrack) -> Option<PathBuf> {
    effective_cover(item)
        .filter(|path| path.is_file())
        .map(Path::to_path_buf)
}

fn full_or_thumb_cover(item: &IndexedTrack, side: u32) -> Option<PathBuf> {
    original_cover_path(item).or_else(|| display_cover(item, side))
}

/// The thumbnail for a cover that is only known by its file path (online
/// tracks); fall back to the original until the thumbnail is generated.
fn small_cover_for_original(path: &Path) -> PathBuf {
    served_thumb_path(path, THUMB_DETAIL_SIDE).unwrap_or_else(|| path.to_path_buf())
}

struct AlbumCluster {
    album_artists: HashSet<String>,
    cover_keys: HashSet<String>,
    artist_tokens: HashSet<String>,
    compact_artists: HashSet<String>,
    indices: Vec<usize>,
}

fn cluster_matches(
    cluster: &AlbumCluster,
    album_artist: &str,
    cover_key: Option<&str>,
    tokens: &HashSet<String>,
    compact: &str,
) -> bool {
    if !album_artist.is_empty() && cluster.album_artists.contains(album_artist) {
        return true;
    }
    if let Some(cover) = cover_key
        && cluster.cover_keys.contains(cover)
    {
        return true;
    }
    if !tokens.is_disjoint(&cluster.artist_tokens) {
        return true;
    }
    !compact.is_empty()
        && cluster
            .compact_artists
            .iter()
            .any(|existing| artists_similar_compact(existing, compact))
}

fn artist_compact(text: &str) -> String {
    lilt_domain::normalize(text)
        .chars()
        .filter(|ch| {
            !ch.is_whitespace()
                && !matches!(
                    ch,
                    ',' | '，'
                        | '、'
                        | '/'
                        | '&'
                        | ';'
                        | '；'
                        | '('
                        | ')'
                        | '（'
                        | '）'
                        | '·'
                        | '×'
                        | '.'
                        | '\''
                        | '’'
                        | '-'
                        | '_'
                )
        })
        .collect()
}

fn artists_similar_compact(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (shorter, longer) = if left.chars().count() <= right.chars().count() {
        (left, right)
    } else {
        (right, left)
    };
    shorter.chars().count() >= 4 && longer.contains(shorter)
}

/// Similarity clustering for single releases and the generic unknown-album
/// bucket: merge when album-artist, cover hash, artist name tokens or compact
/// artist names overlap; multi-matches merge all touched clusters.
fn cluster_same_title(library: &[IndexedTrack], indices: &[usize]) -> Vec<Vec<usize>> {
    let mut clusters: Vec<AlbumCluster> = Vec::new();
    for &index in indices {
        let item = &library[index];
        let album_artist = lilt_domain::normalize(&item.album_artist);
        let cover_key = effective_cover(item)
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .map(|name| name.to_ascii_lowercase());
        let tokens = artist_tokens(item.track.display_artist());
        let compact = artist_compact(item.track.display_artist());
        let matches: Vec<usize> = clusters
            .iter()
            .enumerate()
            .filter(|(_, cluster)| {
                cluster_matches(
                    cluster,
                    &album_artist,
                    cover_key.as_deref(),
                    &tokens,
                    &compact,
                )
            })
            .map(|(position, _)| position)
            .collect();
        if matches.is_empty() {
            let mut cluster = AlbumCluster {
                album_artists: HashSet::new(),
                cover_keys: HashSet::new(),
                artist_tokens: HashSet::new(),
                compact_artists: HashSet::new(),
                indices: Vec::new(),
            };
            cluster
                .album_artists
                .extend((!album_artist.is_empty()).then(|| album_artist.clone()));
            cluster.cover_keys.extend(cover_key);
            cluster.artist_tokens.extend(tokens);
            cluster
                .compact_artists
                .extend((!compact.is_empty()).then_some(compact));
            cluster.indices.push(index);
            clusters.push(cluster);
            continue;
        }
        let target = matches[0];
        for &other in matches.iter().skip(1).rev() {
            let merged = clusters.remove(other);
            let cluster = &mut clusters[target];
            cluster.album_artists.extend(merged.album_artists);
            cluster.cover_keys.extend(merged.cover_keys);
            cluster.artist_tokens.extend(merged.artist_tokens);
            cluster.compact_artists.extend(merged.compact_artists);
            cluster.indices.extend(merged.indices);
        }
        let cluster = &mut clusters[target];
        cluster
            .album_artists
            .extend((!album_artist.is_empty()).then(|| album_artist.clone()));
        cluster.cover_keys.extend(cover_key);
        cluster.artist_tokens.extend(tokens);
        cluster
            .compact_artists
            .extend((!compact.is_empty()).then_some(compact));
        cluster.indices.push(index);
    }
    clusters
        .into_iter()
        .map(|cluster| cluster.indices)
        .collect()
}

fn artist_group_key(text: &str) -> String {
    let normalized = lilt_domain::normalize(text);
    let mut tokens: Vec<String> = normalized
        .split(|ch: char| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    ',' | '，'
                        | '、'
                        | '/'
                        | '／'
                        | '&'
                        | '＆'
                        | ';'
                        | '；'
                        | '|'
                        | '｜'
                        | '('
                        | ')'
                        | '（'
                        | '）'
                        | '·'
                        | '・'
                        | '×'
                        | '-'
                        | '_'
                )
        })
        .map(|raw| {
            raw.trim_matches(|ch: char| {
                matches!(ch, '.' | '\'' | '`' | '"' | '“' | '”' | '‘' | '’')
            })
            .to_string()
        })
        .filter(|token| !token.is_empty())
        .filter(|token| {
            !matches!(
                token.as_str(),
                "feat" | "featuring" | "ft" | "and" | "the" | "with"
            )
        })
        .collect();
    if tokens.is_empty() {
        return normalized;
    }
    tokens.sort_unstable();
    tokens.dedup();
    tokens.join("|")
}

fn artist_has_separator(name: &str) -> bool {
    name.chars().any(|ch| {
        matches!(
            ch,
            ',' | '，' | '、' | '/' | '／' | '&' | '＆' | ';' | '；' | '|' | '｜'
        )
    })
}

fn artist_display_name(library: &[IndexedTrack], indices: &[usize]) -> String {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for &index in indices {
        let raw = library[index].track.display_artist().trim().to_string();
        if !raw.is_empty() {
            *counts.entry(raw).or_default() += 1;
        }
    }
    let mut variants: Vec<(String, usize)> = counts.into_iter().collect();
    variants.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| artist_has_separator(&b.0).cmp(&artist_has_separator(&a.0)))
            .then_with(|| a.0.cmp(&b.0))
    });
    variants
        .into_iter()
        .next()
        .map(|(name, _)| name)
        .unwrap_or_else(|| "未知艺术家".to_string())
}

fn artist_tokens(text: &str) -> HashSet<String> {
    let normalized = lilt_domain::normalize(text);
    let mut out = HashSet::new();
    for raw in normalized.split(|ch: char| {
        ch.is_whitespace()
            || matches!(
                ch,
                ',' | '，' | '、' | '/' | '&' | ';' | '；' | '(' | ')' | '（' | '）' | '·' | '×'
            )
    }) {
        let token = raw.trim_matches(|ch: char| matches!(ch, '.' | '-' | '_' | '\''));
        if token.chars().count() < 2 {
            continue;
        }
        if matches!(
            token,
            "artist"
                | "artists"
                | "various"
                | "various artists"
                | "unknown"
                | "unknown artist"
                | "群星"
                | "未知艺术家"
                | "feat"
                | "ft"
                | "and"
                | "the"
        ) {
            continue;
        }
        out.insert(token.to_string());
    }
    out
}

fn album_group_artist(indices: &[usize], library: &[IndexedTrack]) -> String {
    if let Some(album_artist) = indices.iter().find_map(|&i| {
        let value = library[i].album_artist.trim();
        (!value.is_empty()).then(|| value.to_string())
    }) {
        return album_artist;
    }
    let mut artists: Vec<&str> = indices
        .iter()
        .map(|&i| library[i].track.display_artist())
        .collect();
    artists.sort_unstable();
    artists.dedup();
    if artists.len() == 1 {
        artists[0].to_string()
    } else {
        "群星".into()
    }
}

fn album_key(title: &str, artist: &str) -> String {
    format!("{title}\u{1f}{artist}")
}

fn parse_provider_describe(
    value: &serde_json::Value,
    provider: Option<&str>,
) -> Option<ProviderDescribe> {
    let providers = value.get("providers")?.as_array()?;
    let entry = provider
        .and_then(|id| {
            providers
                .iter()
                .find(|item| item.get("id").and_then(serde_json::Value::as_str) == Some(id))
        })
        .or_else(|| providers.first())?;
    let name = entry
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let quality_labels = entry
        .get("qualities")
        .and_then(|qualities| qualities.get("labels"))
        .and_then(serde_json::Value::as_object)
        .map(|labels| {
            labels
                .iter()
                .filter_map(|(key, label)| {
                    label.as_str().map(|label| (key.clone(), label.to_string()))
                })
                .collect::<HashMap<String, String>>()
        })
        .unwrap_or_default();
    let auth = entry
        .get("auth")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|item| item.trim().to_ascii_lowercase())
                .filter(|item| !item.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if name.is_empty() && quality_labels.is_empty() && auth.is_empty() {
        None
    } else {
        Some(ProviderDescribe {
            name,
            quality_labels,
            auth,
        })
    }
}

fn describe_plugin(value: &serde_json::Value) -> String {
    let description = value
        .get("description")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let providers = value
        .get("providers")
        .and_then(|item| item.as_array())
        .map(Vec::len)
        .unwrap_or(0);
    match (description.is_empty(), providers) {
        (true, 0) => "未提供描述".into(),
        (false, 0) => description,
        (true, n) => format!("提供方 {n} 个"),
        (false, n) => format!("{description} · 提供方 {n} 个"),
    }
}

static WINDOW_WATCHER: OnceLock<()> = OnceLock::new();

#[cfg(target_os = "windows")]
mod native_window {
    use std::ffi::c_void;

    type Hwnd = *mut c_void;
    const SW_MINIMIZE: i32 = 6;
    const SW_MAXIMIZE: i32 = 3;
    const SW_RESTORE: i32 = 9;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;
        fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
        fn IsZoomed(hwnd: Hwnd) -> i32;
        fn IsWindow(hwnd: Hwnd) -> i32;
    }

    fn main_hwnd() -> Option<Hwnd> {
        let class: Vec<u16> = "BernWindow\0".encode_utf16().collect();
        let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
        (!hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0).then_some(hwnd)
    }

    pub fn minimize() {
        if let Some(hwnd) = main_hwnd() {
            unsafe {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }

    pub fn toggle_maximize() {
        if let Some(hwnd) = main_hwnd() {
            let zoomed = unsafe { IsZoomed(hwnd) } != 0;
            unsafe {
                ShowWindow(hwnd, if zoomed { SW_RESTORE } else { SW_MAXIMIZE });
            }
        }
    }

    pub fn is_maximized() -> bool {
        main_hwnd().is_some_and(|hwnd| unsafe { IsZoomed(hwnd) } != 0)
    }
}

#[cfg(not(target_os = "windows"))]
mod native_window {
    pub fn minimize() {}
    pub fn toggle_maximize() {}
    pub fn is_maximized() -> bool {
        false
    }
}

#[cfg(all(target_os = "windows", not(test)))]
mod native_shell {
    use std::ffi::c_void;

    type Hkey = *mut c_void;
    const KEY_READ: u32 = 0x20019;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const RRF_RT_REG_SZ: u32 = 0x0002;
    const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
    const SHCNF_IDLIST: u32 = 0;
    const SHCNF_FLUSH: u32 = 0x1000;
    const PROG_ID: &str = "dev.lilt.player.file";
    const THUMBNAIL_PROVIDER: &str = "{9DBD2C50-62AD-11D0-B806-00C04FD706EC}";
    const THUMBNAIL_INTERFACE: &str = "{e357fccd-a995-4576-b01f-234630154e96}";
    const EXTRACT_IMAGE_INTERFACE: &str = "{BB2E617C-0920-11d1-9A0B-00C04FC2D6C1}";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hkey: Hkey,
            sub_key: *const u16,
            options: u32,
            desired: u32,
            result: *mut Hkey,
        ) -> i32;
        fn RegCloseKey(hkey: Hkey) -> i32;
        fn RegCreateKeyExW(
            hkey: Hkey,
            sub_key: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            desired: u32,
            security: *mut c_void,
            result: *mut Hkey,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: Hkey,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            size: u32,
        ) -> i32;
        fn RegGetValueW(
            hkey: Hkey,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, item1: *const c_void, item2: *const c_void);
    }

    fn current_user() -> Hkey {
        0x8000_0001usize as Hkey
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_value(sub_key: &str, name: Option<&str>) -> Option<String> {
        let sub_key = wide(sub_key);
        let name = name.map(wide);
        let name = name.as_ref().map_or(std::ptr::null(), |name| name.as_ptr());
        let mut kind = 0u32;
        let mut size = 0u32;
        let status = unsafe {
            RegGetValueW(
                current_user(),
                sub_key.as_ptr(),
                name,
                RRF_RT_REG_SZ,
                &mut kind,
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if status != 0 || size < 2 {
            return None;
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                current_user(),
                sub_key.as_ptr(),
                name,
                RRF_RT_REG_SZ,
                &mut kind,
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    fn write_value(sub_key: &str, name: Option<&str>, value: &str) -> bool {
        let sub_key = wide(sub_key);
        let mut key: Hkey = std::ptr::null_mut();
        let status = unsafe {
            RegCreateKeyExW(
                current_user(),
                sub_key.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                KEY_SET_VALUE,
                std::ptr::null_mut(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        if status != 0 {
            return false;
        }
        let name = name.map(wide);
        let name = name.as_ref().map_or(std::ptr::null(), |name| name.as_ptr());
        let data = wide(value);
        let status = unsafe {
            RegSetValueExW(
                key,
                name,
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        unsafe {
            RegCloseKey(key);
        }
        status == 0
    }

    /// Make Explorer's album-art thumbnail handler available to files whose
    /// default app is the per-user ProgID registered by our installer. Only
    /// this application's ProgID is touched; the user's default app choice
    /// stays untouched.
    pub fn register_audio_thumbnail_handler() {
        let base = format!("Software\\Classes\\{PROG_ID}");
        let base_wide = wide(&base);
        let mut key: Hkey = std::ptr::null_mut();
        let status =
            unsafe { RegOpenKeyExW(current_user(), base_wide.as_ptr(), 0, KEY_READ, &mut key) };
        if status != 0 {
            return;
        }
        unsafe {
            RegCloseKey(key);
        }
        let mut changed = false;
        for interface in [THUMBNAIL_INTERFACE, EXTRACT_IMAGE_INTERFACE] {
            let key = format!("{base}\\ShellEx\\{interface}");
            if read_value(&key, None).as_deref() != Some(THUMBNAIL_PROVIDER)
                && write_value(&key, None, THUMBNAIL_PROVIDER)
            {
                changed = true;
            }
        }
        if read_value(&base, Some("PerceivedType")).as_deref() != Some("audio")
            && write_value(&base, Some("PerceivedType"), "audio")
        {
            changed = true;
        }
        if changed {
            unsafe {
                SHChangeNotify(
                    SHCNE_ASSOCCHANGED,
                    SHCNF_IDLIST | SHCNF_FLUSH,
                    std::ptr::null(),
                    std::ptr::null(),
                );
            }
        }
    }
}

fn main_window_signature() -> (bool, bool, bool, bool) {
    (
        bern::window::is_open("main"),
        bern::window::is_open("main_borderless"),
        bern::window::is_open("exit_prompt"),
        native_window::is_maximized(),
    )
}

fn start_window_watcher(waker: bern::wake::Waker) {
    if WINDOW_WATCHER.set(()).is_err() {
        return;
    }
    let _ = thread::Builder::new()
        .name("lilt-window-watch".into())
        .spawn(move || {
            let mut last = main_window_signature();
            loop {
                thread::sleep(Duration::from_millis(120));
                let next = main_window_signature();
                if next != last {
                    last = next;
                    if !waker.wake() {
                        break;
                    }
                }
            }
        });
}

impl Backend {
    fn schedule_window_sync_wake(&mut self) {
        if self.window_sync_scheduled {
            return;
        }
        let Some(waker) = bern::wake::waker() else {
            return;
        };
        self.window_sync_scheduled = true;
        let _ = std::thread::Builder::new()
            .name("lilt-window-sync".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(120));
                waker.wake();
            });
    }

    fn sync_window_mode(&mut self) {
        let desired = self.state.borderless_window && self.state.borderless_window_supported;
        let (target, other) = if desired {
            ("main_borderless", "main")
        } else {
            ("main", "main_borderless")
        };
        let target_open = bern::window::is_open(target);
        let other_open = bern::window::is_open(other);
        if self.window_mode_synced == Some(desired) {
            if !other_open {
                return;
            }
            if !target_open {
                bern::window::open(target);
            }
            bern::window::close(other);
        } else if target_open && !other_open {
            self.window_mode_synced = Some(desired);
            return;
        } else {
            if !target_open {
                bern::window::open(target);
            }
            if other_open {
                bern::window::close(other);
            }
        }
        self.window_mode_synced = None;
        self.schedule_window_sync_wake();
    }

    fn sync_exit_prompt(&mut self) {
        if let Some(at) = self.exit_quit_at {
            if Instant::now() >= at {
                self.exit_quit_at = None;
                if self.exit_prompt_open {
                    self.exit_prompt_open = false;
                    bern::window::close("exit_prompt");
                }
            } else {
                self.schedule_window_sync_wake();
            }
        }
        if !self.state.tray_supported {
            return;
        }
        let main_open = bern::window::is_open("main") || bern::window::is_open("main_borderless");
        if !self.state.exit_choice_pending {
            self.main_window_seen_open = main_open;
            return;
        }
        if main_open {
            self.main_window_seen_open = true;
            if self.exit_prompt_open {
                self.exit_prompt_open = false;
                bern::window::close("exit_prompt");
            }
        } else if self.main_window_seen_open
            && !self.exit_prompt_open
            && self.exit_quit_at.is_none()
        {
            self.exit_prompt_open = true;
            bern::window::open("exit_prompt");
        }
    }

    /// Replace the queue with every cached song of a remote playlist, in
    /// playlist order, starting at its first song. The caller resolves the
    /// current entry through `load_current`, which dispatches Remote tracks
    /// to the Lua gateway.
    fn queue_remote_playlist(&mut self, id: &str) -> Result<(), CommandError> {
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件并安装在线音乐插件，再播放在线歌曲",
            ));
        }
        let Some(playlist) = self
            .persist
            .remote_playlists
            .iter()
            .find(|playlist| playlist.id == id)
        else {
            return Err(CommandError::new(
                "unknown_playlist",
                "没有找到这个远程歌单",
            ));
        };
        if playlist.tracks.is_empty() {
            return Err(CommandError::new(
                "playlist_empty",
                "这个远程歌单还没有缓存的歌曲",
            ));
        }
        let tracks: Vec<Track> = playlist
            .tracks
            .iter()
            .map(RemotePlaylistTrack::to_track)
            .collect();
        self.queue
            .replace_with_origin(tracks, QueueOrigin::PlaylistPlayback, 0);
        self.save_queue_state(true);
        self.refresh_queue_rows();
        Ok(())
    }
}

fn auto_update_checks_enabled() -> bool {
    if std::env::var("LILT_DISABLE_UPDATE_CHECK").ok().as_deref() == Some("1") {
        return false;
    }
    #[cfg(test)]
    {
        // Unit tests must stay offline unless they opt in explicitly.
        std::env::var("LILT_TEST_AUTO_UPDATE").is_ok()
    }
    #[cfg(not(test))]
    {
        true
    }
}

impl Backend {
    fn init_update_state(&mut self) {
        let data = data_dir();
        self.persist.update.reconcile_pending_download(&data);
        let prefs = self.persist.update.clone();
        let current = update::current_app_version();
        let latest = prefs.last_app_version.clone();
        let available = !latest.is_empty()
            && update::compare_versions(&latest, current) == Some(std::cmp::Ordering::Greater);
        self.state.app_update_auto_check = prefs.app_auto_check;
        let supports_download = update::app_install_supported();
        self.state.app_update_auto_download = prefs.app_auto_download && supports_download;
        self.state.app_update_latest = latest.clone();
        self.state.app_update_available = available;
        self.state.app_update_notes = prefs.last_app_notes.clone();
        self.state.app_update_repo_url = update::APP_REPO_URL.into();
        let release_url = if prefs.last_app_release_url.is_empty() {
            None
        } else {
            Some(prefs.last_app_release_url.as_str())
        };
        self.state.app_update_release_url = update::update_source_url(release_url);
        self.state.app_update_source_label =
            update::update_source_label(update::current_distribution_channel()).into();
        self.state.app_update_install_supported = supports_download;
        let downloaded = available
            && !prefs.pending_install_version.is_empty()
            && prefs.pending_install_version == latest;
        self.state.app_update_downloaded = downloaded;
        self.state.app_update_downloaded_version = if downloaded {
            latest.clone()
        } else {
            String::new()
        };
        self.state.app_update_busy = false;
        self.state.app_update_downloading = false;
        self.state.app_update_status = update::initial_app_update_status(
            downloaded,
            available,
            &latest,
            !prefs.last_app_version.is_empty(),
        );
        self.state.plugin_update_auto_check = prefs.plugin_auto_check;
        self.state.plugin_update_auto_update = prefs.plugin_auto_update;
        self.state.plugin_update_repo_url = update::PLUGIN_REPO_URL.into();
        self.state.plugin_update_busy = false;
        self.state.plugin_update_status = "尚未检查更新。".into();
    }

    /// Low-priority startup checks: only when due (24 h for automatic checks),
    /// always on worker threads, and failures never touch playback or the UI.
    fn maybe_start_auto_updates(&mut self) {
        if !auto_update_checks_enabled() {
            return;
        }
        let now = update::now_secs();
        if self.persist.update.app_auto_check
            && update::update_check_due(
                self.persist.update.last_app_check,
                now,
                update::UPDATE_CHECK_INTERVAL_SECS,
            )
            && !self.update_pending
        {
            let _ = self.start_app_update_check(false);
        }
        if self.persist.update.plugin_auto_check
            && update::update_check_due(
                self.persist.update.last_plugin_check,
                now,
                update::UPDATE_CHECK_INTERVAL_SECS,
            )
            && !self.store_pending
        {
            let reason = if self.persist.update.plugin_auto_update {
                StoreRefreshReason::CheckAndUpdate
            } else {
                StoreRefreshReason::CheckUpdates
            };
            let _ = self.start_plugin_store_refresh(reason, false);
        }
    }

    fn start_app_update_check(&mut self, manual: bool) -> Result<(), CommandError> {
        if self.update_pending {
            if manual {
                self.state.app_update_status = "更新任务进行中。".into();
            }
            return Ok(());
        }
        self.update_pending = true;
        self.app_update_status_before_check = self.state.app_update_status.clone();
        self.state.app_update_busy = true;
        self.state.app_update_downloading = false;
        self.state.app_update_status = "正在检查更新…".into();
        self.persist.update.last_app_check = update::now_secs();
        self.save_persist();
        let tx = self.update_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-update-check".into())
            .spawn(move || {
                let result = update::fetch_latest_release();
                let _ = tx.send(UpdateTaskResult::Checked { manual, result });
                if let Some(wake) = wake {
                    wake();
                }
            });
        match spawned {
            Ok(_) => Ok(()),
            Err(error) => {
                self.update_pending = false;
                self.state.app_update_busy = false;
                if manual {
                    self.state.app_update_status = "检查更新失败，请稍后重试。".into();
                    Err(CommandError::new("update_failed", error.to_string()))
                } else {
                    self.state.app_update_status = self.app_update_status_before_check.clone();
                    Ok(())
                }
            }
        }
    }

    fn start_app_update_download(&mut self) -> Result<(), CommandError> {
        if !update::app_install_supported() {
            self.state.app_update_status = "请通过官方渠道更新。".into();
            return Ok(());
        }
        if !self.state.app_update_available {
            self.state.app_update_status = "当前没有可用更新。".into();
            return Ok(());
        }
        if self.update_pending {
            self.state.app_update_status = "更新任务进行中。".into();
            return Ok(());
        }
        let version = self.state.app_update_latest.clone();
        let data = data_dir();
        self.update_pending = true;
        self.state.app_update_busy = true;
        self.state.app_update_downloading = true;
        self.state.app_update_status = format!("正在下载 {version}…");
        let tx = self.update_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-update-download".into())
            .spawn(move || {
                let result = (|| -> Result<update::DownloadedUpdate, String> {
                    let release = update::fetch_latest_release()?;
                    if update::compare_versions(&release.version, &version)
                        != Some(std::cmp::Ordering::Equal)
                    {
                        return Err(format!(
                            "发布页最新版本已变为 {}，请重新检查更新。",
                            release.version
                        ));
                    }
                    let platform = update::current_update_platform();
                    let asset = update::select_release_asset(&release, platform)
                        .ok_or_else(|| "没有可用的安装包。".to_string())?;
                    let checksum = update::fetch_asset_checksum(asset)?;
                    update::download_release_asset(&release, asset, &checksum, &data)
                })();
                let _ = tx.send(UpdateTaskResult::Downloaded(result));
                if let Some(wake) = wake {
                    wake();
                }
            });
        match spawned {
            Ok(_) => Ok(()),
            Err(_error) => {
                self.update_pending = false;
                self.state.app_update_busy = false;
                self.state.app_update_downloading = false;
                self.state.app_update_status = "下载失败，请稍后重试。".into();
                Ok(())
            }
        }
    }

    fn apply_app_update_result(&mut self, result: UpdateTaskResult) {
        match result {
            UpdateTaskResult::Checked { manual, result } => {
                self.update_pending = false;
                self.state.app_update_busy = false;
                self.state.app_update_downloading = false;
                match result {
                    Ok(release) => {
                        let current = update::current_app_version().to_string();
                        let available = update::compare_versions(&release.version, &current)
                            == Some(std::cmp::Ordering::Greater);
                        let page = update::release_page_url(&release);
                        self.persist.update.last_app_version = release.version.clone();
                        self.persist.update.last_app_notes = release.notes.clone();
                        self.persist.update.last_app_release_url = page.clone();
                        let source_url = update::update_source_url(Some(&page));
                        self.state.app_update_latest = release.version.clone();
                        self.state.app_update_available = available;
                        self.state.app_update_notes = release.notes.clone();
                        self.state.app_update_release_url = source_url;
                        self.state.app_update_source_label =
                            update::update_source_label(update::current_distribution_channel())
                                .into();
                        self.state.update_note = update::update_note_for(&current, &release.tag);
                        self.persist.update.reconcile_pending_download(&data_dir());
                        let downloaded = available
                            && !self.persist.update.pending_install_version.is_empty()
                            && self.persist.update.pending_install_version == release.version;
                        self.state.app_update_downloaded = downloaded;
                        self.state.app_update_downloaded_version = if downloaded {
                            release.version.clone()
                        } else {
                            String::new()
                        };
                        if downloaded {
                            self.state.app_update_status =
                                format!("新版本 {} 已下载，待安装。", release.version);
                        } else if available {
                            self.state.app_update_status = "发现新版本。".into();
                            if self.state.app_update_auto_download {
                                if update::app_install_supported() {
                                    let _ = self.start_app_update_download();
                                } else {
                                    self.state.app_update_status =
                                        "发现新版本。请通过官方渠道更新。".into();
                                }
                            }
                        } else {
                            self.state.app_update_status = "已是最新版本。".into();
                        }
                        self.save_persist();
                    }
                    Err(_error) => {
                        if manual {
                            self.state.app_update_status = "检查更新失败，请稍后重试。".into();
                        } else {
                            // Automatic check failures are silent: restore the
                            // previous status and retry after the interval.
                            self.state.app_update_status =
                                if self.app_update_status_before_check.is_empty() {
                                    "尚未检查更新。".into()
                                } else {
                                    self.app_update_status_before_check.clone()
                                };
                        }
                    }
                }
            }
            UpdateTaskResult::Downloaded(result) => {
                self.update_pending = false;
                self.state.app_update_busy = false;
                self.state.app_update_downloading = false;
                match result {
                    Ok(download) => {
                        self.persist.update.pending_install_version = download.version.clone();
                        self.persist.update.pending_install_asset = download.asset.clone();
                        self.persist.update.pending_install_sha256 = download.sha256.clone();
                        self.state.app_update_downloaded = true;
                        self.state.app_update_downloaded_version = download.version.clone();
                        self.state.app_update_status =
                            format!("新版本 {} 已下载，待安装。", download.version);
                        self.save_persist();
                    }
                    Err(_error) => {
                        self.state.app_update_status = "下载失败，请稍后重试。".into();
                    }
                }
            }
        }
    }

    fn start_plugin_store_refresh(
        &mut self,
        reason: StoreRefreshReason,
        manual: bool,
    ) -> Result<(), CommandError> {
        if self.store_pending {
            let message = "插件更新或商店任务正在进行中，请稍候…";
            if reason == StoreRefreshReason::Store {
                self.state.plugin_store_status = message.into();
            } else {
                self.state.plugin_update_status = message.into();
            }
            return Ok(());
        }
        self.store_pending = true;
        self.store_refresh_reason = reason;
        self.store_refresh_manual = manual;
        self.persist.update.last_plugin_check = update::now_secs();
        self.save_persist();
        self.state.plugin_store_busy = true;
        self.plugin_update_status_before_check = self.state.plugin_update_status.clone();
        self.state.plugin_update_busy = reason != StoreRefreshReason::Store;
        self.state.plugin_store_status = "正在加载插件商店…".into();
        if reason != StoreRefreshReason::Store {
            self.state.plugin_update_status = "正在检查更新…".into();
        }
        let tx = self.store_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-plugin-store".into())
            .spawn(move || {
                let result = fetch_store_entries();
                let _ = tx.send(StoreTaskResult::Refreshed(result));
                if let Some(wake) = wake {
                    wake();
                }
            });
        match spawned {
            Ok(_) => Ok(()),
            Err(error) => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                self.state.plugin_update_busy = false;
                self.state.plugin_store_status =
                    format!("插件商店加载失败：无法启动后台任务（{error}）");
                if reason != StoreRefreshReason::Store {
                    self.state.plugin_update_status = if manual {
                        "检查失败，请稍后重试。".into()
                    } else {
                        self.plugin_update_status_before_check.clone()
                    };
                }
                if manual {
                    Err(CommandError::new("plugin_store_failed", error.to_string()))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Update every installed plugin whose active version is older than the
    /// loaded store version, sequentially on one low-priority worker.
    fn start_plugin_update_all(&mut self) -> Result<(), CommandError> {
        if self.store_pending {
            self.state.plugin_update_status = "更新任务进行中。".into();
            return Ok(());
        }
        let installed = installed_plugin_records();
        let targets: Vec<StoreEntry> = installed
            .iter()
            .filter_map(|record| {
                self.store_entries
                    .iter()
                    .find(|entry| {
                        entry.id == record.id
                            && update::compare_versions(&entry.version, &record.version)
                                == Some(std::cmp::Ordering::Greater)
                    })
                    .cloned()
            })
            .collect();
        if targets.is_empty() {
            let count = installed.len();
            self.state.plugin_update_busy = false;
            self.state.plugin_update_status = if count == 0 {
                "尚未安装 Lua 插件。".into()
            } else {
                "插件均为最新版本。".into()
            };
            return Ok(());
        }
        let count = targets.len();
        self.store_pending = true;
        self.store_refresh_reason = StoreRefreshReason::CheckAndUpdate;
        self.store_refresh_manual = true;
        self.state.plugin_store_busy = true;
        self.state.plugin_update_busy = true;
        self.state.plugin_update_status = format!("正在更新 {count} 个插件…");
        let tx = self.store_tx.clone();
        let wake = self.wake.clone();
        let spawned = thread::Builder::new()
            .name("lilt-plugin-update".into())
            .spawn(move || {
                let mut outcomes = Vec::new();
                for entry in targets {
                    let result = install_store_entry(&entry);
                    outcomes.push(PluginUpdateOutcome {
                        id: entry.id.clone(),
                        result,
                    });
                }
                let _ = tx.send(StoreTaskResult::Updated { outcomes });
                if let Some(wake) = wake {
                    wake();
                }
            });
        match spawned {
            Ok(_) => Ok(()),
            Err(_error) => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                self.state.plugin_update_busy = false;
                self.state.plugin_update_status = "更新失败，请稍后重试。".into();
                Ok(())
            }
        }
    }

    fn apply_store_task_result(&mut self, result: StoreTaskResult) {
        match result {
            StoreTaskResult::Refreshed(result) => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                let reason = self.store_refresh_reason;
                let manual = self.store_refresh_manual;
                self.store_refresh_reason = StoreRefreshReason::Store;
                self.store_refresh_manual = true;
                match result {
                    Ok(entries) => {
                        let count = entries.len();
                        self.store_entries = entries;
                        self.refresh_store_rows();
                        self.refresh_plugin_update_rows();
                        self.state.plugin_store_status = if count == 0 {
                            "插件商店目前没有可用插件。".into()
                        } else {
                            format!("插件商店已更新 · {count} 个可用插件")
                        };
                        let installed_count = self.state.plugin_updates.len();
                        let updates = self.state.plugin_update_available;
                        if reason == StoreRefreshReason::CheckAndUpdate && updates > 0 {
                            self.state.plugin_update_busy = true;
                            let _ = self.start_plugin_update_all();
                        } else {
                            self.state.plugin_update_busy = false;
                            self.state.plugin_update_status = if installed_count == 0 {
                                "尚未安装 Lua 插件。".into()
                            } else if updates == 0 {
                                "插件均为最新版本。".into()
                            } else {
                                format!("有 {updates} 个插件可更新。")
                            };
                        }
                    }
                    Err(_error) => {
                        self.state.plugin_update_busy = false;
                        self.state.plugin_store_status =
                            "暂时无法加载插件商店，请稍后重试。".into();
                        if reason != StoreRefreshReason::Store {
                            if manual {
                                self.state.plugin_update_status = "检查失败，请稍后重试。".into();
                            } else {
                                self.state.plugin_update_status =
                                    if self.plugin_update_status_before_check.is_empty() {
                                        "尚未检查更新。".into()
                                    } else {
                                        self.plugin_update_status_before_check.clone()
                                    };
                            }
                        }
                    }
                }
            }
            StoreTaskResult::Installed { id, result } => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                match result {
                    Ok((name, version)) => {
                        if self.lua_enabled {
                            self.scan_plugins();
                        }
                        self.refresh_store_rows();
                        self.refresh_plugin_update_rows();
                        self.state.plugin_store_status = if self.lua_enabled {
                            format!("已安装 {name} v{version}。")
                        } else {
                            format!("已安装 {name} v{version}。打开 Lua 插件总开关后启用。")
                        };
                        self.state.plugin_update_status = format!("已安装 {name} v{version}。");
                    }
                    Err(error) => {
                        self.refresh_store_rows();
                        self.refresh_plugin_update_rows();
                        self.state.plugin_store_status =
                            format!("安装失败（{id}）：{}", network_error_text(&error));
                    }
                }
            }
            StoreTaskResult::Updated { outcomes } => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                self.state.plugin_update_busy = false;
                if self.lua_enabled {
                    self.scan_plugins();
                }
                self.refresh_store_rows();
                self.refresh_plugin_update_rows();
                let ok: Vec<String> = outcomes
                    .iter()
                    .filter_map(|outcome| {
                        outcome
                            .result
                            .as_ref()
                            .ok()
                            .map(|(name, version)| format!("{name} v{version}"))
                    })
                    .collect();
                let failures: Vec<String> =
                    outcomes
                        .iter()
                        .filter_map(|outcome| {
                            outcome.result.as_ref().err().map(|error| {
                                format!("{}：{}", outcome.id, network_error_text(error))
                            })
                        })
                        .collect();
                self.state.plugin_update_status = if failures.is_empty() {
                    if ok.is_empty() {
                        "没有需要更新的 Lua 插件。".into()
                    } else {
                        format!("已更新 {} 个插件。", ok.len())
                    }
                } else if ok.is_empty() {
                    "更新失败，请稍后重试。".into()
                } else {
                    format!("已更新 {} 个插件，部分失败。", ok.len())
                };
                self.state.plugin_store_status = self.state.plugin_update_status.clone();
            }
        }
    }
}

impl lilt::Engine for Backend {
    fn state(&self) -> &Snapshot {
        &self.state
    }

    fn wake(&mut self) {
        self.ensure_initialized();
        self.expire_lyric_follow_pause();
        self.window_sync_scheduled = false;
        self.sync_window_mode();
        self.sync_exit_prompt();
        self.state.window_maximized = native_window::is_maximized();
        while let Ok(result) = self.scan_rx.try_recv() {
            self.state.scanning = false;
            match result {
                Ok(tracks) => self.apply_scan(tracks),
                Err(error) => {
                    self.state.feedback = error;
                }
            }
        }
        while let Ok(result) = self.update_rx.try_recv() {
            self.apply_app_update_result(result);
        }
        while let Ok(result) = self.store_rx.try_recv() {
            self.apply_store_task_result(result);
        }
        while let Ok(event) = self.audio_events.try_recv() {
            match event {
                AudioEvent::SourceReleased(path) => {
                    if self.current_audio_path.as_ref() != Some(&path) {
                        self.cache_leases.remove(&path);
                    }
                }
                AudioEvent::Ended => {
                    self.release_current_audio_lease();
                    self.cancel_active_online_stream();
                    self.record_current_completion();
                    if self.queue.next_index(true).is_some() {
                        self.save_queue_state(true);
                        if let Err(error) = self.load_current() {
                            self.state.feedback = error.message.clone();
                            self.state.playing = false;
                        }
                    } else {
                        self.state.playing = false;
                        self.state.has_current = false;
                        self.queue.stop();
                        if let Some(audio) = &self.audio {
                            let _ = audio.stop();
                        }
                        self.save_queue_state(true);
                        self.refresh_queue_rows();
                    }
                }
                AudioEvent::Error(error) => {
                    self.release_current_audio_lease();
                    self.cancel_active_online_stream();
                    if self.state.current_online {
                        self.state.online_play_status =
                            format!("{} · 播放失败：{error}", self.state.current_source);
                    }
                    self.state.feedback = format!("播放失败：{error}");
                    self.state.playing = false;
                    self.queue.stop();
                    self.state.has_current = false;
                    if let Some(audio) = &self.audio {
                        let _ = audio.stop();
                    }
                    self.save_queue_state(true);
                    self.refresh_queue_rows();
                }
            }
        }
        let mut local_media_changed = false;
        while let Ok(result) = self.lyric_rx.try_recv() {
            if !self.lua_enabled {
                continue;
            }
            let is_current = self.state.has_current
                && result.track_id == self.state.current_id
                && result.generation == self.lyric_lookup_generation;
            if let Some(cover) = result.cover
                && let Some(index) = self.by_id.get(&result.track_id).copied()
                && self.library[index].cover.is_none()
            {
                self.library[index].online_cover = Some(cover.clone());
                local_media_changed = true;
                if is_current && !self.state.has_cover {
                    let small = small_cover_for_original(&cover);
                    self.state.has_cover = true;
                    self.state.cover = cover_media_source(&small);
                    self.state.has_cover_full = true;
                    self.state.cover_full = MediaSource::file(&cover);
                    self.set_palette_for_cover(Some(&cover));
                }
            }
            if let Some(lyric_result) = result.lyric {
                match lyric_result {
                    Ok(lyric) => {
                        self.lyric_cache
                            .insert(result.track_id.clone(), lyric.clone());
                        if is_current {
                            self.state.lyrics_lookup_busy = false;
                            if !self.state.has_lyrics {
                                self.apply_online_lyric(lyric);
                                self.sync_lyrics_forced(self.base_position_ms);
                            } else if !self.state.has_lyrics_translation
                                && merge_lyric_translations(&mut self.current_lyrics, &lyric.lines)
                            {
                                self.state.lyric_note = lyric.note.clone();
                                self.refresh_lyric_flags();
                                self.sync_lyrics_forced(self.base_position_ms);
                            }
                        }
                    }
                    Err(message) => {
                        if is_current {
                            self.state.lyrics_lookup_busy = false;
                            if !self.state.has_lyrics && !self.state.lyrics_instrumental {
                                self.state.lyric_note = message;
                            }
                        }
                    }
                }
            }
        }
        if local_media_changed {
            self.rebuild_view();
        }
        while let Ok(result) = self.online_task_rx.try_recv() {
            self.handle_online_task(result);
        }
        let mut thumbs_ready = false;
        while let Ok(done) = self.thumb_rx.try_recv() {
            if let Some(queue) = &self.thumb_queue {
                queue.finish(&done.dedupe_key);
            }
            thumbs_ready = true;
        }
        if thumbs_ready {
            self.refresh_current_local_cover();
            self.rebuild_view();
        }
        if self.state.has_current {
            let position = self.publish_progress();
            self.maybe_record_listen_completion(position);
            self.sync_lyrics(position);
        }
    }
}

impl lilt::Commands for Backend {
    fn go(&mut self, page: Page) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.navigate(page);
        self.page = 0;
        if self.state.page == Page::Library && self.state.library_tab == LibraryTab::Favorites {
            self.maybe_start_online_favorites_sync();
        }
        if self.state.page == Page::Playlists {
            self.maybe_start_remote_playlists_sync();
        }
        self.rebuild_view();
        Ok(())
    }

    fn back(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if let Some(target) = self.pop_back_target() {
            self.state.page = target;
            self.page = 0;
            if self.state.page != Page::NowPlaying {
                self.reset_lyric_follow();
            }
        }
        if self.state.page == Page::Playlists {
            self.maybe_start_remote_playlists_sync();
        }
        self.rebuild_view();
        Ok(())
    }

    fn set_library_tab(&mut self, tab: LibraryTab) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.library_tab = tab;
        self.navigate(Page::Library);
        self.page = 0;
        if self.state.library_tab == LibraryTab::Favorites {
            self.maybe_start_online_favorites_sync();
        }
        self.rebuild_view();
        Ok(())
    }

    fn set_search_tab(&mut self, tab: SearchTab) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.search_tab = tab;
        self.navigate(Page::Search);
        self.rebuild_view();
        Ok(())
    }

    fn set_sort(&mut self, key: SortKey) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.sort_key = key;
        self.page = 0;
        self.rebuild_view();
        Ok(())
    }

    fn set_settings_section(&mut self, section: SettingsSection) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.settings_section = section;
        self.navigate(Page::Settings);
        if self.state.settings_section == SettingsSection::Account {
            self.qr_auto_refreshes = 0;
            self.qr_last_auto_refresh = None;
            let _ = self.refresh_online_session();
            if self.lua_enabled
                && self.account_gateway_supports("qr")
                && !self.state.online_logged_in
                && !matches!(
                    self.state.qr_state.as_str(),
                    "loading" | "waiting" | "scanned" | "success"
                )
            {
                let _ = self.start_qr_login_internal();
            }
        }
        Ok(())
    }

    fn set_appearance(&mut self, appearance: Appearance) -> Result<(), CommandError> {
        self.ensure_initialized();
        let key = appearance_key(&appearance).to_string();
        self.state.appearance = appearance;
        if self.persist.appearance.as_deref() != Some(key.as_str()) {
            self.persist.appearance = Some(key);
            self.save_persist();
        }
        Ok(())
    }

    fn set_borderless_window(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        let enabled = enabled && self.state.borderless_window_supported;
        self.state.borderless_window = enabled;
        if self.persist.borderless_window != enabled {
            self.persist.borderless_window = enabled;
            self.save_persist();
        }
        self.sync_window_mode();
        Ok(())
    }

    fn window_minimize(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        native_window::minimize();
        Ok(())
    }

    fn window_toggle_maximize(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        native_window::toggle_maximize();
        self.state.window_maximized = native_window::is_maximized();
        Ok(())
    }

    fn window_close_main(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if bern::window::is_open("main_borderless") {
            bern::window::close("main_borderless");
        } else if bern::window::is_open("main") {
            bern::window::close("main");
        }
        Ok(())
    }

    fn set_exit_minimize(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.state.tray_supported {
            self.state.exit_minimize = false;
            self.state.exit_choice_pending = false;
            return Ok(());
        }
        self.state.exit_minimize = enabled;
        self.state.exit_choice_pending = false;
        let value = Some(enabled);
        if self.persist.exit_minimize != value {
            self.persist.exit_minimize = value;
            self.save_persist();
        }
        if self.exit_prompt_open {
            if enabled {
                self.exit_prompt_open = false;
                bern::window::close("exit_prompt");
            } else {
                // Let the tray icon hide from the published snapshot before
                // closing the prompt, so closing the last window really quits.
                self.exit_quit_at = Some(Instant::now() + Duration::from_millis(260));
                self.schedule_window_sync_wake();
            }
        }
        Ok(())
    }

    fn cancel_exit_prompt(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.exit_prompt_open = false;
        self.exit_quit_at = None;
        let target = if self.state.borderless_window && self.state.borderless_window_supported {
            "main_borderless"
        } else {
            "main"
        };
        bern::window::open(target);
        bern::window::close("exit_prompt");
        self.main_window_seen_open = true;
        Ok(())
    }

    fn set_online_quality(&mut self, quality: OnlineQuality) -> Result<(), CommandError> {
        self.ensure_initialized();
        let previous = online_quality_key(&self.state.online_quality).to_string();
        let key = online_quality_key(&quality).to_string();
        self.state.online_quality = quality;
        if self.persist.online_quality.as_deref() != Some(key.as_str()) {
            self.persist.online_quality = Some(key.clone());
            self.save_persist();
        }
        if self.lua_enabled && self.state.current_online && previous != key {
            let current_id = self.state.current_id.clone();
            if let Some(info) = self.online_track_cache.get(&current_id).cloned() {
                let resume_ms = if self.state.has_current {
                    self.publish_progress()
                } else {
                    0
                };
                let playing = self.state.playing;
                if let Err(error) = self.play_online_song(info.song, playing, resume_ms) {
                    self.state.feedback = format!("切换音质失败：{}", error.message);
                }
            }
        }
        Ok(())
    }

    fn set_cache_limit(&mut self, limit: CacheLimit) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mb = cache_limit_mb(&limit);
        self.state.cache_limit = limit;
        if self.persist.cache_limit_mb != Some(mb) {
            self.persist.cache_limit_mb = Some(mb);
            self.save_persist();
        }
        if let Some(cache) = &self.stream_cache {
            cache.set_limit_bytes(mb * 1024 * 1024);
        }
        self.refresh_cache_state();
        self.state.feedback = format!("在线缓存上限已设为 {} MB", mb);
        Ok(())
    }

    fn set_thumb_cache_limit(&mut self, limit: ThumbCacheLimit) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mb = thumb_cache_limit_mb(&limit);
        self.state.thumb_cache_limit = limit;
        if self.persist.thumb_cache_limit_mb != Some(mb) {
            self.persist.thumb_cache_limit_mb = Some(mb);
            self.save_persist();
        }
        thumb_cache::set_limit_bytes(mb * 1024 * 1024);
        let root = thumb_root();
        let _ = thread::Builder::new()
            .name("lilt-thumb-trim".into())
            .spawn(move || {
                thumb_cache::trim(&root, thumb_cache::limit_bytes());
            });
        self.state.feedback = format!("缩略图缓存上限已设为 {} MB", mb);
        Ok(())
    }

    fn clear_stream_cache(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let freed = self
            .stream_cache
            .as_ref()
            .map(StreamCache::clear)
            .unwrap_or(0);
        self.refresh_cache_state();
        self.state.feedback = if freed == 0 {
            "没有可清理的在线缓存（正在播放的缓存会保留）。".into()
        } else {
            format!("已清理在线缓存，释放 {}", format_bytes(freed))
        };
        Ok(())
    }

    fn set_download_folder(&mut self, folder: MediaSource) -> Result<(), CommandError> {
        self.ensure_initialized();
        let url = folder.url.trim().to_string();
        if !is_saf_url(&url) {
            self.state.feedback = "下载文件夹需要使用系统文件夹选择器（SAF）授权。".into();
            return Err(CommandError::new(
                "saf_required",
                "下载文件夹需要使用 SAF 授权",
            ));
        }
        self.persist.download_folder = Some(url.clone());
        self.save_persist();
        #[cfg(target_os = "android")]
        spawn_saf_layout_setup(vec![url]);
        self.state.download_folder_label = self
            .persist
            .download_folder
            .as_deref()
            .map(folder_label)
            .unwrap_or_default();
        self.state.feedback = "已设置下载/缓存导出文件夹（SAF）。".into();
        Ok(())
    }

    fn clear_download_folder(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.download_folder = None;
        self.save_persist();
        self.state.download_folder_label.clear();
        self.state.feedback = "已清除下载/缓存导出文件夹。".into();
        Ok(())
    }

    fn set_allow_fake_ip(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.allow_fake_ip = enabled;
        self.state.allow_fake_ip = enabled;
        self.save_persist();
        lilt_lua::set_fake_ip_allow_198_18(enabled);
        self.state.feedback = if enabled {
            "已允许 Fake-IP 代理地址（198.18.0.0/15）。".into()
        } else {
            "已拒绝 Fake-IP 代理地址（默认）。".into()
        };
        Ok(())
    }

    fn set_lyrics_translation(&mut self, visible: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.lyrics_hide_translation = !visible;
        self.state.lyrics_show_translation = visible;
        self.save_persist();
        Ok(())
    }

    fn set_lyrics_romanization(&mut self, visible: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.lyrics_show_romanization = visible;
        self.state.lyrics_show_romanization = visible;
        self.save_persist();
        Ok(())
    }

    fn scan(&mut self, folder: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.begin_scan(folder)
    }

    fn scan_document(&mut self, folder: MediaSource) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.begin_scan(folder.url)
    }

    fn rescan(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let folder = self.state.folder.clone();
        self.begin_scan(folder)
    }

    fn keep_duplicates(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.duplicate_groups.is_empty() {
            self.state.duplicate_note = "没有需要保留的重复歌曲。".into();
            return Ok(());
        }
        let groups = self
            .duplicate_groups
            .iter()
            .map(|group| group.hash.clone())
            .collect::<Vec<_>>();
        for hash in &groups {
            if !self.persist.kept_duplicate_hashes.contains(hash) {
                self.persist.kept_duplicate_hashes.push(hash.clone());
            }
        }
        self.save_persist();
        self.refresh_duplicates();
        self.state.duplicate_note = format!(
            "已保留 {} 组重复文件，之后扫描不再提示这些内容。",
            groups.len()
        );
        Ok(())
    }

    fn remove_duplicates(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.duplicate_groups.is_empty() {
            self.state.duplicate_note = "没有可移入回收站的重复文件。".into();
            return Ok(());
        }
        let groups = self.duplicate_groups.clone();
        let mut removed: HashSet<String> = HashSet::new();
        let mut trashed = 0usize;
        let mut failed: Vec<String> = Vec::new();
        for group in &groups {
            for id in &group.duplicates {
                let Some(path) = local_file_path(id) else {
                    failed.push(format!("{}：不是本地文件", track_file_name(id)));
                    continue;
                };
                match trash::move_to_trash(&path) {
                    Ok(()) => {
                        trashed += 1;
                        removed.insert(id.clone());
                    }
                    Err(error) => failed.push(format!("{}：{error}", track_file_name(id))),
                }
            }
        }
        if !removed.is_empty() {
            self.library
                .retain(|item| !removed.contains(&item.track.id));
            self.opened_tracks
                .retain(|item| !removed.contains(&item.track.id));
            self.by_id = self
                .library
                .iter()
                .enumerate()
                .map(|(index, item)| (item.track.id.clone(), index))
                .collect();
            if !self.state.current_online && removed.contains(&self.state.current_id) {
                self.release_current_audio_lease();
                self.cancel_active_online_stream();
                self.current_audio_path = None;
                self.online_play_generation = self.online_play_generation.wrapping_add(1);
                self.queue.stop();
                if let Some(audio) = &self.audio {
                    let _ = audio.stop();
                }
                self.state.has_current = false;
                self.state.playing = false;
                self.save_queue_state(false);
                self.refresh_queue_rows();
            }
        }
        self.refresh_duplicates();
        self.rebuild_view();
        let mut note = format!("已将 {trashed} 个重复文件移入回收站。");
        if !failed.is_empty() {
            note.push_str(&format!(
                " 仍有 {} 个未能移入回收站：{}",
                failed.len(),
                failed.join("；")
            ));
        }
        self.state.duplicate_note = note.clone();
        self.state.feedback = note.clone();
        if trashed == 0 && !failed.is_empty() {
            return Err(CommandError::new("trash_failed", note));
        }
        Ok(())
    }

    fn reveal_track_file(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(index) = self.by_id.get(&id).copied() else {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        };
        let track = self.library[index].track.clone();
        let Some(path) = local_file_path(&track.id) else {
            let message = "只有本地文件可以在资源管理器中打开。".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("not_local_file", message));
        };
        if !path.is_file() {
            let message = "本地文件不存在，可能已被移动。".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("file_missing", message));
        }
        match bern::platform::reveal_path(&path) {
            Ok(()) => {
                self.state.feedback = format!("已在资源管理器中显示“{}”。", track.title);
                Ok(())
            }
            Err(error) => {
                let message = format!("无法在资源管理器中打开：{}", error.message);
                self.state.feedback = message.clone();
                Err(CommandError::new("reveal_failed", message))
            }
        }
    }

    fn delete_track_file(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(index) = self.by_id.get(&id).copied() else {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        };
        let track = self.library[index].track.clone();
        let Some(path) = local_file_path(&track.id) else {
            let message = "只有本地文件可以移入系统回收站。".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("not_local_file", message));
        };
        if !path.is_file() {
            let message = "本地文件不存在，可能已被移动。".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("file_missing", message));
        }
        if let Err(error) = trash::move_to_trash(&path) {
            let message = format!("无法移入回收站：{error}");
            self.state.feedback = message.clone();
            return Err(CommandError::new("trash_failed", message));
        }
        let positions: Vec<i64> = self
            .queue
            .items()
            .iter()
            .enumerate()
            .filter(|(_, item)| item.id == track.id)
            .map(|(position, _)| position as i64)
            .collect();
        self.library.retain(|item| item.track.id != track.id);
        self.opened_tracks.retain(|item| item.track.id != track.id);
        self.by_id = self
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        self.favorites.remove(&track.id);
        self.persist.favorites = self.favorites.iter().cloned().collect();
        self.persist.favorite_time.remove(&track.id);
        self.persist.local_online_links.remove(&track.id);
        self.persist.added_at.remove(&track.id);
        self.lyric_cache.remove(&track.id);
        self.save_persist();
        for position in positions.into_iter().rev() {
            self.remove_queue_at(position)?;
        }
        if self.state.has_current && self.state.current_id == track.id {
            self.release_current_audio_lease();
            self.cancel_active_online_stream();
            self.current_audio_path = None;
            self.online_play_generation = self.online_play_generation.wrapping_add(1);
            self.queue.stop();
            if let Some(audio) = &self.audio {
                let _ = audio.stop();
            }
            self.state.has_current = false;
            self.state.playing = false;
        }
        self.save_queue_state(false);
        self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
        self.refresh_duplicates();
        self.rebuild_view();
        self.state.feedback = format!("已将“{}”移入回收站。", track.title);
        Ok(())
    }

    fn check_update(&mut self, _current: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.start_app_update_check(true)
    }

    fn set_app_update_auto_check(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.update.app_auto_check = enabled;
        self.state.app_update_auto_check = enabled;
        self.save_persist();
        if enabled
            && !self.update_pending
            && update::update_check_due(
                self.persist.update.last_app_check,
                update::now_secs(),
                update::UPDATE_CHECK_INTERVAL_SECS,
            )
        {
            let _ = self.start_app_update_check(false);
        }
        Ok(())
    }

    fn set_app_update_auto_download(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        let supported = update::app_install_supported();
        if enabled && !supported {
            self.state.app_update_status = "请通过官方渠道更新。".into();
        }
        let enabled = enabled && supported;
        self.persist.update.app_auto_download = enabled;
        self.state.app_update_auto_download = enabled;
        self.save_persist();
        if enabled
            && self.state.app_update_available
            && !self.state.app_update_downloaded
            && !self.update_pending
        {
            let _ = self.start_app_update_download();
        }
        Ok(())
    }

    fn check_app_update(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.start_app_update_check(true)
    }

    fn download_app_update(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !update::app_install_supported() {
            self.state.app_update_status = "请通过官方渠道更新。".into();
            return Err(CommandError::new("update_channel", "请通过官方渠道更新"));
        }
        if !self.persist.update.app_auto_download {
            self.state.app_update_status = "当前为手动更新模式。".into();
            return Err(CommandError::new(
                "manual_update_mode",
                "当前为手动更新模式",
            ));
        }
        if self.state.app_update_downloaded {
            self.state.app_update_status = format!(
                "新版本 {} 已下载，待安装。",
                self.state.app_update_downloaded_version
            );
            return Ok(());
        }
        self.start_app_update_download()
    }

    fn install_app_update(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !update::app_install_supported() {
            self.state.app_update_status = "请通过官方渠道更新。".into();
            return Err(CommandError::new("update_channel", "请通过官方渠道更新"));
        }
        if !self.state.app_update_downloaded
            || self.persist.update.pending_install_version.is_empty()
            || self.persist.update.pending_install_asset.is_empty()
        {
            self.state.app_update_status = "尚未下载更新。".into();
            return Err(CommandError::new("update_not_downloaded", "尚未下载更新"));
        }
        let path = update::update_download_path(
            &data_dir(),
            &self.persist.update.pending_install_version,
            &self.persist.update.pending_install_asset,
        );
        match update::launch_downloaded_update(&path, &self.persist.update.pending_install_sha256) {
            Ok(()) => {
                self.state.app_update_status = "已启动安装程序，请按提示完成更新。".into();
                Ok(())
            }
            Err(error) => {
                self.state.app_update_status = "无法启动安装程序。".into();
                Err(CommandError::new("update_install_failed", error))
            }
        }
    }

    fn open_app_update_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let url = if self.state.app_update_release_url.starts_with("https://") {
            self.state.app_update_release_url.clone()
        } else {
            update::update_source_url(None)
        };
        bern::platform::open_https(&url)
            .map_err(|error| CommandError::new("open_url_failed", error.to_string()))
    }

    fn set_plugin_update_auto_check(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.update.plugin_auto_check = enabled;
        self.state.plugin_update_auto_check = enabled;
        self.save_persist();
        if enabled && !self.store_pending {
            let due = update::update_check_due(
                self.persist.update.last_plugin_check,
                update::now_secs(),
                update::UPDATE_CHECK_INTERVAL_SECS,
            );
            if due {
                let reason = if self.persist.update.plugin_auto_update {
                    StoreRefreshReason::CheckAndUpdate
                } else {
                    StoreRefreshReason::CheckUpdates
                };
                let _ = self.start_plugin_store_refresh(reason, false);
            }
        }
        Ok(())
    }

    fn set_plugin_update_auto_update(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.persist.update.plugin_auto_update = enabled;
        self.state.plugin_update_auto_update = enabled;
        self.save_persist();
        if enabled {
            if self.state.plugin_update_available > 0 && !self.store_entries.is_empty() {
                let _ = self.start_plugin_update_all();
            } else if !self.store_pending {
                let due = update::update_check_due(
                    self.persist.update.last_plugin_check,
                    update::now_secs(),
                    update::UPDATE_CHECK_INTERVAL_SECS,
                );
                if due {
                    let _ =
                        self.start_plugin_store_refresh(StoreRefreshReason::CheckAndUpdate, false);
                }
            }
        }
        Ok(())
    }

    fn check_plugin_updates(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.start_plugin_store_refresh(StoreRefreshReason::CheckUpdates, true)
    }

    fn update_installed_plugins(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.store_entries.is_empty()
            && self.state.plugin_update_available > 0
            && !self.store_pending
        {
            self.start_plugin_update_all()
        } else {
            self.start_plugin_store_refresh(StoreRefreshReason::CheckAndUpdate, true)
        }
    }

    fn open_plugin_update_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        bern::platform::open_https(update::PLUGIN_REPO_URL)
            .map_err(|error| CommandError::new("open_url_failed", error.to_string()))
    }

    fn export_error_log(&mut self, current: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let dir = data_dir().join("logs");
        if let Err(error) = fs::create_dir_all(&dir) {
            self.state.log_export_note = format!("导出错误日志失败：无法创建日志目录（{error}）");
            return Err(CommandError::new("log_export_failed", error.to_string()));
        }
        let stamp = now_secs();
        let path = dir.join(format!("sulafat-diagnostic-{stamp}.log"));
        let content = self.build_diagnostic_log(&current);
        if let Err(error) = fs::write(&path, content) {
            self.state.log_export_note = format!("导出错误日志失败：{error}");
            return Err(CommandError::new("log_export_failed", error.to_string()));
        }
        self.finish_log_export(path);
        Ok(())
    }

    fn search(&mut self, query: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query = query;
        self.state.query = self.query.clone();
        self.navigate(Page::Search);
        self.page = 0;
        // One search entry point: local matches first, then every enabled Lua
        // gateway that declares the search capability. Online failures stay
        // in online_search_status and never hide local results.
        self.rebuild_view();
        let keyword = self.query.clone();
        if keyword.trim().is_empty() {
            self.clear_online_results();
            self.state.online_search_status = "输入关键词后同时搜索本地曲库与在线来源。".into();
        } else if self.lua_enabled {
            self.start_online_search(&keyword);
        } else {
            self.clear_online_results();
            self.state.online_search_status = "Lua 插件已关闭，只显示本地搜索结果。".into();
        }
        Ok(())
    }

    fn clear_search(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query.clear();
        self.state.query.clear();
        self.page = 0;
        self.clear_online_results();
        if self.state.page == Page::Search {
            self.rebuild_view();
        }
        Ok(())
    }

    fn next_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let pages = self.current_page_count();
        if self.page + 1 < pages {
            self.page += 1;
            self.show_current_page();
        }
        Ok(())
    }

    fn previous_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.page > 0 {
            self.page -= 1;
            self.show_current_page();
        }
        Ok(())
    }

    fn play(&mut self, ids: Vec<String>) -> Result<(), CommandError> {
        self.ensure_initialized();
        if ids.is_empty() {
            return Err(CommandError::new("no_selection", "先选择要播放的曲目"));
        }
        let mut tracks = Vec::new();
        for index in &self.filtered {
            let track = &self.library[*index].track;
            if ids.contains(&track.id) {
                tracks.push(track.clone());
            }
        }
        if tracks.is_empty() {
            return Err(CommandError::new(
                "no_selection",
                "所选曲目已不在当前列表中",
            ));
        }
        self.queue
            .replace_with_origin(tracks, QueueOrigin::UserAdded, 0);
        self.save_queue_state(true);
        self.load_current()
    }

    fn play_track(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.state.page == Page::Library
            && self.state.library_tab == LibraryTab::Favorites
            && let Some(item) = self.favorite_items.iter().find(|item| item.id == id)
        {
            if let Some(local_index) = item.local_index {
                let tracks: Vec<Track> = self
                    .favorite_items
                    .iter()
                    .filter_map(|favorite| {
                        favorite
                            .local_index
                            .map(|index| self.library[index].track.clone())
                    })
                    .collect();
                let start = tracks
                    .iter()
                    .position(|track| track.id == self.library[local_index].track.id)
                    .unwrap_or(0);
                if !tracks.is_empty() {
                    self.queue
                        .replace_with_origin(tracks, QueueOrigin::UserAdded, start);
                    self.save_queue_state(true);
                    return self.load_current();
                }
            } else if let Some(record) = &item.online {
                let song = record.to_song();
                return self.play_online_song(song, true, 0);
            }
        }
        let tracks: Vec<Track> = self
            .filtered
            .iter()
            .map(|index| self.library[*index].track.clone())
            .collect();
        if let Some(start) = tracks.iter().position(|track| track.id == id) {
            self.queue
                .replace_with_origin(tracks, QueueOrigin::UserAdded, start);
            self.save_queue_state(true);
            return self.load_current();
        }
        if let Some(record) = self
            .persist
            .online_favorites
            .iter()
            .find(|record| record.id == id)
            .cloned()
        {
            return self.play_online_song(record.to_song(), true, 0);
        }
        if let Some(song) = self.online_songs.iter().find(|song| song.id == id).cloned() {
            return self.play_online_song(song, true, 0);
        }
        Err(CommandError::new(
            "no_selection",
            "所选曲目已不在当前列表中",
        ))
    }

    fn add_to_queue(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(&index) = self.by_id.get(&id) else {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        };
        let track = self.library[index].track.clone();
        if self.queue.is_empty() {
            self.queue
                .replace_with_origin(vec![track], QueueOrigin::UserAdded, 0);
            self.save_queue_state(true);
            self.load_current()?;
        } else {
            self.queue.append_with_origin(track, QueueOrigin::UserAdded);
            self.save_queue_state(true);
            self.refresh_queue_rows();
            self.state.feedback = "已加入播放队列".into();
        }
        Ok(())
    }

    fn play_album(&mut self, album: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let (_, mut indices) = self.resolve_album(&album)?;
        indices.sort_by(|&a, &b| {
            let ia = &self.library[a];
            let ib = &self.library[b];
            (ia.track_no, ia.fields.title_sort.as_str())
                .cmp(&(ib.track_no, ib.fields.title_sort.as_str()))
        });
        let tracks: Vec<Track> = indices
            .iter()
            .map(|&index| self.library[index].track.clone())
            .collect();
        if tracks.is_empty() {
            return Err(CommandError::new("unknown_album", "没有找到这张专辑"));
        }
        let origin = if self.state.page == Page::Home && album == self.state.hero_album {
            QueueOrigin::Recommendation
        } else {
            QueueOrigin::AlbumPlayback
        };
        self.queue.replace_with_origin(tracks, origin, 0);
        self.save_queue_state(true);
        self.load_current()
    }

    fn play_first(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.state.page == Page::PlaylistDetail && self.state.playlist_remote {
            return self.play_remote_playlist(self.selected_playlist.clone());
        }
        if self.state.page == Page::Library
            && self.state.library_tab == LibraryTab::Favorites
            && let Some(first) = self.favorite_items.first().cloned()
        {
            return <Backend as lilt::Commands>::play_track(self, first.id);
        }
        // On a page without a list of its own (Home, Settings, …) fall back to
        // the whole library so `lilt play-first` is always useful from the CLI.
        let indices: Vec<usize> = if self.filtered.is_empty() && !self.library.is_empty() {
            let mut all: Vec<usize> = (0..self.library.len()).collect();
            let key = self.state.sort_key.clone();
            self.sort_indices(&mut all, key);
            all
        } else {
            self.filtered.clone()
        };
        if indices.is_empty() {
            return Err(CommandError::new("empty_list", "当前列表没有可播放的歌曲"));
        }
        let tracks = indices
            .iter()
            .map(|index| self.library[*index].track.clone())
            .collect();
        let origin = match self.state.page {
            Page::Album => QueueOrigin::AlbumPlayback,
            Page::PlaylistDetail => QueueOrigin::PlaylistPlayback,
            _ => QueueOrigin::UserAdded,
        };
        self.queue.replace_with_origin(tracks, origin, 0);
        self.save_queue_state(true);
        self.load_current()
    }

    fn play_recent(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let tracks: Vec<Track> = self
            .recent_plan
            .iter()
            .map(|&i| self.library[i].track.clone())
            .collect();
        let Some(start) = tracks.iter().position(|track| track.id == id) else {
            return Err(CommandError::new("no_selection", "最近播放中没有这首歌"));
        };
        self.queue
            .replace_with_origin(tracks, QueueOrigin::UserAdded, start);
        self.save_queue_state(true);
        self.load_current()
    }

    fn play_recommendation_group(&mut self, category: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let rows = match category.as_str() {
            "recent" => self.state.recommend_recent.clone(),
            "rediscover" => self.state.recommend_rediscover.clone(),
            "favorite" => self.state.recommend_favorite.clone(),
            "explore" => self.state.recommend_explore.clone(),
            _ => Vec::new(),
        };
        let mut tracks = Vec::new();
        for row in rows {
            let Ok((_, mut indices)) = self.resolve_album(&row.id) else {
                continue;
            };
            indices.sort_by(|&a, &b| {
                let ia = &self.library[a];
                let ib = &self.library[b];
                (ia.track_no, ia.fields.title_sort.as_str())
                    .cmp(&(ib.track_no, ib.fields.title_sort.as_str()))
            });
            for index in indices {
                tracks.push(self.library[index].track.clone());
            }
        }
        if tracks.is_empty() {
            return Err(CommandError::new(
                "empty_recommendation",
                "这一组暂时没有可播放的专辑",
            ));
        }
        self.queue
            .replace_with_origin(tracks, QueueOrigin::Recommendation, 0);
        self.save_queue_state(true);
        self.load_current()
    }

    fn toggle_favorite(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if let Some(index) = self.by_id.get(&id).copied() {
            let desired = !self.favorites.contains(&id);
            let track = self.library[index].track.clone();
            if desired {
                self.favorites.insert(id.clone());
                self.persist.favorite_time.insert(id.clone(), now_secs());
            } else {
                self.favorites.remove(&id);
                self.persist.favorite_time.remove(&id);
            }
            self.persist.favorites = self.favorites.iter().cloned().collect();
            self.save_persist();
            self.state.current_favorite = self.is_favorite_for_track(&self.state.current_id);
            self.rebuild_view();
            if self.lua_enabled {
                let online_record = self.find_online_record_for_local(&id);
                if desired
                    && let Some(record) = &online_record
                    && self.is_online_favorite(&record.id)
                {
                    // The online account already likes this song. Only record
                    // the local ↔ online association and reuse its original
                    // like time; sending `favorite=true` again would bump the
                    // platform ordering or re-add it to the default folder.
                    self.persist.local_online_links.insert(
                        id.clone(),
                        LocalOnlineLink {
                            id: record.id.clone(),
                            remote_id: record.remote_id.clone(),
                            plugin_id: record.plugin_id.clone(),
                            provider: record.provider.clone(),
                            source_name: record.source_name.clone(),
                        },
                    );
                    if record.favorited_at > 0 {
                        self.persist
                            .favorite_time
                            .insert(id.clone(), record.favorited_at);
                    }
                    self.save_persist();
                    self.state.current_favorite =
                        self.is_favorite_for_track(&self.state.current_id);
                    self.rebuild_view();
                    self.state.feedback = "在线已喜欢，已建立本地关联".into();
                    return Ok(());
                }
                let outcome = if let Some(record) = online_record {
                    self.start_favorite_set(Some(id.clone()), &record, desired)
                } else {
                    self.start_local_favorite_sync(&track, &id, desired)
                };
                self.state.feedback = match outcome {
                    Ok(()) => "已更新本地喜欢，正在同步在线喜欢…".into(),
                    Err(error) => format!("已保存本地喜欢，在线同步未能启动：{}", error.message),
                };
            } else {
                self.state.feedback = "已更新本地喜欢".into();
            }
            return Ok(());
        }
        let Some(record) = self.find_online_record_by_id(&id) else {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        };
        if !self.lua_enabled {
            let message = "先在设置中启用 Lua 在线曲库后再同步在线喜欢".to_string();
            self.state.feedback = message.clone();
            return Err(CommandError::new("lua_disabled", message));
        }
        let desired = !self.is_online_favorite(&record.id);
        if let Err(error) = self.start_favorite_set(None, &record, desired) {
            let message = format!("在线喜欢同步未能启动：{}", error.message);
            self.state.feedback = message.clone();
            return Err(CommandError::new("favorite_sync_failed", message));
        }
        self.state.feedback = if desired {
            "正在同步喜欢到在线账号…".into()
        } else {
            "正在从在线账号取消喜欢…".into()
        };
        Ok(())
    }

    fn open_source_detail(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.open_source_detail_panel(&id)
    }

    fn close_source_detail(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.source_detail_open = false;
        self.state.source_detail_title.clear();
        self.state.source_detail_origin.clear();
        self.state.source_detail_local.clear();
        self.state.source_detail_online.clear();
        Ok(())
    }

    fn start_qr_login(&mut self) -> Result<(), CommandError> {
        self.qr_auto_refreshes = 0;
        self.qr_last_auto_refresh = None;
        self.start_qr_login_internal()
    }

    fn cancel_qr_login(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.cancel_qr_login_state();
        Ok(())
    }

    fn open_album(&mut self, album: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        match self.resolve_album(&album) {
            Ok((album_id, _)) => {
                if self.online_album_failed && self.online_album_requested == album_id {
                    self.online_album_requested.clear();
                }
                self.selected_album = album_id;
                self.online_album_info = None;
                self.navigate(Page::Album);
                self.page = 0;
                self.rebuild_view();
                if self.state.detail_title.is_empty() {
                    return Err(CommandError::new("unknown_album", "没有找到这张专辑"));
                }
                Ok(())
            }
            Err(local_error) => {
                // An online album card from the artist page carries its
                // composite id. Online album songs are fetched in the
                // background by `build_album_detail`.
                if let Some(online) = self
                    .artist_online_albums
                    .iter()
                    .find(|candidate| candidate.id == album)
                    .cloned()
                {
                    if self.online_album_failed && self.online_album_requested == online.id {
                        self.online_album_requested.clear();
                    }
                    self.selected_album = online.id.clone();
                    self.online_album_info = Some(online);
                    self.navigate(Page::Album);
                    self.page = 0;
                    self.rebuild_view();
                    return Ok(());
                }
                // A currently playing online track only carries its album
                // title. Open the album page immediately and resolve the
                // remote album through the gateway that supplied the song.
                if self.state.current_online
                    && let Some(info) = self.online_track_cache.get(&self.state.current_id).cloned()
                    && !info.song.album.trim().is_empty()
                    && lilt_domain::normalize(&info.song.album) == lilt_domain::normalize(&album)
                {
                    let placeholder_id =
                        format!("{}:album-search:{}", info.song.plugin_id, info.song.album);
                    if self.online_album_failed && self.online_album_requested == placeholder_id {
                        self.online_album_requested.clear();
                    }
                    self.selected_album = placeholder_id.clone();
                    self.online_album_info = Some(OnlineArtistAlbum {
                        id: placeholder_id,
                        remote_id: String::new(),
                        plugin_id: info.song.plugin_id.clone(),
                        source_name: info.source_name.clone(),
                        title: info.song.album.clone(),
                        artist: info.song.artist.clone(),
                        song_count: 0,
                        cover_url: info.song.cover_url.clone(),
                        cover_path: None,
                    });
                    self.navigate(Page::Album);
                    self.page = 0;
                    self.rebuild_view();
                    return Ok(());
                }
                Err(local_error)
            }
        }
    }

    fn open_artist(&mut self, artist: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let artist = artist.trim().to_string();
        if artist.is_empty() {
            return Err(CommandError::new("unknown_artist", "没有找到这位艺术家"));
        }
        if self.artist_online_failed && self.artist_online_requested == artist {
            self.artist_online_requested.clear();
        }
        self.selected_artist = artist;
        self.navigate(Page::Artist);
        self.page = 0;
        self.rebuild_view();
        if self.state.artist_name.is_empty() {
            return Err(CommandError::new("unknown_artist", "没有找到这位艺术家"));
        }
        Ok(())
    }

    fn create_playlist(&mut self, name: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(CommandError::new("playlist_name_empty", "歌单名称不能为空"));
        }
        self.persist.next_playlist_id = self.persist.next_playlist_id.max(1);
        let id = format!("p{}", self.persist.next_playlist_id);
        self.persist.next_playlist_id += 1;
        self.persist.playlists.push(PlaylistRecord {
            id,
            name: name.clone(),
            description: String::new(),
            tracks: Vec::new(),
            created_at: now_secs(),
        });
        self.save_persist();
        self.state.feedback = format!("已创建歌单：{name}");
        self.navigate(Page::Playlists);
        self.rebuild_view();
        Ok(())
    }

    fn open_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.selected_playlist = id.clone();
        self.navigate(Page::PlaylistDetail);
        self.page = 0;
        self.rebuild_view();
        if self.state.playlist_id.is_empty() {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        }
        if self.state.playlist_remote {
            self.maybe_start_remote_playlist_refresh(&id);
            self.rebuild_view();
        }
        Ok(())
    }

    fn sync_remote_playlists(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            return Err(CommandError::new(
                "lua_disabled",
                "先在设置中启用 Lua 插件，再同步远程歌单",
            ));
        }
        let gateways = self.remote_playlist_gateways();
        if gateways.is_empty() {
            self.state.remote_playlists_status = "没有支持远程歌单的 Lua 插件".into();
            self.rebuild_view();
            return Ok(());
        }
        if !self.remote_playlists_sync_pending {
            self.remote_playlists_sync_last = None;
            self.start_remote_playlists_sync();
        }
        self.rebuild_view();
        Ok(())
    }

    fn toggle_remote_playlist_source(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(has_playlists) = self
            .state
            .remote_playlist_sources
            .iter()
            .find(|source| source.id == id)
            .map(|source| source.has_playlists)
        else {
            return Err(CommandError::new(
                "unknown_remote_playlist_source",
                "没有找到这个远程歌单来源",
            ));
        };
        if !has_playlists {
            return Ok(());
        }
        if let Some(index) = self
            .persist
            .collapsed_remote_playlist_sources
            .iter()
            .position(|source_id| source_id == &id)
        {
            self.persist.collapsed_remote_playlist_sources.remove(index);
        } else {
            self.persist.collapsed_remote_playlist_sources.push(id);
        }
        self.save_persist();
        self.rebuild_view();
        Ok(())
    }

    fn refresh_remote_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self
            .persist
            .remote_playlists
            .iter()
            .any(|playlist| playlist.id == id)
        {
            return Err(CommandError::new(
                "unknown_playlist",
                "没有找到这个远程歌单",
            ));
        }
        if !self.lua_enabled {
            self.set_remote_playlist_status(&id, "启用 Lua 插件后才能刷新远程歌单曲目");
            self.rebuild_view();
            return Err(CommandError::new(
                "lua_disabled",
                "启用 Lua 插件后才能刷新远程歌单曲目",
            ));
        }
        self.start_remote_playlist_refresh(&id);
        self.rebuild_view();
        Ok(())
    }

    fn play_remote_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.queue_remote_playlist(&id)?;
        self.load_current()
    }

    fn rename_playlist(&mut self, id: String, name: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(CommandError::new("playlist_name_empty", "歌单名称不能为空"));
        }
        let Some(record) = self
            .persist
            .playlists
            .iter_mut()
            .find(|record| record.id == id)
        else {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        };
        record.name = name.clone();
        self.save_persist();
        self.state.feedback = format!("歌单已重命名为：{name}");
        self.rebuild_view();
        Ok(())
    }

    fn delete_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let before = self.persist.playlists.len();
        self.persist.playlists.retain(|record| record.id != id);
        if self.persist.playlists.len() == before {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        }
        if self.selected_playlist == id {
            self.selected_playlist.clear();
        }
        self.save_persist();
        self.navigate_back(Page::Playlists);
        self.state.feedback = "歌单已删除".into();
        self.rebuild_view();
        Ok(())
    }

    fn play_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(record) = self
            .persist
            .playlists
            .iter()
            .find(|record| record.id == id)
            .cloned()
        else {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        };
        let tracks: Vec<Track> = record
            .tracks
            .iter()
            .filter_map(|track_id| self.by_id.get(track_id))
            .map(|&index| self.library[index].track.clone())
            .collect();
        if tracks.is_empty() {
            return Err(CommandError::new(
                "playlist_empty",
                "歌单里还没有可播放的歌曲",
            ));
        }
        self.queue
            .replace_with_origin(tracks, QueueOrigin::PlaylistPlayback, 0);
        self.save_queue_state(true);
        self.load_current()
    }

    fn add_current_to_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(track_id) = self.queue.current().map(|track| track.id.clone()) else {
            return Err(CommandError::new("nothing_current", "还没有正在播放的歌曲"));
        };
        if !self.by_id.contains_key(&track_id) {
            return Err(CommandError::new(
                "track_not_in_library",
                "在线歌曲暂不能加入本地歌单",
            ));
        }
        let Some(record) = self
            .persist
            .playlists
            .iter_mut()
            .find(|record| record.id == id)
        else {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        };
        if record.tracks.contains(&track_id) {
            self.state.feedback = "这首歌已经在歌单里了".into();
            self.state.playlist_add_tick = self.state.playlist_add_tick.saturating_add(1);
            return Ok(());
        }
        record.tracks.push(track_id);
        self.save_persist();
        self.state.feedback = "已把当前歌曲加入歌单".into();
        self.state.playlist_add_tick = self.state.playlist_add_tick.saturating_add(1);
        self.rebuild_view();
        Ok(())
    }

    fn add_track_to_playlist(&mut self, id: String, track_id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.by_id.contains_key(&track_id) {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        }
        let message = {
            let Some(record) = self
                .persist
                .playlists
                .iter_mut()
                .find(|record| record.id == id)
            else {
                return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
            };
            if record.tracks.contains(&track_id) {
                "这首歌已经在歌单里了"
            } else {
                record.tracks.push(track_id);
                "已加入歌单"
            }
        };
        self.save_persist();
        self.state.feedback = message.into();
        self.state.playlist_add_tick = self.state.playlist_add_tick.saturating_add(1);
        self.rebuild_view();
        Ok(())
    }

    fn remove_from_playlist(&mut self, id: String, track_id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(record) = self
            .persist
            .playlists
            .iter_mut()
            .find(|record| record.id == id)
        else {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        };
        record.tracks.retain(|item| item != &track_id);
        self.save_persist();
        self.state.feedback = "已从歌单移除这首歌".into();
        self.rebuild_view();
        Ok(())
    }

    fn move_playlist_track(
        &mut self,
        id: String,
        track_id: String,
        delta: i64,
    ) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(record) = self
            .persist
            .playlists
            .iter_mut()
            .find(|record| record.id == id)
        else {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        };
        let Some(position) = record.tracks.iter().position(|item| item == &track_id) else {
            return Ok(());
        };
        let target = position as i64 + delta;
        if target < 0 || target as usize >= record.tracks.len() {
            return Ok(());
        }
        record.tracks.swap(position, target as usize);
        self.save_persist();
        self.rebuild_view();
        Ok(())
    }

    fn sort_queue(&mut self, key: SortKey) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue.items().is_empty() {
            return Ok(());
        }
        let current = self.queue.current_index();
        let mut tagged: Vec<(usize, Track, QueueOrigin)> = self
            .queue
            .items()
            .iter()
            .cloned()
            .zip(self.queue.origins().iter().copied())
            .enumerate()
            .map(|(index, (track, origin))| (index, track, origin))
            .collect();
        match key {
            SortKey::Title => tagged.sort_by(|(_, a, _), (_, b, _)| {
                let fa = search_fields(&a.title, &a.artist, &a.album);
                let fb = search_fields(&b.title, &b.artist, &b.album);
                sort_rank(&a.title)
                    .cmp(&sort_rank(&b.title))
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort))
                    .then_with(|| fa.artist_sort.cmp(&fb.artist_sort))
            }),
            SortKey::Artist => tagged.sort_by(|(_, a, _), (_, b, _)| {
                let fa = search_fields(&a.title, &a.artist, &a.album);
                let fb = search_fields(&b.title, &b.artist, &b.album);
                sort_rank(a.display_artist())
                    .cmp(&sort_rank(b.display_artist()))
                    .then_with(|| fa.artist_sort.cmp(&fb.artist_sort))
                    .then_with(|| fa.title_sort.cmp(&fb.title_sort))
            }),
            SortKey::Added => {
                tagged.sort_by_key(|(_, a, _)| std::cmp::Reverse(self.added_at(&a.id)));
            }
            SortKey::FavoriteTime => tagged.sort_by(|(_, a, _), (_, b, _)| {
                self.favorite_time(&b.id).cmp(&self.favorite_time(&a.id))
            }),
        }
        let start = current
            .and_then(|current| tagged.iter().position(|(index, _, _)| *index == current))
            .unwrap_or(0);
        let mut items = Vec::with_capacity(tagged.len());
        let mut origins = Vec::with_capacity(tagged.len());
        for (_, track, origin) in tagged {
            items.push(track);
            origins.push(origin);
        }
        self.queue.replace_with_origins(items, origins, start);
        self.save_queue_state(true);
        self.queue_page = start / QUEUE_PAGE_SIZE;
        self.refresh_queue_rows();
        Ok(())
    }

    fn play_queue_at(&mut self, position: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if position < 0 || position as usize >= self.queue.len() {
            return Err(CommandError::new("no_selection", "播放队列中没有这个位置"));
        }
        self.queue.play_index(position as usize);
        self.save_queue_state(true);
        self.load_current()
    }

    fn remove_queue_at(&mut self, position: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if position < 0 || position as usize >= self.queue.len() {
            return Ok(());
        }
        let index = position as usize;
        let current = self.queue.current_index();
        let was_playing = self.state.playing;
        let mut items = self.queue.items().to_vec();
        let mut origins = self.queue.origins().to_vec();
        if items.len() == 1 {
            self.queue.replace_with_origins(Vec::new(), Vec::new(), 0);
            self.queue.stop();
            if let Some(audio) = &self.audio {
                let _ = audio.stop();
            }
            self.bump_lyric_lookup_generation();
            self.cancel_active_online_stream();
            self.current_audio_path = None;
            self.online_play_generation = self.online_play_generation.wrapping_add(1);
            self.state.has_current = false;
            self.state.playing = false;
            self.save_queue_state(true);
            self.refresh_queue_rows();
            return Ok(());
        }
        items.remove(index);
        origins.remove(index);
        match current {
            Some(current) if index == current => {
                if index < items.len() {
                    self.queue.replace_with_origins(items, origins, index);
                    self.save_queue_state(true);
                    self.load_current_with_playback(was_playing)?;
                } else {
                    // Removing the last (playing or paused) item leaves no next
                    // track; stop instead of jumping back to the previous one.
                    self.queue.replace_with_origins(items, origins, current);
                    self.queue.stop();
                    if let Some(audio) = &self.audio {
                        let _ = audio.stop();
                    }
                    self.bump_lyric_lookup_generation();
                    self.cancel_active_online_stream();
                    self.current_audio_path = None;
                    self.online_play_generation = self.online_play_generation.wrapping_add(1);
                    self.state.has_current = false;
                    self.state.playing = false;
                    self.save_queue_state(true);
                    self.refresh_queue_rows();
                }
            }
            Some(current) => {
                let new_current = if index < current {
                    current - 1
                } else {
                    current
                };
                self.queue.replace_with_origins(items, origins, new_current);
                self.save_queue_state(true);
                self.refresh_queue_rows();
            }
            None => {
                let len = items.len();
                self.queue.replace_with_origins(items, origins, len);
                self.queue.stop();
                self.save_queue_state(true);
                self.refresh_queue_rows();
            }
        }
        Ok(())
    }

    fn move_queue_at(&mut self, position: i64, delta: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if position < 0 || position as usize >= self.queue.len() {
            return Ok(());
        }
        let index = position as usize;
        let target = index as i64 + delta;
        if target < 0 || target as usize >= self.queue.len() {
            return Ok(());
        }
        let current = self.queue.current_index();
        let target = target as usize;
        let mut items = self.queue.items().to_vec();
        let mut origins = self.queue.origins().to_vec();
        items.swap(index, target);
        origins.swap(index, target);
        let start = match current {
            Some(current) if current == index => target,
            Some(current) if current == target => index,
            Some(current) => current,
            None => items.len(),
        };
        self.queue.replace_with_origins(items, origins, start);
        self.save_queue_state(true);
        self.refresh_queue_rows();
        Ok(())
    }

    fn reorder_queue(&mut self, from: i64, to: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let len = self.queue.len();
        if from < 0 || to < 0 || from as usize >= len || to as usize >= len || from == to {
            return Ok(());
        }
        let current = self.queue.current_index();
        let mut tagged: Vec<(usize, Track, QueueOrigin)> = self
            .queue
            .items()
            .iter()
            .cloned()
            .zip(self.queue.origins().iter().copied())
            .enumerate()
            .map(|(index, (track, origin))| (index, track, origin))
            .collect();
        let item = tagged.remove(from as usize);
        tagged.insert(to as usize, item);
        let start = current.and_then(|current| {
            tagged
                .iter()
                .position(|(original, _, _)| *original == current)
        });
        let mut items = Vec::with_capacity(tagged.len());
        let mut origins = Vec::with_capacity(tagged.len());
        for (_, track, origin) in tagged {
            items.push(track);
            origins.push(origin);
        }
        self.queue
            .replace_with_origins(items, origins, start.unwrap_or(len.max(1)));
        if start.is_none() {
            self.queue.stop();
        }
        self.save_queue_state(true);
        self.refresh_queue_rows();
        Ok(())
    }

    fn reorder_queue_page(&mut self, from: i64, to: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let offset = (self.queue_page * QUEUE_PAGE_SIZE) as i64;
        let from = from + offset;
        let to = to + offset;
        <Backend as lilt::Commands>::reorder_queue(self, from, to)
    }

    fn queue_previous_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue_page > 0 {
            self.queue_page -= 1;
            self.refresh_queue_rows();
        }
        Ok(())
    }

    fn queue_next_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let pages = self.queue.len().div_ceil(QUEUE_PAGE_SIZE).max(1);
        if self.queue_page + 1 < pages {
            self.queue_page += 1;
            self.refresh_queue_rows();
        }
        Ok(())
    }

    fn reorder_playlist(&mut self, id: String, from: i64, to: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        {
            let Some(record) = self
                .persist
                .playlists
                .iter_mut()
                .find(|record| record.id == id)
            else {
                return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
            };
            let len = record.tracks.len();
            if from < 0 || to < 0 || from as usize >= len || to as usize >= len || from == to {
                return Ok(());
            }
            let item = record.tracks.remove(from as usize);
            record.tracks.insert(to as usize, item);
        }
        self.save_persist();
        self.rebuild_view();
        Ok(())
    }

    fn toggle_pause(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.state.has_current {
            return Err(CommandError::new("nothing_playing", "还没有正在播放的歌曲"));
        }
        let Some(audio) = &self.audio else {
            return Err(CommandError::new(
                "no_audio",
                self.audio_error
                    .clone()
                    .unwrap_or_else(|| "没有音频输出".into()),
            ));
        };
        let paused = !audio.snapshot().paused;
        audio
            .set_paused(paused)
            .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        self.state.playing = !paused;
        let position = self.publish_progress();
        self.sync_lyrics_forced(position);
        Ok(())
    }

    fn next_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue.next_index(false).is_some() {
            self.save_queue_state(true);
            self.load_current()?;
        }
        Ok(())
    }

    fn previous_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue.previous_index().is_some() {
            self.save_queue_state(true);
            self.load_current()?;
        }
        Ok(())
    }

    fn cycle_mode(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mode: PlayMode = self.queue.cycle_mode();
        self.state.mode_label = mode.label().into();
        self.state.play_mode = match mode {
            PlayMode::Sequence => PlaybackMode::Sequence,
            PlayMode::RepeatAll => PlaybackMode::RepeatAll,
            PlayMode::RepeatOne => PlaybackMode::RepeatOne,
            PlayMode::Shuffle => PlaybackMode::Shuffle,
        };
        self.save_queue_state(false);
        Ok(())
    }

    fn set_play_mode(&mut self, mode: PlaybackMode) -> Result<(), CommandError> {
        self.ensure_initialized();
        let target = match mode {
            PlaybackMode::Sequence => PlayMode::Sequence,
            PlaybackMode::RepeatAll => PlayMode::RepeatAll,
            PlaybackMode::RepeatOne => PlayMode::RepeatOne,
            PlaybackMode::Shuffle => PlayMode::Shuffle,
        };
        if self.queue.mode() != target {
            self.queue.set_mode(target);
            self.save_queue_state(false);
        }
        let mode = self.queue.mode();
        self.state.mode_label = mode.label().into();
        self.state.play_mode = match mode {
            PlayMode::Sequence => PlaybackMode::Sequence,
            PlayMode::RepeatAll => PlaybackMode::RepeatAll,
            PlayMode::RepeatOne => PlaybackMode::RepeatOne,
            PlayMode::Shuffle => PlaybackMode::Shuffle,
        };
        Ok(())
    }

    fn preview_seek(&mut self, permille: f64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.current_duration_ms == 0 {
            return Ok(());
        }
        let permille = permille.round().clamp(0.0, 1000.0) as i64;
        if self.state.seek_preview_active {
            self.apply_seek_preview(permille);
            return Ok(());
        }
        let current = self.state.progress.clamp(0, 1000);
        if (permille - current).abs() <= 40 {
            self.seek_preview_candidate = None;
            return Ok(());
        }
        // Watch() also fires once on mount with the draft's previous value.
        // A single differing sample is only a candidate; real drags send
        // several samples, while the periodic sync clears the candidate.
        let now = Instant::now();
        if let Some((first_at, _)) = self.seek_preview_candidate
            && now.duration_since(first_at) <= Duration::from_millis(500)
        {
            self.seek_preview_candidate = None;
            self.state.seek_preview_active = true;
            self.apply_seek_preview(permille);
        } else {
            self.seek_preview_candidate = Some((now, permille));
        }
        Ok(())
    }

    fn seek_from_bar(&mut self, permille: f64) -> Result<(), CommandError> {
        self.seek(permille.round() as i64)
    }

    fn seek(&mut self, permille: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(audio) = &self.audio else {
            return Err(CommandError::new(
                "no_audio",
                self.audio_error
                    .clone()
                    .unwrap_or_else(|| "没有音频输出".into()),
            ));
        };
        if !self.state.has_current || self.current_duration_ms == 0 {
            return Err(CommandError::new("nothing_playing", "还没有正在播放的歌曲"));
        }
        self.state.seek_preview_active = false;
        self.seek_preview_candidate = None;
        self.state.seek_preview_label.clear();
        let permille = permille.clamp(0, 1000) as u64;
        let target = self.current_duration_ms as i128 * permille as i128 / 1000;
        let target = target as u64;
        audio
            .seek(target)
            .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        self.base_position_ms = target;
        self.state.progress = permille as i64;
        self.state.seek_position = permille as f64;
        self.state.position_label = format_duration(target);
        self.update_seek_visuals(permille as i64, false);
        self.sync_lyrics_forced(target);
        self.center_current_lyric();
        Ok(())
    }

    fn set_lyrics_browsing(&mut self, browsing: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        if browsing {
            self.lyric_follow_paused = true;
            self.lyric_follow_resume_at = None;
        } else if self.lyric_follow_paused {
            self.lyric_follow_resume_at = Some(Instant::now() + Self::LYRIC_FOLLOW_RESUME_DELAY);
        }
        Ok(())
    }

    fn follow_lyrics(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.center_current_lyric();
        Ok(())
    }

    fn set_volume(&mut self, percent: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let percent = percent.clamp(0, 100);
        self.volume = percent as f32 / 100.0;
        self.state.volume = percent;
        if let Some(audio) = &self.audio {
            audio
                .set_volume(self.volume)
                .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        }
        if self.persist.volume != Some(percent) {
            self.persist.volume = Some(percent);
            self.save_persist();
        }
        Ok(())
    }

    fn set_lua(&mut self, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.lua_enabled = enabled;
        self.state.lua_enabled = enabled;
        self.bump_lyric_lookup_generation();
        let _ = fs::create_dir_all(data_dir());
        let _ = fs::write(lua_setting_path(), if enabled { b"1" } else { b"0" });
        if enabled {
            self.scan_plugins();
            self.hydrate_local_online_covers();
        } else {
            self.state.plugins.clear();
            self.state.has_plugins = false;
            self.plugin_runtimes.clear();
            self.stop_streaming_current_before_cancel();
            self.cancel_active_online_stream();
            self.online_play_generation = self.online_play_generation.wrapping_add(1);
            self.cancel_qr_login_state();
            self.clear_online_results();
            self.clear_online_account();
            self.refresh_online_provider_name();
            self.state.plugin_consent_pending = false;
            self.state.lua_status = "Lua 插件已关闭；打开开关后列出本地插件。".into();
            self.invalidate_lyrics_lookup_state("Lua 插件已关闭，无法继续查找歌词。");
            self.hide_online_local_media();
        }
        self.rebuild_view();
        Ok(())
    }

    fn reload_plugins(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.lua_enabled {
            self.state.lua_status = "Lua 插件已关闭；打开开关后再重新加载。".into();
            return Ok(());
        }
        self.scan_plugins();
        if self.plugin_runtimes.is_empty() {
            self.hide_online_local_media();
        } else {
            self.hydrate_local_online_covers();
        }
        self.rebuild_view();
        Ok(())
    }

    fn set_plugin_enabled(&mut self, id: String, enabled: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err(CommandError::new("plugin_id_missing", "缺少插件 ID"));
        }
        let mut changed = false;
        if enabled {
            if let Some(index) = self
                .persist
                .disabled_plugins
                .iter()
                .position(|item| item == &id)
            {
                self.persist.disabled_plugins.remove(index);
                changed = true;
            }
        } else if !self.persist.disabled_plugins.contains(&id) {
            self.persist.disabled_plugins.push(id.clone());
            self.persist.disabled_plugins.sort();
            changed = true;
        }
        if changed {
            self.save_persist();
        }
        self.state.lua_console_output = if enabled {
            format!("已启用 {id}。")
        } else {
            format!("已禁用 {id}。")
        };
        if self.lua_enabled {
            self.scan_plugins();
        }
        self.rebuild_view();
        Ok(())
    }

    fn uninstall_plugin(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err(CommandError::new("plugin_id_missing", "缺少插件 ID"));
        }
        if id.contains(['/', '\\']) || id == "." || id == ".." || id.contains("..") {
            return Err(CommandError::new("plugin_id_invalid", "插件 ID 不合法"));
        }
        if self.store_pending {
            self.state.plugin_note = "插件商店任务正在进行中，请稍候再卸载。".into();
            return Err(CommandError::new(
                "plugin_busy",
                "插件商店任务正在进行中，请稍候再卸载",
            ));
        }
        let root = plugins_dir();
        let folders = plugin_folders_for(&root, &id);
        if folders.is_empty() {
            self.state.plugin_note = format!("未找到插件 {id}，可能已经卸载。");
            return Err(CommandError::new("plugin_missing", "未找到这个插件"));
        }
        let name = self
            .state
            .plugins
            .iter()
            .find(|row| row.id == id)
            .map(|row| row.name.clone())
            .unwrap_or_else(|| id.clone());
        self.plugin_runtimes.clear();
        self.plugin_provider_info.clear();
        for folder in &folders {
            if let Err(error) = fs::remove_dir_all(folder) {
                let message = format!("无法删除插件文件 {}：{error}", folder.display());
                if self.lua_enabled {
                    self.scan_plugins();
                }
                self.state.plugin_note = format!("卸载 {name} 失败：{message}");
                return Err(CommandError::new("plugin_uninstall_failed", message));
            }
        }
        if safe_plugin_data_component(&id) {
            let data = data_dir().join("plugin_data").join(&id);
            if data.is_dir() {
                let _ = fs::remove_dir_all(&data);
            }
        }
        let mut changed = false;
        let before = self.persist.disabled_plugins.len();
        self.persist.disabled_plugins.retain(|item| item != &id);
        if self.persist.disabled_plugins.len() != before {
            changed = true;
        }
        if self.persist.plugin_network_grants.remove(&id).is_some() {
            changed = true;
        }
        if changed {
            self.save_persist();
        }
        self.stop_streaming_current_before_cancel();
        self.cancel_active_online_stream();
        self.online_play_generation = self.online_play_generation.wrapping_add(1);
        if self.lua_enabled {
            self.scan_plugins();
        }
        self.refresh_store_rows();
        self.state.plugin_note = format!("已卸载插件 {name}（{id}），并清除其插件数据。");
        self.rebuild_view();
        Ok(())
    }

    fn set_plugin_consent_allow(&mut self, allow: bool) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.state.plugin_consent_pending {
            self.state.plugin_consent_allow = allow;
        }
        Ok(())
    }

    fn confirm_plugin_consent(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.state.plugin_consent_pending {
            return Ok(());
        }
        let id = self.state.plugin_consent_id.clone();
        let allow = self.state.plugin_consent_allow;
        self.persist.plugin_network_grants.insert(id, allow);
        self.save_persist();
        self.state.plugin_consent_pending = false;
        if self.lua_enabled {
            self.scan_plugins();
        }
        self.rebuild_view();
        Ok(())
    }

    fn open_plugin_consent(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(info) = self.plugin_network_info.get(&id).cloned() else {
            return Ok(());
        };
        let name = self
            .state
            .plugins
            .iter()
            .find(|row| row.id == id)
            .map(|row| row.name.clone())
            .unwrap_or_else(|| id.clone());
        self.state.plugin_consent_pending = true;
        self.state.plugin_consent_id = id.clone();
        self.state.plugin_consent_name = name;
        self.state.plugin_consent_meta = info.meta;
        self.state.plugin_consent_hosts = info
            .hosts
            .iter()
            .map(|host| format!("• {host}"))
            .collect::<Vec<_>>()
            .join("\n");
        self.state.plugin_consent_storage = info.storage;
        self.state.plugin_consent_allow = self
            .persist
            .plugin_network_grants
            .get(&id)
            .copied()
            .unwrap_or(true);
        Ok(())
    }

    fn refresh_plugin_store(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.start_plugin_store_refresh(StoreRefreshReason::Store, true)
    }

    fn install_store_plugin(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err(CommandError::new("plugin_id_missing", "缺少插件 ID"));
        }
        if self.store_pending {
            self.state.plugin_store_status = "插件商店任务正在进行中，请稍候…".into();
            return Ok(());
        }
        let Some(entry) = self
            .store_entries
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
        else {
            self.state.plugin_store_status = "商店列表中没有这个插件，请先刷新插件商店。".into();
            return Err(CommandError::new(
                "plugin_store_missing",
                "插件商店列表中没有这个插件，请先刷新插件商店。",
            ));
        };
        self.store_pending = true;
        self.state.plugin_store_busy = true;
        self.state.plugin_store_status = format!("正在安装 {} v{}…", entry.name, entry.version);
        let tx = self.store_tx.clone();
        let wake = self.wake.clone();
        let entry_id = entry.id.clone();
        let spawned = thread::Builder::new()
            .name("lilt-plugin-install".into())
            .spawn(move || {
                let result = install_store_entry(&entry);
                let _ = tx.send(StoreTaskResult::Installed {
                    id: entry_id,
                    result,
                });
                if let Some(wake) = wake {
                    wake();
                }
            });
        match spawned {
            Ok(_) => Ok(()),
            Err(error) => {
                self.store_pending = false;
                self.state.plugin_store_busy = false;
                self.state.plugin_store_status = format!("安装失败：无法启动后台任务（{error}）");
                Err(CommandError::new("plugin_store_failed", error.to_string()))
            }
        }
    }

    fn run_lua_console(&mut self, code: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.lua_console_note.clear();
        if code.len() > 64 * 1024 {
            self.state.lua_console_tab = ConsoleTab::Output;
            self.state.lua_console_note = "控制台输入超过 64 KiB 上限。".into();
            return Ok(());
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            self.state.lua_console_note = "请输入 Lua 代码，或输入 /help 查看指令。".into();
            return Ok(());
        }
        if let Some(command) = trimmed.strip_prefix('/') {
            let name = command
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match name.as_str() {
                "help" => {
                    self.state.lua_console_tab = ConsoleTab::Output;
                    self.state.lua_console_output = console_help_text().to_string();
                }
                "clear" => {
                    match self.state.lua_console_tab {
                        ConsoleTab::Logs => self.state.lua_console_logs.clear(),
                        ConsoleTab::Output => self.state.lua_console_output.clear(),
                    }
                    self.state.lua_console_note = "已清空。".into();
                }
                "logs" => {
                    self.state.lua_console_tab = ConsoleTab::Logs;
                    self.drain_plugin_logs();
                }
                other => {
                    self.state.lua_console_tab = ConsoleTab::Output;
                    self.state.lua_console_output =
                        format!("未知指令：/{other}。输入 /help 查看可用指令。");
                }
            }
            return Ok(());
        }
        if !self.lua_enabled {
            self.state.lua_console_tab = ConsoleTab::Output;
            self.state.lua_console_output = "Lua 插件已关闭；先启用 Lua 插件。".into();
            return Ok(());
        }
        let Some(runtime) = self.plugin_runtimes.first_mut() else {
            self.state.lua_console_tab = ConsoleTab::Output;
            self.state.lua_console_output = "没有已启用的插件可供控制台使用。".into();
            return Ok(());
        };
        let plugin_id = runtime.manifest().id.clone();
        let output = match runtime.eval_console(&code) {
            Ok(text) if text.trim().is_empty() => "（无输出）".to_string(),
            Ok(text) => text,
            Err(error) => format!("错误：{error}"),
        };
        let logs = runtime.take_logs();
        self.state.lua_console_tab = ConsoleTab::Output;
        self.state.lua_console_output = format!("[{plugin_id}] {output}");
        if !logs.is_empty() {
            append_console_logs(
                &mut self.state.lua_console_logs,
                &format_plugin_logs(&plugin_id, logs),
            );
        }
        Ok(())
    }

    fn set_lua_console_tab(&mut self, tab: ConsoleTab) -> Result<(), CommandError> {
        self.ensure_initialized();
        let logs = tab == ConsoleTab::Logs;
        self.state.lua_console_tab = tab;
        self.state.lua_console_note.clear();
        if logs {
            self.drain_plugin_logs();
        }
        Ok(())
    }

    fn refresh_lua_logs(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.lua_console_tab = ConsoleTab::Logs;
        self.drain_plugin_logs();
        self.state.lua_console_note = if self.plugin_runtimes.is_empty() {
            "没有已启用的插件可供日志使用。".into()
        } else {
            "日志已刷新。".into()
        };
        Ok(())
    }

    fn copy_lua_console(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let text = match self.state.lua_console_tab {
            ConsoleTab::Logs => self.state.lua_console_logs.clone(),
            ConsoleTab::Output => self.state.lua_console_output.clone(),
        };
        if text.trim().is_empty() {
            self.state.lua_console_note = "没有可复制的内容。".into();
            return Ok(());
        }
        match bern::platform::copy_text(&text) {
            Ok(()) => {
                self.state.lua_console_note = format!("已复制 {} 个字符。", text.chars().count());
            }
            Err(error) => {
                self.state.lua_console_note = format!("复制失败：{}", error.message);
            }
        }
        Ok(())
    }

    fn clear_lua_console(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        match self.state.lua_console_tab {
            ConsoleTab::Logs => {
                self.state.lua_console_logs.clear();
                self.state.lua_console_note = "已清空插件日志。".into();
            }
            ConsoleTab::Output => {
                self.state.lua_console_output.clear();
                self.state.lua_console_note = "已清空控制台输出。".into();
            }
        }
        Ok(())
    }

    fn search_online(&mut self, query: String) -> Result<(), CommandError> {
        Backend::search_online(self, query)
    }

    fn play_online_track(&mut self, id: String) -> Result<(), CommandError> {
        Backend::play_online_track(self, id)
    }

    fn download_current(&mut self) -> Result<(), CommandError> {
        Backend::download_current(self)
    }

    fn online_login(&mut self, cookie: String) -> Result<(), CommandError> {
        Backend::online_login(self, cookie)
    }

    fn select_online_gateway(&mut self, id: String) -> Result<(), CommandError> {
        Backend::select_online_gateway(self, id)
    }

    fn online_logout(&mut self) -> Result<(), CommandError> {
        Backend::online_logout(self)
    }

    fn refresh_online_session(&mut self) -> Result<(), CommandError> {
        Backend::refresh_online_session(self)
    }
}

// ---------------------------------------------------------------------------
// Scanning: tags, artwork cache and local lyrics
// ---------------------------------------------------------------------------

fn index_scanned(item: ScannedTrack) -> IndexedTrack {
    let fields = search_fields(&item.track.title, &item.track.artist, &item.track.album);
    IndexedTrack {
        track: item.track,
        fields,
        cover: item.cover,
        online_cover: None,
        lyrics: item.lyrics,
        lyric_source: item.lyric_source,
        meta: item.meta,
        track_no: item.track_no,
        year: item.year,
        album_artist: item.album_artist,
        content_hash: item.content_hash,
        file_size: item.file_size,
    }
}

fn same_track_path(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    cfg!(windows) && a.eq_ignore_ascii_case(b)
}

fn is_saf_url(value: &str) -> bool {
    value.trim_start().starts_with("content://")
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode_text(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_digit(bytes[index + 1]), hex_digit(bytes[index + 2]))
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Short display text for `folder`: SAF tree/document URIs show their decoded
/// document path rather than the raw percent-encoded grant.
fn folder_label(folder: &str) -> String {
    let trimmed = folder.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(rest) = trimmed.strip_prefix("content://") {
        let last = rest.rsplit('/').next().unwrap_or(rest);
        let decoded = percent_decode_text(last);
        return decoded
            .split_once(':')
            .map(|(_, path)| path.to_string())
            .unwrap_or(decoded);
    }
    trimmed.to_string()
}

fn scanned_placeholder(id: &str, fallback_title: &str, ext: &str) -> ScannedTrack {
    ScannedTrack {
        track: Track {
            id: id.to_string(),
            title: fallback_title.to_string(),
            artist: String::new(),
            album: String::new(),
            duration_ms: 0,
            origin: TrackOrigin::Local {
                path: id.to_string(),
            },
        },
        cover: None,
        lyrics: Vec::new(),
        lyric_source: String::new(),
        meta: ext.to_ascii_uppercase(),
        track_no: 0,
        year: None,
        album_artist: String::new(),
        content_hash: String::new(),
        file_size: 0,
    }
}

fn fill_scanned(
    scanned: &mut ScannedTrack,
    tagged: lofty::file::TaggedFile,
    ext: &str,
    sidecar: Option<Vec<LyricEntry>>,
) {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;

    let properties = tagged.properties();
    let duration_ms = properties.duration().as_millis() as u64;
    let mut meta_parts = vec![ext.to_ascii_uppercase()];
    if let Some(rate) = properties.sample_rate()
        && rate > 0
    {
        meta_parts.push(format!("{:.1} kHz", rate as f64 / 1000.0));
    }
    if let Some(depth) = properties.bit_depth()
        && depth > 0
    {
        meta_parts.push(format!("{depth} bit"));
    }
    scanned.meta = meta_parts.join(" · ");
    scanned.track.duration_ms = duration_ms;
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        if let Some(title) = tag.title()
            && !title.trim().is_empty()
        {
            scanned.track.title = title.into_owned();
        }
        if let Some(artist) = tag.artist() {
            scanned.track.artist = artist.into_owned();
        }
        if let Some(album) = tag.album() {
            scanned.track.album = album.into_owned();
        }
        if let Some(album_artist) = tag.get_string(&lofty::tag::ItemKey::AlbumArtist) {
            let album_artist = album_artist.trim();
            if !album_artist.is_empty() {
                scanned.album_artist = album_artist.to_string();
            }
        }
        scanned.track_no = tag.track().unwrap_or(0);
        scanned.year = tag.year();

        // Artwork: cache the first embedded picture beside the user's library data.
        if let Some(picture) = tag.pictures().first() {
            let data = picture.data();
            if !data.is_empty()
                && let Some(cover) = cache_cover(data)
            {
                scanned.cover = Some(cover);
            }
        }

        // Lyrics: embedded first, then a same-name .lrc beside the audio file.
        if let Some(embedded) = tag.get_string(&lofty::tag::ItemKey::Lyrics) {
            let lines = parse_lrc(embedded);
            if !lines.is_empty() {
                scanned.lyrics = lines;
                scanned.lyric_source = "内嵌歌词".into();
            }
        }
    }
    if scanned.lyrics.is_empty()
        && let Some(lines) = sidecar
    {
        scanned.lyrics = lines;
        scanned.lyric_source = "同名 LRC".into();
    }
}

fn scan_folder(root: &Path) -> Result<Vec<ScannedTrack>, String> {
    ensure_local_layout(root);
    let mut files: Vec<(PathBuf, String, u64)> = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Some(ext) = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
        else {
            continue;
        };
        if !AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        files.push((path.to_path_buf(), ext, size));
    }
    let duplicate_sizes = colliding_sizes(files.iter().map(|(_, _, size)| *size));
    let workers = std::thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(4)
        .clamp(1, 4)
        .min(files.len().max(1));
    if workers <= 1 {
        let mut tracks: Vec<ScannedTrack> = files
            .iter()
            .map(|(path, ext, size)| scan_local_file(path, ext, *size, &duplicate_sizes))
            .collect();
        apply_lyrics_folder_sidecars_local(root, &mut tracks);
        return Ok(tracks);
    }
    let chunk_size = files.len().div_ceil(workers);
    let mut parts: Vec<Vec<(usize, ScannedTrack)>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_index, chunk) in files.chunks(chunk_size).enumerate() {
            let base = chunk_index * chunk_size;
            let duplicate_sizes = &duplicate_sizes;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, (path, ext, size))| {
                        (
                            base + offset,
                            scan_local_file(path, ext, *size, duplicate_sizes),
                        )
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            if let Ok(part) = handle.join() {
                parts.push(part);
            }
        }
    });
    let mut indexed: Vec<(usize, ScannedTrack)> = parts.into_iter().flatten().collect();
    indexed.sort_by_key(|(index, _)| *index);
    let mut tracks: Vec<ScannedTrack> = indexed.into_iter().map(|(_, track)| track).collect();
    apply_lyrics_folder_sidecars_local(root, &mut tracks);
    Ok(tracks)
}

fn colliding_sizes(sizes: impl Iterator<Item = u64>) -> HashSet<u64> {
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for size in sizes {
        *counts.entry(size).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .filter_map(|(size, count)| (count > 1).then_some(size))
        .collect()
}

fn scan_local_file(
    path: &Path,
    ext: &str,
    size: u64,
    duplicate_sizes: &HashSet<u64>,
) -> ScannedTrack {
    let mut scanned = scan_one(path, ext);
    scanned.file_size = size;
    if duplicate_sizes.contains(&size) {
        scanned.content_hash = hash_file_sha256(path).unwrap_or_default();
    }
    scanned
}

fn hash_reader_sha256(mut reader: impl std::io::Read) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut text = String::with_capacity(64);
    use std::fmt::Write as _;
    for byte in digest {
        let _ = write!(&mut text, "{byte:02x}");
    }
    Some(text)
}

fn hash_file_sha256(path: &Path) -> Option<String> {
    hash_reader_sha256(fs::File::open(path).ok()?)
}

fn hash_saf_sha256(url: &str) -> Option<String> {
    hash_reader_sha256(bern::files::open(url).ok()?)
}

fn scan_saf_folder(root: &str) -> Result<Vec<ScannedTrack>, String> {
    let entries = bern::files::walk(root, |entry| {
        if entry.folder {
            return !entry.name.starts_with('.');
        }
        let lower = entry.name.to_ascii_lowercase();
        if lower.ends_with(".lrc") {
            return true;
        }
        lower
            .rsplit_once('.')
            .is_some_and(|(_, ext)| AUDIO_EXTENSIONS.contains(&ext))
    })
    .map_err(|error| {
        if matches!(error.code.as_str(), "source_unavailable" | "not_a_folder") {
            "无法读取所选媒体库文件夹，可能授权已失效；请重新选择媒体库文件夹。".to_string()
        } else if error.code == "unreadable_source" {
            "当前环境不支持读取系统文件夹授权（SAF）的媒体库。".to_string()
        } else {
            format!("扫描媒体库文件夹失败：{}", error.message)
        }
    })?;
    let mut lrc_by_path: HashMap<String, String> = HashMap::new();
    let mut lyrics_folder: HashMap<String, String> = HashMap::new();
    let lyrics_prefix = format!("{SAF_LYRICS_FOLDER_NAME}/");
    let mut audio: Vec<(String, String, String, String, u64)> = Vec::new();
    for entry in entries {
        if entry.folder {
            continue;
        }
        let Some((_, ext)) = entry.name.rsplit_once('.') else {
            continue;
        };
        let ext = ext.to_ascii_lowercase();
        if ext == "lrc" {
            if let Some(name) = entry.path.strip_prefix(&lyrics_prefix)
                && !name.contains('/')
            {
                lyrics_folder
                    .entry(name.to_lowercase())
                    .or_insert(entry.url.clone());
            }
            lrc_by_path.insert(entry.path.to_lowercase(), entry.url);
        } else if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            audio.push((entry.url, entry.path, entry.name, ext, entry.size));
        }
    }
    let duplicate_sizes = colliding_sizes(audio.iter().map(|(_, _, _, _, size)| *size));
    let mut tracks = Vec::with_capacity(audio.len());
    for (url, relative_path, name, ext, size) in audio {
        let lrc_key = format!(
            "{}.lrc",
            relative_path
                .rsplit_once('.')
                .map(|(stem, _)| stem)
                .unwrap_or(relative_path.as_str())
        )
        .to_lowercase();
        let lrc_url = lrc_by_path.get(&lrc_key).map(String::as_str);
        let mut scanned = scan_saf_one(&url, &name, &ext, lrc_url);
        if scanned.lyrics.is_empty() {
            let file_stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(&name);
            for candidate in
                lyrics_candidate_names(&scanned.track.title, &scanned.track.artist, file_stem)
            {
                let Some(lrc_url) = lyrics_folder.get(&candidate.to_lowercase()) else {
                    continue;
                };
                if let Some(lines) = read_saf_lrc(lrc_url) {
                    scanned.lyrics = lines;
                    scanned.lyric_source = "Lyrics 文件夹".into();
                    break;
                }
            }
        }
        scanned.file_size = size;
        if duplicate_sizes.contains(&size) {
            scanned.content_hash = hash_saf_sha256(&url).unwrap_or_default();
        }
        tracks.push(scanned);
    }
    Ok(tracks)
}

fn scan_saf_one(url: &str, name: &str, ext: &str, lrc_url: Option<&str>) -> ScannedTrack {
    use lofty::file::FileType;
    use lofty::probe::Probe;

    let fallback_title = name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name)
        .trim();
    let fallback_title = if fallback_title.is_empty() {
        "未知曲目"
    } else {
        fallback_title
    };
    let mut scanned = scanned_placeholder(url, fallback_title, ext);
    let Ok(file) = bern::files::open(url) else {
        return scanned;
    };
    let file_type = if ext == "oga" {
        Some(FileType::Vorbis)
    } else {
        FileType::from_ext(ext)
    };
    let Some(file_type) = file_type else {
        return scanned;
    };
    let probe = Probe::new(std::io::BufReader::new(file)).set_file_type(file_type);
    let Ok(tagged) = probe.read() else {
        return scanned;
    };
    let sidecar = lrc_url.and_then(read_saf_lrc);
    fill_scanned(&mut scanned, tagged, ext, sidecar);
    scanned
}
fn read_saf_lrc(url: &str) -> Option<Vec<LyricEntry>> {
    use std::io::Read;
    let file = bern::files::open(url).ok()?;
    let mut bytes = Vec::new();
    file.take(4 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    let lines = parse_lrc(&decode_text(&bytes));
    if lines.is_empty() { None } else { Some(lines) }
}

fn scan_one(path: &Path, ext: &str) -> ScannedTrack {
    use lofty::probe::Probe;

    let path_str = path.display().to_string();
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未知曲目")
        .to_string();
    let mut scanned = scanned_placeholder(&path_str, &fallback_title, ext);
    let Ok(tagged) = Probe::open(path).and_then(|probe| probe.read()) else {
        return scanned;
    };
    let sidecar = read_sidecar_lrc(path);
    fill_scanned(&mut scanned, tagged, ext, sidecar);
    scanned
}

fn track_file_name(id: &str) -> String {
    if is_saf_url(id) {
        let name = MediaSource::new(id).file_name().unwrap_or_default();
        if !name.is_empty() {
            return name;
        }
    }
    Path::new(id)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(id)
        .to_string()
}

fn looks_like_copy_name(name: &str) -> bool {
    let stem = name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name)
        .trim()
        .to_lowercase();
    if stem.ends_with("副本")
        || stem.ends_with(" copy")
        || stem.ends_with("-copy")
        || stem.ends_with("_copy")
    {
        return true;
    }
    for (open, close) in [('(', ')'), ('（', '）'), ('[', ']'), ('【', '】')] {
        if let Some(rest) = stem.strip_suffix(close)
            && let Some(position) = rest.rfind(open)
        {
            let inner = rest[position + open.len_utf8()..].trim();
            if !inner.is_empty() && inner.chars().all(|ch| ch.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

fn duplicate_name_score(id: &str, name: &str) -> (u8, usize, usize, String, String) {
    let penalty = u8::from(looks_like_copy_name(name));
    let name_key = name.to_lowercase();
    let depth = id.matches(['/', '\\']).count();
    (
        penalty,
        name_key.chars().count(),
        depth,
        name_key,
        id.to_string(),
    )
}

fn choose_duplicate_keeper(library: &[IndexedTrack], indices: &[usize]) -> usize {
    indices
        .iter()
        .copied()
        .min_by_key(|&index| {
            let id = &library[index].track.id;
            duplicate_name_score(id, &track_file_name(id))
        })
        .unwrap_or(indices[0])
}

fn build_duplicate_groups(library: &[IndexedTrack], kept: &HashSet<String>) -> Vec<DuplicateGroup> {
    use std::collections::BTreeMap;
    let mut buckets: BTreeMap<(u64, String), Vec<usize>> = BTreeMap::new();
    for (index, item) in library.iter().enumerate() {
        if !item.content_hash.is_empty() {
            buckets
                .entry((item.file_size, item.content_hash.clone()))
                .or_default()
                .push(index);
        }
    }
    let mut groups = Vec::new();
    for ((file_size, hash), indices) in buckets {
        if indices.len() < 2 || kept.contains(&hash) {
            continue;
        }
        let keeper_index = choose_duplicate_keeper(library, &indices);
        let keeper = library[keeper_index].track.id.clone();
        let mut duplicates: Vec<String> = indices
            .iter()
            .filter(|&&index| index != keeper_index)
            .map(|&index| library[index].track.id.clone())
            .collect();
        duplicates.sort_by_key(|id| duplicate_name_score(id, &track_file_name(id)));
        let mut members = Vec::with_capacity(duplicates.len() + 1);
        members.push(keeper.clone());
        members.extend(duplicates.iter().cloned());
        groups.push(DuplicateGroup {
            hash,
            file_size,
            keeper,
            duplicates,
            members,
        });
    }
    groups
}

fn local_file_path(id: &str) -> Option<PathBuf> {
    if is_saf_url(id) {
        return None;
    }
    Some(PathBuf::from(id))
}

fn materialize_document(url: &str) -> Result<PathBuf, CommandError> {
    let cache_dir = cache_root().join("streams").join("saf");
    materialize_document_to(&cache_dir, url)
}

fn materialize_document_to(cache_dir: &Path, url: &str) -> Result<PathBuf, CommandError> {
    let name = MediaSource::new(url).file_name().unwrap_or_default();
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| {
            let clean: String = ext
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
                .to_ascii_lowercase();
            if clean.is_empty() {
                "audio".to_string()
            } else {
                clean
            }
        })
        .unwrap_or_else(|| "audio".to_string());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    let key = format!("{:016x}", hasher.finish());
    let target = cache_dir.join(format!("{key}.{ext}"));
    if target.is_file() {
        return Ok(target);
    }
    fs::create_dir_all(cache_dir).map_err(|error| {
        CommandError::new("audio_failed", format!("无法创建音频缓存目录：{error}"))
    })?;
    let mut source = bern::files::open(url).map_err(|error| {
        CommandError::new(
            "audio_failed",
            format!("无法打开系统文件夹中的音频：{}", error.message),
        )
    })?;
    let temp = cache_dir.join(format!(".{key}.{ext}.tmp-{}", std::process::id()));
    let _ = fs::remove_file(&temp);
    let mut output = fs::File::create(&temp)
        .map_err(|error| CommandError::new("audio_failed", format!("无法写入音频缓存：{error}")))?;
    if let Err(error) = std::io::copy(&mut source, &mut output) {
        let _ = fs::remove_file(&temp);
        return Err(CommandError::new(
            "audio_failed",
            format!("缓存音频失败：{error}"),
        ));
    }
    drop(output);
    if fs::rename(&temp, &target).is_err() {
        let _ = fs::remove_file(&temp);
        if !target.is_file() {
            return Err(CommandError::new("audio_failed", "无法保存音频缓存"));
        }
    }
    Ok(target)
}

static NEXT_TMP_FILE: AtomicU64 = AtomicU64::new(0);

fn write_file_atomic(path: &Path, data: &[u8]) -> bool {
    if path.is_file() {
        return true;
    }
    let nonce = NEXT_TMP_FILE.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!(
        "{}.tmp-{}-{nonce}",
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("tmp"),
        std::process::id()
    ));
    if fs::write(&temp, data).is_err() {
        let _ = fs::remove_file(&temp);
        return false;
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return path.is_file();
    }
    true
}

fn cache_cover(data: &[u8]) -> Option<PathBuf> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    let hash = format!("{:016x}", hasher.finish());
    let ext = if data.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if data.starts_with(b"GIF8") {
        "gif"
    } else if data.starts_with(b"BM") {
        "bmp"
    } else {
        return None;
    };
    let dir = covers_root();
    if fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let path = dir.join(format!("{hash}.{ext}"));
    if !write_file_atomic(&path, data) {
        return None;
    }
    Some(path)
}

fn cover_hash(cover: &Path) -> Option<String> {
    cover
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .map(str::to_string)
}

fn thumb_root() -> PathBuf {
    covers_root().join("thumbs")
}

fn thumb_path_for(cover: &Path, side: u32) -> Option<PathBuf> {
    let key = cover_hash(cover)?;
    Some(
        thumb_root()
            .join(side.to_string())
            .join(format!("{key}.png")),
    )
}

fn thumb_file_exists(key: &str, side: u32) -> bool {
    thumb_root()
        .join(side.to_string())
        .join(format!("{key}.png"))
        .is_file()
}

fn encode_png_rgb(width: usize, height: usize, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut encoded: Vec<u8> = Vec::new();
    let mut encoder = png::Encoder::new(&mut encoded, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(encoded)
}

/// Background worker entry: decode one original cover and persist one tier
/// (`384` for grid cards, `768` for detail/now-playing) as a PNG file.
fn generate_cover_thumb(cover_path: &Path, key: &str, side: u32) -> bool {
    let path = thumb_root()
        .join(side.to_string())
        .join(format!("{key}.png"));
    if path.is_file() {
        return true;
    }
    let Ok(data) = fs::read(cover_path) else {
        return false;
    };
    let is_png = data.starts_with(&[0x89, b'P', b'N', b'G']);
    let is_jpeg = data.starts_with(&[0xFF, 0xD8]);
    if !is_png && !is_jpeg {
        return false;
    }
    let decoded = if is_png {
        decode_png(&data)
    } else {
        decode_jpeg(&data)
    };
    let Some((pixels, width, height)) = decoded else {
        return false;
    };
    if width == 0 || height == 0 || pixels.len() < width * height * 3 {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let (out_w, out_h, resized) = resize_rgb(&pixels, width, height, side as usize);
    let Some(encoded) = encode_png_rgb(out_w, out_h, &resized) else {
        return false;
    };
    let written = write_file_atomic(&path, &encoded);
    if written {
        // Keep the freshly encoded bytes in memory for the first UI request,
        // then enforce the disk policy (trigger 3/4, target 5/8 of capacity).
        thumb_cache::remember(side, key, encoded);
        thumb_cache::trim(&thumb_root(), thumb_cache::limit_bytes());
    }
    written
}

fn resize_rgb(src: &[u8], sw: usize, sh: usize, max_side: usize) -> (usize, usize, Vec<u8>) {
    let longest = sw.max(sh);
    if longest <= max_side || longest == 0 {
        return (sw, sh, src.to_vec());
    }
    let scale = max_side as f64 / longest as f64;
    let tw = ((sw as f64 * scale).round() as usize).max(1);
    let th = ((sh as f64 * scale).round() as usize).max(1);
    let mut out = vec![0u8; tw * th * 3];
    for y in 0..th {
        let sy = ((y as f64 + 0.5) * sh as f64 / th as f64 - 0.5).clamp(0.0, (sh - 1) as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f64;
        for x in 0..tw {
            let sx = ((x as f64 + 0.5) * sw as f64 / tw as f64 - 0.5).clamp(0.0, (sw - 1) as f64);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f64;
            let dst = (y * tw + x) * 3;
            for c in 0..3 {
                let top = src[(y0 * sw + x0) * 3 + c] as f64 * (1.0 - fx)
                    + src[(y0 * sw + x1) * 3 + c] as f64 * fx;
                let bottom = src[(y1 * sw + x0) * 3 + c] as f64 * (1.0 - fx)
                    + src[(y1 * sw + x1) * 3 + c] as f64 * fx;
                out[dst + c] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (tw, th, out)
}

fn read_sidecar_lrc(audio: &Path) -> Option<Vec<LyricEntry>> {
    let lrc = audio.with_extension("lrc");
    let bytes = fs::read(&lrc).ok()?;
    let text = decode_text(&bytes);
    let lines = parse_lrc(&text);
    if lines.is_empty() { None } else { Some(lines) }
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes)
        .trim_start_matches('\u{feff}')
        .to_string()
}

fn lyric_permille(time_ms: u64, duration_ms: u64) -> i64 {
    if duration_ms == 0 {
        0
    } else {
        ((time_ms.min(duration_ms) as i128 * 1000) / duration_ms as i128) as i64
    }
}

fn parse_rich_lyric_line(line: &str) -> Option<(Option<u64>, String)> {
    if !line.starts_with('{') || !line.ends_with('}') {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let segments = value.get("c")?.as_array()?;
    let mut text = String::new();
    for segment in segments {
        if let Some(part) = segment.get("tx").and_then(serde_json::Value::as_str) {
            text.push_str(part);
        }
    }
    let time_ms = match value.get("t") {
        Some(serde_json::Value::Number(number)) => number
            .as_u64()
            .or_else(|| number.as_f64().map(|v| v.max(0.0) as u64)),
        Some(serde_json::Value::String(raw)) => parse_ms_number(raw),
        _ => None,
    };
    Some((time_ms, text.trim().to_string()))
}

fn format_lrc_timestamp(time_ms: u64) -> String {
    let minutes = time_ms / 60_000;
    let seconds = (time_ms % 60_000) / 1000;
    let millis = time_ms % 1000;
    format!("[{minutes:02}:{seconds:02}.{millis:03}]")
}

fn parse_online_lyrics(text: &str) -> Vec<LyricEntry> {
    // Newer NetEase responses can mix rich-text JSON lines
    // (`{"c":[{"tx":"..."}]}`, optionally with a `t` millisecond stamp) into
    // `lrc.lyric`. Flatten each to plain text or an LRC timestamped line before
    // parsing so both `lrc` and `wordByWord` consumers are covered.
    let mut normalized = String::new();
    for raw in text.lines() {
        match parse_rich_lyric_line(raw.trim()) {
            Some((Some(time_ms), content)) => {
                normalized.push_str(&format_lrc_timestamp(time_ms));
                normalized.push_str(&content);
                normalized.push('\n');
            }
            Some((None, content)) => {
                normalized.push_str(&content);
                normalized.push('\n');
            }
            None => {
                normalized.push_str(raw);
                normalized.push('\n');
            }
        }
    }
    let lines = parse_lrc(&normalized);
    if !lines.is_empty() {
        return lines;
    }
    // Unsynchronized lyrics (plain lines, or LRC without timestamps): keep the
    // text so the now-playing view can still show it.
    normalized
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !(line.starts_with('[') && line.ends_with(']')))
        .map(|line| LyricEntry {
            time_ms: 0,
            end_ms: 0,
            text: line.to_string(),
            translation: None,
            romanization: None,
            words: Vec::new(),
        })
        .collect()
}

fn selected_online_lyric_candidate(value: &serde_json::Value) -> Option<&serde_json::Value> {
    let has_lyric_content = |item: &serde_json::Value| {
        item.get("lrc").is_some()
            || item.get("wordByWord").is_some()
            || item.get("translation").is_some()
    };
    let is_candidate =
        |item: &serde_json::Value| has_lyric_content(item) || item.get("pureMusic").is_some();
    if value.is_object() {
        return is_candidate(value).then_some(value);
    }
    let items = value.as_array()?;
    items
        .iter()
        .find(|item| has_lyric_content(item))
        .or_else(|| items.iter().find(|item| is_candidate(item)))
}

/// Whether the selected lyric candidate explicitly marks the track as pure
/// music (Lazer Lua API key `pureMusic`).
fn online_lyrics_are_pure_music(value: &serde_json::Value) -> bool {
    selected_online_lyric_candidate(value)
        .and_then(|item| item.get("pureMusic"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

/// Turn a Lua `lyrics` result into lines or an explicit pure-music marker.
fn interpret_online_lyrics(value: &serde_json::Value) -> Result<(Vec<LyricEntry>, bool), String> {
    let lines = parse_online_lyrics_value(value);
    if !lines.is_empty() {
        return Ok((lines, false));
    }
    if online_lyrics_are_pure_music(value) {
        return Ok((Vec::new(), true));
    }
    Err("在线来源没有提供逐行歌词。".into())
}

fn parse_online_lyrics_value(value: &serde_json::Value) -> Vec<LyricEntry> {
    let Some(entry) = selected_online_lyric_candidate(value) else {
        return Vec::new();
    };
    let yrc = entry
        .get("wordByWord")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let lrc = entry
        .get("lrc")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let translation = entry
        .get("translation")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim();
    let romanization = ["romanization", "romanLyric", "romaji", "rlyric"]
        .iter()
        .find_map(|key| entry.get(*key).and_then(serde_json::Value::as_str))
        .unwrap_or("")
        .trim();
    let mut lines = if yrc.trim().is_empty() {
        Vec::new()
    } else {
        parse_yrc(yrc)
    };
    if lines.is_empty() {
        lines = parse_online_lyrics(lrc);
    }
    if !translation.is_empty() && !lines.is_empty() {
        apply_translation_lrc(&mut lines, translation);
    }
    if !romanization.is_empty() && !lines.is_empty() {
        apply_romanization_lrc(&mut lines, romanization);
    }
    lines
}

fn apply_translation_lrc(lines: &mut [LyricEntry], translation: &str) {
    let translated = parse_lrc(translation);
    if translated.is_empty() {
        return;
    }
    for line in lines.iter_mut() {
        if line.translation.is_some() {
            continue;
        }
        if let Some(best) = translated
            .iter()
            .min_by_key(|item| item.time_ms.abs_diff(line.time_ms))
            && best.time_ms.abs_diff(line.time_ms) <= 1_000
            && !best.text.trim().is_empty()
        {
            line.translation = Some(best.text.clone());
        }
    }
}

/// Attach a per-line romanization track (from `romanization`, `romanLyric`,
/// `romaji` or `rlyric`) to the original lines by matching timestamps. The
/// source provides an explicit track; we never guess romanization from text.
fn apply_romanization_lrc(lines: &mut [LyricEntry], romanization: &str) {
    let romanized = parse_lrc(romanization);
    if romanized.is_empty() {
        return;
    }
    for line in lines.iter_mut() {
        if line.romanization.is_some() {
            continue;
        }
        if let Some(best) = romanized
            .iter()
            .min_by_key(|item| item.time_ms.abs_diff(line.time_ms))
            && best.time_ms.abs_diff(line.time_ms) <= 1_000
            && !best.text.trim().is_empty()
        {
            line.romanization = Some(best.text.clone());
        }
    }
}

fn parse_ms_number(value: &str) -> Option<u64> {
    let value = value.trim();
    value
        .parse::<u64>()
        .ok()
        .or_else(|| value.parse::<f64>().ok().map(|v| v.max(0.0) as u64))
}

fn trim_word_spacing(words: &mut Vec<LyricWord>) -> String {
    while let Some(first) = words.first_mut() {
        let trimmed = first.text.trim_start().to_string();
        if trimmed.is_empty() {
            words.remove(0);
        } else {
            first.text = trimmed;
            break;
        }
    }
    while let Some(last) = words.last_mut() {
        let trimmed = last.text.trim_end().to_string();
        if trimmed.is_empty() {
            words.pop();
        } else {
            last.text = trimmed;
            break;
        }
    }
    words.iter().map(|word| word.text.as_str()).collect()
}

fn parse_lrc_line_content(rest: &str) -> (String, Vec<LyricWord>) {
    let mut pieces: Vec<(Option<u64>, String)> = Vec::new();
    let mut current_start: Option<u64> = None;
    let mut buffer = String::new();
    let mut cursor = rest;
    while let Some(open) = cursor.find('<') {
        let before = &cursor[..open];
        if !before.is_empty() {
            buffer.push_str(before);
        }
        let Some(close_rel) = cursor[open + 1..].find('>') else {
            buffer.push_str(&cursor[open..]);
            cursor = "";
            break;
        };
        let close = open + 1 + close_rel;
        let tag = &cursor[open + 1..close];
        if let Some(ms) = parse_timestamp(tag) {
            if let Some(start) = current_start.take() {
                pieces.push((Some(start), std::mem::take(&mut buffer)));
            } else if !buffer.is_empty() {
                pieces.push((None, std::mem::take(&mut buffer)));
            }
            current_start = Some(ms);
        } else {
            buffer.push_str(&cursor[open..=close]);
        }
        cursor = &cursor[close + 1..];
    }
    if !cursor.is_empty() {
        buffer.push_str(cursor);
    }
    if let Some(start) = current_start.take() {
        pieces.push((Some(start), buffer));
    } else if !buffer.is_empty() {
        pieces.push((None, buffer));
    }
    if pieces.iter().all(|(start, _)| start.is_some()) && !pieces.is_empty() {
        let mut words: Vec<LyricWord> = pieces
            .into_iter()
            .filter_map(|(start, text)| {
                start.map(|start_ms| LyricWord {
                    start_ms,
                    end_ms: 0,
                    text,
                })
            })
            .collect();
        let text = trim_word_spacing(&mut words);
        if !text.is_empty() {
            return (text, words);
        }
    }
    (strip_word_tags(rest).trim().to_string(), Vec::new())
}

/// Parse LRC lines: any number of leading `[mm:ss.xx]` stamps, then the text.
fn parse_lrc(text: &str) -> Vec<LyricEntry> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut rest = line;
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            if let Some(ms) = parse_timestamp(tag) {
                stamps.push(ms);
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
        if stamps.is_empty() {
            continue;
        }
        let (content, words) = parse_lrc_line_content(rest);
        if content.is_empty() {
            continue;
        }
        for ms in stamps {
            out.push(LyricEntry {
                time_ms: ms,
                end_ms: 0,
                text: content.clone(),
                translation: None,
                romanization: None,
                words: words.clone(),
            });
        }
    }
    finalize_lyric_entries(out)
}

fn parse_yrc(text: &str) -> Vec<LyricEntry> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || !line.starts_with('[') {
            continue;
        }
        let Some(header_end) = line.find(']') else {
            continue;
        };
        let header = &line[1..header_end];
        let mut header_parts = header.split(',');
        let Some(start_ms) = header_parts.next().and_then(parse_ms_number) else {
            continue;
        };
        let duration_ms = header_parts.next().and_then(parse_ms_number).unwrap_or(0);
        let body = &line[header_end + 1..];
        let mut rest = body;
        let mut words = Vec::new();
        while let Some(open) = rest.find('(') {
            let Some(close_rel) = rest[open + 1..].find(')') else {
                break;
            };
            let close = open + 1 + close_rel;
            let tag = &rest[open + 1..close];
            let mut parts = tag.split(',');
            let Some(word_start) = parts.next().and_then(parse_ms_number) else {
                rest = &rest[close + 1..];
                continue;
            };
            let word_duration = parts.next().and_then(parse_ms_number).unwrap_or(0);
            let after = &rest[close + 1..];
            let next_open = after.find('(').unwrap_or(after.len());
            let word_text = &after[..next_open];
            words.push(LyricWord {
                start_ms: word_start,
                end_ms: if word_duration > 0 {
                    word_start.saturating_add(word_duration)
                } else {
                    0
                },
                text: word_text.to_string(),
            });
            rest = after;
        }
        if words.is_empty() {
            let plain = strip_word_tags(body).trim().to_string();
            if !plain.is_empty() {
                out.push(LyricEntry {
                    time_ms: start_ms,
                    end_ms: start_ms.saturating_add(duration_ms.max(1_000)),
                    text: plain,
                    translation: None,
                    romanization: None,
                    words: Vec::new(),
                });
            }
            continue;
        }
        let text = trim_word_spacing(&mut words);
        if text.is_empty() {
            continue;
        }
        let last_end = words.last().map(|word| word.end_ms).unwrap_or(0);
        let end_ms = if duration_ms > 0 {
            start_ms.saturating_add(duration_ms)
        } else {
            last_end
        };
        out.push(LyricEntry {
            time_ms: start_ms,
            end_ms,
            text,
            translation: None,
            romanization: None,
            words,
        });
    }
    finalize_lyric_entries(out)
}

fn finalize_lyric_entries(mut entries: Vec<LyricEntry>) -> Vec<LyricEntry> {
    entries.sort_by_key(|entry| entry.time_ms);
    let mut merged: Vec<LyricEntry> = Vec::new();
    for entry in entries {
        if let Some(last) = merged.last_mut()
            && last.time_ms == entry.time_ms
            && entry.time_ms > 0
        {
            if !entry.text.is_empty() && entry.text != last.text {
                if let Some(existing) = &mut last.translation {
                    if !existing.contains(entry.text.as_str()) {
                        existing.push_str(" / ");
                        existing.push_str(&entry.text);
                    }
                } else {
                    last.translation = Some(entry.text);
                }
            }
            continue;
        }
        merged.push(entry);
    }
    let len = merged.len();
    for i in 0..len {
        let next_time = if i + 1 < len && merged[i + 1].time_ms > merged[i].time_ms {
            Some(merged[i + 1].time_ms)
        } else {
            None
        };
        let fallback_end = next_time
            .unwrap_or(merged[i].time_ms.saturating_add(5_000))
            .max(merged[i].time_ms.saturating_add(100));
        let words_len = merged[i].words.len();
        for j in 0..words_len {
            let word_start = merged[i].words[j].start_ms;
            let next_word = if j + 1 < words_len {
                Some(merged[i].words[j + 1].start_ms)
            } else {
                None
            };
            let end = if merged[i].words[j].end_ms > word_start {
                merged[i].words[j].end_ms
            } else {
                next_word
                    .unwrap_or(fallback_end)
                    .max(word_start.saturating_add(10))
            };
            merged[i].words[j].end_ms = end;
        }
        if merged[i].end_ms <= merged[i].time_ms {
            let word_end = merged[i].words.last().map(|word| word.end_ms);
            merged[i].end_ms = next_time
                .or(word_end)
                .unwrap_or(fallback_end)
                .max(merged[i].time_ms.saturating_add(100));
        }
    }
    merged
}

fn parse_timestamp(tag: &str) -> Option<u64> {
    let (mm, ss) = tag.trim().split_once(':')?;
    let minutes: u64 = mm.trim().parse().ok()?;
    let seconds_part = ss.trim();
    let (seconds, fraction) = match seconds_part.split_once('.') {
        Some((whole, frac)) => (whole, Some(frac)),
        None => (seconds_part, None),
    };
    let seconds: u64 = seconds.parse().ok()?;
    let millis = match fraction {
        Some(frac) => {
            let digits: String = frac
                .chars()
                .take(3)
                .filter(|c| c.is_ascii_digit())
                .collect();
            if digits.is_empty() {
                0
            } else {
                let value: u64 = digits.parse().ok()?;
                let scale = match digits.len() {
                    1 => 100,
                    2 => 10,
                    _ => 1,
                };
                value * scale
            }
        }
        None => 0,
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

fn strip_word_tags(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in text.chars() {
        if ch == '<' {
            inside = true;
        } else if ch == '>' && inside {
            inside = false;
        } else if !inside {
            out.push(ch);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Album palette (theme accent follows the current cover)
// ---------------------------------------------------------------------------

fn make_palette(accent: (u8, u8, u8)) -> String {
    let base = normalize_accent(accent);
    // The two appearances read the same album hue at different luminance.
    // A bright colour is needed for text on the dark shell, while the light
    // shell needs a deeper version so accent text and filled buttons keep
    // their contrast. Each value is nudged toward white/ink until it clears
    // 4.5:1 against the corresponding shell, instead of trusting HSL alone.
    let dark = ensure_contrast(base, (0x11, 0x11, 0x16), (0xF5, 0xF1, 0xEC));
    let light = ensure_contrast(base, (0xF5, 0xF1, 0xEC), (0x08, 0x07, 0x08));
    let dark_on = on_accent(dark);
    let light_on = on_accent(light);
    let light = rgb_hex(light);
    let dark = rgb_hex(dark);
    let light_on = rgb_hex(light_on);
    let dark_on = rgb_hex(dark_on);
    // Android's Material runtime maps these roles onto its theme. Without
    // them the Scaffold (and the status bar strip above our canvas) uses
    // the dynamic wallpaper colour, leaving a bright band on every page.
    let extra = if cfg!(target_os = "android") {
        concat!(
            ",\"surface.canvas\":{\"light\":\"#F5F1EC\",\"dark\":\"#111116\"}",
            ",\"surface.panel\":{\"light\":\"#FFFCF8\",\"dark\":\"#16161D\"}",
            ",\"surface.raised\":{\"light\":\"#FFFCF8\",\"dark\":\"#1F1F2A\"}",
            ",\"text.primary\":{\"light\":\"#251F1D\",\"dark\":\"#F3EDE7\"}",
            ",\"text.secondary\":{\"light\":\"#6D605B\",\"dark\":\"#A9A3B4\"}",
            ",\"control.border\":{\"light\":\"#E6DDD3\",\"dark\":\"#272732\"}",
            ",\"selection.background\":{\"light\":\"#F5E1DE\",\"dark\":\"#2C1B23\"}",
            ",\"selection.foreground\":{\"light\":\"#251F1D\",\"dark\":\"#F3EDE7\"}",
        )
    } else {
        ""
    };
    format!(
        "{{\"accent\":{{\"light\":\"{light}\",\"dark\":\"{dark}\"}},\"on_accent\":{{\"light\":\"{light_on}\",\"dark\":\"{dark_on}\"}}{extra}}}"
    )
}

fn rgb_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (la, lb) = (
        relative_luminance(a.0, a.1, a.2),
        relative_luminance(b.0, b.1, b.2),
    );
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn mix_toward(from: (u8, u8, u8), to: (u8, u8, u8), amount: f64) -> (u8, u8, u8) {
    let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * amount).round() as u8;
    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

fn ensure_contrast(
    mut color: (u8, u8, u8),
    background: (u8, u8, u8),
    toward: (u8, u8, u8),
) -> (u8, u8, u8) {
    for _ in 0..64 {
        if contrast_ratio(color, background) >= 4.5 {
            break;
        }
        color = mix_toward(color, toward, 0.04);
    }
    color
}

fn on_accent(accent: (u8, u8, u8)) -> (u8, u8, u8) {
    let ink = (0x16, 0x09, 0x0C);
    let white = (0xFF, 0xFF, 0xFF);
    if contrast_ratio(accent, ink) >= contrast_ratio(accent, white) {
        ink
    } else {
        white
    }
}

fn relative_luminance(r: u8, g: u8, b: u8) -> f64 {
    let channel = |value: u8| {
        let v = value as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn normalize_accent((r, g, b): (u8, u8, u8)) -> (u8, u8, u8) {
    let r = r as f64 / 255.0;
    let g = g as f64 / 255.0;
    let b = b as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d < 1e-6 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };
    // A nearly monochrome cover would otherwise turn into an arbitrary hue
    // from its first channel; fall back to Sulafat's brand rose instead.
    if s < 0.08 {
        return BRAND_ACCENT;
    }
    let mut h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-9 {
        60.0 * (((g - b) / d) % 6.0)
    } else if (max - g).abs() < 1e-9 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if h < 0.0 {
        h += 360.0;
    }
    let s = s.clamp(0.45, 0.82);
    let l = l.clamp(0.54, 0.70);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_byte = |v: f64| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_byte(r1), to_byte(g1), to_byte(b1))
}

fn accent_from_image(bytes: &[u8]) -> Option<(u8, u8, u8)> {
    let (pixels, width, height) = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        decode_png(bytes)?
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(bytes)?
    } else {
        return None;
    };
    let total = width.checked_mul(height)?;
    if total == 0 || pixels.len() < total * 3 {
        return None;
    }
    let stride = (total / 24_000).max(1);
    let mut bins = vec![[0u64; 4]; 4096];
    let mut index = 0usize;
    while index < total {
        let p = index * 3;
        let r = pixels[p] as u64;
        let g = pixels[p + 1] as u64;
        let b = pixels[p + 2] as u64;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let sat = max - min;
        if max >= 24 && !(min > 235 && sat < 24) {
            let weight = 1 + sat * 3;
            let bin = (((r >> 4) as usize) << 8) | (((g >> 4) as usize) << 4) | ((b >> 4) as usize);
            bins[bin][0] += r * weight;
            bins[bin][1] += g * weight;
            bins[bin][2] += b * weight;
            bins[bin][3] += weight;
        }
        index += stride;
    }
    let best = bins
        .iter()
        .max_by_key(|bin| bin[3])
        .copied()
        .filter(|bin| bin[3] > 0)?;
    Some((
        (best[0] / best[3]) as u8,
        (best[1] / best[3]) as u8,
        (best[2] / best[3]) as u8,
    ))
}

fn decode_png(bytes: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).ok()?;
    let out = &buf[..info.buffer_size()];
    let rgb = match info.color_type {
        png::ColorType::Rgb => out.to_vec(),
        png::ColorType::Rgba => out
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        png::ColorType::Grayscale => out.iter().flat_map(|&v| [v, v, v]).collect(),
        png::ColorType::GrayscaleAlpha => out
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0]])
            .collect(),
        png::ColorType::Indexed => return None,
    };
    Some((rgb, info.width as usize, info.height as usize))
}

fn decode_jpeg(bytes: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    let mut decoder = zune_jpeg::JpegDecoder::new(Cursor::new(bytes.to_vec()));
    let pixels = decoder.decode().ok()?;
    let (width, height) = decoder.output_dimensions()?;
    if pixels.len() < width.checked_mul(height)?.checked_mul(3)? {
        return None;
    }
    Some((pixels, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_media_test_gateway(
        name: &str,
        provider: &str,
        capabilities: &str,
        entry: &str,
        linked_remote_id: Option<&str>,
    ) -> (LocalMediaGateway, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "lilt-local-gateway-{name}-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{
                    "id": "test.{name}",
                    "name": "Local media test {name}",
                    "version": "0.1.0",
                    "apiVersion": 1,
                    "type": "gateway",
                    "provider": "{provider}",
                    "entry": "entry.lua",
                    "capabilities": {capabilities},
                    "permissions": {{
                        "network": [],
                        "media": [],
                        "storage": true,
                        "filesystem": false,
                        "data": []
                    }}
                }}"#
            ),
        )
        .unwrap();
        fs::write(dir.join("entry.lua"), entry).unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let capabilities: Vec<String> = serde_json::from_str(capabilities).unwrap();
        let has = |name: &str| capabilities.iter().any(|capability| capability == name);
        (
            LocalMediaGateway {
                source,
                options: RuntimeOptions {
                    data_dir: Some(dir.join("plugin-data")),
                    ..RuntimeOptions::default()
                },
                provider: provider.to_string(),
                plugin_name: name.to_string(),
                linked_remote_id: linked_remote_id.map(str::to_string),
                search: has("search"),
                lyrics: has("lyrics"),
            },
            dir,
        )
    }

    fn test_online_gateway(name: &str, entry: &str) -> (OnlineGateway, PathBuf, PluginSource) {
        let dir = std::env::temp_dir().join(format!(
            "lilt-online-gateway-{name}-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{
                    "id": "test.{name}",
                    "name": "Gateway {name}",
                    "version": "0.1.0",
                    "apiVersion": 1,
                    "type": "gateway",
                    "provider": "{name}",
                    "entry": "entry.lua",
                    "capabilities": ["search"],
                    "permissions": {{
                        "network": [],
                        "media": [],
                        "storage": true,
                        "filesystem": false,
                        "data": []
                    }}
                }}"#
            ),
        )
        .unwrap();
        fs::write(dir.join("entry.lua"), entry).unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: format!("test.{name}"),
            provider: name.to_string(),
            plugin_name: format!("Gateway {name}"),
            source: source.clone(),
            options: RuntimeOptions {
                data_dir: Some(dir.join("plugin-data")),
                ..RuntimeOptions::default()
            },
        };
        (gateway, dir, source)
    }

    fn test_gateway_storage(dir: &Path) -> serde_json::Value {
        fs::read(dir.join("plugin-data").join("storage.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(serde_json::Value::Null)
    }

    fn wait_for_gateway_counter(dir: &Path, key: &str, at_least: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let calls = test_gateway_storage(dir)
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            if calls >= at_least {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn folder_label_decodes_saf_tree_and_document_uris() {
        assert_eq!(
            folder_label("content://com.android.externalstorage.documents/tree/primary%3AMusic"),
            "Music"
        );
        assert_eq!(
            folder_label(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic/document/primary%3AMusic%2FAlbum%20A%2F01.flac"
            ),
            "Music/Album A/01.flac"
        );
        assert_eq!(folder_label("  "), "");
        assert_eq!(folder_label("C:\\Music"), "C:\\Music");
    }

    #[test]
    fn duplicate_groups_prefer_clean_file_name_and_skip_kept_hashes() {
        let mut plain = test_indexed(Track {
            id: "/music/Song.flac".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            origin: TrackOrigin::Local {
                path: "/music/Song.flac".into(),
            },
        });
        plain.content_hash = "hash-a".into();
        plain.file_size = 4096;
        let mut copy = test_indexed(Track {
            id: "/music/Song (1).flac".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            origin: TrackOrigin::Local {
                path: "/music/Song (1).flac".into(),
            },
        });
        copy.content_hash = "hash-a".into();
        copy.file_size = 4096;
        let mut other = test_indexed(Track {
            id: "/music/Other.flac".into(),
            title: "Other".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            origin: TrackOrigin::Local {
                path: "/music/Other.flac".into(),
            },
        });
        other.content_hash = "hash-b".into();
        other.file_size = 4096;
        assert!(looks_like_copy_name("Song (1).flac"));
        assert!(looks_like_copy_name("Song - 副本.flac"));
        assert!(!looks_like_copy_name("Song.flac"));
        let library = vec![copy, other, plain];
        let groups = build_duplicate_groups(&library, &HashSet::new());
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].keeper, "/music/Song.flac");
        assert_eq!(groups[0].duplicates, vec!["/music/Song (1).flac"]);
        assert!(build_duplicate_groups(&library, &HashSet::from(["hash-a".into()])).is_empty());
    }

    #[test]
    fn scan_folder_hashes_identical_content_with_different_names() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-duplicate-scan-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let first = dir.join("Song.wav");
        let second = dir.join("Song (1).wav");
        write_test_wav(&first);
        fs::copy(&first, &second).unwrap();
        let scanned = scan_folder(&dir).unwrap();
        assert_eq!(scanned.len(), 2);
        assert!(scanned.iter().all(|item| item.file_size > 0));
        assert!(scanned.iter().all(|item| !item.content_hash.is_empty()));
        assert_eq!(scanned[0].content_hash, scanned[1].content_hash);

        let mut backend = Backend::default();
        backend.library = scanned.into_iter().map(index_scanned).collect();
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        backend.refresh_duplicates();
        assert!(backend.state.has_duplicates);
        assert_eq!(backend.state.duplicate_rows.len(), 2);
        assert_eq!(backend.state.duplicate_rows[0].title, "Song.wav");
        assert!(backend.state.duplicate_rows[0].keep);
        assert_eq!(backend.state.duplicate_rows[1].title, "Song (1).wav");
        assert!(!backend.state.duplicate_rows[1].keep);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(not(target_os = "android"))]
    fn music_folder_follows_xdg_localized_user_directory() {
        let home = Path::new("/home/seele");
        let localized = home.join("音乐");
        assert_eq!(
            parse_xdg_music_dir("XDG_MUSIC_DIR=\"$HOME/音乐\"\n", Some(home)),
            Some(localized.clone())
        );
        assert_eq!(
            parse_xdg_music_dir("XDG_MUSIC_DIR=\"${HOME}/音乐\"\n", Some(home)),
            Some(localized.clone())
        );
        assert_eq!(
            resolve_music_folder(
                Some(home),
                Some(Path::new("/home/seele/Music")),
                Some("XDG_MUSIC_DIR=\"$HOME/音乐\"\n"),
                |dir| dir == localized,
            ),
            localized.display().to_string()
        );
        // A disabled entry (`$HOME/`) and missing candidates fall back to Music.
        assert_eq!(
            resolve_music_folder(Some(home), None, Some("XDG_MUSIC_DIR=\"$HOME/\"\n"), |_| {
                false
            },),
            home.join("Music").display().to_string()
        );
        assert_eq!(
            resolve_music_folder(Some(home), None, None, |_| false),
            home.join("Music").display().to_string()
        );
        assert_eq!(
            parse_xdg_music_dir("# comment\nXDG_MUSIC_DIR=\"/data/音乐\"\n", Some(home)),
            Some(PathBuf::from("/data/音乐"))
        );
    }

    #[test]
    fn saf_scan_walks_tree_and_reads_sidecar_lrc() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-saf-scan-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("sub")).unwrap();
        let wav = dir.join("sub").join("Song One.wav");
        write_test_wav(&wav);
        fs::write(dir.join("sub").join("Song One.lrc"), "[00:01.00]Hello\n").unwrap();
        let root_url = bern::resources::file_url(&dir);
        let tracks = scan_saf_folder(&root_url).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].track.title, "Song One");
        assert_eq!(tracks[0].track.id, bern::resources::file_url(&wav));
        assert_eq!(tracks[0].lyrics.len(), 1);
        assert_eq!(tracks[0].lyrics[0].text, "Hello");
        assert_eq!(tracks[0].lyric_source, "同名 LRC");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saf_scan_reads_lyrics_category_folder() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-saf-lyrics-folder-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("Sulafat Download")).unwrap();
        fs::create_dir_all(dir.join("Lyrics")).unwrap();
        let wav = dir.join("Sulafat Download").join("Artist - Song.wav");
        write_test_wav(&wav);
        fs::write(
            dir.join("Lyrics").join("Artist - Song.lrc"),
            "[00:01.00]Hello\n",
        )
        .unwrap();
        let root_url = bern::resources::file_url(&dir);
        let tracks = scan_saf_folder(&root_url).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].lyrics.len(), 1);
        assert_eq!(tracks[0].lyrics[0].text, "Hello");
        assert_eq!(tracks[0].lyric_source, "Lyrics 文件夹");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saf_document_materializes_once_into_private_cache() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-saf-cache-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("Track.flac");
        fs::write(&source, b"audio-bytes").unwrap();
        let url = bern::resources::file_url(&source);
        let cache = dir.join("cache");
        let first = materialize_document_to(&cache, &url).unwrap();
        assert!(first.is_file());
        assert_eq!(fs::read(&first).unwrap(), b"audio-bytes");
        let second = materialize_document_to(&cache, &url).unwrap();
        assert_eq!(first, second);
        let _ = fs::remove_dir_all(&dir);
    }

    fn write_test_wav(path: &Path) {
        let sample_rate = 8_000u32;
        let channels = 1u16;
        let bits = 16u16;
        let data_len = 1_600u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * bits / 8).to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.resize(bytes.len() + data_len as usize, 0);
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn opened_external_file_joins_library_queue_and_survives_rescan() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let path = std::env::temp_dir().join(format!(
            "lilt-open-{}-{}.flac",
            std::process::id(),
            now_secs()
        ));
        fs::write(&path, b"not-a-real-flac").unwrap();
        let path_text = path.display().to_string();
        // Unit tests have no audio output; library and queue changes still apply.
        let _ = backend.open_files(vec![path_text.clone()]);
        assert_eq!(backend.library.len(), 1);
        assert_eq!(backend.library[0].track.id, path_text);
        assert!(backend.by_id.contains_key(&path_text));
        assert_eq!(
            backend.queue.current().map(|track| track.id.as_str()),
            Some(path_text.as_str())
        );
        assert_eq!(backend.state.page, Page::NowPlaying);

        backend.apply_scan(Vec::new());
        assert_eq!(backend.library.len(), 1);
        assert_eq!(backend.library[0].track.id, path_text);
        let _ = fs::remove_file(&path);

        let error = backend
            .open_files(vec!["C:/definitely/missing.txt".into()])
            .unwrap_err();
        assert_eq!(error.code, "unsupported_file");
    }

    #[test]
    fn lrc_parses_multiple_stamps_and_strips_word_tags() {
        let lines = parse_lrc(
            "[00:01.50][00:10.000]Hello <00:01.00>world\n[ar:Someone]\n[00:02.25]Second\n",
        );
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time_ms, 1500);
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(lines[1].time_ms, 2250);
        assert_eq!(lines[2].time_ms, 10_000);
        assert_eq!(lines[2].text, "Hello world");
    }

    #[test]
    fn lyric_progress_maps_timestamps_to_permille() {
        assert_eq!(lyric_permille(0, 200_000), 0);
        assert_eq!(lyric_permille(100_000, 200_000), 500);
        assert_eq!(lyric_permille(500_000, 200_000), 1000);
        assert_eq!(lyric_permille(1000, 0), 0);
    }

    #[test]
    fn lrc_accepts_three_digit_milliseconds() {
        let lines = parse_lrc("[01:02.345]Line\n[00:03.4]Short");
        assert_eq!(lines[0].time_ms, 3_400);
        assert_eq!(lines[1].time_ms, 62_345);
    }

    #[test]
    fn palette_is_valid_json_and_keeps_contrast_in_both_modes() {
        let parse = |hex: &str| {
            let hex = hex.trim_start_matches('#');
            let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
            (channel(0), channel(2), channel(4))
        };
        for seed in [
            (20, 20, 22),
            (240, 100, 108),
            (213, 185, 143),
            (234, 42, 233),
            (42, 42, 234),
            (100, 200, 80),
        ] {
            let palette = make_palette(seed);
            let value: serde_json::Value = serde_json::from_str(&palette).unwrap();
            let light = parse(value["accent"]["light"].as_str().unwrap());
            let dark = parse(value["accent"]["dark"].as_str().unwrap());
            let on_light = parse(value["on_accent"]["light"].as_str().unwrap());
            let on_dark = parse(value["on_accent"]["dark"].as_str().unwrap());
            assert_ne!(light, dark, "both appearances need their own accent");
            assert!(contrast_ratio(light, (0xF5, 0xF1, 0xEC)) >= 4.5);
            assert!(contrast_ratio(dark, (0x11, 0x11, 0x16)) >= 4.5);
            assert!(contrast_ratio(light, on_light) >= 4.5);
            assert!(contrast_ratio(dark, on_dark) >= 4.5);
        }
        let (r, g, b) = normalize_accent((20, 20, 22));
        assert!(relative_luminance(r, g, b) > 0.15);
    }

    #[test]
    fn library_folder_round_trips_and_old_json_defaults_to_none() {
        let saved = Persist {
            library_folder: Some("/storage/emulated/0/Music".to_string()),
            ..Default::default()
        };
        let bytes = serde_json::to_vec(&saved).unwrap();
        let loaded: Persist = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            loaded.library_folder.as_deref(),
            Some("/storage/emulated/0/Music")
        );
        // State files written before this field existed must still load.
        let legacy: Persist = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.library_folder, None);
    }

    #[test]
    fn platform_label_names_the_current_os_and_arch() {
        let label = platform_label();
        let known = ["Windows ", "Android ", "macOS ", "Linux "];
        assert!(
            known.iter().any(|prefix| label.starts_with(prefix)),
            "unexpected platform label {label}"
        );
        assert!(label.ends_with("x64") || label.ends_with("arm64"));
    }

    #[test]
    fn update_version_comparison_orders_release_tags() {
        use std::cmp::Ordering;
        assert_eq!(
            update::compare_release_versions("0.3.1", "0.3.0"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            update::compare_release_versions("0.10.0", "0.9.9"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            update::compare_release_versions("v0.3.1", "0.3.1"),
            Some(Ordering::Equal)
        );
        assert_eq!(
            update::compare_release_versions("0.3.0-beta.6", "0.3.0"),
            Some(Ordering::Less)
        );
        assert_eq!(
            update::compare_release_versions("0.3.1-beta.1", "0.3.1-beta.2"),
            Some(Ordering::Less)
        );
        assert_eq!(update::compare_release_versions("garbage", "0.3.1"), None);
    }

    #[test]
    fn update_picker_skips_drafts_and_orders_by_version() {
        let releases = serde_json::json!([
            { "tag_name": "v0.3.0-beta.6", "draft": false, "prerelease": true },
            { "tag_name": "v0.2.9", "draft": true },
            { "tag_name": "v0.3.1", "draft": false },
            { "no_tag": true }
        ]);
        assert_eq!(
            update::pick_latest_release(&releases).as_deref(),
            Some("v0.3.1")
        );
        assert_eq!(update::pick_latest_release(&serde_json::json!([])), None);
        assert_eq!(
            update::pick_latest_release(
                &serde_json::json!([{ "tag_name": "nightly", "draft": false }])
            ),
            None
        );
    }

    #[test]
    fn update_note_handles_beta_series_and_newer_releases() {
        assert!(
            update::update_note_for("0.3.2", "v0.3.2-beta.2").contains("最新发行版为 0.3.2-beta.2")
        );
        assert!(update::update_note_for("0.3.2", "v0.3.3").contains("发现新版本 0.3.3"));
        assert!(update::update_note_for("0.3.2", "v0.3.2").contains("已是最新版本"));
        assert!(update::update_note_for("0.3.3", "v0.3.2-beta.2").contains("比最新发行版"));
    }

    #[test]
    fn store_tree_groups_plugin_files_and_rejects_unsafe_paths() {
        let sha_a = "a".repeat(40);
        let sha_b = "b".repeat(40);
        let sha_c = "c".repeat(40);
        let tree = serde_json::json!({
            "truncated": false,
            "tree": [
                { "path": "README.md", "type": "blob", "sha": sha_a },
                { "path": "plugins/sulafat.netease/manifest.json", "type": "blob", "sha": sha_a },
                { "path": "plugins/sulafat.netease/entry.lua", "type": "blob", "sha": sha_b },
                { "path": "plugins/sulafat.netease/ncm/wire.lua", "type": "blob", "sha": sha_c },
                { "path": "plugins/sulafat.netease", "type": "tree", "sha": sha_a },
                { "path": "plugins/no-manifest/readme.txt", "type": "blob", "sha": sha_a }
            ]
        });
        let grouped = parse_store_tree(&tree).unwrap();
        assert_eq!(grouped.len(), 1);
        let paths: Vec<&str> = grouped["sulafat.netease"]
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(paths, vec!["entry.lua", "manifest.json", "ncm/wire.lua"]);
        assert_eq!(grouped["sulafat.netease"][2].sha, sha_c);
        let traversal = serde_json::json!({
            "tree": [{ "path": "plugins/evil/../../escape.lua", "type": "blob", "sha": sha_a }]
        });
        assert!(parse_store_tree(&traversal).is_err());
        let binary = serde_json::json!({
            "tree": [
                { "path": "plugins/evil/manifest.json", "type": "blob", "sha": sha_a },
                { "path": "plugins/evil/payload.exe", "type": "blob", "sha": sha_a }
            ]
        });
        assert!(parse_store_tree(&binary).is_err());
        let missing_sha = serde_json::json!({
            "tree": [{ "path": "plugins/evil/manifest.json", "type": "blob" }]
        });
        assert!(parse_store_tree(&missing_sha).is_err());
        assert_eq!(
            github_blob_sha1(b"hello\n"),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
        assert!(valid_plugin_id("sulafat.netease"));
        assert!(!valid_plugin_id("../escape"));
        assert!(valid_store_file("ncm/wire.lua"));
        assert!(valid_store_file("LICENSE"));
        assert!(!valid_store_file("ncm/../wire.lua"));
        assert!(!valid_store_file("payload.exe"));
    }

    #[test]
    fn network_errors_are_mapped_to_friendly_messages() {
        assert_eq!(
            network_error_text("host.http is unavailable on this platform: no HTTPS transport"),
            "当前平台暂不支持联网请求。"
        );
        assert!(
            network_error_text("HTTP transport failed at connect: WinHTTP error 12029")
                .contains("网络连接失败")
        );
        assert!(
            network_error_text("Android HTTPS openConnection: UnknownHostException")
                .contains("网络连接失败")
        );
        assert!(network_error_text("GitHub 返回状态 403").contains("频率限制"));
        assert_eq!(network_error_text("未知错误"), "未知错误");
    }

    #[test]
    fn console_help_and_log_formatting_cover_commands_and_data() {
        let help = console_help_text();
        assert!(help.contains("/help"));
        assert!(help.contains("/clear"));
        assert!(help.contains("/logs"));
        let logs = format_plugin_logs(
            "sulafat.netease",
            vec![
                lilt_lua::LogEntry {
                    level: "warn".into(),
                    message: "slow request".into(),
                    data: serde_json::Value::Null,
                },
                lilt_lua::LogEntry {
                    level: String::new(),
                    message: "done".into(),
                    data: serde_json::json!({"n": 2}),
                },
            ],
        );
        assert_eq!(
            logs,
            "[warn] sulafat.netease: slow request\n[info] sulafat.netease: done {\"n\":2}"
        );
    }

    #[test]
    fn console_logs_keep_the_tail_and_drop_a_cut_line() {
        let mut logs = String::new();
        for index in 0..2000 {
            append_console_logs(&mut logs, &format!("line {index:04}"));
        }
        assert!(logs.chars().count() <= 12_000);
        assert!(logs.lines().all(|line| line.starts_with("line ")));
        assert!(logs.ends_with("line 1999"));
    }

    #[test]
    fn lyric_query_and_match_helpers_pick_the_right_song() {
        assert_eq!(lyric_search_query("晴天", "周杰伦"), "晴天 周杰伦");
        assert_eq!(lyric_search_query("晴天", "未知艺术家"), "晴天");
        assert_eq!(lyric_search_query("", "周杰伦"), "周杰伦");
        assert_eq!(lyric_search_query("  ", "未知艺术家"), "");
        assert_eq!(
            local_media_search_queries("晴天", "周杰伦", "叶惠美"),
            vec!["晴天 周杰伦", "晴天 周杰伦 叶惠美", "晴天 叶惠美", "晴天"]
        );
        assert_eq!(
            local_media_search_queries("晴天", "未知艺术家", "未知专辑"),
            vec!["晴天"]
        );
        assert_eq!(
            local_media_search_queries("晴天", "周杰伦", ""),
            vec!["晴天 周杰伦", "晴天"]
        );
        assert_eq!(
            local_media_search_queries("晴天", "未知艺术家", "叶惠美"),
            vec!["晴天", "晴天 叶惠美"]
        );
        assert!(local_media_search_queries("", "", "").is_empty());
        let songs = serde_json::json!([
            {
                "id": "1",
                "title": "晴天 (Live)",
                "artists": [{ "name": "周杰伦" }],
                "albumName": "演唱会",
                "durationMs": 280000
            },
            {
                "id": "2",
                "title": "晴天",
                "artists": [{ "name": "周杰伦" }],
                "albumName": "叶惠美",
                "durationMs": 269000
            },
            {
                "id": "3",
                "title": "晴天",
                "artists": [{ "name": "翻唱歌手" }],
                "albumName": "翻唱",
                "durationMs": 200000
            }
        ]);
        let songs = songs.as_array().unwrap();
        assert_eq!(
            pick_online_song(songs, "晴天", "周杰伦", "叶惠美", 269_000).as_deref(),
            Some("2")
        );
        assert_eq!(
            pick_online_song(songs, "晴天", "周杰伦", "", 0).as_deref(),
            Some("2")
        );
        assert_eq!(pick_online_song(songs, "七里香", "周杰伦", "", 0), None);
        let wrong_artist = serde_json::json!([
            {
                "id": "9",
                "title": "晴天",
                "artists": [{ "name": "翻唱歌手" }],
                "albumName": "翻唱",
                "durationMs": 269000
            }
        ]);
        assert_eq!(
            pick_online_song(
                wrong_artist.as_array().unwrap(),
                "晴天",
                "周杰伦",
                "叶惠美",
                269000
            ),
            None
        );
        let duration_mismatch = serde_json::json!([
            {
                "id": "10",
                "title": "晴天 (Live)",
                "artists": [{ "name": "周杰伦" }],
                "albumName": "演唱会",
                "durationMs": 420000
            }
        ]);
        assert_eq!(
            pick_online_song(
                duration_mismatch.as_array().unwrap(),
                "晴天",
                "周杰伦",
                "叶惠美",
                269000
            ),
            None
        );
        let exact_beats_containment = serde_json::json!([
            {
                "id": "contain",
                "title": "晴天 (伴奏)",
                "artists": [{ "name": "周杰伦" }],
                "albumName": "叶惠美",
                "durationMs": 269000
            },
            {
                "id": "exact",
                "title": "晴天",
                "artists": [{ "name": "周杰伦" }],
                "albumName": "未知专辑",
                "durationMs": 0
            }
        ]);
        assert_eq!(
            pick_online_song(
                exact_beats_containment.as_array().unwrap(),
                "晴天",
                "周杰伦",
                "叶惠美",
                269000
            )
            .as_deref(),
            Some("exact")
        );
        let array_lines =
            parse_online_lyrics_value(&serde_json::json!([{ "lrc": "[00:01.00]Hi" }]));
        assert_eq!(array_lines[0].text, "Hi");
        let object_lines = parse_online_lyrics_value(&serde_json::json!({
            "lrc": "[00:02.00]Obj",
            "translation": "[00:02.00]对象",
            "romaji": "[00:02.00]Obujekuto"
        }));
        assert_eq!(object_lines[0].text, "Obj");
        assert_eq!(object_lines[0].translation.as_deref(), Some("对象"));
        assert_eq!(object_lines[0].romanization.as_deref(), Some("Obujekuto"));
        let roman_lrc = parse_online_lyrics_value(&serde_json::json!({
            "lrc": "[00:01.00]こんにちは",
            "rlyric": "[00:01.00]konnichiwa"
        }));
        assert_eq!(roman_lrc[0].romanization.as_deref(), Some("konnichiwa"));
        let no_roman = parse_online_lyrics_value(&serde_json::json!({
            "lrc": "[00:01.00]Hello"
        }));
        assert!(no_roman[0].romanization.is_none());
        assert!(parse_online_lyrics_value(&serde_json::json!([])).is_empty());
        let plain = parse_online_lyrics("第一行\n\n第二行\n[ar:未知]\n");
        assert_eq!(plain.len(), 2);
        assert_eq!(plain[0].text, "第一行");
        assert_eq!(plain[1].text, "第二行");
        let rich = concat!(
            "{\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"ariiol\",",
            "\"li\":\"http://p1.music.126.net/a.jpg\",",
            "\"or\":\"orpheus://nm/artist/home?id=1\"}]}\n",
            "{\"c\":[{\"tx\":\"作曲: \"},{\"tx\":\"ariiol\"}]}\n",
            "\n第一行歌词\n第二行歌词\n"
        );
        let rich_lines = parse_online_lyrics(rich);
        assert_eq!(rich_lines.len(), 4);
        assert_eq!(rich_lines[0].text, "作词: ariiol");
        assert_eq!(rich_lines[1].text, "作曲: ariiol");
        assert_eq!(rich_lines[2].text, "第一行歌词");
        assert_eq!(rich_lines[3].text, "第二行歌词");
        let timed_rich = concat!(
            "{\"t\":1500,\"c\":[{\"tx\":\"Hello \"},{\"tx\":\"world\"}]}\n",
            "{\"t\":3000,\"c\":[{\"tx\":\"第二句\"}]}\n"
        );
        let timed = parse_online_lyrics(timed_rich);
        assert_eq!(timed.len(), 2);
        assert_eq!(timed[0].time_ms, 1500);
        assert_eq!(timed[0].text, "Hello world");
        assert_eq!(timed[1].time_ms, 3000);
        assert_eq!(timed[1].text, "第二句");
    }

    #[test]
    fn local_media_lookup_pages_past_decoy_results_and_prefers_the_original() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-local-media-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "test.local-media",
                "name": "Local media test gateway",
                "version": "0.1.0",
                "apiVersion": 1,
                "type": "gateway",
                "provider": "test_local_media",
                "entry": "entry.lua",
                "capabilities": ["search", "lyrics"],
                "permissions": {
                    "network": [],
                    "media": [],
                    "storage": false,
                    "filesystem": false,
                    "data": []
                }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"return {
    call = function(operation, args)
        if operation == "search" then
            if type(args.types) ~= "table"
                or #args.types ~= 1
                or args.types[1] ~= "songs" then
                return { error = { reason = "expected song-only search" } }
            end
            local songs = {}
            if args.query == "晴天 周杰伦" then
                for index = 0, 69 do
                    if index == 66 then
                        songs[#songs + 1] = {
                            id = "original",
                            title = "晴天",
                            artists = {{ name = "周杰伦" }},
                            albumName = "叶惠美",
                            durationMs = 269000,
                        }
                    else
                        songs[#songs + 1] = {
                            id = "decoy-" .. tostring(index),
                            title = "晴天 (Live)",
                            artists = {{ name = "周杰伦" }},
                            albumName = "演唱会",
                            durationMs = 269000,
                        }
                    end
                end
            end
            local offset = tonumber(args.offset) or 0
            local limit = tonumber(args.limit) or 30
            local result = {}
            for index = offset + 1, math.min(#songs, offset + limit) do
                result[#result + 1] = songs[index]
            end
            return { songs = result }
        elseif operation == "lyrics" then
            return {}
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let mut runtime = PluginRuntime::new(&source).unwrap();
        let entry = search_lyric_song_entry(
            &mut runtime,
            "test_local_media",
            "晴天 周杰伦",
            "晴天",
            "周杰伦",
            "叶惠美",
            269_000,
            &CancelToken::new(),
        )
        .unwrap()
        .expect("the original result on a later page should win");
        assert_eq!(entry["id"], "original");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_media_gateway_order_prefers_the_linked_plugin() {
        let ids = vec![
            "first".to_string(),
            "linked".to_string(),
            "third".to_string(),
        ];
        assert_eq!(
            local_media_gateway_order(Some("linked"), &ids),
            vec![1, 0, 2]
        );
        assert_eq!(local_media_gateway_order(None, &ids), vec![0, 1, 2]);
        assert_eq!(
            local_media_gateway_order(Some("missing"), &ids),
            vec![0, 1, 2]
        );
    }

    fn local_media_test_storage_flag(gateway: &LocalMediaGateway, key: &str) -> bool {
        let path = gateway
            .options
            .data_dir
            .as_ref()
            .expect("test gateway data dir")
            .join("storage.json");
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(path).expect("test gateway wrote storage")).unwrap();
        value.get(key).and_then(serde_json::Value::as_bool) == Some(true)
    }

    #[test]
    fn local_media_gateway_fit_keeps_cover_only_sources_when_lyrics_are_also_missing() {
        // A search-only gateway can still supply a missing cover while lyrics
        // are missing at the same time.
        assert_eq!(
            local_media_gateway_fit(true, true, false, true, false, false),
            Some((true, false))
        );
        // Direct lyrics from a linked remote id do not require search.
        assert_eq!(
            local_media_gateway_fit(true, true, false, false, true, true),
            Some((false, true))
        );
        // Without a linked id, a lyrics-only gateway cannot find the song.
        assert_eq!(
            local_media_gateway_fit(false, true, false, false, true, false),
            None
        );
        // Translation-only lookups also require lyrics capability.
        assert_eq!(
            local_media_gateway_fit(false, false, true, true, false, false),
            None
        );
        assert_eq!(
            local_media_gateway_fit(true, true, false, true, true, false),
            Some((true, true))
        );
    }

    #[test]
    fn local_media_cover_only_lookup_tries_later_gateways() {
        let (first, first_dir) = local_media_test_gateway(
            "cover-first",
            "cover_first",
            r#"["search"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "search" then
                        host.storage_set("first_searched", true)
                        return { songs = {} }
                    end
                    return { error = { reason = "unexpected operation" } }
                end,
            }"#,
            None,
        );
        let (second, second_dir) = local_media_test_gateway(
            "cover-second",
            "cover_second",
            r#"["search"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "search" then
                        host.storage_set("second_searched", true)
                        return { songs = {} }
                    end
                    return { error = { reason = "unexpected operation" } }
                end,
            }"#,
            None,
        );
        let outcome = lookup_local_media_worker(
            &[first.clone(), second.clone()],
            "Song",
            "Artist",
            "Album",
            200_000,
            true,
            false,
            false,
            None,
            None,
            &CancelToken::new(),
        );
        assert!(outcome.cover.is_none());
        assert!(outcome.lyric.is_none());
        assert!(local_media_test_storage_flag(&first, "first_searched"));
        assert!(local_media_test_storage_flag(&second, "second_searched"));
        let _ = fs::remove_dir_all(&first_dir);
        let _ = fs::remove_dir_all(&second_dir);
    }

    #[test]
    fn local_media_cover_lookup_continues_after_lyrics_are_found() {
        let (first, first_dir) = local_media_test_gateway(
            "mixed-lyrics",
            "mixed_lyrics",
            r#"["lyrics"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "lyrics" then
                        return { { synced = true, lrc = "[00:01.00]First line" } }
                    end
                    return { error = { reason = "unexpected operation" } }
                end,
            }"#,
            Some("42"),
        );
        let (second, second_dir) = local_media_test_gateway(
            "mixed-cover",
            "mixed_cover",
            r#"["search"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "search" then
                        host.storage_set("cover_search_ran", true)
                        return { songs = {} }
                    end
                    return { error = { reason = "unexpected operation" } }
                end,
            }"#,
            None,
        );
        let outcome = lookup_local_media_worker(
            &[first, second.clone()],
            "Song",
            "Artist",
            "Album",
            200_000,
            true,
            true,
            false,
            None,
            None,
            &CancelToken::new(),
        );
        let lyric = outcome.lyric.unwrap().unwrap();
        assert_eq!(lyric.source, "在线来源 · mixed-lyrics");
        assert!(outcome.cover.is_none());
        assert!(local_media_test_storage_flag(&second, "cover_search_ran"));
        let _ = fs::remove_dir_all(&first_dir);
        let _ = fs::remove_dir_all(&second_dir);
    }

    #[test]
    fn lyric_translation_merge_fills_missing_only_by_timestamp() {
        let mut local = vec![
            LyricEntry {
                time_ms: 1_000,
                text: "Hello".into(),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 3_000,
                text: "World".into(),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 5_000,
                text: "Keep".into(),
                translation: Some("已有翻译".into()),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 9_000,
                text: "Too far".into(),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 0,
                text: "Untimed".into(),
                ..LyricEntry::default()
            },
        ];
        let online = vec![
            LyricEntry {
                time_ms: 1_050,
                text: "Hello".into(),
                translation: Some("你好".into()),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 3_100,
                text: "World".into(),
                translation: Some("世界".into()),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 5_000,
                text: "Keep".into(),
                translation: Some("新翻译".into()),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 7_000,
                text: "Too far".into(),
                translation: Some("无法对齐".into()),
                ..LyricEntry::default()
            },
        ];
        assert!(merge_lyric_translations(&mut local, &online));
        assert_eq!(local[0].text, "Hello");
        assert_eq!(local[0].translation.as_deref(), Some("你好"));
        assert_eq!(local[1].translation.as_deref(), Some("世界"));
        assert_eq!(local[2].translation.as_deref(), Some("已有翻译"));
        assert_eq!(local[3].translation, None);
        assert_eq!(local[4].translation, None);
        assert!(!merge_lyric_translations(&mut local, &online));
    }

    #[test]
    fn lyric_entries_to_lrc_writes_translation_at_the_same_timestamp() {
        let lines = vec![
            LyricEntry {
                time_ms: 1_000,
                text: "Hello".into(),
                translation: Some("你好".into()),
                ..LyricEntry::default()
            },
            LyricEntry {
                time_ms: 2_000,
                text: "World".into(),
                ..LyricEntry::default()
            },
        ];
        let lrc = lyric_entries_to_lrc(&lines);
        assert_eq!(lrc, "[00:01.000]Hello\n[00:01.000]你好\n[00:02.000]World\n");
        let parsed = parse_online_lyrics_value(&serde_json::json!({ "lrc": lrc }));
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Hello");
        assert_eq!(parsed[0].translation.as_deref(), Some("你好"));
        assert_eq!(parsed[1].text, "World");
        assert_eq!(parsed[1].translation, None);
    }

    #[test]
    fn local_media_lookup_uses_linked_gateway_without_searching() {
        let (gateway, dir) = local_media_test_gateway(
            "linked",
            "linked",
            r#"["lyrics"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "lyrics" then
                        if args.platform ~= "linked" or args.id ~= "42" then
                            return { error = { reason = "wrong linked target" } }
                        end
                        return { { synced = true, lrc = "[00:01.00]Original line", translation = "[00:01.00]Translated line" } }
                    end
                    return { error = { reason = "unexpected operation " .. tostring(operation) } }
                end,
            }"#,
            Some("42"),
        );
        let outcome = lookup_local_media_worker(
            &[gateway],
            "Song",
            "Artist",
            "Album",
            200_000,
            false,
            true,
            false,
            None,
            None,
            &CancelToken::new(),
        );
        let lyric = outcome.lyric.unwrap().unwrap();
        assert_eq!(lyric.lines[0].text, "Original line");
        assert_eq!(
            lyric.lines[0].translation.as_deref(),
            Some("Translated line")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn online_lyrics_pure_music_marker_is_distinct_from_missing() {
        let (lines, instrumental) =
            interpret_online_lyrics(&serde_json::json!([{ "pureMusic": true }])).unwrap();
        assert!(lines.is_empty());
        assert!(instrumental);
        assert!(online_lyrics_are_pure_music(
            &serde_json::json!({ "pureMusic": true })
        ));
        assert!(!online_lyrics_are_pure_music(
            &serde_json::json!([{ "lrc": "[00:01.00]Lyrics" }])
        ));
        let (lines, instrumental) =
            interpret_online_lyrics(&serde_json::json!([{ "lrc": "[00:01.00]Lyrics" }])).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(!instrumental);
        assert!(interpret_online_lyrics(&serde_json::json!([])).is_err());
    }

    #[test]
    fn local_media_lookup_reports_pure_music_instead_of_failure() {
        let (gateway, dir) = local_media_test_gateway(
            "pure",
            "pure",
            r#"["lyrics"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "lyrics" then
                        return { { pureMusic = true } }
                    end
                    return { error = { reason = "unexpected operation" } }
                end,
            }"#,
            Some("42"),
        );
        let outcome = lookup_local_media_worker(
            &[gateway],
            "Song",
            "Artist",
            "Album",
            200_000,
            false,
            true,
            false,
            None,
            None,
            &CancelToken::new(),
        );
        let lyric = outcome.lyric.unwrap().unwrap();
        assert!(lyric.instrumental);
        assert!(lyric.lines.is_empty());
        assert!(lyric.note.contains("纯音乐"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn applying_pure_music_clears_busy_and_marks_instrumental() {
        let mut backend = Backend::default();
        backend.state.lyrics_lookup_busy = true;
        backend.apply_online_lyric(OnlineLyric {
            lines: Vec::new(),
            source: "在线来源 · 测试".into(),
            note: "测试插件 标记这首歌为纯音乐，没有歌词。".into(),
            instrumental: true,
        });
        assert!(!backend.state.has_lyrics);
        assert!(backend.state.lyrics_instrumental);
        assert!(!backend.state.lyrics_lookup_busy);
        assert!(backend.state.lyric_note.contains("纯音乐"));

        backend.apply_online_lyric(OnlineLyric {
            lines: vec![LyricEntry {
                time_ms: 1000,
                end_ms: 0,
                text: "Hello".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            }],
            source: "在线来源 · 测试".into(),
            note: "歌词由已启用的插件 测试 提供。".into(),
            instrumental: false,
        });
        assert!(backend.state.has_lyrics);
        assert!(!backend.state.lyrics_instrumental);
        assert!(!backend.state.lyrics_lookup_busy);
    }

    #[test]
    fn local_media_translation_lookup_skips_gateway_without_translation() {
        let (first, first_dir) = local_media_test_gateway(
            "first",
            "first",
            r#"["lyrics"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "lyrics" then
                        return { { synced = true, lrc = "[00:01.00]Original line" } }
                    end
                    return { songs = {} }
                end,
            }"#,
            Some("42"),
        );
        let (second, second_dir) = local_media_test_gateway(
            "second",
            "second",
            r#"["search", "lyrics"]"#,
            r#"return {
                call = function(operation, args)
                    if operation == "search" then
                        local offset = tonumber(args.offset) or 0
                        if offset > 0 then return { songs = {} } end
                        return { songs = { {
                            id = "7",
                            title = "Song",
                            artists = { { name = "Artist" } },
                            albumName = "Album",
                            durationMs = 200000,
                        } } }
                    end
                    if operation == "lyrics" then
                        if args.id ~= "7" then
                            return { error = { reason = "wrong id" } }
                        end
                        return { { synced = true, lrc = "[00:01.00]Original line", translation = "[00:01.00]Translated line" } }
                    end
                    return { error = { reason = "unexpected operation " .. tostring(operation) } }
                end,
            }"#,
            None,
        );
        let outcome = lookup_local_media_worker(
            &[first, second],
            "Song",
            "Artist",
            "Album",
            200_000,
            false,
            false,
            true,
            None,
            None,
            &CancelToken::new(),
        );
        let lyric = outcome.lyric.unwrap().unwrap();
        assert_eq!(lyric.source, "在线来源 · second");
        assert_eq!(
            lyric.lines[0].translation.as_deref(),
            Some("Translated line")
        );
        let _ = fs::remove_dir_all(&first_dir);
        let _ = fs::remove_dir_all(&second_dir);
    }

    #[test]
    fn local_media_retry_classifies_transient_errors_and_keeps_no_lyrics_immediate() {
        assert!(gateway_error_is_transient(&serde_json::json!({
            "error": { "code": 405 }
        })));
        assert!(gateway_error_is_transient(&serde_json::json!({
            "error": { "httpStatus": 429 }
        })));
        assert!(gateway_error_is_transient(&serde_json::json!({
            "error": { "code": 502 }
        })));
        assert!(gateway_error_is_transient(&serde_json::json!({
            "error": { "reason": "Request failed" }
        })));
        assert!(!gateway_error_is_transient(&serde_json::json!({
            "error": { "code": 70 }
        })));
        assert!(!gateway_error_is_transient(&serde_json::json!({
            "error": { "code": 40, "httpStatus": 401 }
        })));
        assert!(
            GatewayCallFailure::Plugin(PluginError::Network("timed out".into())).is_transient()
        );
        assert!(!GatewayCallFailure::Plugin(PluginError::Lua("boom".into())).is_transient());

        let mut calls = 0usize;
        let mut delays = Vec::new();
        let result = retry_gateway_call(
            || {
                calls += 1;
                if calls < 3 {
                    Ok(serde_json::json!({ "error": { "httpStatus": 429 } }))
                } else {
                    Ok(serde_json::json!({ "songs": [] }))
                }
            },
            |delay| delays.push(delay),
        )
        .expect("third attempt should succeed");
        assert_eq!(result["songs"], serde_json::json!([]));
        assert_eq!(calls, 3);
        assert_eq!(
            delays,
            vec![Duration::from_millis(700), Duration::from_millis(1_800)]
        );

        let mut calls = 0usize;
        let failure = retry_gateway_call(
            || {
                calls += 1;
                Ok(serde_json::json!({ "error": { "code": 70 } }))
            },
            |_| unreachable!("no-lyrics errors must not sleep"),
        )
        .err()
        .expect("code 70 is a definitive answer");
        assert_eq!(calls, 1);
        assert_eq!(
            local_media_lyrics_failure_message(failure),
            "在线来源没有提供逐行歌词。"
        );

        let rate_limited = GatewayCallFailure::Gateway(serde_json::json!({
            "error": { "httpStatus": 429 }
        }));
        assert_eq!(
            local_media_lyrics_failure_message(rate_limited),
            "在线歌词请求失败：请求过于频繁，请稍后再试"
        );
        let bad_gateway = GatewayCallFailure::Gateway(serde_json::json!({
            "error": { "code": 502 }
        }));
        assert_eq!(
            local_media_lyrics_failure_message(bad_gateway),
            "在线歌词请求失败：上游响应异常，请稍后再试"
        );
        let search_failure = GatewayCallFailure::Gateway(serde_json::json!({
            "error": { "code": 405 }
        }));
        assert_eq!(
            local_media_search_failure_message(search_failure),
            "在线搜索失败：请求过于频繁，请稍后再试"
        );
    }

    #[test]
    fn back_navigation_walks_pages_and_settings_sections() {
        let mut backend = Backend::default();
        assert!(!backend.has_back_target());
        assert_eq!(backend.pop_back_target(), None);
        backend.navigate(Page::Settings);
        backend.state.settings_section = SettingsSection::Plugins;
        assert!(backend.has_back_target());
        assert_eq!(backend.pop_back_target(), Some(Page::Settings));
        assert_eq!(backend.state.settings_section, SettingsSection::Overview);
        let target = backend.pop_back_target();
        assert_eq!(target, Some(Page::Home));
        backend.state.page = target.unwrap();
        assert!(!backend.has_back_target());
        backend.navigate(Page::Library);
        backend.navigate(Page::Album);
        let target = backend.pop_back_target();
        assert_eq!(target, Some(Page::Library));
        backend.state.page = target.unwrap();
        let target = backend.pop_back_target();
        assert_eq!(target, Some(Page::Home));
        backend.state.page = target.unwrap();
        assert!(!backend.has_back_target());
        backend.navigate(Page::NowPlaying);
        assert!(backend.has_back_target());
        let target = backend.pop_back_target();
        assert_eq!(target, Some(Page::Home));
        backend.state.page = target.unwrap();
        assert!(!backend.has_back_target());
    }

    #[test]
    fn borderless_window_defaults_off_and_round_trips_persist() {
        let mut backend = Backend::default();
        assert!(!backend.publish_snapshot().borderless_window);
        assert_eq!(
            backend.publish_snapshot().borderless_window_supported,
            cfg!(target_os = "windows")
        );
        let saved = Persist {
            borderless_window: true,
            ..Default::default()
        };
        let json = serde_json::to_string(&saved).unwrap();
        let restored: Persist = serde_json::from_str(&json).unwrap();
        assert!(restored.borderless_window);
        let legacy: Persist = serde_json::from_str("{}").unwrap();
        assert!(!legacy.borderless_window);
    }

    #[test]
    fn exit_minimize_choice_defaults_pending_and_round_trips_persist() {
        let mut backend = Backend::default();
        let snapshot = backend.publish_snapshot();
        assert!(!snapshot.exit_minimize);
        assert!(!snapshot.exit_choice_pending);
        assert_eq!(snapshot.tray_supported, !cfg!(target_os = "android"));
        for value in [true, false] {
            let saved = Persist {
                exit_minimize: Some(value),
                ..Default::default()
            };
            let json = serde_json::to_string(&saved).unwrap();
            let restored: Persist = serde_json::from_str(&json).unwrap();
            assert_eq!(restored.exit_minimize, Some(value));
        }
        let legacy: Persist = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.exit_minimize, None);
    }

    #[test]
    fn appearance_defaults_to_follow_system_and_round_trips_persist() {
        let mut backend = Backend::default();
        assert!(matches!(
            backend.publish_snapshot().appearance,
            Appearance::System
        ));
        for (preference, key) in [
            (Appearance::System, "system"),
            (Appearance::Light, "light"),
            (Appearance::Dark, "dark"),
        ] {
            let saved = Persist {
                appearance: Some(key.to_string()),
                ..Default::default()
            };
            let json = serde_json::to_string(&saved).unwrap();
            let restored: Persist = serde_json::from_str(&json).unwrap();
            let roundtrip = appearance_from_key(restored.appearance.as_deref().unwrap());
            assert_eq!(appearance_key(&roundtrip), appearance_key(&preference));
        }
    }

    #[test]
    fn online_quality_defaults_to_exhigh_and_round_trips_persist() {
        let mut backend = Backend::default();
        assert!(matches!(
            backend.publish_snapshot().online_quality,
            OnlineQuality::Exhigh
        ));
        for (preference, key) in [
            (OnlineQuality::Standard, "standard"),
            (OnlineQuality::Higher, "higher"),
            (OnlineQuality::Exhigh, "exhigh"),
            (OnlineQuality::Lossless, "lossless"),
            (OnlineQuality::Hires, "hires"),
        ] {
            let saved = Persist {
                online_quality: Some(key.to_string()),
                ..Default::default()
            };
            let json = serde_json::to_string(&saved).unwrap();
            let restored: Persist = serde_json::from_str(&json).unwrap();
            let roundtrip = online_quality_from_key(restored.online_quality.as_deref().unwrap());
            assert_eq!(online_quality_key(&roundtrip), key);
            assert_eq!(online_quality_key(&preference), key);
        }
    }

    #[test]
    fn disabled_plugins_round_trip_and_old_json_defaults_to_empty() {
        let saved = Persist {
            disabled_plugins: vec!["sulafat.netease".to_string()],
            ..Default::default()
        };
        let json = serde_json::to_string(&saved).unwrap();
        let restored: Persist = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.disabled_plugins, vec!["sulafat.netease"]);
        let old: Persist = serde_json::from_str("{}").unwrap();
        assert!(old.disabled_plugins.is_empty());
    }

    #[test]
    fn plugin_network_grants_round_trip_and_old_json_defaults_to_empty() {
        let mut grants = HashMap::new();
        grants.insert("sulafat.netease".to_string(), true);
        grants.insert("denied.plugin".to_string(), false);
        let saved = Persist {
            plugin_network_grants: grants,
            ..Default::default()
        };
        let json = serde_json::to_string(&saved).unwrap();
        let restored: Persist = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.plugin_network_grants.get("sulafat.netease"),
            Some(&true)
        );
        assert_eq!(
            restored.plugin_network_grants.get("denied.plugin"),
            Some(&false)
        );
        let old: Persist = serde_json::from_str("{}").unwrap();
        assert!(old.plugin_network_grants.is_empty());
    }

    #[test]
    fn complete_snapshots_advance_the_authoritative_revision() {
        let mut backend = Backend::default();
        let first = backend.publish_snapshot();
        assert_eq!(first.backend_revision, 1);
        assert_eq!(backend.revision(), 1);
        // Publishing an unchanged snapshot is a no-op: no revision bump and
        // no snapshot event for the adapter.
        assert!(backend.publish_if_changed().is_none());
        assert_eq!(backend.revision(), 1);
        backend.state.status = "changed".into();
        let second = backend.publish_snapshot();
        assert_eq!(second.backend_revision, 2);
        assert_eq!(backend.revision(), 2);
        assert!(second.status == "changed");
        // The adapter-facing event only names the revision; it never carries a
        // mutable reference to backend internals.
        let event = BackendEvent::SnapshotPublished { revision: 2 };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "snapshot_published");
        assert_eq!(json["revision"], 2);
    }

    fn test_track(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            origin: TrackOrigin::Local {
                path: String::new(),
            },
        }
    }

    fn test_remote_playlist(id: &str, name: &str, count: usize) -> RemotePlaylistRecord {
        let now = now_secs();
        let mut playlist = RemotePlaylistRecord {
            id: remote_playlist_id("test.remote.alpha", "alpha", id),
            remote_id: id.into(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            name: name.into(),
            song_count: count as u64,
            tracks_synced_at: now,
            synced_at: now,
            ..RemotePlaylistRecord::default()
        };
        for index in 0..count {
            playlist.tracks.push(RemotePlaylistTrack {
                id: format!("test.remote.alpha:song:song-{index}"),
                remote_id: format!("song-{index}"),
                plugin_id: "test.remote.alpha".into(),
                provider: "alpha".into(),
                source_name: "Alpha Music".into(),
                title: format!("Song {index}"),
                artist: "Artist".into(),
                album: "Album".into(),
                duration_ms: 1000 + index as u64,
                cover_url: Some(format!("https://example.test/cover-{index}.jpg")),
            });
        }
        playlist
    }

    fn test_indexed(track: Track) -> IndexedTrack {
        let fields = search_fields(&track.title, &track.artist, &track.album);
        IndexedTrack {
            track,
            fields,
            cover: None,
            online_cover: None,
            lyrics: Vec::new(),
            lyric_source: String::new(),
            meta: String::new(),
            track_no: 1,
            year: None,
            album_artist: String::new(),
            content_hash: String::new(),
            file_size: 0,
        }
    }

    #[test]
    fn large_cover_slots_prefer_the_original_file() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-cover-full-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let cover = dir.join("cover.jpg");
        fs::write(&cover, b"jpeg").unwrap();
        let mut item = test_indexed(test_track("cover-id", "Song"));
        item.cover = Some(cover.clone());
        assert_eq!(original_cover_path(&item), Some(cover.clone()));
        assert_eq!(
            full_or_thumb_cover(&item, THUMB_GRID_SIDE),
            Some(cover.clone())
        );
        // An online-completed cover is an original too when the local file
        // carries no embedded artwork.
        item.cover = None;
        item.online_cover = Some(cover.clone());
        assert_eq!(original_cover_path(&item), Some(cover.clone()));
        // A stale path must not be served; small slots can still fall back to
        // the thumbnail.
        item.online_cover = Some(dir.join("missing.jpg"));
        assert_eq!(original_cover_path(&item), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serving_and_planning_a_thumbnail_refreshes_its_lru_timestamp() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let key = format!("lru-thumb-{}-{nanos}", std::process::id());
        let covers = covers_root();
        let thumb_dir = thumb_root().join(THUMB_GRID_SIDE.to_string());
        fs::create_dir_all(&covers).unwrap();
        fs::create_dir_all(&thumb_dir).unwrap();
        let cover = covers.join(format!("{key}.jpg"));
        let thumb = thumb_dir.join(format!("{key}.png"));
        fs::write(&cover, b"jpeg").unwrap();
        fs::write(&thumb, b"png").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        fs::OpenOptions::new()
            .write(true)
            .open(&thumb)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let mut item = test_indexed(test_track(&key, "Song"));
        item.cover = Some(cover.clone());

        // The render path serves the cached thumbnail and bumps its timestamp.
        assert_eq!(display_cover(&item, THUMB_GRID_SIDE), Some(thumb.clone()));
        let touched = fs::metadata(&thumb).unwrap().modified().unwrap();
        assert!(touched > old);

        // The scheduler treats a served thumbnail as used: it is part of the
        // active working set and no regeneration job is queued for it.
        let mut plan = ThumbPlan::new();
        plan.add_track(&item, THUMB_GRID_SIDE, 0);
        assert!(plan.jobs.is_empty());
        assert!(plan.active.contains(&format!("{key}@{THUMB_GRID_SIDE}")));

        let _ = fs::remove_file(&cover);
        let _ = fs::remove_file(&thumb);
    }

    #[test]
    fn thumbnail_cache_limit_presets_round_trip_and_persist() {
        for (mb, limit) in [
            (32, ThumbCacheLimit::Mb32),
            (64, ThumbCacheLimit::Mb64),
            (128, ThumbCacheLimit::Mb128),
            (256, ThumbCacheLimit::Mb256),
        ] {
            assert_eq!(thumb_cache_limit_mb(&limit), mb);
            assert_eq!(thumb_cache_limit_from_mb(mb), limit);
        }
        assert_eq!(default_thumb_cache_limit(), ThumbCacheLimit::Mb64);
        assert_eq!(thumb_cache_limit_from_mb(1), ThumbCacheLimit::Mb32);
        assert_eq!(thumb_cache_limit_from_mb(4096), ThumbCacheLimit::Mb256);

        let mut persist = Persist::default();
        persist.thumb_cache_limit_mb = Some(128);
        let restored: Persist =
            serde_json::from_str(&serde_json::to_string(&persist).unwrap()).unwrap();
        assert_eq!(restored.thumb_cache_limit_mb, Some(128));

        assert!((2..=4).contains(&thumb_decode_workers()));
    }

    #[test]
    fn persist_save_is_atomic_and_corrupt_file_is_backed_up() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-persist-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        fs::write(&path, b"{ not json").unwrap();
        let loaded = load_persist_from(&path);
        assert!(loaded.playlists.is_empty());
        let backups: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().starts_with("state.json.corrupt-"))
                    .unwrap_or(false)
            })
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(&backups[0]).unwrap(), "{ not json");
        let mut persist = Persist::default();
        persist.playlists.push(PlaylistRecord {
            id: "p1".into(),
            name: "List".into(),
            description: String::new(),
            tracks: vec!["t1".into()],
            created_at: 1,
        });
        save_persist_to(&path, &persist);
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(load_persist_from(&path).playlists.len(), 1);
        assert_eq!(fs::read_to_string(&backups[0]).unwrap(), "{ not json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn queue_persistence_round_trips_and_old_state_defaults_to_empty() {
        let mut persist = Persist::default();
        persist.queue_tracks = vec![test_track("a", "A")];
        persist.queue_origins = vec![QueueOrigin::AlbumPlayback];
        persist.queue_current = Some(0);
        persist.play_mode = Some(PlayMode::Shuffle);
        persist.queue_touched_at = 123;
        let json = serde_json::to_string(&persist).unwrap();
        let restored: Persist = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.queue_tracks.len(), 1);
        assert_eq!(restored.queue_tracks[0].id, "a");
        assert_eq!(restored.queue_origins, vec![QueueOrigin::AlbumPlayback]);
        assert_eq!(restored.queue_current, Some(0));
        assert_eq!(restored.play_mode, Some(PlayMode::Shuffle));
        assert_eq!(restored.queue_touched_at, 123);

        let legacy: Persist = serde_json::from_str("{}").unwrap();
        assert!(legacy.queue_tracks.is_empty());
        assert!(legacy.queue_origins.is_empty());
        assert_eq!(legacy.queue_current, None);
        assert_eq!(legacy.play_mode, None);
        assert_eq!(legacy.queue_touched_at, 0);
    }

    #[test]
    fn queue_snapshot_mirrors_local_tracks_and_restores_order_current_and_mode() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.library = vec![
            test_indexed(test_track("local-a", "A")),
            test_indexed(test_track("local-b", "B")),
        ];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        let mut online = test_track("remote-only", "Remote");
        online.origin = TrackOrigin::Local {
            path: "cache/remote-only.bin".into(),
        };
        backend.queue.replace_with_origins(
            vec![
                backend.library[0].track.clone(),
                online,
                backend.library[1].track.clone(),
            ],
            vec![
                QueueOrigin::UserAdded,
                QueueOrigin::AutoQueue,
                QueueOrigin::AlbumPlayback,
            ],
            2,
        );
        backend.queue.set_mode(PlayMode::Shuffle);
        assert!(backend.sync_queue_snapshot(true));
        assert_eq!(
            backend
                .persist
                .queue_tracks
                .iter()
                .map(|track| track.id.as_str())
                .collect::<Vec<_>>(),
            vec!["local-a", "local-b"]
        );
        assert_eq!(
            backend.persist.queue_origins,
            vec![QueueOrigin::UserAdded, QueueOrigin::AlbumPlayback]
        );
        assert_eq!(backend.persist.queue_current, Some(1));
        assert_eq!(backend.persist.play_mode, Some(PlayMode::Shuffle));
        assert!(backend.persist.queue_touched_at > 0);

        let mut restored = Backend::default();
        restored.persist = backend.persist.clone();
        restored.restore_queue_from_persist();
        assert_eq!(restored.queue.len(), 2);
        assert_eq!(restored.queue.current().unwrap().id, "local-b");
        assert_eq!(
            restored.queue.origins(),
            &[QueueOrigin::UserAdded, QueueOrigin::AlbumPlayback]
        );
        assert_eq!(restored.queue.mode(), PlayMode::Shuffle);
        assert_eq!(restored.state.play_mode, PlaybackMode::Shuffle);
    }

    #[test]
    fn queue_signals_distinguish_origins_and_multi_track_albums() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut a1 = test_track("a1", "A1");
        a1.artist = "Artist A".into();
        a1.album = "Album A".into();
        let mut a2 = test_track("a2", "A2");
        a2.artist = "Artist A".into();
        a2.album = "Album A".into();
        let mut b1 = test_track("b1", "B1");
        b1.artist = "Artist B".into();
        b1.album = "Album B".into();
        backend.library = vec![test_indexed(a1), test_indexed(a2), test_indexed(b1)];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        let now = 5_000_000u64;
        backend.persist.queue_touched_at = now;
        let tracks: Vec<Track> = backend
            .library
            .iter()
            .map(|item| item.track.clone())
            .collect();
        backend.queue.replace_with_origins(
            tracks,
            vec![
                QueueOrigin::PlaylistPlayback,
                QueueOrigin::PlaylistPlayback,
                QueueOrigin::UserAdded,
            ],
            2,
        );
        let entries = backend.album_entries();
        let album_a = entries
            .iter()
            .find(|(_, _, card)| card.title == "Album A")
            .unwrap()
            .2
            .id
            .clone();
        let album_b = entries
            .iter()
            .find(|(_, _, card)| card.title == "Album B")
            .unwrap()
            .2
            .id
            .clone();
        let signals = backend.build_queue_signals(&entries, now);
        assert_eq!(signals.current_album.as_deref(), Some(album_b.as_str()));
        assert_eq!(signals.album_scores.get(&album_a).copied(), Some(75.0));
        assert_eq!(signals.album_scores.get(&album_b).copied(), Some(90.0));
        assert!(
            (signals
                .artist_scores
                .get(&recommendation::artist_key("Artist A"))
                .copied()
                .unwrap()
                - 70.0 * 60.0 / 90.0)
                .abs()
                < 0.001
        );
        assert_eq!(
            signals
                .artist_scores
                .get(&recommendation::artist_key("Artist B"))
                .copied(),
            Some(60.0)
        );
        assert!(signals.queued_albums.contains(&album_a));
        assert!(signals.queued_albums.contains(&album_b));
        assert_eq!(signals.age_secs, 0);
        assert!(!signals.shuffle);
    }

    #[test]
    fn queue_commands_track_current_by_position_with_duplicate_ids() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.queue.replace(
            vec![
                test_track("dup", "Z"),
                test_track("b", "B"),
                test_track("dup", "A"),
            ],
            0,
        );
        <Backend as lilt::Commands>::sort_queue(&mut backend, SortKey::Title).unwrap();
        assert_eq!(backend.queue.current_index(), Some(2));
        assert_eq!(backend.queue.current().unwrap().title, "Z");

        backend.queue.replace(
            vec![
                test_track("dup", "A"),
                test_track("x", "X"),
                test_track("dup", "Z"),
            ],
            2,
        );
        <Backend as lilt::Commands>::reorder_queue(&mut backend, 2, 0).unwrap();
        assert_eq!(backend.queue.current_index(), Some(0));
        assert_eq!(backend.queue.current().unwrap().title, "Z");

        backend.queue.replace(
            vec![
                test_track("dup", "A"),
                test_track("x", "X"),
                test_track("dup", "Z"),
            ],
            2,
        );
        <Backend as lilt::Commands>::move_queue_at(&mut backend, 2, -1).unwrap();
        assert_eq!(backend.queue.current_index(), Some(1));
        assert_eq!(backend.queue.current().unwrap().title, "Z");
    }

    #[test]
    fn same_artist_tag_variants_merge_into_one_entry_and_detail() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut spaced = test_track("1", "Song One");
        spaced.artist = "Avicii Martin Garrix Simon Aldred".into();
        spaced.album = "Album One".into();
        let mut comma = test_track("2", "Song Two");
        comma.artist = "Avicii,Martin Garrix,Simon Aldred".into();
        comma.album = "Album Two".into();
        let mut collab_spaced = test_track("3", "Song Three");
        collab_spaced.artist = "Bao The Whale Overspace".into();
        collab_spaced.album = "Album Three".into();
        let mut collab_comma = test_track("4", "Song Four");
        collab_comma.artist = "Bao The Whale,Overspace".into();
        collab_comma.album = "Album Four".into();
        let mut other = test_track("5", "Song Five");
        other.artist = "Andrew Prahlow".into();
        other.album = "Album Five".into();
        backend.library = vec![
            test_indexed(spaced),
            test_indexed(comma),
            test_indexed(collab_spaced),
            test_indexed(collab_comma),
            test_indexed(other),
        ];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();

        let entries = backend.artist_entries();
        assert_eq!(entries.len(), 3);
        let avicii = entries
            .iter()
            .find(|(_, _, row)| row.name.contains("Avicii"))
            .expect("merged Avicii entry");
        assert_eq!(avicii.2.name, "Avicii,Martin Garrix,Simon Aldred");
        assert_eq!(avicii.2.count, "2 首");
        assert_eq!(avicii.2.album_count, "2 张专辑");
        let collab = entries
            .iter()
            .find(|(_, _, row)| row.name.contains("Bao The Whale"))
            .expect("merged collaboration entry");
        assert_eq!(collab.2.name, "Bao The Whale,Overspace");
        assert_eq!(collab.2.count, "2 首");

        backend.selected_artist = avicii.2.name.clone();
        backend.build_artist_detail();
        assert_eq!(backend.filtered, vec![0, 1]);
        assert_eq!(backend.state.artist_meta, "2 首歌曲 · 2 张专辑");
        assert_eq!(
            backend
                .state
                .albums
                .iter()
                .map(|album| album.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Album One", "Album Two"]
        );
    }

    fn test_online_song(
        plugin_id: &str,
        source_name: &str,
        remote_id: &str,
        title: &str,
        artist: &str,
        album: &str,
    ) -> OnlineSong {
        OnlineSong {
            id: format!("{plugin_id}:song:{remote_id}"),
            remote_id: remote_id.into(),
            plugin_id: plugin_id.into(),
            provider: "test".into(),
            source_name: source_name.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_ms: 200_000,
            cover_url: None,
        }
    }

    #[test]
    fn artist_name_matching_and_queries_are_conservative() {
        assert_eq!(artist_search_queries("Taylor Swift"), vec!["Taylor Swift"]);
        assert_eq!(artist_search_queries("  周杰伦  "), vec!["周杰伦"]);
        assert_eq!(
            artist_search_queries("Avicii / Martin Garrix"),
            vec!["Avicii / Martin Garrix", "Avicii", "Martin Garrix"]
        );
        assert_eq!(
            artist_search_queries("BTS (방탄소년단)"),
            vec!["BTS (방탄소년단)", "BTS"]
        );
        assert_eq!(
            artist_search_queries("林俊杰 / 林俊杰"),
            vec!["林俊杰 / 林俊杰", "林俊杰"]
        );
        assert_eq!(
            artist_search_queries("雨良 雨衣"),
            vec!["雨良 雨衣", "雨良", "雨衣"]
        );
        assert_eq!(
            artist_search_queries("周杰伦 方文山"),
            vec!["周杰伦 方文山", "周杰伦", "方文山"]
        );
        // Space-containing single names must stay whole.
        assert_eq!(artist_search_queries("Taylor Swift"), vec!["Taylor Swift"]);
        assert_eq!(artist_search_queries("星野 源"), vec!["星野 源"]);
        assert_eq!(
            artist_search_queries("宇多田 ヒカル"),
            vec!["宇多田 ヒカル"]
        );
        assert_eq!(
            artist_search_queries("张杰 HOYO-MiX"),
            vec!["张杰 HOYO-MiX", "张杰", "HOYO-MiX"]
        );
        assert_eq!(
            artist_search_queries("张杰 / HOYO-MiX"),
            vec!["张杰 / HOYO-MiX", "张杰", "HOYO-MiX"]
        );
        assert_eq!(
            artist_search_queries("周杰伦 Jay Chou"),
            vec!["周杰伦 Jay Chou"]
        );
        let parts = artist_credit_parts("张杰 / HOYO-MiX");
        assert_eq!(parts.len(), 3);
        assert!(parts[0].clickable);
        assert_eq!(parts[0].text, "张杰");
        assert_eq!(parts[0].artist, "张杰");
        assert!(!parts[1].clickable);
        assert_eq!(parts[1].text, "/");
        assert!(parts[2].clickable);
        assert_eq!(parts[2].artist, "HOYO-MiX");
        let parts = artist_credit_parts("张杰 HOYO-MiX");
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|part| part.clickable));
        assert_eq!(parts[0].artist, "张杰");
        assert_eq!(parts[1].artist, "HOYO-MiX");
        assert!(artist_credit_matches("张杰", "张杰 / HOYO-MiX"));
        assert!(artist_credit_matches("HOYO-MiX", "张杰 / HOYO-MiX"));
        assert!(artist_credit_matches("张杰 / HOYO-MiX", "张杰,HOYO-MiX"));
        assert!(artist_credit_matches("张杰", "张杰 HOYO-MiX"));
        assert!(!artist_credit_matches("张杰", "张杰翻唱"));
        assert!(!artist_credit_matches("张杰", "HOYO-MiX"));
        let album = online_album_from_item(
            &serde_json::json!({
                "id": "a1",
                "title": "经过 EP",
                "artists": [{ "name": "张杰" }, { "name": "HOYO-MiX" }],
                "songCount": 3,
                "coverUrl": "https://example.com/album.jpg"
            }),
            "test.plugin",
            "测试网关",
        )
        .unwrap();
        assert_eq!(
            album.cover_url.as_deref(),
            Some("https://example.com/album.jpg")
        );
        assert!(!linked_queries_cover_credit(
            &["雨良 Amala".into()],
            &artist_search_queries("雨良 雨衣")
        ));
        assert!(linked_queries_cover_credit(
            &["雨良 Amala".into(), "雨衣".into()],
            &artist_search_queries("雨良 雨衣")
        ));

        assert_eq!(artist_name_match_score("周杰伦", "周杰伦"), 3);
        assert_eq!(artist_name_match_score("周杰伦", "周杰伦 (Jay Chou)"), 1);
        assert_eq!(artist_name_match_score("sia", "Sia (Artist)"), 1);
        assert_eq!(artist_name_match_score("sia", "Siao"), 0);
        assert_eq!(
            artist_name_match_score("Avicii, Martin Garrix", "Martin Garrix / Avicii"),
            2
        );
        assert_eq!(artist_name_match_score("林俊杰", "周杰伦"), 0);
        assert_eq!(artist_name_match_score("未知艺术家", "未知艺术家"), 3);

        let value = serde_json::json!({ "artists": [
            { "id": "1", "name": "周杰伦翻唱" },
            { "id": "2", "name": "周杰伦", "coverUrl": "https://example.com/artist.jpg" },
            { "id": "3", "name": "周杰伦 (Jay Chou)" }
        ]});
        assert_eq!(
            pick_online_artist(&value, "周杰伦")
                .map(|pick| pick.id)
                .as_deref(),
            Some("2")
        );
        let pick = pick_online_artist(&value, "周杰伦").unwrap();
        assert_eq!(pick.id, "2");
        assert_eq!(
            pick.cover_url.as_deref(),
            Some("https://example.com/artist.jpg")
        );
        let unrelated = serde_json::json!({ "artists": [
            { "id": "1", "name": "Someone Else" }
        ]});
        assert_eq!(pick_online_artist(&unrelated, "周杰伦"), None);
        let missing = serde_json::json!({ "error": { "code": 70 } });
        assert_eq!(pick_online_artist(&missing, "周杰伦"), None);
    }

    #[test]
    fn single_artist_page_includes_collaborations_without_mixing_other_artists() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut solo = test_track("solo-zhang", "Solo Zhang");
        solo.artist = "张杰".into();
        solo.album = "张杰专辑".into();
        let mut collab = test_track("collab-zhang-hoyo", "经过");
        collab.artist = "张杰 / HOYO-MiX".into();
        collab.album = "经过 EP".into();
        let mut hoyo = test_track("solo-hoyo", "Hoyo Solo");
        hoyo.artist = "HOYO-MiX".into();
        hoyo.album = "星穹专辑".into();
        let mut lookalike = test_track("lookalike", "Cover");
        lookalike.artist = "张杰翻唱".into();
        lookalike.album = "翻唱".into();
        backend.library = vec![
            test_indexed(solo),
            test_indexed(collab),
            test_indexed(hoyo),
            test_indexed(lookalike),
        ];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();

        backend.selected_artist = "张杰".into();
        backend.artist_online_requested = "张杰".into();
        backend.build_artist_detail();
        let titles: Vec<&str> = backend
            .filtered
            .iter()
            .map(|&index| backend.library[index].track.title.as_str())
            .collect();
        assert!(titles.contains(&"Solo Zhang"));
        assert!(titles.contains(&"经过"));
        assert!(!titles.contains(&"Cover"));
        assert!(!titles.contains(&"Hoyo Solo"));
        let albums: Vec<&str> = backend
            .state
            .albums
            .iter()
            .map(|album| album.title.as_str())
            .collect();
        assert!(albums.contains(&"张杰专辑"));
        assert!(albums.contains(&"经过 EP"));
        assert!(!albums.contains(&"翻唱"));
        assert!(!albums.contains(&"星穹专辑"));

        let collab_card = backend
            .state
            .albums
            .iter()
            .find(|album| album.title == "经过 EP")
            .unwrap();
        backend.selected_album = collab_card.id.clone();
        backend.build_album_detail();
        assert_eq!(backend.state.detail_artist, "张杰 / HOYO-MiX");
        let parts: Vec<&str> = backend
            .state
            .detail_artist_parts
            .iter()
            .map(|part| part.text.as_str())
            .collect();
        assert_eq!(parts, vec!["张杰", "/", "HOYO-MiX"]);
        assert!(backend.state.detail_artist_parts[0].clickable);
        assert!(!backend.state.detail_artist_parts[1].clickable);
        assert!(backend.state.detail_artist_parts[2].clickable);

        backend.selected_artist = "HOYO-MiX".into();
        backend.artist_online_requested = "HOYO-MiX".into();
        backend.build_artist_detail();
        let titles: Vec<&str> = backend
            .filtered
            .iter()
            .map(|&index| backend.library[index].track.title.as_str())
            .collect();
        assert!(titles.contains(&"Hoyo Solo"));
        assert!(titles.contains(&"经过"));
        assert!(!titles.contains(&"Solo Zhang"));
        assert!(!titles.contains(&"Cover"));
    }

    #[test]
    fn artist_online_worker_aggregates_pages_and_album_tracks() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-artist-online-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "test.artist",
                "name": "Artist test gateway",
                "version": "0.1.0",
                "apiVersion": 1,
                "type": "gateway",
                "provider": "test_artist",
                "entry": "entry.lua",
                "capabilities": ["search"],
                "permissions": {
                    "network": [],
                    "media": [],
                    "storage": false,
                    "filesystem": false,
                    "data": []
                }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"local function page(rows, offset, limit)
    local out = {}
    for index = offset + 1, math.min(#rows, offset + limit) do
        out[#out + 1] = rows[index]
    end
    return out
end

return {
    call = function(operation, args)
        args = args or {}
        if operation == "search" then
            if type(args.types) ~= "table"
                or #args.types ~= 1
                or args.types[1] ~= "artists" then
                return { error = { reason = "expected artist-only search" } }
            end
            if args.query == "林俊杰" then
                return { artists = {
                    { id = "111", name = "林俊杰翻唱" },
                    { id = "111", name = "林俊杰" },
                } }
            end
            if args.query == "JJ Lin" then
                return { artists = { { id = "222", name = "JJ Lin" } } }
            end
            return { artists = {} }
        elseif operation == "artistSongs" then
            local offset = tonumber(args.offset) or 0
            local limit = tonumber(args.limit) or 30
            local rows = {}
            for index = 1, 105 do
                rows[#rows + 1] = {
                    id = "s" .. tostring(index),
                    title = "Song " .. tostring(index),
                    artists = {{ id = args.id, name = "林俊杰" }},
                    albumName = "Album " .. tostring(math.ceil(index / 20)),
                    durationMs = 180000 + index,
                }
            end
            return page(rows, offset, limit)
        elseif operation == "artistAlbums" then
            local offset = tonumber(args.offset) or 0
            local limit = tonumber(args.limit) or 30
            local rows = {}
            for index = 1, 3 do
                rows[#rows + 1] = {
                    id = "a" .. tostring(index),
                    title = "Album " .. tostring(index),
                    artists = {{ id = args.id, name = "林俊杰" }},
                    songCount = index * 10,
                }
            end
            return page(rows, offset, limit)
        elseif operation == "albumSongs" then
            return {
                { id = "as1", title = "Album Song 1", artists = {{ name = "林俊杰" }}, albumName = "Album 1", durationMs = 200000 },
                { id = "as2", title = "Album Song 2", artists = {{ name = "林俊杰" }}, albumName = "Album 1", durationMs = 210000 },
            }
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: "test.artist".into(),
            provider: "test_artist".into(),
            plugin_name: "Artist test gateway".into(),
            source,
            options: RuntimeOptions {
                data_dir: Some(dir.join("plugin-data")),
                ..RuntimeOptions::default()
            },
        };

        let outcome = run_artist_online_worker(
            vec![gateway.clone()],
            "林俊杰".into(),
            Vec::new(),
            &CancelToken::new(),
        );
        assert_eq!(outcome.artist, "林俊杰");
        assert_eq!(outcome.songs.len(), 105);
        assert_eq!(outcome.albums.len(), 3);
        assert_eq!(outcome.providers, 1);
        assert!(outcome.problems.is_empty());
        assert!(!outcome.truncated);
        assert_eq!(outcome.songs[0].id, "test.artist:song:s1");
        assert_eq!(outcome.songs[0].source_name, "Artist test gateway");
        assert_eq!(outcome.songs[0].album, "Album 1");
        assert_eq!(outcome.albums[0].id, "test.artist:album:a1");
        assert_eq!(outcome.albums[0].song_count, 10);
        assert_eq!(outcome.albums[0].source_name, "Artist test gateway");
        let card = online_album_card(&outcome.albums[0]);
        assert!(card.online);
        assert_eq!(card.count, "10 首");
        assert_eq!(card.source, "Artist test gateway");
        assert!(!card.has_cover);
        assert!(artist_online_status_text(&outcome).contains("105 首歌曲 · 3 张专辑"));

        // A collaboration credit resolves each side and de-duplicates rows.
        let both = run_artist_online_worker(
            vec![gateway.clone()],
            "林俊杰 / JJ Lin".into(),
            Vec::new(),
            &CancelToken::new(),
        );
        assert_eq!(both.songs.len(), 105);
        assert_eq!(both.albums.len(), 3);
        assert!(both.problems.is_empty());

        // Unknown names become a source problem instead of failing the page.
        let none = run_artist_online_worker(
            vec![gateway.clone()],
            "Nobody Here".into(),
            Vec::new(),
            &CancelToken::new(),
        );
        assert!(none.songs.is_empty() && none.albums.is_empty());
        assert_eq!(none.problems.len(), 1);
        assert!(none.problems[0].contains("未找到匹配的艺术家"));

        let tracks = run_album_songs_worker(gateway, "a1".into(), &CancelToken::new()).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "test.artist:song:as1");
        assert_eq!(tracks[1].title, "Album Song 2");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn artist_online_worker_keeps_albums_when_song_pages_fail() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-artist-songs-fail-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "test.artist-songs-fail",
                "name": "Artist failing songs gateway",
                "version": "0.1.0",
                "apiVersion": 1,
                "type": "gateway",
                "provider": "test_artist_songs_fail",
                "entry": "entry.lua",
                "capabilities": ["search"],
                "permissions": {
                    "network": [],
                    "media": [],
                    "storage": false,
                    "filesystem": false,
                    "data": []
                }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"return {
    call = function(operation, args)
        args = args or {}
        if operation == "search" then
            return { artists = { { id = "7", name = "Failing Songs" } } }
        elseif operation == "artistSongs" then
            error("songs unavailable")
        elseif operation == "artistAlbums" then
            return { { id = "a1", title = "Still Visible", artists = { { name = "Failing Songs" } }, songCount = 3 } }
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: "test.artist-songs-fail".into(),
            provider: "test_artist_songs_fail".into(),
            plugin_name: "Artist failing songs gateway".into(),
            source,
            options: RuntimeOptions {
                data_dir: Some(dir.join("plugin-data")),
                ..RuntimeOptions::default()
            },
        };
        let outcome = run_artist_online_worker(
            vec![gateway],
            "Failing Songs".into(),
            Vec::new(),
            &CancelToken::new(),
        );
        assert!(outcome.songs.is_empty());
        assert_eq!(outcome.albums.len(), 1);
        assert_eq!(outcome.albums[0].title, "Still Visible");
        assert!(
            outcome
                .problems
                .iter()
                .any(|problem| problem.contains("songs unavailable"))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn artist_online_worker_prefers_linked_remote_artist_names() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-artist-linked-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "test.linked",
                "name": "Linked test gateway",
                "version": "0.1.0",
                "apiVersion": 1,
                "type": "gateway",
                "provider": "test_linked",
                "entry": "entry.lua",
                "capabilities": ["search"],
                "permissions": {
                    "network": [],
                    "media": [],
                    "storage": false,
                    "filesystem": false,
                    "data": []
                }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"return {
    call = function(operation, args)
        args = args or {}
        if operation == "song" then
            return {
                id = args.id,
                title = "Love U",
                artists = {
                    { id = "59372743", name = "雨良 Amala" },
                    { id = "0", name = "雨衣" },
                    { id = "999", name = "方文山" },
                },
            }
        elseif operation == "search" then
            local query = args.query
            if query == "雨良 Amala" then
                return { artists = { { id = "59372743", name = "雨良 Amala" } } }
            elseif query == "雨衣" then
                return { artists = { { id = "97136660", name = "雨衣" } } }
            elseif query == "雨良" then
                return { artists = { { id = "99824667", name = "雨良" } } }
            end
            return { artists = {} }
        elseif operation == "artistSongs" then
            return { {
                id = "s-" .. tostring(args.id),
                title = "Song " .. tostring(args.id),
                artists = { { id = args.id, name = "Artist " .. tostring(args.id) } },
                albumName = "Album",
                durationMs = 180000,
            } }
        elseif operation == "artistAlbums" then
            return {}
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: "test.linked".into(),
            provider: "test_linked".into(),
            plugin_name: "Linked test gateway".into(),
            source,
            options: RuntimeOptions {
                data_dir: Some(dir.join("plugin-data")),
                ..RuntimeOptions::default()
            },
        };
        let hints = vec![ArtistLinkHint {
            plugin_id: "test.linked".into(),
            remote_id: "3347184129".into(),
        }];

        // The linked song's remote credit wins over the ambiguous local split.
        let outcome = run_artist_online_worker(
            vec![gateway.clone()],
            "雨良 雨衣".into(),
            hints.clone(),
            &CancelToken::new(),
        );
        assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
        let ids: Vec<&str> = outcome.songs.iter().map(|song| song.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["test.linked:song:s-59372743", "test.linked:song:s-97136660"]
        );

        // Without a linked song the same credit falls back to its split parts.
        let fallback = run_artist_online_worker(
            vec![gateway],
            "雨良 雨衣".into(),
            Vec::new(),
            &CancelToken::new(),
        );
        let ids: Vec<&str> = fallback.songs.iter().map(|song| song.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["test.linked:song:s-99824667", "test.linked:song:s-97136660"]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn artist_page_shows_local_and_online_catalog_together() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let mut local = test_track("local-1", "晴天");
        local.artist = "周杰伦".into();
        local.album = "叶惠美".into();
        backend.library = vec![test_indexed(local)];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        backend.selected_artist = "周杰伦".into();
        // Pretend the background lookup for this artist already started so
        // building the page does not spawn a real gateway thread.
        backend.artist_online_requested = "周杰伦".into();
        backend.state.page = Page::Artist;
        backend.apply_artist_online(ArtistOnlineOutcome {
            artist: "周杰伦".into(),
            songs: vec![test_online_song(
                "test.plugin",
                "测试网关",
                "o1",
                "告白气球",
                "周杰伦",
                "周杰伦的床边故事",
            )],
            albums: vec![OnlineArtistAlbum {
                id: "test.plugin:album:a1".into(),
                remote_id: "a1".into(),
                plugin_id: "test.plugin".into(),
                source_name: "测试网关".into(),
                title: "最伟大的作品".into(),
                artist: "周杰伦".into(),
                song_count: 12,
                cover_url: None,
                cover_path: None,
            }],
            avatar: None,
            providers: 1,
            problems: Vec::new(),
            truncated: false,
        });

        assert_eq!(backend.state.artist_name, "周杰伦");
        assert!(backend.state.has_tracks);
        assert_eq!(backend.filtered, vec![0]);
        assert!(backend.state.has_albums);
        assert!(backend.state.has_artist_online_tracks);
        assert_eq!(backend.state.artist_online_tracks[0].title, "告白气球");
        assert_eq!(backend.state.artist_online_tracks[0].source, "测试网关");
        assert!(backend.state.has_artist_online_albums);
        assert!(backend.state.artist_online_albums[0].online);
        assert_eq!(backend.state.artist_online_albums[0].source, "测试网关");
        assert_eq!(
            backend.state.artist_meta,
            "1 首歌曲 · 1 张专辑 · 在线 1 首歌曲 · 1 张专辑"
        );
        assert!(
            backend
                .state
                .artist_online_status
                .contains("1 首歌曲 · 1 张专辑")
        );

        // A downloaded avatar from the online lookup reaches the snapshot.
        let avatar = std::env::temp_dir().join("lilt-artist-avatar.jpg");
        backend.apply_artist_online(ArtistOnlineOutcome {
            artist: "周杰伦".into(),
            songs: Vec::new(),
            albums: Vec::new(),
            avatar: Some(avatar),
            providers: 1,
            problems: Vec::new(),
            truncated: false,
        });
        assert!(backend.state.has_artist_cover);
        assert_eq!(
            backend.state.artist_cover.file_name().as_deref(),
            Some("lilt-artist-avatar.jpg")
        );
    }

    #[test]
    fn online_album_picker_requires_exact_title_and_matching_artist() {
        let value = serde_json::json!({ "albums": [
            {
                "id": "wrong-artist",
                "title": "Vessels 2.0",
                "artists": [{ "id": "x", "name": "Someone Else" }],
                "songCount": 2
            },
            {
                "id": "a2",
                "title": "Vessels 2.0",
                "artists": [{ "id": "s", "name": "STARSET" }],
                "songCount": 15
            },
            {
                "id": "a3",
                "title": "Vessels",
                "artists": [{ "id": "s", "name": "STARSET" }],
                "songCount": 10
            }
        ] });
        let picked =
            pick_online_album(&value, "vessels 2.0", "STARSET", "test.plugin", "测试网关").unwrap();
        assert_eq!(picked.remote_id, "a2");
        assert_eq!(picked.id, "test.plugin:album:a2");
        assert_eq!(picked.title, "Vessels 2.0");
        assert_eq!(picked.artist, "STARSET");
        assert_eq!(picked.song_count, 15);
        assert_eq!(picked.source_name, "测试网关");

        // A different artist must not open their album with the same title.
        assert!(
            pick_online_album(
                &value,
                "Vessels 2.0",
                "Other Artist",
                "test.plugin",
                "测试网关"
            )
            .is_none()
        );
        // Similar titles are not enough.
        assert!(
            pick_online_album(
                &value,
                "Vessels 2.0 (Deluxe)",
                "STARSET",
                "test.plugin",
                "测试网关"
            )
            .is_none()
        );
    }

    #[test]
    fn online_album_lookup_resolves_title_and_tracks_through_one_gateway() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-album-lookup-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("plugin-data")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "id": "test.album",
                "name": "Album test gateway",
                "version": "0.1.0",
                "apiVersion": 1,
                "type": "gateway",
                "provider": "test_album",
                "entry": "entry.lua",
                "capabilities": ["search"],
                "permissions": {
                    "network": [],
                    "media": [],
                    "storage": false,
                    "filesystem": false,
                    "data": []
                }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"return {
    call = function(operation, args)
        args = args or {}
        if operation == "search" then
            if type(args.types) ~= "table"
                or #args.types ~= 1
                or args.types[1] ~= "albums" then
                return { error = { reason = "expected album-only search" } }
            end
            if args.query == "Vessels 2.0" or args.query == "Vessels 2.0 STARSET" then
                return { albums = {
                    { id = "wrong", title = "Vessels 2.0", artists = {{ name = "Someone Else" }}, songCount = 2 },
                    { id = "a2", title = "Vessels 2.0", artists = {{ name = "STARSET" }}, songCount = 2, coverUrl = "https://127.0.0.1:9/cover.jpg" },
                    { id = "a3", title = "Vessels", artists = {{ name = "STARSET" }}, songCount = 10 },
                } }
            end
            return { albums = {} }
        elseif operation == "albumSongs" then
            if args.id ~= "a2" then
                error("albumSongs called with the wrong remote album")
            end
            return {
                { id = "as1", title = "Last To Fall", artists = {{ name = "STARSET" }}, albumName = "Vessels 2.0", durationMs = 303000 },
                { id = "as2", title = "Monster", artists = {{ name = "STARSET" }}, albumName = "Vessels 2.0", durationMs = 260000 },
            }
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: "test.album".into(),
            provider: "test_album".into(),
            plugin_name: "Album test gateway".into(),
            source,
            options: RuntimeOptions {
                data_dir: Some(dir.join("plugin-data")),
                ..RuntimeOptions::default()
            },
        };
        let placeholder = OnlineArtistAlbum {
            id: "test.album:album-search:Vessels 2.0".into(),
            remote_id: String::new(),
            plugin_id: "test.album".into(),
            source_name: "Album test gateway".into(),
            title: "Vessels 2.0".into(),
            artist: "STARSET".into(),
            song_count: 0,
            cover_url: None,
            cover_path: None,
        };

        let (album, songs) =
            run_online_album_lookup_worker(gateway, placeholder.clone(), &CancelToken::new())
                .unwrap();
        assert_eq!(album.id, placeholder.id);
        assert_eq!(album.remote_id, "a2");
        assert_eq!(album.title, "Vessels 2.0");
        assert_eq!(album.artist, "STARSET");
        assert_eq!(album.song_count, 2);
        // Resolving the album returns its tracks without downloading the
        // cover first; the cover is a separate background phase.
        assert_eq!(
            album.cover_url.as_deref(),
            Some("https://127.0.0.1:9/cover.jpg")
        );
        assert!(album.cover_path.is_none());
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].id, "test.album:song:as1");
        assert_eq!(songs[0].title, "Last To Fall");
        assert_eq!(songs[1].title, "Monster");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn current_online_album_link_opens_online_album_page() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let song = test_online_song(
            "test.plugin",
            "测试网关",
            "1313318715",
            "Last To Fall",
            "STARSET",
            "Vessels 2.0",
        );
        backend.online_track_cache.insert(
            song.id.clone(),
            OnlineTrackInfo {
                meta: "测试网关 · 在线播放".into(),
                cover_path: None,
                lyric: None,
                lyric_note: String::new(),
                song: song.clone(),
                source_name: "测试网关".into(),
                actual_quality: "standard".into(),
            },
        );
        backend.state.has_current = true;
        backend.state.current_online = true;
        backend.state.current_id = song.id.clone();
        backend.state.current_title = song.title.clone();
        backend.state.current_artist = song.artist.clone();
        backend.state.current_album = song.album.clone();
        backend.lua_enabled = false;

        <Backend as lilt::Commands>::open_album(&mut backend, "Vessels 2.0".into()).unwrap();
        assert_eq!(backend.state.page, Page::Album);
        assert!(backend.state.detail_is_online);
        assert_eq!(backend.state.detail_title, "Vessels 2.0");
        assert_eq!(backend.state.detail_artist, "STARSET");
        assert_eq!(backend.state.detail_meta, "在线专辑 · 测试网关");
        assert_eq!(backend.state.page_label, "");
        assert!(backend.state.detail_online_status.contains("Lua"));
        let pending = backend.online_album_info.clone().unwrap();
        assert!(pending.remote_id.is_empty());
        assert_eq!(pending.id, backend.online_album_requested);

        // Simulate the gateway lookup finishing with the resolved remote
        // album and its tracks.
        let mut resolved = pending.clone();
        resolved.remote_id = "a2".into();
        resolved.song_count = 2;
        backend.apply_online_album_lookup(
            &pending.id,
            Ok((
                resolved,
                vec![
                    song,
                    test_online_song(
                        "test.plugin",
                        "测试网关",
                        "s2",
                        "Monster",
                        "STARSET",
                        "Vessels 2.0",
                    ),
                ],
            )),
        );
        assert_eq!(backend.state.page, Page::Album);
        assert_eq!(backend.state.detail_title, "Vessels 2.0");
        assert_eq!(backend.state.detail_artist, "STARSET");
        assert!(backend.state.has_detail_online_tracks);
        assert_eq!(backend.state.detail_online_tracks.len(), 2);
        assert_eq!(backend.state.detail_online_tracks[0].title, "Last To Fall");
        assert_eq!(backend.state.page_label, "共 2 首");
        let album = backend.online_album_info.as_ref().unwrap();
        assert_eq!(album.id, pending.id);
        assert_eq!(album.remote_id, "a2");
        assert_eq!(backend.online_album_songs.len(), 2);

        // A different album title is still rejected instead of reusing the
        // current song's online album.
        let error = <Backend as lilt::Commands>::open_album(&mut backend, "Another Album".into())
            .unwrap_err();
        assert_eq!(error.code, "unknown_album");
    }

    #[test]
    fn set_play_mode_selects_the_requested_mode_without_cycling() {
        let mut backend = Backend::default();
        backend.initialized = true;
        for (mode, stored, label) in [
            (PlaybackMode::Shuffle, PlayMode::Shuffle, "随机播放"),
            (PlaybackMode::RepeatOne, PlayMode::RepeatOne, "单曲循环"),
            (PlaybackMode::Sequence, PlayMode::Sequence, "顺序播放"),
            (PlaybackMode::RepeatAll, PlayMode::RepeatAll, "列表循环"),
        ] {
            // Keep the persisted mode in step so this command test never
            // writes to a developer's real app data directory.
            backend.persist.play_mode = Some(stored);
            <Backend as lilt::Commands>::set_play_mode(&mut backend, mode.clone()).unwrap();
            assert_eq!(backend.queue.mode(), stored);
            assert_eq!(backend.state.play_mode, mode);
            assert_eq!(backend.state.mode_label, label);
        }
        // Choosing the mode that is already active stays on it.
        backend.persist.play_mode = Some(PlayMode::RepeatOne);
        <Backend as lilt::Commands>::set_play_mode(&mut backend, PlaybackMode::RepeatOne).unwrap();
        assert_eq!(backend.queue.mode(), PlayMode::RepeatOne);
    }

    #[test]
    fn seek_preview_splits_played_buffered_and_uncached_segments() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.current_duration_ms = 200_000;
        backend.current_audio_path = Some(PathBuf::from("streaming-track"));
        let gate = StreamGate::new();
        gate.set_total_bytes(1000);
        gate.set_downloaded(400);
        backend
            .stream_gates
            .insert("streaming-track".into(), gate.clone());
        backend.update_seek_visuals(0, false);
        assert_eq!(backend.state.seek_played_width, 0);
        assert_eq!(backend.state.seek_buffered_width, 400);
        assert_eq!(backend.state.seek_thumb_width, 28);
        assert_eq!(backend.state.seek_thumb_x, 0);

        // A lone far-away sample is only a candidate (Watch fires on mount
        // with a stale draft). A second sample confirms a real drag.
        <Backend as lilt::Commands>::preview_seek(&mut backend, 500.0).unwrap();
        assert!(!backend.state.seek_preview_active);
        <Backend as lilt::Commands>::preview_seek(&mut backend, 520.0).unwrap();
        assert!(backend.state.seek_preview_active);
        assert_eq!(backend.state.seek_preview_label, "1:44");
        assert_eq!(backend.state.seek_played_width, 520);
        assert_eq!(backend.state.seek_buffered_width, 0);
        assert_eq!(backend.state.seek_thumb_width, 36);
        assert_eq!(backend.state.seek_thumb_height, 80);
        assert_eq!(backend.state.seek_thumb_x, 502);
        assert_eq!(backend.state.seek_thumb_y, 0);

        // Dragging backwards inside the cached range restores a buffered segment.
        <Backend as lilt::Commands>::preview_seek(&mut backend, 200.0).unwrap();
        assert_eq!(backend.state.seek_played_width, 200);
        assert_eq!(backend.state.seek_buffered_width, 200);
        assert_eq!(backend.state.seek_preview_label, "0:40");

        // Sync echoes near the actual position are ignored while inactive.
        backend.state.seek_preview_active = false;
        backend.state.progress = 100;
        backend.update_seek_visuals(100, false);
        <Backend as lilt::Commands>::preview_seek(&mut backend, 110.0).unwrap();
        assert!(!backend.state.seek_preview_active);

        // Cached/local tracks are fully buffered, so only played and cached
        // segments remain.
        backend.stream_gates.clear();
        backend.update_seek_visuals(100, false);
        assert_eq!(backend.state.seek_played_width, 100);
        assert_eq!(backend.state.seek_buffered_width, 900);
        assert_eq!(backend.state.seek_thumb_width, 28);
        assert_eq!(backend.state.seek_thumb_x, 86);
        let _ = gate;
    }

    #[test]
    fn online_only_artist_and_album_pages_open_without_local_tracks() {
        let mut backend = Backend::default();
        backend.initialized = true;
        <Backend as lilt::Commands>::open_artist(&mut backend, "Only Online".into()).unwrap();
        assert_eq!(backend.state.page, Page::Artist);
        assert_eq!(backend.state.artist_name, "Only Online");
        assert!(!backend.state.has_tracks);
        assert!(backend.state.artist_online_status.contains("Lua"));

        // An online album card resolves through open_album and lists remote
        // tracks fetched by the background worker.
        backend.lua_enabled = true;
        let album = OnlineArtistAlbum {
            id: "test.plugin:album:a1".into(),
            remote_id: "a1".into(),
            plugin_id: "test.plugin".into(),
            source_name: "测试网关".into(),
            title: "最伟大的作品".into(),
            artist: "周杰伦".into(),
            song_count: 2,
            cover_url: None,
            cover_path: None,
        };
        backend.artist_online_albums = vec![album.clone()];
        <Backend as lilt::Commands>::open_album(&mut backend, album.id.clone()).unwrap();
        assert_eq!(backend.state.page, Page::Album);
        assert!(backend.state.detail_is_online);
        assert_eq!(backend.state.detail_title, "最伟大的作品");
        assert_eq!(backend.state.detail_artist, "周杰伦");
        assert_eq!(backend.state.detail_meta, "在线专辑 · 测试网关");
        assert_eq!(backend.state.detail_count, "2 首");
        assert!(!backend.state.has_tracks);
        // No runtime is installed in this test, so the fetch reports that.
        assert!(backend.state.detail_online_status.contains("未找到可用"));

        backend.online_album_requested = album.id.clone();
        backend.online_album_songs = vec![
            test_online_song(
                "test.plugin",
                "测试网关",
                "as1",
                "第一首",
                "周杰伦",
                "最伟大的作品",
            ),
            test_online_song(
                "test.plugin",
                "测试网关",
                "as2",
                "第二首",
                "周杰伦",
                "最伟大的作品",
            ),
        ];
        backend.build_album_detail();
        assert!(backend.state.has_detail_online_tracks);
        assert_eq!(backend.state.detail_online_tracks.len(), 2);
        assert_eq!(backend.state.detail_online_tracks[1].title, "第二首");
        assert_eq!(backend.state.page_label, "共 2 首");
        assert!(backend.state.detail_online_status.contains("2 首"));
    }

    #[test]
    fn failed_artist_and_album_lookups_retry_when_explicitly_reopened() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = false;
        backend.selected_artist = "Retry Artist".into();
        backend.artist_online_requested = "Retry Artist".into();
        backend.apply_artist_online(ArtistOnlineOutcome {
            artist: "Retry Artist".into(),
            songs: Vec::new(),
            albums: Vec::new(),
            avatar: None,
            providers: 1,
            problems: vec!["timeout".into()],
            truncated: false,
        });
        assert!(backend.artist_online_failed);
        let failed_artist_generation = backend.artist_online_generation;

        // A plain rebuild must not retry a failed lookup.
        backend.build_artist_detail();
        assert_eq!(backend.artist_online_generation, failed_artist_generation);
        assert!(backend.artist_online_failed);

        // Explicitly re-entering the artist page clears the failed marker once
        // and starts a new attempt (Lua is disabled here, so no thread runs).
        <Backend as lilt::Commands>::open_artist(&mut backend, "Retry Artist".into()).unwrap();
        assert_eq!(
            backend.artist_online_generation,
            failed_artist_generation + 1
        );
        assert!(backend.state.artist_online_status.contains("Lua"));
        assert!(!backend.artist_online_failed);
        backend.build_artist_detail();
        assert_eq!(
            backend.artist_online_generation,
            failed_artist_generation + 1
        );

        let album = OnlineArtistAlbum {
            id: "test.plugin:album:a1".into(),
            remote_id: "a1".into(),
            plugin_id: "test.plugin".into(),
            source_name: "测试网关".into(),
            title: "Retry Album".into(),
            artist: "Retry Artist".into(),
            song_count: 2,
            cover_url: None,
            cover_path: None,
        };
        backend.artist_online_albums = vec![album.clone()];
        backend.selected_album = album.id.clone();
        backend.online_album_info = Some(album.clone());
        backend.online_album_requested = album.id.clone();
        backend.online_album_generation = 9;
        backend.state.page = Page::Artist;
        backend.apply_online_album_songs(&album.id, Err("timeout".into()));
        assert!(backend.online_album_failed);
        assert!(backend.state.detail_online_status.contains("加载失败"));
        backend.state.page = Page::Album;

        backend.build_album_detail();
        assert_eq!(backend.online_album_generation, 9);
        assert!(backend.online_album_failed);

        <Backend as lilt::Commands>::open_album(&mut backend, album.id.clone()).unwrap();
        assert_eq!(backend.online_album_generation, 10);
        assert_eq!(backend.online_album_requested, album.id);
        assert!(backend.state.detail_online_status.contains("Lua"));
        assert!(!backend.online_album_failed);
        backend.build_album_detail();
        assert_eq!(backend.online_album_generation, 10);

        // A successful result clears the failure marker.
        backend.apply_online_album_songs(&album.id, Ok(Vec::new()));
        assert!(!backend.online_album_failed);
        assert!(
            backend
                .state
                .detail_online_status
                .contains("没有可显示的曲目")
        );

        backend.artist_online_requested = "Retry Artist".into();
        backend.apply_artist_online(ArtistOnlineOutcome {
            artist: "Retry Artist".into(),
            songs: vec![test_online_song(
                "test.plugin",
                "测试网关",
                "s1",
                "Recovered Song",
                "Retry Artist",
                "Retry Album",
            )],
            albums: Vec::new(),
            avatar: None,
            providers: 1,
            problems: Vec::new(),
            truncated: false,
        });
        assert!(!backend.artist_online_failed);
    }

    #[test]
    fn online_search_and_play_status_stay_independent() {
        let mut backend = Backend::default();
        backend.lua_enabled = true;
        backend.state.online_play_status = "正在播放测试歌曲".into();
        backend.apply_online_search(OnlineSearchOutcome {
            keyword: "test".into(),
            songs: Vec::new(),
            providers: 1,
            problems: Vec::new(),
        });
        assert_eq!(
            backend.state.online_search_status,
            "1 个在线来源没有返回结果。"
        );
        assert_eq!(backend.state.online_play_status, "正在播放测试歌曲");

        backend.state.online_search_status = "搜索摘要保持不变".into();
        backend.online_play_generation = 7;
        backend.handle_online_task(OnlineTaskResult::PlayAudio {
            generation: 7,
            outcome: Err(OnlinePlayFailure {
                source_name: "测试网关".into(),
                message: "timeout".into(),
            }),
        });
        assert_eq!(backend.state.online_search_status, "搜索摘要保持不变");
        assert!(backend.state.online_play_status.contains("播放失败"));
    }

    #[test]
    fn lyrics_lookup_invalidation_clears_busy_once() {
        let mut backend = Backend::default();
        backend.state.lyrics_lookup_busy = true;
        backend.state.lyric_note = "正在查找在线歌词…".into();
        backend.invalidate_lyrics_lookup_state("在线插件已更新，请重新播放以继续查找歌词。");
        assert!(!backend.state.lyrics_lookup_busy);
        assert_eq!(
            backend.state.lyric_note,
            "在线插件已更新，请重新播放以继续查找歌词。"
        );

        // A later invalidation must not overwrite the note of an idle lookup.
        backend.invalidate_lyrics_lookup_state("不应写入");
        assert_eq!(
            backend.state.lyric_note,
            "在线插件已更新，请重新播放以继续查找歌词。"
        );
    }

    #[test]
    fn worker_panics_become_failed_results() {
        assert!(
            catch_worker_panic(|| -> Result<(), String> { panic!("test worker panic") }).is_err()
        );
        assert_eq!(catch_worker_panic(|| 7), Ok(7));
    }

    #[test]
    fn single_releases_with_same_title_and_unrelated_artists_stay_separate() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut first = test_track("1", "Alone");
        first.artist = "Artist A".into();
        first.album = "Alone".into();
        let mut second = test_track("2", "Alone");
        second.artist = "Artist B".into();
        second.album = "Alone".into();
        backend.library = vec![test_indexed(first), test_indexed(second)];
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        let entries = backend.album_entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            backend
                .resolve_album(&album_key("Alone", "Artist A"))
                .unwrap()
                .1,
            vec![0]
        );
        assert_eq!(
            backend
                .resolve_album(&album_key("Alone", "Artist B"))
                .unwrap()
                .1,
            vec![1]
        );
        assert!(backend.resolve_album("Alone").is_err());
    }

    #[test]
    fn multi_track_album_with_same_title_merges_disjoint_artists_and_covers() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut first = test_track("1", "Opening");
        first.artist = "Composer A".into();
        first.album = "Game OST".into();
        let mut second = test_track("2", "Battle Theme");
        second.artist = "Singer B".into();
        second.album = "Game OST".into();
        let mut third = test_track("3", "Ending");
        third.artist = "Band C".into();
        third.album = "Game OST".into();
        let mut first = test_indexed(first);
        let mut second = test_indexed(second);
        let mut third = test_indexed(third);
        first.cover = Some(PathBuf::from("covers/one.jpg"));
        second.cover = Some(PathBuf::from("covers/two.jpg"));
        third.cover = Some(PathBuf::from("covers/three.jpg"));
        backend.library = vec![first, second, third];
        let entries = backend.album_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].2.title, "Game OST");
        assert_eq!(entries[0].2.count, "3 首");
    }

    #[test]
    fn online_current_track_cannot_enter_a_local_playlist() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.persist.playlists.push(PlaylistRecord {
            id: "p1".into(),
            name: "List".into(),
            description: String::new(),
            tracks: Vec::new(),
            created_at: 1,
        });
        backend
            .queue
            .replace(vec![test_track("plugin:song:1", "Online")], 0);
        let error = <Backend as lilt::Commands>::add_current_to_playlist(&mut backend, "p1".into())
            .unwrap_err();
        assert!(error.message.contains("在线歌曲"));
        assert!(backend.persist.playlists[0].tracks.is_empty());
    }

    #[test]
    fn default_library_sort_is_az_with_numbers_and_unknown_last() {
        let mut backend = Backend::default();
        backend.initialized = true;
        assert!(matches!(backend.state.sort_key, SortKey::Title));
        let mut tracks = vec![
            test_track("num", "3AM"),
            test_track("unknown", "未知曲目"),
            test_track("z", "Zebra"),
            test_track("a", "Apple"),
        ];
        tracks[0].artist = "1 Artist".into();
        tracks[1].artist = "未知艺术家".into();
        tracks[2].artist = "Zeta".into();
        tracks[3].artist = "Alpha".into();
        backend.library = tracks.into_iter().map(test_indexed).collect();
        backend.by_id = backend
            .library
            .iter()
            .enumerate()
            .map(|(index, item)| (item.track.id.clone(), index))
            .collect();
        let mut by_title: Vec<usize> = (0..backend.library.len()).collect();
        backend.sort_indices(&mut by_title, SortKey::Title);
        let titles: Vec<&str> = by_title
            .iter()
            .map(|&i| backend.library[i].track.title.as_str())
            .collect();
        assert_eq!(titles, vec!["Apple", "Zebra", "3AM", "未知曲目"]);
        let mut by_artist: Vec<usize> = (0..backend.library.len()).collect();
        backend.sort_indices(&mut by_artist, SortKey::Artist);
        let artists: Vec<&str> = by_artist
            .iter()
            .map(|&i| backend.library[i].track.display_artist())
            .collect();
        assert_eq!(artists, vec!["Alpha", "Zeta", "1 Artist", "未知艺术家"]);
        let albums = backend.album_entries();
        assert_eq!(albums.last().unwrap().2.title, "Album");
    }

    #[test]
    fn queue_pages_render_fifty_rows_and_reorder_within_the_page() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let items: Vec<Track> = (0..120)
            .map(|i| test_track(&format!("t{i}"), &format!("T{i:03}")))
            .collect();
        backend.queue.replace(items, 55);
        backend.refresh_queue_rows();
        assert_eq!(backend.state.queue_rows.len(), 50);
        assert_eq!(backend.state.queue_rows[0].position, 0);
        assert_eq!(backend.state.queue_rows[0].index_label, "01");
        assert_eq!(backend.state.queue_page_label, "第 1 / 3 页");
        assert!(!backend.state.queue_has_prev && backend.state.queue_has_next);
        <Backend as lilt::Commands>::queue_next_page(&mut backend).unwrap();
        assert_eq!(backend.state.queue_rows.len(), 50);
        assert_eq!(backend.state.queue_rows[0].position, 50);
        assert_eq!(backend.state.queue_rows[0].index_label, "51");
        assert_eq!(backend.state.queue_page_label, "第 2 / 3 页");
        assert!(backend.state.queue_has_prev && backend.state.queue_has_next);
        <Backend as lilt::Commands>::reorder_queue_page(&mut backend, 0, 1).unwrap();
        assert_eq!(backend.queue.items()[50].id, "t51");
        assert_eq!(backend.queue.items()[51].id, "t50");
        assert_eq!(
            backend.queue.current().unwrap().id,
            "t55",
            "the playing item keeps playing after a page reorder"
        );
        <Backend as lilt::Commands>::queue_next_page(&mut backend).unwrap();
        assert_eq!(backend.state.queue_rows.len(), 20);
        assert_eq!(backend.state.queue_page_label, "第 3 / 3 页");
        assert!(!backend.state.queue_has_next);
        <Backend as lilt::Commands>::queue_next_page(&mut backend).unwrap();
        assert_eq!(backend.state.queue_page_label, "第 3 / 3 页");
    }

    #[test]
    fn same_album_with_per_track_artists_and_shared_cover_merges() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut first = test_track("1", "One");
        first.artist = "Artist A".into();
        first.album = "Compilation".into();
        let mut second = test_track("2", "Two");
        second.artist = "Artist B".into();
        second.album = "Compilation".into();
        let mut first = test_indexed(first);
        let mut second = test_indexed(second);
        first.cover = Some(PathBuf::from("covers/shared.jpg"));
        second.cover = Some(PathBuf::from("covers/shared.jpg"));
        backend.library = vec![first, second];
        let entries = backend.album_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].2.title, "Compilation");
        assert_eq!(entries[0].2.artist, "群星");
        assert_eq!(entries[0].2.count, "2 首");
    }

    #[test]
    fn collaborative_album_with_different_covers_and_shared_artist_token_merges() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut first = test_track("1", "One");
        first.artist = "雨良 Amala,雨衣".into();
        first.album = "愛 Love U".into();
        let mut second = test_track("2", "Two");
        second.artist = "雨良 雨衣".into();
        second.album = "愛 Love U".into();
        let mut first = test_indexed(first);
        let mut second = test_indexed(second);
        first.cover = Some(PathBuf::from("covers/a.jpg"));
        second.cover = Some(PathBuf::from("covers/b.jpg"));
        backend.library = vec![first, second];
        let entries = backend.album_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].2.artist, "群星");
        assert_eq!(entries[0].2.count, "2 首");
    }

    #[test]
    fn diagnostic_sanitizer_redacts_paths_urls_and_secrets() {
        let input = "path C:\\Users\\alice\\Music\\a.flac url https://example.com/x?token=abc cookie: MUSIC_U=secret; __csrf=xyz token=abc Authorization: Bearer xyz /home/bob/song";
        let roots = vec!["C:\\Users\\alice".to_string()];
        let output = sanitize_diagnostic_text(input, &roots);
        for leaked in ["alice", "bob", "secret", "abc", "xyz", "example.com"] {
            assert!(!output.contains(leaked), "{leaked} leaked in {output}");
        }
        assert!(output.contains("<REDACTED_PATH>"));
        assert!(output.contains("<REDACTED_URL>"));
    }

    #[test]
    fn plugin_folder_lookup_matches_manifest_or_folder_and_skips_hidden() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-plugins-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let good = dir.join("folder.name");
        let backup = dir.join(".backup-x");
        let other = dir.join("other");
        fs::create_dir_all(&good).unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&other).unwrap();
        fs::write(
            good.join("manifest.json"),
            r#"{"id":"sample.plugin","name":"Sample"}"#,
        )
        .unwrap();
        fs::write(
            backup.join("manifest.json"),
            r#"{"id":"sample.plugin","name":"Sample"}"#,
        )
        .unwrap();
        fs::write(other.join("manifest.json"), r#"{"id":"other.plugin"}"#).unwrap();
        assert_eq!(
            plugin_folders_for(&dir, "sample.plugin"),
            vec![good.clone()]
        );
        assert_eq!(plugin_folders_for(&dir, "folder.name"), vec![good]);
        assert!(plugin_folders_for(&dir, "missing").is_empty());
        assert!(safe_plugin_data_component("sample.plugin"));
        assert!(!safe_plugin_data_component("../escape"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_the_last_current_queue_item_stops_instead_of_jumping_back() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend
            .queue
            .replace(vec![test_track("a", "A"), test_track("b", "B")], 1);
        backend.state.has_current = true;
        backend.state.playing = true;
        backend.state.current_id = "b".into();
        <Backend as lilt::Commands>::remove_queue_at(&mut backend, 1).unwrap();
        assert_eq!(backend.queue.len(), 1);
        assert_eq!(backend.queue.current_index(), None);
        assert_eq!(backend.queue.items()[0].id, "a");
        assert!(!backend.state.has_current);
        assert!(!backend.state.playing);
    }

    #[test]
    fn download_current_requires_lua_and_an_online_track() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let error = <Backend as lilt::Commands>::download_current(&mut backend).unwrap_err();
        assert!(error.message.contains("Lua"));
        assert!(backend.state.download_note.contains("Lua"));
        assert!(!backend.state.download_busy);

        backend.lua_enabled = true;
        backend.state.has_current = true;
        backend.state.current_id = "local-track".into();
        backend.state.current_online = false;
        let error = <Backend as lilt::Commands>::download_current(&mut backend).unwrap_err();
        assert!(error.message.contains("本地"));
        assert!(backend.state.download_note.contains("本地"));
        assert!(!backend.state.download_busy);
    }

    #[test]
    fn download_target_uses_document_tree_export_for_saf_libraries() {
        let tree = "content://com.android.externalstorage.documents/tree/primary%3AMusic";
        match download_target_for(tree, None) {
            DownloadTarget::SafTree {
                tree_uri,
                staging_root,
            } => {
                assert_eq!(tree_uri, tree);
                assert!(staging_root.ends_with("downloads"));
            }
            DownloadTarget::Folder(_) => panic!("SAF tree must not be treated as a local folder"),
        }
        match download_target_for("/music", None) {
            DownloadTarget::Folder(dir) => {
                assert_eq!(dir, PathBuf::from("/music").join("Sulafat Download"));
                assert_eq!(
                    download_lyrics_dir(&dir),
                    PathBuf::from("/music").join("Lyrics")
                );
            }
            DownloadTarget::SafTree { .. } => panic!("local folder must not use SAF export"),
        }
        let export = "content://com.android.externalstorage.documents/tree/primary%3ADownload";
        match download_target_for("/music", Some(export)) {
            DownloadTarget::SafTree { tree_uri, .. } => assert_eq!(tree_uri, export),
            DownloadTarget::Folder(_) => panic!("selected SAF export folder must win"),
        }
    }

    #[test]
    fn saf_layout_and_lyric_sidecar_helpers_match_expected_names() {
        assert_eq!(
            SAF_LAYOUT_DIRS,
            ["Logs", "Sulafat Download", "Local Music", "Lyrics"]
        );
        assert_eq!(
            local_lyric_file_name("p a r a d 0 x 1 c", "STARSET"),
            "STARSET - p a r a d 0 x 1 c.lrc"
        );
        assert_eq!(local_lyric_file_name("Song", "未知艺术家"), "Song.lrc");
        let lrc = lyric_entries_to_lrc(&[
            LyricEntry {
                time_ms: 1000,
                end_ms: 0,
                text: "Hello".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 0,
                end_ms: 0,
                text: "plain".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 2500,
                end_ms: 0,
                text: "World".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
        ]);
        assert_eq!(lrc, "[00:01.000]Hello\nplain\n[00:02.500]World\n");
    }

    #[test]
    fn yrc_words_and_translation_are_parsed() {
        let value = serde_json::json!([{
            "lrc": "[00:01.00]Hello world",
            "wordByWord": "[1000,2000](1000,500,0)Hello (1500,500,0)world",
            "translation": "[00:01.00]你好世界"
        }]);
        let lines = parse_online_lyrics_value(&value);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[0].start_ms, 1_000);
        assert_eq!(lines[0].words[0].end_ms, 1_500);
        assert_eq!(lines[0].words[1].start_ms, 1_500);
        assert_eq!(lines[0].words[1].end_ms, 2_000);
        assert_eq!(lines[0].translation.as_deref(), Some("你好世界"));
    }

    #[test]
    fn lyric_lit_path_maps_words_to_unicode_scalar_counts() {
        let mut backend = Backend::default();
        backend.current_lyrics = vec![LyricEntry {
            time_ms: 1_000,
            end_ms: 3_000,
            text: "Hi 你好".into(),
            translation: Some("你好".into()),
            romanization: None,
            words: vec![
                LyricWord {
                    start_ms: 1_000,
                    end_ms: 1_500,
                    text: "Hi ".into(),
                },
                LyricWord {
                    start_ms: 2_000,
                    end_ms: 2_500,
                    text: "你好".into(),
                },
            ],
        }];
        assert_eq!(
            backend.lyric_lit_path(0),
            "1.000 0 1.500 3 2.000 3 2.500 5 3.000 5"
        );
    }

    #[test]
    fn lyric_preview_keeps_current_and_next_line_with_source_flags() {
        let mut backend = Backend::default();
        backend.current_duration_ms = 10_000;
        backend.current_lyrics = vec![
            LyricEntry {
                time_ms: 1_000,
                end_ms: 2_000,
                text: "First".into(),
                translation: Some("第一".into()),
                romanization: Some("fa-suto".into()),
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 3_000,
                end_ms: 4_000,
                text: "Second".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 5_000,
                end_ms: 6_000,
                text: "Third".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 7_000,
                end_ms: 8_000,
                text: "Fourth".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
            LyricEntry {
                time_ms: 9_000,
                end_ms: 10_000,
                text: "Fifth".into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            },
        ];
        backend.sync_lyrics_inner(3_500, true);
        assert_eq!(backend.state.current_lyric_id, "line-1");
        assert_eq!(backend.state.lyric_preview.len(), 4);
        assert_eq!(backend.state.lyric_preview[0].text, "Second");
        assert!(backend.state.lyric_preview[0].active);
        assert_eq!(backend.state.lyric_preview[1].text, "Third");
        assert!(!backend.state.lyric_preview[1].active);
        assert_eq!(backend.state.lyric_preview[2].text, "Fourth");
        assert!(!backend.state.lyric_preview[2].active);
        assert_eq!(backend.state.lyric_preview[3].text, "Fifth");
        assert!(!backend.state.lyric_preview[3].active);
        assert!(backend.state.has_lyrics_translation);
        assert!(backend.state.has_lyrics_romanization);

        backend.current_lyrics.clear();
        backend.sync_lyrics_inner(0, true);
        assert!(backend.state.lyric_preview.is_empty());
        assert!(!backend.state.has_lyrics_translation);
        assert!(!backend.state.has_lyrics_romanization);
    }

    #[test]
    fn lyric_tiers_and_manual_scroll_follow_pause_resume() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.state.has_lyrics = true;
        backend.state.playing = true;
        backend.current_duration_ms = 10_000;
        backend.current_lyrics = ["One", "Two", "Three", "Four"]
            .iter()
            .enumerate()
            .map(|(index, text)| LyricEntry {
                time_ms: index as u64 * 1_000,
                end_ms: (index as u64 + 1) * 1_000,
                text: (*text).into(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            })
            .collect();
        backend.sync_lyrics_inner(1_500, false);
        let distances: Vec<i64> = backend.state.lyrics.iter().map(|l| l.distance).collect();
        assert_eq!(distances, vec![-1, 0, 1, 2]);
        assert_eq!(backend.state.current_lyric_id, "line-1");
        let before = backend.state.lyric_scroll_tick;

        // Manual scrolling pauses auto-follow while the active highlight and
        // tiers keep updating.
        <Backend as lilt::Commands>::set_lyrics_browsing(&mut backend, true).unwrap();
        backend.sync_lyrics_inner(2_500, false);
        assert_eq!(backend.state.current_lyric_id, "line-2");
        assert_eq!(backend.state.lyrics[2].distance, 0);
        assert_eq!(backend.state.lyrics[1].distance, -1);
        assert_eq!(backend.state.lyrics[3].distance, 1);
        assert_eq!(backend.state.lyric_scroll_tick, before);

        // Releasing schedules a delayed resume that re-centres the active line.
        <Backend as lilt::Commands>::set_lyrics_browsing(&mut backend, false).unwrap();
        assert!(backend.lyric_follow_paused);
        assert!(backend.lyric_follow_resume_at.is_some());
        backend.expire_lyric_follow_pause();
        assert_eq!(backend.state.lyric_scroll_tick, before);
        backend.lyric_follow_resume_at = Some(Instant::now() - Duration::from_millis(1));
        backend.expire_lyric_follow_pause();
        assert!(!backend.lyric_follow_paused);
        assert_eq!(backend.state.lyric_scroll_tick, before + 1);

        <Backend as lilt::Commands>::follow_lyrics(&mut backend).unwrap();
        assert_eq!(backend.state.lyric_scroll_tick, before + 2);
    }

    #[test]
    fn favorite_merge_dedups_local_and_online_rows_and_source_detail() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let mut track = test_track("/music/Enemy.flac", "Enemy");
        track.artist = "Imagine Dragons".into();
        track.album = "Arcane".into();
        track.duration_ms = 173_000;
        backend.library = vec![test_indexed(track)];
        backend.by_id.insert("/music/Enemy.flac".into(), 0);
        backend.favorites.insert("/music/Enemy.flac".into());
        backend
            .persist
            .favorite_time
            .insert("/music/Enemy.flac".into(), 200);
        backend.persist.online_favorites.push(OnlineFavoriteRecord {
            id: "sulafat.netease:song:1".into(),
            remote_id: "1".into(),
            plugin_id: "sulafat.netease".into(),
            provider: "netease".into(),
            source_name: "网易云音乐".into(),
            title: "Enemy".into(),
            artist: "Imagine Dragons".into(),
            album: "Arcane".into(),
            duration_ms: 172_500,
            cover_url: None,
            favorited_at: 100,
        });
        backend.state.page = Page::Library;
        backend.state.library_tab = LibraryTab::Favorites;
        backend.rebuild_view();
        assert_eq!(backend.state.tracks.len(), 1);
        let row = &backend.state.tracks[0];
        assert_eq!(row.source, "both");
        assert_eq!(row.source_label, "双源");
        assert!(row.favorite);
        assert!(row.source_detail.contains("本地曲库"));
        assert!(row.source_detail.contains("网易云音乐"));
        assert!(backend.state.status.contains("已合并 1 首"));

        backend
            .open_source_detail_panel("/music/Enemy.flac")
            .unwrap();
        assert!(backend.state.source_detail_open);
        assert_eq!(backend.state.source_detail_origin, "both");
        assert!(backend.state.source_detail_local.contains("Enemy.flac"));
        assert!(backend.state.source_detail_online.contains("网易云音乐"));
    }

    #[test]
    fn qr_image_generator_builds_versioned_png_and_login_requires_lua() {
        let url = "https://music.163.com/login?codekey=abc123";
        let modules = qr_generate_matrix(url).unwrap();
        assert_eq!(modules.len(), 29);
        assert_eq!(
            qr_reed_solomon(&[0x10, 0x20, 0x30, 0x44, 0x55], 26),
            vec![
                0x19, 0x35, 0x65, 0x50, 0x85, 0x42, 0xea, 0xcc, 0x07, 0xb7, 0x80, 0xb0, 0x43, 0x2c,
                0xaa, 0xad, 0xae, 0xf8, 0x48, 0xf5, 0x54, 0x8f, 0xb1, 0xce, 0xb6, 0xf8
            ]
        );
        assert!(modules[0][0] && modules[0][6] && modules[6][0]);
        assert!(!modules[1][1]);
        assert!(modules[3][3]);
        let matrix_hash = |modules: &[Vec<bool>]| {
            let mut hash = 0xcbf29ce484222325u64;
            for row in modules {
                for &bit in row {
                    hash ^= u64::from(bit);
                    hash = hash.wrapping_mul(0x100000001b3);
                }
            }
            hash
        };
        assert_eq!(matrix_hash(&modules), 0x8ca839c7f0c78023);
        assert_eq!(qr_generate_matrix(&"a".repeat(107)).unwrap().len(), 41);
        assert!(qr_generate_matrix(&"a".repeat(272)).is_none());

        // Bilibili scan URLs are ~139 bytes and need a larger version than 5.
        let bili = format!(
            "https://account.bilibili.com/h5/account-h5/auth/scan-web?navhide=1&callback=close&qrcode_key={}&from=main_web",
            "a".repeat(32)
        );
        let bili_modules = qr_generate_matrix(&bili).unwrap();
        assert_eq!(bili_modules.len(), 45);
        assert_eq!(matrix_hash(&bili_modules), 0x68472078d7af33f5);

        let png = qr_png_bytes(url).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert_eq!(width, 296);
        let bili_png = qr_png_bytes(&bili).unwrap();
        assert_eq!(&bili_png[..8], b"\x89PNG\r\n\x1a\n");
        let bili_width = u32::from_be_bytes(bili_png[16..20].try_into().unwrap());
        assert_eq!(bili_width, 424);

        assert_eq!(qr_check_code(&serde_json::json!(803)), Some(803));
        assert_eq!(
            qr_check_code(&serde_json::json!({"code": "801"})),
            Some(801)
        );

        let mut backend = Backend::default();
        backend.initialized = true;
        let error = <Backend as lilt::Commands>::start_qr_login(&mut backend).unwrap_err();
        assert!(error.message.contains("Lua"));
        assert_eq!(backend.state.qr_state, "error");
        assert!(!backend.state.qr_has_image);
    }

    #[test]
    fn unit_tests_never_use_the_real_user_data_directory() {
        if std::env::var_os("LILT_DATA_DIR").is_some_and(|value| !value.is_empty()) {
            return;
        }
        let dir = data_dir();
        assert!(
            dir.starts_with(std::env::temp_dir()),
            "test data dir escaped the temp dir: {}",
            dir.display()
        );
        assert!(
            dir.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("lilt-test-data-")),
            "unexpected test data dir: {}",
            dir.display()
        );
        assert!(cache_root().starts_with(&dir));
    }

    #[test]
    fn qr_login_without_network_grant_reopens_consent_instead_of_upstream_error() {
        let root = std::env::temp_dir().join(format!(
            "lilt-qr-consent-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("manifest.json"),
            r#"{"id":"test.qr.network","name":"QR Network Probe","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"qrprobe","entry":"entry.lua","capabilities":[],"auth":["qr"],"permissions":{"network":["music.163.com"],"storage":false}}"#,
        )
        .unwrap();
        fs::write(
            root.join("entry.lua"),
            r#"return {
  call = function(operation)
    if operation == "describe" then
      return { providers = { { id = "qrprobe", name = "QR Network Probe", auth = { "qr" } } } }
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}
"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&root).unwrap();
        let mut runtime = PluginRuntime::new(&source).unwrap();
        let described = runtime.describe().unwrap();
        let info = parse_provider_describe(&described, Some("qrprobe"))
            .expect("describe should expose the qr provider");
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        backend
            .plugin_provider_info
            .insert("test.qr.network".into(), info);
        backend.plugin_runtimes.push(runtime);
        backend.plugin_network_info.insert(
            "test.qr.network".into(),
            PluginNetworkInfo {
                meta: "QR Network Probe".into(),
                hosts: vec!["music.163.com".into()],
                storage: false,
            },
        );

        let error = <Backend as lilt::Commands>::start_qr_login(&mut backend).unwrap_err();
        assert!(
            error.message.contains("尚未获得联网权限"),
            "{}",
            error.message
        );
        assert_eq!(backend.state.qr_state, "error");
        assert!(backend.state.qr_status.contains("尚未获得联网权限"));
        assert!(backend.state.plugin_consent_pending);
        assert_eq!(backend.state.plugin_consent_id, "test.qr.network");
        assert!(backend.state.plugin_consent_allow);
        assert!(!backend.state.qr_has_image);

        backend.state.plugin_consent_pending = false;
        backend
            .persist
            .plugin_network_grants
            .insert("test.qr.network".into(), false);
        let error = <Backend as lilt::Commands>::start_qr_login(&mut backend).unwrap_err();
        assert!(
            error.message.contains("联网权限已关闭"),
            "{}",
            error.message
        );
        assert!(backend.state.plugin_consent_pending);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn qr_poll_survives_transient_check_failures_until_success() {
        let root = std::env::temp_dir().join(format!(
            "lilt-qr-poll-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("manifest.json"),
            r#"{"id":"test.qr.poll","name":"QR Poll Probe","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"qrprobe","entry":"entry.lua","capabilities":[],"auth":["qr"],"permissions":{"network":[],"storage":false}}"#,
        )
        .unwrap();
        fs::write(
            root.join("entry.lua"),
            r#"local checks = 0
return {
  call = function(operation, args)
    if operation == "qrKey" then
      return { key = "test-key" }
    end
    if operation == "qrUrl" then
      return { url = "https://music.163.com/login?codekey=" .. tostring(args.key) }
    end
    if operation == "qrCheck" then
      checks = checks + 1
      if checks <= 2 then
        return { error = { reason = "Request failed" } }
      end
      if checks == 3 then
        return { code = 802 }
      end
      return { code = 803 }
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}
"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&root).unwrap();
        let mut options = RuntimeOptions::default();
        options.data_dir = Some(root.join("data"));
        let gateway = OnlineGateway {
            plugin_id: "test.qr.poll".into(),
            provider: "qrprobe".into(),
            plugin_name: "QR Poll Probe".into(),
            source,
            options,
        };
        let generation = 7u64;
        let live = Arc::new(AtomicU64::new(generation));
        let (tx, rx) = std::sync::mpsc::channel();
        let handle =
            std::thread::spawn(move || run_qr_login_worker(generation, gateway, live, tx, None));
        let mut saw_ticket = false;
        let mut saw_retrying = false;
        let mut saw_scanned = false;
        let mut saw_success = false;
        let mut error = None;
        while let Ok(OnlineTaskResult::Qr { event, .. }) = rx.recv_timeout(Duration::from_secs(5)) {
            match event {
                QrEvent::Ticket(Ok(_)) => saw_ticket = true,
                QrEvent::Retrying => saw_retrying = true,
                QrEvent::Check(802) => saw_scanned = true,
                QrEvent::Check(803) => {
                    saw_success = true;
                    break;
                }
                QrEvent::Error(message) => {
                    error = Some(message);
                    break;
                }
                _ => {}
            }
        }
        handle.join().unwrap();
        assert_eq!(error, None, "poll errors must stay recoverable");
        assert!(saw_ticket);
        assert!(saw_retrying);
        assert!(saw_scanned);
        assert!(saw_success);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn expired_qr_on_account_page_rearms_a_fresh_ticket() {
        let root = std::env::temp_dir().join(format!(
            "lilt-qr-refresh-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("manifest.json"),
            r#"{"id":"test.qr.refresh","name":"QR Refresh Probe","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"qrprobe","entry":"entry.lua","capabilities":[],"auth":["qr"],"permissions":{"network":[],"storage":false}}"#,
        )
        .unwrap();
        fs::write(
            root.join("entry.lua"),
            r#"return {
  call = function(operation)
    if operation == "describe" then
      return { providers = { { id = "qrprobe", name = "QR Refresh Probe", auth = { "qr" } } } }
    end
    if operation == "qrKey" then
      return { error = { reason = "Request failed" } }
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}
"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&root).unwrap();
        let mut runtime = PluginRuntime::new(&source).unwrap();
        let described = runtime.describe().unwrap();
        let info = parse_provider_describe(&described, Some("qrprobe"))
            .expect("describe should expose the qr provider");
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        backend
            .plugin_provider_info
            .insert("test.qr.refresh".into(), info);
        backend.plugin_runtimes.push(runtime);
        backend
            .persist
            .plugin_network_grants
            .insert("test.qr.refresh".into(), true);
        backend.state.page = Page::Settings;
        backend.state.settings_section = SettingsSection::Account;
        backend.state.qr_state = "waiting".into();
        let before = backend.qr_login_generation;
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: before,
            event: QrEvent::Check(800),
        });
        assert_eq!(backend.qr_login_generation, before + 1);
        assert_ne!(backend.state.qr_status, "二维码已过期或失效，请刷新二维码");

        // Leaving the account page on expiry must not start a new worker.
        backend.state.page = Page::Home;
        backend.state.qr_state = "waiting".into();
        backend.qr_login_generation = 10;
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 10,
            event: QrEvent::Check(800),
        });
        assert_eq!(backend.qr_login_generation, 10);
        assert_eq!(backend.state.qr_state, "expired");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn qr_state_machine_recovers_from_retry_and_never_rolls_back_terminal_states() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        backend.qr_login_generation = 5;
        backend.state.qr_state = "waiting".into();
        backend.state.qr_status = "等待扫码".into();
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Retrying,
        });
        assert!(backend.state.qr_status.contains("网络不稳定"));
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Recovered,
        });
        assert_eq!(backend.state.qr_status, "等待扫码");
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Check(802),
        });
        assert_eq!(backend.state.qr_state, "scanned");
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Check(801),
        });
        assert_eq!(
            backend.state.qr_state, "scanned",
            "scanned must not roll back to waiting"
        );
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Check(999),
        });
        assert_eq!(backend.state.qr_state, "error");
        assert!(backend.state.qr_status.contains("999"));

        // A late event must not overwrite the successful terminal state.
        backend.state.qr_state = "success".into();
        backend.state.qr_status = "登录成功，正在读取账号…".into();
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Check(801),
        });
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Check(800),
        });
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 5,
            event: QrEvent::Error("late".into()),
        });
        assert_eq!(backend.state.qr_state, "success");
        assert_eq!(backend.state.qr_status, "登录成功，正在读取账号…");

        // Polling timeout is not a server-confirmed expiry and never re-arms.
        backend.state.qr_state = "waiting".into();
        backend.state.qr_has_image = true;
        backend.qr_login_generation = 6;
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 6,
            event: QrEvent::PollTimeout,
        });
        assert_eq!(backend.state.qr_state, "unavailable");
        assert!(!backend.state.qr_has_image);
        assert_eq!(backend.qr_login_generation, 6);
    }

    #[test]
    fn qr_check_error_classification_keeps_business_errors_fatal() {
        assert!(qr_check_error_is_retryable(&serde_json::json!({
            "error": {"reason": "Request failed"}
        })));
        assert!(qr_check_error_is_retryable(&serde_json::json!({
            "error": {"code": 429}
        })));
        assert!(qr_check_error_is_retryable(&serde_json::json!({
            "error": {"code": 502}
        })));
        assert!(qr_check_error_is_retryable(&serde_json::json!({
            "error": {"httpStatus": 503}
        })));
        assert!(!qr_check_error_is_retryable(&serde_json::json!({
            "error": {"code": 400}
        })));
        assert!(!qr_check_error_is_retryable(&serde_json::json!({
            "error": {"code": 70}
        })));
        assert!(!qr_check_error_is_retryable(&serde_json::json!({
            "error": {"httpStatus": 401}
        })));
    }

    #[test]
    fn qr_poll_without_any_server_answer_reports_timeout_not_expiry() {
        let root = std::env::temp_dir().join(format!(
            "lilt-qr-timeout-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("manifest.json"),
            r#"{"id":"test.qr.timeout","name":"QR Timeout Probe","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"qrprobe","entry":"entry.lua","capabilities":[],"auth":["qr"],"permissions":{"network":[],"storage":false}}"#,
        )
        .unwrap();
        fs::write(
            root.join("entry.lua"),
            r#"return {
  call = function(operation, args)
    if operation == "qrKey" then
      return { key = "test-key" }
    end
    if operation == "qrUrl" then
      return { url = "https://music.163.com/login?codekey=" .. tostring(args.key) }
    end
    if operation == "qrCheck" then
      return { error = { code = 429 } }
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}
"#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&root).unwrap();
        let mut options = RuntimeOptions::default();
        options.data_dir = Some(root.join("data"));
        let gateway = OnlineGateway {
            plugin_id: "test.qr.timeout".into(),
            provider: "qrprobe".into(),
            plugin_name: "QR Timeout Probe".into(),
            source,
            options,
        };
        let generation = 11u64;
        let live = Arc::new(AtomicU64::new(generation));
        let (tx, rx) = std::sync::mpsc::channel();
        let handle =
            std::thread::spawn(move || run_qr_login_worker(generation, gateway, live, tx, None));
        let mut saw_retrying = false;
        let mut saw_timeout = false;
        let mut saw_check = false;
        let mut error = None;
        while let Ok(OnlineTaskResult::Qr { event, .. }) = rx.recv_timeout(Duration::from_secs(5)) {
            match event {
                QrEvent::Retrying => saw_retrying = true,
                QrEvent::PollTimeout => {
                    saw_timeout = true;
                    break;
                }
                QrEvent::Check(_) => saw_check = true,
                QrEvent::Error(message) => {
                    error = Some(message);
                    break;
                }
                _ => {}
            }
        }
        handle.join().unwrap();
        assert_eq!(error, None);
        assert!(saw_retrying);
        assert!(saw_timeout);
        assert!(!saw_check, "no server answer must not fabricate a status");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn qr_success_refresh_runs_once_and_reports_account_read_failure() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        backend.qr_login_generation = 3;
        backend.state.qr_state = "waiting".into();
        backend.qr_session_refreshing = true;
        backend.handle_online_task(OnlineTaskResult::Qr {
            generation: 3,
            event: QrEvent::Check(803),
        });
        assert_eq!(backend.state.qr_state, "waiting");

        backend.qr_session_refreshing = true;
        backend.state.qr_state = "success".into();
        backend.state.qr_status = "登录成功，正在读取账号…".into();
        backend.online_session_generation = 7;
        backend.handle_online_task(OnlineTaskResult::Session {
            generation: 7,
            outcome: Err("network down".into()),
        });
        assert_eq!(backend.state.qr_state, "error");
        assert!(backend.state.qr_status.contains("读取账号失败"));
        assert!(!backend.qr_session_refreshing);
    }

    #[test]
    fn account_gateway_selection_persists_and_scopes_login_capabilities() {
        let root = std::env::temp_dir().join(format!(
            "lilt-gateways-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let write_gateway = |folder: &str, id: &str, provider: &str, name: &str, auth: &str| {
            let dir = root.join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                format!(
                    r#"{{"id":"{id}","name":"{name}","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"{provider}","entry":"entry.lua","capabilities":["search","favorites"],"auth":[{auth}],"permissions":{{"network":[],"storage":false}}}}"#
                ),
            )
            .unwrap();
            fs::write(
                dir.join("entry.lua"),
                format!(
                    r#"return {{
  call = function(op)
    if op == "describe" then
      return {{ providers = {{ {{ id = "{provider}", name = "{name}", auth = {{ {auth} }}, capabilities = {{ "search", "favorites" }} }} }} }}
    elseif op == "session" then
      return nil
    elseif op == "logout" then
      return true
    end
    error("unsupported operation: " .. tostring(op))
  end,
}}"#
                ),
            )
            .unwrap();
        };
        write_gateway("gateway-a", "test.gateway.a", "ga", "网关 A", "\"cookie\"");
        write_gateway("gateway-b", "test.gateway.b", "gb", "网关 B", "\"qr\"");
        write_gateway("gateway-c", "test.gateway.c", "gc", "网关 C", "\"sms\"");

        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        for (folder, id) in [
            ("gateway-a", "test.gateway.a"),
            ("gateway-b", "test.gateway.b"),
            ("gateway-c", "test.gateway.c"),
        ] {
            let source = PluginSource::load_dir(&root.join(folder)).unwrap();
            let mut runtime = PluginRuntime::new(&source).unwrap();
            let described = runtime.describe().unwrap();
            if let Some(info) =
                parse_provider_describe(&described, runtime.manifest().provider.as_deref())
            {
                backend.plugin_provider_info.insert(id.to_string(), info);
            }
            backend.plugin_runtimes.push(runtime);
        }
        backend.refresh_online_provider_name();
        assert_eq!(backend.state.account_gateways.len(), 3);
        assert!(backend.state.show_account_gateway_picker);
        // Legacy fallback still prefers the cookie-capable gateway first.
        assert_eq!(backend.account_gateway_index(), Some(0));
        assert!(backend.state.online_cookie_supported);
        assert!(!backend.state.online_qr_supported);
        assert_eq!(
            backend
                .state
                .account_gateways
                .iter()
                .find(|row| row.selected)
                .map(|row| row.id.as_str()),
            Some("test.gateway.a")
        );

        Backend::select_online_gateway(&mut backend, "test.gateway.b".into()).unwrap();
        assert_eq!(
            backend.persist.account_gateway.as_deref(),
            Some("test.gateway.b")
        );
        assert_eq!(backend.account_gateway_index(), Some(1));
        assert_eq!(backend.state.online_provider, "网关 B");
        assert!(backend.state.online_qr_supported);
        assert!(!backend.state.online_cookie_supported);
        assert_eq!(
            backend
                .state
                .account_gateways
                .iter()
                .find(|row| row.selected)
                .map(|row| row.id.as_str()),
            Some("test.gateway.b")
        );
        let error =
            <Backend as lilt::Commands>::online_login(&mut backend, "cookie=x".into()).unwrap_err();
        assert!(error.message.contains("Cookie"));

        // Any future sign-in method (for example SMS) is a selectable gateway
        // without adding platform-specific code to the host.
        Backend::select_online_gateway(&mut backend, "test.gateway.c".into()).unwrap();
        assert_eq!(backend.account_gateway_index(), Some(2));
        assert_eq!(backend.state.online_provider, "网关 C");
        assert!(!backend.state.online_qr_supported);
        assert!(!backend.state.online_cookie_supported);
        Backend::select_online_gateway(&mut backend, "test.gateway.b".into()).unwrap();
        assert_eq!(backend.account_gateway_index(), Some(1));
        assert_eq!(backend.state.online_provider, "网关 B");
        assert!(Backend::select_online_gateway(&mut backend, "missing".into()).is_err());
        backend.refresh_online_provider_name();
        assert_eq!(backend.account_gateway_index(), Some(1));
        assert_eq!(backend.state.online_provider, "网关 B");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn provider_describe_reads_declared_auth_methods() {
        let info = parse_provider_describe(
            &serde_json::json!({
                "providers": [{
                    "id": "sample",
                    "name": "示例音源",
                    "auth": ["QR", "cookie", "sms"]
                }]
            }),
            Some("sample"),
        )
        .unwrap();
        assert_eq!(info.auth, vec!["qr", "cookie", "sms"]);
    }

    fn write_test_flac(path: &Path) {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"fLaC");
        bytes.push(0x00);
        bytes.extend_from_slice(&[0x00, 0x00, 0x22]);
        bytes.extend_from_slice(&4096u16.to_be_bytes());
        bytes.extend_from_slice(&4096u16.to_be_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let packed: u64 = (44_100u64 << 44) | (1u64 << 41) | (15u64 << 36) | 44_100u64;
        bytes.extend_from_slice(&packed.to_be_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        bytes.push(0x81);
        bytes.extend_from_slice(&[0x00, 0x00, 0x40]);
        bytes.extend_from_slice(&[0u8; 64]);
        bytes.extend_from_slice(&[0u8; 64]);
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn download_tags_use_gateway_song_album_and_prefer_synced_lyrics() {
        let song = OnlineSong {
            id: "sulafat.netease:song:1".into(),
            remote_id: "1".into(),
            plugin_id: "sulafat.netease".into(),
            provider: "netease".into(),
            source_name: "网易云音乐".into(),
            title: "p a r a d 0 x 1 c".into(),
            artist: "STARSET".into(),
            album: "未知专辑".into(),
            duration_ms: 2500,
            cover_url: Some("https://p1.music.126.net/cover.jpg".into()),
        };
        let mut tags = download_tags_from_song(&song);
        assert_eq!(tags.title.as_deref(), Some("p a r a d 0 x 1 c"));
        assert_eq!(tags.artist.as_deref(), Some("STARSET"));
        assert_eq!(tags.album, None);
        assert_eq!(tags.album_artist.as_deref(), Some("STARSET"));

        let album_id = apply_download_song_value(
            &mut tags,
            &serde_json::json!({
                "title": "p a r a d 0 x 1 c",
                "artists": [{"id": "1", "name": "STARSET"}],
                "albumName": "HORIZONS",
                "albumId": "123",
                "coverUrl": "https://p1.music.126.net/hd.jpg"
            }),
        );
        assert_eq!(album_id.as_deref(), Some("123"));
        assert_eq!(tags.album.as_deref(), Some("HORIZONS"));
        assert_eq!(
            tags.cover_url.as_deref(),
            Some("https://p1.music.126.net/hd.jpg")
        );
        assert_eq!(
            gateway_u64(&serde_json::json!({"year": 2021}), "year"),
            Some(2021)
        );
        let lyrics = download_lyrics_text(&serde_json::json!([
            {"synced": false, "lrc": "[00:01.00]plain"},
            {"synced": true, "lrc": "[00:01.00]synced", "translation": "[00:01.00]翻译"}
        ]));
        assert_eq!(
            lyrics.as_deref(),
            Some("[00:01.000]synced\n[00:01.000]翻译")
        );
        let rich = download_lyrics_text(&serde_json::json!([{
            "synced": true,
            "lrc": "{\"t\":0,\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"A\"}]}\n[00:04.10]Hello",
            "translation": "[00:04.10]你好"
        }]));
        assert_eq!(
            rich.as_deref(),
            Some("作词: A\n[00:04.100]Hello\n[00:04.100]你好")
        );
        let yrc_only = download_lyrics_text(&serde_json::json!([{
            "synced": true,
            "wordByWord": "[1000,2000](1000,500,0)Hello (1500,500,0)world"
        }]));
        assert_eq!(yrc_only.as_deref(), Some("[00:01.000]Hello world"));
    }

    #[test]
    fn download_tag_writer_embeds_metadata_and_cover_into_flac() {
        use lofty::file::TaggedFileExt;
        use lofty::probe::Probe;
        use lofty::tag::Accessor;

        let dir = std::env::temp_dir().join(format!(
            "lilt-download-tags-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("STARSET - p a r a d 0 x 1 c.flac.part");
        write_test_flac(&path);
        let tags = DownloadTags {
            title: Some("p a r a d 0 x 1 c".into()),
            artist: Some("STARSET".into()),
            album: Some("HORIZONS".into()),
            album_artist: Some("STARSET".into()),
            year: Some(2021),
            lyrics: Some("[00:01.00]synced".into()),
            cover_url: None,
        };
        let cover = b"\x89PNG\r\n\x1a\ncover-bytes";
        write_download_tags(
            &path,
            &tags,
            Some((cover.as_slice(), lofty::picture::MimeType::Png)),
        )
        .unwrap();

        let tagged = Probe::open(&path)
            .unwrap()
            .guess_file_type()
            .unwrap()
            .read()
            .unwrap();
        let tag = tagged.primary_tag().expect("FLAC vorbis comments");
        assert_eq!(tag.title().as_deref(), Some("p a r a d 0 x 1 c"));
        assert_eq!(tag.artist().as_deref(), Some("STARSET"));
        assert_eq!(tag.album().as_deref(), Some("HORIZONS"));
        assert_eq!(tag.year(), Some(2021));
        assert_eq!(
            tag.get_string(&lofty::tag::ItemKey::AlbumArtist),
            Some("STARSET")
        );
        assert_eq!(
            tag.get_string(&lofty::tag::ItemKey::Lyrics),
            Some("[00:01.00]synced")
        );
        let pictures = tag.pictures();
        assert_eq!(pictures.len(), 1);
        assert_eq!(
            pictures[0].pic_type(),
            lofty::picture::PictureType::CoverFront
        );
        assert_eq!(pictures[0].data(), cover.as_slice());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saf_exported_file_matches_numbered_duplicate_names() {
        assert_eq!(
            saf_exported_file_number("Artist - Song.flac", "Artist - Song.flac"),
            Some(0)
        );
        assert_eq!(
            saf_exported_file_number("Artist - Song (2).flac", "Artist - Song.flac"),
            Some(2)
        );
        assert_eq!(
            saf_exported_file_number("Artist - Song (10).flac", "Artist - Song.flac"),
            Some(10)
        );
        assert_eq!(
            saf_exported_file_number("Artist - Song (1).flac", "Artist - Song.flac"),
            None
        );
        assert_eq!(
            saf_exported_file_number("Artist - Song (2).mp3", "Artist - Song.flac"),
            None
        );
        assert_eq!(
            saf_exported_file_number("Other.flac", "Artist - Song.flac"),
            None
        );
    }

    #[test]
    fn online_download_names_are_sanitized_and_deduplicated() {
        let song = OnlineSong {
            id: "sulafat.netease:song:1".into(),
            remote_id: "1".into(),
            plugin_id: "sulafat.netease".into(),
            provider: "netease".into(),
            source_name: "网易云音乐".into(),
            title: "A/B:C*?\"<>|".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            cover_url: None,
        };
        assert_eq!(online_download_stem(&song), "Artist - A_B_C______");
        let unknown = OnlineSong {
            artist: "未知艺术家".into(),
            title: "Song".into(),
            ..song.clone()
        };
        assert_eq!(online_download_stem(&unknown), "Song");

        let dir = std::env::temp_dir().join(format!(
            "lilt-download-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        let first = unique_download_path(&dir, "Artist - Song", "flac");
        assert_eq!(first.file_name().unwrap(), "Artist - Song.flac");
        fs::write(&first, b"bytes").unwrap();
        let second = unique_download_path(&dir, "Artist - Song", "flac");
        assert_eq!(second.file_name().unwrap(), "Artist - Song (2).flac");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_lyric_sidecar_matches_audio_stem_and_numbered_names() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-download-lyrics-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let download = dir.join(DOWNLOAD_FOLDER_NAME);
        let lyrics = download_lyrics_dir(&download);
        assert_eq!(lyrics, dir.join("Lyrics"));
        write_lyric_file_in_folder(&lyrics, "STARSET - Song.lrc", "[00:01.00]synced").unwrap();
        assert_eq!(
            fs::read_to_string(lyrics.join("STARSET - Song.lrc")).unwrap(),
            "[00:01.00]synced"
        );
        // An existing lyric file is kept, matching Android's SAF export.
        write_lyric_file_in_folder(&lyrics, "STARSET - Song.lrc", "[00:02.00]updated").unwrap();
        assert_eq!(
            fs::read_to_string(lyrics.join("STARSET - Song.lrc")).unwrap(),
            "[00:01.00]synced"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_layout_migrates_legacy_downloads_without_overwriting() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-local-layout-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let legacy = dir.join(LEGACY_DOWNLOAD_FOLDER_NAME);
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("Song.flac"), b"audio").unwrap();
        fs::write(legacy.join("Song.lrc"), "[00:01.00]legacy").unwrap();
        fs::write(legacy.join("Same.lrc"), "[00:01.00]same").unwrap();
        fs::create_dir_all(dir.join(SAF_LYRICS_FOLDER_NAME)).unwrap();
        fs::write(dir.join("Lyrics").join("Same.lrc"), "[00:01.00]same").unwrap();
        fs::create_dir_all(dir.join(DOWNLOAD_FOLDER_NAME)).unwrap();
        fs::write(
            dir.join("Sulafat Download").join("Song.flac"),
            b"other audio",
        )
        .unwrap();

        ensure_local_layout(&dir);

        for name in SAF_LAYOUT_DIRS {
            assert!(dir.join(name).is_dir(), "missing category folder {name}");
        }
        assert!(!legacy.exists(), "legacy folder should be folded in");
        assert_eq!(
            fs::read(dir.join("Sulafat Download").join("Song.flac")).unwrap(),
            b"other audio"
        );
        assert_eq!(
            fs::read(dir.join("Sulafat Download").join("Song (2).flac")).unwrap(),
            b"audio"
        );
        assert_eq!(
            fs::read_to_string(dir.join("Lyrics").join("Song.lrc")).unwrap(),
            "[00:01.00]legacy"
        );
        assert_eq!(
            fs::read_to_string(dir.join("Lyrics").join("Same.lrc")).unwrap(),
            "[00:01.00]same"
        );
        assert!(!dir.join("Lyrics").join("Same (2).lrc").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_folder_reads_lyrics_from_category_folder() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-lyrics-folder-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(dir.join("Sulafat Download")).unwrap();
        let wav = dir.join("Sulafat Download").join("Artist - Song.wav");
        write_test_wav(&wav);
        fs::create_dir_all(dir.join("Lyrics")).unwrap();
        fs::write(
            dir.join("Lyrics").join("Artist - Song.lrc"),
            "[00:01.00]Hello\n",
        )
        .unwrap();

        let tracks = scan_folder(&dir).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].lyrics.len(), 1);
        assert_eq!(tracks[0].lyrics[0].text, "Hello");
        assert_eq!(tracks[0].lyric_source, "Lyrics 文件夹");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn media_retry_helpers_classify_transient_and_range_errors() {
        assert!(media_transport_retryable(
            "音频下载失败：network: HTTPS read failed: 远程主机强迫关闭了一个现有的连接。 (os error 10054)"
        ));
        assert!(media_transport_retryable(
            "network: HTTPS connect to music.126.net:443 failed: timeout"
        ));
        assert!(media_transport_retryable(
            "network: HTTP transport failed at receive: WinHTTP error 12002"
        ));
        assert!(!media_transport_retryable("媒体请求返回 HTTP 404"));
        assert!(!media_transport_retryable("写入音频缓存失败：disk full"));
        assert!(!media_transport_retryable("cancelled"));
        assert!(!media_transport_retryable("媒体内容已变更，无法续传"));
        assert!(content_range_matches(
            Some("bytes 1000-6499052/6499053"),
            1000,
            Some(6499053)
        ));
        assert!(!content_range_matches(
            Some("bytes 0-6499052/6499053"),
            1000,
            Some(6499053)
        ));
        assert!(!content_range_matches(
            Some("bytes 1000-100/6499053"),
            1000,
            None
        ));
        assert!(!content_range_matches(
            Some("bytes 1000-6499052/6499053"),
            1000,
            Some(6499052)
        ));
        assert!(!content_range_matches(
            Some("bytes 1000-6499052/6499052"),
            1000,
            None
        ));
        assert!(content_range_matches(Some("bytes 0-10/*"), 0, None));
        assert!(!content_range_matches(Some("bytes 0-10/*"), 0, Some(11)));
        assert!(!content_range_matches(None, 1000, None));
        assert!(!content_range_matches(Some("bytes */6499053"), 0, None));
    }

    #[test]
    fn resume_validators_require_strong_match_and_reject_changed_content() {
        let headers = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect::<BTreeMap<String, String>>()
        };
        let first = headers(&[
            ("etag", "\"abc\""),
            ("last-modified", "Wed, 21 Oct 2015 07:28:00 GMT"),
            ("content-length", "100"),
        ]);
        let state = StreamResumeState::from_response_headers(&first);
        assert_eq!(state.if_range().as_deref(), Some("\"abc\""));
        assert_eq!(state.total_bytes, Some(100));
        assert!(
            state
                .verify_resume(&headers(&[("etag", "\"abc\"")]))
                .is_ok()
        );
        assert!(
            state
                .verify_resume(&headers(&[(
                    "last-modified",
                    "Wed, 21 Oct 2015 07:28:00 GMT"
                )]))
                .is_ok()
        );
        assert!(
            state
                .verify_resume(&headers(&[("etag", "\"def\"")]))
                .is_err()
        );
        assert!(state.verify_resume(&headers(&[])).is_err());

        let weak = StreamResumeState::from_response_headers(&headers(&[
            ("etag", "W/\"abc\""),
            ("last-modified", "Wed, 21 Oct 2015 07:28:00 GMT"),
        ]));
        assert_eq!(
            weak.if_range().as_deref(),
            Some("Wed, 21 Oct 2015 07:28:00 GMT")
        );
        assert!(
            weak.verify_resume(&headers(&[("etag", "W/\"abc\"")]))
                .is_ok()
        );

        let weak_only =
            StreamResumeState::from_response_headers(&headers(&[("etag", "W/\"abc\"")]));
        assert!(weak_only.if_range().is_none());
        assert!(
            weak_only
                .verify_resume(&headers(&[("etag", "W/\"abc\"")]))
                .is_ok()
        );
        let none = StreamResumeState::from_response_headers(&headers(&[]));
        assert!(none.if_range().is_none());
        assert!(none.verify_resume(&headers(&[])).is_err());
    }

    fn online_stream_test_song(duration_ms: u64) -> OnlineSong {
        OnlineSong {
            id: "sulafat.netease:song:123".into(),
            remote_id: "123".into(),
            plugin_id: "sulafat.netease".into(),
            provider: "netease".into(),
            source_name: "网易云音乐".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms,
            cover_url: None,
        }
    }

    fn online_stream_test_source(size: u64, bit_rate: u64) -> ResolvedOnlineStream {
        ResolvedOnlineStream {
            url: "https://example.com/audio.mp3".into(),
            headers: BTreeMap::new(),
            suffix: "mp3".into(),
            actual_quality: "exhigh".into(),
            bit_rate,
            size,
            storage_policy: StreamStoragePolicy::PersistentCache,
        }
    }

    #[test]
    fn online_start_buffer_targets_ten_seconds_with_fallbacks_and_clamps() {
        let song = online_stream_test_song(240_000);
        assert_eq!(
            online_start_buffer_bytes(&song, &online_stream_test_source(4_800_000, 160_000)),
            200_000
        );
        let no_duration = online_stream_test_song(0);
        assert_eq!(
            online_start_buffer_bytes(&no_duration, &online_stream_test_source(0, 320_000)),
            400_000
        );
        assert_eq!(
            online_start_buffer_bytes(&no_duration, &online_stream_test_source(0, 0)),
            ONLINE_STREAM_FALLBACK_BYTES
        );
        let long = online_stream_test_song(300_000);
        assert_eq!(
            online_start_buffer_bytes(&long, &online_stream_test_source(30_000, 0)),
            ONLINE_STREAM_MIN_BUFFER_BYTES
        );
        let huge = online_stream_test_song(10_000);
        assert_eq!(
            online_start_buffer_bytes(&huge, &online_stream_test_source(900_000_000, 0)),
            ONLINE_STREAM_TRANSFER_MAX_BYTES as u64
        );
    }

    #[test]
    fn cancel_active_online_stream_cancels_token_and_gate() {
        let mut backend = Backend::default();
        let token = CancelToken::new();
        backend.online_play_cancel = Some(token.clone());
        let gate = StreamGate::new();
        backend.stream_gates.insert("track".into(), gate.clone());
        backend.cancel_active_online_stream();
        assert!(token.is_cancelled());
        assert!(gate.snapshot().cancelled);
        assert!(backend.stream_gates.is_empty());
    }

    #[test]
    fn legacy_done_cache_is_not_treated_as_valid_stream_cache() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("lilt-stream-cache-{}-{unique}", std::process::id()));
        let provider = dir.join("streams").join("netease");
        fs::create_dir_all(&provider).unwrap();
        let complete = provider.join("123.exhigh.lossless.abc-1.mp3");
        fs::write(&complete, b"audio").unwrap();
        fs::write(provider.join("123.exhigh.lossless.abc-1.mp3.done"), b"1").unwrap();
        let partial = provider.join("123.exhigh.lossless.def-2.flac");
        fs::write(&partial, b"partial").unwrap();
        let cache = StreamCache::new(&dir);
        cache.wait_recovered();
        assert!(cache.lookup_fast("netease", "123", "exhigh").is_none());
        assert!(cache.lookup_fast("netease", "123", "lossless").is_none());
        assert!(!complete.exists());
        assert!(!partial.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_root_prefers_platform_cache_unless_data_dir_is_overridden() {
        let data = PathBuf::from("/data/lilt");
        let platform = PathBuf::from("/cache/dev.lilt.player");
        assert_eq!(
            resolve_cache_root(&data, false, Some(platform.clone())),
            platform
        );
        assert_eq!(
            resolve_cache_root(&data, true, Some(platform)),
            data.join("cache")
        );
        assert_eq!(resolve_cache_root(&data, false, None), data.join("cache"));
    }

    #[test]
    fn cover_and_online_lyric_caches_use_the_cache_root() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let key = format!("cache-root-{}-{unique}", std::process::id());
        let cover = save_cover_file("online_local", &key, &[0xFF, 0xD8, 0xFF, 0xD9]).unwrap();
        assert_eq!(cover, covers_root().join(format!("online_local_{key}.jpg")));
        assert!(cover.starts_with(cache_root()));
        assert!(!cover.starts_with(data_dir().join("covers")));
        let lyric = local_online_lyric_path(&key);
        assert_eq!(
            lyric,
            lyrics_cache_root().join(format!("online_local_{key}.json"))
        );
        assert!(lyric.starts_with(cache_root()));
        assert!(!lyric.starts_with(data_dir().join("lyrics")));
        let _ = fs::remove_file(cover);
    }

    #[test]
    fn legacy_cache_dirs_are_removed_when_cache_moves() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "lilt-cache-migrate-{}-{unique}",
            std::process::id()
        ));
        let data = root.join("data");
        let cache = root.join("cache");
        fs::create_dir_all(data.join("streams").join("saf")).unwrap();
        fs::create_dir_all(data.join("spool").join("netease")).unwrap();
        fs::create_dir_all(data.join("covers").join("thumbs").join("384")).unwrap();
        fs::create_dir_all(data.join("lyrics")).unwrap();
        fs::write(data.join("streams").join("saf").join("track.mp3"), b"old").unwrap();
        fs::write(data.join("spool").join("netease").join("part.mp3"), b"old").unwrap();
        fs::write(data.join("covers").join("abc.jpg"), b"old").unwrap();
        fs::write(
            data.join("covers")
                .join("thumbs")
                .join("384")
                .join("abc.png"),
            b"old",
        )
        .unwrap();
        fs::write(
            data.join("lyrics").join("online_local_abc.json"),
            b"{\"lines\":[]}",
        )
        .unwrap();
        fs::write(data.join("state.json"), b"{}").unwrap();
        migrate_legacy_cache_dirs(&data, &cache);
        assert!(!data.join("streams").exists());
        assert!(!data.join("spool").exists());
        assert!(!data.join("covers").exists());
        assert!(!data.join("lyrics").exists());
        assert!(data.join("state.json").is_file());

        fs::create_dir_all(cache.join("streams").join("netease")).unwrap();
        fs::create_dir_all(cache.join("covers")).unwrap();
        fs::create_dir_all(cache.join("lyrics")).unwrap();
        fs::write(
            cache.join("streams").join("netease").join("keep.mp3"),
            b"new",
        )
        .unwrap();
        fs::write(cache.join("covers").join("keep.jpg"), b"new").unwrap();
        fs::write(cache.join("lyrics").join("keep.json"), b"{}").unwrap();
        migrate_legacy_cache_dirs(&data, &cache);
        assert!(
            cache
                .join("streams")
                .join("netease")
                .join("keep.mp3")
                .is_file()
        );
        assert!(cache.join("covers").join("keep.jpg").is_file());
        assert!(cache.join("lyrics").join("keep.json").is_file());
        migrate_legacy_cache_dirs(&cache, &cache);
        assert!(
            cache
                .join("streams")
                .join("netease")
                .join("keep.mp3")
                .is_file()
        );
        assert!(cache.join("covers").join("keep.jpg").is_file());
        assert!(cache.join("lyrics").join("keep.json").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remote_playlist_workers_page_generic_gateway_payloads() {
        let dir = std::env::temp_dir().join(format!(
            "lilt-remote-playlist-worker-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{"id":"test.gateway.remote","name":"Alpha Gateway","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"alpha","entry":"entry.lua","capabilities":["playlists"],"permissions":{"network":[],"storage":false}}"#,
        )
        .unwrap();
        fs::write(
            dir.join("entry.lua"),
            r#"
            local function page(rows, args)
              local offset = tonumber(args.offset) or 0
              local limit = tonumber(args.limit) or 100
              local out = {}
              for index = offset + 1, math.min(#rows, offset + limit) do
                out[#out + 1] = rows[index]
              end
              return out
            end

            local playlists = {}
            for index = 1, 101 do
              playlists[index] = {
                id = "list-" .. tostring(index),
                name = "Playlist " .. tostring(index),
                description = "Description " .. tostring(index),
                songCount = 101,
                owner = { name = "Owner" },
              }
            end

            local songs = {}
            for index = 1, 101 do
              songs[index] = {
                id = "song-" .. tostring(index),
                title = "Song " .. tostring(index),
                artists = { { name = "Artist" } },
                albumName = "Album",
                durationMs = 1000,
              }
            end

            return {
              call = function(operation, args)
                if operation == "playlists" then
                  return page(playlists, args)
                elseif operation == "playlistSongs" then
                  if args.id ~= "list-101" then return {} end
                  return page(songs, args)
                end
                error("unsupported operation: " .. tostring(operation))
              end,
            }
            "#,
        )
        .unwrap();
        let source = PluginSource::load_dir(&dir).unwrap();
        let gateway = OnlineGateway {
            plugin_id: "test.gateway.remote".into(),
            provider: "alpha".into(),
            plugin_name: "Alpha Gateway".into(),
            source,
            options: RuntimeOptions::default(),
        };

        let playlists = run_remote_playlists_worker(&gateway).unwrap();
        assert_eq!(playlists.len(), 101);
        assert_eq!(playlists[0].name, "Playlist 1");
        assert_eq!(playlists[0].description, "Description 1");
        assert_eq!(playlists[0].owner_name, "Owner");
        assert_eq!(playlists[0].song_count, 101);
        assert_eq!(
            playlists[0].id,
            remote_playlist_id("test.gateway.remote", "alpha", "list-1")
        );
        assert_eq!(playlists[0].source_name, "Alpha Gateway");
        assert_eq!(playlists[0].provider, "alpha");

        let songs = run_remote_playlist_songs_worker(&gateway, "list-101").unwrap();
        assert_eq!(songs.len(), 101);
        assert_eq!(songs[0].title, "Song 1");
        assert_eq!(songs[0].artist, "Artist");
        assert_eq!(songs[0].album, "Album");
        assert_eq!(songs[100].remote_id, "song-101");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_playlists_group_by_lua_source_and_keep_cache_on_failure() {
        let root = std::env::temp_dir().join(format!(
            "lilt-remote-playlist-groups-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        let descriptors = [
            ("alpha", "test.remote.alpha", "Alpha Music"),
            ("beta", "test.remote.beta", "Beta Audio"),
        ];
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        for (provider, id, name) in descriptors {
            let dir = root.join(provider);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                format!(
                    r#"{{"id":"{id}","name":"{name}","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"{provider}","entry":"entry.lua","capabilities":["playlists"],"permissions":{{"network":[],"storage":false}}}}"#
                ),
            )
            .unwrap();
            fs::write(
                dir.join("entry.lua"),
                format!(
                    r#"return {{
  call = function(operation)
    if operation == "describe" then
      return {{ providers = {{ {{ id = "{provider}", name = "{name}", capabilities = {{ "playlists" }} }} }} }}
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}}"#
                ),
            )
            .unwrap();
            let source = PluginSource::load_dir(&dir).unwrap();
            let mut runtime = PluginRuntime::new(&source).unwrap();
            let described = runtime.describe().unwrap();
            if let Some(info) = parse_provider_describe(&described, Some(provider)) {
                backend.plugin_provider_info.insert(id.to_string(), info);
            }
            backend.plugin_runtimes.push(runtime);
        }
        let alpha_source = remote_playlist_source_id("test.remote.alpha", "alpha");
        let beta_source = remote_playlist_source_id("test.remote.beta", "beta");
        let now = now_secs();
        let mut alpha = RemotePlaylistRecord {
            id: remote_playlist_id("test.remote.alpha", "alpha", "shared-name"),
            remote_id: "shared-name".into(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            name: "Alpha favorites".into(),
            owner_name: "Me".into(),
            song_count: 1,
            synced_at: now,
            ..RemotePlaylistRecord::default()
        };
        alpha.tracks.push(RemotePlaylistTrack {
            id: "online-alpha-1".into(),
            remote_id: "song-1".into(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            title: "Cached song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 1000,
            cover_url: None,
        });
        alpha.tracks_synced_at = now;
        let beta = RemotePlaylistRecord {
            id: remote_playlist_id("test.remote.beta", "beta", "shared-name"),
            remote_id: "shared-name".into(),
            plugin_id: "test.remote.beta".into(),
            provider: "beta".into(),
            source_name: "Beta Audio".into(),
            name: "Beta favorites".into(),
            synced_at: now,
            ..RemotePlaylistRecord::default()
        };
        backend.persist.remote_playlists = vec![alpha.clone(), beta];
        backend.persist.remote_playlist_sources = vec![
            RemotePlaylistSourceRecord {
                id: alpha_source.clone(),
                plugin_id: "test.remote.alpha".into(),
                provider: "alpha".into(),
                name: "Alpha Music".into(),
                last_synced_at: now,
                last_error: String::new(),
            },
            RemotePlaylistSourceRecord {
                id: beta_source.clone(),
                plugin_id: "test.remote.beta".into(),
                provider: "beta".into(),
                name: "Beta Audio".into(),
                last_synced_at: now,
                last_error: String::new(),
            },
        ];

        backend.refresh_remote_playlist_rows();
        assert_eq!(backend.state.remote_playlist_sources.len(), 2);
        assert_eq!(backend.state.remote_playlist_sources[0].name, "Alpha Music");
        assert_eq!(backend.state.remote_playlist_sources[1].name, "Beta Audio");
        assert_eq!(
            backend.state.remote_playlist_sources[0].playlists[0].name,
            "Alpha favorites"
        );
        assert_eq!(
            backend.state.remote_playlist_sources[1].playlists[0].name,
            "Beta favorites"
        );

        backend.apply_remote_playlist_sync(vec![RemotePlaylistSourceOutcome {
            source_id: alpha_source.clone(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            synced_at: now,
            outcome: Err("rate limited".into()),
        }]);
        assert_eq!(backend.persist.remote_playlists.len(), 2);
        assert!(
            backend
                .state
                .remote_playlist_sources
                .iter()
                .find(|source| source.id == alpha_source)
                .is_some_and(|source| source.status.contains("同步失败"))
        );
        assert!(
            backend
                .persist
                .remote_playlists
                .iter()
                .find(|playlist| playlist.id == alpha.id)
                .is_some_and(|playlist| playlist.tracks.len() == 1)
        );

        let mut refreshed = alpha.clone();
        refreshed.name = "Alpha favorites (updated)".into();
        refreshed.tracks.clear();
        refreshed.tracks_synced_at = 0;
        refreshed.synced_at = now + 1;
        let extra = RemotePlaylistRecord {
            id: remote_playlist_id("test.remote.alpha", "alpha", "new-list"),
            remote_id: "new-list".into(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            name: "New remote playlist".into(),
            synced_at: now + 1,
            ..RemotePlaylistRecord::default()
        };
        backend.apply_remote_playlist_sync(vec![RemotePlaylistSourceOutcome {
            source_id: alpha_source,
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            synced_at: now + 1,
            outcome: Ok(vec![refreshed, extra]),
        }]);
        let updated = backend
            .persist
            .remote_playlists
            .iter()
            .find(|playlist| playlist.id == alpha.id)
            .unwrap();
        assert_eq!(updated.name, "Alpha favorites (updated)");
        assert_eq!(updated.tracks.len(), 1);
        assert_eq!(updated.tracks_synced_at, now);
        assert_eq!(
            backend
                .persist
                .remote_playlists
                .iter()
                .filter(|playlist| playlist.plugin_id == "test.remote.alpha")
                .count(),
            2
        );
        assert_eq!(backend.persist.remote_playlists.len(), 3);

        backend.lua_enabled = false;
        backend.refresh_remote_playlist_rows();
        assert!(!backend.state.has_remote_playlist_sources);
        assert!(backend.state.remote_playlist_sources.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remote_playlist_source_collapse_is_per_source_and_persisted() {
        let root = std::env::temp_dir().join(format!(
            "lilt-remote-playlist-collapse-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        let descriptors = [
            ("alpha", "test.remote.collapse.alpha", "Alpha Music"),
            ("beta", "test.remote.collapse.beta", "Beta Audio"),
        ];
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        for (provider, id, name) in descriptors {
            let dir = root.join(provider);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                format!(
                    r#"{{"id":"{id}","name":"{name}","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"{provider}","entry":"entry.lua","capabilities":["playlists"],"permissions":{{"network":[],"storage":false}}}}"#
                ),
            )
            .unwrap();
            fs::write(
                dir.join("entry.lua"),
                format!(
                    r#"return {{
  call = function(operation)
    if operation == "describe" then
      return {{ providers = {{ {{ id = "{provider}", name = "{name}", capabilities = {{ "playlists" }} }} }} }}
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}}"#
                ),
            )
            .unwrap();
            let source = PluginSource::load_dir(&dir).unwrap();
            let mut runtime = PluginRuntime::new(&source).unwrap();
            let described = runtime.describe().unwrap();
            if let Some(info) = parse_provider_describe(&described, Some(provider)) {
                backend.plugin_provider_info.insert(id.to_string(), info);
            }
            backend.plugin_runtimes.push(runtime);
        }
        let alpha_source = remote_playlist_source_id("test.remote.collapse.alpha", "alpha");
        let beta_source = remote_playlist_source_id("test.remote.collapse.beta", "beta");
        let now = now_secs();
        for (provider, id, source_name, source_id) in [
            (
                "alpha",
                "test.remote.collapse.alpha",
                "Alpha Music",
                &alpha_source,
            ),
            (
                "beta",
                "test.remote.collapse.beta",
                "Beta Audio",
                &beta_source,
            ),
        ] {
            backend.persist.remote_playlists.push(RemotePlaylistRecord {
                id: remote_playlist_id(id, provider, "favorites"),
                remote_id: "favorites".into(),
                plugin_id: id.into(),
                provider: provider.into(),
                source_name: source_name.into(),
                name: format!("{source_name} favorites"),
                synced_at: now,
                ..RemotePlaylistRecord::default()
            });
            backend
                .persist
                .remote_playlist_sources
                .push(RemotePlaylistSourceRecord {
                    id: source_id.clone(),
                    plugin_id: id.into(),
                    provider: provider.into(),
                    name: source_name.into(),
                    last_synced_at: now,
                    last_error: String::new(),
                });
        }

        backend.refresh_remote_playlist_rows();
        assert_eq!(backend.state.remote_playlist_sources.len(), 2);
        assert!(
            backend
                .state
                .remote_playlist_sources
                .iter()
                .all(|source| !source.collapsed)
        );

        <Backend as lilt::Commands>::toggle_remote_playlist_source(
            &mut backend,
            alpha_source.clone(),
        )
        .unwrap();
        assert!(backend.state.remote_playlist_sources[0].collapsed);
        assert!(!backend.state.remote_playlist_sources[1].collapsed);
        assert_eq!(
            backend.persist.collapsed_remote_playlist_sources,
            vec![alpha_source.clone()]
        );

        // A list refresh (including sync) must not reset the user's choice.
        backend.refresh_remote_playlist_rows();
        assert!(backend.state.remote_playlist_sources[0].collapsed);
        assert!(!backend.state.remote_playlist_sources[1].collapsed);

        // State written by the toggle survives a save/load round-trip.
        let state_path = root.join("state.json");
        save_persist_to(&state_path, &backend.persist);
        backend.persist = load_persist_from(&state_path);
        backend.refresh_remote_playlist_rows();
        assert!(backend.state.remote_playlist_sources[0].collapsed);
        assert!(!backend.state.remote_playlist_sources[1].collapsed);

        <Backend as lilt::Commands>::toggle_remote_playlist_source(&mut backend, alpha_source)
            .unwrap();
        assert!(!backend.state.remote_playlist_sources[0].collapsed);
        assert!(backend.persist.collapsed_remote_playlist_sources.is_empty());

        let error = <Backend as lilt::Commands>::toggle_remote_playlist_source(
            &mut backend,
            "missing-source".into(),
        )
        .unwrap_err();
        assert_eq!(error.code, "unknown_remote_playlist_source");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remote_playlist_detail_pages_cached_tracks_without_network() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let now = now_secs();
        let playlist_id = remote_playlist_id("test.remote.alpha", "alpha", "long-list");
        let mut playlist = RemotePlaylistRecord {
            id: playlist_id.clone(),
            remote_id: "long-list".into(),
            plugin_id: "test.remote.alpha".into(),
            provider: "alpha".into(),
            source_name: "Alpha Music".into(),
            name: "Long list".into(),
            song_count: 51,
            tracks_synced_at: now,
            synced_at: now,
            ..RemotePlaylistRecord::default()
        };
        for index in 0..51 {
            playlist.tracks.push(RemotePlaylistTrack {
                id: format!("online-{index}"),
                remote_id: format!("song-{index}"),
                plugin_id: "test.remote.alpha".into(),
                provider: "alpha".into(),
                source_name: "Alpha Music".into(),
                title: format!("Song {index}"),
                artist: "Artist".into(),
                album: "Album".into(),
                duration_ms: 1000,
                cover_url: None,
            });
        }
        backend.persist.remote_playlists.push(playlist);
        <Backend as lilt::Commands>::open_playlist(&mut backend, playlist_id).unwrap();
        assert!(backend.state.playlist_remote);
        assert!(backend.state.has_remote_playlist_tracks);
        assert_eq!(backend.state.remote_playlist_tracks.len(), PAGE_SIZE);
        assert_eq!(backend.state.page_label, "第 1 / 2 页");
        assert!(backend.state.has_next);
        assert!(!backend.state.has_prev);

        <Backend as lilt::Commands>::next_page(&mut backend).unwrap();
        assert_eq!(backend.state.remote_playlist_tracks.len(), 1);
        assert_eq!(backend.state.page_label, "第 2 / 2 页");
        assert_eq!(backend.state.remote_playlist_tracks[0].title, "Song 50");
        assert!(backend.state.has_prev);
        assert!(!backend.state.has_next);
        assert!(!backend.state.playlist_online_loading);
    }

    #[test]
    fn remote_playlist_owner_names_skip_raw_numeric_account_ids() {
        assert_eq!(json_owner_name(&serde_json::json!({"owner": "123456"})), "");
        assert_eq!(
            json_owner_name(&serde_json::json!({"owner": "小音"})),
            "小音"
        );
        assert_eq!(
            json_owner_name(&serde_json::json!({"owner": {"id": "123456", "name": "小音"}})),
            "小音"
        );
        assert_eq!(
            json_owner_name(&serde_json::json!({"ownerName": "编辑部"})),
            "编辑部"
        );
    }

    fn favorite_fixture_source(
        root: &Path,
        id: &str,
        favorite_state: Option<bool>,
        state_fails: bool,
        fail_write: bool,
    ) -> PluginSource {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        let declares_state = favorite_state.is_some() || state_fails;
        let (capabilities_json, capabilities_lua) = if declares_state {
            (
                r#"["search","favorites","favoriteState"]"#,
                r#"{ "search", "favorites", "favoriteState" }"#,
            )
        } else {
            (r#"["search","favorites"]"#, r#"{ "search", "favorites" }"#)
        };
        fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{"id":"{id}","name":"{id}","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"fixture","entry":"entry.lua","capabilities":{capabilities_json},"auth":["cookie"],"permissions":{{"network":[],"storage":false}}}}"#
            ),
        )
        .unwrap();
        let state_lua = if state_fails {
            r#"error("state lookup failed")"#
        } else if favorite_state == Some(true) {
            "return true"
        } else if favorite_state == Some(false) {
            "return false"
        } else {
            r#"error("unsupported operation: favoriteState")"#
        };
        let write_lua = if fail_write {
            r#"error("unexpected online favorite write")"#
        } else {
            "return true"
        };
        fs::write(
            dir.join("entry.lua"),
            format!(
                r#"return {{
  call = function(operation, args)
    if operation == "describe" then
      return {{ providers = {{ {{ id = "fixture", name = "{id}", capabilities = {capabilities_lua} }} }} }}
    elseif operation == "favoriteState" then
      {state_lua}
    elseif operation == "setFavorite" then
      {write_lua}
    elseif operation == "search" then
      return {{ songs = {{ {{ id = "remote-1", title = "Enemy", artists = {{ {{ name = "Imagine Dragons" }} }}, albumName = "Arcane", durationMs = 173000 }} }} }}
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}}"#
            ),
        )
        .unwrap();
        PluginSource::load_dir(&dir).unwrap()
    }

    fn favorite_runtime_options(root: &Path, id: &str) -> RuntimeOptions {
        RuntimeOptions {
            data_dir: Some(root.join("plugin-data").join(id)),
            ..RuntimeOptions::default()
        }
    }

    #[test]
    fn favorite_state_skips_writes_when_online_already_matches() {
        let root = std::env::temp_dir().join(format!(
            "lilt-favorite-state-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        let record = OnlineFavoriteRecord {
            id: "test.fav.liked:song:remote-1".into(),
            remote_id: "remote-1".into(),
            plugin_id: "test.fav.liked".into(),
            provider: "fixture".into(),
            source_name: "Fixture".into(),
            title: "Enemy".into(),
            artist: "Imagine Dragons".into(),
            album: "Arcane".into(),
            duration_ms: 173_000,
            cover_url: None,
            favorited_at: 100,
        };

        // Already liked online: only record the association, no write.
        let source = favorite_fixture_source(&root, "test.fav.liked", Some(true), false, true);
        let outcome = run_online_favorite_worker(
            &source,
            favorite_runtime_options(&root, "test.fav.liked"),
            &record,
            true,
        )
        .unwrap();
        assert!(!outcome.changed);
        assert_eq!(outcome.online.favorited_at, 100);

        // Already unliked online: an unlike request must not write either.
        let source = favorite_fixture_source(&root, "test.fav.unliked", Some(false), false, true);
        let mut unliked = record.clone();
        unliked.plugin_id = "test.fav.unliked".into();
        let outcome = run_online_favorite_worker(
            &source,
            favorite_runtime_options(&root, "test.fav.unliked"),
            &unliked,
            false,
        )
        .unwrap();
        assert!(!outcome.changed);

        // Desired state differs: the write still runs.
        let source = favorite_fixture_source(&root, "test.fav.needlike", Some(false), false, false);
        let mut need = record.clone();
        need.plugin_id = "test.fav.needlike".into();
        let outcome = run_online_favorite_worker(
            &source,
            favorite_runtime_options(&root, "test.fav.needlike"),
            &need,
            true,
        )
        .unwrap();
        assert!(outcome.changed);

        // Older plugins without favoriteState keep the legacy write path.
        let source = favorite_fixture_source(&root, "test.fav.legacy", None, false, false);
        let outcome = run_online_favorite_worker(
            &source,
            favorite_runtime_options(&root, "test.fav.legacy"),
            &need,
            true,
        )
        .unwrap();
        assert!(outcome.changed);

        // A failed state lookup must fail closed instead of guessing.
        let source = favorite_fixture_source(&root, "test.fav.broken", None, true, true);
        let error = run_online_favorite_worker(
            &source,
            favorite_runtime_options(&root, "test.fav.broken"),
            &need,
            true,
        )
        .unwrap_err();
        assert!(error.contains("state lookup failed"), "{error}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn local_favorite_sync_checks_online_state_after_search() {
        let root = std::env::temp_dir().join(format!(
            "lilt-local-favorite-state-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();

        let liked_source =
            favorite_fixture_source(&root, "test.fav.search.liked", Some(true), false, true);
        let gateway = OnlineGateway {
            plugin_id: "test.fav.search.liked".into(),
            provider: "fixture".into(),
            plugin_name: "Fixture".into(),
            source: liked_source,
            options: favorite_runtime_options(&root, "test.fav.search.liked"),
        };
        let outcome = run_local_favorite_sync_worker(
            vec![gateway],
            "Enemy",
            "Imagine Dragons",
            "Arcane",
            173_000,
            true,
        )
        .unwrap()
        .expect("the search result must match");
        assert!(!outcome.changed);
        assert_eq!(outcome.online.remote_id, "remote-1");

        let need_source =
            favorite_fixture_source(&root, "test.fav.search.need", Some(false), false, false);
        let gateway = OnlineGateway {
            plugin_id: "test.fav.search.need".into(),
            provider: "fixture".into(),
            plugin_name: "Fixture".into(),
            source: need_source,
            options: favorite_runtime_options(&root, "test.fav.search.need"),
        };
        let outcome = run_local_favorite_sync_worker(
            vec![gateway],
            "Enemy",
            "Imagine Dragons",
            "Arcane",
            173_000,
            true,
        )
        .unwrap()
        .expect("the search result must match");
        assert!(outcome.changed);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn local_favorite_links_known_online_like_without_syncing() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let mut track = test_track("/music/Enemy.flac", "Enemy");
        track.artist = "Imagine Dragons".into();
        track.album = "Arcane".into();
        track.duration_ms = 173_000;
        backend.library = vec![test_indexed(track)];
        backend.by_id.insert("/music/Enemy.flac".into(), 0);
        let record = OnlineFavoriteRecord {
            id: "test.fav.liked:song:remote-1".into(),
            remote_id: "remote-1".into(),
            plugin_id: "test.fav.liked".into(),
            provider: "fixture".into(),
            source_name: "Fixture".into(),
            title: "Enemy".into(),
            artist: "Imagine Dragons".into(),
            album: "Arcane".into(),
            duration_ms: 173_000,
            cover_url: None,
            favorited_at: 100,
        };
        backend.persist.online_favorites.push(record.clone());

        // No plugin runtime is loaded: a redundant online write attempt would
        // fail with `plugin_missing` instead of linking the local track.
        <Backend as lilt::Commands>::toggle_favorite(&mut backend, "/music/Enemy.flac".into())
            .unwrap();
        assert!(backend.favorites.contains("/music/Enemy.flac"));
        let link = backend
            .persist
            .local_online_links
            .get("/music/Enemy.flac")
            .expect("the local track must be linked to the online like");
        assert_eq!(link.id, record.id);
        assert_eq!(
            backend.persist.favorite_time.get("/music/Enemy.flac"),
            Some(&record.favorited_at)
        );
        assert_eq!(backend.state.feedback, "在线已喜欢，已建立本地关联");
    }

    #[test]
    fn favorites_as_playlists_gateways_stay_out_of_my_likes_sync() {
        let root = std::env::temp_dir().join(format!(
            "lilt-favorites-as-playlists-{}-{}",
            std::process::id(),
            now_secs()
        ));
        fs::create_dir_all(&root).unwrap();
        let fixtures = [
            (
                "bili-style",
                "test.like.bili",
                r#"["favorites","favorites-as-playlists"]"#,
                r#"{ "favorites", "favorites-as-playlists" }"#,
            ),
            (
                "ordinary",
                "test.like.normal",
                r#"["favorites"]"#,
                r#"{ "favorites" }"#,
            ),
        ];
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        for (folder, id, capabilities_json, capabilities_lua) in fixtures {
            let dir = root.join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                format!(
                    r#"{{"id":"{id}","name":"{id}","version":"0.1.0","apiVersion":1,"type":"gateway","provider":"{folder}","entry":"entry.lua","capabilities":{capabilities_json},"auth":["cookie"],"permissions":{{"network":[],"storage":false}}}}"#
                ),
            )
            .unwrap();
            fs::write(
                dir.join("entry.lua"),
                format!(
                    r#"return {{
  call = function(operation)
    if operation == "describe" then
      return {{ providers = {{ {{ id = "{folder}", name = "{id}", auth = {{ "cookie" }}, capabilities = {capabilities_lua} }} }} }}
    end
    error("unsupported operation: " .. tostring(operation))
  end,
}}"#
                ),
            )
            .unwrap();
            let source = PluginSource::load_dir(&dir).unwrap();
            let mut runtime = PluginRuntime::new(&source).unwrap();
            let described = runtime.describe().unwrap();
            if let Some(info) = parse_provider_describe(&described, Some(folder)) {
                backend.plugin_provider_info.insert(id.to_string(), info);
            }
            backend.plugin_runtimes.push(runtime);
        }

        backend.persist.account_gateway = Some("test.like.bili".into());
        let gateways = backend.favorite_gateways(false);
        assert_eq!(gateways.len(), 1);
        assert_eq!(
            gateways[0].plugin_id, "test.like.normal",
            "a favorites-as-playlists gateway must not feed the My Likes view"
        );
        backend.persist.account_gateway = Some("test.like.normal".into());
        let gateways = backend.favorite_gateways(false);
        assert_eq!(gateways.len(), 1);
        assert_eq!(gateways[0].plugin_id, "test.like.normal");

        backend.persist.online_favorites = vec![
            OnlineFavoriteRecord {
                plugin_id: "test.like.bili".into(),
                ..OnlineFavoriteRecord::default()
            },
            OnlineFavoriteRecord {
                plugin_id: "test.like.normal".into(),
                ..OnlineFavoriteRecord::default()
            },
        ];
        assert!(backend.prune_online_favorites_sources());
        assert_eq!(backend.persist.online_favorites.len(), 1);
        assert_eq!(
            backend.persist.online_favorites[0].plugin_id,
            "test.like.normal"
        );
        assert!(
            !backend.prune_online_favorites_sources(),
            "pruning stale favorites must be idempotent"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remote_playlist_playback_queues_all_songs_and_advances_through_them() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let playlist = test_remote_playlist("list-1", "List One", 3);
        let playlist_id = playlist.id.clone();
        backend.persist.remote_playlists.push(playlist);
        backend.queue_remote_playlist(&playlist_id).unwrap();

        assert_eq!(backend.queue.len(), 3);
        assert_eq!(backend.queue.current_index(), Some(0));
        assert_eq!(backend.queue.current().unwrap().title, "Song 0");
        assert_eq!(backend.queue.origins(), &[QueueOrigin::PlaylistPlayback; 3]);
        assert!(matches!(
            &backend.queue.current().unwrap().origin,
            TrackOrigin::Remote { plugin, provider, item_id }
                if plugin == "test.remote.alpha" && provider == "alpha" && item_id == "song-0"
        ));
        assert_eq!(backend.state.queue_rows.len(), 3);
        assert_eq!(backend.state.queue_count, "3 首");
        assert_eq!(backend.persist.queue_tracks.len(), 3);
        assert_eq!(backend.persist.queue_current, Some(0));
        assert_eq!(
            backend.persist.queue_origins,
            vec![QueueOrigin::PlaylistPlayback; 3]
        );

        let next = backend.queue.next_index(true).unwrap();
        assert_eq!(next, 1);
        let next_track = backend.queue.current().unwrap().clone();
        let resolved = backend.online_song_for_queue_track(
            &next_track,
            "test.remote.alpha",
            "alpha",
            "song-1",
        );
        assert_eq!(resolved.remote_id, "song-1");
        assert_eq!(resolved.title, "Song 1");
        assert_eq!(resolved.source_name, "Alpha Music");
        assert_eq!(
            resolved.cover_url.as_deref(),
            Some("https://example.test/cover-1.jpg")
        );

        // Remote queue entries survive a restart and can still resolve through
        // the cached remote-playlist metadata.
        let mut restored = Backend::default();
        restored.initialized = true;
        restored.persist = backend.persist.clone();
        restored.restore_queue_from_persist();
        assert_eq!(restored.queue.len(), 3);
        assert_eq!(restored.queue.current_index(), Some(0));
        assert_eq!(
            restored.queue.origins(),
            &[QueueOrigin::PlaylistPlayback; 3]
        );
        assert!(matches!(
            &restored.queue.current().unwrap().origin,
            TrackOrigin::Remote { item_id, .. } if item_id == "song-0"
        ));
        let restored_song = restored.online_song_for_queue_track(
            restored.queue.current().unwrap(),
            "test.remote.alpha",
            "alpha",
            "song-0",
        );
        assert_eq!(restored_song.remote_id, "song-0");
        assert_eq!(restored_song.album, "Album");

        // Without cached playlist metadata the Remote origin still carries
        // everything needed to rebuild the gateway request.
        backend.persist.remote_playlists.clear();
        let fallback = backend.online_song_for_queue_track(
            &next_track,
            "test.remote.alpha",
            "alpha",
            "song-1",
        );
        assert_eq!(fallback.id, next_track.id);
        assert_eq!(fallback.remote_id, "song-1");
        assert_eq!(fallback.plugin_id, "test.remote.alpha");
        assert_eq!(fallback.provider, "alpha");
        assert_eq!(fallback.title, "Song 1");
        assert_eq!(fallback.source_name, "test.remote.alpha");
        assert_eq!(fallback.cover_url, None);
    }

    #[test]
    fn clicking_a_remote_playlist_row_queues_the_playlist_at_that_song() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let playlist = test_remote_playlist("list-2", "List Two", 3);
        let playlist_id = playlist.id.clone();
        backend.remote_playlist_songs = playlist.tracks.clone();
        backend.persist.remote_playlists.push(playlist.clone());
        backend.selected_playlist = playlist_id;
        backend.state.page = Page::PlaylistDetail;
        backend.state.playlist_remote = true;

        let result = <Backend as lilt::Commands>::play_online_track(
            &mut backend,
            playlist.tracks[1].id.clone(),
        );
        // No Lua gateway is registered in this fixture, so starting audio
        // fails after the queue has been shaped like the playlist.
        assert!(result.is_err());
        assert_eq!(backend.queue.len(), 3);
        assert_eq!(backend.queue.current_index(), Some(1));
        assert_eq!(backend.queue.current().unwrap().title, "Song 1");
        assert_eq!(backend.queue.origins(), &[QueueOrigin::PlaylistPlayback; 3]);
    }

    #[test]
    fn resolving_audio_keeps_a_remote_playlist_queue_and_limits_single_tracks() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let playlist = test_remote_playlist("list-3", "List Three", 2);
        let playlist_id = playlist.id.clone();
        let current_song = playlist.tracks[0].to_song();
        backend.persist.remote_playlists.push(playlist);
        backend.queue_remote_playlist(&playlist_id).unwrap();

        backend.apply_online_audio(OnlinePlayAudio {
            song: current_song,
            source_name: "Alpha Music".into(),
            actual_quality: "320k".into(),
            path: "cache/song-0.mp3".into(),
            playing: true,
            resume_ms: 0,
            stream_gate: None,
            lease: None,
        });
        assert_eq!(backend.queue.len(), 2);
        assert_eq!(backend.queue.current_index(), Some(0));
        assert_eq!(backend.queue.origins(), &[QueueOrigin::PlaylistPlayback; 2]);
        assert!(matches!(
            &backend.queue.current().unwrap().origin,
            TrackOrigin::Remote { item_id, .. } if item_id == "song-0"
        ));

        // A one-off online song (not the current queued remote entry) still
        // replaces the queue with its single AutoQueue cache track.
        backend.apply_online_audio(OnlinePlayAudio {
            song: OnlineSong {
                id: "test.remote.alpha:song:other".into(),
                remote_id: "other".into(),
                plugin_id: "test.remote.alpha".into(),
                provider: "alpha".into(),
                source_name: "Alpha Music".into(),
                title: "Other".into(),
                artist: "Artist".into(),
                album: "Album".into(),
                duration_ms: 1000,
                cover_url: None,
            },
            source_name: "Alpha Music".into(),
            actual_quality: "320k".into(),
            path: "cache/other.mp3".into(),
            playing: true,
            resume_ms: 0,
            stream_gate: None,
            lease: None,
        });
        assert_eq!(backend.queue.len(), 1);
        assert_eq!(
            backend.queue.current().unwrap().id,
            "test.remote.alpha:song:other"
        );
        assert!(matches!(
            &backend.queue.current().unwrap().origin,
            TrackOrigin::Local { path } if path == "cache/other.mp3"
        ));
        assert_eq!(backend.queue.origins(), &[QueueOrigin::AutoQueue]);
    }

    #[test]
    fn remote_playlist_queueing_requires_lua_and_leaves_a_local_queue_untouched() {
        let mut backend = Backend::default();
        backend.initialized = true;
        let playlist = test_remote_playlist("list-4", "List Four", 2);
        let playlist_id = playlist.id.clone();
        backend.persist.remote_playlists.push(playlist);
        backend.queue.replace_with_origin(
            vec![test_track("local-a", "A")],
            QueueOrigin::UserAdded,
            0,
        );

        let error = backend.queue_remote_playlist(&playlist_id).unwrap_err();
        assert_eq!(error.code, "lua_disabled");
        assert_eq!(backend.queue.len(), 1);
        assert_eq!(backend.queue.current().unwrap().id, "local-a");
    }

    #[test]
    fn search_worker_streams_gateways_in_order_and_retries_transient_failures() {
        let fast = r#"return { call = function(operation, args)
            if operation == "search" then
                return { songs = {
                    { id = "a1", title = "Same Song", artists = {{ name = "Artist" }}, albumName = "Album A", durationMs = 1000 },
                    { id = "a1", title = "Same Song", artists = {{ name = "Artist" }}, albumName = "Album A", durationMs = 1000 },
                    { id = "a2", title = "Same Song", artists = {{ name = "Artist" }}, albumName = "Album A Live", durationMs = 1200 },
                } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let slow = r#"return { call = function(operation, args)
            if operation == "search" then
                local calls = (host.storage_get("calls") or 0) + 1
                host.storage_set("calls", calls)
                if calls == 1 then
                    return { error = { code = 405, reason = "retry me" } }
                end
                return { songs = {
                    { id = "b1", title = "Same Song", artists = {{ name = "Artist" }}, albumName = "Album B", durationMs = 1000 },
                } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let business = r#"return { call = function(operation, args)
            if operation == "search" then
                local calls = (host.storage_get("calls") or 0) + 1
                host.storage_set("calls", calls)
                return { error = { code = 70, reason = "not available" } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let (fast_gateway, fast_dir, _) = test_online_gateway("search-fast", fast);
        let (slow_gateway, slow_dir, _) = test_online_gateway("search-slow", slow);
        let (business_gateway, business_dir, _) = test_online_gateway("search-business", business);
        let gateways = vec![fast_gateway, slow_gateway, business_gateway];
        let (tx, rx) = mpsc::channel();
        let cancel = CancelToken::new();
        let generation = 5u64;
        let handle = {
            let gateways = gateways.clone();
            let cancel = cancel.clone();
            thread::spawn(move || {
                run_online_search_worker(&gateways, "kw", generation, &cancel, &tx, None)
            })
        };
        let mut backend = Backend::default();
        backend.lua_enabled = true;
        backend.online_search_keyword = "kw".into();
        backend.online_search_generation = generation;

        // The first gateway result is displayed before the slow gateway's
        // retry/backoff finishes.
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let OnlineTaskResult::SearchGateway {
            order,
            songs,
            problem,
            ..
        } = &first
        else {
            panic!("expected a per-gateway search result");
        };
        assert_eq!(*order, 0);
        assert_eq!(songs.len(), 2);
        assert!(problem.is_none());
        backend.handle_online_task(first);
        assert_eq!(backend.state.online_tracks.len(), 2);
        assert!(backend.state.online_search_status.contains("正在搜索"));
        assert!(backend.state.has_online_tracks);
        assert!(
            backend
                .state
                .online_tracks
                .iter()
                .all(|row| row.group_label == "同曲 · 2 个版本")
        );

        let mut finished = false;
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            let Ok(event) = rx.recv_timeout(Duration::from_secs(5)) else {
                break;
            };
            if let OnlineTaskResult::SearchFinished {
                providers,
                problems,
                cancelled,
                error,
                ..
            } = &event
            {
                assert_eq!(*providers, 3);
                assert!(!*cancelled);
                assert!(error.is_none());
                assert!(
                    problems
                        .iter()
                        .any(|problem| problem.contains("search-business"))
                );
                backend.handle_online_task(event);
                finished = true;
                break;
            }
            backend.handle_online_task(event);
        }
        assert!(finished);
        handle.join().unwrap();
        assert_eq!(backend.state.online_tracks.len(), 3);
        assert_eq!(backend.state.online_tracks[0].source, "Gateway search-fast");
        assert_eq!(backend.state.online_tracks[2].source, "Gateway search-slow");
        assert!(
            backend
                .state
                .online_tracks
                .iter()
                .all(|row| row.group_label == "同曲 · 3 个版本")
        );
        assert!(
            backend
                .state
                .online_search_status
                .starts_with("在线返回 3 首")
        );
        assert!(
            backend
                .state
                .online_search_status
                .contains("部分来源不可用")
        );
        assert_eq!(backend.online_query, "kw");
        assert_eq!(test_gateway_storage(&slow_dir)["calls"], 2);
        assert_eq!(test_gateway_storage(&business_dir)["calls"], 1);
        for dir in [fast_dir, slow_dir, business_dir] {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn rapid_searches_keep_only_the_latest_and_stop_old_retries() {
        let entry = r#"return { call = function(operation, args)
            if operation == "search" then
                local calls = (host.storage_get("calls") or 0) + 1
                host.storage_set("calls", calls)
                host.storage_set("last_query", args.query)
                if args.query == "q19" then
                    return { songs = {
                        { id = "latest", title = "Latest Song", artists = {{ name = "Artist" }}, albumName = "Album", durationMs = 1000 },
                    } }
                end
                return { error = { code = 405, reason = "retry me" } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let (gateway, dir, source) = test_online_gateway("search-flight", entry);
        let backend_data = data_dir().join("plugin_data").join(&gateway.plugin_id);
        let _ = fs::remove_dir_all(&backend_data);
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        backend
            .plugin_runtimes
            .push(PluginRuntime::new(&source).unwrap());
        for index in 0..20 {
            backend.start_online_search(&format!("q{index}"));
        }
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut finished = false;
        while Instant::now() < deadline {
            while let Ok(result) = backend.online_task_rx.try_recv() {
                backend.handle_online_task(result);
            }
            if backend.state.online_search_status.contains("返回 1 首") {
                finished = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            finished,
            "search did not finish: {}",
            backend.state.online_search_status
        );
        assert_eq!(backend.state.online_tracks.len(), 1);
        assert_eq!(backend.state.online_tracks[0].title, "Latest Song");
        assert_eq!(backend.online_query, "q19");
        let storage = fs::read(backend_data.join("storage.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .unwrap_or(serde_json::Value::Null);
        let calls = storage["calls"].as_u64().unwrap_or(0);
        assert!(
            (1..=2).contains(&calls),
            "old searches kept retrying instead of being cancelled: {calls}"
        );
        assert_eq!(storage["last_query"], "q19");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(backend_data);
    }

    #[test]
    fn gateway_retry_handles_transient_failures_and_never_retries_business_errors() {
        for code in [405_i64, 429, 500, 503] {
            let mut calls = 0;
            let value = retry_gateway_call_cancellable(
                || {
                    calls += 1;
                    if calls < 3 {
                        Ok(serde_json::json!({"error": {"code": code, "reason": "transient"}}))
                    } else {
                        Ok(serde_json::json!({"songs": []}))
                    }
                },
                |_| {},
                None,
            )
            .unwrap();
            assert!(value.get("songs").is_some());
            assert_eq!(calls, 3, "transient code {code} should be retried");
        }
        // A plugin timeout is transient too.
        let mut calls = 0;
        retry_gateway_call_cancellable(
            || {
                calls += 1;
                if calls == 1 {
                    Err(PluginError::Timeout("slow".into()))
                } else {
                    Ok(serde_json::json!({"ok": true}))
                }
            },
            |_| {},
            None,
        )
        .unwrap();
        assert_eq!(calls, 2);
        // Business errors are final and never retried.
        let mut calls = 0;
        let error = retry_gateway_call_cancellable(
            || {
                calls += 1;
                Ok(serde_json::json!({"error": {"code": 70, "reason": "unavailable"}}))
            },
            |_| {},
            None,
        )
        .unwrap_err();
        assert!(matches!(error, GatewayCallFailure::Gateway(_)));
        assert_eq!(calls, 1);
        // A cancelled backoff wait stops before the next attempt.
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let mut calls = 0;
        let error = retry_gateway_call_cancellable(
            || {
                calls += 1;
                Ok(serde_json::json!({"error": {"code": 500}}))
            },
            move |_| token.cancel(),
            Some(&cancel),
        )
        .unwrap_err();
        assert!(matches!(error, GatewayCallFailure::Cancelled));
        assert_eq!(calls, 1);
    }

    #[test]
    fn artist_lookup_cancellation_interrupts_retry_backoff() {
        let entry = r#"return { call = function(operation, args)
            if operation == "search" then
                local calls = (host.storage_get("calls") or 0) + 1
                host.storage_set("calls", calls)
                return { error = { code = 405, reason = "retry me" } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let (gateway, dir, _) = test_online_gateway("artist-cancel", entry);
        let cancel = CancelToken::new();
        let worker_cancel = cancel.clone();
        let handle = thread::spawn(move || {
            run_artist_online_worker(vec![gateway], "Artist".into(), Vec::new(), &worker_cancel)
        });
        assert!(wait_for_gateway_counter(&dir, "calls", 1));
        let cancelled_at = Instant::now();
        cancel.cancel();
        let outcome = handle.join().unwrap();
        assert!(
            cancelled_at.elapsed() < Duration::from_millis(500),
            "artist retry backoff was not interrupted"
        );
        assert_eq!(test_gateway_storage(&dir)["calls"], 1);
        assert!(outcome.songs.is_empty() && outcome.albums.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn local_media_lookup_cancellation_interrupts_retry_and_pre_cancel_skips_requests() {
        let entry = r#"return { call = function(operation, args)
            if operation == "search" then
                local calls = (host.storage_get("calls") or 0) + 1
                host.storage_set("calls", calls)
                return { error = { code = 429, reason = "retry me" } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let (gateway, dir) =
            local_media_test_gateway("local-cancel", "local_cancel", r#"["search"]"#, entry, None);
        let cancel = CancelToken::new();
        let worker_cancel = cancel.clone();
        let worker_gateway = gateway.clone();
        let handle = thread::spawn(move || {
            lookup_local_media_worker(
                &[worker_gateway],
                "Song",
                "Artist",
                "Album",
                200_000,
                true,
                false,
                false,
                None,
                None,
                &worker_cancel,
            )
        });
        assert!(wait_for_gateway_counter(&dir, "calls", 1));
        let cancelled_at = Instant::now();
        cancel.cancel();
        let outcome = handle.join().unwrap();
        assert!(
            cancelled_at.elapsed() < Duration::from_millis(500),
            "local media retry backoff was not interrupted"
        );
        assert_eq!(test_gateway_storage(&dir)["calls"], 1);
        assert!(outcome.cover.is_none() && outcome.lyric.is_none());

        // A token cancelled before the lookup starts makes no request at all.
        let pre_cancelled = CancelToken::new();
        pre_cancelled.cancel();
        let outcome = lookup_local_media_worker(
            &[gateway],
            "Song",
            "Artist",
            "Album",
            200_000,
            true,
            false,
            false,
            None,
            None,
            &pre_cancelled,
        );
        assert!(outcome.cover.is_none());
        assert_eq!(test_gateway_storage(&dir)["calls"], 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn play_media_cancellation_skips_remaining_cover_and_lyrics_requests() {
        let entry = r#"return { call = function(operation, args)
            if operation == "lyrics" then
                local calls = (host.storage_get("lyrics_calls") or 0) + 1
                host.storage_set("lyrics_calls", calls)
                return { { synced = true, lrc = "[00:01.00]Line" } }
            end
            return { error = { reason = "unexpected operation" } }
        end }"#;
        let (gateway, dir) =
            local_media_test_gateway("media-cancel", "media_cancel", r#"["lyrics"]"#, entry, None);
        let mut runtime =
            PluginRuntime::with_options(&gateway.source, gateway.options.clone()).unwrap();
        let mut song = test_online_song(
            "test.media-cancel",
            "Gateway media-cancel",
            "42",
            "Song",
            "Artist",
            "Album",
        );
        song.cover_url = None;

        // Cancelled before the media phase starts: no cover or lyrics request.
        let cancelled = CancelToken::new();
        cancelled.cancel();
        assert!(
            online_fetch_media_worker(&mut runtime, &song, "Gateway media-cancel", &cancelled)
                .is_none()
        );
        assert!(test_gateway_storage(&dir).get("lyrics_calls").is_none());

        // The cover phase finishes, then the track is switched: the lyrics
        // request must not be started for the stale track.
        let cancel = CancelToken::new();
        assert!(online_fetch_cover(&mut runtime, &song, &cancel).is_none());
        cancel.cancel();
        assert!(online_fetch_lyrics(&mut runtime, &song, "Gateway media-cancel", &cancel).is_err());
        assert!(test_gateway_storage(&dir).get("lyrics_calls").is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn online_album_tracks_show_before_cover_backfill() {
        let mut backend = Backend::default();
        backend.initialized = true;
        backend.lua_enabled = true;
        let album = OnlineArtistAlbum {
            id: "test.album:album:a2".into(),
            remote_id: "a2".into(),
            plugin_id: "test.album".into(),
            source_name: "Gateway test.album".into(),
            title: "Vessels".into(),
            artist: "STARSET".into(),
            song_count: 2,
            cover_url: Some("https://127.0.0.1:9/cover.jpg".into()),
            cover_path: None,
        };
        backend.selected_album = album.id.clone();
        backend.online_album_info = Some(album.clone());
        backend.online_album_requested = album.id.clone();
        backend.online_album_generation = 4;
        backend.state.page = Page::Album;
        backend.state.detail_id = album.id.clone();
        let song = test_online_song(
            "test.album",
            "Gateway test.album",
            "as1",
            "Last To Fall",
            "STARSET",
            "Vessels",
        );
        backend.handle_online_task(OnlineTaskResult::AlbumLookup {
            generation: 4,
            album_id: album.id.clone(),
            outcome: Ok((album.clone(), vec![song])),
        });
        assert_eq!(backend.state.detail_online_tracks.len(), 1);
        assert!(backend.state.has_detail_online_tracks);
        assert!(!backend.state.detail_has_cover);
        assert!(backend.state.detail_online_status.contains("1 首"));

        let cover = std::env::temp_dir().join(format!(
            "lilt-album-cover-{}-{}.jpg",
            std::process::id(),
            now_secs()
        ));
        fs::write(&cover, b"cover").unwrap();
        backend.handle_online_task(OnlineTaskResult::AlbumCover {
            generation: 4,
            album_id: album.id.clone(),
            cover_path: cover.clone(),
        });
        assert!(backend.state.detail_has_cover);
        assert_eq!(
            backend
                .online_album_info
                .as_ref()
                .unwrap()
                .cover_path
                .as_deref(),
            Some(cover.as_path())
        );
        let _ = fs::remove_file(cover);
    }

    #[test]
    fn search_results_dedupe_within_a_plugin_and_group_similar_songs_without_dropping_versions() {
        let first = test_online_song("test.a", "Source A", "1", "Same Song", "Artist", "Album");
        let duplicate = first.clone();
        let second = test_online_song("test.a", "Source A", "2", "Same Song", "Artist", "Live");
        let third = test_online_song("test.b", "Source B", "1", "Same Song", "Artist", "Album");
        let other = test_online_song("test.c", "Source C", "9", "Other Song", "Artist", "Album");
        let deduped =
            online_search::dedupe_online_songs(vec![first, duplicate, second, third, other]);
        assert_eq!(deduped.len(), 4);
        assert!(
            deduped
                .iter()
                .any(|song| song.plugin_id == "test.b" && song.remote_id == "1")
        );
        let rows = online_search::search_track_rows(&deduped);
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows.iter()
                .filter(|row| row.group_label == "同曲 · 3 个版本")
                .count(),
            3
        );
        assert_eq!(
            rows.iter().filter(|row| row.group_label.is_empty()).count(),
            1
        );
        assert!(
            rows.iter()
                .any(|row| row.source == "Source B" && row.id == "test.b:song:1")
        );
        assert!(
            rows.iter()
                .any(|row| row.source == "Source A" && row.album == "Live")
        );
    }

    #[test]
    fn online_album_lookup_tries_title_and_artist_before_title_only() {
        assert_eq!(
            online_album_search_queries("Vessels 2.0", "STARSET"),
            vec!["Vessels 2.0 STARSET", "Vessels 2.0"]
        );
        assert_eq!(
            online_album_search_queries("Vessels 2.0", "  "),
            vec!["Vessels 2.0"]
        );
        assert!(online_album_search_queries("  ", "STARSET").is_empty());
    }
}
