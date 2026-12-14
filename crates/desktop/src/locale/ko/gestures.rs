//! Korean for the pointer and key gestures of the Mac: links held to preview them, ⌘Q held to
//! quit, and the tab overview a pinch opens.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Preview links by holding them" => "링크를 길게 눌러 미리보기",
        "Press and hold a link for a moment, or click it with Shift and Option, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same." => {
            "링크를 잠시 길게 누르거나 Shift와 Option을 누른 채 클릭하면 지금 페이지를 떠나지 않고 페이지 위에 뜨는 미리보기 창에서 볼 수 있습니다. 링크 메뉴의 ‘링크 미리보기’와 같습니다."
        }
        "Press and hold a link for a moment, or click it with Shift and Alt, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same." => {
            "링크를 잠시 길게 누르거나 Shift와 Alt를 누른 채 클릭하면 지금 페이지를 떠나지 않고 페이지 위에 뜨는 미리보기 창에서 볼 수 있습니다. 링크 메뉴의 ‘링크 미리보기’와 같습니다."
        }
        "Hold ⌘Q to Quit" => "종료하려면 ⌘Q를 길게 누르세요",
        "Hold ⌘Q to quit" => "⌘Q를 길게 눌러 종료",
        "Sid quits only when ⌘Q is held down for a moment, so a stray press does not close every window. Quit Sid in the menu still quits at once." => {
            "⌘Q를 잠시 길게 누르고 있을 때만 Sid를 종료하므로, 실수로 눌러도 모든 창이 닫히지 않습니다. 메뉴의 ‘Sid 종료’는 바로 종료합니다."
        }
        "Show All Tabs" => "모든 탭 보기",
        "1 Tab" => "탭 1개",
        "{} Tabs" => "탭 {}개",
        _ => return None,
    })
}
