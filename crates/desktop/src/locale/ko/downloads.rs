//! Korean for the toolbar's list of downloads (Chrome's download bubble: "최근 다운로드 기록").

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Recent download history" => "최근 다운로드 기록",
        "Full download history" => "전체 다운로드 기록",
        "No downloads in the last day." => "최근 하루 동안 다운로드한 파일이 없습니다.",
        "Starting…" => "시작하는 중…",
        "1 second left" => "1초 남음",
        "{} seconds left" => "{}초 남음",
        "1 minute left" => "1분 남음",
        "{} minutes left" => "{}분 남음",
        "1 hour left" => "1시간 남음",
        "{} hours left" => "{}시간 남음",
        "Just now" => "방금",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn the_time_left_keeps_its_place_for_the_number() {
        for template in ["{} seconds left", "{} minutes left", "{} hours left"] {
            assert!(
                word(template).is_some_and(|korean| korean.contains("{}")),
                "{template}"
            );
        }
    }
}
