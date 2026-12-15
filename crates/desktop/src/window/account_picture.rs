//! The profile's picture follows the Sid account, as Chrome's follows the Google account: the picture of the Google
//! or Microsoft account a sign-in used (`services::profile_picture`) becomes the profile's once Sid is signed in, and
//! signing out takes it away. The profile's color stands for it again then.

use std::time::{Duration, Instant};

use gpui::Context;

use super::BrowserWindow;

/// How long a sign-in's picture waits for the account: a new device may wait for another device's approval.
const WAIT: Duration = Duration::from_secs(15 * 60);

/// A sign-in's picture on its way to the profile, and whether the account was signed in at the last look.
#[derive(Default)]
pub(super) struct AccountPicture {
    waiting: Option<(String, Instant)>,
    signed_in: Option<bool>,
}

/// What a look at the account does to the profile's picture.
#[derive(Debug, PartialEq)]
enum Change {
    Keep,
    Set(String),
    Clear,
}

impl AccountPicture {
    /// The picture of a sign-in that just finished, which becomes the profile's once the account is signed in.
    pub(in crate::window) fn wait(&mut self, picture: Option<String>) {
        self.waiting = picture.map(|picture| (picture, Instant::now()));
    }

    fn step(&mut self, signed_in: bool, now: Instant) -> Change {
        let was = self.signed_in.replace(signed_in);
        if self
            .waiting
            .as_ref()
            .is_some_and(|(_, since)| now.duration_since(*since) > WAIT)
        {
            self.waiting = None;
        }
        if signed_in {
            return match self.waiting.take() {
                Some((picture, _)) => Change::Set(picture),
                None => Change::Keep,
            };
        }
        // Only a sign-out seen here clears it: at launch the account may not be read yet.
        if was == Some(true) {
            Change::Clear
        } else {
            Change::Keep
        }
    }
}

impl BrowserWindow {
    /// Each poll: gives the profile the picture of the account it just signed in with, or takes it away at sign-out.
    pub(super) fn watch_account_picture(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.profile_id.filter(|_| self.account.is_some()) else {
            return;
        };
        let signed_in = self.signed_in_account().is_some();
        let picture = match self.account_picture.step(signed_in, Instant::now()) {
            Change::Keep => return,
            Change::Set(picture) => Some(picture),
            Change::Clear => None,
        };
        let current = crate::app::directory(cx)
            .get(id)
            .and_then(|profile| profile.picture.as_ref());
        if current != picture.as_ref() {
            let _ = crate::app::update_profiles(cx, |profiles| profiles.set_picture(id, picture));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_waits_for_the_account_and_goes_with_the_sign_out() {
        let start = Instant::now();
        let mut picture = AccountPicture::default();
        // At launch, signed out or not read yet: nothing changes.
        assert_eq!(picture.step(false, start), Change::Keep);
        picture.wait(Some("AAAA".into()));
        // A device waiting for approval is not signed in yet.
        assert_eq!(picture.step(false, start), Change::Keep);
        assert_eq!(picture.step(true, start), Change::Set("AAAA".into()));
        assert_eq!(picture.step(true, start), Change::Keep);
        assert_eq!(picture.step(false, start), Change::Clear);
        assert_eq!(picture.step(false, start), Change::Keep);
    }

    #[test]
    fn a_picture_that_waited_too_long_is_dropped_and_a_signed_in_launch_keeps_its_own() {
        let start = Instant::now();
        let mut picture = AccountPicture::default();
        picture.wait(Some("AAAA".into()));
        assert_eq!(picture.step(false, start + WAIT * 2), Change::Keep);
        assert_eq!(picture.step(true, start + WAIT * 2), Change::Keep);
        let mut launch = AccountPicture::default();
        assert_eq!(launch.step(true, start), Change::Keep);
    }
}
