//! What the Memory Vault page asks of the vault, as its forms say it.

/// A request of one page: the page's own mark, the request's number among that page's, so that
/// the page knows it was taken, and what is asked.
pub(crate) struct Asked {
    pub page: String,
    pub number: u64,
    pub request: Request,
}

impl Asked {
    pub(crate) fn parse<'a>(field: impl Fn(&str) -> Option<&'a str>) -> Option<Self> {
        Some(Self {
            page: field("page").unwrap_or_default().to_owned(),
            number: field("number")
                .and_then(|n| n.parse().ok())
                .unwrap_or_default(),
            request: Request::parse(field)?,
        })
    }
}

/// `request` is the page's own mark of what it asked, so that the answer is taken by the page
/// that asked.
pub(crate) enum Request {
    /// The page was opened, or asks to be told the vault again.
    Shown,
    AddNote {
        request: String,
        name: String,
        text: String,
        private: bool,
    },
    /// `text` is nothing to keep a private note's value as it is.
    UpdateNote {
        request: String,
        id: String,
        name: String,
        text: Option<String>,
    },
    /// The words of a note, to edit.
    ReadNote {
        request: String,
        id: String,
    },
    Memo {
        id: String,
        memo: String,
    },
    Star(String),
    Lock(String),
    AnalyzeAll,
    AnalyzeAgain(String),
    Open(String),
    Reveal(String),
    Remove(String),
    RemoveFolder(String),
    Choose {
        folders: bool,
    },
    /// Files were dropped on the list.
    Dropped,
    CopyProfile(u64),
    ConfirmImport,
    CancelImport,
    ConfirmAnalyze,
    CancelAnalyze,
    Stop,
    DismissReport,
    DismissNotice,
}

impl Request {
    fn parse<'a>(field: impl Fn(&str) -> Option<&'a str>) -> Option<Self> {
        let value = |name: &str| field(name).unwrap_or_default().to_owned();
        let id = || field("id").filter(|id| !id.is_empty()).map(str::to_owned);
        Some(match field("op")? {
            "add-note" => Self::AddNote {
                request: value("request"),
                name: value("name"),
                text: lines(&value("text")),
                private: field("private") == Some("1"),
            },
            "update-note" => Self::UpdateNote {
                request: value("request"),
                id: id()?,
                name: value("name"),
                text: field("text").map(lines),
            },
            "shown" => Self::Shown,
            "read-note" => Self::ReadNote {
                request: value("request"),
                id: id()?,
            },
            "memo" => Self::Memo {
                id: id()?,
                memo: value("memo"),
            },
            "star" => Self::Star(id()?),
            "lock" => Self::Lock(id()?),
            "analyze-all" => Self::AnalyzeAll,
            "analyze-again" => Self::AnalyzeAgain(id()?),
            "open" => Self::Open(id()?),
            "reveal" => Self::Reveal(id()?),
            "remove" => Self::Remove(id()?),
            "remove-folder" => Self::RemoveFolder(id()?),
            "import-files" => Self::Choose { folders: false },
            "import-folder" => Self::Choose { folders: true },
            "dropped" => Self::Dropped,
            "copy-profile" => Self::CopyProfile(id()?.parse().ok()?),
            "confirm-import" => Self::ConfirmImport,
            "cancel-import" => Self::CancelImport,
            "confirm-analyze" => Self::ConfirmAnalyze,
            "cancel-analyze" => Self::CancelAnalyze,
            "stop" => Self::Stop,
            "dismiss-report" => Self::DismissReport,
            "dismiss-notice" => Self::DismissNotice,
            _ => return None,
        })
    }
}

/// A form sends a text's line ends as a carriage return and a line feed; a note keeps line feeds.
fn lines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn parse(fields: &[(&str, &str)]) -> Option<Request> {
        let fields: HashMap<_, _> = fields.iter().copied().collect();
        Request::parse(|name| fields.get(name).copied())
    }

    #[test]
    fn forms_say_what_is_asked() {
        assert!(matches!(
            parse(&[("op", "add-note"), ("name", "A"), ("text", "one\r\ntwo"), ("private", "1")]),
            Some(Request::AddNote { text, private: true, .. }) if text == "one\ntwo"
        ));
        assert!(matches!(
            parse(&[("op", "update-note"), ("id", "n1"), ("name", "A")]),
            Some(Request::UpdateNote { text: None, .. })
        ));
        assert!(matches!(
            parse(&[("op", "copy-profile"), ("id", "3")]),
            Some(Request::CopyProfile(3))
        ));
        assert!(parse(&[("op", "star")]).is_none());
        assert!(parse(&[("op", "nothing")]).is_none());
        assert!(parse(&[]).is_none());
    }
}
