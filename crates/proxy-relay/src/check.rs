//! The address sites see through a proxy, and where it is: asked of an address information service
//! through the proxy itself, as a page's request would go. ipinfo.io first, ip-api.com when it does
//! not answer.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{
    relay,
    upstream::{self, Upstream},
};

/// What sites see through a proxy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exit {
    pub ip: String,
    /// Two letters, as `US`.
    pub country: String,
    pub city: String,
    pub region: String,
    /// An IANA time zone, as `America/New_York`.
    pub timezone: String,
    pub latitude: f64,
    pub longitude: f64,
    pub org: String,
    /// How long the answer took, in milliseconds.
    pub ms: u64,
    pub source: String,
}

/// Asks through the proxy what sites see, waiting at most `limit` for the answer. The error is in
/// words, without a capital or a period. Blocks the calling thread: never call it on the UI thread.
pub fn check(upstream: Upstream, limit: Duration) -> Result<Exit, String> {
    let limit = limit.max(Duration::from_secs(1));
    let (sender, receiver) = std::sync::mpsc::channel();
    relay::runtime()
        .map_err(|_| "the check failed".to_owned())?
        .spawn(async move {
            let found = tokio::time::timeout(limit, exit(&upstream))
                .await
                .unwrap_or_else(|_| Err(too_long()));
            let _ = sender.send(found);
        });
    receiver
        .recv_timeout(limit + Duration::from_secs(5))
        .unwrap_or_else(|_| Err(too_long()))
}

fn too_long() -> String {
    "the proxy took too long to answer".to_owned()
}

async fn exit(upstream: &Upstream) -> Result<Exit, String> {
    let started = Instant::now();
    let mut found = match ipinfo(upstream).await {
        Ok(found) => found,
        Err(first) => ip_api(upstream).await.map_err(|_| first)?,
    };
    found.ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(found)
}

async fn ipinfo(upstream: &Upstream) -> Result<Exit, String> {
    let stream = upstream::connect(upstream, "ipinfo.io", 443)
        .await
        .map_err(|error| error.to_string())?;
    let mut tls = upstream::tls_connect("ipinfo.io", stream)
        .await
        .map_err(|error| format!("the address check's TLS failed ({error})"))?;
    ipinfo_answer(&get(&mut tls, "ipinfo.io", "/json").await?)
}

fn ipinfo_answer(body: &[u8]) -> Result<Exit, String> {
    let answer = read(body)?;
    let (latitude, longitude) = answer["loc"]
        .as_str()
        .and_then(|loc| loc.split_once(','))
        .and_then(|(lat, lon)| {
            Some((
                lat.trim().parse::<f64>().ok()?,
                lon.trim().parse::<f64>().ok()?,
            ))
        })
        .unwrap_or_default();
    let found = Exit {
        ip: field(&answer, "ip"),
        country: field(&answer, "country"),
        city: field(&answer, "city"),
        region: field(&answer, "region"),
        timezone: field(&answer, "timezone"),
        latitude,
        longitude,
        org: field(&answer, "org"),
        ms: 0,
        source: "ipinfo.io".into(),
    };
    addressed(found)
}

async fn ip_api(upstream: &Upstream) -> Result<Exit, String> {
    let mut stream = upstream::connect(upstream, "ip-api.com", 80)
        .await
        .map_err(|error| error.to_string())?;
    let path =
        "/json/?fields=status,message,countryCode,regionName,city,lat,lon,timezone,isp,query";
    ip_api_answer(&get(&mut stream, "ip-api.com", path).await?)
}

fn ip_api_answer(body: &[u8]) -> Result<Exit, String> {
    let answer = read(body)?;
    if answer["status"] != "success" {
        return Err(format!(
            "the address check failed ({})",
            answer["message"].as_str().unwrap_or("no reason given")
        ));
    }
    addressed(Exit {
        ip: field(&answer, "query"),
        country: field(&answer, "countryCode"),
        city: field(&answer, "city"),
        region: field(&answer, "regionName"),
        timezone: field(&answer, "timezone"),
        latitude: answer["lat"].as_f64().unwrap_or_default(),
        longitude: answer["lon"].as_f64().unwrap_or_default(),
        org: field(&answer, "isp"),
        ms: 0,
        source: "ip-api.com".into(),
    })
}

fn read(body: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(body)
        .map_err(|_| "the address check answered something unreadable".to_owned())
}

fn field(answer: &Value, name: &str) -> String {
    answer[name].as_str().unwrap_or_default().to_owned()
}

fn addressed(found: Exit) -> Result<Exit, String> {
    if found.ip.is_empty() {
        return Err("the address check gave no address".into());
    }
    Ok(found)
}

/// A GET whose answer is read to its end (the connection closes after it), and its body.
async fn get<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    host: &str,
    path: &str,
) -> Result<Vec<u8>, String> {
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nAccept: application/json\r\nUser-Agent: Sid\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    let mut answer = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        match stream.read(&mut chunk).await {
            Ok(0) => break,
            Ok(count) => {
                answer.extend_from_slice(&chunk[..count]);
                if answer.len() > 256 * 1024 {
                    return Err("the address check's answer was too long".into());
                }
            }
            // A server that closes without TLS's goodbye has still sent its whole answer.
            Err(_) if !answer.is_empty() => break,
            Err(error) => return Err(error.to_string()),
        }
    }
    body(&answer)
}

fn body(answer: &[u8]) -> Result<Vec<u8>, String> {
    let split = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("the address check's answer was cut short")?;
    let head = String::from_utf8_lossy(&answer[..split]).to_ascii_lowercase();
    let body = &answer[split + 4..];
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    if status != "200" {
        return Err(format!("the address check answered {status}"));
    }
    if head
        .lines()
        .any(|line| line.starts_with("transfer-encoding:") && line.contains("chunked"))
    {
        return Ok(dechunk(body));
    }
    Ok(body.to_vec())
}

/// A chunked body joined back together.
fn dechunk(mut body: &[u8]) -> Vec<u8> {
    let mut joined = Vec::new();
    while let Some(end) = body.windows(2).position(|window| window == b"\r\n") {
        let size = String::from_utf8_lossy(&body[..end]);
        let size =
            usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        let start = end + 2;
        let Some(piece) = body.get(start..start.saturating_add(size)) else {
            joined.extend_from_slice(&body[start..]);
            break;
        };
        joined.extend_from_slice(piece);
        body = &body[(start + size + 2).min(body.len())..];
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::{body, dechunk, ip_api_answer, ipinfo_answer};

    #[test]
    fn dechunk_joins_the_pieces() {
        assert_eq!(
            dechunk(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n"),
            b"Wikipedia".to_vec()
        );
    }

    #[test]
    fn answers_of_both_services_are_read() {
        let page = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n\
            {\"ip\":\"203.0.113.7\",\"country\":\"DE\",\"city\":\"Berlin\",\"loc\":\"52.52,13.40\"}";
        let exit = ipinfo_answer(&body(page).unwrap()).unwrap();
        assert_eq!(
            (exit.ip.as_str(), exit.country.as_str()),
            ("203.0.113.7", "DE")
        );
        assert_eq!((exit.latitude, exit.longitude), (52.52, 13.40));

        let exit = ip_api_answer(
            br#"{"status":"success","query":"198.51.100.2","countryCode":"US","lat":40.7,"isp":"Net"}"#,
        )
        .unwrap();
        assert_eq!(
            (exit.ip.as_str(), exit.org.as_str()),
            ("198.51.100.2", "Net")
        );
        assert!(ip_api_answer(br#"{"status":"fail","message":"reserved range"}"#).is_err());
        assert!(body(b"HTTP/1.1 429 Too Many Requests\r\n\r\n").is_err());
    }
}
