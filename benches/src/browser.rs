//! Starts the packaged Sid the project actually ships, pointed at a throwaway profile.

use std::{
    fs::{self, File},
    io::{self, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde::Deserialize;
use serde_json::Value;

use crate::cdp::{self, Page};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

pub struct Session {
    child: Option<Child>,
    port: u16,
    started: Instant,
    started_at: SystemTime,
    page: Option<Page>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Session {
    pub fn launch(binary: &Path, data_dir: &Path, url: &str, log_path: &Path) -> io::Result<Self> {
        fs::create_dir_all(data_dir)?;
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let log = File::create(log_path)?;
        let port = free_port()?;
        let mut command = Command::new(binary);
        command
            .arg(url)
            .env("SID_DATA_DIR", data_dir)
            .env("SID_REMOTE_DEBUGGING_PORT", port.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .current_dir(binary_dir(binary));
        #[cfg(unix)]
        {
            command.process_group(0);
        }
        let child = command.spawn().map_err(|error| {
            io::Error::other(format!("could not start {}: {error}", binary.display()))
        })?;
        Ok(Self {
            child: Some(child),
            port,
            started: Instant::now(),
            started_at: SystemTime::now(),
            page: None,
        })
    }

    pub fn started_at(&self) -> SystemTime {
        self.started_at
    }

    /// Waits until Chromium's DevTools port answers. The returned duration is from process spawn.
    pub fn wait_until_ready(&mut self, timeout: Duration) -> io::Result<Duration> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.ensure_alive()?;
            if cdp::http_get(self.port, "/json/version").is_ok() {
                return Ok(self.started.elapsed());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err(io::Error::other(
            "Sid did not open its DevTools port before the timeout",
        ))
    }

    pub fn attach(&mut self, url_contains: &str, timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.ensure_alive()?;
            if let Some(url) = page_socket(self.port, url_contains)? {
                self.page = Some(Page::connect(&url)?);
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(io::Error::other(format!(
            "Sid did not open a page containing {url_contains}"
        )))
    }

    pub fn evaluate(&mut self, expression: &str) -> io::Result<Value> {
        let page = self
            .page
            .as_mut()
            .ok_or_else(|| io::Error::other("Sid has no page connection yet"))?;
        page.evaluate(expression)
    }

    /// Runs `script` until `done` is true or `timeout` passes. A busy page is asked again.
    pub fn poll(
        &mut self,
        script: &str,
        timeout: Duration,
        mut done: impl FnMut(&Value) -> bool,
    ) -> io::Result<Value> {
        let started = Instant::now();
        let mut last_report = Instant::now();
        let mut latest = Value::Null;
        while started.elapsed() < timeout {
            self.ensure_alive()?;
            match self.evaluate(script) {
                Ok(value) => {
                    latest = value;
                    if done(&latest) {
                        return Ok(latest);
                    }
                }
                Err(error) if started.elapsed() + Duration::from_secs(2) < timeout => {
                    eprintln!("sid-bench: still waiting ({error})");
                }
                Err(error) => return Err(error),
            }
            if last_report.elapsed() >= Duration::from_secs(15) {
                eprintln!(
                    "sid-bench: still running ({:.0}s)",
                    started.elapsed().as_secs_f64()
                );
                last_report = Instant::now();
            }
            thread::sleep(Duration::from_secs(1));
        }
        Err(io::Error::other(format!(
            "timed out after {:.0}s; last page report: {latest}",
            timeout.as_secs_f64()
        )))
    }

    pub fn stop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        terminate(&mut child);
    }

    fn ensure_alive(&mut self) -> io::Result<()> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| io::Error::other("Sid is not running"))?;
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "Sid exited before the suite finished ({status})"
            )));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Target {
    #[serde(rename = "type")]
    kind: String,
    url: String,
    #[serde(rename = "webSocketDebuggerUrl")]
    websocket: Option<String>,
}

fn page_socket(port: u16, url_contains: &str) -> io::Result<Option<String>> {
    let body = match cdp::http_get(port, "/json/list") {
        Ok(body) => body,
        Err(_) => return Ok(None),
    };
    let targets: Vec<Target> = serde_json::from_str(&body).unwrap_or_default();
    Ok(targets
        .into_iter()
        .find(|target| {
            target.kind == "page" && target.url.contains(url_contains) && target.websocket.is_some()
        })
        .and_then(|target| target.websocket))
}

fn free_port() -> io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

fn binary_dir(binary: &Path) -> &Path {
    binary.parent().unwrap_or(Path::new("."))
}

fn terminate(child: &mut Child) {
    #[cfg(unix)]
    unsafe {
        let Ok(pid) = i32::try_from(child.id()) else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        libc::killpg(pid, libc::SIGKILL);
    }
    #[cfg(not(unix))]
    {
        let _ = child.kill();
    }
    let _ = child.wait();
}

pub fn temp_profile(name: &str) -> io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("sid-bench-{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub struct ProfileDir(PathBuf);

impl ProfileDir {
    pub fn new(name: &str) -> io::Result<Self> {
        Ok(Self(temp_profile(name)?))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ProfileDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A one-page site on this machine, so startup time is not a remote network fetch.
pub struct LocalPage {
    port: u16,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl LocalPage {
    pub fn start() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        thread::spawn(move || serve(listener, flag));
        Ok(Self { port, stop })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

impl Drop for LocalPage {
    fn drop(&mut self) {
        self.stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

fn serve(listener: TcpListener, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let _ = listener.set_nonblocking(false);
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let Ok((mut stream, _)) = listener.accept() else {
            break;
        };
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let body = b"<!DOCTYPE html><html><head><title>Sid startup</title></head><body><h1>Sid</h1></body></html>";
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(body);
    }
}

pub fn elapsed_ms(spawn: SystemTime, event_unix_ms: f64) -> Option<f64> {
    let spawn_ms = spawn.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64() * 1000.0;
    let delta = event_unix_ms - spawn_ms;
    (delta.is_finite() && delta >= 0.0).then_some(delta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paint_after_spawn_is_kept() {
        let spawn = SystemTime::UNIX_EPOCH + Duration::from_millis(1_000);
        assert_eq!(elapsed_ms(spawn, 1_500.0), Some(500.0));
        assert_eq!(elapsed_ms(spawn, 900.0), None);
    }
}
