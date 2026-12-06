//! Korean for the entries that extensions add to a page's menu. What an extension writes (its
//! name, its entries) is its own and is never translated; only the name Sid gives a submenu whose
//! title it cannot keep is Sid's.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Extension" => "확장 프로그램",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_name_of_a_submenu_that_lost_its_title_has_korean() {
        assert_eq!(word("Extension"), Some("확장 프로그램"));
        assert_eq!(word("Extensions"), None, "the plural is told elsewhere");
    }
}
