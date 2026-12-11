//! A window's side of external control: tabs opened for a program go in a "sid" group, and
//! page requests (map, find, read, click, fill, type, press, select, check, scroll, shot) run
//! on the tab's page as the agent's own actions do, with trusted mouse and key events.

use std::time::Duration;

use base64::Engine as _;
use browser_core::{GroupColor, NavigationCommand, TabId};
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{AsyncWindowContext, Context, Window};
use serde_json::{Value, json};

use super::{BrowserWindow, page_interaction::PageInteraction};

/// The tab group tabs opened for programs go in, as sid-browser names its sessions.
const GROUP: &str = "sid";
/// The tallest full-page picture taken, in CSS pixels.
const TALLEST: f64 = 16_384.;
const SHORT: Duration = Duration::from_secs(5);

type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

impl BrowserWindow {
    /// Opens `address` in a new tab of this window, in the "sid" group, and shows it.
    pub(crate) fn open_for_program(
        &mut self,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let id = self.tabs.open(address);
        let color = self.tabs.group_color(GROUP).unwrap_or(GroupColor::Grey);
        self.tabs.group_tabs(&[id], GROUP, color);
        self.activate(id, window, cx);
        Some(id)
    }

    /// Carries out a request on one of this window's tabs, and answers through `reply`.
    pub(crate) fn run_control(
        &mut self,
        tab: TabId,
        method: &str,
        params: Value,
        reply: Reply,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(address) = self
            .tabs
            .iter()
            .find(|item| item.id == tab)
            .map(|item| item.address.clone())
        else {
            return reply(Err("The tab closed.".into()));
        };
        let command = |command| -> Result<Value, String> {
            Ok(json!({ "done": self.engine.command(tab, command) }))
        };
        match method {
            "open" => match crate::app::control::web_address(&params["url"]) {
                Some(url) => reply(command(NavigationCommand::Load(url))),
                None => reply(Err("Give a web address (http or https).".into())),
            },
            "use" => {
                window.activate_window();
                self.activate(tab, window, cx);
                reply(Ok(json!({ "done": true })));
            }
            "close" => {
                self.close(tab, window, cx);
                reply(Ok(json!({ "done": true })));
            }
            "back" => reply(command(NavigationCommand::Back)),
            "forward" => reply(command(NavigationCommand::Forward)),
            "reload" => reply(command(NavigationCommand::Reload)),
            _ => {
                if !(address.starts_with("https://") || address.starts_with("http://")) {
                    return reply(Err(
                        "Programs use only web pages: this tab shows one of Sid's own.".into(),
                    ));
                }
                if !self.engine.has_page(tab) {
                    return reply(Err(
                        "The tab's page is not loaded: show it first (sid tab use).".into(),
                    ));
                }
                // A program reads the Web Store as the Store wrote it, as an agent does.
                self.engine.hand_to_agent(tab);
                let page = PageInteraction {
                    view: cx.entity().downgrade(),
                    tab,
                    address,
                };
                let method = method.to_owned();
                cx.spawn_in(window, async move |_, cx| {
                    reply(page_request(&page, &method, &params, cx).await);
                })
                .detach();
            }
        }
    }
}

/// Runs `control.js` with `request` in Sid's world of the page.
async fn control(
    page: &PageInteraction,
    request: Value,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let world = page.world(cx).await?;
    let reply = page
        .request(
            PageRequest::Interact(Request::Control { world, request }),
            SHORT,
            cx,
        )
        .await?;
    Ok(reply["result"]["value"].clone())
}

fn selector(params: &Value) -> Result<String, String> {
    params["selector"]
        .as_str()
        .filter(|selector| !selector.is_empty() && selector.len() <= 2_000)
        .map(str::to_owned)
        .ok_or_else(|| "Name an element: a number from the last map, its name, or --css.".into())
}

fn text(params: &Value, key: &str) -> Result<String, String> {
    params[key]
        .as_str()
        .filter(|text| text.len() <= 100_000)
        .map(str::to_owned)
        .ok_or_else(|| format!("Give the {key}."))
}

async fn mouse(
    page: &PageInteraction,
    kind: &str,
    point: (f64, f64),
    button: &str,
    count: u8,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let buttons = match (kind, button) {
        ("mousePressed", "left") => 1,
        ("mousePressed", "right") => 2,
        _ => 0,
    };
    page.request(
        PageRequest::Mouse(json!({
            "type": kind, "x": point.0, "y": point.1, "button": button,
            "buttons": buttons, "clickCount": count,
        })),
        SHORT,
        cx,
    )
    .await
    .map(|_| ())
}

async fn press(
    page: &PageInteraction,
    keys: &str,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    for chord in keys.split_whitespace() {
        let mut params = crate::sidebar::agent::input::key(chord)?;
        page.request(PageRequest::Key(params.clone()), SHORT, cx)
            .await?;
        params["type"] = json!("keyUp");
        params["text"] = json!("");
        if let Some(map) = params.as_object_mut() {
            map.remove("commands");
        }
        page.request(PageRequest::Key(params), SHORT, cx).await?;
    }
    Ok(())
}

/// Clicks the element in the middle of its box, as a person would.
async fn click(
    page: &PageInteraction,
    selector: String,
    button: &str,
    count: u8,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let found = control(page, json!({ "kind": "box", "selector": selector }), cx).await?;
    let (Some(x), Some(y)) = (found["x"].as_f64(), found["y"].as_f64()) else {
        return Err("The element is not on the page, or not shown.".into());
    };
    mouse(page, "mouseMoved", (x, y), "none", 0, cx).await?;
    for click in 1..=count {
        mouse(page, "mousePressed", (x, y), button, click, cx).await?;
        mouse(page, "mouseReleased", (x, y), button, click, cx).await?;
    }
    Ok(json!({ "element": { "role": found["role"], "name": found["name"] } }))
}

async fn page_request(
    page: &PageInteraction,
    method: &str,
    params: &Value,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    match method {
        "map" => {
            control(
                page,
                json!({ "kind": "map", "all": params["all"] == true }),
                cx,
            )
            .await
        }
        "find" => {
            let wanted = text(params, "text")?;
            control(page, json!({ "kind": "find", "text": wanted }), cx).await
        }
        "read" => {
            let found = control(
                page,
                json!({ "kind": "read", "selector": params["selector"].as_str() }),
                cx,
            )
            .await?;
            if found.is_null() {
                return Err("The element is not on the page.".into());
            }
            Ok(found)
        }
        "click" => {
            let button = if params["right"] == true {
                "right"
            } else {
                "left"
            };
            let count = if params["double"] == true { 2 } else { 1 };
            click(page, selector(params)?, button, count, cx).await
        }
        "fill" => {
            let (selector, words) = (selector(params)?, text(params, "text")?);
            let focused =
                control(page, json!({ "kind": "focus", "selector": selector }), cx).await?;
            if focused != true {
                return Err("The field is not on the page, or takes no typing.".into());
            }
            page.request(PageRequest::Type(words.clone()), SHORT, cx)
                .await?;
            if params["submit"] == true {
                press(page, "Enter", cx).await?;
            }
            Ok(json!({ "typed": words.chars().count() }))
        }
        "type" => {
            let words = text(params, "text")?;
            page.request(PageRequest::Type(words.clone()), SHORT, cx)
                .await?;
            Ok(json!({ "typed": words.chars().count() }))
        }
        "press" => {
            press(page, &text(params, "keys")?, cx).await?;
            Ok(json!({ "done": true }))
        }
        "select" => {
            let (selector, option) = (selector(params)?, text(params, "option")?);
            let chosen = control(
                page,
                json!({ "kind": "select", "selector": selector, "option": option }),
                cx,
            )
            .await?;
            if chosen.is_null() {
                return Err("No such list, or no such choice in it.".into());
            }
            Ok(json!({ "chosen": chosen }))
        }
        "check" => {
            let selector = selector(params)?;
            let wanted = params["checked"] != false;
            let state =
                control(page, json!({ "kind": "checked", "selector": selector }), cx).await?;
            let Some(checked) = state.as_bool() else {
                return Err("The element is not a box that can be checked.".into());
            };
            if checked != wanted {
                click(page, selector, "left", 1, cx).await?;
            }
            Ok(json!({ "checked": wanted }))
        }
        "scroll" => {
            let way = params["way"].as_str().unwrap_or("down");
            if !matches!(way, "down" | "up" | "top" | "bottom") {
                return Err("Scroll down, up, top or bottom.".into());
            }
            control(page, json!({ "kind": "scroll", "way": way }), cx).await
        }
        "shot" => {
            let clip = if params["full"] == true {
                page.request(PageRequest::LayoutMetrics, SHORT, cx)
                    .await
                    .ok()
                    .and_then(|metrics| {
                        let size = &metrics["cssContentSize"];
                        Some((
                            size["width"].as_f64()?,
                            size["height"].as_f64()?.min(TALLEST),
                        ))
                    })
            } else {
                None
            };
            let reply = page
                .request(PageRequest::Capture(clip), Duration::from_secs(15), cx)
                .await?;
            let data = reply["data"].as_str().ok_or("Chromium drew no picture.")?;
            // Checked here so that a program gets a picture, not a broken string.
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|error| error.to_string())?;
            Ok(json!({ "png": data }))
        }
        other => Err(format!("Sid does not know the request “{other}”.")),
    }
}
