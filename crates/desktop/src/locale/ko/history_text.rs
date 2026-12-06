pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Let Sid search the text of pages I visit" => "방문한 페이지의 본문을 Sid에서 검색",
        "Sid keeps readable page text on this device for 30 days. Private and guest visits are excluded." => {
            "Sid는 읽을 수 있는 페이지 본문을 이 기기에 30일간 보관합니다. 시크릿 및 게스트 방문은 제외됩니다."
        }
        "Pause page text indexing" => "페이지 본문 색인 일시중지",
        "Pause keeps the saved index until you resume or clear it." => {
            "일시중지하면 다시 시작하거나 지울 때까지 기존 색인이 유지됩니다."
        }
        "Pause indexing" => "색인 일시중지",
        "Sites to exclude from page text search" => "페이지 본문 검색에서 제외할 사이트",
        "Separate sites with a comma. Sid also excludes their subdomains." => {
            "사이트를 쉼표로 구분하세요. 하위 도메인도 제외됩니다."
        }
        "Excluded sites" => "제외 사이트",
        "Page text index" => "페이지 본문 색인",
        "{} KB on this device" => "이 기기에 {}KB 저장됨",
        "Clear index" => "색인 지우기",
        "Delete all saved page text for this profile?" => {
            "이 프로필에 저장된 모든 페이지 본문을 삭제할까요?"
        }
        "Page text index cleared." => "페이지 본문 색인을 지웠습니다.",
        "Could not clear the page text index." => "페이지 본문 색인을 지우지 못했습니다.",
        "When you ask, Sid shares matching excerpts and visit details with your selected AI model." => {
            "질문하면 Sid가 관련 본문 일부와 방문 정보를 선택한 AI 모델에 보냅니다."
        }
        _ => return None,
    })
}
