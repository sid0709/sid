#!/bin/sh
set -eu

root="$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)"
cd "$root"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
generated="$root/apps/ios/Generated"
mkdir -p "$generated"
cargo build --locked -p mobile-bridge --features bindgen
cargo_host="$(rustc -vV | sed -n 's/^host: //p')"
case "$cargo_host" in
    *-apple-darwin) ;;
    *) echo "The iOS build requires Xcode on macOS." >&2; exit 1 ;;
esac
"$target_dir/debug/sid-bindgen" generate --metadata-no-deps --language swift "$target_dir/debug/libsid_mobile.dylib" --out-dir "$generated" --no-format
cp "$generated/sid_mobileFFI.modulemap" "$generated/module.modulemap"

case "${1:-simulator}" in
    simulator)
        sdk=iphonesimulator
        case "$cargo_host" in
            aarch64-*) arch=arm64; target=aarch64-apple-ios-sim ;;
            x86_64-*) arch=x86_64; target=x86_64-apple-ios ;;
        esac ;;
    device) sdk=iphoneos; arch=arm64; target=aarch64-apple-ios ;;
    *) echo "Usage: $0 [simulator|device]" >&2; exit 2 ;;
esac
# The library is built for the app's own oldest iOS, the C code inside it too (ring's, under the
# agent's HTTPS): left alone, the C compiler takes the SDK's version and the linker warns.
IPHONEOS_DEPLOYMENT_TARGET="$(sed -n 's/^IPHONEOS_DEPLOYMENT_TARGET = //p' "$root/apps/ios/Common.xcconfig")"
export IPHONEOS_DEPLOYMENT_TARGET
cargo build --locked -p mobile-bridge --target "$target" --release
mkdir -p "$generated/$sdk/$arch"
cp "$target_dir/$target/release/libsid_mobile.a" "$generated/$sdk/$arch/"
