//! Korean for the Developer Tools menu and shortcuts, in the words Chrome uses.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Developer" => "개발자",
        "Developer Tools" => "개발자 도구",
        "JavaScript Console" => "JavaScript 콘솔",
        "Inspect Elements" => "요소 검사",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_developer_menu_has_korean() {
        for english in [
            "Developer",
            "Developer Tools",
            "JavaScript Console",
            "Inspect Elements",
        ] {
            assert!(word(english).is_some(), "{english}");
        }
        assert_eq!(word("Something else"), None);
    }
}
