use super::*;

/// The step is the person's: the control is outlined with a note, and the replay waits until they
/// press it (`wait_click`) or type in it (`wait_value`).
pub(super) async fn wait_for_the_person(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    command: &'static str,
    note: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    mark(view, tab, note, cx).await;
    loop {
        let stopping = view
            .update_in(cx, |browser, _, _| browser.replay_stopping(tab))
            .unwrap_or(true);
        if stopping || badge_stopped(view, tab, cx).await {
            return Ok(Flow::Stop);
        }
        // A slice of the wait at a time: a request that lasts is dropped by the page connection.
        match script(
            view,
            tab,
            Request::REPLAY,
            json!([command, { "ms": 3_000 }]),
            cx,
        )
        .await
        {
            Ok(Value::Bool(true)) => {
                let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
                pause_ms(500).await;
                return Ok(Flow::Next);
            }
            Ok(_) => {}
            // The page moved on while the person was acting: that is the step done.
            Err(_) => {
                pause_ms(500).await;
                return Ok(Flow::Next);
            }
        }
    }
}

/// A step of keys at a serious place: waits for the person to press them, which the page shows as
/// moving on (its address or its controls change). The note stays on the control that has focus.
pub(super) async fn wait_for_key(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    note: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    mark(view, tab, note, cx).await;
    let started = Instant::now();
    let before = view
        .update_in(cx, |browser, _, _| {
            browser
                .tabs
                .iter()
                .find(|item| item.id == tab)
                .map(|item| item.address.clone())
        })
        .ok()
        .flatten();
    loop {
        let stopping = view
            .update_in(cx, |browser, _, _| browser.replay_stopping(tab))
            .unwrap_or(true);
        if stopping || badge_stopped(view, tab, cx).await {
            return Ok(Flow::Stop);
        }
        let now = view
            .update_in(cx, |browser, _, _| {
                browser
                    .tabs
                    .iter()
                    .find(|item| item.id == tab)
                    .map(|item| item.address.clone())
            })
            .ok()
            .flatten();
        if now != before {
            pause_ms(500).await;
            return Ok(Flow::Next);
        }
        if started.elapsed() > Duration::from_secs(600) {
            return Err(t("Nobody pressed it in time.").into());
        }
        pause_ms(400).await;
    }
}
