//! Answers the requests of other programs: the tab list, the status, opening a page, and the
//! requests that the window holding a tab answers.

use super::*;

type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

/// The regular windows, front first.
fn regular_windows(cx: &App) -> Vec<WindowHandle<BrowserWindow>> {
    let mut windows: Vec<WindowHandle<BrowserWindow>> = cx
        .global::<Profiles>()
        .windows
        .values()
        .flatten()
        .copied()
        .filter(|handle| {
            handle
                .read(cx)
                .is_ok_and(|browser| !browser.kind.is_private())
        })
        .collect();
    if let Some(front) = cx
        .active_window()
        .and_then(|window| window.downcast::<BrowserWindow>())
        && let Some(index) = windows.iter().position(|handle| *handle == front)
    {
        let front = windows.remove(index);
        windows.insert(0, front);
    }
    windows
}

/// Sid's front window to ask in: a regular one, or any when `any` and there is none.
pub(super) fn front_window(cx: &App, any: bool) -> Option<WindowHandle<BrowserWindow>> {
    regular_windows(cx).into_iter().next().or_else(|| {
        any.then(|| {
            cx.windows()
                .into_iter()
                .find_map(|window| window.downcast::<BrowserWindow>())
        })
        .flatten()
    })
}

/// A tab as other programs name it: its window and its own number.
pub(crate) fn tab_name(handle: &WindowHandle<BrowserWindow>, tab: browser_core::TabId) -> String {
    format!("{}-{}", handle.window_id().as_u64(), tab.value())
}

/// The window and tab a name points at, in a regular window.
fn find_tab(name: &str, cx: &App) -> Option<(WindowHandle<BrowserWindow>, browser_core::TabId)> {
    let (window, tab) = name.split_once('-')?;
    let (window, tab): (u64, u64) = (window.parse().ok()?, tab.parse().ok()?);
    regular_windows(cx).into_iter().find_map(|handle| {
        if handle.window_id().as_u64() != window {
            return None;
        }
        let browser = handle.read(cx).ok()?;
        let id = browser.tabs.iter().find(|item| item.id.value() == tab)?.id;
        Some((handle, id))
    })
}

pub(super) fn handle(method: &str, params: Value, reply: Reply, cx: &mut App) {
    match method {
        // The agent, in debug mode (`agent.rs`).
        method if method.starts_with("agent.") => super::agent::handle(method, params, reply, cx),
        "tabs" => reply(Ok(list_tabs(cx))),
        "status" => reply(Ok(status(cx))),
        // A Sid a program owns, and one in debug mode, whose program builds it anew and starts it again.
        "quit" if cx.global::<ControlHub>().automation || cx.global::<ControlHub>().agent_enabled() => {
            // Answered first: the app is on its way out when the answer is read.
            reply(Ok(json!({ "quitting": true })));
            super::request_quit(cx);
        }
        "quit" => reply(Err(
            "Only a Sid started with sid launch, or one in debug mode, can be quit from the command line.".into(),
        )),
        "open" if params["tab"].is_null() || params["new_tab"] == true => {
            let Some(address) = web_address(&params["url"]) else {
                return reply(Err("Give a web address (http or https).".into()));
            };
            let Some(handle) = front_window(cx, false) else {
                return reply(Err(
                    "No regular Sid window is open: open one, then try again.".into(),
                ));
            };
            let result = handle.update(cx, |browser, window, cx| {
                browser.open_for_program(address, window, cx)
            });
            reply(
                result
                    .map_err(|_| "The window closed.".to_owned())
                    .and_then(|tab| {
                        tab.map(|tab| json!({ "tab": tab_name(&handle, tab) }))
                            .ok_or_else(|| "The tab could not be opened.".to_owned())
                    }),
            );
        }
        _ => {
            let Some(name) = params["tab"].as_str() else {
                return reply(Err("Name a tab: sid tab list shows them.".into()));
            };
            let Some((handle, tab)) = find_tab(name, cx) else {
                return reply(Err(format!("No tab {name} in Sid's regular windows.")));
            };
            let method = method.to_owned();
            let _ = handle.update(cx, move |browser, window, cx| {
                browser.run_control(tab, &method, params, reply, window, cx)
            });
        }
    }
}

/// What `sid status` shows: which Sid answers, and whether a program owns it.
fn status(cx: &App) -> Value {
    let hub = cx.global::<ControlHub>();
    let tabs = list_tabs(cx);
    json!({
        "sid": env!("CARGO_PKG_VERSION"),
        "pid": std::process::id(),
        "automation": hub.automation,
        // Debug mode: the programs allowed may run the agent and quit Sid (`sid quit`).
        "debug": hub.agent_enabled(),
        "data_dir": hub.data.display().to_string(),
        "windows": regular_windows(cx).len(),
        "tabs": tabs.as_array().map_or(0, Vec::len),
        "cdp_port": browser_core::remote_debugging_port().filter(|port| *port > 0),
    })
}

fn list_tabs(cx: &App) -> Value {
    let mut tabs = Vec::new();
    for (place, handle) in regular_windows(cx).into_iter().enumerate() {
        let Ok(browser) = handle.read(cx) else {
            continue;
        };
        let active = browser.tabs.active().map(|tab| tab.id);
        for tab in browser.tabs.iter() {
            tabs.push(json!({
                "tab": tab_name(&handle, tab.id),
                "title": tab.label(),
                "url": tab.address,
                "active": Some(tab.id) == active,
                "front_window": place == 0,
            }));
        }
    }
    Value::Array(tabs)
}

/// A web address another program gave, or none.
pub(crate) fn web_address(value: &Value) -> Option<String> {
    let given = value.as_str()?.trim();
    // A bare host, as people type them: example.com, example.com/path.
    let given = if !given.contains("://")
        && !given.contains(char::is_whitespace)
        && given
            .split('/')
            .next()
            .is_some_and(|host| host.contains('.'))
    {
        format!("https://{given}")
    } else {
        given.to_owned()
    };
    let address = browser_core::web_address(&given)?;
    (address.starts_with("https://") || address.starts_with("http://")).then_some(address)
}
