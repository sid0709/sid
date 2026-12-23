#!/usr/bin/env bash
# One command for a release of Sid for the Mac: the checks, the tag, the signed build, the changelog, and the publish on
# helpmesid.com through sid-server. Run it in a terminal on the owner's Mac (signing needs the unlocked login keychain):
#
#   packaging/release-mac.sh                    release the version in Cargo.toml
#   packaging/release-mac.sh --check            step 1 only: nothing is tagged, built, copied or pushed
#   packaging/release-mac.sh --changelog-only   publish changelog.json again for a version already released (a fixed
#                                               typo): no tag, no build, no upload
#   packaging/release-mac.sh --windows DIR      release the Windows files too: DIR is target/dist/X.Y.Z as
#                                               packaging/release_windows.py build left it on a Windows PC (with --check:
#                                               only look at it)
#
# docs/release.md is the guide. A step that an earlier run finished is skipped, so after a failure fix what it says and
# run it again. The steps:
#   1. Checks. sid, sid-harness and sid-server are each on main with no changed or new files; sid and sid-harness are
#      level with origin/main, sid-server too or ahead only by its own release commit (publish-mac.sh --check, which
#      also tries the upload login); Cargo.toml, Android and iOS name the same version; main builds the published
#      sid-harness, and sid-harness has its tag; changelog.json is valid and its top entry is this version; the
#      Developer ID, notary profile, update key and Sid's CEF are there (release.py check). Windows files, when given,
#      are of this version and commit, built for this update key, and are kept in target/dist/X.Y.Z.windows, which a
#      run that is done again takes them from.
#   2. The tag vX.Y.Z on sid's HEAD. A tag that exists is never moved or made again: on HEAD it is kept, on another
#      commit the release stops (raise the version and write its changelog entry).
#   3. The build, in a worktree of the tag with its own Cargo target folder (target/release-build), so that neither
#      other work in this checkout nor the app run from target/SID.app is touched: compile with Sid's CEF, Developer ID
#      signing, Apple's notarization, stapling, SHA256SUMS and its signature (release.py build), then release.py
#      verify. The files are kept in target/dist/X.Y.Z.
#   4. The published changelog: changelog.json with each entry's date taken from its release tag.
#   5. The copy to sid-server (mac-releases/X.Y.Z, git-ignored there; with Windows files, their lines join SHA256SUMS,
#      which is signed again) and its deploy/release/publish-mac.sh, which tags
#      sid-server (mac-vX.Y.Z), uploads the files to helpmesid.com/downloads/ (latest.json last) and pushes sid-server's
#      main; its deploy-site.yml then puts the new changelog on the website.
#   6. The push of the sid tag.
set -euo pipefail
unset CARGO_TARGET_DIR # step 3 sets its own; everything else reads this checkout's target/

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
sid=$(cd "$here/.." && pwd)
parent=$(dirname "$sid")
harness=${SID_HARNESS_DIR:-$parent/sid-harness}
server=${SID_SERVER_DIR:-$parent/sid-server}
files="SID-macos-arm64.dmg SID-macos-arm64.zip SHA256SUMS SHA256SUMS.sig"

usage() { echo "usage: packaging/release-mac.sh [--check | --changelog-only] [--windows DIR]" >&2; exit 2; }
mode=release
windows=
while (($#)); do
  case $1 in
    --check) [[ $mode == release ]] || usage; mode=check ;;
    --changelog-only) [[ $mode == release ]] || usage; mode=changelog ;;
    --windows) [[ -z $windows && -n ${2:-} ]] || usage; windows=$2; shift ;;
    -h | --help) sed -n '2,/^set -euo pipefail$/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) usage ;;
  esac
  shift
done
if [[ $mode == changelog && -n $windows ]]; then usage; fi

step() { printf '\n== %s\n' "$*"; }
say() { printf '   %s\n' "$*"; }
indent() { sed 's/^/   /'; }
die() { printf '\nrelease-mac: %s\n' "$*" >&2; exit 1; }

# On main, with no changed or new files (a Finder .DS_Store aside), and level with origin/main after a fetch.
level_main() {
  local dir=$1 name=$2 branch changes
  git -C "$dir" rev-parse --git-dir >/dev/null 2>&1 || die "$name is not at $dir"
  branch=$(git -C "$dir" branch --show-current)
  [[ $branch == main ]] || die "$name is on ${branch:-a detached HEAD}, not main: switch it to main first"
  changes=$(git -C "$dir" status --porcelain | grep -v -E '^.. (.*/)?\.DS_Store$' || true)
  [[ -z $changes ]] || die "$name has changed or new files; commit them through a pull request, or remove them:"$'\n'"$changes"
  git -C "$dir" fetch --quiet --tags origin main || die "$name: git fetch origin main failed"
  [[ $(git -C "$dir" rev-parse HEAD) == "$(git -C "$dir" rev-parse origin/main)" ]] \
    || die "$name's main is not level with origin/main: git pull (or push) first"
  say "$name: main at $(git -C "$dir" rev-parse --short HEAD), clean, level with origin/main"
}

mkdir -p "$sid/target"
lock=$sid/target/release-mac.lock
mkdir "$lock" 2>/dev/null || die "another release-mac.sh is running (if none is, a killed one left $lock: remove it)"
trap 'rmdir "$lock" 2>/dev/null || true' EXIT

if [[ $mode == changelog ]]; then
  version=$(python3 "$sid/packaging/changelog.py" newest) || die "changelog.json has no entry to publish (above)"
  publish_flag=--changelog-only
else
  version=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$sid/Cargo.toml" | head -n 1)
  publish_flag=
fi
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "no version like 2.0.0 (got '$version')"
tag=v$version
keep=$sid/target/dist/$version
windows_kept=$keep.windows
work=$sid/target/release-build
tree=$work/sid
if [[ -n $windows ]]; then
  given=$windows
  windows=$(cd "$given" >/dev/null 2>&1 && pwd) || die "--windows: there is no folder $given"
fi

# ---- 1. Checks ----------------------------------------------------------------------------------------------------

step "1. Checks: Sid $version ($mode)"
level_main "$sid" sid
level_main "$harness" sid-harness
[[ -x $server/deploy/release/publish-mac.sh ]] || die "sid-server has no deploy/release/publish-mac.sh: is its main up to date?"
"$server/deploy/release/publish-mac.sh" "$version" --check $publish_flag 2>&1 | indent \
  || die "sid-server is not ready to publish (above)"

if [[ $mode == changelog ]]; then
  python3 "$sid/packaging/changelog.py" check --republish 2>&1 | indent || die "changelog.json cannot be published (above)"
else
  python3 "$sid/packaging/harness_pin.py" 2>&1 | indent || die "main must build the published sid-harness (above)"
  pinned=$(awk '$0 == "name = \"sid-harness\"" { getline; gsub(/^version = "|"$/, ""); print; exit }' "$sid/Cargo.lock")
  [[ -n $pinned ]] || die "Cargo.lock pins no sid-harness"
  git -C "$harness" rev-parse -q --verify "refs/tags/v$pinned" >/dev/null \
    || die "sid builds sid-harness $pinned, but sid-harness has no tag v$pinned"
  git -C "$harness" merge-base --is-ancestor "v$pinned" HEAD || die "sid-harness's main does not hold v$pinned, the version sid builds"
  say "sid builds sid-harness $pinned, tagged v$pinned on sid-harness's main"
  python3 "$sid/packaging/changelog.py" check --release "$version" 2>&1 | indent || die "changelog.json is not ready (above)"
  (cd "$sid" && python3 packaging/release.py check) 2>&1 | indent || die "the release setup is not ready (above)"
fi

# The Windows files, when this release has them (docs/release.md). The ones an earlier run took are used again, so that
# a release run again still carries them. A release without them does nothing here.
if [[ $mode != changelog && -z $windows && -d $windows_kept ]]; then
  windows=$windows_kept
  say "an earlier run took Windows files for Sid $version: target/dist/$version.windows"
fi
if [[ -n $windows ]]; then
  # --check only looks at them; a release keeps a copy.
  if [[ $mode == check ]]; then look=(check "$windows"); else look=(take "$windows" "$windows_kept"); fi
  python3 "$sid/packaging/release_join.py" "${look[@]}" --version "$version" --commit "$(git -C "$sid" rev-parse HEAD)" 2>&1 | indent \
    || die "the Windows files are not this release's (above). For the Mac alone, leave out --windows and remove target/dist/$version.windows"
fi

# ---- 2. Tag ---------------------------------------------------------------------------------------------------------

head=$(git -C "$sid" rev-parse HEAD)
if [[ $mode != changelog ]]; then
  step "2. Tag $tag"
  if tagged=$(git -C "$sid" rev-parse -q --verify "refs/tags/$tag^{commit}"); then
    [[ $tagged == "$head" ]] || die "$tag already marks $(git -C "$sid" rev-parse --short "$tagged"), not HEAD. A tag is never moved or made twice: raise the version (AGENTS.md) and write its changelog entry."
    say "$tag is already on HEAD: kept"
  elif [[ $mode == check ]]; then
    say "would tag HEAD $(git -C "$sid" rev-parse --short HEAD) as $tag"
  else
    git -C "$sid" tag -a "$tag" -m "Sid $version"
    say "tagged HEAD $(git -C "$sid" rev-parse --short HEAD) as $tag"
  fi
fi
if [[ $mode == check ]]; then
  printf '\nAll checks passed. Nothing was tagged, built, copied or pushed.\n'
  exit 0
fi

# ---- 3. Build -------------------------------------------------------------------------------------------------------

# The kept build counts only if it came from this tag's commit and still passes verify.
verified() {
  [[ -d $keep && -f $keep.commit && $(cat "$keep.commit") == "$head" ]] \
    && (cd "$sid" && python3 packaging/release.py verify) >/dev/null 2>&1
}
if [[ $mode == release ]]; then
  step "3. Build, sign, notarize, verify"
  if verified; then
    say "target/dist/$version was built from $tag and verified by an earlier run: kept"
  else
    rm -rf -- "${keep:?}" "$keep.commit"
    mkdir -p "$work"
    git -C "$sid" worktree remove --force "$tree" >/dev/null 2>&1 || true
    rm -rf -- "${tree:?}"
    git -C "$sid" worktree prune
    git -C "$sid" worktree add --quiet --detach "$tree" "$tag"
    # The packaging scripts find sid-server (the sign-in client) and sid-harness next to the checkout.
    ln -sfn "$server" "$work/sid-server"
    ln -sfn "$harness" "$work/sid-harness"
    say "building $tag in target/release-build/sid, Cargo target target/release-build/cargo (the first build there is a full one)"
    (cd "$tree" && CARGO_TARGET_DIR="$work/cargo" python3 packaging/release.py build) || die "the build failed (above)"
    (cd "$tree" && CARGO_TARGET_DIR="$work/cargo" python3 packaging/release.py verify) 2>&1 | indent \
      || die "the build does not pass release.py verify (above)"
    mkdir -p "$sid/target/dist"
    cp -cR "$work/cargo/dist/$version" "$keep" 2>/dev/null || { rm -rf -- "${keep:?}"; cp -R "$work/cargo/dist/$version" "$keep"; }
    echo "$head" >"$keep.commit"
    git -C "$sid" worktree remove --force "$tree"
    verified || die "the copy in target/dist/$version does not pass release.py verify"
    say "built from $tag, signed, notarized, verified: target/dist/$version"
  fi
fi

# ---- 4. Changelog ---------------------------------------------------------------------------------------------------

step "4. The published changelog"
stage=$server/mac-releases/$version
rm -rf -- "${stage:?}"
mkdir -p "$stage"
if [[ $mode == changelog ]]; then
  python3 "$sid/packaging/changelog.py" publish --republish --out "$stage/changelog.json" | indent
else
  python3 "$sid/packaging/changelog.py" publish --release "$version" --out "$stage/changelog.json" | indent
fi

# ---- 5. Copy to sid-server and publish ------------------------------------------------------------------------------

step "5. Copy to sid-server and publish"
if [[ $mode == release ]]; then
  for name in $files; do
    cp -c "$keep/$name" "$stage/$name" 2>/dev/null || cp "$keep/$name" "$stage/$name"
  done
  if [[ -n $windows ]]; then
    python3 "$sid/packaging/release_join.py" join "$windows_kept" "$stage" 2>&1 | indent \
      || die "the Windows files could not be added to the release (above)"
  fi
  say "copied the release and its changelog to sid-server/mac-releases/$version"
fi
"$server/deploy/release/publish-mac.sh" "$version" $publish_flag || die "sid-server's publish stopped (above); run this again once it is fixed"

# ---- 6. Push the sid tag --------------------------------------------------------------------------------------------

if [[ $mode == release ]]; then
  step "6. Push $tag"
  git -C "$sid" push --quiet origin "refs/tags/$tag" || die "git push of $tag failed; run this again to retry"
  say "pushed $tag"
  printf '\nSid %s is released: helpmesid.com/downloads/ serves it, and the changelog page follows when sid-server'"'"'s\ndeploy-site.yml has run (about a minute).\n' "$version"
else
  printf '\nThe changelog of Sid %s is pushed: the page follows when sid-server'"'"'s deploy-site.yml has run (about a minute).\n' "$version"
fi
