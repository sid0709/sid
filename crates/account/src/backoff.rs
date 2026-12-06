//! Retry delays: exponential with jitter, so a fleet of clients does not come back all at once.

use std::time::Duration;

/// 1 s, 2 s, 4 s ... up to 5 minutes, each stretched by up to 25 % at random.
#[derive(Clone, Debug, Default)]
pub struct Backoff {
    failures: u32,
}

const BASE_SECONDS: f64 = 1.0;
const CAP_SECONDS: f64 = 300.0;

impl Backoff {
    pub fn new() -> Self {
        Self::default()
    }

    /// Another failure happened: how long to wait before trying again.
    pub fn failed(&mut self) -> Duration {
        let delay = Self::delay(self.failures, crate::crypto::random_bytes::<1>()[0]);
        self.failures = self.failures.saturating_add(1);
        delay
    }

    /// Something worked: start again from the shortest delay.
    pub fn succeeded(&mut self) {
        self.failures = 0;
    }

    /// Failures in a row.
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// The delay after `failures` earlier failures with `jitter` (0..=255) of the 25 % stretch.
    pub fn delay(failures: u32, jitter: u8) -> Duration {
        let base = (BASE_SECONDS * 2f64.powi(failures.min(16) as i32)).min(CAP_SECONDS);
        let stretched = base * (1.0 + 0.25 * f64::from(jitter) / 255.0);
        Duration::from_secs_f64(stretched.min(CAP_SECONDS * 1.25))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_double_up_to_the_cap_and_jitter_only_adds() {
        assert_eq!(Backoff::delay(0, 0), Duration::from_secs(1));
        assert_eq!(Backoff::delay(1, 0), Duration::from_secs(2));
        assert_eq!(Backoff::delay(3, 0), Duration::from_secs(8));
        assert_eq!(Backoff::delay(20, 0), Duration::from_secs(300));
        assert!(Backoff::delay(2, 255) > Backoff::delay(2, 0));
        assert!(Backoff::delay(2, 255) <= Duration::from_secs_f64(5.0));
        assert!(Backoff::delay(30, 255) <= Duration::from_secs(375));
    }

    #[test]
    fn success_starts_over() {
        let mut backoff = Backoff::new();
        for _ in 0..4 {
            backoff.failed();
        }
        assert_eq!(backoff.failures(), 4);
        backoff.succeeded();
        let first = backoff.failed();
        assert!(first < Duration::from_secs_f64(1.3));
    }
}
