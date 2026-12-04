//! One thing in the vault, and `vault.json`, version 2, which is a list of them.

use serde_json::{Map, Value};

use crate::names::normalized_memo;

/// The version of `vault.json` this reads and writes.
pub const VERSION: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Note,
    File,
}

/// A note (words the person wrote or pasted) or a file (a copy kept under its folder path and its
/// real name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Lowercase letters, digits, `_` and `-`. What the model names a file by and the keychain
    /// account of a private note; it never changes.
    pub id: String,
    pub kind: Kind,
    /// Relative, with `/` between the folders and the name.
    pub path: String,
    /// A note's words. A private note has none here: they are in the keychain.
    pub text: String,
    /// The agent never reads a private note, and types it only after the person says yes.
    pub private: bool,
    /// A file's content, as the lowercase hex of its SHA-256.
    pub sha256: String,
    /// One line on what a file is, which the agent chooses it by.
    pub memo: String,
    /// The file the agent takes when a page does not say which. At most one entry has it.
    pub star: bool,
    /// The agent asks in the chat before it attaches this file, and Analyze leaves it alone.
    pub lock: bool,
    /// The memo was written by Analyze, not typed by the person. Typing in the memo clears it.
    pub analyzed: bool,
}

impl Entry {
    pub fn note(id: &str, path: &str, text: &str, private: bool) -> Self {
        Self {
            id: id.to_owned(),
            kind: Kind::Note,
            path: path.to_owned(),
            text: if private {
                String::new()
            } else {
                text.to_owned()
            },
            private,
            sha256: String::new(),
            memo: String::new(),
            star: false,
            lock: false,
            analyzed: false,
        }
    }

    pub fn file(id: &str, path: &str, sha256: &str) -> Self {
        Self {
            id: id.to_owned(),
            kind: Kind::File,
            path: path.to_owned(),
            text: String::new(),
            private: false,
            sha256: sha256.to_owned(),
            memo: String::new(),
            star: false,
            lock: false,
            analyzed: false,
        }
    }

    pub fn is_note(&self) -> bool {
        self.kind == Kind::Note
    }

    pub fn is_file(&self) -> bool {
        self.kind == Kind::File
    }

    pub fn is_private_note(&self) -> bool {
        self.kind == Kind::Note && self.private
    }

    /// Reads an entry leniently: what is missing is left at its default. Nothing when it has no id,
    /// kind or path, or a value of the wrong kind.
    fn decode(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let text = |name: &str| match map.get(name) {
            None | Some(Value::Null) => Some(String::new()),
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => None,
        };
        let flag = |name: &str| match map.get(name) {
            None | Some(Value::Null) => Some(false),
            Some(Value::Bool(flag)) => Some(*flag),
            Some(_) => None,
        };
        let kind = match map.get("kind")?.as_str()? {
            "note" => Kind::Note,
            "file" => Kind::File,
            _ => return None,
        };
        Some(Self {
            id: map.get("id")?.as_str()?.to_owned(),
            kind,
            path: map.get("path")?.as_str()?.to_owned(),
            text: text("text")?,
            private: flag("private")?,
            sha256: text("sha256")?,
            memo: text("memo")?,
            star: flag("star")?,
            lock: flag("lock")?,
            analyzed: flag("analyzed")?,
        })
    }

    /// What is written, in the order of the keys: a private note's words are never written, and a
    /// file's memo is written as one clean line.
    fn fields(&self) -> Vec<(&'static str, Field)> {
        let id = ("id", Field::Text(self.id.clone()));
        let path = ("path", Field::Text(self.path.clone()));
        match self.kind {
            Kind::Note => {
                let words = if self.private {
                    ("private", Field::Flag(true))
                } else {
                    ("text", Field::Text(self.text.clone()))
                };
                let mut fields = vec![id, ("kind", Field::Text("note".into())), path, words];
                fields.sort_by_key(|(name, _)| *name);
                fields
            }
            Kind::File => {
                let memo = normalized_memo(&self.memo);
                let analyzed = self.analyzed && !memo.is_empty();
                vec![
                    ("analyzed", Field::Flag(analyzed)),
                    id,
                    ("kind", Field::Text("file".into())),
                    ("lock", Field::Flag(self.lock)),
                    ("memo", Field::Text(memo)),
                    path,
                    ("sha256", Field::Text(self.sha256.clone())),
                    ("star", Field::Flag(self.star)),
                ]
            }
        }
    }
}

enum Field {
    Text(String),
    Flag(bool),
}

/// `vault.json` as read: the entries that could be, and how many could not.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub version: i64,
    pub entries: Vec<Entry>,
    pub unreadable: usize,
}

impl Document {
    /// Nothing when the list or the version is not one: the file as a whole could not be read.
    pub fn decode(object: &Map<String, Value>) -> Option<Self> {
        let version = match object.get("version") {
            None | Some(Value::Null) => 1,
            Some(value) => whole(value)?,
        };
        let list = match object.get("entries") {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(list)) => list.as_slice(),
            Some(_) => return None,
        };
        let entries: Vec<_> = list.iter().filter_map(Entry::decode).collect();
        let unreadable = list.len() - entries.len();
        Some(Self {
            version,
            entries,
            unreadable,
        })
    }
}

/// A number with no fraction.
pub(crate) fn whole(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0)
            .map(|number| number as i64)
    })
}

/// The file's bytes: the version and the entries, written as Sid has always written them (keys
/// in order, two spaces to a level).
pub fn encode(entries: &[Entry]) -> String {
    let mut out = String::from("{\n  \"entries\" : [");
    if entries.is_empty() {
        out.push('\n');
    }
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("\n    {\n");
        for (at, (name, field)) in entry.fields().iter().enumerate() {
            if at > 0 {
                out.push_str(",\n");
            }
            out.push_str("      ");
            quote(name, &mut out);
            out.push_str(" : ");
            match field {
                Field::Text(text) => quote(text, &mut out),
                Field::Flag(flag) => out.push_str(if *flag { "true" } else { "false" }),
            }
        }
        out.push_str("\n    }");
    }
    out.push_str("\n  ],\n  \"version\" : 2\n}");
    out
}

fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Document {
        let value: Value = serde_json::from_str(text).unwrap();
        Document::decode(value.as_object().unwrap()).unwrap()
    }

    /// The file 2.75.1 writes (`app/Tests/vault/golden/vault.json`), read and written back.
    #[test]
    fn the_vault_file_of_sid_2_75_1_is_read_and_written_alike() {
        let golden = include_str!("../tests/golden/vault.json");
        let document = read(golden);
        assert_eq!(
            (
                document.version,
                document.entries.len(),
                document.unreadable
            ),
            (2, 6, 0)
        );
        assert!(document.entries[2].private && document.entries[2].text.is_empty());
        let written = encode(&document.entries);
        // The golden file was written before files said whether Analyze wrote their memo.
        let expected = golden
            .replace(
                "      \"id\" : \"f000001\",",
                "      \"analyzed\" : false,\n      \"id\" : \"f000001\",",
            )
            .replace(
                "      \"id\" : \"f000002\",",
                "      \"analyzed\" : false,\n      \"id\" : \"f000002\",",
            )
            .replace(
                "      \"id\" : \"f000003\",",
                "      \"analyzed\" : false,\n      \"id\" : \"f000003\",",
            );
        assert_eq!(written, expected);
        assert_eq!(read(&written), document);
    }

    #[test]
    fn a_bad_entry_is_counted_and_left_out() {
        let document = read(
            r#"{"version":2,"entries":[
                {"id":"n1","kind":"note","path":"a","text":null},
                {"id":"n2","kind":"video","path":"b"},
                {"kind":"note","path":"c"},
                {"id":"n3","kind":"note","path":"d","private":"yes"},
                7]}"#,
        );
        assert_eq!((document.entries.len(), document.unreadable), (1, 4));
        let broken: Value = serde_json::from_str(r#"{"version":"2","entries":[]}"#).unwrap();
        assert!(Document::decode(broken.as_object().unwrap()).is_none());
    }

    #[test]
    fn a_private_note_is_written_without_its_words() {
        let mut note = Entry::note("key", "Private/Key", "secret", true);
        note.text = "secret".into();
        let written = encode(&[note]);
        assert!(
            !written.contains("secret") && written.contains("\"private\" : true"),
            "{written}"
        );
        assert_eq!(
            encode(&[]),
            "{\n  \"entries\" : [\n\n  ],\n  \"version\" : 2\n}"
        );
    }
}
