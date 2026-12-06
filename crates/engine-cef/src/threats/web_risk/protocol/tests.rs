use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    thread,
};

use super::*;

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
        "recommendedNextDiff":"1970-01-01T02:00:00.000Z"
    });
    let diff: Diff = serde_json::from_value(data.clone()).unwrap();
    let result = diff.apply(&current, 1_000).unwrap();
    assert_eq!(result.version_token, "Ag==");
    assert_eq!(result.recommended_next_diff, 7_200);
    assert_eq!(result.prefixes, [b, c]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-list.json");
    write(&path, &result).unwrap();
    assert_eq!(read(&path).unwrap().prefixes, result.prefixes);

    let wrong = Diff {
        checksum: Checksum {
            sha256: STANDARD.encode([0; 32]),
        },
        ..serde_json::from_value(data).unwrap()
    };
    assert_eq!(wrong.apply(&current, 1_000).err(), Some(Problem::Checksum));
}

#[test]
fn lookup_sends_four_prefix_bytes_and_keeps_the_key_out_of_the_url() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let test_key = Zeroizing::new(format!("test-{}", std::process::id()));
    let client = Client::at(test_key.clone(), base);
    let full = [0xFB; 32];
    let prefix = &full[..4];
    let encoded = URL_SAFE.encode(prefix);
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = BufReader::new(&mut stream);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(request.read_line(&mut head).unwrap(), 0);
        }
        let url = head.lines().next().unwrap();
        assert!(url.starts_with("GET /v1/hashes:search?threatTypes=MALWARE&hashPrefix="));
        assert!(url.contains(encoded.trim_end_matches('=')));
        assert!(!url.contains(test_key.as_str()));
        assert!(
            head.to_lowercase()
                .contains(&format!("x-goog-api-key: {}", test_key.as_str()))
        );
        let body = serde_json::json!({
            "threats": [{"threatTypes":["MALWARE"],"hash":URL_SAFE.encode(full),"expireTime":"2030-01-01T00:00:00Z"}],
            "negativeExpireTime":"2030-01-01T01:00:00Z"
        }).to_string();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    let results = client.search(ThreatType::Malware, prefix).unwrap();
    assert_eq!(results.hits[0].0, full);
    assert!(results.negative_expires > results.hits[0].1);
    server.join().unwrap();
}
