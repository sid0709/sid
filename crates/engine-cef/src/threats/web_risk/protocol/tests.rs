use std::{
    io::{Cursor, Read},
    sync::{Arc, Mutex},
};

use ureq::{
    Error,
    unversioned::{
        resolver::DefaultResolver,
        transport::{Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, Transport},
    },
};

use super::*;

#[test]
fn explicit_profile_routes_keep_both_web_risk_requests_on_the_proxy() {
    let key = Zeroizing::new(format!("test-{}", std::process::id()));
    let mut client = Client::new(key);
    for route in [ProxyRoute::Relay(1234), ProxyRoute::Protection(5678)] {
        client.set_route(route);
        for agent in [&client.diff, &client.lookup] {
            let proxy = agent.config().proxy().unwrap();
            assert_eq!(proxy.uri().scheme_str(), Some("socks5h"));
            assert_eq!(proxy.host(), "127.0.0.1");
            assert_eq!(
                proxy.port(),
                match route {
                    ProxyRoute::Relay(port) | ProxyRoute::Protection(port) => port,
                    _ => unreachable!(),
                }
            );
        }
    }
    client.set_route(ProxyRoute::Pending);
    assert!(matches!(
        client.update(ThreatType::Malware, ""),
        Err(Problem::Network)
    ));
}

#[test]
fn raw_diff_removes_sorted_indices_and_checks_the_result() {
    fn hash(prefixes: &[Box<[u8]>]) -> String {
        STANDARD.encode(digest(prefixes).as_ref())
    }
    let a = Box::<[u8]>::from([0, 0, 0, 1]);
    let b = Box::<[u8]>::from([0, 0, 0, 2, 1]);
    let c = Box::<[u8]>::from([0, 0, 0, 3]);
    let current = List {
        version_token: "AQ==".into(),
        prefixes: vec![a, c.clone()],
        ..List::default()
    };
    let data = serde_json::json!({
        "responseType":"DIFF",
        "removals": {"rawIndices":{"indices":[0]}},
        "additions":{"rawHashes":[{"prefixSize":5,"rawHashes":STANDARD.encode(&b)}]},
        "newVersionToken":"Ag==",
        "checksum":{"sha256":hash(&[b.clone(),c.clone()])},
        "recommendedNextDiff":"1970-01-01T02:00:00.000Z",
        "minimumWaitDuration":"7000.25s"
    });
    let diff: Diff = serde_json::from_value(data.clone()).unwrap();
    let result = diff.apply(&current, 1_000).unwrap();
    assert_eq!(result.version_token, "Ag==");
    assert_eq!(result.recommended_next_diff, 8_001);
    assert_eq!(result.minimum_next_diff, 8_001);
    assert_eq!(result.prefixes, [b, c]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-list.json");
    write(&path, &result).unwrap();
    let kept = read(&path).unwrap();
    assert_eq!(kept.prefixes, result.prefixes);
    assert_eq!(kept.minimum_next_diff, 8_001);

    let wrong = Diff {
        checksum: Checksum {
            sha256: STANDARD.encode([0; 32]),
        },
        ..serde_json::from_value(data).unwrap()
    };
    assert_eq!(wrong.apply(&current, 1_000).err(), Some(Problem::Checksum));
}

#[derive(Debug)]
struct FakeServer {
    request: Arc<Mutex<Vec<u8>>>,
    response: Vec<u8>,
}

impl Connector for FakeServer {
    type Out = Stream;

    fn connect(
        &self,
        _details: &ConnectionDetails,
        _chained: Option<()>,
    ) -> Result<Option<Stream>, Error> {
        Ok(Some(Stream {
            buffers: LazyBuffers::new(4096, 4096),
            request: self.request.clone(),
            response: Cursor::new(self.response.clone()),
        }))
    }
}

#[derive(Debug)]
struct Stream {
    buffers: LazyBuffers,
    request: Arc<Mutex<Vec<u8>>>,
    response: Cursor<Vec<u8>>,
}

impl Transport for Stream {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, _timeout: NextTimeout) -> Result<(), Error> {
        self.request
            .lock()
            .unwrap()
            .extend_from_slice(&self.buffers.output()[..amount]);
        Ok(())
    }

    fn await_input(&mut self, _timeout: NextTimeout) -> Result<bool, Error> {
        let read = self.response.read(self.buffers.input_append_buf())?;
        self.buffers.input_appended(read);
        Ok(read > 0)
    }

    fn is_open(&mut self) -> bool {
        self.response.position() < self.response.get_ref().len() as u64
    }
}

fn fake_lookup(key: Zeroizing<String>, response: String) -> (Client, Arc<Mutex<Vec<u8>>>) {
    let base = Url::parse("http://127.0.0.1").unwrap();
    let mut client = Client::at(key, base);
    let request = Arc::new(Mutex::new(Vec::new()));
    let config = agent_config(ProxyRoute::Direct, Duration::from_secs(2));
    client.lookup = ureq::Agent::with_parts(
        config,
        FakeServer {
            request: request.clone(),
            response: response.into_bytes(),
        },
        DefaultResolver::default(),
    );
    (client, request)
}

#[test]
fn lookup_sends_four_prefix_bytes_and_keeps_the_key_out_of_the_url() {
    let test_key = Zeroizing::new(format!("test-{}", std::process::id()));
    let full = [0xFB; 32];
    let prefix = &full[..4];
    let encoded = URL_SAFE.encode(prefix);
    let body = serde_json::json!({
        "threats": [{"threatTypes":["MALWARE"],"hash":URL_SAFE.encode(full),"expireTime":"2030-01-01T00:00:00Z"}],
        "negativeExpireTime":"2030-01-01T01:00:00Z",
        "minimumWaitDuration":"4.25s"
    }).to_string();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let (client, request) = fake_lookup(test_key.clone(), response);

    let results = client.search(ThreatType::Malware, prefix).unwrap();
    assert_eq!(results.minimum_wait, 5);
    assert_eq!(results.hits[0].0, full);
    assert!(results.negative_expires > results.hits[0].1);
    let bytes = request.lock().unwrap();
    let head = std::str::from_utf8(&bytes).unwrap();
    let url = head.lines().next().unwrap();
    assert!(url.starts_with("GET /v1/hashes:search?threatTypes=MALWARE&hashPrefix="));
    assert!(url.contains(encoded.trim_end_matches('=')));
    assert!(!url.contains(test_key.as_str()));
    assert!(
        head.to_lowercase()
            .contains(&format!("x-goog-api-key: {}", test_key.as_str()))
    );
}

#[test]
fn redirect_cannot_send_the_key_to_a_second_origin() {
    let key = Zeroizing::new(format!("test-{}", std::process::id()));
    let (client, request) = fake_lookup(
        key,
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9099/redirect-target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
    );
    assert!(matches!(
        client.search(ThreatType::Malware, &[1; 4]),
        Err(Problem::Network)
    ));
    let bytes = request.lock().unwrap();
    let head = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(
        head.lines().filter(|line| line.starts_with("GET ")).count(),
        1
    );
    assert!(!head.contains("redirect-target"));
}
