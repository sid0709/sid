//! The loopback SOCKS5 servers, one per proxied profile, all on one thread that starts when the
//! first of them does. A relay that waits costs a listening socket.

use std::{
    collections::HashMap,
    io,
    sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, RwLock},
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::Handle,
    task::JoinHandle,
};

use crate::upstream::{self, Upstream};

struct Relay {
    port: u16,
    /// Swapped in place when the profile's proxy changes, so Chromium's port stays the same.
    upstream: Arc<RwLock<Arc<Upstream>>>,
    server: JoinHandle<()>,
}

static RELAYS: LazyLock<Mutex<HashMap<String, Relay>>> = LazyLock::new(Mutex::default);

fn relays() -> MutexGuard<'static, HashMap<String, Relay>> {
    RELAYS.lock().unwrap_or_else(|error| error.into_inner())
}

pub(crate) fn runtime() -> io::Result<Handle> {
    static RUNTIME: OnceLock<Handle> = OnceLock::new();
    static STARTING: Mutex<()> = Mutex::new(());
    let _starting = STARTING.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(handle) = RUNTIME.get() {
        return Ok(handle.clone());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let handle = runtime.handle().clone();
    std::thread::Builder::new()
        .name("sid-relay".into())
        .spawn(move || runtime.block_on(std::future::pending::<()>()))?;
    Ok(RUNTIME.get_or_init(|| handle).clone())
}

/// Starts the relay of `profile` toward `upstream`, or points the running one at it, and returns
/// the loopback port its SOCKS5 server listens on.
pub fn start(profile: &str, upstream: Upstream) -> io::Result<u16> {
    let upstream = Arc::new(upstream);
    let mut relays = relays();
    if let Some(relay) = relays.get(profile)
        && !relay.server.is_finished()
    {
        *relay
            .upstream
            .write()
            .unwrap_or_else(|error| error.into_inner()) = upstream;
        return Ok(relay.port);
    }
    // Bound here, so that the port is known before Chromium is told it.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let shared = Arc::new(RwLock::new(upstream));
    let server = runtime()?.spawn(serve_all(listener, shared.clone()));
    relays.insert(
        profile.to_owned(),
        Relay {
            port,
            upstream: shared,
            server,
        },
    );
    Ok(port)
}

/// Stops the relay of `profile`: its port takes no more connections.
pub fn stop(profile: &str) {
    if let Some(relay) = relays().remove(profile) {
        relay.server.abort();
    }
}

async fn serve_all(listener: std::net::TcpListener, upstream: Arc<RwLock<Arc<Upstream>>>) {
    let Ok(listener) = TcpListener::from_std(listener) else {
        return;
    };
    loop {
        let Ok((client, _)) = listener.accept().await else {
            // Out of file handles, say: wait rather than spin.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let current = upstream
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        tokio::spawn(async move {
            let _ = serve(client, current).await;
        });
    }
}

/// One connection from Chromium: its SOCKS5 greeting and request, then the bytes both ways.
async fn serve(mut client: TcpStream, upstream: Arc<Upstream>) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    let mut greeting = [0; 2];
    client.read_exact(&mut greeting).await?;
    if greeting[0] != 5 {
        return Ok(());
    }
    let mut methods = vec![0; usize::from(greeting[1])];
    client.read_exact(&mut methods).await?;
    // The loopback only, so no login between Chromium and the relay.
    client.write_all(&[5, 0]).await?;

    let mut request = [0; 4];
    client.read_exact(&mut request).await?;
    if request[0] != 5 {
        return Ok(());
    }
    let host = match request[3] {
        1 => {
            let mut octets = [0; 4];
            client.read_exact(&mut octets).await?;
            std::net::Ipv4Addr::from(octets).to_string()
        }
        3 => {
            let mut length = [0; 1];
            client.read_exact(&mut length).await?;
            let mut name = vec![0; usize::from(length[0])];
            client.read_exact(&mut name).await?;
            String::from_utf8_lossy(&name).into_owned()
        }
        4 => {
            let mut octets = [0; 16];
            client.read_exact(&mut octets).await?;
            std::net::Ipv6Addr::from(octets).to_string()
        }
        _ => return reply(&mut client, 0x08).await,
    };
    let mut port = [0; 2];
    client.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);
    // CONNECT only: UDP does not go through the proxy, and so does not go at all.
    if request[1] != 1 {
        return reply(&mut client, 0x07).await;
    }

    match upstream::connect(&upstream, &host, port).await {
        Ok(mut remote) => {
            reply(&mut client, 0x00).await?;
            let _ = tokio::io::copy_bidirectional(&mut client, &mut remote).await;
            Ok(())
        }
        Err(error) => {
            let code = if error.kind() == io::ErrorKind::TimedOut {
                0x06
            } else {
                0x05
            };
            reply(&mut client, code).await
        }
    }
}

async fn reply(client: &mut TcpStream, code: u8) -> io::Result<()> {
    client.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}
