//! Errors that tell the caller when to try again.
//!
//! A rate-limited or locked-out operation returns an error that implements [`RetryAfter`], so
//! the HTTP layer (or a queued job) can wait the right amount of time.

use std::time::Duration;

/// An error, or a result, that knows how long to wait before trying again.
pub trait RetryAfter {
    /// How long to wait, or `None` when retrying won't help.
    fn retry_after(&self) -> Option<Duration>;

    /// [`retry_after`](RetryAfter::retry_after) in whole seconds, rounded up, for a
    /// `Retry-After` header. A wait too long for `u64` seconds saturates at `u64::MAX`, so a
    /// permanent lock-out never reads as "retry now".
    fn retry_after_seconds(&self) -> Option<u64> {
        self.retry_after()
            .map(|wait| wait.as_secs().saturating_add(u64::from(wait.subsec_nanos() > 0)))
    }
}
