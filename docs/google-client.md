# Gmail and Calendar: Sid's Google client

Settings can connect a Google account so that Sid reads Gmail (`gmail.readonly`) and Calendar (`calendar.readonly`),
with `openid email` for the account's address. The sign-in runs in the default browser with PKCE (S256) and returns to
a loopback address, `http://127.0.0.1:<random port>/callback` (`crates/desktop/src/services/google.rs`,
`google/loopback.rs`). The tokens stay on the Mac.

## Make the client (Google Cloud console)

1. APIs & Services > Library: enable the **Gmail API** and the **Google Calendar API**.
2. Google Auth Platform (the OAuth consent screen) > Branding:
   - app name `Sid`, user support email `sid@acornapply.com`
   - home page `https://browser.acornapply.com`
   - privacy policy `https://browser.acornapply.com/privacy/`, terms of service `https://browser.acornapply.com/terms/`
   - authorized domain `acornapply.com`
3. Audience: External. While the app is in **Testing**, only the test users listed there (at most 100) can connect,
   and Google lets their refresh tokens last 7 days, so they connect again every week.
4. Data access: add the four scopes above. `gmail.readonly` is a restricted scope and `calendar.readonly` a sensitive
   one, so publishing the app to Production needs Google's verification; for restricted scopes Google may also ask for
   a security assessment.
5. Clients > Create client > **Desktop app**. It takes no origins and no redirect addresses: a desktop client accepts
   any loopback port. Keep the client id and secret it shows.

## Where the values go

- **Release builds**: `SID_GOOGLE_CLIENT_ID` and `SID_GOOGLE_CLIENT_SECRET` go in the release runner's `.env`
  (docs/release-runner.md). `packaging/release.py` hands both to the compiler, which builds them into the app
  (`option_env!`), so a Sid opened from Finder can connect. `release.py check` says whether the build carries a client
  and stops when only one of the two is set. Google assumes that a desktop app cannot keep its client secret, which is
  why it may ship inside the app; it is still never committed to a repository.
- **Development**: export the two variables in the shell that starts Sid. A pair in the environment at run time wins
  over the built-in one, and the id and secret are always taken together from the same place.
- With neither, connecting fails with "Configure SID_GOOGLE_CLIENT_ID and SID_GOOGLE_CLIENT_SECRET for a Google desktop
  OAuth client."

## Signing in to a Sid account with Google (a second client)

Settings > Sid Account offers **Continue with Google** when the build carries a sign-in client
(`crates/desktop/src/services/google/identity.rs`; the design is `sid-server/docs/federated-sign-in.md`). It is a
client of its own, never the Gmail one, so that signing in asks for nothing but `openid email profile`, with the
account server's nonce. Only the ID token is used, handed to the account server at once; nothing is kept.

1. In the same Google Cloud project, Clients > Create client > **Desktop app** again (a second one). Keep its id and
   secret.
2. Its id goes into the account server's `SID_OIDC_GOOGLE_CLIENT_IDS` with the website's web client id, comma-separated
   (`sid-server/docs/deploy.md`).
3. **Release builds**: `SID_SIGNIN_GOOGLE_CLIENT_ID` and `SID_SIGNIN_GOOGLE_CLIENT_SECRET` in the release runner's
   `.env`, built in the same way as the Gmail pair; `release.py check` says whether the build carries it.
   **Development**: export the two in the shell that starts Sid.
4. The consent screen's publishing status counts for the whole project. While it is in **Testing**, only its test users
   can sign in with Google, whatever the scopes; for everyone, publish it. Sign-in asks for no sensitive or restricted
   scope, so it needs no verification of its own, but a project that also lists the Gmail scopes is verified for those
   when it is published (step 4 above). Keeping sign-in in a project of its own avoids that wait; then make the web
   client there too, and list both ids in `SID_OIDC_GOOGLE_CLIENT_IDS`.

Without the pair, the button does not show and Sid signs in with an email and a password as before.


### On iPhone and iPad (a third client)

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
