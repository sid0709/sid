"""Hardened-runtime entitlements for a Developer ID build of SID.app.

Chromium's helpers need what Chrome's own helpers get (chrome/app/helper-*-entitlements.plist):
the renderer and GPU processes run JIT code, the plugin process loads unsigned code. The app
asks for the camera and microphone on a site's behalf. An ad-hoc build needs none of these.
"""
import plistlib
from pathlib import Path

APP = {
    "com.apple.security.device.audio-input": True,
    "com.apple.security.device.camera": True,
}

HELPERS = {
    "": {},
    " (GPU)": {"com.apple.security.cs.allow-jit": True},
    " (Renderer)": {"com.apple.security.cs.allow-jit": True},
    " (Plugin)": {
        "com.apple.security.cs.allow-unsigned-executable-memory": True,
        "com.apple.security.cs.disable-library-validation": True,
    },
    " (Alerts)": {},
}


def for_helper(name):
    """The entitlements of the helper app called `name` ("SID Helper", "SID Helper (GPU)" and so on). An unknown
    suffix gets none, which is what the plain helper has."""
    suffix = name.partition("SID Helper")[2]
    return dict(HELPERS.get(suffix, {}))


def write(entitlements, directory, name):
    """Writes `entitlements` as a plist in `directory` and returns its path, or None when
    there are none."""
    if not entitlements:
        return None
    path = Path(directory) / f"{name}.entitlements"
    path.write_bytes(plistlib.dumps(entitlements))
    return path
