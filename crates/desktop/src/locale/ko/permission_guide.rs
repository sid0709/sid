//! Korean for the card that floats under System Settings while Sid asks to be let into one of its privacy lists, and
//! for what it says each list is for.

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
        "Turn on camera access" => "카메라 접근 권한 켜기",
        "Turn on microphone access" => "마이크 접근 권한 켜기",
        "Turn on speech recognition" => "음성 인식 권한 켜기",
        "Turn on its switch in the list above" => "위 목록에서 Sid의 스위치를 켜세요",
        "This card changes once the switch is on." => "스위치를 켜면 이 카드가 바뀝니다.",
        "The switch is on" => "스위치가 켜졌습니다",
        "Next" => "다음",
        "Sites you allow use the camera through Sid." => {
            "허용한 사이트는 Sid를 통해 카메라를 사용합니다."
        }
        "Sites you allow can use the camera now. Reload a page that asked for it." => {
            "이제 허용한 사이트에서 카메라를 사용할 수 있습니다. 카메라를 요청한 페이지는 새로고침하세요."
        }
        "Voice input and the sites you allow use the microphone through Sid." => {
            "음성 입력과 허용한 사이트는 Sid를 통해 마이크를 사용합니다."
        }
        "Voice input and the sites you allow can use the microphone now. Reload a page that asked for it." => {
            "이제 음성 입력과 허용한 사이트에서 마이크를 사용할 수 있습니다. 마이크를 요청한 페이지는 새로고침하세요."
        }
        "Voice input turns what you say into text with it." => {
            "음성 입력은 이 기능으로 말한 내용을 텍스트로 바꿉니다."
        }
        "Press the microphone button again to talk." => "마이크 버튼을 다시 눌러 말하세요.",
        _ => return None,
    })
}
