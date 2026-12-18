//! Korean for the agent's panel as the canvas draws it: its header, its tools and its words.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Agent" => "에이전트",
        "Sees" => "보는 중:",
        "Sees this tab" => "이 탭을 보는 중",
        "Download logs" => "로그 내려받기",
        "Earlier chats" => "이전 대화",
        "New chat" => "새 대화",
        "Full Agent mode" => "풀 에이전트 모드",
        "Chat" => "대화",
        "Runs" => "실행 기록",
        _ => return None,
    })
}
