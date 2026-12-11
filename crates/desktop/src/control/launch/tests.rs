use std::sync::{Arc, mpsc};

use super::*;
use crate::control::{
    protocol::Response,
    server::{Decision, Event, Server},
};

mod running;
mod setup;
mod starting;

pub(super) fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

/// The app, as far as `sid launch` sees it: answers `status` and `quit`.
pub(super) fn fake_app(path: &Path, tabs: u64) -> (Server, mpsc::Receiver<String>) {
    let (events, incoming) = mpsc::channel();
    let server = Server::start(path, events, Arc::new(|_| true)).unwrap();
    let (seen, requests) = mpsc::channel();
    thread::spawn(move || {
        while let Ok(event) = incoming.recv() {
            if let Event::Request { request, reply } = event {
                let _ = seen.send(request.method.clone());
                let answer = match request.method.as_str() {
                    "status" => Ok(json!({
                        "sid": "9.9.9", "pid": std::process::id(), "automation": true,
                        "windows": 1, "tabs": tabs, "cdp_port": null,
                    })),
                    _ => Ok(json!({ "quitting": true })),
                };
                let _ = reply.send(Response::answer(request.id, answer));
            } else if let Event::Ask { answer, .. } = event {
                let _ = answer.send(Decision::Deny);
            }
        }
    });
    (server, requests)
}

/// A stand-in for Sid: a process that lives until it is told to end.
pub(super) fn sleeper_plan(folder: &Path) -> Plan {
    Plan {
        program: "/bin/sh".into(),
        args: ["-c", "exec sleep 60"].map(OsString::from).to_vec(),
        data_dir: folder.to_path_buf(),
        cdp_port: None,
        owner: None,
    }
}

pub(super) fn sleeper(folder: &Path) -> (Plan, Child) {
    let plan = sleeper_plan(folder);
    let child = plan.command().unwrap().spawn().unwrap();
    (plan, child)
}

pub(super) fn command(script: &str) -> Vec<OsString> {
    ["/bin/sh", "-c", script].map(OsString::from).to_vec()
}

/// Sid's control socket, which comes up a moment after the process starts: a launch looks
/// for a Sid that is there already before it starts one. The server arrives on the channel.
pub(super) fn fake_app_soon(
    path: PathBuf,
    tabs: u64,
) -> mpsc::Receiver<(Server, mpsc::Receiver<String>)> {
    let (sent, received) = mpsc::channel();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        let _ = sent.send(fake_app(&path, tabs));
    });
    received
}
