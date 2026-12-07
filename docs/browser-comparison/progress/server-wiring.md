# Server features in Sid

The browser connects to a user-configured Sid service. The server and its deployment are tracked in the separate `sid-server` repository. The checks below use a disposable test account and two devices or profiles.

| ID | Name | Status | Changes | Remaining |
| --- | --- | --- | --- | --- |
| WP1 | Desktop account | partial (not run) | Profile-scoped settings, background account commands, OS keychain storage, sync policy, device management, recovery and reauthenticated deletion. Desktop account tests passed. | Exercise registration, recovery and device revocation with the deployed protocol. |
| WP2 | Profile sync | partial (not run) | Profile-backed sync store, stable record mappings, local settings allowlist and tombstones. Bookmarks, history, open tabs, settings, extension suggestions and reading list are connected. Password and address adapters are under verification. | Verify all collection types, concurrent edits, tombstones, offline replay and reconnect between two clients. |
| WP3 | Remote tabs and send-tab | partial (not run) | Device tab list with Open all, page, link and tab menus, account badge, received tabs and opt-in open/dismiss actions. Desktop inbox uses account events and validates HTTP(S) before opening. | Verify notification delivery, expiry and acknowledgement with two signed-in devices. |
| WP4 | Email aliases | partial (not run) | Scoped client and settings, forwarding-address verification, lifecycle controls, and CEF email-field suggestions and context menu. | Verify forwarding and email filling against the alias service. |
| WP5 | Crash reporting | partial (not run) | Local dump discovery, per-launch consent, pending management, multipart upload and packaging hooks for CEF configuration. | Verify a packaged build writes a local dump, then send one with explicit consent. |
| WP6 | IP protection | partial (not run) | Regular-profile CEF routing through an authenticated TLS `CONNECT` relay, tracker-only and all-traffic controls, and proxy conflict detection. | Verify route selection, token renewal and failure modes against a relay instance. |
| WP7 | Mobile account and sync | partial (not run) | Swift and Kotlin consume the shared account, open-tab snapshot and send-tab bridge. iOS compiled and linked. Android uses OkHttp, a Keystore-backed session, foreground and WorkManager fetches, and received-tab notifications. | Compile Android with its SDK and verify both platforms with the account service. Verify mobile library collections after integration. |

## Manual checks

1. **WP1.** In Account, register and save the recovery key, restart, change the password, recover with the saved key, revoke a second device, sign out everywhere and delete the test account. Try the same entry points under the organization policy and in private and guest windows.
2. **WP2.** Enable each collection intentionally. Create, edit, move and delete records on two online clients and repeat while one is offline. Verify both clients converge, password conflicts preserve both values, and local-only settings and private visits stay on the originating device.
3. **WP3.** Send a tab between the clients. Check its host and open or dismiss it from the incoming list. Confirm receipt acknowledgement, ordering and expiry.
4. **WP4.** Verify the forwarding address, create an alias in Settings, use an email field's suggestion and context menu, and send test mail through the alias. Disable and delete it, then try the same email field in a private window.
5. **WP5.** In a test profile, verify the packaging emits a local dump and offers consent on the next launch. Try one-time, persistent and denied consent, pending deletion and upload retry. Inspect the test server's annotations.
6. **WP6.** Check tracker-only and all-traffic routing, expired-token recovery, relay failure and the conflict with a manually configured proxy. Check private and guest window behavior from the same profile.
7. **WP7.** On each mobile platform, sign in, restart, sync while foregrounded and after backgrounding, and send and receive a tab with desktop. Check localized strings and private tab exclusion.
