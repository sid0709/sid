use super::{Link, Profile};
use crate::{NEW_TAB, web_address};

impl Profile {
    pub fn save_to_reading_list(&mut self, title: &str, address: &str) -> bool {
        let Some(url) = web_address(address).filter(|url| url != NEW_TAB) else {
            return false;
        };
        if self.reading_list.iter().any(|page| page.url == url) {
            return false;
        }
        self.reading_list.insert(0, Link::new(title, url));
        true
    }

    pub fn remove_from_reading_list(&mut self, address: &str) {
        self.reading_list.retain(|page| page.url != address);
    }
}
