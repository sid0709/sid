//! The other end of the control socket, used by `sid` commands and `sid mcp`: it says hello,
//! waits while the person decides whether its program may control Sid, then sends requests.

use std::{io::BufReader, os::unix::net::UnixStream, path::Path};

use serde_json::Value;

use super::protocol::{self, Hello, Request, Response, VERSION};

pub(crate) const NOT_LISTENING: &str = "Sid is not running, or does not let other programs control it. Open Sid and turn on Settings > Command Line > Let other programs control Sid.";

pub(crate) struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next: u64,
}

impl Client {
    /// Connects as `kind` ("cli" or "mcp"). Returns once the person allowed the program, or
    /// with why not.
    pub(crate) fn connect(path: &Path, kind: &str) -> Result<Self, String> {
        let mut writer = UnixStream::connect(path).map_err(|_| NOT_LISTENING.to_owned())?;
        let reader = writer
            .try_clone()
            .map_err(|error| format!("Could not talk to Sid: {error}"))?;
        let mut reader = BufReader::new(reader);
        let talk = |error: std::io::Error| format!("Could not talk to Sid: {error}");
        protocol::write(
            &mut writer,
            &Hello {
                version: VERSION,
                client: kind.to_owned(),
            },
        )
        .map_err(talk)?;
        let welcome: Value = protocol::read(&mut reader)
            .map_err(talk)?
            .ok_or_else(|| "Sid closed the connection.".to_owned())?;
        if let Some(error) = welcome["error"].as_str() {
            return Err(error.to_owned());
        }
        if welcome["ok"] != true {
            return Err("Sid did not answer as expected.".into());
        }
        Ok(Self {
            reader,
            writer,
            next: 1,
        })
    }

    /// Sends one request and waits for its answer.
    pub(crate) fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let talk = |error: std::io::Error| format!("Could not talk to Sid: {error}");
        protocol::write(
            &mut self.writer,
            &Request {
                id,
                method: method.to_owned(),
                params,
            },
        )
        .map_err(talk)?;
        let response: Response = protocol::read(&mut self.reader)
            .map_err(talk)?
            .ok_or_else(|| "Sid closed the connection.".to_owned())?;
        if response.id != id {
            return Err("Sid answered another request.".into());
        }
        match (response.result, response.error) {
            (_, Some(error)) => Err(error),
            (Some(result), None) => Ok(result),
            (None, None) => Ok(Value::Null),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, mpsc},
        thread,
    };

    use serde_json::json;

    use super::*;
    use crate::control::server::{Decision, Event, Server};

    #[test]
    fn a_program_is_asked_about_then_its_requests_are_answered() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("control.sock");
        let (events, incoming) = mpsc::channel();
        let server = Server::start(&path, events, Arc::new(|_| false)).unwrap();
        // The app: says yes once, then answers each request with its method.
        let app = thread::spawn(move || {
            let mut asked = 0;
            while let Ok(event) = incoming.recv() {
                match event {
                    Event::Ask { answer, .. } => {
                        asked += 1;
                        let _ = answer.send(if asked == 1 {
                            Decision::Once
                        } else {
                            Decision::Deny
                        });
                    }
                    Event::Request { request, reply } => {
                        let _ = reply.send(Response::answer(
                            request.id,
                            Ok(json!({ "method": request.method })),
                        ));
                    }
                    Event::Connected { .. } | Event::Quit => {}
                    Event::Disconnected { .. } => return asked,
                }
            }
            asked
        });
        let mut client = Client::connect(&path, "cli").unwrap();
        assert_eq!(client.call("tabs", json!({})).unwrap()["method"], "tabs");
        drop(client);
        assert_eq!(app.join().unwrap(), 1);
        drop(server);
        assert!(!path.exists());
        assert_eq!(
            Client::connect(&path, "cli").err().as_deref(),
            Some(NOT_LISTENING)
        );
    }

    #[test]
    fn a_program_the_person_turns_down_gets_no_answer() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("control.sock");
        let (events, incoming) = mpsc::channel();
        let _server = Server::start(&path, events, Arc::new(|_| false)).unwrap();
        thread::spawn(move || {
            while let Ok(event) = incoming.recv() {
                if let Event::Ask { answer, .. } = event {
                    let _ = answer.send(Decision::Deny);
                }
            }
        });
        let error = Client::connect(&path, "mcp").err().unwrap();
        assert!(error.contains("did not allow"), "{error}");
    }
}
