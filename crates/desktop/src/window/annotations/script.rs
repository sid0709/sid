use super::*;

pub(super) async fn command(
    page: &PageInteraction,
    world: i64,
    name: &'static str,
    arg: Value,
    timeout: Duration,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    page.request(
        PageRequest::Annotate(AnnotateRequest::new(world, name, arg)),
        timeout,
        cx,
    )
    .await
}

/// What the script said the page's text was, and what it was at the time.
pub(super) struct Read {
    pub(super) text: String,
    pub(super) version: u64,
}

pub(super) fn read(reply: &Value) -> Option<Read> {
    let value = data(reply)?;
    Some(Read {
        text: value.get("text")?.as_str()?.to_owned(),
        version: value.get("version")?.as_u64()?,
    })
}

/// The payload that paints the annotations found in the text.
pub(super) fn painting(
    version: u64,
    annotations: &[Annotation],
    found: &[(u64, AnnotationFound)],
) -> Value {
    let items: Vec<Value> = found
        .iter()
        .filter_map(|(id, place)| {
            let annotation = annotations.iter().find(|annotation| annotation.id == *id)?;
            Some(json!({
                "id": id,
                "start": place.start,
                "end": place.end,
                "color": annotation.color.key(),
                "note": annotation.note,
            }))
        })
        .collect();
    json!({ "version": version, "items": items })
}

/// Reads the page, finds the highlights in its text and paints them, until the page holds still.
pub(super) async fn paint(
    page: &PageInteraction,
    view: &WeakEntity<BrowserWindow>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let world = page.world(cx).await?;
    let mut painted_version = None;
    // The first painting, then a look again after each pause: the page may have changed.
    for pause in std::iter::once(Duration::ZERO).chain(LOOK_AGAIN) {
        if !pause.is_zero() {
            Timer::after(pause).await;
            let now = command(page, world, "version", Value::Null, ANSWER, cx).await?;
            let current = data(&now)
                .and_then(|value| value.get("version"))
                .and_then(Value::as_u64);
            if current.is_none() || current == painted_version {
                continue;
            }
        }
        for _ in 0..3 {
            let reply = command(page, world, "text", Value::Null, ANSWER, cx).await?;
            let Some(page_text) = read(&reply) else {
                return Ok(());
            };
            let address = page.address.clone();
            let annotations: Vec<Annotation> = view
                .update_in(cx, |browser, _, _| {
                    browser.profile.annotations.for_page(&address).to_vec()
                })
                .map_err(|error| error.to_string())?;
            if annotations.is_empty() {
                command(page, world, "clear", Value::Null, ANSWER, cx).await?;
                return Ok(());
            }
            let version = page_text.version;
            let found = {
                let annotations = annotations.clone();
                cx.background_executor()
                    .spawn(async move { locate_annotations(&page_text.text, &annotations) })
                    .await
            };
            let reply = command(
                page,
                world,
                "paint",
                painting(version, &annotations, &found),
                ANSWER,
                cx,
            )
            .await?;
            match data(&reply) {
                Some(answer) if answer["ok"] == json!(true) => {
                    painted_version = Some(version);
                    break;
                }
                // The page changed while the text was being matched: read it again.
                Some(answer) if answer["stale"] == json!(true) => {
                    Timer::after(Duration::from_millis(400)).await;
                }
                // A page that cannot paint highlights has nothing more to try.
                _ => return Ok(()),
            }
        }
        // A highlight asked for from the list: scroll to it once it is painted.
        let jump = view
            .update_in(cx, |browser, _, _| browser.annotations.jump.take())
            .map_err(|error| error.to_string())?;
        if let Some(id) = jump {
            command(page, world, "jump", json!(id), ANSWER, cx).await?;
        }
    }
    Ok(())
}
