//! Korean for copying from the agent panel, the count of a task, and the Edit menu.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The menu bar's Edit, which is not the "Edit" of a setting that can be changed.
        "menu|Edit" => "편집",
        // The copy button under a message.
        "Copied" => "복사됨",
        // The line under a task's answer, and the length of time it tells.
        "Took {}" => "소요 시간 {}",
        "Failed after {}" => "{} 후 실패",
        "Stopped after {}" => "{} 후 중지됨",
        "{}h {}m {}s" => "{}시간 {}분 {}초",
        "{}m {}s" => "{}분 {}초",
        "{}s" => "{}초",
        // The agent's tool that reads the computer's clock, as the panel names it.
        "Current time" => "현재 시각",
        _ => return None,
    })
}
