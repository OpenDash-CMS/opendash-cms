"""Isolated root ownership and private seed-meta.json receipts."""
import json
import os
from pathlib import Path
import re

from . import FIXTURE_ID, RUNTIME


def check_components(path):
    """Reject symlinked roots or parent components to avoid escaping runtime."""
    for part in [path, *path.parents]:
        if part.is_symlink():
            raise ValueError('Symlink roots are not allowed')


def site_path(name, base=RUNTIME):
    """Validate run-name and return the isolated site directory path."""
    if not re.fullmatch(r'[a-z0-9][a-z0-9-]{0,47}', name):
        raise ValueError('Invalid run name: use 1-48 lowercase letters, digits, and hyphens')
    base = Path(base).absolute()
    check_components(base / name)
    return base / name


def fresh_root(name, base=RUNTIME):
    """Create a strictly fresh isolated site directory (0700)."""
    target = site_path(name, base)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.mkdir(mode=0o700)
    return target


def write_receipt(site, value):
    """Write seed-meta.json with restrictive 0600 permissions without following symlinks."""
    target = Path(site) / 'seed-meta.json'
    check_components(target)
    flags = os.O_WRONLY | os.O_CREAT | os.O_TRUNC
    if hasattr(os, 'O_NOFOLLOW'):
        flags |= os.O_NOFOLLOW
    fd = os.open(target, flags, 0o600)
    with os.fdopen(fd, 'w', encoding='utf-8') as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    os.chmod(target, 0o600)


def load_receipt(site):
    """Load and validate an existing completed seed-meta.json receipt."""
    for member in ['seed-meta.json', 'database/opendash.sqlite', 'themes', 'plugins', 'uploads']:
        check_components(Path(site) / member)
    receipt_path = Path(site) / 'seed-meta.json'
    if not receipt_path.is_file():
        raise ValueError('Missing seed-meta.json receipt')
    data = json.loads(receipt_path.read_text(encoding='utf-8'))
    if (
        data.get('fixture_id') != FIXTURE_ID
        or data.get('fixture_version') != 1
        or data.get('state') != 'complete'
    ):
        raise ValueError(
            'Not a completed opendashcms-site fixture; preserve partial state and pick a new run name',
        )
    if not (Path(site) / 'database/opendash.sqlite').is_file():
        raise ValueError('opendash.sqlite database is missing')
    return data


def public_receipt(data):
    """Return non-secret receipt metadata suitable for stdout JSON."""
    keys = [
        'fixture_id',
        'fixture_version',
        'state',
        'stage',
        'semantic_sha256',
        'counts',
        'routes',
        'inspection',
    ]
    return {key: data[key] for key in keys if key in data}
