use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio as ProcessStdio},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{Connection, result};

pub(super) struct Stdio {
    process: Child,
    input: ChildStdin,
    output: Receiver<Value>,
    next: u64,
}

impl Stdio {
    pub(super) fn launch(program: &Path, arguments: &[String]) -> Result<Self, String> {
        if !program.is_absolute() {
            return Err("Choose an absolute path to the MCP program.".into());
        }
        let mut command = Command::new(program);
        command.args(arguments).env_clear();
        for name in [
            "PATH",
            "HOME",
            "USER",
            "USERPROFILE",
            "TEMP",
            "TMP",
            "TMPDIR",
            "SystemRoot",
            "APPDATA",
            "LOCALAPPDATA",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        let mut process = command
            .stdin(ProcessStdio::piped())
            .stdout(ProcessStdio::piped())
            .stderr(ProcessStdio::null())
            .spawn()
            .map_err(|_| "Could not launch this MCP program.")?;
        let (Some(input), Some(output)) = (process.stdin.take(), process.stdout.take()) else {
            let _ = process.kill();
            let _ = process.wait();
            return Err("The MCP program did not open its input and output.".into());
        };
        let (sender, output_rx) = mpsc::sync_channel(16);
        let worker = std::thread::Builder::new()
            .name("sid-mcp-output".into())
            .spawn(move || {
                let mut reader = BufReader::new(output);
                let mut line = String::new();
                loop {
                    line.clear();
                    match (&mut reader).take(2 * 1024 * 1024).read_line(&mut line) {
                        Ok(n) if n > 0 && line.ends_with('\n') => {}
                        _ => break,
                    }
                    let Ok(message) = serde_json::from_str(&line) else {
                        break;
                    };
                    if sender.send(message).is_err() {
                        break;
                    }
                }
            });
        if worker.is_err() {
            let _ = process.kill();
            let _ = process.wait();
            return Err("Could not read the MCP program's output.".into());
        }
        Ok(Self {
            process,
            input,
            output: output_rx,
            next: 1,
        })
    }

    fn send(&mut self, message: Value) -> Result<(), String> {
        let text = format!("{message}\n");
        // This serializes in a background task, never in a UI or CEF callback.
        self.input
            .write_all(text.as_bytes())
            .map_err(|_| "Could not write to the MCP program.".into())
    }
}

impl Connection for Stdio {
    fn request(&mut self, method: &str, args: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc":"2.0", "method":method, "params":args, "id":id}))?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while let Ok(message) = self
            .output
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            if let Some(reply) = result(message, id)? {
                return Ok(reply);
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        Err("The MCP program did not answer in time.".into())
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        self.send(json!({"jsonrpc":"2.0", "method":method}))
    }
}

impl Drop for Stdio {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
