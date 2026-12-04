//! The relay from Chromium's side, against providers that run on the loopback.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread,
    time::Duration,
};

use proxy_relay::{Kind, Upstream};

/// A provider that serves each connection with `serve`, then echoes what comes through.
fn provider(serve: fn(&mut TcpStream) -> bool) -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let mut stream = stream;
                if !serve(&mut stream) {
                    return;
                }
                let mut chunk = [0; 512];
                while let Ok(count @ 1..) = stream.read(&mut chunk) {
                    if stream.write_all(&chunk[..count]).is_err() {
                        break;
                    }
                }
            });
        }
    });
    port
}

fn http_provider(stream: &mut TcpStream) -> bool {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).unwrap_or(0) == 0 {
            return false;
        }
        head.push(byte[0]);
        // A TLS hello: a plain HTTP proxy answers that it cannot read it, and closes.
        if head == [0x16] {
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            return false;
        }
    }
    let head = String::from_utf8(head).unwrap();
    let allowed = head.starts_with("CONNECT example.test:80 HTTP/1.1\r\n")
        && head.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n");
    let answer: &[u8] = if allowed {
        b"HTTP/1.1 200 Connection established\r\n\r\n"
    } else {
        b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n"
    };
    stream.write_all(answer).is_ok() && allowed
}

fn socks_provider(stream: &mut TcpStream) -> bool {
    let read = |stream: &mut TcpStream, count: usize| {
        let mut bytes = vec![0; count];
        stream.read_exact(&mut bytes).map(|()| bytes).unwrap()
    };
    let greeting = read(stream, 2);
    let methods = read(stream, usize::from(greeting[1]));
    assert!(methods.contains(&2), "the login is offered");
    stream.write_all(&[5, 2]).unwrap();
    let start = read(stream, 2);
    let user = read(stream, usize::from(start[1]));
    let length = read(stream, 1)[0];
    let password = read(stream, usize::from(length));
    let allowed = user == b"user" && password == b"pass";
    stream.write_all(&[1, u8::from(!allowed)]).unwrap();
    if !allowed {
        return false;
    }
    let request = read(stream, 5);
    assert_eq!(&request[..4], &[5, 1, 0, 3], "the site goes by name");
    let name = read(stream, usize::from(request[4]));
    assert_eq!(name, b"example.test");
    assert_eq!(read(stream, 2), [0, 80]);
    stream.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).is_ok()
}

/// Chromium's side: asks the relay for `example.test:80` and returns its reply code.
fn ask(port: u16, command: u8) -> (u8, TcpStream) {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(&[5, 1, 0]).unwrap();
    let mut chosen = [0; 2];
    stream.read_exact(&mut chosen).unwrap();
    assert_eq!(chosen, [5, 0]);
    let mut request = vec![5, command, 0, 3, 12];
    request.extend_from_slice(b"example.test");
    request.extend_from_slice(&80_u16.to_be_bytes());
    stream.write_all(&request).unwrap();
    let mut reply = [0; 10];
    stream.read_exact(&mut reply).unwrap();
    (reply[1], stream)
}

fn echoes(mut stream: TcpStream) {
    stream.write_all(b"ping").unwrap();
    let mut answer = [0; 4];
    stream.read_exact(&mut answer).unwrap();
    assert_eq!(&answer, b"ping");
}

#[test]
fn connections_go_through_each_kind_of_provider_with_its_login() {
    let http = provider(http_provider);
    let socks = provider(socks_provider);
    for (profile, kind, port) in [
        ("http", Kind::Http, http),
        ("socks", Kind::Socks5, socks),
        // An "HTTPS" proxy that speaks plain HTTP on its port still works.
        ("https", Kind::Https, http),
    ] {
        let upstream = Upstream::new(kind, "127.0.0.1", port, "user", "pass");
        let relay = proxy_relay::start(profile, upstream).unwrap();
        let (code, stream) = ask(relay, 1);
        assert_eq!(code, 0, "{profile}");
        echoes(stream);
        proxy_relay::stop(profile);
    }
}

#[test]
fn a_changed_proxy_keeps_the_port_and_a_refused_one_never_goes_direct() {
    let http = provider(http_provider);
    let right = Upstream::new(Kind::Http, "127.0.0.1", http, "user", "pass");
    let port = proxy_relay::start("changed", right).unwrap();
    assert_eq!(ask(port, 1).0, 0);

    let wrong = Upstream::new(Kind::Http, "127.0.0.1", http, "user", "wrong");
    assert_eq!(proxy_relay::start("changed", wrong).unwrap(), port);
    assert_eq!(ask(port, 1).0, 5);
    // UDP never leaves: only CONNECT is carried.
    assert_eq!(ask(port, 3).0, 7);

    proxy_relay::stop("changed");
    let stopped = (0..100).any(|_| {
        thread::sleep(Duration::from_millis(20));
        TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err()
    });
    assert!(stopped);
}

#[test]
fn a_check_says_why_a_proxy_fails() {
    let closed = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let upstream = Upstream::new(Kind::Http, "127.0.0.1", closed, "", "");
    let error = proxy_relay::check(upstream, Duration::from_secs(5)).unwrap_err();
    assert!(
        error.starts_with(&format!("could not reach the proxy 127.0.0.1:{closed}")),
        "{error}"
    );
}
