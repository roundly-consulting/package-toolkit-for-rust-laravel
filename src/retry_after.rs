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
    /// `Retry-After` header.
    fn retry_after_seconds(&self) -> Option<u64> {
        self.retry_after().map(|wait| {
            let seconds = wait.as_secs();
            if wait.subsec_nanos() > 0 { seconds + 1 } else { seconds }
        })
    }
}
