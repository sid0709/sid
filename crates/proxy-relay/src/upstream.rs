//! A connection to a site's host and port, opened through a provider: SOCKS5 with or without a
//! user name and password (RFC 1928, RFC 1929), or HTTP and HTTPS (TLS to the proxy) with
//! `CONNECT` and Basic login. The site's host is always handed over as a name, so this computer's
//! resolver never sees it.

use std::{
    io,
    pin::Pin,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{TlsConnector, client::TlsStream};

/// How long the TCP connection to the proxy, its login and its connection to the site may take.
const SETUP_LIMIT: Duration = Duration::from_secs(30);

pub(crate) trait Tunnel: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Tunnel for T {}
pub(crate) type Stream = Pin<Box<dyn Tunnel>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Http,
    Https,
    Socks5,
}

/// A provider's address and login.
pub struct Upstream(Provider);

enum Provider {
    Configured(Configured),
    Sid(Arc<crate::sid::Protection>),
}

struct Configured {
    kind: Kind,
    host: String,
    port: u16,
    user: String,
    password: String,
    /// Set once an "HTTPS" proxy turned out to speak plain HTTP on its port (many providers call a
    /// proxy that carries HTTPS sites an HTTPS proxy): later connections skip the TLS attempt.
    plain: AtomicBool,
}

impl Upstream {
    pub fn new(kind: Kind, host: &str, port: u16, user: &str, password: &str) -> Self {
        Self(Provider::Configured(Configured {
            kind,
            host: host.trim().to_owned(),
            port,
            user: user.to_owned(),
            password: password.to_owned(),
            plain: AtomicBool::new(false),
        }))
    }

    pub fn sid(protection: Arc<crate::sid::Protection>) -> Self {
        Self(Provider::Sid(protection))
    }
}

impl Configured {
    fn has_login(&self) -> bool {
        !self.user.is_empty() || !self.password.is_empty()
    }
}

/// An error in words a person can act on.
fn failure(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

pub(crate) async fn connect(upstream: &Upstream, host: &str, port: u16) -> io::Result<Stream> {
    timeout(SETUP_LIMIT, connect_now(upstream, host, port))
        .await
        .unwrap_or_else(|_| {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the proxy took too long to answer",
            ))
        })
}

async fn connect_now(upstream: &Upstream, host: &str, port: u16) -> io::Result<Stream> {
    let upstream = match &upstream.0 {
        Provider::Configured(upstream) => upstream,
        Provider::Sid(protection) => return protection.open(host, port).await,
    };
    match upstream.kind {
        Kind::Socks5 => {
            let mut tcp = dial(upstream).await?;
            socks5_open(&mut tcp, upstream, host, port).await?;
            Ok(Box::pin(tcp))
        }
        Kind::Https if !upstream.plain.load(Ordering::Relaxed) => {
            match https_open(upstream, host, port).await {
                Ok(stream) => Ok(stream),
                Err(tls_error) => {
                    // Perhaps a plain HTTP proxy that its provider calls HTTPS: tried once that
                    // way, and remembered when it works.
                    let mut tcp = dial(upstream).await?;
                    if http_open(&mut tcp, upstream, host, port).await.is_err() {
                        return Err(tls_error);
                    }
                    upstream.plain.store(true, Ordering::Relaxed);
                    Ok(Box::pin(tcp))
                }
            }
        }
        Kind::Http | Kind::Https => {
            let mut tcp = dial(upstream).await?;
            http_open(&mut tcp, upstream, host, port).await?;
            Ok(Box::pin(tcp))
        }
    }
}

/// The TCP connection to the proxy itself, whose own name is looked up here as any app would.
async fn dial(upstream: &Configured) -> io::Result<TcpStream> {
    let tcp = TcpStream::connect((upstream.host.as_str(), upstream.port))
        .await
        .map_err(|error| {
            failure(format!(
                "could not reach the proxy {}:{} ({error})",
                upstream.host, upstream.port
            ))
        })?;
    let _ = tcp.set_nodelay(true);
    Ok(tcp)
}

async fn socks5_open<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    upstream: &Configured,
    host: &str,
    port: u16,
) -> io::Result<()> {
    // The methods offered: no login, and user name and password when there is one.
    let offered: &[u8] = if upstream.has_login() {
        &[5, 2, 0x00, 0x02]
    } else {
        &[5, 1, 0x00]
    };
    stream.write_all(offered).await?;
    let mut chosen = [0; 2];
    stream.read_exact(&mut chosen).await?;
    if chosen[0] != 5 {
        return Err(failure("the proxy does not speak SOCKS5"));
    }
    match chosen[1] {
        0x00 => {}
        0x02 => {
            let (user, password) = (upstream.user.as_bytes(), upstream.password.as_bytes());
            let (Ok(user_length), Ok(password_length)) =
                (u8::try_from(user.len()), u8::try_from(password.len()))
            else {
                return Err(failure(
                    "the proxy's user name or password is too long for SOCKS5",
                ));
            };
            let mut login = vec![1, user_length];
            login.extend_from_slice(user);
            login.push(password_length);
            login.extend_from_slice(password);
            stream.write_all(&login).await?;
            let mut status = [0; 2];
            stream.read_exact(&mut status).await?;
            if status[1] != 0 {
                return Err(failure("the proxy refused the user name and password"));
            }
        }
        0xff => {
            return Err(failure(if upstream.has_login() {
                "the proxy accepts none of the ways to log in that were offered"
            } else {
                "the proxy asks for a user name and password"
            }));
        }
        other => {
            return Err(failure(format!(
                "the proxy asked for an unknown login ({other})"
            )));
        }
    }

    // CONNECT, with the site's host as a name (or as the address it already is).
    let mut request = vec![5, 1, 0];
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(address)) => {
            request.push(1);
            request.extend_from_slice(&address.octets());
        }
        Ok(std::net::IpAddr::V6(address)) => {
            request.push(4);
            request.extend_from_slice(&address.octets());
        }
        Err(_) => {
            let name = host.as_bytes();
            let Ok(length @ 1..) = u8::try_from(name.len()) else {
                return Err(failure("a host name SOCKS5 cannot carry"));
            };
            request.push(3);
            request.push(length);
            request.extend_from_slice(name);
        }
    }
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request).await?;

    let mut reply = [0; 4];
    stream.read_exact(&mut reply).await?;
    if reply[1] != 0 {
        return Err(failure(match reply[1] {
            0x02 => "the proxy's rules do not allow this connection".to_owned(),
            0x03 => "the proxy could not reach the network".to_owned(),
            0x04 => format!("the proxy could not reach {host}"),
            0x05 => format!("{host} refused the proxy's connection"),
            0x06 => format!("the proxy's connection to {host} timed out"),
            code => format!("the proxy could not connect ({code})"),
        }));
    }
    // The address the proxy bound, which nobody here needs: read past it.
    let skip = match reply[3] {
        1 => 4,
        4 => 16,
        3 => {
            let mut length = [0; 1];
            stream.read_exact(&mut length).await?;
            usize::from(length[0])
        }
        _ => return Err(failure("the proxy's answer could not be read")),
    };
    let mut rest = vec![0; skip + 2];
    stream.read_exact(&mut rest).await?;
    Ok(())
}

async fn http_open<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    upstream: &Configured,
    host: &str,
    port: u16,
) -> io::Result<()> {
    let authority = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut request = format!(
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: keep-alive\r\n"
    );
    if upstream.has_login() {
        let token = base64(format!("{}:{}", upstream.user, upstream.password).as_bytes());
        request.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await?;

    let (code, status_line) = http_reply(stream).await?;
    match code {
        200..=299 => Ok(()),
        407 => Err(failure(if upstream.has_login() {
            "the proxy refused the user name and password"
        } else {
            "the proxy asks for a user name and password"
        })),
        0 => Err(failure("the proxy does not speak HTTP")),
        _ => Err(failure(format!(
            "the proxy answered: {}",
            status_line.trim()
        ))),
    }
}

pub(crate) async fn http_reply<S: AsyncRead + Unpin>(stream: &mut S) -> io::Result<(u16, String)> {
    // The answer's head, read a byte at a time so that nothing of the tunnel after it is taken.
    let mut head = Vec::with_capacity(256);
    let mut byte = [0; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Err(failure("the proxy's answer could not be read"));
        }
        if stream.read(&mut byte).await? == 0 {
            return Err(failure("the proxy closed the connection"));
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head);
    let status_line = text.lines().next().unwrap_or("");
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(0);
    Ok((code, status_line.to_owned()))
}

/// TLS to the proxy, then CONNECT inside it.
async fn https_open(upstream: &Configured, host: &str, port: u16) -> io::Result<Stream> {
    let tcp = dial(upstream).await?;
    let mut tls = tls_connect(&upstream.host, tcp)
        .await
        .map_err(|error| failure(format!("the proxy's TLS failed ({error})")))?;
    http_open(&mut tls, upstream, host, port).await?;
    Ok(Box::pin(tls))
}

/// A TLS client stream to `server` over `stream`, checked against the public roots.
pub(crate) async fn tls_connect<S: AsyncRead + AsyncWrite + Unpin>(
    server: &str,
    stream: S,
) -> io::Result<TlsStream<S>> {
    static CONNECTOR: LazyLock<Option<TlsConnector>> = LazyLock::new(connector);
    let name = rustls::pki_types::ServerName::try_from(server.to_owned())
        .map_err(|_| failure(format!("{server} is not a name TLS can check")))?;
    CONNECTOR
        .as_ref()
        .ok_or_else(|| failure("TLS could not be set up"))?
        .connect(name, stream)
        .await
}

fn connector() -> Option<TlsConnector> {
    let roots: rustls::RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Some(TlsConnector::from(Arc::new(config)))
}

/// Standard base64, for Basic login.
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |index: usize| u32::from(chunk.get(index).copied().unwrap_or(0));
        let triple = byte(0) << 16 | byte(1) << 8 | byte(2);
        let letter = |shift: u32| char::from(TABLE[(triple >> shift) as usize & 63]);
        out.push(letter(18));
        out.push(letter(12));
        out.push(if chunk.len() > 1 { letter(6) } else { '=' });
        out.push(if chunk.len() > 2 { letter(0) } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
    }
}
