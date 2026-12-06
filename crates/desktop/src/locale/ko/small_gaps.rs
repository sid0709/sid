pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "This tab was unloaded to save memory" => {
            "메모리를 확보하기 위해 이 탭을 일시 중지했습니다"
        }
        _ => return None,
    })
}
