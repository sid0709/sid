# Continue with Microsoft: Sid's Microsoft Entra app registration

Settings > Sid Account can sign in to a Sid account with a Microsoft account, as it does with Google
(`sid-server/docs/federated-sign-in.md` 4.11 has the design, `protocol.md` 14.8 the wire). Personal accounts
(Outlook.com, Hotmail, Xbox) and work or school accounts of any organization sign in; the owner chose both on
14 December 2026. The sign-in runs in a tab of Sid's window with PKCE (S256) and returns to a loopback address,
`http://localhost:<random port>/callback` (`crates/desktop/src/services/microsoft.rs`, sharing Google's listener in
`services/google/loopback.rs`). It asks for `openid email profile` and Microsoft Graph `User.Read`; the ID token goes to
the account server at once, and the Graph access token is used once, for the person's photo, and dropped.

Sync stays end-to-end encrypted: a second device that signs in with Microsoft still gets the account key only from
another device's approval (the six-digit code), the recovery key or the password.

## Make the registration (Azure portal)

One registration serves the Mac now and the iPhone and the website later.

1. portal.azure.com > **Microsoft Entra ID** > **App registrations** > **New registration**.
   - Name: `Sid`.
   - Supported account types: **Accounts in any organizational directory (Any Microsoft Entra ID tenant -
     Multitenant) and personal Microsoft accounts (e.g. Skype, Xbox)**.
   - Redirect URI: platform **Public client/native (mobile & desktop)**, value `http://localhost/callback`.
     Microsoft ignores the port of a localhost redirect, so the random port Sid listens on matches.
2. Overview: copy the **Application (client) ID** (a GUID). It is not a secret. There is no client secret to make:
   the registration is a public client.
3. **Authentication**: under "Mobile and desktop applications" the redirect `http://localhost/callback` is listed.
   Leave "Allow public client flows" off (Sid uses the authorization code flow, not the device code or password
   flows).
4. **API permissions**: Microsoft Graph > Delegated > `User.Read` is there by default; add `openid`, `email` and
   `profile` (Microsoft Graph > Delegated > OpenId permissions). No admin consent is needed for these.
5. **Token configuration** > Add optional claim > ID: `email` and `xms_edov`. `xms_edov` says that a work or school
   account's organization owns the address's domain; without it the server keeps no address for such accounts.
6. **Branding & properties**: name `Sid`, home page `https://browser.acornapply.com`, terms
   `https://browser.acornapply.com/terms/`, privacy `https://browser.acornapply.com/privacy/`, logo optional.
   Organizations that allow their users to consent only to apps of verified publishers ask an administrator first;
   **Publisher verification** (a Microsoft AI Cloud Partner Program id) removes that. Personal accounts are not
   affected.

## Where the id goes

1. **The account server**: append the id to `SID_OIDC_MICROSOFT_CLIENT_IDS` in `/etc/sid-server.env` and restart
   (back up the file first, as for the Google ids). `GET /v1/info` then lists `"microsoft"` among the providers.
   The server takes this only once it runs a build with Microsoft sign-in.
2. **Development**: `export SID_SIGNIN_MICROSOFT_CLIENT_ID=<the id>` before `cargo run`, or before building a bundle.
3. **Release builds**: `SID_SIGNIN_MICROSOFT_CLIENT_ID` in the release runner's `.env` (`docs/release-runner.md`);
   `packaging/release.py` hands it to the compiler.

Without the id the button does not show, and nothing else changes.
