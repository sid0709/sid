//! Ends a window's wait for its next tick (`BrowserWindow::poll`) before its time. A tick places the
//! pages and hears the agents, so what waits for one rings: a tab that was picked, whose page is not
//! on show yet, and an agent that asked its page something and goes on once it is answered. Rung for
//! every window: each looks for what is its own.

use std::{
    future::Future,
    sync::{Mutex, PoisonError},
};

use futures::{StreamExt as _, channel::mpsc, future};

/// The windows that wait, each with room for one ring: more of them before its tick say no more.
static WINDOWS: Mutex<Vec<mpsc::Sender<()>>> = Mutex::new(Vec::new());

/// What one window hears.
pub(super) struct Bell(mpsc::Receiver<()>);

impl Bell {
    pub(super) fn new() -> Self {
        let (ring, heard) = mpsc::channel(0);
        WINDOWS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ring);
        Self(heard)
    }

    /// Waits for `timer`, or until someone rings. A ring since the last wait ends this one at once.
    pub(super) async fn wait(&mut self, timer: impl Future + Unpin) {
        future::select(self.0.next(), timer).await;
    }
}

/// Has every window tick now. From any thread.
pub(crate) fn ring() {
    WINDOWS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        // One that has a ring already is full; one whose window is gone goes.
        .retain_mut(|window| match window.try_send(()) {
            Ok(()) => true,
            Err(error) => !error.is_disconnected(),
        });
}

#[cfg(test)]
mod tests {
    use std::{
        future::{pending, ready},
        time::Duration,
    };

    use futures::FutureExt as _;

    use super::*;

    #[test]
    fn a_ring_ends_the_wait_and_one_before_it_is_not_lost() {
        let mut bell = Bell::new();
        // Other tests may ring too: this one only needs that its own is heard.
        while bell.wait(pending::<()>().boxed()).now_or_never().is_some() {}
        ring();
        ring();
        futures::executor::block_on(bell.wait(pending::<()>().boxed()));
        let from = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            ring();
        });
        futures::executor::block_on(bell.wait(pending::<()>().boxed()));
        from.join().unwrap();
        // Without a ring the timer ends it.
        futures::executor::block_on(bell.wait(ready(())));
    }

    #[test]
    fn a_window_that_is_gone_is_rung_no_more() {
        let gone = Bell::new();
        let windows = || WINDOWS.lock().unwrap_or_else(PoisonError::into_inner);
        let its = windows()
            .iter()
            .find(|window| window.is_connected_to(&gone.0))
            .cloned()
            .unwrap();
        ring();
        assert!(windows().iter().any(|window| window.same_receiver(&its)));
        drop(gone);
        ring();
        assert!(!windows().iter().any(|window| window.same_receiver(&its)));
    }
}
