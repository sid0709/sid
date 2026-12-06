"""Stream P's hooks into packaging/cef-build/build.py (the contract is "Sid's own changes to the engine" in docs/cef-codecs.md).

`after` the `verify` stage: the library that was built must carry Sid's marker. A build that applied no patch, or only some, is a stock
CEF with codecs, and Sid shows "needs Sid's engine" for the fingerprint setting: better to learn that here, at the end of the build, than
at the first run of the app.
"""
import sys

# Strings that only a library with Sid's patches has: the exported function of `sid_engine_info.cc`, the switch the browser process puts
# on a protected profile's renderers (`browser_client.patch`), and the feature name `sid_engine_info` reports.
MARKERS = (b"sid_engine_info", b"sid-identity", b"extension-actions")


def after(ctx, stage, say):
    if stage != "verify":
        return
    build = sys.modules[type(ctx).__module__]
    if not build.sid_patches(ctx.engine, ctx.host):
        return
    binary = build.main_binary(ctx.sdk_dir, ctx.host)
    if binary is None:
        raise build.Failure(f"Sid's engine marker cannot be looked for: there is no library in {ctx.sdk_dir}")
    found = build.scan_markers(binary, list(MARKERS))
    missing = [marker.decode() for marker in MARKERS if not found.get(marker)]
    if missing:
        raise build.Failure(f"{binary.name} lacks {', '.join(missing)}: Sid's engine patches are not in this build "
                            f"(was the engine stage skipped? run `build.py --redo engine --redo configure`).")
    say(f"    Sid's engine revision {build.engine_revision(ctx.engine) or '?'}: {binary.name} carries "
        f"sid_engine_info, the identity switch and the extension actions")
