//! Tor's control port, the part Sid needs: prove the cookie, take ownership (Tor exits when the
//! connection closes), ask for bootstrap events, ask for the phase, and say shut down.
//!
//! The protocol is lines: a command, then replies that begin with a three digit code, a mark (`-`
//! more lines follow, `+` a data block follows, space this is the last line), and text. Replies
//! that begin with 6 are events Tor sends on its own.

use std::{
    fmt::Write as _,
    io::{self, BufRead, Write},
};

use crate::bootstrap::{self, Progress};

/// One reply of Tor's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub code: u16,
    /// Its lines, with the code and the mark taken off.
    pub lines: Vec<String>,
}

impl Reply {
    pub fn is_ok(&self) -> bool {
        self.code == 250
    }

    pub fn is_event(&self) -> bool {
        (600..700).contains(&self.code)
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}

/// Reads one reply: every line up to the one that has a space after the code.
pub fn read_reply(reader: &mut impl BufRead) -> io::Result<Reply> {
    let mut code = None;
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Tor closed the control connection",
            ));
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.len() < 4 || !line.is_char_boundary(3) || !line.is_char_boundary(4) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tor sent a line the control protocol does not have",
            ));
        }
        let this: u16 = line[..3].parse().map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "Tor sent a line with no code")
        })?;
        code.get_or_insert(this);
        let mark = line.as_bytes()[3];
        lines.push(line[4..].to_owned());
        match mark {
            b'-' => {}
            b'+' => {
                // A block of data, ended by a line of one dot.
                loop {
                    let mut data = String::new();
                    if reader.read_line(&mut data)? == 0 {
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "Tor closed the control connection",
                        ));
                    }
                    let data = data.trim_end_matches(['\r', '\n']);
                    if data == "." {
                        break;
                    }
                    lines.push(data.strip_prefix('.').unwrap_or(data).to_owned());
                }
            }
            b' ' => break,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Tor sent a line with a mark the control protocol does not have",
                ));
            }
        }
    }
    Ok(Reply {
        code: code.unwrap_or_default(),
        lines,
    })
}

/// The words of the command that proves the cookie.
pub fn authenticate_command(cookie: &[u8]) -> String {
    let mut hex = String::with_capacity(cookie.len() * 2 + 13);
    hex.push_str("AUTHENTICATE ");
    for byte in cookie {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// A control connection, over any lines in and out.
pub struct Control<R, W> {
    reader: R,
    writer: W,
    /// Events that came while an answer was waited for.
    events: Vec<Reply>,
}

impl<R: BufRead, W: Write> Control<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader,
            writer,
            events: Vec::new(),
        }
    }

    /// Sends a command and answers its reply; events that come first are kept for `take_events`.
    pub fn request(&mut self, command: &str) -> io::Result<Reply> {
        if command.contains(['\r', '\n']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A control command is one line",
            ));
        }
        self.writer.write_all(command.as_bytes())?;
        self.writer.write_all(b"\r\n")?;
        self.writer.flush()?;
        loop {
            let reply = read_reply(&mut self.reader)?;
            if reply.is_event() {
                self.events.push(reply);
            } else {
                return Ok(reply);
            }
        }
    }

    fn ok(&mut self, command: &str) -> io::Result<Reply> {
        let reply = self.request(command)?;
        if reply.is_ok() {
            Ok(reply)
        } else {
            Err(io::Error::other(format!(
                "Tor refused {}: {} {}",
                command.split(' ').next().unwrap_or(command),
                reply.code,
                reply.text()
            )))
        }
    }

    /// Proves the cookie.
    pub fn authenticate(&mut self, cookie: &[u8]) -> io::Result<()> {
        self.ok(&authenticate_command(cookie)).map(|_| ())
    }

    /// Tor exits when this connection closes.
    pub fn take_ownership(&mut self) -> io::Result<()> {
        self.ok("TAKEOWNERSHIP").map(|_| ())
    }

    /// Asks for bootstrap events.
    pub fn watch_bootstrap(&mut self) -> io::Result<()> {
        self.ok("SETEVENTS STATUS_CLIENT").map(|_| ())
    }

    /// How far Tor has come, now.
    pub fn bootstrap_phase(&mut self) -> io::Result<Option<Progress>> {
        let reply = self.ok("GETINFO status/bootstrap-phase")?;
        Ok(reply
            .lines
            .iter()
            .find_map(|line| bootstrap::parse_status(line)))
    }

    /// The events kept so far, as progress where they are.
    pub fn take_events(&mut self) -> Vec<Reply> {
        std::mem::take(&mut self.events)
    }

    /// Waits for the next event (blocking), and answers its progress when it has one.
    pub fn next_event(&mut self) -> io::Result<Reply> {
        if !self.events.is_empty() {
            return Ok(self.events.remove(0));
        }
        read_reply(&mut self.reader)
    }

    /// Asks Tor to stop. It answers and closes.
    pub fn shutdown(&mut self) -> io::Result<()> {
        self.writer.write_all(b"SIGNAL SHUTDOWN\r\n")?;
        self.writer.flush()
    }
}

/// The progress an event carries, when it is a bootstrap one.
pub fn event_progress(event: &Reply) -> Option<Progress> {
    event
        .lines
        .iter()
        .find_map(|line| bootstrap::parse_status(line))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn control(script: &str) -> Control<Cursor<Vec<u8>>, Vec<u8>> {
        Control::new(Cursor::new(script.as_bytes().to_vec()), Vec::new())
    }

    #[test]
    fn a_reply_is_every_line_up_to_the_last_one() {
        let mut reader = Cursor::new(
            b"250-version=0.4.8.12\r\n250-status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=5 TAG=conn_done SUMMARY=\"x\"\r\n250 OK\r\n"
                .to_vec(),
        );
        let reply = read_reply(&mut reader).unwrap();
        assert!(reply.is_ok());
        assert_eq!(reply.lines.len(), 3);
        assert_eq!(reply.lines[2], "OK");
    }

    #[test]
    fn a_data_block_is_read_up_to_its_dot_and_dot_stuffing_is_undone() {
        let mut reader =
            Cursor::new(b"250+info=\r\nline one\r\n..dotted\r\n.\r\n250 OK\r\n".to_vec());
        let reply = read_reply(&mut reader).unwrap();
        assert_eq!(reply.lines, ["info=", "line one", ".dotted", "OK"]);
    }

    #[test]
    fn what_is_not_the_protocol_is_an_error() {
        for bad in ["", "ok\r\n", "25\r\n", "abc OK\r\n", "250*weird\r\n"] {
            let mut reader = Cursor::new(bad.as_bytes().to_vec());
            assert!(read_reply(&mut reader).is_err(), "{bad:?}");
        }
        // A line cut in the middle of a character does not panic.
        let mut reader = Cursor::new("25é OK\r\n".as_bytes().to_vec());
        assert!(read_reply(&mut reader).is_err());
    }

    #[test]
    fn the_cookie_is_proved_in_hex_and_a_refusal_is_an_error() {
        assert_eq!(
            authenticate_command(&[0x00, 0xab, 0xff]),
            "AUTHENTICATE 00abff"
        );
        let mut accepted = control("250 OK\r\n");
        assert!(accepted.authenticate(&[1, 2, 3]).is_ok());
        assert_eq!(accepted.writer, b"AUTHENTICATE 010203\r\n");
        let mut refused = control("515 Authentication failed: wrong cookie\r\n");
        let error = refused.authenticate(&[1]).unwrap_err().to_string();
        assert!(error.contains("515"), "{error}");
        assert!(!error.contains("01"), "the cookie is not repeated: {error}");
    }

    #[test]
    fn events_that_come_before_an_answer_are_kept_not_mistaken_for_it() {
        let mut tor = control(
            "650 STATUS_CLIENT NOTICE BOOTSTRAP PROGRESS=10 TAG=conn_done SUMMARY=\"Connected\"\r\n250 OK\r\n",
        );
        tor.watch_bootstrap().unwrap();
        assert_eq!(tor.writer, b"SETEVENTS STATUS_CLIENT\r\n");
        let events = tor.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(event_progress(&events[0]).unwrap().percent, 10);
    }

    #[test]
    fn the_phase_is_asked_for_and_read() {
        let mut tor = control(
            "250-status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=100 TAG=done SUMMARY=\"Done\"\r\n250 OK\r\n",
        );
        let phase = tor.bootstrap_phase().unwrap().unwrap();
        assert!(phase.is_done());
        assert_eq!(tor.writer, b"GETINFO status/bootstrap-phase\r\n");
    }

    #[test]
    fn a_command_is_one_line_and_shutdown_is_sent_as_it_is() {
        let mut tor = control("");
        assert!(tor.request("GETINFO version\r\nSIGNAL SHUTDOWN").is_err());
        assert!(tor.writer.is_empty());
        tor.shutdown().unwrap();
        assert_eq!(tor.writer, b"SIGNAL SHUTDOWN\r\n");
        tor.writer.clear();
        let mut owned = control("250 OK\r\n");
        owned.take_ownership().unwrap();
        assert_eq!(owned.writer, b"TAKEOWNERSHIP\r\n");
    }

    #[test]
    fn a_closed_connection_is_an_error_not_a_hang() {
        let mut tor = control("");
        assert_eq!(
            tor.request("GETINFO version").unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
