"""Resolve TENSILE_HOME for standalone skill scripts.

Skill scripts may run outside the Tensile process (system Python, nix env,
CI) where ``tensile_constants`` is not importable.  This module provides the
same ``get_tensile_home()`` contract without requiring it on ``sys.path``.

When ``tensile_constants`` IS available it is used directly so profile
resolution and any future enhancements are picked up automatically.
"""

from __future__ import annotations

import os
from pathlib import Path

try:
    from tensile_constants import get_tensile_home
except (ModuleNotFoundError, ImportError):

    def get_tensile_home() -> Path:
        """Return the Tensile home directory (default: ``~/.tensile``)."""
        val = os.environ.get("TENSILE_HOME", "").strip()
        return Path(val) if val else Path.home() / ".tensile"
