//! Tor's bootstrap progress, as it says it: in its log (`Bootstrapped 45% (loading_status):
//! Loading relay descriptors`) and on its control port (`NOTICE BOOTSTRAP PROGRESS=45
//! TAG=loading_status SUMMARY="Loading relay descriptors"`).

/// How far Tor has come in making a circuit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// 0 to 100. At 100 Tor can carry traffic.
    pub percent: u8,
    /// Tor's name for the step (`loading_status`, `done`).
    pub tag: String,
    /// What Tor says the step is, in English.
    pub summary: String,
}

impl Progress {
    pub fn is_done(&self) -> bool {
        self.percent >= 100
    }
}

/// Progress from a line of Tor's log: `Jan 01 12:00:00.000 [notice] Bootstrapped 45%
/// (loading_status): Loading relay descriptors`.
pub fn parse_log_line(line: &str) -> Option<Progress> {
    let rest = line.split_once("Bootstrapped ")?.1;
    let (percent, rest) = rest.split_once('%')?;
    let percent: u8 = percent
        .trim()
        .parse()
        .ok()
        .filter(|percent| *percent <= 100)?;
    let rest = rest.trim_start();
    let (tag, summary) = match rest.strip_prefix('(') {
        Some(inner) => {
            let (tag, summary) = inner.split_once(')')?;
            (tag, summary.trim_start_matches(':').trim())
        }
        None => ("", rest.trim_start_matches(':').trim()),
    };
    Some(Progress {
        percent,
        tag: tag.to_owned(),
        summary: summary.to_owned(),
    })
}

/// Progress from the control port's words, whether an event (`650 STATUS_CLIENT NOTICE BOOTSTRAP
/// PROGRESS=45 ...`) or the answer to `GETINFO status/bootstrap-phase`
/// (`250-status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=45 ...`).
pub fn parse_status(text: &str) -> Option<Progress> {
    let rest = text.split_once("BOOTSTRAP")?.1;
    let mut percent = None;
    let mut tag = String::new();
    let mut summary = String::new();
    for (key, value) in pairs(rest) {
        match key.as_str() {
            "PROGRESS" => percent = value.parse::<u8>().ok().filter(|percent| *percent <= 100),
            "TAG" => tag = value,
            "SUMMARY" => summary = value,
            _ => {}
        }
    }
    Some(Progress {
        percent: percent?,
        tag,
        summary,
    })
}

/// The `KEY=value` and `KEY="quoted value"` pairs of a line, in order.
pub fn pairs(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while let Some(equals) = rest.find('=') {
        let key = rest[..equals]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let after = &rest[equals + 1..];
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            let mut value = String::new();
            let mut escaped = false;
            let mut end = quoted.len();
            for (at, character) in quoted.char_indices() {
                if escaped {
                    value.push(match character {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == '"' {
                    end = at + 1;
                    break;
                } else {
                    value.push(character);
                }
            }
            (value, &quoted[end.min(quoted.len())..])
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            (after[..end].to_owned(), &after[end..])
        };
        if !key.is_empty() {
            found.push((key.to_owned(), value));
        }
        rest = next.trim_start();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_line_gives_the_percent_the_step_and_what_it_says() {
        let line = "Dec 06 14:00:01.000 [notice] Bootstrapped 45% (loading_status): Loading relay descriptors";
        assert_eq!(
            parse_log_line(line),
            Some(Progress {
                percent: 45,
                tag: "loading_status".into(),
                summary: "Loading relay descriptors".into()
            })
        );
        let done = parse_log_line("[notice] Bootstrapped 100% (done): Done").unwrap();
        assert!(done.is_done());
        assert_eq!(done.tag, "done");
        let bare = parse_log_line("Bootstrapped 5%: Connecting to directory server").unwrap();
        assert_eq!((bare.percent, bare.tag.as_str()), (5, ""));
        assert_eq!(bare.summary, "Connecting to directory server");
    }

    #[test]
    fn other_lines_and_impossible_percentages_are_not_progress() {
        for line in [
            "",
            "[notice] Opening Socks listener on 127.0.0.1:41233",
            "Bootstrapped lots% (x): y",
            "Bootstrapped 140% (x): y",
            "[warn] Problem bootstrapping. Stuck at 10% (conn_done): Connecting to a relay.",
        ] {
            assert_eq!(parse_log_line(line), None, "{line:?}");
        }
    }

    #[test]
    fn control_port_status_is_read_with_its_quoted_summary() {
        let event = r#"STATUS_CLIENT NOTICE BOOTSTRAP PROGRESS=75 TAG=enough_dirinfo SUMMARY="Loaded enough directory info to build circuits""#;
        let progress = parse_status(event).unwrap();
        assert_eq!(progress.percent, 75);
        assert_eq!(progress.tag, "enough_dirinfo");
        assert_eq!(
            progress.summary,
            "Loaded enough directory info to build circuits"
        );
        let reply =
            r#"status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=100 TAG=done SUMMARY="Done""#;
        assert!(parse_status(reply).unwrap().is_done());
    }

    #[test]
    fn a_status_that_is_not_bootstrap_or_has_no_percent_is_nothing() {
        assert_eq!(
            parse_status("STATUS_CLIENT NOTICE CIRCUIT_ESTABLISHED"),
            None
        );
        assert_eq!(parse_status("NOTICE BOOTSTRAP TAG=done"), None);
        assert_eq!(parse_status("NOTICE BOOTSTRAP PROGRESS=900 TAG=x"), None);
    }

    #[test]
    fn pairs_handle_escapes_and_unquoted_values() {
        let found = pairs(r#"A=1 B="two words" C="say \"hi\"" D=x"#);
        assert_eq!(
            found,
            [
                ("A".to_owned(), "1".to_owned()),
                ("B".to_owned(), "two words".to_owned()),
                ("C".to_owned(), "say \"hi\"".to_owned()),
                ("D".to_owned(), "x".to_owned()),
            ]
        );
    }
}
