"""Isolated, versioned opendashcms.com fixture tooling."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / 'cms/fixtures/opendashcms-site'
THEME = ROOT / 'cms/examples/themes/opendashcms-theme'
RUNTIME = ROOT / 'runtime/opendashcms-site'
THEME_ID = 'opendashcms-theme'
FIXTURE_ID = 'opendashcms-site'
DEFAULT_PORT = 18769
FORBIDDEN_PORT = 18766
