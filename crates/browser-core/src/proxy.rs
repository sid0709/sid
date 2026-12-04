use serde::{Deserialize, Serialize};

/// The protocol spoken to a proxy provider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyKind {
    #[default]
    Http,
    Https,
    Socks5,
}

impl ProxyKind {
    pub const ALL: [Self; 3] = [Self::Http, Self::Https, Self::Socks5];

    pub fn title(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::Https => "HTTPS",
            Self::Socks5 => "SOCKS5",
        }
    }
}

/// Where a profile's pages go out from, when it has a proxy. The password is not part of
/// this: it is kept in the system's credential store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    pub username: String,
}

impl ProxySettings {
    pub fn is_complete(&self) -> bool {
        !self.host.trim().is_empty() && self.port > 0
    }

    pub fn summary(&self) -> String {
        format!("{} {}:{}", self.kind.title(), self.host, self.port)
    }

    /// Reads a proxy as providers hand them out: `host:port`, `host:port:user:pass`,
    /// `user:pass:host:port`, `user:pass@host:port`, each with or without a scheme in
    /// front (`socks5://`, `http://`, `https://`). The kind is the scheme's, else `kind`.
    /// The second value is the password.
    pub fn parse(text: &str, kind: ProxyKind) -> Option<(Self, String)> {
        let mut rest = text.trim();
        let mut kind = kind;
        if let Some((scheme, after)) = rest.split_once("://") {
            kind = match scheme.to_lowercase().as_str() {
                "http" => ProxyKind::Http,
                "https" => ProxyKind::Https,
                "socks5" | "socks5h" | "socks" => ProxyKind::Socks5,
                _ => return None,
            };
            rest = after;
        }
        let rest = rest.trim_matches('/');
        let number = |text: &str| text.parse::<u16>().ok().filter(|port| *port > 0);
        let proxy = |host: &str, port: u16, username: String| Self {
            kind,
            host: host.to_owned(),
            port,
            username,
        };
        if let Some((login, address)) = rest.rsplit_once('@') {
            let address: Vec<&str> = address.split(':').filter(|part| !part.is_empty()).collect();
            let &[host, port] = address.as_slice() else {
                return None;
            };
            let (user, password) = login.split_once(':').unwrap_or((login, ""));
            return Some((
                proxy(host, number(port)?, percent_decoded(user)),
                percent_decoded(password),
            ));
        }
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() == 2
            && let Some(port) = number(parts[1])
        {
            return Some((proxy(parts[0], port, String::new()), String::new()));
        }
        if parts.len() >= 4
            && let Some(port) = number(parts[1])
        {
            return Some((
                proxy(parts[0], port, parts[2].to_owned()),
                parts[3..].join(":"),
            ));
        }
        if parts.len() == 4
            && let Some(port) = number(parts[3])
        {
            return Some((
                proxy(parts[2], port, parts[0].to_owned()),
                parts[1].to_owned(),
            ));
        }
        None
    }
}

/// `text` with its `%XX` escapes undone, or as it stands when one of them does not read.
fn percent_decoded(text: &str) -> String {
    fn decoded(text: &str) -> Option<String> {
        let mut bytes = text.bytes();
        let mut out = Vec::with_capacity(text.len());
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let high = char::from(bytes.next()?).to_digit(16)?;
                let low = char::from(bytes.next()?).to_digit(16)?;
                out.push(u8::try_from(high * 16 + low).ok()?);
            } else {
                out.push(byte);
            }
        }
        String::from_utf8(out).ok()
    }
    decoded(text).unwrap_or_else(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{ProxyKind, ProxySettings};

    fn read(text: &str) -> Option<(String, String, String)> {
        let (proxy, password) = ProxySettings::parse(text, ProxyKind::Http)?;
        Some((proxy.summary(), proxy.username, password))
    }

    fn found(summary: &str, user: &str, password: &str) -> Option<(String, String, String)> {
        Some((summary.into(), user.into(), password.into()))
    }

    #[test]
    fn every_way_providers_hand_a_proxy_out_is_read() {
        assert_eq!(
            read(" proxy.example:8000\n"),
            found("HTTP proxy.example:8000", "", "")
        );
        assert_eq!(
            read("proxy.example:8000:ann:pa:ss"),
            found("HTTP proxy.example:8000", "ann", "pa:ss")
        );
        assert_eq!(
            read("ann:secret:proxy.example:3128"),
            found("HTTP proxy.example:3128", "ann", "secret")
        );
        assert_eq!(
            read("socks5h://ann:p%40ss@proxy.example:1080/"),
            found("SOCKS5 proxy.example:1080", "ann", "p@ss")
        );
        assert_eq!(
            read("HTTPS://a@b:100%@proxy.example:443"),
            found("HTTPS proxy.example:443", "a@b", "100%")
        );
        for text in [
            "",
            "proxy.example",
            "proxy.example:0",
            "proxy.example:70000",
            "ftp://proxy.example:21",
            "ann@proxy.example",
            "proxy.example:80:ann",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_proxy_needs_a_host_and_a_port() {
        let mut proxy = ProxySettings::default();
        assert!(!proxy.is_complete());
        proxy.host = "  ".into();
        proxy.port = 80;
        assert!(!proxy.is_complete());
        proxy.host = "proxy.example".into();
        assert!(proxy.is_complete());
        let stored: ProxySettings = serde_json::from_str(r#"{"kind":"socks5"}"#).unwrap();
        assert_eq!(stored.kind, ProxyKind::Socks5);
    }
}
