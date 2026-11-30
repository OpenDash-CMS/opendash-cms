"""Isolated, versioned Starter blog fixture tooling."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / 'cms/fixtures/starter-blog'
THEME = ROOT / 'cms/examples/themes/opendash-starter-theme'
RUNTIME = ROOT / 'runtime/starter-blog'
THEME_ID = 'opendash-starter-theme'
FIXTURE_ID = 'opendash-starter-blog'
