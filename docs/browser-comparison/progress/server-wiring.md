# Server features in Sid

The browser connects to a user-configured Sid service. The server and its deployment are tracked in the separate `sid-server` repository. The checks below use a disposable test account and two devices or profiles.

| ID | Name | Status | Changes | Remaining |
| --- | --- | --- | --- | --- |
| WP1 | Desktop account | partial (not run) | Profile-scoped settings, background account commands, OS keychain storage, sync policy, device management, recovery and reauthenticated deletion. Desktop account tests passed. | Exercise registration, recovery and device revocation with the deployed protocol. |
| WP2 | Profile sync | partial (not run) | Desktop `SyncStore` and record adapters are under integration. | Verify collection coverage, conflicts, tombstones, edit replay and reconnect with two clients. |
| WP3 | Remote tabs and send-tab | partial (not run) | Account inbox and tab record integration are under development. | Verify sending, receiving, expiry and the UI that opens incoming HTTP(S) addresses. |
| WP4 | Email aliases | partial (not run) | Scoped client, settings and email field hooks are under integration. | Verify forwarding, verification and automatic filling against the alias service when available. |
| WP5 | Crash reporting | partial (not run) | Consent, pending dump discovery, upload handling and CEF configuration are under integration. | Verify local recording and packaging, then send a report with explicit consent. |
| WP6 | IP protection | partial (not run) | Relay mode and scoped connectivity are under integration. | Verify route selection, token renewal and failure modes against a relay instance. |
| WP7 | Mobile account and sync | blocked | iOS and Android currently depend on the new account and sync integration. | Wire and verify credentials, foreground and background sync, and send-tab on mobile. |

## Manual checks

1. **WP1.** In Account, register and save the recovery key, restart, change the password, recover with the saved key, revoke a second device, sign out everywhere and delete the test account. Try the same entry points under the organization policy and in private and guest windows.
2. **WP2.** Enable each collection intentionally. Create, edit, move and delete records on two online clients and repeat while one is offline. Verify both clients converge, password conflicts preserve both values, and local-only settings and private visits stay on the originating device.
3. **WP3.** Send a tab between the clients. Check its host and open or dismiss it from the incoming list. Confirm receipt acknowledgement, ordering and expiry.
4. **WP4.** Verify the forwarding address, create an alias in Settings, use an email field's suggestion and context menu, and send test mail through the alias. Disable and delete it, then try the same email field in a private window.
5. **WP5.** In a test profile, verify the packaging emits a local dump and offers consent on the next launch. Try one-time, persistent and denied consent, pending deletion and upload retry. Inspect the test server's annotations.
6. **WP6.** Check tracker-only and all-traffic routing, expired-token recovery, relay failure and the conflict with a manually configured proxy. Check private and guest window behavior from the same profile.
7. **WP7.** On each mobile platform, sign in, restart, sync while foregrounded and after backgrounding, and send and receive a tab with desktop. Check localized strings and private tab exclusion.
