//! The identity providers a Sid account signs in with on this computer (`sid-server/docs/federated-sign-in.md`):
//! Google and Microsoft, each with its page in a tab of Sid's window. Whichever it is, a sign-in ends in the ID token
//! the account server takes.

use std::sync::atomic::AtomicBool;

use zeroize::Zeroizing;

use super::{google, microsoft, profile_picture};

/// A provider of this computer's sign-in, by its name on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
    Google,
    Microsoft,
}

impl Provider {
    /// Every provider, in the order their buttons show.
    pub(crate) const ALL: [Self; 2] = [Self::Google, Self::Microsoft];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.name() == name)
    }

    /// Whether this copy of Sid has a sign-in client for it (its button shows only then).
    pub(crate) fn available(self) -> bool {
        match self {
            Self::Google => google::sign_in_available(),
            Self::Microsoft => microsoft::available(),
        }
    }

    /// The providers whose buttons show: Sid accounts sign in only with a provider, and for now only with Google,
    /// until Microsoft's and Apple's sign-ins are finished (the owner's rule, 2026-12-15).
    pub(crate) const SHOWN: [Self; 1] = [Self::Google];

    /// The providers this copy of Sid offers: shown, and with a sign-in client in this build.
    pub(crate) fn offered() -> Vec<Self> {
        Self::SHOWN
            .into_iter()
            .filter(|provider| provider.available())
            .collect()
    }
}

/// A finished sign-in: the ID token for the account server, and the account's picture for the profile when the
/// provider has one.
pub(crate) struct SignedIn {
    pub(crate) id_token: Zeroizing<String>,
    pub(crate) picture: Option<String>,
}

/// One sign-in with a provider, from its page to its token.
pub(crate) enum IdentitySignIn {
    Google(google::IdentitySignIn),
    Microsoft(microsoft::IdentitySignIn),
}

impl IdentitySignIn {
    /// Prepares the sign-in for the account server's `nonce`; open `url` in a tab, then `finish`.
    pub(crate) fn begin(provider: Provider, nonce: &str) -> Result<Self, String> {
        Ok(match provider {
            Provider::Google => Self::Google(google::IdentitySignIn::begin(nonce)?),
            Provider::Microsoft => Self::Microsoft(microsoft::IdentitySignIn::begin(nonce)?),
        })
    }

    pub(crate) fn url(&self) -> &str {
        match self {
            Self::Google(sign_in) => &sign_in.url,
            Self::Microsoft(sign_in) => &sign_in.url,
        }
    }

    /// Waits for the provider to send the person back, and takes the token and the picture. The picture is fetched
    /// once, here; Microsoft's access token is dropped after it.
    pub(crate) fn finish(self, cancelled: &AtomicBool) -> Result<SignedIn, String> {
        Ok(match self {
            Self::Google(sign_in) => {
                let id_token = sign_in.finish(cancelled)?;
                let picture = profile_picture::google(&id_token);
                SignedIn { id_token, picture }
            }
            Self::Microsoft(sign_in) => {
                let tokens = sign_in.finish(cancelled)?;
                let picture = tokens
                    .access_token
                    .as_deref()
                    .and_then(|token| profile_picture::microsoft(token));
                SignedIn {
                    id_token: tokens.id_token,
                    picture,
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_go_by_their_wire_names() {
        for provider in Provider::ALL {
            assert_eq!(Provider::from_name(provider.name()), Some(provider));
        }
        assert_eq!(Provider::from_name("apple"), None);
        assert_eq!(Provider::ALL[0], Provider::Google);
    }
}
