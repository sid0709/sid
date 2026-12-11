use super::*;

/// Waits until the tab has stopped loading.
pub(super) async fn wait_for_load(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let started = Instant::now();
    pause_ms(350).await;
    loop {
        let loading = view
            .update_in(cx, |browser, _, _| {
                browser
                    .tabs
                    .iter()
                    .find(|item| item.id == tab)
                    .map(|item| item.navigation.loading)
            })
            .map_err(|error| error.to_string())?
            .ok_or("The tab is closed.")?;
        if !loading {
            pause_ms(250).await;
            return Ok(());
        }
        if started.elapsed() > LOAD_FOR {
            return Err(t("The page did not load.").into());
        }
        pause_ms(200).await;
    }
}

/// Finds the control a step is about, waiting for the page to show it. The answer is where it is.
pub(super) async fn find(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    target: &browser_core::RoutineTarget,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let started = Instant::now();
    loop {
        let found = script(
            view,
            tab,
            Request::REPLAY,
            json!(["find", { "target": target }]),
            cx,
        )
        .await;
        if let Ok(found) = &found
            && found["found"].as_bool() == Some(true)
        {
            return Ok(found.clone());
        }
        if started.elapsed() > FIND_FOR {
            return Err(phrase(
                "“{}” was not found on the page.",
                &[&target.label()],
            ));
        }
        pause_ms(300).await;
    }
}

pub(super) async fn do_step(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    step: &RoutineStep,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    match &step.action {
        RoutineAction::Navigate { url } => {
            let same = view
                .update_in(cx, |browser, _, _| {
                    browser
                        .tabs
                        .iter()
                        .find(|item| item.id == tab)
                        .is_some_and(|item| item.address == *url)
                })
                .unwrap_or(false);
            if !same {
                let url = url.clone();
                let sent = view
                    .update_in(cx, |browser, _, _| {
                        browser.engine.command(tab, NavigationCommand::Load(url))
                    })
                    .map_err(|error| error.to_string())?;
                if !sent {
                    return Err(t("The page could not be opened.").into());
                }
                wait_for_load(view, tab, cx).await?;
            }
            Ok(Flow::Next)
        }
        RoutineAction::Click { target } => {
            let spot = find(view, tab, target, cx).await?;
            let (x, y) = (
                spot["x"].as_f64().unwrap_or(0.),
                spot["y"].as_f64().unwrap_or(0.),
            );
            if let Some(pause) = step.pause() {
                let note = match pause {
                    Pause::Serious(kind) => {
                        phrase("{}: press it yourself to go on", &[&t(kind.words())])
                    }
                    Pause::Secret => t("Type it yourself to go on").to_owned(),
                };
                return wait_for_the_person(view, tab, "wait_click", &note, cx).await;
            }
            mark(view, tab, "", cx).await;
            pause_ms(450).await;
            pointer(view, tab, x, y, cx).await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            pause_ms(450).await;
            Ok(Flow::Next)
        }
        RoutineAction::Type { target, text, .. } => {
            find(view, tab, target, cx).await?;
            if step.pause().is_some() {
                let note = t("Type it yourself, then press Enter or Tab").to_owned();
                return wait_for_the_person(view, tab, "wait_value", &note, cx).await;
            }
            mark(view, tab, "", cx).await;
            pause_ms(350).await;
            let prepared = script(
                view,
                tab,
                Request::REPLAY,
                json!(["prepare_type", null]),
                cx,
            )
            .await?;
            if prepared.as_bool() != Some(true) {
                return Err(phrase("“{}” could not be typed into.", &[&target.label()]));
            }
            input_request(view, tab, PageRequest::Type(text.clone()), cx).await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            pause_ms(250).await;
            Ok(Flow::Next)
        }
        RoutineAction::Select { target, value } => {
            find(view, tab, target, cx).await?;
            mark(view, tab, "", cx).await;
            pause_ms(350).await;
            let chosen = script(
                view,
                tab,
                Request::REPLAY,
                json!(["select", { "value": value }]),
                cx,
            )
            .await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            if chosen.as_bool() != Some(true) {
                return Err(phrase(
                    "“{}” is not one of the choices of “{}”.",
                    &[&value, &target.label()],
                ));
            }
            pause_ms(250).await;
            Ok(Flow::Next)
        }
        RoutineAction::Scroll { y } => {
            script(
                view,
                tab,
                Request::REPLAY,
                json!(["scroll", { "y": y }]),
                cx,
            )
            .await?;
            pause_ms(300).await;
            Ok(Flow::Next)
        }
        RoutineAction::Wait { ms } => {
            pause_ms((*ms).min(10_000)).await;
            Ok(Flow::Next)
        }
        RoutineAction::Key { keys } => {
            if step.pause().is_some() {
                let note = t("Press Enter yourself to go on").to_owned();
                // The field has the keyboard: the person presses the key.
                return wait_for_key(view, tab, &note, cx).await;
            }
            for chord in keys.split_whitespace() {
                let mut params = input::key(chord)?;
                input_request(view, tab, PageRequest::Key(params.clone()), cx).await?;
                params["type"] = json!("keyUp");
                params["text"] = json!("");
                if let Some(map) = params.as_object_mut() {
                    map.remove("commands");
                }
                input_request(view, tab, PageRequest::Key(params), cx).await?;
            }
            pause_ms(400).await;
            Ok(Flow::Next)
        }
    }
}

/// Outlines the control the step is about, with a note when there is one.
pub(super) async fn mark(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    note: &str,
    cx: &mut AsyncWindowContext,
) {
    let _ = script(
        view,
        tab,
        Request::REPLAY,
        json!(["mark", { "text": note }]),
        cx,
    )
    .await;
}

/// The mouse goes to the point, presses and lets go, as a person's does.
pub(super) async fn pointer(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    x: f64,
    y: f64,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    for (kind, button, held, count) in [
        ("mouseMoved", "none", 0, 0),
        ("mousePressed", "left", 1, 1),
        ("mouseReleased", "left", 0, 1),
    ] {
        input_request(
            view,
            tab,
            PageRequest::Mouse(json!({
                "type": kind, "x": x, "y": y, "button": button,
                "buttons": held, "clickCount": count, "modifiers": 0
            })),
            cx,
        )
        .await?;
    }
    Ok(())
}
