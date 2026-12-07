//! The settings Tor is started with for one window of Sid.
//!
//! Tor is a client only, on loopback ports Sid picks, with a private data folder. Its control port
//! takes the cookie in that folder, so only a program that can read the folder may control it.
//! `SafeSocks` makes Tor refuse a request that hands it an address it would have to look up
//! itself, which is how a program leaks a name; Sid's pages hand it names only.

use std::{
    io,
    net::{Ipv4Addr, TcpListener},
    path::Path,
};

/// What goes into the file.
#[derive(Clone, Copy, Debug)]
pub struct Settings<'a> {
    /// Tor's own folder: its cached directory information and its control cookie.
    pub data_dir: &'a Path,
    pub socks_port: u16,
    pub control_port: u16,
    /// Tor exits if the process with this number does.
    pub owner_pid: u32,
    /// Where a copy of Tor that came with geoip files has them.
    pub geoip: Option<&'a Path>,
    pub geoip6: Option<&'a Path>,
}

/// The name of the cookie file in the data folder.
pub const COOKIE_FILE: &str = "control_auth_cookie";

/// A path as a value of the file: in quotes, with `\` and `"` escaped.
pub fn quote(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '\\' | '"' => {
                quoted.push('\\');
                quoted.push(character);
            }
            // Tor reads these escapes in a quoted value; a raw line break would end the line.
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// The file.
pub fn render(settings: &Settings<'_>) -> String {
    let mut lines = vec![
        "# Written by Sid for one window. Tor is a client here: it relays for nobody.".to_owned(),
        format!("DataDirectory {}", quote(settings.data_dir)),
        "ClientOnly 1".to_owned(),
        format!("SocksPort 127.0.0.1:{}", settings.socks_port),
        // Refuses a request that gives Tor an address to look up (a program resolving names
        // itself), and the old SOCKS4 that cannot carry a name at all.
        "SafeSocks 1".to_owned(),
        "WarnUnsafeSocks 1".to_owned(),
        format!("ControlPort 127.0.0.1:{}", settings.control_port),
        "CookieAuthentication 1".to_owned(),
        format!(
            "CookieAuthFile {}",
            quote(&settings.data_dir.join(COOKIE_FILE))
        ),
        format!("__OwningControllerProcess {}", settings.owner_pid),
        "AvoidDiskWrites 1".to_owned(),
        "Log notice stdout".to_owned(),
    ];
    if let Some(path) = settings.geoip {
        lines.push(format!("GeoIPFile {}", quote(path)));
    }
    if let Some(path) = settings.geoip6 {
        lines.push(format!("GeoIPv6File {}", quote(path)));
    }
    lines.join("\n") + "\n"
}

/// Two free loopback ports, which differ: the SOCKS port and the control port.
pub fn pick_ports() -> io::Result<(u16, u16)> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let second = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok((first.local_addr()?.port(), second.local_addr()?.port()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn settings<'a>(data: &'a Path) -> Settings<'a> {
        Settings {
            data_dir: data,
            socks_port: 41233,
            control_port: 41234,
            owner_pid: 4242,
            geoip: None,
            geoip6: None,
        }
    }

    #[test]
    fn the_file_makes_a_client_on_loopback_that_exits_with_sid() {
        let data = PathBuf::from("/tmp/sid/tor-data");
        let text = render(&settings(&data));
        for line in [
            "DataDirectory \"/tmp/sid/tor-data\"",
            "ClientOnly 1",
            "SocksPort 127.0.0.1:41233",
            "ControlPort 127.0.0.1:41234",
            "CookieAuthentication 1",
            "CookieAuthFile \"/tmp/sid/tor-data/control_auth_cookie\"",
            "SafeSocks 1",
            "__OwningControllerProcess 4242",
        ] {
            assert!(text.lines().any(|each| each == line), "{line}\n{text}");
        }
        // Nothing is a relay, an exit, or listening anywhere but on loopback.
        for forbidden in [
            "ORPort",
            "ExitRelay 1",
            "0.0.0.0",
            "DirPort",
            "SocksPort auto",
        ] {
            assert!(!text.contains(forbidden), "{forbidden}");
        }
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn geoip_files_are_named_when_there_are_some() {
        let data = PathBuf::from("/d");
        let (geoip, geoip6) = (PathBuf::from("/b/geoip"), PathBuf::from("/b/geoip6"));
        let text = render(&Settings {
            geoip: Some(&geoip),
            geoip6: Some(&geoip6),
            ..settings(&data)
        });
        assert!(text.contains("GeoIPFile \"/b/geoip\""));
        assert!(text.contains("GeoIPv6File \"/b/geoip6\""));
    }

    #[test]
    fn a_path_with_quotes_or_backslashes_cannot_end_its_value_early() {
        assert_eq!(
            quote(Path::new(r#"C:\Users\A "B"\tor"#)),
            r#""C:\\Users\\A \"B\"\\tor""#
        );
        let hostile = PathBuf::from("/x\"\nControlPort 0.0.0.0:9051");
        let text = render(&settings(&hostile));
        // The line break is data inside the value, so no line of the file is the injected one.
        assert!(!text.contains("\nControlPort 0.0.0.0"), "{text}");
        assert!(
            text.contains(r#"DataDirectory "/x\"\nControlPort 0.0.0.0:9051""#),
            "{text}"
        );
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("ControlPort"))
                .count(),
            1
        );
    }

    #[test]
    fn two_different_free_ports_are_found() {
        let (socks, control) = pick_ports().unwrap();
        assert_ne!(socks, control);
        assert!(socks > 0 && control > 0);
    }
}
