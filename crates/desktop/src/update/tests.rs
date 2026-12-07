use super::*;

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn names_the_archive_for_each_platform() {
    assert_eq!(
        archive_name("macos", "aarch64").as_deref(),
        Some("SID-macos-arm64.zip")
    );
    assert_eq!(
        archive_name("windows", "x86_64").as_deref(),
        Some("SID-windows-x86_64.zip")
    );
    assert_eq!(
        archive_name("linux", "x86_64").as_deref(),
        Some("SID-linux-x86_64.tar.gz")
    );
    assert_eq!(archive_name("freebsd", "x86_64"), None);
}

#[test]
fn reads_checksums_in_text_and_binary_modes() {
    let sums =
        format!("{ABC_SHA256}  SID-linux-x86_64.tar.gz\n{ABC_SHA256} *SID-windows-x86_64.zip\n");
    assert_eq!(
        checksum_for(&sums, "SID-windows-x86_64.zip").unwrap(),
        ABC_SHA256
    );
    assert!(checksum_for(&sums, "SID-macos-arm64.zip").is_err());
}

#[test]
fn hashes_the_archive_bytes() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("abc");
    fs::write(&path, b"abc").expect("write fixture");
    assert_eq!(sha256_file(&path).unwrap(), ABC_SHA256);
}

#[test]
fn only_takes_assets_from_this_repository() {
    let release = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
        { "name": "SHA256SUMS", "browser_download_url":
            "https://github.com/sid0709/sid-releases/releases/download/v9.0.0/SHA256SUMS" },
    ]});
    let found = asset(&release, "SHA256SUMS").expect("release asset");
    assert!(found.url.starts_with(DOWNLOAD_PREFIX));
    // The source repository is private and publishes nothing the app may install.
    let source = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url":
            "https://github.com/sid0709/sid/releases/download/v9.0.0/SHA256SUMS" },
    ]});
    assert!(asset(&source, "SHA256SUMS").is_none());
    let foreign = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
    ]});
    assert!(asset(&foreign, "SHA256SUMS").is_none());
}

mod release_trust {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair as _},
    };

    use super::*;

    fn sums() -> String {
        format!("{ABC_SHA256}  SID-macos-arm64.zip\n")
    }

    /// A release key pair: the base64 public key a build would embed, and its signer.
    fn release_key() -> (String, Ed25519KeyPair) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key pair");
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).expect("a readable key pair");
        (STANDARD.encode(pair.public_key().as_ref()), pair)
    }

    #[test]
    fn a_signed_release_is_believed() {
        let (key, pair) = release_key();
        let signature = pair.sign(sums().as_bytes());
        let text = believe(sums().into_bytes(), Some(signature.as_ref()), Some(&key)).unwrap();
        assert_eq!(
            checksum_for(&text, "SID-macos-arm64.zip").unwrap(),
            ABC_SHA256
        );
    }

    /// The archive and its checksums come from one place, so whoever can replace one can replace
    /// the other: only the signature tells them apart from the real ones.
    #[test]
    fn checksums_swapped_after_signing_are_refused() {
        let (key, pair) = release_key();
        let signature = pair.sign(sums().as_bytes());
        let forged = format!("{}  SID-macos-arm64.zip\n", "0".repeat(64));
        let error = believe(forged.into_bytes(), Some(signature.as_ref()), Some(&key))
            .expect_err("forged checksums");
        assert!(error.contains("does not match"), "{error}");
    }

    #[test]
    fn a_release_without_a_signature_is_refused_when_the_build_has_a_key() {
        let (key, _) = release_key();
        let error = believe(sums().into_bytes(), None, Some(&key)).expect_err("no signature");
        assert!(error.contains("no signature"), "{error}");
    }

    #[test]
    fn a_damaged_signature_file_is_refused_with_a_reason() {
        let (key, _) = release_key();
        let error = believe(sums().into_bytes(), Some(b"short"), Some(&key))
            .expect_err("a damaged signature");
        assert!(error.contains("damaged"), "{error}");
    }

    #[test]
    fn a_build_without_a_key_takes_the_checksums_as_before() {
        assert_eq!(believe(sums().into_bytes(), None, None).unwrap(), sums());
    }

    #[test]
    fn checksums_that_are_not_text_are_refused_even_when_signed() {
        let (key, pair) = release_key();
        let bytes = vec![0xff, 0xfe, b'\n'];
        let signature = pair.sign(&bytes);
        assert!(believe(bytes, Some(signature.as_ref()), Some(&key)).is_err());
    }

    #[test]
    fn the_signature_is_one_of_the_releases_own_assets() {
        let release = serde_json::json!({ "assets": [
            { "name": "SHA256SUMS.sig", "browser_download_url": "https://example.com/SHA256SUMS.sig" },
        ]});
        assert!(asset(&release, signature::SIGNATURE_ASSET).is_none());
        let release = serde_json::json!({ "assets": [
            { "name": "SHA256SUMS.sig", "browser_download_url":
                "https://github.com/sid0709/sid-releases/releases/download/v9.0.0/SHA256SUMS.sig" },
        ]});
        assert!(asset(&release, signature::SIGNATURE_ASSET).is_some());
    }
}

/// The download of the checksums and their signature, over a real HTTP exchange on the loopback.
mod signed_download {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair as _},
    };

    use super::*;

    const SUMS: &str =
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  SID-macos-arm64.zip\n";

    /// A server on this computer that answers a request for one of `files` with its bytes and any
    /// other with 404. It runs until the test program ends. Returns its address.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut chunk = [0; 1024];
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
                        _ => break,
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let (status, body) = match files.iter().find(|(name, _)| path == format!("/{name}"))
                {
                    Some((_, body)) => ("200 OK", body.clone()),
                    None => ("404 Not Found", Vec::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    /// An agent that does not look at the environment for a proxy.
    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into()
    }

    /// The release as GitHub would list it, with the signature among its assets or not.
    fn package(base: &str, with_signature: bool) -> Package {
        let asset = |name: &str| Asset {
            name: name.into(),
            url: format!("{base}/{name}"),
        };
        Package {
            archive: asset("SID-macos-arm64.zip"),
            checksums: asset("SHA256SUMS"),
            signature: with_signature.then(|| asset("SHA256SUMS.sig")),
            installed: PathBuf::from("/Applications/SID.app"),
            executable: PathBuf::from("Contents/MacOS/SID"),
        }
    }

    fn release_key() -> (String, Ed25519KeyPair) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key pair");
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).expect("a readable key pair");
        (STANDARD.encode(pair.public_key().as_ref()), pair)
    }

    #[test]
    fn a_release_signed_by_the_release_key_is_believed() {
        let (key, pair) = release_key();
        let signature = pair.sign(SUMS.as_bytes()).as_ref().to_vec();
        let base = serve(vec![
            ("SHA256SUMS", SUMS.as_bytes().to_vec()),
            ("SHA256SUMS.sig", signature),
        ]);
        let sums = signed_checksums(&agent(), &package(&base, true), Some(&key)).unwrap();
        assert_eq!(sums, SUMS);
    }

    #[test]
    fn a_signature_from_another_key_is_refused_once_downloaded() {
        let (key, _) = release_key();
        let (_, stranger) = release_key();
        let base = serve(vec![
            ("SHA256SUMS", SUMS.as_bytes().to_vec()),
            (
                "SHA256SUMS.sig",
                stranger.sign(SUMS.as_bytes()).as_ref().to_vec(),
            ),
        ]);
        let error = signed_checksums(&agent(), &package(&base, true), Some(&key)).unwrap_err();
        assert!(error.contains("does not match"), "{error}");
    }

    #[test]
    fn checksums_changed_on_the_server_are_refused() {
        let (key, pair) = release_key();
        let signature = pair.sign(SUMS.as_bytes()).as_ref().to_vec();
        let forged = SUMS.replace("ba78", "0000");
        let base = serve(vec![
            ("SHA256SUMS", forged.into_bytes()),
            ("SHA256SUMS.sig", signature),
        ]);
        let error = signed_checksums(&agent(), &package(&base, true), Some(&key)).unwrap_err();
        assert!(error.contains("does not match"), "{error}");
    }

    #[test]
    fn a_release_that_lists_no_signature_is_refused_when_a_key_is_built_in() {
        let (key, _) = release_key();
        let base = serve(vec![("SHA256SUMS", SUMS.as_bytes().to_vec())]);
        let error = signed_checksums(&agent(), &package(&base, false), Some(&key)).unwrap_err();
        assert!(error.contains("no signature"), "{error}");
    }

    #[test]
    fn a_listed_signature_that_cannot_be_downloaded_is_refused() {
        let (key, _) = release_key();
        let base = serve(vec![("SHA256SUMS", SUMS.as_bytes().to_vec())]);
        let error = signed_checksums(&agent(), &package(&base, true), Some(&key)).unwrap_err();
        assert!(
            error.contains("Could not download the Sid release signature"),
            "{error}"
        );
    }

    #[test]
    fn a_signature_file_that_is_far_too_large_is_not_read() {
        let (key, _) = release_key();
        let base = serve(vec![
            ("SHA256SUMS", SUMS.as_bytes().to_vec()),
            ("SHA256SUMS.sig", vec![7; 100_000]),
        ]);
        let error = signed_checksums(&agent(), &package(&base, true), Some(&key)).unwrap_err();
        assert!(error.contains("could not be read"), "{error}");
    }

    #[test]
    fn a_build_without_a_key_needs_no_signature() {
        let base = serve(vec![("SHA256SUMS", SUMS.as_bytes().to_vec())]);
        let sums = signed_checksums(&agent(), &package(&base, false), None).unwrap();
        assert_eq!(sums, SUMS);
    }
}

/// The downloads go out the way the window's pages do, which is by the agent of its route
/// (`AppRoute::agent`): that follows no redirect, and GitHub answers a release file with one.
mod routed {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use crate::app::proxy::AppRoute;

    use super::*;

    const ARCHIVE: &[u8] = b"the bytes of the archive";

    /// A server on this computer where `/release/<name>` answers with a redirect to
    /// `/storage/<name>`, as a release's address does, and `/storage/<name>` has the bytes. Any
    /// other address is 404. Returns its address.
    fn serve() -> String {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut chunk = [0; 1024];
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
                        _ => break,
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let answer = if let Some(name) = path.strip_prefix("/release/") {
                    format!(
                        "HTTP/1.1 302 Found\r\nLocation: /storage/{name}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                } else if path.starts_with("/storage/") {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        ARCHIVE.len()
                    )
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_owned()
                };
                let _ = stream.write_all(answer.as_bytes());
                if path.starts_with("/storage/") {
                    let _ = stream.write_all(ARCHIVE);
                }
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    /// The agent of a direct route, or None when this computer's environment sends requests
    /// through a proxy, which would not reach a server that is only on the loopback.
    fn direct() -> Option<ureq::Agent> {
        let agent = AppRoute::Direct.agent(Duration::from_secs(10)).unwrap();
        if agent.config().proxy().is_some() {
            eprintln!("skipped: the environment names a proxy");
            return None;
        }
        Some(agent)
    }

    #[test]
    fn the_agent_of_a_route_follows_no_redirect_so_the_request_asks_for_them() {
        let Some(agent) = direct() else { return };
        assert_eq!(agent.config().max_redirects(), 0);
        let base = serve();
        // Without the setting of the request, a release's address answers with the redirect
        // itself, which is no file: saved as the archive it would only fail the checksum.
        let plain = agent
            .get(&format!("{base}/release/archive"))
            .call()
            .expect("a redirect that is not followed is an answer");
        assert_eq!(plain.status().as_u16(), 302);
        // With it, the file behind the redirect arrives.
        let mut response = get(&agent, &format!("{base}/release/archive"), None)
            .call()
            .expect("the redirect is followed");
        assert_eq!(
            response.body_mut().read_to_vec().unwrap(),
            ARCHIVE,
            "the bytes of the file behind the redirect"
        );
    }

    #[test]
    fn a_download_over_a_routes_agent_follows_the_redirect_to_the_file() {
        let Some(agent) = direct() else { return };
        let base = serve();
        let folder = tempfile::tempdir().expect("temporary folder");
        let path = folder.path().join("SID-macos-arm64.zip");
        download_to(
            &agent,
            &format!("{base}/release/SID-macos-arm64.zip"),
            &path,
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), ARCHIVE);
        // An address that is not there is still an error, not an empty file.
        let error = download_to(&agent, &format!("{base}/nothing"), &path).unwrap_err();
        assert!(
            error.contains("Could not download the Sid update"),
            "{error}"
        );
    }

    #[test]
    fn the_small_files_of_a_release_follow_the_redirect_too() {
        let Some(agent) = direct() else { return };
        let base = serve();
        let bytes = read_bytes(
            &agent,
            &format!("{base}/release/SHA256SUMS"),
            MAX_TEXT_BYTES,
            "Sid release checksums",
        )
        .unwrap();
        assert_eq!(bytes, ARCHIVE);
    }

    /// The request still goes to the relay by name: the setting that follows redirects is made
    /// for the request alone and does not drop the agent's proxy.
    #[test]
    fn a_request_over_a_relay_route_still_goes_to_the_relay_by_name() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let relay = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            let mut greeting = [0; 2];
            client.read_exact(&mut greeting).unwrap();
            let mut methods = vec![0; usize::from(greeting[1])];
            client.read_exact(&mut methods).unwrap();
            client.write_all(&[5, 0]).unwrap();
            let mut request = [0; 5];
            client.read_exact(&mut request).unwrap();
            let mut name = vec![0; usize::from(request[4])];
            client.read_exact(&mut name).unwrap();
            let mut port = [0; 2];
            client.read_exact(&mut port).unwrap();
            // Refused: the test never leaves this computer.
            client.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            (
                request[3],
                String::from_utf8(name).unwrap(),
                u16::from_be_bytes(port),
            )
        });
        let agent = AppRoute::Relay(port).agent(Duration::from_secs(5)).unwrap();
        let folder = tempfile::tempdir().expect("temporary folder");
        let path = folder.path().join("archive");
        let error = download_to(
            &agent,
            "https://github.com/sid0709/sid-releases/releases/download/v9.0.0/archive",
            &path,
        )
        .unwrap_err();
        assert!(
            error.contains("Could not download the Sid update"),
            "{error}"
        );
        let (kind, name, port) = relay.join().unwrap();
        assert_eq!(kind, 3, "the address goes as a name");
        assert_eq!(name, "github.com");
        assert_eq!(port, 443);
    }

    #[test]
    fn a_closed_route_has_no_agent_so_nothing_is_sent() {
        assert!(AppRoute::Closed.agent(Duration::from_secs(5)).is_err());
    }
}
