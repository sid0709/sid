# Google Web Risk in Sid

Sid uses Google Cloud Web Risk v1 for the optional commercial-release provider. The [Safe Browsing terms](https://developers.google.com/safe-browsing/terms) reserve the Safe Browsing API for non-commercial use unless Google grants a separate agreement. Web Risk is available for commercial use, and its [Update API](https://docs.cloud.google.com/web-risk/docs/update-api) supports local URL matching.

Settings → Privacy and security → Warn about dangerous sites accepts a key for the user's Google Cloud project. Restrict the key to Web Risk in that project. The key is kept in the OS credential store for this profile. Turning Web Risk off removes its key and stops updates and lookups. The existing URLhaus and OpenPhish public lists remain available as the standard warning source.

Sid downloads the malware and social-engineering prefix lists, verifies their checksums, and keeps them in the profile's `WebRisk` directory. Sid computes SHA-256 hashes locally. Only a prefix already present in a downloaded list can be submitted for confirmation. Google receives the prefix, the API key in an HTTPS request header, and standard connection metadata. Profile proxies carry these requests when configured. No Web Risk requests are made for private or guest navigations, subresources, or local addresses. Google Cloud [may charge for requests](https://cloud.google.com/web-risk/pricing) to the user's project.

Sid checks confirmed full hashes against Google's expiry times. A local prefix by itself never triggers a warning. The [Web Risk advisory](https://docs.cloud.google.com/web-risk/docs/advisory) appears only for a current confirmation in the browsing context that asked Google. The warning uses qualified language and links to information about the relevant threat. Google can miss a risky site or flag a safe one. If a check times out, the navigation continues with the existing public-feed protection.

Initial requests are spread over the first minute. Requests also respect Google’s minimum waits and use exponential backoff after failures. A new profile may take a minute before the first download begins. [Request frequency](https://docs.cloud.google.com/web-risk/docs/request-frequency)

## Manual checks

1. In a regular test profile, open Privacy and security and confirm that Web Risk starts off. Paste an API key for a Google Cloud project with Web Risk enabled. Reopen the panel to see whether both lists reached the ready state. Restart Sid and check that the key field starts empty while the provider stays enabled.
2. In a disposable test profile, use the demonstration URL from [Google's Web Risk guide](https://docs.cloud.google.com/web-risk/docs/lookup-api) to verify a qualified warning and working advisory links. Verify Back to safety and Visit this site anyway. Confirm that public-list warnings omit Google attribution.
3. In a traffic monitor, verify that the credential is only in the HTTPS request header and that confirmations contain a hash prefix without the full URL. Retest with private and guest windows and a proxied profile. Disable the feature and confirm that subsequent navigations make no Web Risk requests.
