//! Texts that Settings drawn in GPUI says, which the pages it replaced did not have or said in
//! their scripts: the Memory Vault's list and its sheets, the model key's check, the search over
//! the rows of Settings, and the message of a Settings address shown in a split view.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Check and Keep" => "확인 후 저장",
        "Try another word, or look through the sections on the left." => {
            "다른 단어로 검색하거나 왼쪽의 섹션을 둘러보세요."
        }
        "Files…" => "파일…",
        "Folder…" => "폴더…",
        "From Another Profile" => "다른 프로필에서",
        "Memo" => "설명",
        "Analyze again" => "다시 분석",
        "Analyzed" => "분석됨",
        "Remove from the vault" => "보관함에서 삭제",
        "Remove this folder and everything in it from the vault" => {
            "이 폴더와 그 안의 모든 항목을 보관함에서 삭제"
        }
        "Saved in the Keychain. Type to replace it." => {
            "키체인에 저장되어 있습니다. 바꾸려면 입력하세요."
        }
        "The value, kept in the macOS Keychain" => "macOS 키체인에 보관될 값",
        "Name. A / puts it in a folder, like Answers/Why remote" => {
            "이름. /를 쓰면 폴더에 넣을 수 있습니다. 예: 답변/원격 근무 이유"
        }
        "Private: the agent never reads it, and asks you before it types it" => {
            "비공개: 에이전트가 읽지 않으며, 입력하기 전에 먼저 물어봅니다"
        }
        "Nothing here yet. Add a note, import files or a folder, or drop them on this card." => {
            "아직 아무것도 없습니다. 메모를 추가하거나, 파일이나 폴더를 가져오거나, 이 카드에 끌어다 놓으세요."
        }
        "The copy is missing from the vault’s folder. Remove this file and import it again." => {
            "보관함 폴더에 사본이 없습니다. 이 파일을 삭제한 뒤 다시 가져오세요."
        }
        "No memo yet. Type one line on what this file is." => {
            "아직 설명이 없습니다. 이 파일이 무엇인지 한 줄로 입력하세요."
        }
        "Settings can’t be shown beside another page. Close the split view to use it." => {
            "설정은 다른 페이지 옆에 표시할 수 없습니다. 분할 보기를 닫고 사용하세요."
        }
        _ => return None,
    })
}
