//! Korean for the puzzle piece's menu, as Chrome's: the extensions that can see and change the
//! site the page is on, the ones that ask to, and the ones that need no access.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Full access" => "전체 액세스",
        "These extensions can see and change information on this site." => {
            "이 사이트의 정보를 보고 변경할 수 있는 확장 프로그램입니다."
        }
        "Access requested" => "액세스 요청됨",
        "To give an extension access to this site, click it." => {
            "확장 프로그램을 클릭하면 이 사이트에 액세스할 수 있게 됩니다."
        }
        "No access needed" => "액세스 필요 없음",
        "These extensions don't need to see and change information on this site." => {
            "이 사이트의 정보를 보거나 변경하지 않는 확장 프로그램입니다."
        }
        "Turned off" => "사용 중지됨",
        "Turn them on in Manage Extensions." => "확장 프로그램 관리에서 다시 켤 수 있습니다.",
        "{} was added" => "{} 추가됨",
        "Pin it to keep its button on the toolbar." => "고정하면 버튼이 툴바에 표시됩니다.",
        "It works on the pages you open now." => "지금부터 여는 페이지에서 작동합니다.",
        "Pin to Toolbar" => "툴바에 고정",
        "Unpin from Toolbar" => "툴바에서 고정 해제",
        "Options" => "옵션",
        "Manage Extension" => "확장 프로그램 관리",
        _ => return None,
    })
}
