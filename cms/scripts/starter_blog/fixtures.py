"""Checksum and relationship validation runs before creating a site."""
import hashlib
import json
from . import FIXTURE, THEME


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_fixture(root=FIXTURE):
    manifest = json.loads((root / 'manifest.json').read_text())
    for name, expected in manifest['sha256'].items():
        path = root / name
        if path.is_symlink() or not path.resolve().is_relative_to(root.resolve()) or digest(path) != expected:
            raise ValueError(f'Fixture checksum mismatch: {name}')
    result = {'manifest':manifest, **{key:json.loads((root / f'{key}.json').read_text()) for key in ['content','blueprint','relations']}}
    categories = {x['slug'] for x in result['relations']['categories']}
    tags = {x['slug'] for x in result['relations']['tags']}
    for post in result['content']['posts']:
        if post['category'] not in categories or not set(post['tags']) <= tags:
            raise ValueError('Unresolved fixture taxonomy relationship')
    result['semantic_sha256'] = hashlib.sha256(json.dumps(manifest,sort_keys=True).encode()).hexdigest()
    return result
