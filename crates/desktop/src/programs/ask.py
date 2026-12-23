"""What this Python is, for the app to choose one by: its version, its folders, and which of the packages named it has."""

import json
import os
import site
import sys
from importlib import metadata

folders = [folder for folder in site.getsitepackages() if os.path.isdir(folder)]
own = site.getusersitepackages()
own = own if os.path.isdir(own) else None
if own:
    sys.path.append(own)
packages = {}
for name in sys.argv[1:]:
    try:
        packages[name] = str(metadata.version(name))
    except Exception:
        pass
print(
    json.dumps(
        {
            "version": list(sys.version_info[:3]),
            "base": sys.base_prefix,
            "folders": folders,
            "own": own,
            "packages": packages,
        }
    )
)
