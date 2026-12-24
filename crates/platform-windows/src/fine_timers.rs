//! How exactly Windows ends a wait. A program's waits end with the system's clock, which ticks every
//! 15.6 ms: one of 10 ms took 17, and one of 2 ms took 8 (measured 2026-12-24). A program that asks
//! for it has them end to the millisecond, which costs power: Sid asks only while something happens.

/// This process's waits end on time for as long as one of these lives.
pub struct FineTimers(());

impl FineTimers {
    pub fn hold() -> Self {
        // SAFETY: the call takes a number, and is undone once, when this goes.
        #[cfg(windows)]
        unsafe {
            windows::Win32::Media::timeBeginPeriod(1);
        }
        Self(())
    }
}

impl Drop for FineTimers {
    fn drop(&mut self) {
        // SAFETY: it undoes the call of `hold`.
        #[cfg(windows)]
        unsafe {
            windows::Win32::Media::timeEndPeriod(1);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn a_short_wait_ends_on_time_while_it_is_held() {
        let _fine = FineTimers::hold();
        // The median, as this machine may be busy with other tests.
        let mut waits: Vec<Duration> = (0..21)
            .map(|_| {
                let began = Instant::now();
                std::thread::sleep(Duration::from_millis(2));
                began.elapsed()
            })
            .collect();
        waits.sort();
        assert!(waits[10] < Duration::from_millis(8), "{waits:?}");
    }
}
