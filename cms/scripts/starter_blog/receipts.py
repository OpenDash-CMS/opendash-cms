"""Root ownership and private receipts; no reset or arbitrary site-root path."""
import json
import os
from pathlib import Path
import re
from . import RUNTIME, FIXTURE_ID


def check_components(path):
    for part in [path, *path.parents]:
        if part.is_symlink():
            raise ValueError('Symlink roots are not allowed')


def site_path(name, base=RUNTIME):
    if not re.fullmatch(r'[a-z0-9][a-z0-9-]{0,47}', name):
        raise ValueError('Invalid run name: use 1–48 lowercase letters, digits and hyphens')
    base = Path(base).absolute()
    check_components(base / name)
    return base / name


def fresh_root(name, base=RUNTIME):
    target = site_path(name, base)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.mkdir(mode=0o700)  # exclusive; never replace any existing path
    return target


def write_receipt(site, value):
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
    for member in ['seed-meta.json','database/opendash.sqlite','themes','plugins','uploads']:
        check_components(Path(site) / member)
    data = json.loads((Path(site) / 'seed-meta.json').read_text())
    if data.get('fixture_id') != FIXTURE_ID or data.get('fixture_version') != 1 or data.get('state') != 'complete':
        raise ValueError('Not a completed Starter fixture; preserve partial data and choose a new run name')
    if not (Path(site) / 'database/opendash.sqlite').is_file():
        raise ValueError('Starter database is missing')
    return data


def public_receipt(data):
    return {key: data[key] for key in ['fixture_id','fixture_version','state','stage','semantic_sha256','counts','routes','inspection'] if key in data}
