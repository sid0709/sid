//! A background thread that keeps a [`SyncEngine`] current: it syncs when the server nudges, when the host says a
//! local change was made, and now and then regardless; it backs off when the network fails.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use super::{SyncEngine, SyncReport, SyncStore};
use crate::{backoff::Backoff, events::ServerEvent, protocol::Collection};

#[derive(Clone, Debug)]
pub struct RunnerOptions {
    /// How long to wait for a nudge before syncing anyway.
    pub interval: Duration,
    /// How long a burst of nudges is collected into one pass.
    pub settle: Duration,
}

impl Default for RunnerOptions {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(300),
            settle: Duration::from_millis(500),
        }
    }
}

enum Message {
    All,
    One(Collection),
    Stop,
}

/// The runner's remote control. Dropping it stops the threads.
pub struct RunnerHandle {
    sender: Sender<Message>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl RunnerHandle {
    /// A local change was made: sync that collection soon.
    pub fn poke(&self, collection: Collection) {
        let _ = self.sender.send(Message::One(collection));
    }

    /// Sync everything soon.
    pub fn poke_all(&self) {
        let _ = self.sender.send(Message::All);
    }

    /// Stops the threads and waits for them (the event thread notices within about twenty seconds).
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.sender.send(Message::Stop);
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for RunnerHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.sender.send(Message::Stop);
    }
}

pub struct SyncRunner;

impl SyncRunner {
    /// Starts the threads. `on_report` hears about every pass; `on_event` about every server event (an `Inbox`
    /// event is the cue to call `Account::poll_inbox`).
    pub fn spawn<S>(
        mut engine: SyncEngine<S>,
        options: RunnerOptions,
        on_report: impl Fn(&SyncReport) + Send + 'static,
        on_event: impl Fn(&ServerEvent) + Send + 'static,
    ) -> RunnerHandle
    where
        S: SyncStore + 'static,
    {
        let (sender, receiver) = mpsc::channel::<Message>();
        let stop = Arc::new(AtomicBool::new(false));

        let watcher = {
            let account = engine.account().clone();
            let sender = sender.clone();
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("sid-sync-events".into())
                .spawn(move || {
                    let _ = account.watch(&stop, |event| {
                        match &event {
                            ServerEvent::Sync { collection, .. } => {
                                let _ = sender.send(Message::One(*collection));
                            }
                            ServerEvent::Resync | ServerEvent::Ready { .. } => {
                                let _ = sender.send(Message::All);
                            }
                            // Not the sync's: the host's `on_event` sees them.
                            ServerEvent::Inbox { .. }
                            | ServerEvent::Ping
                            | ServerEvent::Join { .. }
                            | ServerEvent::JoinUpdate { .. }
                            | ServerEvent::Deletion => {}
                        }
                        on_event(&event);
                    });
                })
                .expect("a thread can be spawned")
        };

        let worker = {
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("sid-sync".into())
                .spawn(move || {
                    let mut backoff = Backoff::new();
                    let mut next = Some(Message::All);
                    while !stop.load(Ordering::Relaxed) {
                        let message = match next.take() {
                            Some(message) => message,
                            None => match receiver.recv_timeout(options.interval) {
                                Ok(message) => message,
                                Err(RecvTimeoutError::Timeout) => Message::All,
                                Err(RecvTimeoutError::Disconnected) => return,
                            },
                        };
                        // Let a burst of nudges settle and merge into one pass.
                        let mut everything = matches!(message, Message::All);
                        let mut only = match message {
                            Message::One(collection) => vec![collection],
                            Message::Stop => return,
                            Message::All => Vec::new(),
                        };
                        thread::sleep(options.settle);
                        while let Ok(more) = receiver.try_recv() {
                            match more {
                                Message::All => everything = true,
                                Message::One(collection) if !only.contains(&collection) => {
                                    only.push(collection)
                                }
                                Message::One(_) => {}
                                Message::Stop => return,
                            }
                        }
                        let report = if everything {
                            engine.sync_all()
                        } else {
                            let mut report = SyncReport::default();
                            for collection in only {
                                match engine.sync_collection(collection) {
                                    Ok(done) => report.collections.push((collection, done)),
                                    Err(error) => report.errors.push((collection, error)),
                                }
                            }
                            report
                        };
                        on_report(&report);
                        match report.first_error() {
                            None => backoff.succeeded(),
                            Some(error) if error.is_transient() => {
                                let wait = error
                                    .retry_after()
                                    .map_or_else(|| backoff.failed(), Duration::from_secs);
                                if stop.load(Ordering::Relaxed) {
                                    return;
                                }
                                match receiver.recv_timeout(wait) {
                                    Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                                        return;
                                    }
                                    Ok(message) => next = Some(message),
                                    Err(RecvTimeoutError::Timeout) => next = Some(Message::All),
                                }
                            }
                            Some(crate::Error::SignedOut) => return,
                            Some(_) => {}
                        }
                    }
                })
                .expect("a thread can be spawned")
        };

        RunnerHandle {
            sender,
            stop,
            threads: vec![watcher, worker],
        }
    }
}
