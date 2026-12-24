//! The collections of one sync, side by side. What a person waits for (bookmarks and their
//! icons, extensions) has a thread of its own, and the history, by far the largest, holds back
//! nothing. Every thread syncs a copy of its rows; what they bring is put back into the one state,
//! saved and handed on here, in the order it lands.

use std::{collections::BTreeMap, path::Path, sync::mpsc, thread};

use account::{Account, Collection, Error, PlainRecord, SyncEngine, schema::RecordIds};

use super::{
    Input, Output, bookmarks, icons,
    store::{File, Store},
    vault,
};

/// The collections each thread syncs, one after another.
fn lanes(enabled: &[Collection]) -> Vec<Vec<Collection>> {
    const ALONE: [Collection; 3] = [
        Collection::Bookmarks,
        Collection::Extensions,
        Collection::History,
    ];
    let together = enabled
        .iter()
        .copied()
        .filter(|collection| !ALONE.contains(collection))
        .collect();
    ALONE
        .into_iter()
        .filter(|collection| enabled.contains(collection))
        .map(|collection| vec![collection])
        .chain([together])
        .filter(|lane: &Vec<Collection>| !lane.is_empty())
        .collect()
}

/// What a thread hands back.
enum Landed {
    Collection {
        collection: Collection,
        /// Whether it brought something new, or what stopped it.
        brought: account::Result<bool>,
        /// Every record of the account's there is now.
        records: Vec<PlainRecord>,
        rows: Store,
    },
    /// The bookmarks have new icons.
    Icons,
}

pub(super) struct Job<'a> {
    pub(super) account: &'a Account,
    pub(super) folder: &'a Path,
    pub(super) file: &'a File,
    pub(super) input: &'a Input,
    pub(super) ids: &'a RecordIds,
    pub(super) device: &'a str,
    pub(super) vault: &'a crate::private_data::Store,
    pub(super) now: u64,
    pub(super) has_consent: &'a (dyn Fn() -> bool + Sync),
}

pub(super) struct Synced {
    pub(super) store: Store,
    pub(super) incoming: BTreeMap<Collection, Vec<PlainRecord>>,
    pub(super) error: Option<Error>,
}

/// Syncs the `enabled` collections of `store`, handing each that brought something to `progress`.
pub(super) fn sync(
    job: &Job<'_>,
    mut store: Store,
    enabled: &[Collection],
    mut vaults: BTreeMap<Collection, vault::Observed>,
    progress: &mut dyn FnMut(Output),
) -> account::Result<Synced> {
    let mut incoming = BTreeMap::new();
    let mut error = None;
    thread::scope(|scope| -> account::Result<()> {
        let (hand_back, landed) = mpsc::channel();
        for lane in lanes(enabled) {
            let rows = store.part(&lane);
            let (account, hand_back) = (job.account.clone(), hand_back.clone());
            let (folder, input, now, has_consent) =
                (job.folder, job.input, job.now, job.has_consent);
            scope.spawn(move || {
                let mut engine = SyncEngine::new(account.clone(), rows);
                for collection in lane {
                    if !has_consent() {
                        return;
                    }
                    let brought = engine.sync_collection(collection).and_then(|report| {
                        if !report.rejected.is_empty()
                            || report.undecryptable > 0
                            || report.unsupported > 0
                        {
                            return Err(Error::Protocol("some records could not be synced".into()));
                        }
                        Ok(report.applied > 0)
                    });
                    let stop = brought.as_ref().is_err_and(|reason| {
                        reason.is_transient() || matches!(reason, Error::SignedOut)
                    });
                    let records: Vec<_> = engine.store().live(collection).cloned().collect();
                    let icons_of = (collection == Collection::Bookmarks && brought.is_ok())
                        .then(|| records.clone());
                    let message = Landed::Collection {
                        collection,
                        brought,
                        records,
                        rows: engine.store().part(&[collection]),
                    };
                    if hand_back.send(message).is_err() {
                        return;
                    }
                    // The bookmarks' icons follow them, beside everything else.
                    if let Some(records) = icons_of
                        && has_consent()
                        && bring_icons(&account, folder, &records, input, now)
                    {
                        let _ = hand_back.send(Landed::Icons);
                    }
                    if stop {
                        return;
                    }
                }
            });
        }
        drop(hand_back);
        for message in landed {
            let (collection, brought, records, rows) = match message {
                Landed::Collection {
                    collection,
                    brought,
                    records,
                    rows,
                } => (collection, brought, records, rows),
                Landed::Icons => {
                    progress(Output::part(job.device, job.input, BTreeMap::new(), true));
                    continue;
                }
            };
            // The pull may have applied records before a push failed. Preserve them and the
            // acknowledged changes without forcing the same edit to be uploaded again.
            store.merge(rows);
            if !(job.has_consent)() {
                job.file.save(&store)?;
                continue;
            }
            if let Some(observed) = vaults.remove(&collection) {
                observed.apply(job.vault, collection, &records, job.ids)?;
                store.remember_applied(collection, &records);
            } else {
                incoming.insert(collection, records);
            }
            job.file.save(&store)?;
            match brought {
                // The history lands last as a rule, and the end of the sync carries it.
                Ok(true) if collection != Collection::History => {
                    if let Some(records) = incoming.get(&collection) {
                        let part = BTreeMap::from([(collection, records.clone())]);
                        progress(Output::part(job.device, job.input, part, false));
                    }
                }
                Ok(_) => {}
                // A sign-out is what to say, whichever thread found it.
                Err(reason) => {
                    if error.is_none() || matches!(reason, Error::SignedOut) {
                        error = Some(reason);
                    }
                }
            }
        }
        Ok(())
    })?;
    Ok(Synced {
        store,
        incoming,
        error,
    })
}

/// The icons of the account's bookmarks, from and into the profile in `folder`. They are an extra:
/// a server from before them refuses them, and that is no failed sync. Whether any came.
fn bring_icons(
    account: &Account,
    folder: &Path,
    records: &[PlainRecord],
    input: &Input,
    now: u64,
) -> bool {
    let bookmarks = bookmarks::materialize(records, &input.profile.bookmarks);
    icons::sync(account, folder, &bookmarks, now).unwrap_or_else(|reason| {
        eprintln!("Sid: the bookmarks' icons did not sync: {reason}");
        false
    })
}

#[cfg(test)]
mod tests {
    use account::Collection::{Bookmarks, Extensions, History, Passwords, Settings};

    use super::lanes;

    #[test]
    fn what_a_person_waits_for_has_a_thread_of_its_own() {
        assert_eq!(
            lanes(&[Bookmarks, Extensions, History, Settings, Passwords]),
            [
                vec![Bookmarks],
                vec![Extensions],
                vec![History],
                vec![Settings, Passwords],
            ]
        );
        assert_eq!(lanes(&[Settings]), [vec![Settings]]);
        assert!(lanes(&[]).is_empty());
    }
}
