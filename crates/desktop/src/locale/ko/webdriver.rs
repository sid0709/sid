pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "On with an automatically selected loopback port." => {
            "켜짐. 이 컴퓨터에서만 접속할 수 있는 포트가 자동으로 선택되었습니다."
        }
        "Remote debugging is on. Programs on this computer can control Sid." => {
            "원격 디버깅이 켜져 있습니다. 이 컴퓨터의 프로그램이 Sid를 제어할 수 있습니다."
        }
        _ => return None,
    })
}
