//! The typed contract between the native Bern interface and Lilt's engine.

#[bern::protocol(namespace = "lilt", version = 1)]
pub mod lilt {
    use bern::prelude::*;

    #[value]
    pub struct TrackRow {
        pub id: String,
        #[content]
        pub title: String,
        #[content]
        pub artist: String,
        #[content]
        pub album: String,
        #[content]
        pub duration: String,
    }

    #[state]
    pub struct State {
        #[keyed(id)]
        pub tracks: Vec<TrackRow>,
        #[content]
        pub status: String,
        #[content]
        pub feedback: String,
        #[content]
        pub folder: String,
        #[content]
        pub query: String,
        pub scanning: bool,
        pub has_current: bool,
        #[content]
        pub current_title: String,
        #[content]
        pub current_artist: String,
        #[content]
        pub position_label: String,
        #[content]
        pub duration_label: String,
        #[content]
        pub mode_label: String,
        pub progress: i64,
        pub volume: i64,
        pub playing: bool,
    }

    #[commands]
    pub trait Commands {
        /// Start scanning a folder in the background. An empty folder means the default music folder.
        fn scan(&mut self, folder: String) -> Result<(), CommandError>;
        fn search(&mut self, query: String) -> Result<(), CommandError>;
        fn clear_search(&mut self) -> Result<(), CommandError>;
        fn next_page(&mut self) -> Result<(), CommandError>;
        fn previous_page(&mut self) -> Result<(), CommandError>;
        /// Play the selected tracks in list order.
        fn play(&mut self, ids: Vec<String>) -> Result<(), CommandError>;
        /// Play all currently filtered tracks from the first one.
        fn play_first(&mut self) -> Result<(), CommandError>;
        fn toggle_pause(&mut self) -> Result<(), CommandError>;
        fn next_track(&mut self) -> Result<(), CommandError>;
        fn previous_track(&mut self) -> Result<(), CommandError>;
        fn cycle_mode(&mut self) -> Result<(), CommandError>;
        /// Seek to a position measured in thousandths of the track duration.
        fn seek(&mut self, permille: i64) -> Result<(), CommandError>;
        fn set_volume(&mut self, percent: i64) -> Result<(), CommandError>;
    }
}
