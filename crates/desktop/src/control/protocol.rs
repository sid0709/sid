//! What crosses the control socket: one JSON object per line. A client says who it is
//! (`hello`), then sends requests, each answered by id. Lines are bounded, so a client cannot
//! make Sid hold an endless line.

use std::io::{self, BufRead, Read as _, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The longest line either side reads: a screenshot answer fits.
pub(crate) const MAX_LINE: usize = 16 * 1024 * 1024;

/// The version of this protocol; a client and Sid that differ say so.
pub(crate) const VERSION: u32 = 1;

/// The first line a client sends.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Hello {
    pub version: u32,
    /// What the client is: "cli" or "mcp", shown with the program's name.
    pub client: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
pub(crate) struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
pub(crate) struct Response {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Response {
    pub(crate) fn answer(id: u64, result: Result<Value, String>) -> Self {
        match result {
            Ok(result) => Self {
                id,
                result: Some(result),
                error: None,
            },
            Err(error) => Self {
                id,
                result: None,
                error: Some(error),
            },
        }
    }
}

/// Reads one line, without its end. `None` at the end of the stream.
pub(crate) fn read_line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    let read = reader
        .by_ref()
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut line)?;
    if read == 0 {
        return Ok(None);
    }
    if line.len() > MAX_LINE {
        return Err(io::Error::other("The line is too long."));
    }
    while line
        .last()
        .is_some_and(|byte| *byte == b'\n' || *byte == b'\r')
    {
        line.pop();
    }
    String::from_utf8(line)
        .map(Some)
        .map_err(|_| io::Error::other("The line is not UTF-8."))
}

/// Reads one line as `T`.
pub(crate) fn read<T: for<'a> Deserialize<'a>>(reader: &mut impl BufRead) -> io::Result<Option<T>> {
    let Some(line) = read_line(reader)? else {
        return Ok(None);
    };
    serde_json::from_str(&line)
        .map(Some)
        .map_err(|error| io::Error::other(format!("Not a message Sid knows: {error}")))
}

/// Writes `value` as one line.
pub(crate) fn write(writer: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    writer.write_all(&line)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn messages_go_one_per_line() {
        let mut wire = Vec::new();
        write(
            &mut wire,
            &Request {
                id: 7,
                method: "tabs".into(),
                params: Value::Null,
            },
        )
        .unwrap();
        write(&mut wire, &Response::answer(7, Err("No.".into()))).unwrap();
        let mut reader = Cursor::new(wire);
        let request: Request = read(&mut reader).unwrap().unwrap();
        assert_eq!(request.method, "tabs");
        let response: Response = read(&mut reader).unwrap().unwrap();
        assert_eq!(response.error.as_deref(), Some("No."));
        assert!(read::<Request>(&mut reader).unwrap().is_none());
    }

    #[test]
    fn a_line_past_the_limit_is_refused() {
        let mut long = vec![b'a'; MAX_LINE + 10];
        long.push(b'\n');
        assert!(read_line(&mut Cursor::new(long)).is_err());
        assert_eq!(
            read_line(&mut Cursor::new(b"{}\r\n".to_vec()))
                .unwrap()
                .as_deref(),
            Some("{}")
        );
    }
}
