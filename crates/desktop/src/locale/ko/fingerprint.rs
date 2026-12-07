//! Korean for the fingerprint protection of Settings > Privacy, in the words Korean browsers use.
//! The levels "Off" and "Standard" are told with the other choices of Settings (`settings/you.rs`,
//! `settings/privacy.rs`); only what is new is here.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Fingerprint protection" => "핑거프린팅 방지",
        "Strong" => "강력",
        "Adds noise to the canvas, WebGL and audio readings that pages use to recognize this computer, and reports at most 8 processor cores. Strong also limits fonts, adds the usual Chrome speech voices, and reports 4 cores and a common screen size. It does not hide your IP address, is not as strong as Tor Browser, and cannot stop every kind of fingerprinting. Pages that open afterward are covered; restart Sid to be sure." => {
            "웹사이트가 이 컴퓨터를 알아보는 데 쓰는 캔버스, WebGL, 오디오 측정값에 노이즈를 더하고 프로세서 코어 수를 최대 8개로 보고합니다. 강력 모드에서는 글꼴을 제한하고, 일반적인 Chrome 음성을 추가하며, 코어 4개와 일반적인 화면 크기를 보고합니다. IP 주소는 숨기지 않으며 Tor 브라우저만큼 강력하지 않고 모든 핑거프린팅을 막을 수는 없습니다. 이후에 여는 페이지에 적용되며, 확실히 적용하려면 Sid를 다시 시작하세요."
        }
        "Needs Sid's own engine build. This build of Sid is not one." => {
            "Sid 전용 엔진 빌드가 필요합니다. 현재 Sid 빌드에는 해당 엔진이 포함되어 있지 않습니다."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_fingerprint_texts_have_korean() {
        for english in [
            "Fingerprint protection",
            "Strong",
            "Needs Sid's own engine build. This build of Sid is not one.",
        ] {
            assert!(word(english).is_some(), "{english}");
        }
        assert_eq!(word("Fingerprint protection"), Some("핑거프린팅 방지"));
        assert_eq!(word("Something else"), None);
    }

    #[test]
    fn the_detail_says_in_korean_what_it_does_and_does_not_do() {
        let english = "Adds noise to the canvas, WebGL and audio readings that pages use to recognize this computer, and reports at most 8 processor cores. Strong also limits fonts, adds the usual Chrome speech voices, and reports 4 cores and a common screen size. It does not hide your IP address, is not as strong as Tor Browser, and cannot stop every kind of fingerprinting. Pages that open afterward are covered; restart Sid to be sure.";
        let korean = word(english).unwrap();
        for part in [
            "노이즈",
            "최대 8개",
            "글꼴을 제한하고",
            "화면 크기",
            "IP 주소는 숨기지 않으며",
            "Tor 브라우저만큼 강력하지 않고",
            "막을 수는 없습니다",
            "이후에 여는 페이지",
            "다시 시작",
        ] {
            assert!(korean.contains(part), "{part}");
        }
    }
}
