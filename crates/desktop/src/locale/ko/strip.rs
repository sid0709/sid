//! Korean for the strip of tabs and the toolbar as the canvas draws them: the words of the agent's
//! button, and the button of all bookmarks.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "All bookmarks" => "모든 북마크",
        "Needs you" => "확인 필요",
        "Hide the agent" => "에이전트 숨기기",
        "Open the agent" => "에이전트 열기",
        _ => return None,
    })
}
