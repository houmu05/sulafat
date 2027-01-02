//! Bern protocol adapter over the shared Sulafat backend.
//!
//! The GUI and the generated CLI both enter through this adapter. It owns no
//! domain state: commands are forwarded to `lilt-backend`, and the GUI only
//! reads an immutable [`Snapshot`]. After every command or wake-up the adapter
//! pulls a new snapshot, stores it, and records a [`BackendEvent`] carrying the
//! revision that changed. Bern publishes that cached snapshot to native views
//! and remote clients; the same event log is available to in-process clients.

use bern::CommandError;
use bern::media::MediaSource;
use bern::now_playing::{Command as NowPlayingCommand, NowPlaying};
use lilt_backend::{Backend, BackendEvent};
use lilt_protocol::lilt::{
    self, Appearance, CacheLimit, ConsoleTab, LibraryTab, OnlineQuality, Page, PlaybackMode,
    SearchTab, SettingsSection, Snapshot, SortKey, ThumbCacheLimit,
};
use std::io::Read;
use std::sync::Arc;
use std::time::Instant;

struct NowPlayingMirror {
    key: String,
    position: f64,
    at: Instant,
    artwork_url: String,
    artwork: Option<Arc<Vec<u8>>>,
}

/// In-process protocol adapter. This is what Bern constructs as `LiltEngine`.
pub struct LiltEngine {
    backend: Backend,
    snapshot: Snapshot,
    events: Vec<BackendEvent>,
    now_playing: Option<NowPlayingMirror>,
    now_playing_active: bool,
}

impl Default for LiltEngine {
    fn default() -> Self {
        let mut backend = Backend::default();
        let snapshot = backend.publish_snapshot();
        Self {
            backend,
            snapshot,
            events: Vec::new(),
            now_playing: None,
            now_playing_active: false,
        }
    }
}

fn parse_duration_seconds(label: &str) -> f64 {
    let mut total = 0.0;
    for part in label.split(':') {
        total = total * 60.0 + part.trim().parse::<f64>().unwrap_or(0.0);
    }
    total.max(0.0)
}

fn seek_permille(seconds: f64, duration: f64) -> Option<i64> {
    if duration <= 0.0 {
        return None;
    }
    Some(
        ((seconds.max(0.0) / duration) * 1000.0)
            .round()
            .clamp(0.0, 1000.0) as i64,
    )
}

fn read_artwork(source: &bern::media::MediaSource) -> Option<Arc<Vec<u8>>> {
    let mut file = source.open().ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    (!bytes.is_empty()).then(|| Arc::new(bytes))
}

fn opened_paths_from_urls(urls: Vec<String>) -> Vec<String> {
    urls.into_iter()
        .filter_map(|url| bern::files::file_path(&url))
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

impl LiltEngine {
    /// Pull the latest complete snapshot from the backend.
    ///
    /// The event is emitted only when the revision actually advances. The
    /// backend performs mutation; this layer only caches the view that the
    /// generated GUI reads through `Engine::state`.
    fn refresh_snapshot(&mut self) -> Option<BackendEvent> {
        let next = self.backend.publish_if_changed()?;
        self.snapshot = next;
        let event = BackendEvent::SnapshotPublished {
            revision: self.snapshot.backend_revision as u64,
        };
        self.events.push(event.clone());
        // Wake-ups can arrive several times per second. Keep the in-process
        // notification log bounded; callers that need every revision can use
        // the full snapshot or subscribe before the drain.
        if self.events.len() > 64 {
            let overflow = self.events.len() - 64;
            self.events.drain(..overflow);
        }
        self.sync_now_playing();
        Some(event)
    }

    /// Publish the current track to the system's now playing (SMTC on
    /// Windows, MediaSession/notification on Android, MPRIS on Linux).
    fn sync_now_playing(&mut self) {
        if !self.snapshot.has_current {
            if self.now_playing_active {
                bern::now_playing::update(None);
                self.now_playing_active = false;
                self.now_playing = None;
            }
            return;
        }
        let duration = parse_duration_seconds(&self.snapshot.duration_label);
        let progress = self.snapshot.progress.clamp(0, 1000) as f64;
        let position = duration * progress / 1000.0;
        let playing = self.snapshot.playing;
        let cover_url = if self.snapshot.has_cover {
            self.snapshot.cover.url.clone()
        } else {
            String::new()
        };
        let key = format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
            self.snapshot.current_id,
            self.snapshot.current_title,
            self.snapshot.current_artist,
            self.snapshot.current_album,
            if playing { 1 } else { 0 },
            if self.snapshot.current_favorite { 1 } else { 0 },
            self.snapshot.duration_label,
            cover_url,
        );
        let now = Instant::now();
        let mut publish = true;
        if let Some(last) = &self.now_playing
            && last.key == key
        {
            let elapsed = now.duration_since(last.at).as_secs_f64();
            publish = if playing {
                let expected = last.position + elapsed;
                // Windows SMTC hands clients the last timeline position; keep
                // it fresh for lyric clients such as Lyricify Fusion.
                #[cfg(target_os = "windows")]
                let periodic = elapsed >= 1.0;
                #[cfg(not(target_os = "windows"))]
                let periodic = false;
                periodic || (position - expected).abs() > 0.9
            } else {
                (position - last.position).abs() > 0.35
            };
        }
        if !publish {
            return;
        }
        let artwork = if cover_url.is_empty() {
            None
        } else if let Some(last) = &self.now_playing
            && last.artwork_url == cover_url
        {
            last.artwork.clone()
        } else {
            read_artwork(&self.snapshot.cover)
        };
        let now_playing = NowPlaying {
            title: self.snapshot.current_title.clone(),
            artist: self.snapshot.current_artist.clone(),
            album: self.snapshot.current_album.clone(),
            artwork,
            duration,
            position,
            playing,
            liked: Some(self.snapshot.current_favorite),
        };
        bern::now_playing::update(Some(&now_playing));
        self.now_playing_active = true;
        self.now_playing = Some(NowPlayingMirror {
            key,
            position,
            at: now,
            artwork_url: cover_url,
            artwork: now_playing.artwork,
        });
    }

    /// Apply play/pause/next/previous/seek/like commands sent by the system
    /// media controls, media keys, headsets or Lyricify/SMTC clients.
    fn apply_now_playing_commands(&mut self) {
        for command in bern::now_playing::take_commands() {
            match command {
                NowPlayingCommand::Play => {
                    if self.snapshot.has_current && !self.snapshot.playing {
                        let _ = <Backend as lilt::Commands>::toggle_pause(&mut self.backend);
                        self.refresh_snapshot();
                    }
                }
                NowPlayingCommand::Pause => {
                    if self.snapshot.has_current && self.snapshot.playing {
                        let _ = <Backend as lilt::Commands>::toggle_pause(&mut self.backend);
                        self.refresh_snapshot();
                    }
                }
                NowPlayingCommand::Toggle => {
                    if self.snapshot.has_current {
                        let _ = <Backend as lilt::Commands>::toggle_pause(&mut self.backend);
                        self.refresh_snapshot();
                    }
                }
                NowPlayingCommand::Next => {
                    let _ = <Backend as lilt::Commands>::next_track(&mut self.backend);
                    self.refresh_snapshot();
                }
                NowPlayingCommand::Previous => {
                    let _ = <Backend as lilt::Commands>::previous_track(&mut self.backend);
                    self.refresh_snapshot();
                }
                NowPlayingCommand::Seek(seconds) => {
                    if self.snapshot.has_current {
                        let duration = parse_duration_seconds(&self.snapshot.duration_label);
                        if let Some(permille) = seek_permille(seconds, duration) {
                            let _ = <Backend as lilt::Commands>::seek(&mut self.backend, permille);
                            self.refresh_snapshot();
                        }
                    }
                }
                NowPlayingCommand::Like(liked) => {
                    if self.snapshot.has_current && self.snapshot.current_favorite != liked {
                        let id = self.snapshot.current_id.clone();
                        let _ = <Backend as lilt::Commands>::toggle_favorite(&mut self.backend, id);
                        self.refresh_snapshot();
                    }
                }
            }
        }
    }

    /// Play files the system handed the app through `[[app.opens]]`.
    fn apply_opened_files(&mut self) {
        let paths = opened_paths_from_urls(bern::files::take_opened());
        if paths.is_empty() {
            return;
        }
        let _ = self.backend.open_files(paths);
    }

    /// Latest immutable snapshot used by the native GUI.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Changes not yet consumed by an in-process observer.
    pub fn events(&self) -> &[BackendEvent] {
        &self.events
    }

    /// Take all queued change notifications.
    pub fn drain_events(&mut self) -> Vec<BackendEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(target_os = "android")]
mod android_audio_focus {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    static REQUESTED: AtomicBool = AtomicBool::new(false);
    static APPLIED: AtomicBool = AtomicBool::new(false);
    static WAKER: Mutex<Option<bern::wake::Waker>> = Mutex::new(None);

    pub(super) fn remember_waker() {
        if let Some(waker) = bern::wake::waker() {
            let mut slot = WAKER.lock().unwrap_or_else(|error| error.into_inner());
            *slot = Some(waker);
        }
    }

    pub(super) fn request(ducked: bool) {
        REQUESTED.store(ducked, Ordering::Release);
        let waker = WAKER
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(waker) = waker {
            let _ = waker.wake();
        }
    }

    pub(super) fn take() -> Option<bool> {
        let requested = REQUESTED.load(Ordering::Acquire);
        if APPLIED.swap(requested, Ordering::AcqRel) == requested {
            None
        } else {
            Some(requested)
        }
    }
}

/// The Android runtime lowers music during a short notification instead of
/// pausing it. The runtime calls this native method; the engine applies the
/// change on its next wake so all audio work stays on the engine thread.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_bern_runtime_BernNative_liltAudioFocus(
    _env: *mut core::ffi::c_void,
    _class: *mut core::ffi::c_void,
    ducked: u8,
) {
    android_audio_focus::request(ducked != 0);
}

impl lilt::Engine for LiltEngine {
    fn state(&self) -> &Snapshot {
        &self.snapshot
    }

    fn wake(&mut self) {
        #[cfg(target_os = "android")]
        android_audio_focus::remember_waker();
        <Backend as lilt::Engine>::wake(&mut self.backend);
        #[cfg(target_os = "android")]
        if let Some(ducked) = android_audio_focus::take() {
            self.backend.set_audio_ducked(ducked);
        }
        self.apply_now_playing_commands();
        self.apply_opened_files();
        self.refresh_snapshot();
    }
}

macro_rules! delegate_commands {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?);)+) => {
        impl lilt::Commands for LiltEngine {
            $(
                fn $name(&mut self, $($arg: $ty),*) -> Result<(), CommandError> {
                    let result = <Backend as lilt::Commands>::$name(
                        &mut self.backend,
                        $($arg),*
                    );
                    // A command can partially mutate state before returning an
                    // error (for example a failed audio seek); always publish
                    // what the authoritative backend actually holds.
                    self.refresh_snapshot();
                    result
                }
            )+
        }
    };
}

delegate_commands! {
    fn go(page: Page);
    fn back();
    fn set_library_tab(tab: LibraryTab);
    fn set_search_tab(tab: SearchTab);
    fn set_sort(key: SortKey);
    fn set_settings_section(section: SettingsSection);
    fn set_appearance(appearance: Appearance);
    fn set_borderless_window(enabled: bool);
    fn window_minimize();
    fn window_toggle_maximize();
    fn window_close_main();
    fn set_exit_minimize(enabled: bool);
    fn cancel_exit_prompt();
    fn set_online_quality(quality: OnlineQuality);
    fn set_cache_limit(limit: CacheLimit);
    fn set_thumb_cache_limit(limit: ThumbCacheLimit);
    fn clear_stream_cache();
    fn set_download_folder(folder: MediaSource);
    fn clear_download_folder();
    fn set_allow_fake_ip(enabled: bool);
    fn scan(folder: String);
    fn scan_document(folder: MediaSource);
    fn rescan();
    fn keep_duplicates();
    fn remove_duplicates();
    fn reveal_track_file(id: String);
    fn delete_track_file(id: String);
    fn search(query: String);
    fn clear_search();
    fn next_page();
    fn previous_page();
    fn play(ids: Vec<String>);
    fn play_track(id: String);
    fn add_to_queue(id: String);
    fn play_album(album: String);
    fn play_first();
    fn play_recent(id: String);
    fn play_recommendation_group(category: String);
    fn toggle_favorite(id: String);
    fn open_source_detail(id: String);
    fn close_source_detail();
    fn open_album(album: String);
    fn open_artist(artist: String);
    fn create_playlist(name: String);
    fn open_playlist(id: String);
    fn sync_remote_playlists();
    fn toggle_remote_playlist_source(id: String);
    fn refresh_remote_playlist(id: String);
    fn play_remote_playlist(id: String);
    fn rename_playlist(id: String, name: String);
    fn delete_playlist(id: String);
    fn play_playlist(id: String);
    fn add_current_to_playlist(id: String);
    fn add_track_to_playlist(id: String, track_id: String);
    fn remove_from_playlist(id: String, track_id: String);
    fn move_playlist_track(id: String, track_id: String, delta: i64);
    fn sort_queue(key: SortKey);
    fn play_queue_at(position: i64);
    fn remove_queue_at(position: i64);
    fn move_queue_at(position: i64, delta: i64);
    fn reorder_queue(from: i64, to: i64);
    fn reorder_queue_page(from: i64, to: i64);
    fn queue_previous_page();
    fn queue_next_page();
    fn reorder_playlist(id: String, from: i64, to: i64);
    fn toggle_pause();
    fn next_track();
    fn previous_track();
    fn cycle_mode();
    fn set_play_mode(mode: PlaybackMode);
    fn preview_seek(permille: f64);
    fn seek_from_bar(permille: f64);
    fn seek(permille: i64);
    fn set_lyrics_browsing(browsing: bool);
    fn follow_lyrics();
    fn set_lyrics_translation(visible: bool);
    fn set_lyrics_romanization(visible: bool);
    fn set_volume(percent: i64);
    fn set_lua(enabled: bool);
    fn reload_plugins();
    fn set_plugin_enabled(id: String, enabled: bool);
    fn uninstall_plugin(id: String);
    fn set_plugin_consent_allow(allow: bool);
    fn confirm_plugin_consent();
    fn open_plugin_consent(id: String);
    fn refresh_plugin_store();
    fn install_store_plugin(id: String);
    fn run_lua_console(code: String);
    fn set_lua_console_tab(tab: ConsoleTab);
    fn refresh_lua_logs();
    fn copy_lua_console();
    fn clear_lua_console();
    fn search_online(query: String);
    fn play_online_track(id: String);
    fn download_current();
    fn online_login(cookie: String);
    fn select_online_gateway(id: String);
    fn online_logout();
    fn start_qr_login();
    fn cancel_qr_login();
    fn refresh_online_session();
    fn check_update(current: String);
    fn set_app_update_auto_check(enabled: bool);
    fn set_app_update_auto_download(enabled: bool);
    fn check_app_update();
    fn download_app_update();
    fn install_app_update();
    fn open_app_update_page();
    fn set_plugin_update_auto_check(enabled: bool);
    fn set_plugin_update_auto_update(enabled: bool);
    fn check_plugin_updates();
    fn update_installed_plugins();
    fn open_plugin_update_page();
    fn export_error_log(current: String);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_snapshot_has_backend_revision_and_no_spurious_events() {
        let mut engine = LiltEngine::default();
        assert_eq!(engine.snapshot().backend_revision, 1);
        assert!(engine.drain_events().is_empty());
        assert_eq!(engine.snapshot().page, Page::Home);
    }

    #[test]
    fn adapter_publishes_snapshot_events_only_when_state_changes() {
        let mut engine = LiltEngine::default();
        assert!(engine.refresh_snapshot().is_none());
        assert_eq!(engine.snapshot().backend_revision, 1);
        assert!(engine.drain_events().is_empty());
        <LiltEngine as lilt::Commands>::set_library_tab(&mut engine, LibraryTab::Albums).unwrap();
        let event = engine
            .drain_events()
            .into_iter()
            .next()
            .expect("a changed command publishes an event");
        assert_eq!(event, BackendEvent::SnapshotPublished { revision: 2 });
        assert_eq!(engine.snapshot().backend_revision, 2);
        assert_eq!(engine.snapshot().library_tab, LibraryTab::Albums);
        // Draining is destructive: the observer must pull the snapshot that the
        // event announced, rather than expecting the event to carry it.
        assert!(engine.drain_events().is_empty());
    }

    #[test]
    fn system_media_positions_convert_to_backend_permille() {
        assert_eq!(parse_duration_seconds("3:48"), 228.0);
        assert_eq!(parse_duration_seconds("1:02:03"), 3723.0);
        assert_eq!(parse_duration_seconds("0:00"), 0.0);
        assert_eq!(seek_permille(24.0, 240.0), Some(100));
        assert_eq!(seek_permille(24.0, 228.0), Some(105));
        assert_eq!(seek_permille(999.0, 240.0), Some(1000));
        assert_eq!(seek_permille(-5.0, 240.0), Some(0));
        assert_eq!(seek_permille(10.0, 0.0), None);
    }

    #[test]
    fn opened_file_urls_become_local_paths() {
        let path = std::env::temp_dir().join("Sulafat 夜曲.flac");
        let path_text = path.to_string_lossy().into_owned();
        let inputs = vec![
            bern::resources::file_url(&path),
            "https://example.com/a.flac".to_string(),
            "content://com.android.externalstorage.documents/document/a.flac".to_string(),
        ];
        assert_eq!(opened_paths_from_urls(inputs), vec![path_text]);
    }
}
