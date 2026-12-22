//! Korean for the card of a run in the agent's panel (`sidebar/run_card/says.rs`).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Working · step {} of {}" => "작업 중 · {}/{}단계",
        "Needs your answer" => "답변 필요",
        "Needs your permission" => "허용 필요",
        "Your turn" => "직접 할 차례",
        "You have the tab" => "직접 조작하는 중",
        "Couldn’t finish" => "끝내지 못함",
        "Show its tab" => "작업 중인 탭 보기",
        "Watch in Full Agent" => "풀 에이전트에서 보기",
        "Show the step" => "단계 보기",
        "Show all {} steps" => "단계 {}개 모두 보기",
        "Hide the steps" => "단계 접기",
        "{} earlier step" | "{} earlier steps" => "이전 단계 {}개",
        "Show the record" => "전체 기록 보기",
        "Hide the record" => "전체 기록 접기",
        "{} earlier line" | "{} earlier lines" => "이전 줄 {}개",
        "You said {}" => "내가 한 말: {}",
        _ => return None,
    })
}
