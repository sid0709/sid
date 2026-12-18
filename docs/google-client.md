# Sid's Google clients: Continue with Google

Sid has Google OAuth clients for one thing only: signing in to a Sid account with Google (Continue with Google), on
the Mac and on the iPhone. Google's apps (Gmail, Calendar, Drive, Docs, Sheets, Slides, Contacts) need no client of
Sid's: the agent reads them with the browser's own sign-in, and Settings > Connected Apps shows which accounts are
signed in (docs/connected-apps.md).

Until 2026-12-17 a third client let Settings connect a Google account for Gmail (`gmail.readonly`), Calendar
(`calendar.readonly`) and Sheets (`drive.file`), whose consent screen stayed in Testing. It is gone (Connected Apps'
step G4): a build no longer carries `SID_GOOGLE_CLIENT_ID` and `SID_GOOGLE_CLIENT_SECRET`, an account connected that way
is revoked at Google and forgotten the first time a window of such a build opens its private store, and the pair can be
deleted from the release runner's `.env` and from the Google Cloud project.

## Signing in to a Sid account with Google (the Mac's client)

Settings > Sid Account offers **Continue with Google** when the build carries a sign-in client
(`crates/desktop/src/services/google/identity.rs`; the design is `sid-server/docs/federated-sign-in.md`). It asks for
nothing but `openid email profile`, with the account server's nonce. Only the ID token is used, handed to the account server at once; nothing is kept.

1. In the Google Cloud project (Google Auth Platform: app name `Sid`, support email `sid@helpmesid.com`, home page
   `https://helpmesid.com`, privacy policy `https://helpmesid.com/privacy/`, terms `https://helpmesid.com/terms/`,
   authorized domain `helpmesid.com`), Clients > Create client > **Desktop app**. Keep its id and secret.
2. Its id goes into the account server's `SID_OIDC_GOOGLE_CLIENT_IDS` with the website's web client id, comma-separated
   (`sid-server/docs/deploy.md`).
3. **Release builds**: `SID_SIGNIN_GOOGLE_CLIENT_ID` and `SID_SIGNIN_GOOGLE_CLIENT_SECRET` in the release runner's
   `.env`: `packaging/release.py` hands both to the compiler, which builds them into the app (`option_env!`), so a Sid
   opened from Finder can sign in; `release.py check` says whether the build carries it. Google assumes a desktop app
   cannot keep its client secret, which is why it may ship inside the app; it is never committed to a repository.
   **Development**: export the two in the shell that starts Sid.
4. The consent screen's publishing status counts for the whole project. While it is in **Testing**, only its test users
   can sign in with Google, whatever the scopes; for everyone, publish it. Sign-in asks for no sensitive or restricted
   scope, so it needs no verification of its own. A project that still lists the Gmail, Calendar or Drive scopes of
   the old client would be verified for those when it is published: take them out of its Data access first.

Without the pair, the button does not show and Sid signs in with an email and a password as before.


### On iPhone and iPad (the iPhone's client)

The iPhone app's Settings > Sid Account offers **Continue with Google** too (`apps/ios/SID/Store/AccountGoogle.swift`,
`crates/mobile-bridge/src/sync/account_client/google.rs`). Google's page opens in `ASWebAuthenticationSession`; the
address carries PKCE and the account server's nonce, and Google sends the person back to the client's own scheme
(`com.googleusercontent.apps.<id>:/oauth2redirect`), which the session catches without an Info.plist entry. An iOS
client has no secret.

1. In the same project as the web client (the one whose consent screen is published for sign-in), Clients > Create
   client > **iOS**, bundle id `org.sid.browser`. Keep its id.
2. The id goes into `SID_GOOGLE_IOS_CLIENT_ID` in `apps/ios/Common.xcconfig` (a public value, like `SID_SERVER_URL`), and
   into the account server's `SID_OIDC_GOOGLE_CLIENT_IDS`, comma-separated with the others.
3. Without it the button does not show, as on the Mac.

A new iPhone gets the account key the way a Mac does: another device of the account opens the request and the person
compares the six digits on both, or types the recovery key or the account's password. The iPhone answers other
devices' requests and a deletion asked for on the website with sheets over the browser, after Face ID; an account made
with Google is deleted in the app after a fresh Google sign-in (Apple asks that an account made in an app can be
deleted in it).
