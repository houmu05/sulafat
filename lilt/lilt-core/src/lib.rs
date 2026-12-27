//! Bern protocol adapter over the shared Sulafat backend.
//!
//! The GUI and the generated CLI both enter through this adapter. It owns no
//! domain state: commands are forwarded to `lilt-backend`, and the GUI only
//! reads an immutable [`Snapshot`]. After every command or wake-up the adapter
//! pulls a new snapshot, stores it, and records a [`BackendEvent`] carrying the
//! revision that changed. Bern publishes that cached snapshot to native views
//! and remote clients; the same event log is available to in-process clients.

use bern::CommandError;
use lilt_backend::{Backend, BackendEvent};
use lilt_protocol::lilt::{
    self, Appearance, ConsoleTab, LibraryTab, OnlineQuality, Page, SearchTab, SettingsSection,
    Snapshot, SortKey,
};

/// In-process protocol adapter. This is what Bern constructs as `LiltEngine`.
pub struct LiltEngine {
    backend: Backend,
    snapshot: Snapshot,
    events: Vec<BackendEvent>,
}

impl Default for LiltEngine {
    fn default() -> Self {
        let mut backend = Backend::default();
        let snapshot = backend.publish_snapshot();
        Self {
            backend,
            snapshot,
            events: Vec::new(),
        }
    }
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
        Some(event)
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

impl lilt::Engine for LiltEngine {
    fn state(&self) -> &Snapshot {
        &self.snapshot
    }

    fn wake(&mut self) {
        <Backend as lilt::Engine>::wake(&mut self.backend);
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
    fn set_online_quality(quality: OnlineQuality);
    fn scan(folder: String);
    fn rescan();
    fn grant_storage();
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
    fn play_daily(id: String);
    fn toggle_favorite(id: String);
    fn open_source_detail(id: String);
    fn close_source_detail();
    fn open_album(album: String);
    fn open_artist(artist: String);
    fn create_playlist(name: String);
    fn open_playlist(id: String);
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
    fn seek(permille: i64);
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
    fn online_logout();
    fn start_qr_login();
    fn cancel_qr_login();
    fn refresh_online_session();
    fn check_update(current: String);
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
}
