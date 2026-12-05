//! Bookmarks as the HTML file every browser imports (the Netscape bookmark format): folders as
//! `<H3>` headings with their pages in a `<DL>` under them.

use super::{Bookmark, Link};

/// The profile's bookmarks as a bookmarks HTML file.
pub fn bookmarks_html(bookmarks: &[Bookmark]) -> String {
    let mut html = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
         <!-- This is an automatically generated file.\n     It will be read and overwritten.\n     DO NOT EDIT! -->\n\
         <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    for bookmark in bookmarks {
        match bookmark {
            Bookmark::Page(page) => link(&mut html, page, 1),
            Bookmark::Folder { title, pages } => {
                html.push_str(&format!(
                    "    <DT><H3>{}</H3>\n    <DL><p>\n",
                    escape(title)
                ));
                for page in pages {
                    link(&mut html, page, 2);
                }
                html.push_str("    </DL><p>\n");
            }
        }
    }
    html.push_str("</DL><p>\n");
    html
}

fn link(html: &mut String, page: &Link, depth: usize) {
    html.push_str(&format!(
        "{}<DT><A HREF=\"{}\">{}</A>\n",
        "    ".repeat(depth),
        escape(&page.url),
        escape(if page.title.is_empty() {
            &page.url
        } else {
            &page.title
        })
    ));
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_become_a_netscape_file() {
        let html = bookmarks_html(&[
            Bookmark::Page(Link::new("A & B", "https://example.org/?a=1&b=\"2\"")),
            Bookmark::Folder {
                title: "<Work>".into(),
                pages: vec![Link::new("", "https://work.example/")],
            },
        ]);
        assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(html.contains(
            "    <DT><A HREF=\"https://example.org/?a=1&amp;b=&quot;2&quot;\">A &amp; B</A>\n"
        ));
        assert!(html.contains("    <DT><H3>&lt;Work&gt;</H3>\n    <DL><p>\n"));
        assert!(
            html.contains(
                "        <DT><A HREF=\"https://work.example/\">https://work.example/</A>\n"
            )
        );
        assert!(html.trim_end().ends_with("</DL><p>"));
    }
}
