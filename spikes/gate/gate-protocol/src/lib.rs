//! The protocol of Gate: the state the interface shows, and the commands
//! that change it. The interface and command line both go
//! through these commands.

#[bern::protocol(namespace = "gate", version = 1)]
pub mod gate {
    use bern::prelude::*;

    #[value]
    pub struct Row {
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
        /// The currently visible page of generated rows.
        pub rows: Vec<Row>,
        pub total: i64,
        pub page: i64,
        pub pages: i64,
        pub page_size: i64,
        #[content]
        pub status: String,
        /// How many times the probe button was pressed.
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn add_one(&mut self) -> Result<(), CommandError>;
        fn reset(&mut self) -> Result<(), CommandError>;
        fn next_page(&mut self) -> Result<(), CommandError>;
        fn previous_page(&mut self) -> Result<(), CommandError>;
    }
}
