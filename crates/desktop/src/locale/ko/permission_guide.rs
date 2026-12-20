//! Korean for the card that floats under System Settings while Sid asks to be let into one of its privacy lists.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Turn on Full Disk Access" => "전체 디스크 접근 권한 켜기",
        "Allow Sid in System Settings" => "시스템 설정에서 Sid 허용하기",
        "Drag into the list above" => "위 목록으로 끌어다 놓으세요",
        "Dropped into the list" => "목록에 넣었습니다",
        "Got it" => "확인",
        "macOS may ask for your password." => "macOS가 암호를 물어볼 수 있습니다.",
        "Already in the list? Turn Sid on there." => "이미 목록에 있다면 그곳에서 Sid를 켜세요.",
        "Check that Sid’s switch is on. When macOS asks, choose Quit & Reopen." => {
            "Sid의 스위치가 켜져 있는지 확인하세요. macOS가 물어보면 ‘종료 후 다시 열기’를 선택하세요."
        }
        _ => return None,
    })
}
