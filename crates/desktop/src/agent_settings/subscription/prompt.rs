//! What the harness asks of a model (`ModelRequest`), as one request to a program that takes a
//! system prompt and a message: the system text, and the conversation as text with its pictures.

use std::{
    fs,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use sid_harness::ports::{Error, ErrorKind, ModelRequest, Role};

/// A picture of the conversation, still as the base64 of its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Picture {
    pub media_type: String,
    pub data: String,
}

impl Picture {
    /// Reads a data URL (`data:image/png;base64,...`); any other address is not one the
    /// programs can be given.
    pub(super) fn from_url(url: &str) -> Option<Self> {
        let (head, data) = url.strip_prefix("data:")?.split_once(',')?;
        let media_type = head.strip_suffix(";base64")?;
        (media_type.starts_with("image/") && !data.is_empty()).then(|| Self {
            media_type: media_type.to_owned(),
            data: data.to_owned(),
        })
    }

    fn extension(&self) -> &'static str {
        match self.media_type.as_str() {
            "image/jpeg" | "image/jpg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => "png",
        }
    }
}

/// A piece of what the person's program is asked, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    Text(String),
    /// A text that ends what the provider may keep in its cache: the end of the history the
    /// harness marked (`Message::cache`), the one part of the conversation that is the same words
    /// at the next call.
    Cached(String),
    Picture(Picture),
}

/// The same pieces with no mark for the cache: for a provider that refused one.
pub(super) fn unmarked(pieces: &[Piece]) -> Vec<Piece> {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Cached(text) => Piece::Text(text.clone()),
            piece => piece.clone(),
        })
        .collect()
}

pub(super) struct Prompt {
    pub system: String,
    pub pieces: Vec<Piece>,
}

impl Prompt {
    pub(super) fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.pieces.iter().filter_map(|piece| match piece {
            Piece::Picture(picture) => Some(picture),
            Piece::Text(_) | Piece::Cached(_) => None,
        })
    }

    /// The same request as plain text, a picture standing as `[picture N]` where it was: for a
    /// program that is given its pictures as files beside the text.
    pub(super) fn text(&self) -> String {
        let mut text = String::new();
        let mut number = 0;
        for piece in &self.pieces {
            match piece {
                Piece::Text(part) | Piece::Cached(part) => text.push_str(part),
                Piece::Picture(_) => {
                    number += 1;
                    text.push_str(&format!("[picture {number}]\n"));
                }
            }
        }
        text
    }
}

/// How the model is told the shape of a reply that it cannot be made to give by a setting: the
/// words the harness itself writes for a provider that takes no strict schema.
fn schema_note(request: &ModelRequest) -> Option<String> {
    (!request.schema.is_null()).then(|| {
        format!(
            "Reply with only the JSON object, and nothing before or after it. It fits this JSON schema:\n{}",
            request.schema
        )
    })
}

pub(super) fn flatten(request: &ModelRequest) -> Prompt {
    let mut system: Vec<String> = request
        .messages
        .iter()
        .filter(|message| message.role == Role::System && !message.text.trim().is_empty())
        .map(|message| message.text.clone())
        .collect();
    system.extend(schema_note(request));
    let turns: Vec<_> = request
        .messages
        .iter()
        .filter(|message| message.role != Role::System)
        .collect();
    let mut pieces = Vec::new();
    let single = turns.len() == 1 && turns[0].role == Role::User;
    if !single {
        pieces.push(Piece::Text("This is the conversation so far.\n\n".into()));
    }
    // Of the places the harness marked for the cache, the last one: the program marks the end of
    // its message itself, and a provider takes four marks at most, the system prompt's among them.
    // From there the provider reads the rest back, as far as the call before reached.
    let marked = (!single)
        .then(|| turns.iter().rposition(|message| message.cache))
        .flatten();
    for (at, message) in turns.iter().enumerate() {
        let text = if single {
            message.text.clone()
        } else {
            let who = if message.role == Role::Assistant {
                "Assistant"
            } else {
                "User"
            };
            format!("[{who}]\n{}\n\n", message.text)
        };
        pieces.push(if marked == Some(at) {
            Piece::Cached(text)
        } else {
            Piece::Text(text)
        });
        pieces.extend(
            message
                .images
                .iter()
                .filter_map(|url| Picture::from_url(url))
                .map(Piece::Picture),
        );
    }
    if !single
        && turns
            .last()
            .is_some_and(|last| last.role == Role::Assistant)
    {
        pieces.push(Piece::Text("Continue as the assistant.".into()));
    } else if !single {
        pieces.push(Piece::Text("Reply now as the assistant.".into()));
    }
    Prompt {
        system: system.join("\n\n"),
        pieces,
    }
}

/// Writes the pictures into `folder` as files, in order, and says where.
pub(super) fn save_pictures(prompt: &Prompt, folder: &Path) -> Result<Vec<PathBuf>, Error> {
    prompt
        .pictures()
        .enumerate()
        .map(|(index, picture)| {
            let bytes = STANDARD.decode(&picture.data).map_err(|error| {
                Error::new(
                    ErrorKind::BadRequest,
                    format!("a picture could not be read: {error}"),
                )
            })?;
            let path = folder.join(format!("picture-{}.{}", index + 1, picture.extension()));
            fs::write(&path, bytes).map_err(|error| {
                Error::new(
                    ErrorKind::Other,
                    format!("a picture could not be written: {error}"),
                )
            })?;
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sid_harness::ports::Message;

    fn message(role: Role, text: &str, images: &[&str]) -> Message {
        Message {
            role,
            text: text.into(),
            images: images.iter().map(|image| (*image).to_owned()).collect(),
            ..Message::default()
        }
    }

    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgo=";

    #[test]
    fn a_data_url_is_a_picture_and_nothing_else_is() {
        let picture = Picture::from_url(PIXEL).unwrap();
        assert_eq!(picture.media_type, "image/png");
        assert_eq!(picture.data, "iVBORw0KGgo=");
        assert!(Picture::from_url("https://example.com/a.png").is_none());
        assert!(Picture::from_url("data:text/plain;base64,aGk=").is_none());
        assert!(Picture::from_url("data:image/png,raw").is_none());
        assert!(Picture::from_url("data:image/png;base64,").is_none());
    }

    #[test]
    fn one_question_with_a_picture_is_sent_as_it_is() {
        let request = ModelRequest {
            messages: vec![
                message(Role::System, "You drive a browser.", &[]),
                message(Role::User, "What is on the screen?", &[PIXEL]),
            ],
            ..ModelRequest::default()
        };
        let prompt = flatten(&request);
        assert_eq!(prompt.system, "You drive a browser.");
        assert_eq!(prompt.pieces.len(), 2);
        assert_eq!(
            prompt.pieces[0],
            Piece::Text("What is on the screen?".into())
        );
        assert!(matches!(prompt.pieces[1], Piece::Picture(_)));
        assert_eq!(prompt.text(), "What is on the screen?[picture 1]\n");
    }

    #[test]
    fn a_conversation_is_written_out_turn_by_turn() {
        let request = ModelRequest {
            messages: vec![
                message(Role::User, "Find a price.", &[]),
                message(Role::Assistant, "Which shop?", &[]),
                message(Role::User, "The blue one.", &[PIXEL]),
            ],
            ..ModelRequest::default()
        };
        let prompt = flatten(&request);
        let text = prompt.text();
        assert!(text.contains("[User]\nFind a price."));
        assert!(text.contains("[Assistant]\nWhich shop?"));
        assert!(text.contains("[User]\nThe blue one.\n\n[picture 1]"));
        assert!(text.ends_with("Reply now as the assistant."));
    }

    #[test]
    fn only_the_last_place_the_harness_marked_is_marked_for_the_cache() {
        let marked = |role, text: &str| Message {
            cache: true,
            ..message(role, text, &[])
        };
        let request = ModelRequest {
            messages: vec![
                marked(Role::System, "You drive a browser."),
                message(Role::User, "Look 1.", &[]),
                marked(Role::Assistant, "Clicked."),
                message(Role::User, "Look 2.", &[]),
                marked(Role::Assistant, "Typed."),
                message(Role::User, "Look 3.", &[PIXEL]),
            ],
            ..ModelRequest::default()
        };
        let prompt = flatten(&request);
        let cached: Vec<_> = prompt
            .pieces
            .iter()
            .filter(|piece| matches!(piece, Piece::Cached(_)))
            .collect();
        assert_eq!(cached, [&Piece::Cached("[Assistant]\nTyped.\n\n".into())]);
        // Unmarked, it is the same words.
        let plain = unmarked(&prompt.pieces);
        assert!(!plain.iter().any(|piece| matches!(piece, Piece::Cached(_))));
        assert_eq!(
            Prompt {
                system: String::new(),
                pieces: plain
            }
            .text(),
            prompt.text()
        );
        // One question alone has no history to keep.
        let single = flatten(&ModelRequest {
            messages: vec![marked(Role::User, "Go.")],
            ..ModelRequest::default()
        });
        assert_eq!(single.pieces, [Piece::Text("Go.".into())]);
    }

    #[test]
    fn the_schema_is_written_at_the_end_of_the_system_prompt() {
        let request = ModelRequest {
            messages: vec![
                message(Role::System, "A.", &[]),
                message(Role::System, "B.", &[]),
                message(Role::User, "Go.", &[]),
            ],
            schema: serde_json::json!({"type": "object"}),
            ..ModelRequest::default()
        };
        let system = flatten(&request).system;
        assert!(system.starts_with("A.\n\nB.\n\nReply with only the JSON object"));
        assert!(system.ends_with(r#"{"type":"object"}"#));
        let plain = flatten(&ModelRequest {
            messages: vec![message(Role::User, "Go.", &[])],
            ..ModelRequest::default()
        });
        assert_eq!(plain.system, "");
    }

    #[test]
    fn pictures_are_saved_in_order_with_the_extension_of_their_kind() {
        let jpeg = "data:image/jpeg;base64,/9j/4AAQ";
        let request = ModelRequest {
            messages: vec![message(Role::User, "Look.", &[PIXEL, jpeg])],
            ..ModelRequest::default()
        };
        let temp = tempfile::tempdir().unwrap();
        let paths = save_pictures(&flatten(&request), temp.path()).unwrap();
        let names: Vec<_> = paths
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["picture-1.png", "picture-2.jpg"]);
        assert!(paths.iter().all(|path| path.is_file()));
        let bad = ModelRequest {
            messages: vec![message(Role::User, "Look.", &["data:image/png;base64,!!!"])],
            ..ModelRequest::default()
        };
        assert!(save_pictures(&flatten(&bad), temp.path()).is_err());
    }
}
