"""Loads the packaging scripts for the tests: some live in a folder whose name is not an identifier (cef-build)."""
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def load(name, relative):
    """The module at ROOT/relative, registered under `name` (dataclasses need that while the module runs)."""
    path = ROOT / relative
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def add_path(relative):
    """Puts a packaging folder on sys.path, as the scripts do for each other."""
    path = str(ROOT / relative)
    if path not in sys.path:
        sys.path.insert(0, path)
