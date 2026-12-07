#!/bin/sh
set -eu

root="$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)"
cd "$root"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
generated="$root/apps/android/app/build/generated/sid"
mkdir -p "$generated/kotlin" "$generated/jniLibs"
cargo build --locked -p mobile-bridge --features bindgen
case "$(uname -s)" in
    Darwin) host_extension=dylib ;;
    Linux) host_extension=so ;;
    *) echo "Run this script on macOS or Linux with the Android NDK installed." >&2; exit 1 ;;
esac
"$target_dir/debug/sid-bindgen" generate --metadata-no-deps --language kotlin "$target_dir/debug/libsid_mobile.$host_extension" --out-dir "$generated/kotlin" --no-format

abi="${1:-arm64-v8a}"
case "$abi" in
    arm64-v8a) target=aarch64-linux-android ;;
    x86_64) target=x86_64-linux-android ;;
    *) echo "Usage: $0 [arm64-v8a|x86_64]" >&2; exit 2 ;;
esac
# --platform (not -p): cargo-ndk 4 uses -P for the API level and passes -p on to cargo as a package name.
cargo ndk -t "$abi" --platform 26 build --locked --release -p mobile-bridge
mkdir -p "$generated/jniLibs/$abi"
cp "$target_dir/$target/release/libsid_mobile.so" "$generated/jniLibs/$abi/"
