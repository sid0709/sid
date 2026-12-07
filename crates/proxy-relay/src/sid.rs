//! The opt-in Sid relay uses authenticated TLS to its endpoint. DNS for a relayed destination
//! happens on the relay, and only the explicitly permissive tracker mode may fall back directly.

use std::{
    future::Future,
    io,
    net::IpAddr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::TcpStream,
};
use zeroize::Zeroizing;

use crate::upstream::{self, Stream};

pub type TokenProvider = dyn Fn(Option<&str>) -> io::Result<Zeroizing<String>> + Send + Sync;
type Tracker = dyn Fn(&str) -> Option<bool> + Send + Sync;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Trackers { direct_on_failure: bool },
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Status {
    Idle,
    NeedToken,
    Connected,
    Unavailable,
    DirectFallback,
}

pub struct Protection {
    host: String,
    port: u16,
    mode: Mode,
    known_tracker: Arc<Tracker>,
    token: Arc<TokenProvider>,
    status: AtomicU8,
    bytes: Arc<AtomicU64>,
}

impl Protection {
    pub fn new(
        host: String,
        port: u16,
        mode: Mode,
        known_tracker: impl Fn(&str) -> Option<bool> + Send + Sync + 'static,
        token: Arc<TokenProvider>,
    ) -> Self {
        Self {
            host,
            port,
            mode,
            known_tracker: Arc::new(known_tracker),
            token,
            status: AtomicU8::new(Status::Idle as u8),
            bytes: Arc::default(),
        }
    }

    pub fn status(&self) -> Status {
        match self.status.load(Ordering::Relaxed) {
            x if x == Status::NeedToken as u8 => Status::NeedToken,
            x if x == Status::Connected as u8 => Status::Connected,
            x if x == Status::Unavailable as u8 => Status::Unavailable,
            x if x == Status::DirectFallback as u8 => Status::DirectFallback,
            _ => Status::Idle,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub(crate) async fn open(&self, host: &str, port: u16) -> io::Result<Stream> {
        let authority = authority(host, port).ok_or(io::ErrorKind::InvalidInput)?;
        match through_relay(self.mode, host, &*self.known_tracker) {
            Some(false) => return direct(host, port).await,
            Some(true) => {}
            None if fail_open(self.mode) => {
                self.status
                    .store(Status::DirectFallback as u8, Ordering::Relaxed);
                return direct(host, port).await;
            }
            None => {
                self.status
                    .store(Status::Unavailable as u8, Ordering::Relaxed);
                return Err(io::ErrorKind::NotConnected.into());
            }
        }
        if is_local(host) {
            // Local destinations are never disclosed to the Sid relay. In All mode they
            // are blocked rather than silently routed around protection.
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let opened = tokio::time::timeout(
            Duration::from_secs(20),
            with_token(&self.token, |token| self.connect(&authority, token)),
        )
        .await
        .unwrap_or_else(|_| Err(io::Error::from(io::ErrorKind::TimedOut).into()));
        match opened {
            Ok(stream) => {
                self.status
                    .store(Status::Connected as u8, Ordering::Relaxed);
                Ok(Box::pin(Metered {
                    stream,
                    bytes: self.bytes.clone(),
                }))
            }
            Err(_) if fail_open(self.mode) => {
                self.status
                    .store(Status::DirectFallback as u8, Ordering::Relaxed);
                direct(host, port).await
            }
            Err(Error::Io(error)) => {
                self.status
                    .store(Status::Unavailable as u8, Ordering::Relaxed);
                Err(error)
            }
            Err(Error::Token | Error::Rejected) => {
                self.status
                    .store(Status::NeedToken as u8, Ordering::Relaxed);
                Err(io::ErrorKind::PermissionDenied.into())
            }
        }
    }

    async fn connect(&self, authority: &str, token: Zeroizing<String>) -> Result<Stream, Error> {
        if token.is_empty()
            || token.len() > 4096
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err(Error::Token);
        }
        let tcp = TcpStream::connect((self.host.as_str(), self.port)).await?;
        let mut stream = upstream::tls_connect(&self.host, tcp).await?;
        let request = Zeroizing::new(format!(
            "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Authorization: Bearer {}\r\n\r\n",
            token.as_str(),
        ));
        stream.write_all(request.as_bytes()).await?;
        let (status, line) = upstream::http_reply(&mut stream).await?;
        if !line.starts_with("HTTP/1.") {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        }
        match status {
            200..=299 => Ok(Box::pin(stream)),
            407 => Err(Error::Rejected),
            _ => Err(io::Error::other("The Sid relay refused the connection.").into()),
        }
    }
}

#[derive(Debug)]
enum Error {
    Rejected,
    Token,
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

async fn with_token<T, F: Future<Output = Result<T, Error>>>(
    provider: &Arc<TokenProvider>,
    mut connect: impl FnMut(Zeroizing<String>) -> F,
) -> Result<T, Error> {
    let token = token_from(provider, None).await?;
    match connect(token.clone()).await {
        Err(Error::Rejected) => {
            let next = token_from(provider, Some(token)).await?;
            connect(next).await
        }
        result => result,
    }
}

async fn token_from(
    provider: &Arc<TokenProvider>,
    stale: Option<Zeroizing<String>>,
) -> Result<Zeroizing<String>, Error> {
    let provider = Arc::clone(provider);
    tokio::task::spawn_blocking(move || provider(stale.as_ref().map(|value| value.as_str())))
        .await
        .map_err(|_| Error::Token)?
        .map_err(|_| Error::Token)
}

fn through_relay(mode: Mode, host: &str, known_tracker: &Tracker) -> Option<bool> {
    match mode {
        Mode::All => Some(true),
        Mode::Trackers { .. } => known_tracker(host),
    }
}

fn fail_open(mode: Mode) -> bool {
    matches!(
        mode,
        Mode::Trackers {
            direct_on_failure: true
        }
    )
}

fn is_local(host: &str) -> bool {
    fn ipv4(address: std::net::Ipv4Addr) -> bool {
        address.is_loopback()
            || address.is_private()
            || address.is_link_local()
            || address.is_unspecified()
            || address.is_multicast()
    }

    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) => ipv4(address),
        Ok(IpAddr::V6(address)) => {
            address.is_loopback()
                || address.is_unique_local()
                || address.is_unicast_link_local()
                || address.is_unspecified()
                || address.is_multicast()
                || address.to_ipv4_mapped().is_some_and(ipv4)
        }
        Err(_) => {
            let name = host.trim_end_matches('.').to_ascii_lowercase();
            !name.contains('.')
                || name.ends_with(".localhost")
                || name.ends_with(".local")
                || name == "home.arpa"
                || name.ends_with(".home.arpa")
        }
    }
}

fn authority(host: &str, port: u16) -> Option<String> {
    if port == 0 {
        return None;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V6(_)) => Some(format!("[{host}]:{port}")),
        Ok(IpAddr::V4(_)) => Some(format!("{host}:{port}")),
        Err(_) => {
            let name = host.strip_suffix('.').unwrap_or(host);
            let valid = !name.is_empty()
                && name.len() <= 253
                && name.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && label
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                });
            valid.then(|| format!("{name}:{port}"))
        }
    }
}

async fn direct(host: &str, port: u16) -> io::Result<Stream> {
    TcpStream::connect((host, port))
        .await
        .map(|stream| Box::pin(stream) as Stream)
}

struct Metered {
    stream: Stream,
    bytes: Arc<AtomicU64>,
}

impl AsyncRead for Metered {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let already = buf.filled().len();
        let result = self.stream.as_mut().poll_read(cx, buf);
        if let Poll::Ready(Ok(())) = result {
            self.bytes
                .fetch_add((buf.filled().len() - already) as u64, Ordering::Relaxed);
        }
        result
    }
}

impl AsyncWrite for Metered {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = self.stream.as_mut().poll_write(cx, buf);
        if let Poll::Ready(Ok(written)) = result {
            self.bytes.fetch_add(written as u64, Ordering::Relaxed);
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.stream.as_mut().poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.stream.as_mut().poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_traffic_is_fail_closed_and_only_listed_trackers_switch_path() {
        let tracks = |host: &str| Some(host == "tracking.example.com");
        let mode = Mode::Trackers {
            direct_on_failure: true,
        };
        assert_eq!(
            through_relay(mode, "tracking.example.com", &tracks),
            Some(true)
        );
        assert_eq!(through_relay(mode, "example.com", &tracks), Some(false));
        assert_eq!(through_relay(Mode::All, "example.com", &tracks), Some(true));
        assert_eq!(through_relay(mode, "example.com", &|_| None), None);
        assert!(fail_open(mode));
        assert!(!fail_open(Mode::All));
        assert!(!fail_open(Mode::Trackers {
            direct_on_failure: false
        }));
    }

    #[test]
    fn connect_authority_contains_just_a_host_and_port() {
        assert_eq!(
            authority("example.com.", 443).as_deref(),
            Some("example.com:443")
        );
        assert_eq!(authority("::1", 443).as_deref(), Some("[::1]:443"));
        assert_eq!(authority("host.test\r\n", 443), None);
        assert_eq!(authority("example.com/path", 443), None);
        assert_eq!(authority("example.com", 0), None);
        for local in [
            "localhost",
            "localhost.",
            "a.localhost",
            "router.local",
            "10.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_local(local), "{local}");
        }
        assert!(!is_local("tracker.example.com"));
    }

    #[test]
    fn a_407_refreshes_once_and_never_retries_the_rejected_token() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let provider: Arc<TokenProvider> = Arc::new(|rejected| {
            Ok(Zeroizing::new(match rejected {
                None => "old-test-token".into(),
                Some("old-test-token") => "new-test-token".into(),
                Some(other) => panic!("unexpected rejected test token {other}"),
            }))
        });
        let mut seen = Vec::new();
        let result = runtime.block_on(with_token(&provider, |token| {
            seen.push(token);
            std::future::ready(Err::<(), _>(Error::Rejected))
        }));
        assert!(matches!(result, Err(Error::Rejected)));
        assert_eq!(
            seen.iter().map(|value| value.as_str()).collect::<Vec<_>>(),
            ["old-test-token", "new-test-token"]
        );
    }
}
