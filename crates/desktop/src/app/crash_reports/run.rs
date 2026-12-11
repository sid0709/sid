//! Sends the approved reports one at a time and records how each attempt ended.

use super::*;

pub(super) fn tick(cx: &mut App) {
    let front = cx.active_window();
    let Some(window) = cx.windows().into_iter().find_map(|window| {
        (Some(window) == front)
            .then(|| window.downcast::<BrowserWindow>())
            .flatten()
            .filter(|window| {
                window
                    .read(cx)
                    .is_ok_and(|browser| !browser.kind.is_private())
            })
    }) else {
        return;
    };
    let store = cx.global_mut::<CrashStore>();
    let Some(url) = store.settings.endpoint() else {
        return;
    };
    if store.prompting || store.active.is_some() {
        return;
    }
    if store.settings.consent == Consent::Ask
        && !store.asked
        && store.settings.queue.iter().any(|entry| !entry.approved)
    {
        store.prompting = true;
        store.asked = true;
        let opened = window.update(cx, |browser, window, cx| {
            browser.offer_crash_report(window, cx)
        });
        if opened.is_err() {
            cx.global_mut::<CrashStore>().prompting = false;
        }
        return;
    }
    if store.settings.consent == Consent::Never || Instant::now() < store.retry_at {
        return;
    }
    let Some(report) = store.settings.queue.iter().find(|entry| entry.approved) else {
        return;
    };
    let dump = report.dump.clone();
    store.active = Some(dump.clone());
    let (root, buckets) = (store.root.clone(), store.buckets.clone());
    let sent = cx.background_spawn(async move {
        let key = crate::private_data::crash_key(&root)
            .ok()
            .flatten()
            .or_else(|| option_env!("SID_CRASH_KEY").map(|key| Zeroizing::new(key.to_owned())))
            .filter(|key| upload::valid_key(key))
            .ok_or(Failure::Key)?;
        let bytes = Zeroizing::new(dump.read(&buckets).map_err(|_| Failure::Read)?);
        upload::send(&url, &key, &bytes).map_err(Failure::Upload)
    });
    publish(cx);
    cx.spawn(async move |cx| {
        let result = sent.await;
        let _ = cx.update(|cx| finish(result, cx));
    })
    .detach();
}

enum Failure {
    Key,
    Read,
    Upload(upload::Error),
}

fn finish(result: Result<(), Failure>, cx: &mut App) {
    let store = cx.global_mut::<CrashStore>();
    let Some(dump) = store.active.take() else {
        return;
    };
    if store.settings.consent == Consent::Never {
        if dump.delete(&store.buckets).is_err() {
            store.problem = Some("Could not delete the local crash report.");
        }
        publish(cx);
        return;
    }
    store.problem = match result {
        Ok(()) => {
            let mut next = store.settings.clone();
            next.queue.retain(|entry| entry.dump != dump);
            let removed = dump.delete(&store.buckets);
            if store.replace(next).is_err() || removed.is_err() {
                // Avoid submitting this copy again in this process if the disk is unwritable.
                store.settings.queue.retain(|entry| entry.dump != dump);
                Some("The crash report was sent, but Sid could not remove the local copy.")
            } else {
                store.failures = 0;
                store.retry_at = Instant::now();
                None
            }
        }
        Err(Failure::Upload(upload::Error::Retry(delay))) => {
            store.failures = store.failures.saturating_add(1);
            store.retry_at = Instant::now() + delay.max(retry_delay(store.failures));
            Some("Could not send the crash report. Sid will try again later.")
        }
        Err(error) => {
            let mut next = store.settings.clone();
            if let Some(pending) = next.queue.iter_mut().find(|entry| entry.dump == dump) {
                pending.approved = false;
            }
            if store.replace(next).is_err() {
                store.retry_at = Instant::now() + Duration::from_secs(3600);
            }
            Some(match error {
                Failure::Key => "Set a crash report ingest key in Settings.",
                Failure::Read => "Sid could not read the local crash report.",
                Failure::Upload(_) => "The crash report server did not accept the report.",
            })
        }
    };
    publish(cx);
}

pub(super) fn publish(cx: &mut App) {
    for window in cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
    {
        let _ = window.update(cx, |browser, _, cx| browser.publish_crash_reports(cx));
    }
}
