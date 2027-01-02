//! Per-call execution budget shared with Luau's interrupt callback.

use std::sync::Mutex;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

/// Budget units charged per Luau interrupt callback.
///
/// This is an *approximation*, not an exact retired-instruction count: Luau
/// invokes its interrupt callback at safepoints (function calls, returns and
/// loop back-edges) and mlua does not expose a per-instruction counter.
/// Charging one unit per interrupt is deliberately permissive for real plugins
/// (one safepoint normally covers many VM instructions) while still bounding
/// tight loops. The wall-clock deadline is checked independently.
pub(crate) const INSTRUCTION_QUANTUM: u64 = 1;

const INSTRUCTION_REASON: &str = "exceeded the instruction budget";
const WALL_REASON: &str = "exceeded the wall-clock budget";

struct BudgetState {
    used: u64,
    deadline: Instant,
    exhausted: bool,
    reason: &'static str,
}

/// Shared budget state for one runtime (and any rebuilt VM it owns).
pub(crate) struct Budget {
    max_instructions: u64,
    state: Mutex<BudgetState>,
}

impl Budget {
    pub(crate) fn new(max_instructions: u64) -> Self {
        Self {
            max_instructions,
            state: Mutex::new(BudgetState {
                used: 0,
                deadline: Instant::now(),
                exhausted: true,
                reason: "",
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, BudgetState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Start a new execution window. Called before entry bootstrapping and
    /// before every plugin call.
    pub(crate) fn arm(&self, wall_timeout: Duration) {
        let now = Instant::now();
        let deadline = now
            .checked_add(wall_timeout)
            .unwrap_or_else(|| now + Duration::from_secs(365 * 24 * 60 * 60));
        let mut state = self.lock();
        state.used = 0;
        state.deadline = deadline;
        state.exhausted = false;
        state.reason = "";
    }

    /// Charge one interrupt quantum. Returns true when the VM must stop.
    pub(crate) fn charge(&self) -> bool {
        let mut state = self.lock();
        if state.exhausted {
            return true;
        }
        state.used = state.used.saturating_add(INSTRUCTION_QUANTUM);
        if state.used > self.max_instructions {
            state.exhausted = true;
            state.reason = INSTRUCTION_REASON;
            return true;
        }
        if Instant::now() >= state.deadline {
            state.exhausted = true;
            state.reason = WALL_REASON;
            return true;
        }
        false
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.lock().exhausted
    }

    /// The wall-clock deadline of the current call. Used by host network
    /// pacing so a rate-limit wait can never outlive the plugin call budget.
    pub(crate) fn deadline(&self) -> Instant {
        self.lock().deadline
    }

    pub(crate) fn reason(&self) -> &'static str {
        let state = self.lock();
        if state.exhausted { state.reason } else { "" }
    }

    /// Enforce the wall-clock deadline after a host call or a successful
    /// return without charging another instruction quantum.
    pub(crate) fn check_deadline(&self) -> bool {
        let mut state = self.lock();
        if state.exhausted {
            return true;
        }
        if Instant::now() >= state.deadline {
            state.exhausted = true;
            state.reason = WALL_REASON;
            return true;
        }
        false
    }

    /// `host.sleep`: sleep for the requested duration but never past the
    /// call's wall-clock deadline. Returns true when the budget was exceeded.
    pub(crate) fn bounded_sleep(&self, requested: Duration) -> bool {
        let mut state = self.lock();
        if state.exhausted {
            return true;
        }
        let now = Instant::now();
        if now >= state.deadline {
            state.exhausted = true;
            state.reason = WALL_REASON;
            return true;
        }
        if requested.is_zero() {
            return false;
        }
        let remaining = state.deadline.saturating_duration_since(now);
        let sleep_for = requested.min(remaining);
        drop(state);
        std::thread::sleep(sleep_for);
        let mut state = self.lock();
        if requested > remaining || Instant::now() >= state.deadline {
            state.exhausted = true;
            state.reason = WALL_REASON;
            return true;
        }
        false
    }
}
