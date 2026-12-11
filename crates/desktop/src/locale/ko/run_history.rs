//! Korean for the agent's run history (Settings > System > Agent runs).

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "{} short task kept no steps" => "단계를 남기지 않은 짧은 작업 {}개",
        "{} short tasks kept no steps" => "단계를 남기지 않은 짧은 작업 {}개",
        "Answers given in one go, such as rewriting a selection or a question about your history, and runs that ended before their first step, are not listed." => {
            "선택한 글 다듬기나 방문 기록 질문처럼 한 번에 답한 작업과, 첫 단계 전에 끝난 실행은 목록에 표시하지 않습니다."
        }
        "It was answered in one go, or it ended before its first step." => {
            "한 번에 답했거나 첫 단계 전에 끝났습니다."
        }
        _ => return None,
    })
}
