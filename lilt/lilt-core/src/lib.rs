//! Lilt's engine: local library, queue state, audio worker and the Bern protocol.

use bern::CommandError;
use lilt_audio::{AudioEvent, AudioHandle};
use lilt_domain::{
    format_duration, search_fields, PlayMode, Queue, SearchFields, Track, TrackOrigin,
};
use lilt_protocol::lilt::{self, State, TrackRow};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use walkdir::WalkDir;

const PAGE_SIZE: usize = 40;
const AUDIO_EXTENSIONS: &[&str] = &["flac", "mp3", "wav", "ogg", "oga", "m4a", "aac"];

struct IndexedTrack {
    track: Track,
    fields: SearchFields,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct LiltEngine {
    state: State,
    library: Vec<IndexedTrack>,
    filtered: Vec<usize>,
    by_id: HashMap<String, usize>,
    queue: Queue,
    page: usize,
    query: String,
    audio: Option<AudioHandle>,
    audio_events: Receiver<AudioEvent>,
    scan_tx: Sender<Result<Vec<Track>, String>>,
    scan_rx: Receiver<Result<Vec<Track>, String>>,
    wake: Option<Waker>,
    base_position_ms: u64,
    current_duration_ms: u64,
    volume: f32,
    audio_error: Option<String>,
    initialized: bool,
}

impl Default for LiltEngine {
    fn default() -> Self {
        let (_audio_tx, audio_events) = mpsc::channel();
        let (scan_tx, scan_rx) = mpsc::channel();
        let engine = Self {
            state: State {
                tracks: Vec::new(),
                status: "尚未扫描音乐文件夹".into(),
                feedback: String::new(),
                folder: default_music_folder(),
                query: String::new(),
                scanning: false,
                has_current: false,
                current_title: String::new(),
                current_artist: String::new(),
                position_label: "0:00".into(),
                duration_label: "0:00".into(),
                mode_label: "列表循环".into(),
                progress: 0,
                volume: 80,
                playing: false,
            },
            library: Vec::new(),
            filtered: Vec::new(),
            by_id: HashMap::new(),
            queue: Queue::default(),
            page: 0,
            query: String::new(),
            audio: None,
            audio_events,
            scan_tx,
            scan_rx,
            wake: None,
            base_position_ms: 0,
            current_duration_ms: 0,
            volume: 0.8,
            audio_error: None,
            initialized: false,
        };
        engine
    }
}

fn default_music_folder() -> String {
    if let Ok(dir) = std::env::var("LILT_LIBRARY_DIR") {
        return dir;
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    home.map(|h| h.join("Music").display().to_string())
        .unwrap_or_else(|| "Music".into())
}

impl LiltEngine {
    /// Commands and `wake` run with a host waker installed. Start the worker
    /// threads lazily here: `Default` has no waker and anything started there
    /// could finish without ever waking the engine.
    fn ensure_initialized(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        if let Some(native) = bern::wake::waker() {
            self.wake = Some(Arc::new(move || {
                let _ = native.wake();
            }));
        }
        let (audio_tx, audio_events) = mpsc::channel();
        self.audio_events = audio_events;
        match AudioHandle::start(audio_tx, self.wake.clone()) {
            Ok(handle) => self.audio = Some(handle),
            Err(error) => {
                self.audio_error = Some(format!("音频输出不可用：{error}"));
                self.state.feedback = format!("音频输出不可用：{error}");
            }
        }
        if std::env::var("LILT_NO_AUTOSCAN").ok().as_deref() != Some("1") {
            if let Err(error) = self.begin_scan(String::new()) {
                self.state.feedback = error.message.clone();
            }
        }
    }

    fn begin_scan(&mut self, folder: String) -> Result<(), CommandError> {
        if self.state.scanning {
            return Err(CommandError::new("scanning", "扫描正在进行中"));
        }
        let folder = if folder.trim().is_empty() {
            default_music_folder()
        } else {
            folder.trim().to_string()
        };
        let path = PathBuf::from(&folder);
        if !path.is_dir() {
            return Err(CommandError::new("folder_missing", format!("文件夹不存在：{folder}")));
        }
        self.state.scanning = true;
        self.state.folder = folder.clone();
        self.state.feedback = format!("正在扫描 {folder} …");
        let tx = self.scan_tx.clone();
        let wake = self.wake.clone();
        thread::Builder::new()
            .name("lilt-scan".into())
            .spawn(move || {
                let result = scan_folder(&path);
                let _ = tx.send(result);
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|e| CommandError::new("scan_failed", e.to_string()))?;
        Ok(())
    }

    fn refresh_filter(&mut self) {
        let query = lilt_domain::normalize(&self.query);
        let terms: Vec<&str> = query.split_whitespace().collect();
        self.filtered = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                terms.iter().all(|term| item.fields.search.contains(term))
            })
            .map(|(index, _)| index)
            .collect();
        if self.query.trim().is_empty() {
            // Chinese sort keys are pinyin-first, with the original text as tie-breaker.
            self.filtered.sort_by(|a, b| {
                let a = &self.library[*a];
                let b = &self.library[*b];
                (a.fields.artist_sort.as_str(), a.fields.title_sort.as_str(), a.track.id.as_str())
                    .cmp(&(b.fields.artist_sort.as_str(), b.fields.title_sort.as_str(), b.track.id.as_str()))
            });
        }
        let pages = self.filtered.len().div_ceil(PAGE_SIZE).max(1);
        self.page = self.page.min(pages - 1);
        self.refresh_rows();
    }

    fn refresh_rows(&mut self) {
        let pages = self.filtered.len().div_ceil(PAGE_SIZE).max(1);
        self.page = self.page.min(pages - 1);
        let start = self.page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(self.filtered.len());
        self.state.tracks = self.filtered[start..end]
            .iter()
            .map(|index| {
                let track = &self.library[*index].track;
                TrackRow {
                    id: track.id.clone(),
                    title: track.title.clone(),
                    artist: track.display_artist().into(),
                    album: track.display_album().into(),
                    duration: format_duration(track.duration_ms),
                }
            })
            .collect();
        self.state.status = if self.library.is_empty() {
            "资料库为空。扫描文件夹后，歌曲会出现在这里。".into()
        } else if self.filtered.is_empty() {
            format!("没有找到匹配“{}”的歌曲。", self.query)
        } else {
            format!(
                "共 {} 首 · 显示第 {} 页 / 共 {} 页 · 当前排序：艺术家拼音",
                self.filtered.len(),
                self.page + 1,
                pages
            )
        };
    }

    fn load_current(&mut self) -> Result<(), CommandError> {
        let Some(track) = self.queue.current().cloned() else {
            return Ok(());
        };
        let TrackOrigin::Local { path } = &track.origin else {
            return Err(CommandError::new("remote_unavailable", "在线曲目解析器尚未接入"));
        };
        let Some(audio) = &self.audio else {
            return Err(CommandError::new("no_audio", self.audio_error.clone().unwrap_or_else(|| "没有音频输出".into())));
        };
        self.base_position_ms = 0;
        self.current_duration_ms = track.duration_ms;
        audio.load(path, 0).map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        audio.set_volume(self.volume).ok();
        self.state.has_current = true;
        self.state.current_title = track.title.clone();
        self.state.current_artist = track.display_artist().to_string();
        self.state.playing = true;
        self.state.progress = 0;
        self.state.position_label = "0:00".into();
        self.state.duration_label = format_duration(track.duration_ms);
        self.publish_progress();
        Ok(())
    }

    fn publish_progress(&mut self) {
        let Some(audio) = &self.audio else {
            return;
        };
        let snapshot = audio.snapshot();
        let delta = snapshot.position_ms;
        let position = (self.base_position_ms + delta).min(self.current_duration_ms.max(position_or(delta)));
        let permille = if self.current_duration_ms > 0 {
            ((position.min(self.current_duration_ms) as i128 * 1000) / self.current_duration_ms as i128) as i64
        } else {
            0
        };
        self.state.progress = permille.clamp(0, 1000);
        self.state.position_label = format_duration(position);
        self.state.playing = self.state.has_current && !snapshot.paused;
    }
}

fn position_or(fallback: u64) -> u64 {
    fallback
}

impl lilt::Engine for LiltEngine {
    fn state(&self) -> &State {
        &self.state
    }

    fn wake(&mut self) {
        self.ensure_initialized();
        let mut dirty = false;
        while let Ok(result) = self.scan_rx.try_recv() {
            self.state.scanning = false;
            match result {
                Ok(tracks) => {
                    let count = tracks.len();
                    self.library = tracks
                        .into_iter()
                        .map(|track| {
                            let fields = search_fields(&track.title, &track.artist, &track.album);
                            IndexedTrack { track, fields }
                        })
                        .collect();
                    self.by_id = self
                        .library
                        .iter()
                        .enumerate()
                        .map(|(i, item)| (item.track.id.clone(), i))
                        .collect();
                    self.state.feedback = format!("扫描完成：发现 {count} 首可播放音频。");
                    self.page = 0;
                    self.refresh_filter();
                }
                Err(error) => {
                    self.state.feedback = error;
                }
            }
            dirty = true;
        }
        while let Ok(event) = self.audio_events.try_recv() {
            dirty = true;
            match event {
                AudioEvent::Ended => {
                    if let Some(_) = self.queue.next_index(true) {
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
                    }
                }
                AudioEvent::Error(error) => {
                    self.state.feedback = format!("播放失败：{error}");
                    self.state.playing = false;
                    self.queue.stop();
                    self.state.has_current = false;
                    if let Some(audio) = &self.audio {
                        let _ = audio.stop();
                    }
                }
            }
        }
        if self.state.has_current {
            let old = self.state.progress;
            let old_label = self.state.position_label.clone();
            self.publish_progress();
            dirty |= old != self.state.progress || old_label != self.state.position_label;
        }
        let _ = dirty;
        // Returning lets Bern publish the snapshot. Only the audio worker wakes us at 5 Hz.
    }
}

impl lilt::Commands for LiltEngine {
    fn scan(&mut self, folder: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.begin_scan(folder)
    }

    fn search(&mut self, query: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query = query;
        self.state.query = self.query.clone();
        self.page = 0;
        self.refresh_filter();
        Ok(())
    }

    fn clear_search(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query.clear();
        self.state.query.clear();
        self.page = 0;
        self.refresh_filter();
        Ok(())
    }

    fn next_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let pages = self.filtered.len().div_ceil(PAGE_SIZE).max(1);
        if self.page + 1 < pages {
            self.page += 1;
            self.refresh_rows();
        }
        Ok(())
    }

    fn previous_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.page > 0 {
            self.page -= 1;
            self.refresh_rows();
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
            return Err(CommandError::new("no_selection", "所选曲目已不在当前列表中"));
        }
        self.queue.replace(tracks, 0);
        self.load_current()
    }

    fn play_first(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.filtered.is_empty() {
            return Err(CommandError::new("empty_list", "当前列表没有可播放的歌曲"));
        }
        let tracks = self
            .filtered
            .iter()
            .map(|index| self.library[*index].track.clone())
            .collect();
        self.queue.replace(tracks, 0);
        self.load_current()
    }

    fn toggle_pause(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.state.has_current {
            return Err(CommandError::new("nothing_playing", "还没有正在播放的歌曲"));
        }
        let Some(audio) = &self.audio else {
            return Err(CommandError::new("no_audio", self.audio_error.clone().unwrap_or_else(|| "没有音频输出".into())));
        };
        let paused = !audio.snapshot().paused;
        audio.set_paused(paused).map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        self.state.playing = !paused;
        self.publish_progress();
        Ok(())
    }

    fn next_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if let Some(_) = self.queue.next_index(false) {
            self.load_current()?;
        }
        Ok(())
    }

    fn previous_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if let Some(_) = self.queue.previous_index() {
            self.load_current()?;
        }
        Ok(())
    }

    fn cycle_mode(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mode: PlayMode = self.queue.cycle_mode();
        self.state.mode_label = mode.label().into();
        Ok(())
    }

    fn seek(&mut self, permille: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(audio) = &self.audio else {
            return Err(CommandError::new("no_audio", self.audio_error.clone().unwrap_or_else(|| "没有音频输出".into())));
        };
        if !self.state.has_current || self.current_duration_ms == 0 {
            return Err(CommandError::new("nothing_playing", "还没有正在播放的歌曲"));
        }
        let permille = permille.clamp(0, 1000) as u64;
        let target = self.current_duration_ms as i128 * permille as i128 / 1000;
        let target = target as u64;
        self.base_position_ms = target;
        self.state.progress = permille as i64;
        self.state.position_label = format_duration(target);
        audio.seek(target).map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        Ok(())
    }

    fn set_volume(&mut self, percent: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        let percent = percent.clamp(0, 100);
        self.volume = percent as f32 / 100.0;
        self.state.volume = percent;
        if let Some(audio) = &self.audio {
            audio.set_volume(self.volume).map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        }
        Ok(())
    }
}

fn scan_folder(root: &Path) -> Result<Vec<Track>, String> {
    let mut tracks = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()) else {
            continue;
        };
        if !AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let path_str = path.display().to_string();
        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("未知曲目")
            .to_string();
        let (title, artist, album, duration_ms) = read_metadata(path).unwrap_or_else(|| {
            (fallback_title.clone(), String::new(), String::new(), 0)
        });
        tracks.push(Track {
            id: path_str.clone(),
            title,
            artist,
            album,
            duration_ms,
            origin: TrackOrigin::Local { path: path_str },
        });
    }
    Ok(tracks)
}

fn read_metadata(path: &Path) -> Option<(String, String, String, u64)> {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::probe::Probe;
    use lofty::tag::Accessor;
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let duration = tagged.properties().duration().as_millis() as u64;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let title = tag.and_then(|t| t.title()).map(|v| v.into_owned()).unwrap_or_else(|| {
        path.file_stem().and_then(|s| s.to_str()).unwrap_or("未知曲目").to_string()
    });
    let artist = tag.and_then(|t| t.artist()).map(|v| v.into_owned()).unwrap_or_default();
    let album = tag.and_then(|t| t.album()).map(|v| v.into_owned()).unwrap_or_default();
    Some((title, artist, album, duration))
}
