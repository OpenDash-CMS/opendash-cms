"""Checksum validation, theme ZIP packaging, and live CMS inspection."""
import hashlib
import io
import json
import re
import zipfile

from . import FIXTURE, THEME, THEME_ID

MEDIA_TOKEN_RE = re.compile(r'\$media:[0-9a-fA-F-]{8,64}')


def digest(path):
    """Return lowercase SHA-256 hex digest of a fixture file."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def package_theme(theme_dir=THEME):
    """Package the Theme Format V1 directory into an in-memory ZIP."""
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(theme_dir.rglob('*')):
            if not path.is_file() or path.name in {'README.md', '.DS_Store'}:
                continue
            archive.write(path, path.relative_to(theme_dir).as_posix())
    return output.getvalue()


def load_fixture(root=FIXTURE):
    """Load fixture files after verifying SHA-256 digests and cross-file references."""
    manifest = json.loads((root / 'manifest.json').read_text(encoding='utf-8'))
    for name, expected in manifest['sha256'].items():
        path = root / name
        if (
            path.is_symlink()
            or not path.resolve().is_relative_to(root.resolve())
            or digest(path) != expected
        ):
            raise ValueError(f'Fixture checksum mismatch: {name}')

    result = {
        'manifest': manifest,
        'pages': json.loads((root / 'pages.json').read_text(encoding='utf-8')),
        'docs': json.loads((root / 'docs.json').read_text(encoding='utf-8')),
        'hub_catalog': json.loads((root / 'hub_catalog.json').read_text(encoding='utf-8')),
        'posts': json.loads((root / 'posts.json').read_text(encoding='utf-8')),
    }

    doc_sections = {item['slug'] for item in result['docs']['sections']}
    for doc in result['docs']['docs']:
        if doc['section'] not in doc_sections:
            raise ValueError(f'Unknown doc_section in fixture: {doc["section"]}')

    theme_cats = {item['slug'] for item in result['hub_catalog']['theme_categories']}
    for item in result['hub_catalog']['theme_packages']:
        if item['category'] not in theme_cats:
            raise ValueError(f'Unknown theme_category in fixture: {item["category"]}')

    plugin_cats = {item['slug'] for item in result['hub_catalog']['plugin_categories']}
    for item in result['hub_catalog']['plugin_packages']:
        if item['category'] not in plugin_cats:
            raise ValueError(f'Unknown plugin_category in fixture: {item["category"]}')

    post_cats = {item['slug'] for item in result['posts']['categories']}
    for post in result['posts']['posts']:
        if post['category'] not in post_cats:
            raise ValueError(f'Unknown blog category in fixture: {post["category"]}')

    result['semantic_sha256'] = hashlib.sha256(
        json.dumps(manifest, sort_keys=True).encode(),
    ).hexdigest()
    return result


def _term_count(api, kind):
    terms = api.json('GET', f'/api/admin/taxonomy/terms?kind={kind}&limit=100')
    return terms['total'] if isinstance(terms, dict) else len(terms)


def _normalize_media_ids(values):
    seen = {}

    def map_id(raw):
        if raw not in seen:
            seen[raw] = f'media:{len(seen) + 1}'
        return seen[raw]

    out = dict(values)
    for key in ('featured_image', 'mobile_preview'):
        if isinstance(out.get(key), str) and out[key]:
            out[key] = map_id(out[key])
    if isinstance(out.get('body'), str):
        out['body'] = MEDIA_TOKEN_RE.sub(lambda m: f'$media:{map_id(m.group(0))}', out['body'])
    return out


def _normalize_option(spec, value, entry_names, term_names):
    if value is None:
        return None
    kind = spec['type']
    if kind in ['entry_ref', 'term_ref']:
        lookup = entry_names if kind == 'entry_ref' else term_names
        if isinstance(value, list):
            return [lookup.get(item) for item in value]
        return lookup.get(value)
    if kind == 'repeater':
        return [
            {
                child['key']: _normalize_option(child, row.get(child['key']), entry_names, term_names)
                for child in spec['fields']
            }
            for row in value
        ]
    return value


def inspect_live(api, receipt):
    """Query live CMS APIs to verify seeded counts and build canonical resources_sha256."""
    pages = api.json('GET', '/api/admin/content-types/page/entry-table?limit=100')
    docs = api.json('GET', '/api/admin/content-types/doc/entry-table?limit=100')
    templates = api.json('GET', '/api/admin/content-types/cloud_template/entry-table?limit=100')
    themes = api.json('GET', '/api/admin/content-types/theme_package/entry-table?limit=100')
    plugins = api.json('GET', '/api/admin/content-types/plugin_package/entry-table?limit=100')
    releases = api.json('GET', '/api/admin/content-types/core_release/entry-table?limit=100')
    posts = api.json('GET', '/api/admin/content-types/post/entry-table?limit=100')

    actual = {
        'published_pages': pages['status_counts']['published'],
        'published_docs': docs['status_counts']['published'],
        'draft_docs': docs['status_counts']['draft'],
        'doc_sections': _term_count(api, 'doc_section'),
        'published_cloud_templates': templates['status_counts']['published'],
        'draft_cloud_templates': templates['status_counts']['draft'],
        'template_categories': _term_count(api, 'template_category'),
        'template_collections': _term_count(api, 'template_collection'),
        'published_theme_packages': themes['status_counts']['published'],
        'draft_theme_packages': themes['status_counts']['draft'],
        'theme_categories': _term_count(api, 'theme_category'),
        'published_plugin_packages': plugins['status_counts']['published'],
        'draft_plugin_packages': plugins['status_counts']['draft'],
        'plugin_categories': _term_count(api, 'plugin_category'),
        'published_core_releases': releases['status_counts']['published'],
        'draft_core_releases': releases['status_counts']['draft'],
        'published_posts': posts['status_counts']['published'],
        'draft_posts': posts['status_counts']['draft'],
        'categories': _term_count(api, 'category'),
    }
    expected = receipt['counts']
    if actual != expected:
        raise ValueError(f'CMS counts differ from fixture: actual={actual}, expected={expected}')

    tables = [
        ('page', pages),
        ('doc', docs),
        ('cloud_template', templates),
        ('theme_package', themes),
        ('plugin_package', plugins),
        ('core_release', releases),
        ('post', posts),
    ]
    table_rows = {
        (row.get('content_type_key') or kind, row['id']): row
        for kind, tbl in tables
        for row in tbl['items']
    }
    entry_names = {row['id']: key for key, row in receipt['entries'].items()}
    term_names = {term['id']: key for key, term in receipt['terms'].items()}

    entries_sem = []
    builders = {}
    for keyed_slug, stored in receipt['entries'].items():
        kind = stored['content_type_key']
        live = api.json('GET', f'/api/admin/content-types/{kind}/entries/{stored["id"]}')
        expected_slug = keyed_slug.split(':', 1)[1]
        if live['slug'] != expected_slug or live['publication_status'] != stored['publication_status']:
            raise ValueError(f'Entry state mismatch for {keyed_slug}')
        row = table_rows[(kind, live['id'])]
        entries_sem.append({
            'slug': keyed_slug,
            'type': kind,
            'title': live['title'],
            'status': live['publication_status'],
            'menu_order': live.get('menu_order', 0),
            'page_layout_key': live.get('page_layout_key'),
            'public': bool(row.get('public_url')),
            'values': _normalize_media_ids(live['values']),
            'terms': sorted(term_names[tid] for tid in live['term_ids']),
        })
        if kind == 'page':
            opened = api.json('GET', f'/api/admin/entries/page/{stored["id"]}/builder')
            builders[keyed_slug] = opened.get('document')

    menus_sem = {}
    menu_keys = {}
    for slot, menu_id in receipt['menus'].items():
        menu = api.json('GET', f'/api/admin/menus/{menu_id}')
        menu_keys[menu_id] = menu['menu']['menu_key']
        parent_labels = {item['id']: item['label'] for item in menu['items']}
        menus_sem[slot] = [
            {
                'label': item['label'],
                'position': item['position'],
                'parent': parent_labels.get(item['parent_id']),
                'kind': item['target_kind'],
                'entry': entry_names.get(item['target_entry_id']),
                'term': term_names.get(item['target_term_id']),
                'external': item['external_url'],
            }
            for item in menu['items']
        ]

    slots = api.json('GET', f'/api/admin/menu-slots/{THEME_ID}')['assignments']
    options_raw = api.json('GET', f'/api/themes/{THEME_ID}/options')['values']
    manifest_theme = json.loads((THEME / 'theme.json').read_text(encoding='utf-8'))
    options_norm = {
        spec['key']: _normalize_option(spec, options_raw.get(spec['key']), entry_names, term_names)
        for spec in manifest_theme['options']
    }
    reading = api.json('GET', '/api/admin/settings/reading')
    reading_norm = {
        'homepage': entry_names.get(reading.get('homepage_page_id')),
        'posts_page': entry_names.get(reading.get('posts_page_id')),
    }

    resources = {
        'entries': sorted(entries_sem, key=lambda x: (x['type'], x['slug'])),
        'builders': builders,
        'menus': menus_sem,
        'slots': {k: menu_keys.get(v) for k, v in slots.items()},
        'options': options_norm,
        'reading': reading_norm,
    }
    digest_hex = hashlib.sha256(
        json.dumps(resources, sort_keys=True, ensure_ascii=False).encode(),
    ).hexdigest()
    return {'counts': actual, 'resources_sha256': digest_hex}
