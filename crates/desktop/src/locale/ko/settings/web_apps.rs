//! Korean for Web Apps: the page menu's item, the Settings page and its status line, in the words
//! Chrome, Edge and Whale use.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The page menu, the app's own menu and the palette.
        "Open Site as App" => "사이트를 앱으로 열기",
        "Open in Browser" => "브라우저에서 열기",
        "Copy Address" => "주소 복사",
        "Share Page…" => "페이지 공유…",
        "Manage Web Apps" => "웹 앱 관리",
        "Close App Window" => "앱 창 닫기",
        "Back" => "뒤로",
        "Forward" => "앞으로",
        "Reload" => "새로고침",
        "Web Apps" => "웹 앱",
        // The page.
        "Sites that open in a window of their own, with a shortcut on this computer." => {
            "자체 창으로 열리고 이 컴퓨터에 바로가기가 만들어지는 사이트입니다."
        }
        "Web apps are not kept in a private window" => "시크릿 창에서는 웹 앱이 저장되지 않습니다",
        "Open Settings in a regular window to add or open them." => {
            "웹 앱을 추가하거나 열려면 일반 창에서 설정을 여세요."
        }
        "Add a site as an app" => "사이트를 앱으로 추가",
        "It opens in a window of its own, with no tabs or address bar, and gets a shortcut on this computer. You can also choose Open Site as App from the page menu." => {
            "탭과 주소창 없이 자체 창으로 열리며 이 컴퓨터에 바로가기가 만들어집니다. 페이지 메뉴에서 사이트를 앱으로 열기를 선택해도 됩니다."
        }
        "Name" => "이름",
        "Address" => "주소",
        "Add" => "추가",
        "No apps yet" => "아직 앱이 없습니다",
        "Your apps" => "내 앱",
        "Open" => "열기",
        "Rename" => "이름 변경",
        "Rename this app" => "이 앱 이름 변경",
        "Save" => "저장",
        "Create shortcut" => "바로가기 만들기",
        "Remove" => "삭제",
        "Remove this app and its shortcut? The site and its data stay as they are." => {
            "이 앱과 바로가기를 삭제할까요? 사이트와 사이트 데이터는 그대로 유지됩니다."
        }
        "Links to other sites" => "다른 사이트로 연결되는 링크",
        "A link in an app that goes to another site opens in the browser window of this profile; the app stays where it was. Pages the app opens itself, such as a sign-in window, open over it." => {
            "앱에서 다른 사이트로 연결되는 링크는 이 프로필의 브라우저 창에서 열리고 앱은 그대로 유지됩니다. 로그인 창처럼 앱이 직접 여는 페이지는 앱 위에 열립니다."
        }
        // The status line.
        "This site cannot be opened as an app." => "이 사이트는 앱으로 열 수 없습니다.",
        "The app was removed." => "앱을 삭제했습니다.",
        "The apps changed meanwhile: nothing was done." => {
            "그 사이 앱 목록이 변경되어 아무 작업도 하지 않았습니다."
        }
        _ => return None,
    })
}

/// The Korean for a message of the status line that has a path or a reason in it.
pub(super) fn message(english: &str) -> Option<String> {
    const PATTERNS: &[(&str, &str, &str)] = &[
        ("The shortcut is at ", ".", "바로가기가 {}에 있습니다."),
        (
            "The shortcut could not be made: ",
            "",
            "바로가기를 만들 수 없습니다: {}",
        ),
        ("Could not open the app: ", "", "앱을 열 수 없습니다: {}"),
    ];
    PATTERNS.iter().find_map(|(start, end, korean)| {
        let middle = english.strip_prefix(start)?.strip_suffix(end)?;
        Some(korean.replace("{}", middle))
    })
}
