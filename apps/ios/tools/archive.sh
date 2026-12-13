#!/bin/sh
# Archives the iPhone app (with its share extension and widgets) and exports an .ipa for App Store Connect, signed by a
# paid team. Nothing leaves this Mac unless --upload is given. By hand, an upload to App Store Connect (and so to
# TestFlight) is the owner's step, asked for each time; .github/workflows/testflight.yml runs it with --upload after a
# merge to main that changes the iPhone app, which the owner agreed to on 2026-12-13.
#
#   apps/ios/tools/archive.sh            archive and export: target/ios/<version>-<build>/SID.xcarchive and SID.ipa
#   apps/ios/tools/archive.sh --upload   archive, then export straight to App Store Connect
#
# Settings, from the environment (nothing secret is written anywhere). Without them the release takes Sid's own team,
# bundle id and account server from Common.xcconfig, never from the git-ignored Local.xcconfig, which is for
# development builds (another team, a bundle id of its own, a test server):
#   SID_IOS_TEAM          the paid team's id; else DEVELOPMENT_TEAM in Common.xcconfig
#   SID_IOS_BUNDLE_ID     the app's bundle id (the extensions add .share and .widgets); else SID_BUNDLE_ID in
#                         Common.xcconfig
#   SID_IOS_SERVER_URL    the account server the app offers; else SID_SERVER_URL in Common.xcconfig
#   SID_IOS_CAPABILITIES  push (the default here) or browser, once Apple has granted the team the default-browser
#                         entitlement; none only for a team without push
#   ASC_KEY_PATH, ASC_KEY_ID, ASC_ISSUER_ID
#                         an App Store Connect API key (.p8 path, key id, issuer id), so that xcodebuild may register
#                         the bundle ids and make the profiles (-allowProvisioningUpdates) without Xcode's sign-in, and
#                         upload with --upload. Without them Xcode's own signed-in account is used.
set -eu

upload=false
case "${1:-}" in
    --upload) upload=true ;;
    "") ;;
    *) echo "Usage: $0 [--upload]" >&2; exit 2 ;;
esac

root="$(CDPATH='' cd -- "$(dirname -- "$0")/../../.." && pwd)"
ios="$root/apps/ios"
setting() { sed -n "s/^$1 *= *//p" "$2" 2>/dev/null | tail -1; }
common="$ios/Common.xcconfig"
version="$(setting MARKETING_VERSION "$common")"
build="$(setting CURRENT_PROJECT_VERSION "$common")"
team="${SID_IOS_TEAM:-$(setting DEVELOPMENT_TEAM "$common")}"
bundle="${SID_IOS_BUNDLE_ID:-$(setting SID_BUNDLE_ID "$common")}"
server="${SID_IOS_SERVER_URL:-$(setting SID_SERVER_URL "$common")}"
capabilities="${SID_IOS_CAPABILITIES:-push}"
out="$root/target/ios/$version-$build"

if [ -z "$team" ] || [ -z "$bundle" ]; then
    echo "No team or bundle id: set SID_IOS_TEAM and SID_IOS_BUNDLE_ID, or keep them in apps/ios/Common.xcconfig." >&2
    exit 1
fi
auth=""
if [ -n "${ASC_KEY_PATH:-}" ]; then
    : "${ASC_KEY_ID:?ASC_KEY_ID is needed with ASC_KEY_PATH}" "${ASC_ISSUER_ID:?ASC_ISSUER_ID is needed with ASC_KEY_PATH}"
    auth="-authenticationKeyPath $ASC_KEY_PATH -authenticationKeyID $ASC_KEY_ID -authenticationKeyIssuerID $ASC_ISSUER_ID"
fi

echo "Sid $version ($build) for team $team, bundle id $bundle, capabilities $capabilities"
"$ios/prepare.sh" device
mkdir -p "$out"

# shellcheck disable=SC2086 # $auth is a list of flags
xcodebuild archive -project "$ios/SID.xcodeproj" -scheme SID -configuration Release \
    -destination 'generic/platform=iOS' -archivePath "$out/SID.xcarchive" \
    DEVELOPMENT_TEAM="$team" SID_BUNDLE_ID="$bundle" SID_SERVER_URL="$server" SID_CAPABILITIES="$capabilities" \
    -allowProvisioningUpdates $auth

options="$out/ExportOptions.plist"
cp "$ios/Signing/ExportOptions.plist" "$options"
/usr/libexec/PlistBuddy -c "Set :teamID $team" "$options"
if $upload; then
    /usr/libexec/PlistBuddy -c "Set :destination upload" "$options"
fi

# shellcheck disable=SC2086
xcodebuild -exportArchive -archivePath "$out/SID.xcarchive" -exportOptionsPlist "$options" -exportPath "$out" \
    -allowProvisioningUpdates $auth

if $upload; then
    echo "Uploaded Sid $version ($build) to App Store Connect; it shows in TestFlight once Apple has processed it."
else
    echo "Exported $out/SID.ipa (not uploaded). Check it, then run again with --upload when the owner says so."
fi
