use std::collections::VecDeque;

use browser_core::InternalUrl;
use engine_cef::InternalPage;

use super::{
    Pages,
    frame::{document, esc},
};

#[derive(Default)]
pub(super) struct Documents {
    next: u64,
    pages: VecDeque<(u64, String, String)>,
}

impl Pages {
    pub(crate) fn show_page_source(&self, address: &str, source: &str) -> String {
        let title = crate::locale::t("Page Source");
        let content = format!(
            "<h1>{}</h1><p>{}</p><pre style=\"white-space:pre-wrap;overflow-wrap:anywhere\">{}</pre>",
            esc(title),
            esc(address),
            esc(source)
        );
        self.lock()
            .context_documents
            .insert("page-source", title, content)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn show_page_qr(&self, address: &str, png: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut data = String::new();
        for byte in png {
            let _ = write!(data, "%{byte:02X}");
        }
        let title = crate::locale::t("QR Code");
        let content = format!(
            "<h1>{}</h1><img alt=\"{}\" style=\"width:min(320px,100%);height:auto;image-rendering:pixelated;background:white;padding:20px\" src=\"data:image/png,{data}\"><p style=\"overflow-wrap:anywhere\">{}</p>",
            esc(title),
            esc(crate::locale::t("QR code for this page")),
            esc(address),
        );
        self.lock()
            .context_documents
            .insert("page-qr", title, content)
    }
}

impl Documents {
    fn insert(&mut self, host: &str, title: &str, content: String) -> String {
        let id = self.next;
        self.next += 1;
        self.pages.push_back((id, title.into(), content));
        if self.pages.len() > 8 {
            self.pages.pop_front();
        }
        format!("sid://{host}/{id}")
    }

    pub(super) fn render(&self, url: &InternalUrl, light: bool) -> InternalPage {
        let record = url
            .path
            .parse::<u64>()
            .ok()
            .and_then(|id| self.pages.iter().find(|(key, _, _)| *key == id));
        let gone = format!(
            "<h1>{}</h1>",
            esc(crate::locale::t("This page is no longer available"))
        );
        let (status, title, content) = record
            .map_or((404, "Sid", gone.as_str()), |(_, title, content)| {
                (200, title.as_str(), content.as_str())
            });
        InternalPage {
            status,
            mime: "text/html".into(),
            body: document(light, title, content).into_bytes(),
            redirect: None,
        }
    }
}
