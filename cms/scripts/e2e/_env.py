"""Bootstrap sys.path and canonical repo/CMS paths for E2E scripts under cms/scripts/e2e/."""

from __future__ import annotations

from pathlib import Path
import sys


E2E_DIR: Path = Path(__file__).resolve().parent
SCRIPTS_DIR: Path = E2E_DIR.parent
CMS_DIR: Path = SCRIPTS_DIR.parent
REPO_ROOT: Path = CMS_DIR.parent

DOMAINS: tuple[str, ...] = (
    "admin",
    "content",
    "studio",
    "themes",
    "commerce",
    "plugins",
    "ecosystem",
)


def e2e_pythonpath_entries() -> list[str]:
    """Return ordered sys.path entries giving direct & runner parity across all E2E domains."""
    return [str(SCRIPTS_DIR), str(E2E_DIR), *(str(E2E_DIR / d) for d in DOMAINS)]


def setup_paths() -> list[str]:
    """Ensure cms/scripts, cms/scripts/e2e, and all domain folders are on sys.path."""
    entries = e2e_pythonpath_entries()
    for entry in reversed(entries):
        if entry not in sys.path:
            sys.path.insert(0, entry)
    return entries
