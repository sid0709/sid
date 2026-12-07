pub(super) use profile_sync::bookmarks::{capture, materialize};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::account::tests::sample_account;
    use browser_core::{Bookmark, Link};

    #[test]
    fn nested_bookmark_moves_keep_the_record_id() {
        let ids = sample_account().record_ids();
        let link = Link::new("Link to move", "https://sid.example/");
        let folder = |pages| Bookmark::Folder {
            title: "Read".into(),
            pages,
            folders: Vec::new(),
        };
        let initial = [Bookmark::Page(link.clone()), folder(Vec::new())];
        let first = capture(&initial, &ids, std::iter::empty());
        let moved = [folder(vec![link])];
        let next = capture(&moved, &ids, first.iter());
        assert_eq!(next[1].id, first[0].id);
        assert_eq!(materialize(&next, &initial), moved);
    }

    #[test]
    fn an_orphaned_page_survives_a_folder_tombstone() {
        let ids = sample_account().record_ids();
        let page = Link::new("Page", "https://sid.example/");
        let tree = [Bookmark::Folder {
            title: "Folder".into(),
            pages: vec![page.clone()],
            folders: vec![],
        }];
        let records = capture(&tree, &ids, std::iter::empty());
        assert_eq!(materialize(&records[1..], &tree), [Bookmark::Page(page)]);
    }
}
