//! Korean for the send-tab texts that the account screens (`window/settings/account_tabs.rs`,
//! `app/account/send_tabs.rs`) wrote without any. Kept apart from `account.rs` so that the screens'
//! own table can take them over later: the tables are tried in order, and the first that knows a
//! text wins.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Tab received from another device" => "다른 기기에서 탭을 받았습니다",
        "Tab received from another device · {}" => "다른 기기에서 받은 탭 · {}",
        "Send to device…" => "기기로 보내기…",
        "Sign in to the same Sid account on another device to send tabs to it." => {
            "다른 기기에서도 같은 Sid 계정에 로그인하면 이 기기로 탭을 보낼 수 있습니다."
        }
        "Open account settings" => "계정 설정 열기",
        "Tab sent" => "탭을 보냈습니다",
        "Sid couldn’t send the tab." => "Sid에서 탭을 보내지 못했습니다.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_send_tab_texts_have_korean() {
        for english in [
            "Tab received from another device",
            "Tab received from another device · {}",
            "Send to device…",
            "Sign in to the same Sid account on another device to send tabs to it.",
            "Open account settings",
            "Tab sent",
            "Sid couldn’t send the tab.",
        ] {
            assert!(word(english).is_some(), "{english}");
        }
        assert_eq!(word("Send to device"), None, "the key has its ellipsis");
    }
}
