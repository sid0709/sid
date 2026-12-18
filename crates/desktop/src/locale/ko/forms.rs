//! Korean for the titles of the small forms the browser's popups ask a line or two of text in
//! (`chrome/popup/form.rs`); their labels and buttons are words Settings has already.

pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        "Name Window" => "창 이름 지정",
        "New Bookmark" => "새 북마크",
        "Edit Bookmark" => "북마크 수정",
        "Rename Bookmark" => "북마크 이름 바꾸기",
        "New Bookmark Folder" => "새 북마크 폴더",
        "New Workspace" => "새 작업 공간",
        "Pin a Favorite" => "즐겨찾기 고정",
        _ => return None,
    })
}
