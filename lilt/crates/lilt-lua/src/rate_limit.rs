//! Host-side per-plugin pacing for plugin network entry points.
//!
//! Every plugin manifest id gets one process-wide limiter that combines a
//! concurrency cap with a token bucket (burst + average rate). Requests that
//! exceed either bound wait on a condition variable for at most
//! [`RateLimitConfig::max_wait`] (and never beyond a caller-supplied deadline,
//! such as a plugin call's wall-clock budget). A request that still cannot be
//! admitted is rejected with a `plugin request rate limited` error and counted.
//!
//! The registry stores only counters and limiter state keyed by plugin id; it
//! never stores URLs, headers, paths or credentials. Defaults are conservative
//! and can be overridden with environment variables read when a plugin's
//! limiter is first created:
//!
//! * `LILT_PLUGIN_HTTP_MAX_CONCURRENT` (default 4, clamped to 1..=64)
//! * `LILT_PLUGIN_HTTP_BURST` (default 16, clamped to 1..=1024)
//! * `LILT_PLUGIN_HTTP_REFILL_PER_SECOND` (default 8, clamped to 0.1..=1000)
//! * `LILT_PLUGIN_HTTP_MAX_WAIT_MS` (default 2000, clamped to 0..=60000)

use crate::PluginError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub(crate) const DEFAULT_MAX_CONCURRENT: usize = 4;
pub(crate) const DEFAULT_BURST: f64 = 16.0;
pub(crate) const DEFAULT_REFILL_PER_SECOND: f64 = 8.0;
pub(crate) const DEFAULT_MAX_WAIT: Duration = Duration::from_millis(2000);

const MAX_CONCURRENT_ENV: &str = "LILT_PLUGIN_HTTP_MAX_CONCURRENT";
const BURST_ENV: &str = "LILT_PLUGIN_HTTP_BURST";
const REFILL_ENV: &str = "LILT_PLUGIN_HTTP_REFILL_PER_SECOND";
const MAX_WAIT_ENV: &str = "LILT_PLUGIN_HTTP_MAX_WAIT_MS";

/// The prefix carried by every rate-limit rejection message. Call surfaces that
/// can only report a string (for example a Lua error raised by `host.http`)
/// keep this exact text so callers can recognise the condition.
pub(crate) const RATE_LIMITED_PREFIX: &str = "plugin request rate limited";

/// Counters kept for one plugin id. They contain no request data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRateLimitMetrics {
    /// Every network request that entered the host limiter (admitted, waited,
    /// or rejected), across `host.http`, media downloads and media streams.
    pub total_requests: u64,
    /// Requests that found the limiter saturated and had to block at least
    /// once on the condition variable.
    pub rate_limit_waits: u64,
    /// Requests that were still blocked when the wait limit (or a caller's
    /// wall-clock deadline) expired and were rejected.
    pub rate_limit_rejections: u64,
    /// Upstream responses with HTTP status 429 observed by the host transport.
    pub upstream_429_responses: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RateLimitConfig {
    pub(crate) max_concurrent: usize,
    pub(crate) burst: f64,
    pub(crate) refill_per_second: f64,
    pub(crate) max_wait: Duration,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            max_concurrent: DEFAULT_MAX_CONCURRENT,
            burst: DEFAULT_BURST,
            refill_per_second: DEFAULT_REFILL_PER_SECOND,
            max_wait: DEFAULT_MAX_WAIT,
        }
    }
}

fn env_number(name: &str) -> Option<f64> {
    std::env::var(name)
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

impl RateLimitConfig {
    pub(crate) fn from_env() -> Self {
        let defaults = Self::default();
        Self {
            max_concurrent: env_number(MAX_CONCURRENT_ENV)
                .map_or(defaults.max_concurrent, |value| {
                    value.round().clamp(1.0, 64.0) as usize
                }),
            burst: env_number(BURST_ENV).map_or(defaults.burst, |value| value.clamp(1.0, 1024.0)),
            refill_per_second: env_number(REFILL_ENV)
                .map_or(defaults.refill_per_second, |value| value.clamp(0.1, 1000.0)),
            max_wait: env_number(MAX_WAIT_ENV).map_or(defaults.max_wait, |value| {
                Duration::from_millis(value.clamp(0.0, 60_000.0) as u64)
            }),
        }
    }
}

struct LimiterState {
    tokens: f64,
    last_refill: Instant,
    active: usize,
    metrics: PluginRateLimitMetrics,
}

pub(crate) struct PluginLimiter {
    config: RateLimitConfig,
    state: Mutex<LimiterState>,
    released: Condvar,
}

/// Held for the whole lifetime of one network request; dropping it frees the
/// concurrency slot and wakes waiters. No busy polling is involved.
pub(crate) struct RateLimitPermit {
    limiter: Arc<PluginLimiter>,
}

impl Drop for RateLimitPermit {
    fn drop(&mut self) {
        {
            let mut state = self.limiter.lock_state();
            state.active = state.active.saturating_sub(1);
        }
        self.limiter.released.notify_all();
    }
}

impl PluginLimiter {
    fn new(config: RateLimitConfig) -> Self {
        let now = Instant::now();
        Self {
            config,
            state: Mutex::new(LimiterState {
                tokens: config.burst,
                last_refill: now,
                active: 0,
                metrics: PluginRateLimitMetrics::default(),
            }),
            released: Condvar::new(),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, LimiterState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn metrics(&self) -> PluginRateLimitMetrics {
        self.lock_state().metrics
    }

    fn refill(&self, state: &mut LimiterState, now: Instant) {
        let elapsed = now.saturating_duration_since(state.last_refill);
        if elapsed.is_zero() {
            return;
        }
        let added = elapsed.as_secs_f64() * self.config.refill_per_second;
        state.tokens = (state.tokens + added).min(self.config.burst);
        state.last_refill = now;
    }

    fn rejection_message(&self) -> String {
        format!(
            "{RATE_LIMITED_PREFIX}: wait limit reached (at most {} concurrent, burst {}, {:.1}/s); retry later",
            self.config.max_concurrent, self.config.burst, self.config.refill_per_second
        )
    }

    /// Wait for a concurrency slot and a token, never past `deadline` (when
    /// supplied) and never past `config.max_wait` from now. Waiting uses a
    /// condition variable plus `wait_timeout`; there is no sleep/spin loop.
    pub(crate) fn acquire_until(
        self: &Arc<Self>,
        deadline: Option<Instant>,
    ) -> Result<RateLimitPermit, String> {
        let now = Instant::now();
        let mut wait_deadline = now + self.config.max_wait;
        if let Some(deadline) = deadline {
            wait_deadline = wait_deadline.min(deadline);
        }
        let mut state = self.lock_state();
        state.metrics.total_requests = state.metrics.total_requests.saturating_add(1);
        let mut waited = false;
        loop {
            let now = Instant::now();
            self.refill(&mut state, now);
            if state.active < self.config.max_concurrent && state.tokens >= 1.0 {
                state.active += 1;
                state.tokens -= 1.0;
                return Ok(RateLimitPermit {
                    limiter: Arc::clone(self),
                });
            }
            if now >= wait_deadline {
                state.metrics.rate_limit_rejections =
                    state.metrics.rate_limit_rejections.saturating_add(1);
                return Err(self.rejection_message());
            }
            if !waited {
                waited = true;
                state.metrics.rate_limit_waits = state.metrics.rate_limit_waits.saturating_add(1);
            }
            let remaining = wait_deadline.saturating_duration_since(now);
            let wait_for = if state.active >= self.config.max_concurrent {
                // Only a released permit (or the deadline) can admit us.
                remaining
            } else {
                // A concurrency slot is free; wake when the bucket has one token.
                let missing = (1.0 - state.tokens).max(0.0);
                let refill_wait = Duration::from_secs_f64(missing / self.config.refill_per_second);
                remaining.min(refill_wait.max(Duration::from_millis(1)))
            };
            let (guard, _) = self
                .released
                .wait_timeout(state, wait_for)
                .unwrap_or_else(|error| error.into_inner());
            state = guard;
        }
    }
}

static LIMITERS: OnceLock<Mutex<BTreeMap<String, Arc<PluginLimiter>>>> = OnceLock::new();

fn limiter_registry() -> &'static Mutex<BTreeMap<String, Arc<PluginLimiter>>> {
    LIMITERS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// The process-wide limiter for `plugin_id`, created with environment-adjusted
/// defaults on first use.
pub(crate) fn limiter_for(plugin_id: &str) -> Arc<PluginLimiter> {
    let mut registry = limiter_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(limiter) = registry.get(plugin_id) {
        return Arc::clone(limiter);
    }
    let limiter = Arc::new(PluginLimiter::new(RateLimitConfig::from_env()));
    registry.insert(plugin_id.to_owned(), Arc::clone(&limiter));
    limiter
}

/// Acquire a permit for a host-initiated request with only the limiter's own
/// wait limit. Used by the backend media helpers, which have no Lua wall budget.
pub(crate) fn acquire_bounded(plugin_id: &str) -> Result<RateLimitPermit, PluginError> {
    limiter_for(plugin_id)
        .acquire_until(None)
        .map_err(PluginError::Network)
}

/// Record an upstream HTTP status for the plugin. Only 429 responses change
/// state; other statuses are ignored.
pub(crate) fn record_upstream_status(plugin_id: &str, status: u16) {
    if status != 429 {
        return;
    }
    let limiter = limiter_for(plugin_id);
    let mut state = limiter.lock_state();
    state.metrics.upstream_429_responses = state.metrics.upstream_429_responses.saturating_add(1);
}

/// Counters for one plugin id, or `None` when that plugin has not reached the
/// limiter yet. The returned snapshot contains no request data.
pub fn plugin_rate_limit_metrics(plugin_id: &str) -> Option<PluginRateLimitMetrics> {
    let registry = limiter_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    registry.get(plugin_id).map(|limiter| limiter.metrics())
}

/// Counters for every plugin id that has reached the limiter, ordered by id.
pub fn plugin_rate_limit_snapshot() -> Vec<(String, PluginRateLimitMetrics)> {
    let registry = limiter_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    registry
        .iter()
        .map(|(plugin_id, limiter)| (plugin_id.clone(), limiter.metrics()))
        .collect()
}

#[cfg(test)]
pub(crate) fn install_for_tests(plugin_id: &str, config: RateLimitConfig) -> Arc<PluginLimiter> {
    let limiter = Arc::new(PluginLimiter::new(config));
    let mut registry = limiter_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    registry.insert(plugin_id.to_owned(), Arc::clone(&limiter));
    limiter
}

#[cfg(test)]
pub(crate) fn remove_for_tests(plugin_id: &str) {
    let mut registry = limiter_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    registry.remove(plugin_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    #[test]
    fn default_limits_are_conservative() {
        let config = RateLimitConfig::default();
        assert_eq!(config.max_concurrent, 4);
        assert_eq!(config.burst, 16.0);
        assert_eq!(config.refill_per_second, 8.0);
        assert_eq!(config.max_wait, Duration::from_millis(2000));
    }

    #[test]
    fn permits_never_exceed_the_concurrency_limit_and_waiting_requests_are_counted() {
        let limiter = Arc::new(PluginLimiter::new(RateLimitConfig {
            max_concurrent: 2,
            burst: 100.0,
            refill_per_second: 1000.0,
            max_wait: Duration::from_secs(2),
        }));
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(7));
        let mut workers = Vec::new();
        for _ in 0..6 {
            let limiter = Arc::clone(&limiter);
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            let barrier = Arc::clone(&barrier);
            workers.push(thread::spawn(move || {
                barrier.wait();
                let _permit = limiter.acquire_until(None).expect("permit");
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(40));
                active.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        barrier.wait();
        for worker in workers {
            worker.join().unwrap();
        }
        assert!(
            peak.load(Ordering::SeqCst) <= 2,
            "peak concurrency {} exceeded the limit",
            peak.load(Ordering::SeqCst)
        );
        assert_eq!(active.load(Ordering::SeqCst), 0);
        let metrics = limiter.metrics();
        assert_eq!(metrics.total_requests, 6);
        assert!(
            metrics.rate_limit_waits >= 1,
            "waiting requests were not counted: {metrics:?}"
        );
        assert_eq!(metrics.rate_limit_rejections, 0);
    }

    #[test]
    fn wait_limit_exhaustion_is_rejected_and_counted() {
        let limiter = Arc::new(PluginLimiter::new(RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 0.5,
            max_wait: Duration::from_millis(30),
        }));
        let held = limiter.acquire_until(None).expect("first permit");
        let started = Instant::now();
        let error = match limiter.acquire_until(None) {
            Ok(_) => panic!("second permit must be rejected"),
            Err(error) => error,
        };
        assert!(error.contains(RATE_LIMITED_PREFIX), "{error}");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(20) && elapsed < Duration::from_secs(2),
            "bounded wait took {elapsed:?}"
        );
        let metrics = limiter.metrics();
        assert_eq!(metrics.total_requests, 2);
        assert_eq!(metrics.rate_limit_waits, 1);
        assert_eq!(metrics.rate_limit_rejections, 1);
        drop(held);
        // The concurrency slot is free again, but the slow bucket has not
        // refilled a token within the wait limit, so this request is rejected
        // too instead of proceeding without a token.
        let error = match limiter.acquire_until(None) {
            Ok(_) => panic!("third permit must be rejected while the bucket is empty"),
            Err(error) => error,
        };
        assert!(error.contains(RATE_LIMITED_PREFIX), "{error}");
        let metrics = limiter.metrics();
        assert_eq!(metrics.total_requests, 3);
        assert_eq!(metrics.rate_limit_waits, 2);
        assert_eq!(metrics.rate_limit_rejections, 2);
    }

    #[test]
    fn caller_deadline_caps_the_wait_even_when_the_configured_wait_is_longer() {
        let limiter = Arc::new(PluginLimiter::new(RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 0.1,
            max_wait: Duration::from_secs(10),
        }));
        let _held = limiter.acquire_until(None).expect("first permit");
        let started = Instant::now();
        let error = limiter
            .acquire_until(Some(Instant::now() + Duration::from_millis(40)))
            .err()
            .expect("deadline must end the wait");
        assert!(error.contains(RATE_LIMITED_PREFIX), "{error}");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(20) && elapsed < Duration::from_secs(2),
            "deadline-capped wait took {elapsed:?}"
        );
        let metrics = limiter.metrics();
        assert_eq!(metrics.rate_limit_waits, 1);
        assert_eq!(metrics.rate_limit_rejections, 1);
    }

    #[test]
    fn releasing_a_permit_wakes_a_waiting_request_without_polling() {
        let limiter = Arc::new(PluginLimiter::new(RateLimitConfig {
            max_concurrent: 1,
            burst: 10.0,
            refill_per_second: 100.0,
            max_wait: Duration::from_secs(2),
        }));
        let held = limiter.acquire_until(None).expect("first permit");
        let waiter = {
            let limiter = Arc::clone(&limiter);
            thread::spawn(move || {
                let started = Instant::now();
                let permit = limiter.acquire_until(None).expect("woken permit");
                (started.elapsed(), permit)
            })
        };
        thread::sleep(Duration::from_millis(60));
        let waiting = limiter.metrics();
        assert_eq!(waiting.total_requests, 2);
        assert_eq!(waiting.rate_limit_waits, 1);
        assert_eq!(waiting.rate_limit_rejections, 0);
        drop(held);
        let (elapsed, permit) = waiter.join().unwrap();
        assert!(elapsed < Duration::from_secs(1), "wait took {elapsed:?}");
        drop(permit);
        let metrics = limiter.metrics();
        assert_eq!(metrics.total_requests, 2);
        assert_eq!(metrics.rate_limit_waits, 1);
        assert_eq!(metrics.rate_limit_rejections, 0);
    }

    #[test]
    fn token_bucket_limits_burst_rate_and_refills_over_time() {
        let limiter = Arc::new(PluginLimiter::new(RateLimitConfig {
            max_concurrent: 8,
            burst: 2.0,
            refill_per_second: 20.0,
            max_wait: Duration::from_millis(10),
        }));
        let first = limiter.acquire_until(None).expect("first token");
        let second = limiter.acquire_until(None).expect("second token");
        let error = limiter
            .acquire_until(None)
            .err()
            .expect("burst must be bounded");
        assert!(error.contains(RATE_LIMITED_PREFIX), "{error}");
        // 20 tokens/s means one token every 50 ms; wait for a refill.
        thread::sleep(Duration::from_millis(120));
        let third = limiter.acquire_until(None).expect("refilled token");
        let metrics = limiter.metrics();
        assert_eq!(metrics.total_requests, 4);
        assert_eq!(metrics.rate_limit_waits, 1);
        assert_eq!(metrics.rate_limit_rejections, 1);
        drop((first, second, third));
    }

    #[test]
    fn registry_counts_upstream_429_responses_and_exposes_a_snapshot() {
        let plugin_id = "org.example.rate-limit.unit.429";
        install_for_tests(plugin_id, RateLimitConfig::default());
        record_upstream_status(plugin_id, 429);
        record_upstream_status(plugin_id, 429);
        record_upstream_status(plugin_id, 200);
        record_upstream_status(plugin_id, 500);
        let metrics = plugin_rate_limit_metrics(plugin_id).expect("metrics");
        assert_eq!(metrics.total_requests, 0);
        assert_eq!(metrics.rate_limit_waits, 0);
        assert_eq!(metrics.rate_limit_rejections, 0);
        assert_eq!(metrics.upstream_429_responses, 2);
        let snapshot = plugin_rate_limit_snapshot();
        let entry = snapshot
            .iter()
            .find(|(id, _)| id == plugin_id)
            .expect("snapshot entry");
        assert_eq!(entry.1, metrics);
        remove_for_tests(plugin_id);
        assert!(plugin_rate_limit_metrics(plugin_id).is_none());
    }
}
