//! Korean for Collections: the page menu's items, the Collections page and its status line, in
//! the words Chrome, Edge and Whale use.

/// The Korean for a text of those.
pub(super) fn word(english: &str) -> Option<&'static str> {
    Some(match english {
        // The page menu and the places that open the page. The title of the top folder of the
        // bookmarks is the same word, so a profile made in Korean finds its collections.
        "Collections" => "컬렉션",
        "New collection" => "새 컬렉션",
        "Add Selection to Collection" => "선택 항목을 컬렉션에 추가",
        "Add Link to Collection" => "링크를 컬렉션에 추가",
        "Add Image to Collection" => "이미지를 컬렉션에 추가",
        "Add Page to Collection" => "페이지를 컬렉션에 추가",
        "New Collection" => "새 컬렉션",
        "Show Collections" => "컬렉션 보기",
        // The status line.
        "Only web pages can be added to a collection." => {
            "웹 페이지만 컬렉션에 추가할 수 있습니다."
        }
        "Added to the collection." => "컬렉션에 추가했습니다.",
        "The collection could not take it: it is full, or it was changed meanwhile." => {
            "컬렉션에 추가할 수 없습니다. 가득 찼거나 그 사이 변경되었습니다."
        }
        "Collections updated." => "컬렉션을 업데이트했습니다.",
        "The collections changed meanwhile: nothing was done." => {
            "그 사이 컬렉션이 변경되어 아무 작업도 하지 않았습니다."
        }
        "The collection is on the clipboard as Markdown." => {
            "컬렉션을 Markdown으로 클립보드에 복사했습니다."
        }
        // The page.
        "Pages, text and pictures kept together, each with a note." => {
            "페이지, 텍스트, 이미지를 메모와 함께 모아 둡니다."
        }
        "Collections are not kept in a private window" => {
            "시크릿 창에서는 컬렉션이 저장되지 않습니다"
        }
        "What is added there would be lost when the window closes. Use a regular window." => {
            "여기에 추가한 항목은 창을 닫으면 사라집니다. 일반 창을 사용하세요."
        }
        "A place to keep pages, text and pictures together, each with a note." => {
            "페이지, 텍스트, 이미지를 메모와 함께 한곳에 모아 두는 공간입니다."
        }
        "Collection name" => "컬렉션 이름",
        "Create" => "만들기",
        "No collections yet" => "아직 컬렉션이 없습니다",
        "Right-click a page, a link, a picture or selected text and choose Add to Collection." => {
            "페이지, 링크, 이미지 또는 선택한 텍스트를 마우스 오른쪽 버튼으로 클릭한 다음 컬렉션에 추가를 선택하세요."
        }
        "Every collection" => "모든 컬렉션",
        "Write them to a file, or copy them as text. Markdown and HTML are for reading, CSV is for a spreadsheet." => {
            "파일로 저장하거나 텍스트로 복사합니다. Markdown과 HTML은 읽기용, CSV는 스프레드시트용입니다."
        }
        "Markdown" => "Markdown",
        "HTML" => "HTML",
        "CSV" => "CSV",
        "Copy as Markdown" => "Markdown으로 복사",
        "{} item" => "항목 {}개",
        "{} items" => "항목 {}개",
        "Rename" => "이름 변경",
        "Rename this collection" => "이 컬렉션 이름 변경",
        "Save" => "저장",
        "Export" => "내보내기",
        "Export this collection" => "이 컬렉션 내보내기",
        "Write it to a file, or copy it as text." => "파일로 저장하거나 텍스트로 복사합니다.",
        "Move up" => "위로 이동",
        "Move down" => "아래로 이동",
        "Delete" => "삭제",
        "Delete this collection and everything in it?" => {
            "이 컬렉션과 안에 있는 모든 항목을 삭제할까요?"
        }
        "Nothing here yet" => "아직 항목이 없습니다",
        "Add pages, text or pictures from the page menu." => {
            "페이지 메뉴에서 페이지, 텍스트, 이미지를 추가하세요."
        }
        "Drag to change the order" => "드래그하여 순서 변경",
        "Page" => "페이지",
        "Text" => "텍스트",
        "Picture" => "이미지",
        "Edit" => "수정",
        "Edit this item" => "이 항목 수정",
        "Share" => "공유",
        "Remove" => "삭제",
        "Note" => "메모",
        "Write a note" => "메모 작성",
        "Title" => "제목",
        "Keep it here" => "여기에 유지",
        "Move to another collection" => "다른 컬렉션으로 이동",
        _ => return None,
    })
}

/// The Korean for a message of the status line that has a name or a path in it.
pub(super) fn message(english: &str) -> Option<String> {
    const PATTERNS: &[(&str, &str, &str)] = &[
        (
            "Collection exported to ",
            ".",
            "컬렉션을 {}(으)로 내보냈습니다.",
        ),
        (
            "The collection could not be exported: ",
            "",
            "컬렉션을 내보낼 수 없습니다: {}",
        ),
        (
            "Could not share this page: ",
            "",
            "이 페이지를 공유할 수 없습니다: {}",
        ),
    ];
    PATTERNS.iter().find_map(|(start, end, korean)| {
        let middle = english.strip_prefix(start)?.strip_suffix(end)?;
        Some(korean.replace("{}", middle))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_folder_has_the_same_title_in_the_menus_and_in_the_model() {
        assert_eq!(
            word("Collections"),
            Some(browser_core::collections::ROOT_TITLES[1])
        );
    }

    #[test]
    fn messages_with_a_path_or_a_reason_follow_their_pattern() {
        assert_eq!(
            message("Collection exported to /Users/me/Trips.md.").as_deref(),
            Some("컬렉션을 /Users/me/Trips.md(으)로 내보냈습니다.")
        );
        assert_eq!(
            message("Could not share this page: denied").as_deref(),
            Some("이 페이지를 공유할 수 없습니다: denied")
        );
        assert_eq!(message("Something else"), None);
    }
}
