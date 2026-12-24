//! Sulafat's engine: local library, artwork and lyric cache, user playlists,
//! queue state, audio worker and the Bern protocol.

use bern::CommandError;
use bern::media::MediaSource;
use lilt_audio::{AudioEvent, AudioHandle};
use lilt_domain::{
    PlayMode, Queue, SearchFields, Track, TrackOrigin, format_duration, search_fields,
};
use lilt_lua::{PluginRuntime, PluginSource};
use lilt_protocol::lilt::{
    self, AlbumCard, ArtistRow, LibraryTab, LyricLine, Page, PlaylistRow, PluginRow, QueueRow,
    SearchTab, SettingsSection, SortKey, SourceRow, State, TrackRow,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

const PAGE_SIZE: usize = 50;
const MAX_ALBUM_CARDS: usize = 12;
const MAX_LIBRARY_ALBUMS: usize = 60;
const MAX_LIBRARY_ARTISTS: usize = 60;
const MAX_SEARCH_CARDS: usize = 12;
const MAX_RECENT: usize = 50;
const MAX_RECENT_CARDS: usize = 6;
const MAX_DAILY: usize = 8;
const AUDIO_EXTENSIONS: &[&str] = &["flac", "mp3", "wav", "ogg", "oga", "m4a", "aac"];

const BRAND_ACCENT: (u8, u8, u8) = (240, 100, 108);

#[derive(Clone, Debug)]
struct LyricEntry {
    time_ms: u64,
    text: String,
}

struct IndexedTrack {
    track: Track,
    fields: SearchFields,
    cover: Option<PathBuf>,
    lyrics: Vec<LyricEntry>,
    lyric_source: String,
    meta: String,
    track_no: u32,
    year: Option<u32>,
}

struct ScannedTrack {
    track: Track,
    cover: Option<PathBuf>,
    lyrics: Vec<LyricEntry>,
    lyric_source: String,
    meta: String,
    track_no: u32,
    year: Option<u32>,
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
    #[serde(default)]
    next_playlist_id: u64,
    #[serde(default)]
    volume: Option<i64>,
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
    scan_tx: Sender<Result<Vec<ScannedTrack>, String>>,
    scan_rx: Receiver<Result<Vec<ScannedTrack>, String>>,
    wake: Option<Waker>,
    base_position_ms: u64,
    current_duration_ms: u64,
    volume: f32,
    audio_error: Option<String>,
    initialized: bool,
    current_lyrics: Vec<LyricEntry>,
    lyric_cursor: i64,
    lua_enabled: bool,
    persist: Persist,
    favorites: HashSet<String>,
    selected_album: String,
    selected_artist: String,
    selected_playlist: String,
    recent_plan: Vec<usize>,
    daily_plan: Vec<usize>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LILT_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir).join("Lilt");
    }
    PathBuf::from(".lilt-data")
}

fn persist_path() -> PathBuf {
    data_dir().join("state.json")
}

fn load_persist() -> Persist {
    fs::read(persist_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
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
    if let Ok(dir) = std::env::var("LILT_LIBRARY_DIR") {
        if !dir.trim().is_empty() {
            return dir;
        }
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    home.map(|h| h.join("Music").display().to_string())
        .unwrap_or_else(|| "Music".into())
}

impl Default for LiltEngine {
    fn default() -> Self {
        let (_audio_tx, audio_events) = mpsc::channel();
        let (scan_tx, scan_rx) = mpsc::channel();
        Self {
            state: State {
                tracks: Vec::new(),
                albums: Vec::new(),
                artists: Vec::new(),
                recent: Vec::new(),
                daily: Vec::new(),
                playlists: Vec::new(),
                queue_rows: Vec::new(),
                sources: Vec::new(),
                lyrics: Vec::new(),
                plugins: Vec::new(),
                status: "尚未扫描音乐文件夹".into(),
                feedback: String::new(),
                folder: default_music_folder(),
                query: String::new(),
                scanning: false,
                page: Page::Home,
                library_tab: LibraryTab::Tracks,
                search_tab: SearchTab::All,
                sort_key: SortKey::Added,
                settings_section: SettingsSection::Overview,
                has_tracks: false,
                has_albums: false,
                has_artists: false,
                has_recent: false,
                has_daily: false,
                has_playlists: false,
                has_queue: false,
                has_current: false,
                has_cover: false,
                has_hero_cover: false,
                has_lyrics: false,
                has_plugins: false,
                current_favorite: false,
                hero_album: String::new(),
                hero_title: "Sulafat".into(),
                hero_artist: "天琴 · 本地优先的音乐播放器".into(),
                hero_note: "扫描音乐文件夹后，你的专辑会出现在这里。".into(),
                detail_id: String::new(),
                detail_title: String::new(),
                detail_artist: String::new(),
                detail_count: String::new(),
                detail_meta: String::new(),
                detail_cover: MediaSource::new(""),
                detail_has_cover: false,
                artist_name: String::new(),
                artist_meta: String::new(),
                playlist_id: String::new(),
                playlist_name: String::new(),
                playlist_description: String::new(),
                playlist_count: String::new(),
                cover: MediaSource::new(""),
                hero_cover: MediaSource::new(""),
                current_id: String::new(),
                current_title: String::new(),
                current_artist: String::new(),
                current_album: String::new(),
                current_meta: String::new(),
                position_label: "0:00".into(),
                duration_label: "0:00".into(),
                mode_label: "列表循环".into(),
                library_count: "曲库为空".into(),
                page_label: "第 1 / 1 页".into(),
                queue_count: "0 首".into(),
                lyric_source: String::new(),
                lyric_note: "本地文件中没有找到逐行歌词。".into(),
                palette: make_palette(BRAND_ACCENT),
                progress: 0,
                volume: 80,
                playing: false,
                has_prev: false,
                has_next: false,
                lua_enabled: false,
                lua_status: "Lua 插件已关闭；打开开关后列出本地插件。".into(),
                plugin_dir: plugins_dir().display().to_string(),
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
            current_lyrics: Vec::new(),
            lyric_cursor: -2,
            lua_enabled: false,
            persist: Persist::default(),
            favorites: HashSet::new(),
            selected_album: String::new(),
            selected_artist: String::new(),
            selected_playlist: String::new(),
            recent_plan: Vec::new(),
            daily_plan: Vec::new(),
        }
    }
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
        self.persist = load_persist();
        self.favorites = self.persist.favorites.iter().cloned().collect();
        if let Some(percent) = self.persist.volume {
            let percent = percent.clamp(0, 100);
            self.volume = percent as f32 / 100.0;
            self.state.volume = percent;
        }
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
            if let Err(error) = self.begin_scan(String::new()) {
                self.state.feedback = error.message.clone();
            }
        }
        self.rebuild_view();
    }

    fn save_persist(&self) {
        let _ = fs::create_dir_all(data_dir());
        if let Ok(text) = serde_json::to_string(&self.persist) {
            let _ = fs::write(persist_path(), text);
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
            return Err(CommandError::new(
                "folder_missing",
                format!("文件夹不存在：{folder}"),
            ));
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

    fn apply_scan(&mut self, scanned: Vec<ScannedTrack>) {
        let count = scanned.len();
        self.library = scanned
            .into_iter()
            .map(|item| {
                let fields =
                    search_fields(&item.track.title, &item.track.artist, &item.track.album);
                IndexedTrack {
                    track: item.track,
                    fields,
                    cover: item.cover,
                    lyrics: item.lyrics,
                    lyric_source: item.lyric_source,
                    meta: item.meta,
                    track_no: item.track_no,
                    year: item.year,
                }
            })
            .collect();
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
        self.state.feedback = format!("扫描完成：发现 {count} 首可播放音频。");
        self.page = 0;
        self.rebuild_view();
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
        }
    }

    fn album_entries(&self) -> Vec<(String, Vec<usize>, AlbumCard)> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, item) in self.library.iter().enumerate() {
            groups
                .entry(item.track.display_album().to_string())
                .or_default()
                .push(index);
        }
        let mut entries: Vec<(String, Vec<usize>, AlbumCard)> = Vec::new();
        for (title, indices) in groups {
            let first = &self.library[indices[0]];
            let cover_index = indices
                .iter()
                .copied()
                .find(|i| self.library[*i].cover.is_some());
            let artist = indices
                .iter()
                .map(|i| self.library[*i].track.display_artist().to_string())
                .find(|name| !name.trim().is_empty() && name != "未知艺术家")
                .unwrap_or_else(|| "未知艺术家".into());
            let has_cover = cover_index.is_some();
            let cover = cover_index
                .and_then(|i| self.library[i].cover.as_ref())
                .map(MediaSource::file)
                .unwrap_or_else(|| MediaSource::new(""));
            let sort_key = first.fields.album_sort.clone();
            let card = AlbumCard {
                id: title.clone(),
                title,
                artist,
                count: format!("{} 首", indices.len()),
                cover,
                has_cover,
            };
            entries.push((sort_key, indices, card));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    }

    fn artist_entries(&self) -> Vec<(String, Vec<usize>, ArtistRow)> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, item) in self.library.iter().enumerate() {
            groups
                .entry(item.track.display_artist().to_string())
                .or_default()
                .push(index);
        }
        let mut entries: Vec<(String, Vec<usize>, ArtistRow)> = Vec::new();
        for (name, indices) in groups {
            let cover_index = indices
                .iter()
                .copied()
                .find(|i| self.library[*i].cover.is_some());
            let mut albums: HashSet<String> = HashSet::new();
            for index in &indices {
                albums.insert(self.library[*index].track.display_album().to_string());
            }
            let has_cover = cover_index.is_some();
            let cover = cover_index
                .and_then(|i| self.library[i].cover.as_ref())
                .map(MediaSource::file)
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
        entries.sort_by(|a, b| a.0.cmp(&b.0));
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
                SortKey::Title => ia
                    .fields
                    .title_sort
                    .cmp(&ib.fields.title_sort)
                    .then_with(|| ia.fields.artist_sort.cmp(&ib.fields.artist_sort)),
                SortKey::Artist => ia
                    .fields
                    .artist_sort
                    .cmp(&ib.fields.artist_sort)
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort)),
                SortKey::FavoriteTime => self
                    .favorite_time(&ib.track.id)
                    .cmp(&self.favorite_time(&ia.track.id))
                    .then_with(|| ia.fields.title_sort.cmp(&ib.fields.title_sort)),
            }
        });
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
        self.state.has_tracks = false;
        self.state.has_prev = false;
        self.state.has_next = false;
        self.state.albums.clear();
        self.state.has_albums = false;
        self.state.artists.clear();
        self.state.has_artists = false;
    }

    fn rebuild_view(&mut self) {
        self.update_library_summary();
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
        self.refresh_queue_rows();
    }

    fn build_home(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let entries = self.album_entries();
        self.state.has_albums = !entries.is_empty();
        let hero_index = entries
            .iter()
            .enumerate()
            .max_by_key(|(_, (_, indices, _))| indices.len())
            .map(|(index, _)| index);
        if let Some(index) = hero_index {
            let card = &entries[index].2;
            self.state.hero_album = card.id.clone();
            self.state.hero_title = card.title.clone();
            self.state.hero_artist = card.artist.clone();
            self.state.hero_note = format!("本地专辑 · 收录 {} · 原生播放", card.count);
            self.state.has_hero_cover = card.has_cover;
            self.state.hero_cover = card.cover.clone();
        } else {
            self.state.hero_album.clear();
            self.state.hero_title = "Sulafat".into();
            self.state.hero_artist = "天琴 · 本地优先的音乐播放器".into();
            self.state.hero_note = "扫描音乐文件夹后，你的专辑会出现在这里。".into();
            self.state.has_hero_cover = false;
            self.state.hero_cover = MediaSource::new("");
        }
        self.state.albums = entries
            .into_iter()
            .take(MAX_ALBUM_CARDS)
            .map(|(_, _, card)| card)
            .collect();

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

        // Daily picks: a stable, date-seeded selection from the local library.
        let day = now_secs() / 86_400;
        let mut picks: Vec<usize> = (0..self.library.len()).collect();
        picks.sort_by_key(|&index| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            day.hash(&mut hasher);
            self.library[index].track.id.hash(&mut hasher);
            hasher.finish()
        });
        picks.truncate(MAX_DAILY);
        let daily_rows: Vec<TrackRow> = picks
            .iter()
            .enumerate()
            .map(|(offset, &index)| self.make_row(index, offset))
            .collect();
        self.state.has_daily = !daily_rows.is_empty();
        self.state.daily = daily_rows;
        self.daily_plan = picks;
        self.state.page_label = "第 1 / 1 页".into();
        self.state.status = if self.library.is_empty() {
            "曲库为空。去设置里选择音乐文件夹，或点“重新扫描”。".into()
        } else {
            format!(
                "推荐 · 最近播放 · 每日推荐 · 共 {} 首本地歌曲",
                self.library.len()
            )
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
                let mut indices: Vec<usize> = (0..self.library.len())
                    .filter(|i| self.favorites.contains(&self.library[*i].track.id))
                    .collect();
                self.sort_indices(&mut indices, self.state.sort_key.clone());
                self.filtered = indices;
                self.refresh_rows_from_filtered();
                self.state.status = if self.filtered.is_empty() {
                    "还没有喜欢的歌曲。在正在播放页点“喜欢这首”即可收藏本地歌曲。".into()
                } else {
                    format!("我喜欢 · {} 首", self.filtered.len())
                };
            }
            LibraryTab::Albums => {
                self.state.albums = self
                    .album_entries()
                    .into_iter()
                    .take(MAX_LIBRARY_ALBUMS)
                    .map(|(_, _, card)| card)
                    .collect();
                self.state.has_albums = !self.state.albums.is_empty();
                self.state.status = format!(
                    "专辑 · 共 {} 张，显示前 {} 张 · 点开查看曲目",
                    self.album_entries().len(),
                    self.state.albums.len()
                );
            }
            LibraryTab::Artists => {
                self.state.artists = self
                    .artist_entries()
                    .into_iter()
                    .take(MAX_LIBRARY_ARTISTS)
                    .map(|(_, _, row)| row)
                    .collect();
                self.state.has_artists = !self.state.artists.is_empty();
                self.state.status = format!(
                    "艺术家 · 共 {} 位，显示前 {} 位",
                    self.artist_entries().len(),
                    self.state.artists.len()
                );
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

        let albums: Vec<AlbumCard> = self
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
            .map(|(_, _, card)| card)
            .collect();
        self.state.has_albums = !albums.is_empty();
        self.state.albums = albums;

        let artists: Vec<ArtistRow> = self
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
            .map(|(_, _, row)| row)
            .collect();
        self.state.has_artists = !artists.is_empty();
        self.state.artists = artists;

        let mut sources = vec![SourceRow {
            id: "local".into(),
            name: "本地曲库".into(),
            detail: format!("{} 首本地歌曲 · 始终可用", self.library.len()),
            active: true,
        }];
        if self.lua_enabled {
            sources.push(SourceRow {
                id: "lua".into(),
                name: "Lua 插件".into(),
                detail: format!(
                    "已启用 · {} 个本地插件已加载（测试版不提供在线音源）",
                    self.state.plugins.len()
                ),
                active: false,
            });
        } else {
            sources.push(SourceRow {
                id: "lua".into(),
                name: "Lua 音源".into(),
                detail: "已关闭 · 纯本地模式：不会请求任何在线来源".into(),
                active: false,
            });
        }
        self.state.sources = sources;
        self.state.status = if self.query.trim().is_empty() {
            "输入关键词搜索本地曲库（支持中文拼音首字母）".into()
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
        let Some((_, indices, card)) = entries
            .iter()
            .find(|(_, _, card)| card.id == self.selected_album)
            .cloned()
        else {
            self.state.detail_title.clear();
            self.state.detail_id.clear();
            self.state.status = "所选专辑不在当前曲库中。".into();
            return;
        };
        self.state.detail_id = card.id.clone();
        self.state.detail_title = card.title.clone();
        self.state.detail_artist = card.artist.clone();
        self.state.detail_count = card.count.clone();
        self.state.detail_has_cover = card.has_cover;
        self.state.detail_cover = card.cover.clone();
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
    }

    fn build_artist_detail(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let mut indices: Vec<usize> = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, item)| item.track.display_artist() == self.selected_artist)
            .map(|(index, _)| index)
            .collect();
        if indices.is_empty() {
            self.state.artist_name.clear();
            self.state.artist_meta.clear();
            self.state.status = "所选艺术家不在当前曲库中。".into();
            return;
        }
        self.sort_indices(&mut indices, SortKey::Title);
        let mut albums: HashSet<&str> = HashSet::new();
        for &i in &indices {
            albums.insert(self.library[i].track.display_album());
        }
        self.state.artist_name = self.selected_artist.clone();
        self.state.artist_meta = format!("{} 首歌曲 · {} 张专辑", indices.len(), albums.len());
        // Albums by this artist, shown as cards above the songs.
        let album_cards: Vec<AlbumCard> = self
            .album_entries()
            .into_iter()
            .filter(|(_, _, card)| card.artist == self.selected_artist)
            .take(MAX_ALBUM_CARDS)
            .map(|(_, _, card)| card)
            .collect();
        self.state.has_albums = !album_cards.is_empty();
        self.state.albums = album_cards;
        self.filtered = indices;
        self.refresh_detail_rows();
        self.state.status = format!("艺术家 · {}", self.state.artist_name);
    }

    fn build_playlists(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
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
        self.state.status = format!("歌单 · {} 个", self.persist.playlists.len());
    }

    fn build_playlist_detail(&mut self) {
        self.clear_list_state();
        self.filtered.clear();
        let Some(record) = self
            .persist
            .playlists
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
    }

    fn refresh_queue_rows(&mut self) {
        let items = self.queue.items().to_vec();
        let current = self.queue.current_index();
        let rows: Vec<QueueRow> = items
            .iter()
            .enumerate()
            .map(|(index, track)| QueueRow {
                id: format!("q-{index}"),
                index_label: format!("{:02}", index + 1),
                title: track.title.clone(),
                artist: track.display_artist().into(),
                duration: format_duration(track.duration_ms),
                position: index as i64,
                active: Some(index) == current,
            })
            .collect();
        self.state.has_queue = !rows.is_empty();
        self.state.queue_count = format!("{} 首", rows.len());
        self.state.queue_rows = rows;
    }

    // -----------------------------------------------------------------------
    // Playback and lyrics
    // -----------------------------------------------------------------------

    fn set_palette_for_cover(&mut self, cover: Option<&Path>) {
        let accent = cover
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| accent_from_image(&bytes))
            .unwrap_or(BRAND_ACCENT);
        self.state.palette = make_palette(accent);
    }

    fn load_current(&mut self) -> Result<(), CommandError> {
        let Some(track) = self.queue.current().cloned() else {
            return Ok(());
        };
        let TrackOrigin::Local { path } = &track.origin else {
            return Err(CommandError::new(
                "remote_unavailable",
                "在线曲目解析器尚未接入",
            ));
        };
        let Some(audio) = &self.audio else {
            return Err(CommandError::new(
                "no_audio",
                self.audio_error
                    .clone()
                    .unwrap_or_else(|| "没有音频输出".into()),
            ));
        };
        self.base_position_ms = 0;
        self.current_duration_ms = track.duration_ms;
        audio
            .load(path, 0)
            .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        audio.set_volume(self.volume).ok();
        self.state.has_current = true;
        self.state.current_id = track.id.clone();
        self.state.current_title = track.title.clone();
        self.state.current_artist = track.display_artist().to_string();
        self.state.current_album = track.display_album().to_string();
        self.state.playing = true;
        self.state.progress = 0;
        self.state.position_label = "0:00".into();
        self.state.duration_label = format_duration(track.duration_ms);
        self.state.has_cover = false;
        self.state.cover = MediaSource::new("");
        self.state.current_meta.clear();
        self.current_lyrics.clear();
        self.lyric_cursor = -2;
        self.state.lyric_source.clear();
        self.state.has_lyrics = false;
        self.state.lyrics.clear();
        self.state.current_favorite = self.favorites.contains(&track.id);
        let mut cover_path: Option<PathBuf> = None;
        // Recently played: newest first, distinct, persisted.
        self.persist.recent.retain(|id| id != &track.id);
        self.persist.recent.insert(0, track.id.clone());
        self.persist.recent.truncate(MAX_RECENT);
        self.save_persist();
        if let Some(index) = self.by_id.get(&track.id).copied() {
            let item = &self.library[index];
            if let Some(cover) = &item.cover {
                if cover.is_file() {
                    self.state.has_cover = true;
                    self.state.cover = MediaSource::file(cover);
                    cover_path = Some(cover.clone());
                }
            }
            self.state.current_meta = item.meta.clone();
            self.current_lyrics = item.lyrics.clone();
            self.state.lyric_source = item.lyric_source.clone();
        }
        self.state.has_lyrics = !self.current_lyrics.is_empty();
        if !self.state.has_lyrics {
            self.state.lyric_note = "本地文件中没有找到逐行歌词。".into();
        }
        self.set_palette_for_cover(cover_path.as_deref());
        self.publish_progress();
        self.sync_lyrics(0);
        self.refresh_queue_rows();
        Ok(())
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
        self.state.progress = permille.clamp(0, 1000);
        self.state.position_label = format_duration(position);
        self.state.playing = self.state.has_current && !snapshot.paused;
        position
    }

    fn sync_lyrics(&mut self, position_ms: u64) {
        if self.current_lyrics.is_empty() {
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
        if cursor == self.lyric_cursor && !self.state.lyrics.is_empty() {
            return;
        }
        self.lyric_cursor = cursor;
        // Keep a nine-line window around the active line so the stage follows
        // the song without an inner scroll view or a wall of text.
        let total = self.current_lyrics.len();
        let center = active.unwrap_or(0);
        let mut start = center.saturating_sub(4);
        if start + 9 > total {
            start = total.saturating_sub(9);
        }
        let end = (start + 9).min(total);
        self.state.lyrics = self
            .current_lyrics
            .iter()
            .enumerate()
            .skip(start)
            .take(end.saturating_sub(start))
            .map(|(i, line)| LyricLine {
                id: format!("line-{i}"),
                text: line.text.clone(),
                active: Some(i) == active,
            })
            .collect();
    }

    // -----------------------------------------------------------------------
    // Plugins (beta: loading and listing only)
    // -----------------------------------------------------------------------

    fn scan_plugins(&mut self) {
        let dir = plugins_dir();
        let _ = fs::create_dir_all(&dir);
        self.state.plugin_dir = dir.display().to_string();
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
        for folder in folders {
            if !folder.join("manifest.json").is_file() {
                continue;
            }
            let fallback_id = folder
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("plugin")
                .to_string();
            let source = match PluginSource::load_dir(&folder) {
                Ok(source) => source,
                Err(error) => {
                    failures += 1;
                    rows.push(PluginRow {
                        id: fallback_id.clone(),
                        name: fallback_id,
                        version: "—".into(),
                        status: format!("清单无效：{error}"),
                        permissions: String::new(),
                        description: String::new(),
                        ok: false,
                    });
                    continue;
                }
            };
            let id = source.manifest.id.clone();
            let name = source.manifest.name.clone();
            let version = source.manifest.version.clone();
            let permissions = describe_permissions(&source.manifest.permissions);
            match PluginRuntime::new(&source) {
                Ok(runtime) => match runtime.describe() {
                    Ok(value) => rows.push(PluginRow {
                        id,
                        name,
                        version,
                        status: format!("已加载 · API v{}", runtime.manifest().api_version),
                        permissions,
                        description: describe_plugin(&value),
                        ok: true,
                    }),
                    Err(error) => {
                        failures += 1;
                        rows.push(PluginRow {
                            id,
                            name,
                            version,
                            status: format!("describe 失败：{error}"),
                            permissions,
                            description: String::new(),
                            ok: false,
                        });
                    }
                },
                Err(error) => {
                    failures += 1;
                    rows.push(PluginRow {
                        id,
                        name,
                        version,
                        status: format!("加载失败：{error}"),
                        permissions,
                        description: String::new(),
                        ok: false,
                    });
                }
            }
        }
        let count = rows.len();
        self.state.has_plugins = count > 0;
        self.state.plugins = rows;
        self.state.lua_status = if count == 0 {
            format!(
                "未发现插件。把含 manifest.json 的插件文件夹放进 {} 后重新加载。",
                dir.display()
            )
        } else if failures == 0 {
            format!("已加载 {count} 个本地插件 · 仅加载与展示，不提供音源")
        } else {
            format!("发现 {count} 个插件，其中 {failures} 个未通过校验 · 不提供音源")
        };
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
    if parts.is_empty() {
        "未声明额外权限".into()
    } else {
        parts.join(" · ")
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

impl lilt::Engine for LiltEngine {
    fn state(&self) -> &State {
        &self.state
    }

    fn wake(&mut self) {
        self.ensure_initialized();
        while let Ok(result) = self.scan_rx.try_recv() {
            self.state.scanning = false;
            match result {
                Ok(tracks) => self.apply_scan(tracks),
                Err(error) => {
                    self.state.feedback = error;
                }
            }
        }
        while let Ok(event) = self.audio_events.try_recv() {
            match event {
                AudioEvent::Ended => {
                    if self.queue.next_index(true).is_some() {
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
                        self.refresh_queue_rows();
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
                    self.refresh_queue_rows();
                }
            }
        }
        if self.state.has_current {
            let position = self.publish_progress();
            self.sync_lyrics(position);
        }
    }
}

impl lilt::Commands for LiltEngine {
    fn go(&mut self, page: Page) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.page = page;
        self.page = 0;
        self.rebuild_view();
        Ok(())
    }

    fn back(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let target = match self.state.page {
            Page::Album | Page::Artist => Page::Library,
            Page::PlaylistDetail => Page::Playlists,
            Page::NowPlaying => Page::Home,
            _ => Page::Home,
        };
        self.state.page = target;
        self.page = 0;
        self.rebuild_view();
        Ok(())
    }

    fn set_library_tab(&mut self, tab: LibraryTab) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.library_tab = tab;
        self.state.page = Page::Library;
        self.page = 0;
        self.rebuild_view();
        Ok(())
    }

    fn set_search_tab(&mut self, tab: SearchTab) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.state.search_tab = tab;
        self.state.page = Page::Search;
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
        self.state.page = Page::Settings;
        Ok(())
    }

    fn scan(&mut self, folder: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.begin_scan(folder)
    }

    fn rescan(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let folder = self.state.folder.clone();
        self.begin_scan(folder)
    }

    fn search(&mut self, query: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query = query;
        self.state.query = self.query.clone();
        self.state.page = Page::Search;
        self.page = 0;
        self.rebuild_view();
        Ok(())
    }

    fn clear_search(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.query.clear();
        self.state.query.clear();
        self.page = 0;
        if self.state.page == Page::Search {
            self.rebuild_view();
        }
        Ok(())
    }

    fn next_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        let pages = self.filtered.len().div_ceil(PAGE_SIZE).max(1);
        if self.page + 1 < pages {
            self.page += 1;
            self.refresh_rows_from_filtered();
        }
        Ok(())
    }

    fn previous_page(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.page > 0 {
            self.page -= 1;
            self.refresh_rows_from_filtered();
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
        self.queue.replace(tracks, 0);
        self.load_current()
    }

    fn play_track(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let tracks: Vec<Track> = self
            .filtered
            .iter()
            .map(|index| self.library[*index].track.clone())
            .collect();
        let Some(start) = tracks.iter().position(|track| track.id == id) else {
            return Err(CommandError::new(
                "no_selection",
                "所选曲目已不在当前列表中",
            ));
        };
        self.queue.replace(tracks, start);
        self.load_current()
    }

    fn play_album(&mut self, album: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let mut chosen: Vec<(u32, String, Track)> = self
            .library
            .iter()
            .filter(|item| item.track.display_album() == album)
            .map(|item| {
                (
                    item.track_no,
                    item.fields.title_sort.clone(),
                    item.track.clone(),
                )
            })
            .collect();
        if chosen.is_empty() {
            return Err(CommandError::new("unknown_album", "没有找到这张专辑"));
        }
        chosen.sort_by(|a, b| (a.0, a.1.as_str()).cmp(&(b.0, b.1.as_str())));
        let tracks: Vec<Track> = chosen.into_iter().map(|(_, _, track)| track).collect();
        self.queue.replace(tracks, 0);
        self.load_current()
    }

    fn play_first(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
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
        self.queue.replace(tracks, 0);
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
        self.queue.replace(tracks, start);
        self.load_current()
    }

    fn play_daily(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let tracks: Vec<Track> = self
            .daily_plan
            .iter()
            .map(|&i| self.library[i].track.clone())
            .collect();
        let Some(start) = tracks.iter().position(|track| track.id == id) else {
            return Err(CommandError::new("no_selection", "每日推荐中没有这首歌"));
        };
        self.queue.replace(tracks, start);
        self.load_current()
    }

    fn toggle_favorite(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        if !self.by_id.contains_key(&id) {
            return Err(CommandError::new("unknown_track", "没有找到这首歌"));
        }
        if self.favorites.contains(&id) {
            self.favorites.remove(&id);
            self.persist.favorite_time.remove(&id);
        } else {
            self.favorites.insert(id.clone());
            self.persist.favorite_time.insert(id.clone(), now_secs());
        }
        self.persist.favorites = self.favorites.iter().cloned().collect();
        self.save_persist();
        if self.queue.current().map(|track| track.id.as_str()) == Some(id.as_str()) {
            self.state.current_favorite = self.favorites.contains(&id);
        }
        self.rebuild_view();
        Ok(())
    }

    fn open_album(&mut self, album: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.selected_album = album;
        self.state.page = Page::Album;
        self.page = 0;
        self.rebuild_view();
        if self.state.detail_title.is_empty() {
            return Err(CommandError::new("unknown_album", "没有找到这张专辑"));
        }
        Ok(())
    }

    fn open_artist(&mut self, artist: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.selected_artist = artist;
        self.state.page = Page::Artist;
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
        self.state.page = Page::Playlists;
        self.rebuild_view();
        Ok(())
    }

    fn open_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        self.selected_playlist = id;
        self.state.page = Page::PlaylistDetail;
        self.page = 0;
        self.rebuild_view();
        if self.state.playlist_id.is_empty() {
            return Err(CommandError::new("unknown_playlist", "没有找到这个歌单"));
        }
        Ok(())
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
        self.state.page = Page::Playlists;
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
        self.queue.replace(tracks, 0);
        self.load_current()
    }

    fn add_current_to_playlist(&mut self, id: String) -> Result<(), CommandError> {
        self.ensure_initialized();
        let Some(track_id) = self.queue.current().map(|track| track.id.clone()) else {
            return Err(CommandError::new("nothing_current", "还没有正在播放的歌曲"));
        };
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
            return Ok(());
        }
        record.tracks.push(track_id);
        self.save_persist();
        self.state.feedback = "已把当前歌曲加入歌单".into();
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
        let current_id = self.queue.current().map(|track| track.id.clone());
        let mut items = self.queue.items().to_vec();
        match key {
            SortKey::Title => items.sort_by_key(|track| {
                search_fields(&track.title, &track.artist, &track.album).title_sort
            }),
            SortKey::Artist => items.sort_by_key(|track| {
                search_fields(&track.title, &track.artist, &track.album).artist_sort
            }),
            SortKey::Added => items.sort_by(|a, b| self.added_at(&b.id).cmp(&self.added_at(&a.id))),
            SortKey::FavoriteTime => {
                items.sort_by(|a, b| self.favorite_time(&b.id).cmp(&self.favorite_time(&a.id)))
            }
        }
        let start = current_id
            .and_then(|id| items.iter().position(|track| track.id == id))
            .unwrap_or(0);
        self.queue.replace(items, start);
        self.refresh_queue_rows();
        Ok(())
    }

    fn play_queue_at(&mut self, position: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if position < 0 || position as usize >= self.queue.len() {
            return Err(CommandError::new("no_selection", "播放队列中没有这个位置"));
        }
        self.queue.play_index(position as usize);
        self.load_current()
    }

    fn remove_queue_at(&mut self, position: i64) -> Result<(), CommandError> {
        self.ensure_initialized();
        if position < 0 || position as usize >= self.queue.len() {
            return Ok(());
        }
        let index = position as usize;
        let current = self.queue.current_index().unwrap_or(0);
        let mut items = self.queue.items().to_vec();
        if items.len() == 1 {
            self.queue.replace(Vec::new(), 0);
            self.queue.stop();
            if let Some(audio) = &self.audio {
                let _ = audio.stop();
            }
            self.state.has_current = false;
            self.state.playing = false;
            self.refresh_queue_rows();
            return Ok(());
        }
        items.remove(index);
        if index == current {
            let next = index.min(items.len() - 1);
            self.queue.replace(items, next);
            self.load_current()?;
        } else {
            let new_current = if index < current {
                current - 1
            } else {
                current
            };
            self.queue.replace(items, new_current);
            self.refresh_queue_rows();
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
        let current_id = self.queue.current().map(|track| track.id.clone());
        let mut items = self.queue.items().to_vec();
        items.swap(index, target as usize);
        let start = current_id
            .and_then(|id| items.iter().position(|track| track.id == id))
            .unwrap_or(0);
        self.queue.replace(items, start);
        self.refresh_queue_rows();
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
        self.sync_lyrics(position);
        Ok(())
    }

    fn next_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue.next_index(false).is_some() {
            self.load_current()?;
        }
        Ok(())
    }

    fn previous_track(&mut self) -> Result<(), CommandError> {
        self.ensure_initialized();
        if self.queue.previous_index().is_some() {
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
        let permille = permille.clamp(0, 1000) as u64;
        let target = self.current_duration_ms as i128 * permille as i128 / 1000;
        let target = target as u64;
        self.base_position_ms = target;
        self.state.progress = permille as i64;
        self.state.position_label = format_duration(target);
        audio
            .seek(target)
            .map_err(|e| CommandError::new("audio_failed", e.to_string()))?;
        self.sync_lyrics(target);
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
        let _ = fs::create_dir_all(data_dir());
        let _ = fs::write(lua_setting_path(), if enabled { b"1" } else { b"0" });
        if enabled {
            self.scan_plugins();
        } else {
            self.state.plugins.clear();
            self.state.has_plugins = false;
            self.state.lua_status = "Lua 插件已关闭；打开开关后列出本地插件。".into();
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
        self.rebuild_view();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Scanning: tags, artwork cache and local lyrics
// ---------------------------------------------------------------------------

fn scan_folder(root: &Path) -> Result<Vec<ScannedTrack>, String> {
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
        tracks.push(scan_one(path, &ext));
    }
    Ok(tracks)
}

fn scan_one(path: &Path, ext: &str) -> ScannedTrack {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::probe::Probe;
    use lofty::tag::Accessor;

    let path_str = path.display().to_string();
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未知曲目")
        .to_string();
    let mut scanned = ScannedTrack {
        track: Track {
            id: path_str.clone(),
            title: fallback_title.clone(),
            artist: String::new(),
            album: String::new(),
            duration_ms: 0,
            origin: TrackOrigin::Local {
                path: path_str.clone(),
            },
        },
        cover: None,
        lyrics: Vec::new(),
        lyric_source: String::new(),
        meta: ext.to_ascii_uppercase(),
        track_no: 0,
        year: None,
    };
    let Ok(tagged) = Probe::open(path).and_then(|probe| probe.read().map_err(Into::into)) else {
        return scanned;
    };
    let properties = tagged.properties();
    let duration_ms = properties.duration().as_millis() as u64;
    let mut meta_parts = vec![ext.to_ascii_uppercase()];
    if let Some(rate) = properties.sample_rate() {
        if rate > 0 {
            meta_parts.push(format!("{:.1} kHz", rate as f64 / 1000.0));
        }
    }
    if let Some(depth) = properties.bit_depth() {
        if depth > 0 {
            meta_parts.push(format!("{depth} bit"));
        }
    }
    scanned.meta = meta_parts.join(" · ");
    scanned.track.duration_ms = duration_ms;
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return scanned;
    };
    if let Some(title) = tag.title() {
        if !title.trim().is_empty() {
            scanned.track.title = title.into_owned();
        }
    }
    if let Some(artist) = tag.artist() {
        scanned.track.artist = artist.into_owned();
    }
    if let Some(album) = tag.album() {
        scanned.track.album = album.into_owned();
    }
    scanned.track_no = tag.track().unwrap_or(0);
    scanned.year = tag.year();

    // Artwork: cache the first embedded picture beside the user's library data.
    if let Some(picture) = tag.pictures().first() {
        let data = picture.data();
        if !data.is_empty() {
            if let Some(cover) = cache_cover(data) {
                scanned.cover = Some(cover);
            }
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
    if scanned.lyrics.is_empty() {
        if let Some(lines) = read_sidecar_lrc(path) {
            scanned.lyrics = lines;
            scanned.lyric_source = "同名 LRC".into();
        }
    }
    scanned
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
    let dir = data_dir().join("covers");
    if fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let path = dir.join(format!("{hash}.{ext}"));
    if !path.is_file() && fs::write(&path, data).is_err() {
        return None;
    }
    Some(path)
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
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes)
        .trim_start_matches('\u{feff}')
        .to_string()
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
        let content = strip_word_tags(rest).trim().to_string();
        if content.is_empty() {
            continue;
        }
        for ms in stamps {
            out.push(LyricEntry {
                time_ms: ms,
                text: content.clone(),
            });
        }
    }
    out.sort_by_key(|entry| entry.time_ms);
    out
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
    let (r, g, b) = normalize_accent(accent);
    let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
    let on = if relative_luminance(r, g, b) > 0.32 {
        "#16090C"
    } else {
        "#FFFFFF"
    };
    format!(
        "{{\"accent\":{{\"light\":\"{hex}\",\"dark\":\"{hex}\"}},\"on_accent\":{{\"light\":\"{on}\",\"dark\":\"{on}\"}}}}"
    )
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
    let s = s.max(0.45).min(0.82);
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
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        png::ColorType::Grayscale => out.iter().flat_map(|&v| [v, v, v]).collect(),
        png::ColorType::GrayscaleAlpha => out
            .chunks_exact(2)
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
    fn lrc_accepts_three_digit_milliseconds() {
        let lines = parse_lrc("[01:02.345]Line\n[00:03.4]Short");
        assert_eq!(lines[0].time_ms, 3_400);
        assert_eq!(lines[1].time_ms, 62_345);
    }

    #[test]
    fn palette_is_valid_json_and_keeps_contrast() {
        let palette = make_palette((20, 20, 22));
        let value: serde_json::Value = serde_json::from_str(&palette).unwrap();
        assert!(value["accent"]["dark"].as_str().unwrap().starts_with('#'));
        assert!(
            value["on_accent"]["dark"]
                .as_str()
                .unwrap()
                .starts_with('#')
        );
        let (r, g, b) = normalize_accent((20, 20, 22));
        assert!(relative_luminance(r, g, b) > 0.15);
    }
}
