//! The app's side of external control: it listens while Settings > Command Line > Let other
//! programs use Sid is on, asks the person about each program it has not always allowed,
//! keeps who is connected for the bar every window shows, and answers requests: tab requests
//! here, page requests in the window that holds the tab. Private windows are never reachable.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
};

use gpui::{App, Global, PromptLevel, WindowHandle};
use serde_json::{Value, json};

use super::Profiles;
use crate::{
    control::{
        approvals::Approvals,
        identity::Program,
        protocol::Response,
        server::{self, Decision, Event, Server},
    },
    window::BrowserWindow,
};

/// The approvals, shared with the server's threads, which check them for each new connection.
#[derive(Default)]
struct Allowed {
    approvals: Approvals,
    /// Programs allowed until Sid quits.
    until_quit: HashSet<PathBuf>,
}

pub(crate) struct ControlHub {
    data: PathBuf,
    /// A program owns this Sid (`sid launch`): it runs in a data folder of its own, listens
    /// from the start, asks nobody, and writes no approvals. See `browser_core::automation`.
    automation: bool,
    allowed: Arc<Mutex<Allowed>>,
    server: Option<Server>,
    sender: mpsc::Sender<Event>,
    events: mpsc::Receiver<Event>,
    /// Who is connected, by connection.
    connected: HashMap<u64, (Program, String)>,
    /// Why listening failed, for the settings page.
    pub(crate) failure: Option<String>,
}

impl Global for ControlHub {}

fn lock(allowed: &Mutex<Allowed>) -> std::sync::MutexGuard<'_, Allowed> {
    allowed.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ControlHub {
    /// Reads the switch and approvals, and listens when the switch is on.
    pub(super) fn install(data: &Path, cx: &mut App) {
        let (sender, events) = mpsc::channel();
        let automation = browser_core::automation();
        let approvals = if automation {
            Approvals {
                enabled: true,
                allowed: Vec::new(),
            }
        } else {
            Approvals::load(&data.join("control.json"))
        };
        let enabled = approvals.enabled;
        if automation {
            watch_launcher(sender.clone());
        }
        let mut hub = Self {
            data: data.to_path_buf(),
            automation,
            allowed: Arc::new(Mutex::new(Allowed {
                approvals,
                until_quit: HashSet::new(),
            })),
            server: None,
            sender,
            events,
            connected: HashMap::new(),
            failure: None,
        };
        if enabled {
            hub.listen();
        }
        cx.set_global(hub);
    }

    fn listen(&mut self) {
        let allowed = self.allowed.clone();
        let automation = self.automation;
        let check = Arc::new(move |program: &Program| {
            let allowed = lock(&allowed);
            automation
                || allowed.approvals.allows(program)
                || allowed.until_quit.contains(&program.path)
        });
        match Server::start(&server::socket_path(&self.data), self.sender.clone(), check) {
            Ok(server) => {
                self.server = Some(server);
                self.failure = None;
            }
            Err(error) => self.failure = Some(error.to_string()),
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        lock(&self.allowed).approvals.enabled
    }

    /// The programs always allowed, by name and path.
    pub(crate) fn allowed_programs(&self) -> Vec<(String, PathBuf, String)> {
        lock(&self.allowed)
            .approvals
            .allowed
            .iter()
            .map(|kept| (kept.name.clone(), kept.path.clone(), kept.since.clone()))
            .collect()
    }

    /// The names of the programs connected now, once each. An owned Sid names none: the program
    /// that started it is not a stranger to announce.
    pub(crate) fn connected_programs(&self) -> Vec<String> {
        if self.automation {
            return Vec::new();
        }
        let mut names: Vec<String> = self
            .connected
            .values()
            .map(|(program, _)| program.name.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    fn save(&self) -> Result<(), String> {
        // An owned Sid keeps nothing: its data folder may be thrown away with it.
        if self.automation {
            return Ok(());
        }
        lock(&self.allowed)
            .approvals
            .save(&self.data.join("control.json"))
            .map_err(|error| format!("The setting could not be saved: {error}"))
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) -> Result<(), String> {
        lock(&self.allowed).approvals.enabled = enabled;
        if enabled {
            if self.server.is_none() {
                self.listen();
            }
        } else {
            // Closing the socket ends every connection.
            self.server = None;
            self.connected.clear();
            lock(&self.allowed).until_quit.clear();
        }
        self.save()?;
        match &self.failure {
            Some(error) if enabled => Err(format!("Sid could not listen for programs: {error}")),
            _ => Ok(()),
        }
    }

    pub(crate) fn revoke(&mut self, path: &Path) -> Result<(), String> {
        let revoked = {
            let mut allowed = lock(&self.allowed);
            allowed.until_quit.remove(path);
            allowed.approvals.revoke(path)
        };
        // Its connections end too.
        let gone: Vec<u64> = self
            .connected
            .iter()
            .filter(|(_, (program, _))| program.path == path)
            .map(|(connection, _)| *connection)
            .collect();
        for connection in gone {
            self.disconnect(connection);
        }
        if revoked { self.save() } else { Ok(()) }
    }

    /// Ends every connection now; programs allowed until quit are asked again.
    pub(crate) fn stop_all(&mut self) {
        lock(&self.allowed).until_quit.clear();
        let all: Vec<u64> = self.connected.keys().copied().collect();
        for connection in all {
            self.disconnect(connection);
        }
    }

    fn disconnect(&mut self, connection: u64) {
        if let Some(server) = &self.server {
            server.disconnect(connection);
        }
        self.connected.remove(&connection);
    }
}

/// What Settings > Command Line shows.
pub(crate) fn view(cx: &App) -> crate::pages::ControlView {
    let Some(hub) = cx.try_global::<ControlHub>() else {
        return crate::pages::ControlView::default();
    };
    crate::pages::ControlView {
        available: true,
        enabled: hub.enabled(),
        programs: hub
            .allowed_programs()
            .into_iter()
            .map(|(name, path, since)| (name, path.display().to_string(), since))
            .collect(),
        connected: hub.connected_programs(),
        failure: hub.failure.clone(),
    }
}

/// Handles what the server reported since the last call: called from the app's poll loop.
pub(super) fn poll(cx: &mut App) {
    let Some(hub) = cx.try_global::<ControlHub>() else {
        return;
    };
    let events: Vec<Event> = hub.events.try_iter().collect();
    if events.is_empty() {
        return;
    }
    let mut changed = false;
    for event in events {
        match event {
            Event::Ask {
                program,
                client,
                answer,
            } => ask(program, client, answer, cx),
            Event::Connected {
                connection,
                program,
                client,
            } => {
                cx.global_mut::<ControlHub>()
                    .connected
                    .insert(connection, (program, client));
                changed = true;
            }
            Event::Disconnected { connection } => {
                cx.global_mut::<ControlHub>().connected.remove(&connection);
                changed = true;
            }
            Event::Quit => super::request_quit(cx),
            Event::Request { request, reply, .. } => {
                let id = request.id;
                let answer = move |result: Result<Value, String>| {
                    let _ = reply.send(Response::answer(id, result));
                };
                handle(&request.method, request.params, Box::new(answer), cx);
            }
        }
    }
    if changed {
        cx.refresh_windows();
    }
}

/// Asks the person, in Sid's front window, whether `program` may use Sid.
fn ask(program: Program, client: String, answer: mpsc::Sender<Decision>, cx: &mut App) {
    let Some(handle) = front_window(cx, true) else {
        let _ = answer.send(Decision::Deny);
        return;
    };
    cx.activate(true);
    let via = if client == "mcp" {
        "through its MCP connection"
    } else {
        "through the sid command"
    };
    let title = crate::locale::menu_title(format!("Allow “{}” to use Sid?", program.name).into());
    let detail = format!(
        "{} asks {via} to see your tabs in Sid's regular windows and to open, read and use their pages, as you could. Private windows stay out of reach.\n\n{}",
        program.name,
        program.path.display()
    );
    let allowed = cx.global::<ControlHub>().allowed.clone();
    let data = cx.global::<ControlHub>().data.clone();
    let prompt = handle.update(cx, |_, window, cx| {
        window.activate_window();
        window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &[
                crate::locale::t("Don't Allow"),
                crate::locale::t("Allow Until Sid Quits"),
                crate::locale::t("Always Allow"),
            ],
            cx,
        )
    });
    let Ok(prompt) = prompt else {
        let _ = answer.send(Decision::Deny);
        return;
    };
    cx.spawn(async move |_| {
        let decision = match prompt.await {
            Ok(1) => Decision::Once,
            Ok(2) => Decision::Always,
            _ => Decision::Deny,
        };
        {
            let mut kept = lock(&allowed);
            match decision {
                Decision::Once => {
                    kept.until_quit.insert(program.path.clone());
                }
                Decision::Always => {
                    kept.approvals
                        .allow(&program, crate::window::local_now().date().to_string());
                    let _ = kept.approvals.save(&data.join("control.json"));
                }
                Decision::Deny => {}
            }
        }
        let _ = answer.send(decision);
    })
    .detach();
}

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
fn front_window(cx: &App, any: bool) -> Option<WindowHandle<BrowserWindow>> {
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

fn handle(method: &str, params: Value, reply: Reply, cx: &mut App) {
    match method {
        "tabs" => reply(Ok(list_tabs(cx))),
        "status" => reply(Ok(status(cx))),
        "quit" if cx.global::<ControlHub>().automation => {
            // Answered first: the app is on its way out when the answer is read.
            reply(Ok(json!({ "quitting": true })));
            super::request_quit(cx);
        }
        "quit" => reply(Err(
            "Only a Sid started with sid launch can be quit from the command line.".into(),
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
        "data_dir": hub.data.display().to_string(),
        "windows": regular_windows(cx).len(),
        "tabs": tabs.as_array().map_or(0, Vec::len),
        "cdp_port": browser_core::remote_debugging_port().filter(|port| *port > 0),
    })
}

/// Quits Sid when the `sid launch` that started it is gone (killed, crashed): an owned Sid
/// never outlives its owner, unless it was launched with `--detach` (no owner is named then).
fn watch_launcher(sender: mpsc::Sender<Event>) {
    let Some(owner) = std::env::var("SID_AUTOMATION_PARENT")
        .ok()
        .and_then(|text| text.trim().parse::<i32>().ok())
        .filter(|pid| *pid > 1)
    else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("sid-launcher-watch".into())
        .spawn(move || {
            while crate::control::launch::process_exists(owner) {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            let _ = sender.send(Event::Quit);
        });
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::web_address;

    #[test]
    fn programs_open_only_web_pages() {
        assert_eq!(
            web_address(&json!("example.com")).as_deref(),
            Some("https://example.com/")
        );
        assert!(web_address(&json!("sid://settings")).is_none());
        assert!(web_address(&json!("file:///etc/passwd")).is_none());
        assert!(web_address(&json!("javascript:alert(1)")).is_none());
        assert!(web_address(&json!(4)).is_none());
    }
}
