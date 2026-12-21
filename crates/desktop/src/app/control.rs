//! The app's side of external control: it listens while Settings > Command Line > Let other
//! programs use Sid is on, asks the person about each program it has not always allowed,
//! keeps who is connected for the bar every window shows, and answers requests: tab requests
//! here, page requests in the window that holds the tab. Private windows are never reachable.

mod agent;
mod requests;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
};

use gpui::{App, Global, PromptLevel, WindowHandle};
use serde_json::{Value, json};

use super::{Profiles, request_quit};
use crate::{
    control::{
        approvals::Approvals,
        identity::Program,
        protocol::Response,
        server::{self, Decision, Event, Server},
    },
    window::BrowserWindow,
};
use requests::{front_window, handle};
#[allow(unused_imports)]
pub(crate) use requests::{tab_name, web_address};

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
                agent: true,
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

    /// Whether the programs Sid lets in may run the agent (debug mode). A Sid a program owns lets it.
    pub(crate) fn agent_enabled(&self) -> bool {
        self.automation || lock(&self.allowed).approvals.agent
    }

    pub(crate) fn set_agent(&mut self, on: bool) -> Result<(), String> {
        lock(&self.allowed).approvals.agent = on;
        self.save()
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
        agent: hub.agent_enabled(),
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

#[cfg(test)]
mod tests;
