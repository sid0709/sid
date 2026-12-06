//! Describe Image in the page menu: what shows of the picture under the menu is captured and
//! the agent describes it in the panel, for someone who cannot see it. Nothing is sent until
//! the person asks, and only that picture.

use std::time::Duration;

use browser_core::TabId;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, PromptLevel, Window};

use super::{BrowserWindow, lasso::Clip, page_interaction::PageInteraction};

const PROMPT: &str = "Describe this image for someone who cannot see it: what it shows, any text in it, and what it seems to be for on the page. Be brief and concrete.";

impl BrowserWindow {
    pub(crate) fn describe_image(
        &mut self,
        tab: TabId,
        x: i32,
        y: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(address) = self
            .tabs
            .iter()
            .find(|item| item.id == tab)
            .map(|item| item.address.clone())
        else {
            return;
        };
        let Ok(origin) = url::Url::parse(&address).map(|url| url.origin().ascii_serialization())
        else {
            return;
        };
        self.close_popup(window, cx);
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction { view, tab, address };
            let picture = async {
                let world = page.world(cx).await?;
                let found = page
                    .request(
                        PageRequest::Interact(Request::ElementBox {
                            world,
                            origin,
                            x,
                            y,
                        }),
                        Duration::from_secs(4),
                        cx,
                    )
                    .await?;
                let found = &found["result"]["value"];
                let clip = Clip::from_box(found).ok_or("No picture is under the menu.")?;
                let alt = found["alt"].as_str().unwrap_or_default().trim().to_owned();
                let shot = page
                    .request(clip.request(), Duration::from_secs(5), cx)
                    .await?;
                let image = shot["data"]
                    .as_str()
                    .filter(|data| !data.is_empty() && data.len() <= 4 * 1024 * 1024)
                    .map(|data| format!("data:image/jpeg;base64,{data}"))
                    .ok_or("The picture could not be captured.")?;
                Ok::<_, String>((image, alt))
            }
            .await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if !page.is_current(browser) {
                    return;
                }
                match picture {
                    Ok((image, alt)) => {
                        let text = if alt.is_empty() {
                            String::new()
                        } else {
                            format!("The page's own description of the picture: {alt}")
                        };
                        browser.ask_lasso_selection(
                            "Describe image".into(),
                            PROMPT.into(),
                            true,
                            text,
                            Some(image),
                            false,
                            window,
                            cx,
                        );
                    }
                    Err(error) => drop(window.prompt(
                        PromptLevel::Info,
                        crate::locale::t("Could not describe the image"),
                        Some(&error),
                        &[crate::locale::t("OK")],
                        cx,
                    )),
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Clip;

    #[test]
    fn only_a_visible_picture_of_some_size_is_captured() {
        assert!(
            Clip::from_box(&json!({"x": 10.0, "y": 400.5, "width": 320.0, "height": 200.0}))
                .is_some()
        );
        assert!(
            Clip::from_box(&json!({"x": 10.0, "y": 0.0, "width": 4.0, "height": 200.0})).is_none()
        );
        assert!(
            Clip::from_box(&json!({"x": -1.0, "y": 0.0, "width": 40.0, "height": 40.0})).is_none()
        );
        assert!(Clip::from_box(&json!(null)).is_none());
    }
}
