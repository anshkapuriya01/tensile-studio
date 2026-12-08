"""Resolve TENSILE_HOME for standalone skill scripts.

Skill scripts may run outside the Tensile process (e.g. system Python,
nix env, CI) where ``tensile_constants`` is not importable.  This module
provides the same ``get_tensile_home()`` and ``display_tensile_home()``
contracts as ``tensile_constants`` without requiring it on ``sys.path``.

When ``tensile_constants`` IS available it is used directly so that any
future enhancements (profile resolution, Docker detection, etc.) are
picked up automatically.  The fallback path replicates the core logic
from ``tensile_constants.py`` using only the stdlib.

All scripts under ``google-workspace/scripts/`` should import from here
instead of duplicating the ``TENSILE_HOME = Path(os.getenv(...))`` pattern.
"""

from __future__ import annotations

import os
from pathlib import Path

try:
    from tensile_constants import display_tensile_home
    from tensile_constants import get_tensile_home
except (ModuleNotFoundError, ImportError):

    def get_tensile_home() -> Path:
        """Return the Tensile home directory (default: ~/.tensile).

        Mirrors ``tensile_constants.get_tensile_home()``."""
        val = os.environ.get("TENSILE_HOME", "").strip()
        return Path(val) if val else Path.home() / ".tensile"

    def display_tensile_home() -> str:
        """Return a user-friendly ``~/``-shortened display string.

        Mirrors ``tensile_constants.display_tensile_home()``."""
        home = get_tensile_home()
        try:
            return "~/" + home.relative_to(Path.home()).as_posix()
        except ValueError:
            return str(home)
