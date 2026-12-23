//! Korean for the pieces of a task that are worked on side by side: their card in the chat (`sidebar/crew.rs`), and what
//! the harness says of them.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "{} of {} done" => "{}/{}개 완료",
        "{}: {} of {} done" => "{}: {}/{}개 완료",
        "Show all {}" => "{}개 모두 보기",
        "Show fewer" => "접기",
        "Side by side" => "동시에 진행",
        "Working on {} parts side by side: {}" => "작업 {}개를 동시에 진행하는 중: {}",
        "Parts of the task, side by side" => "동시에 진행하는 작업",
        "{} of {} done · {} at work" => "{}/{}개 완료 · {}개 작업 중",
        "{}: {} Your answer counts for the other parts too." => {
            "{}: {} 답은 나머지 작업에도 함께 적용됩니다."
        }
        "Its tab was closed." => "작업하던 탭이 닫혔습니다.",
        _ => return None,
    })
}
