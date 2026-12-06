"""Ordered HTTP seed for opendashcms.com. No direct SQL; each stage is receipted."""
import copy
import json
import secrets
import subprocess
import sys
from urllib.parse import urlsplit

from . import FIXTURE_ID, ROOT, RUNTIME, THEME, THEME_ID
from .api import running_server
from .fixtures import inspect_live, load_fixture, package_theme
from .receipts import fresh_root, public_receipt, write_receipt

DOC_PILLAR_ICONS = {
    'getting-started': 'sparkles',
    'content-studio': 'folder',
    'themes': 'book-open',
    'plugins': 'shield',
    'ai-api': 'search',
    'operations': 'settings',
}


def _entry_path(kind, entry):
    return f'/api/admin/content-types/{kind}/entries/{entry["id"]}'


def _publish(api, kind, entry):
    return api.json(
        'POST',
        _entry_path(kind, entry) + '/publication',
        {'status': 'published'},
        headers={'If-Match': f'"v{entry["version"]}"'},
    )


def _create_entry(api, kind, source, values, term_ids=None, **extra):
    token = api.json('GET', f'/api/admin/content-types/{kind}/entry-table')['schema_token']
    payload = {
        'expected_schema_token': token,
        'locale': 'en',
        'title': source['title'],
        'slug': source['slug'],
        'publication_status': 'draft',
        'values': values,
        **extra,
    }
    if term_ids:
        payload['term_ids'] = term_ids
    return api.json('POST', f'/api/admin/content-types/{kind}/entries/composite', payload)['entry']


def _with_link_defaults(link):
    if not link:
        return None
    return {
        'url': link['url'],
        'label': link.get('label', ''),
        'new_tab': bool(link.get('new_tab', False)),
        'nofollow': bool(link.get('nofollow', False)),
    }


def _ensure_post_supports_excerpt(api):
    post_type = next(
        row for row in api.json('GET', '/api/admin/content-types') if row['descriptor']['key'] == 'post'
    )
    descriptor = copy.deepcopy(post_type['descriptor'])
    if 'excerpt' not in descriptor['settings']['supports']:
        descriptor['settings']['supports'].append('excerpt')
        api.json(
            'PUT',
            '/api/admin/content-types/post',
            descriptor,
            headers={'If-Match': f'"v{post_type["version"]}"'},
        )


def _seed_pages(api, pages_cfg):
    entries = {}
    for page in pages_cfg['pages']:
        entry = _create_entry(
            api,
            'page',
            page,
            {'body': ''},
            page_layout_key=page['page_layout_key'],
        )
        if page.get('pattern'):
            ast_doc = json.loads((THEME / page['pattern']).read_text(encoding='utf-8'))
            api.json(
                'PUT',
                f'/api/admin/entries/page/{entry["id"]}/builder',
                {'schema_version': ast_doc['schema_version'], 'blocks': ast_doc['blocks']},
                headers={'If-Match': f'"v{entry["version"]}"'},
            )
            entry = api.json('GET', _entry_path('page', entry))
        entries[f'page:{page["slug"]}'] = _publish(api, 'page', entry)

    api.update(
        '/api/admin/settings/reading',
        {
            'homepage_page_id': entries['page:home']['id'],
            'posts_page_id': entries['page:blog']['id'],
        },
    )
    return entries


def _seed_taxonomies(api, fixture):
    terms = {}
    groups = [
        ('doc_section', fixture['docs']['sections']),
        ('showcase_category', fixture['showcase']['categories']),
        ('category', fixture['posts']['categories']),
    ]
    for idx_group, (kind, items) in enumerate(groups):
        for pos, item in enumerate(items):
            payload = {
                'kind': kind,
                'name': item['name'],
                'slug': item['slug'],
                'description': item['description'],
                'sort_order': (pos + 1) * 10 + idx_group,
                'locale': 'en',
            }
            terms[f'{kind}:{item["slug"]}'] = api.json('POST', '/api/admin/taxonomy/terms', payload)
    return terms


def _seed_cpt_and_posts(api, fixture, terms):
    entries = {}

    for doc in fixture['docs']['docs']:
        meta = doc.get('meta', {})
        values = {
            'body': doc['body'],
            'excerpt': doc['excerpt'],
            'badge': meta.get('badge', ''),
            'doc_type': meta.get('doc_type', ''),
            'reading_time': meta.get('reading_time', ''),
        }
        if meta.get('edit_url'):
            values['edit_url'] = _with_link_defaults(meta['edit_url'])
        created = _create_entry(
            api,
            'doc',
            doc,
            values,
            term_ids=[terms[f'doc_section:{doc["section"]}']['id']],
            menu_order=doc['menu_order'],
        )
        if doc['status'] == 'published':
            created = _publish(api, 'doc', created)
        entries[f'doc:{doc["slug"]}'] = created

    for item in fixture['showcase']['items']:
        meta = item.get('meta', {})
        values = {
            'body': item['body'],
            'excerpt': item['excerpt'],
            'package_kind': meta.get('package_kind', ''),
            'runtime_badge': meta.get('runtime_badge', ''),
            'cli_command': meta.get('cli_command', ''),
        }
        if meta.get('source_url'):
            values['source_url'] = _with_link_defaults(meta['source_url'])
        if meta.get('preview_url'):
            values['preview_url'] = _with_link_defaults(meta['preview_url'])
        created = _create_entry(
            api,
            'showcase_item',
            item,
            values,
            term_ids=[terms[f'showcase_category:{item["category"]}']['id']],
            menu_order=item['menu_order'],
        )
        if item['status'] == 'published':
            created = _publish(api, 'showcase_item', created)
        entries[f'showcase_item:{item["slug"]}'] = created

    for post in fixture['posts']['posts']:
        values = {'body': post['body'], 'excerpt': post['excerpt']}
        created = _create_entry(
            api,
            'post',
            post,
            values,
            term_ids=[terms[f'category:{post["category"]}']['id']],
        )
        if post['status'] == 'published':
            created = _publish(api, 'post', created)
        entries[f'post:{post["slug"]}'] = created

    return entries


def _populate_public_urls(api, entries):
    for kind in ['page', 'doc', 'showcase_item', 'post']:
        table = api.json('GET', f'/api/admin/content-types/{kind}/entry-table?limit=100')
        urls = {row['id']: row.get('public_url') for row in table['items']}
        for keyed_slug, entry in entries.items():
            if entry['content_type_key'] == kind:
                entry['public_url'] = urls.get(entry['id'])


def _create_menu(api, menu_key, title, items):
    menu = api.json('POST', '/api/admin/menus', {'menu_key': menu_key, 'title': title})['menu']
    api.json(
        'PUT',
        f'/api/admin/menus/{menu["id"]}',
        {'title': menu['title'], 'items': items},
        headers={'If-Match': f'"v{menu["version"]}"'},
    )
    return menu['id']


def _entry_item(client_key, pos, label, entry_id, parent_client_key=None):
    return {
        'client_key': client_key,
        'parent_client_key': parent_client_key,
        'position': pos,
        'label': label,
        'target_kind': 'entry',
        'target_entry_id': entry_id,
    }


def _term_item(client_key, pos, label, term_id):
    return {
        'client_key': client_key,
        'position': pos,
        'label': label,
        'target_kind': 'term',
        'target_term_id': term_id,
    }


def _external_item(client_key, pos, label, url):
    return {
        'client_key': client_key,
        'position': pos,
        'label': label,
        'target_kind': 'external',
        'external_url': url,
    }


def _seed_menus_and_options(api, fixture, entries, terms):
    menus = {}
    menus['primary'] = _create_menu(
        api,
        'odc_primary',
        'Primary Navigation',
        [
            _entry_item('nav_features', 0, 'Features', entries['page:features']['id']),
            _entry_item('nav_docs', 1, 'Docs', entries['doc:quickstart']['id']),
            _entry_item('nav_templates', 2, 'Templates', entries['page:templates']['id']),
            _term_item('nav_showcase', 3, 'Showcase', terms['showcase_category:themes']['id']),
            _entry_item('nav_blog', 4, 'Blog', entries['page:blog']['id']),
        ],
    )

    sidebar_items = []
    pos = 0
    for sec in fixture['docs']['sections']:
        sec_key = f'sec_{sec["slug"]}'
        sidebar_items.append(_term_item(sec_key, pos, sec['name'], terms[f'doc_section:{sec["slug"]}']['id']))
        pos += 1
        child_pos = 0
        for doc in fixture['docs']['docs']:
            if doc['status'] == 'published' and doc['section'] == sec['slug']:
                sidebar_items.append(
                    _entry_item(
                        f'doc_{doc["slug"]}',
                        child_pos,
                        doc['title'],
                        entries[f'doc:{doc["slug"]}']['id'],
                        parent_client_key=sec_key,
                    ),
                )
                child_pos += 1
    menus['docs_sidebar'] = _create_menu(api, 'odc_docs_sidebar', 'Documentation Sidebar', sidebar_items)

    menus['footer_product'] = _create_menu(
        api,
        'odc_footer_product',
        'Footer Product',
        [
            _entry_item('fp_features', 0, 'Architecture & Features', entries['page:features']['id']),
            _entry_item('fp_templates', 1, 'Cloud Template Library', entries['page:templates']['id']),
            _term_item('fp_showcase', 2, 'Themes Showcase', terms['showcase_category:themes']['id']),
            _entry_item('fp_download', 3, 'Download Binary', entries['page:download']['id']),
        ],
    )
    menus['footer_developers'] = _create_menu(
        api,
        'odc_footer_developers',
        'Footer Developers',
        [
            _entry_item('fd_quick', 0, 'Quickstart Guide', entries['doc:quickstart']['id']),
            _entry_item('fd_themes', 1, 'Theme Format V1', entries['doc:theme-format-v1']['id']),
            _entry_item('fd_plugins', 2, 'Plugin Sandbox', entries['doc:plugin-sandbox']['id']),
            _entry_item('fd_mcp', 3, 'Built-in MCP & API', entries['doc:built-in-mcp-api']['id']),
        ],
    )
    menus['footer_community'] = _create_menu(
        api,
        'odc_footer_community',
        'Footer Community',
        [
            _entry_item('fc_blog', 0, 'Engineering Blog', entries['page:blog']['id']),
            _external_item('fc_github', 1, 'GitHub Repository', 'https://github.com/thientran2359/opendash-cms'),
            _external_item('fc_releases', 2, 'GitHub Releases', 'https://github.com/thientran2359/opendash-cms/releases'),
        ],
    )

    api.update(f'/api/admin/menu-slots/{THEME_ID}', {'assignments': menus})

    featured = next(p for p in fixture['posts']['posts'] if p.get('featured'))
    options = {
        'version_badge': 'v0.1',
        'github_link': {
            'url': 'https://github.com/thientran2359/opendash-cms',
            'label': 'GitHub',
            'new_tab': False,
            'nofollow': False,
        },
        'download_link': {
            'url': '/download',
            'label': 'Download',
            'new_tab': False,
            'nofollow': False,
        },
        'releases_link': {
            'url': 'https://github.com/thientran2359/opendash-cms/releases',
            'label': 'View GitHub Releases',
            'new_tab': False,
            'nofollow': False,
        },
        'live_demo_link': {
            'url': '/admin/',
            'label': 'Open OpenDash Studio →',
            'new_tab': False,
            'nofollow': False,
        },
        'demo_spotlight_bullets': [
            {'label': 'Studio Mode 1 (Header/Footer Parts) & Mode 2 (Landing Canvas)'},
            {'label': 'ACF-style Doc & Showcase Content Models with Field ACLs'},
            {'label': 'FTS5 Live Search, Draft Canary Isolation & ETag Optimistic Locks'},
        ],
        'docs_pillars': [
            {
                'term': terms[f'doc_section:{sec["slug"]}']['id'],
                'description': sec['description'],
                'icon': DOC_PILLAR_ICONS.get(sec['slug'], 'book-open'),
            }
            for sec in fixture['docs']['sections']
        ],
        'enable_toc': True,
        'showcase_category_links': [
            terms[f'showcase_category:{cat["slug"]}']['id'] for cat in fixture['showcase']['categories']
        ],
        'featured_post': entries[f'post:{featured["slug"]}']['id'],
        'blog_category_links': [
            terms[f'category:{cat["slug"]}']['id'] for cat in fixture['posts']['categories']
        ],
        'changelog_entries': fixture['posts']['changelog_entries'],
        'roadmap_items': fixture['posts']['roadmap_items'],
    }
    api.update(f'/api/themes/{THEME_ID}/options', {'values': options})
    return menus


def _ensure_english_default_locale(api):
    """Switch a fresh site from its default 'vi' locale to canonical single-locale 'en'."""
    locs = api.json('GET', '/api/admin/locales')
    if not locs.get('multilingual_enabled'):
        locs = api.json(
            'PUT',
            '/api/admin/locales/multilingual',
            {'enabled': True},
            headers={'If-Match': f'"v{locs["version"]}"'},
        )
    if not any(item['code'] == 'en' for item in locs['items']):
        api.json(
            'POST',
            '/api/admin/locales',
            {'code': 'en', 'label': 'English'},
            headers={'If-Match': f'"v{locs["version"]}"'},
        )
        locs = api.json('GET', '/api/admin/locales')
    if locs['default_code'] != 'en':
        api.json(
            'POST',
            '/api/admin/locales/en/set-default',
            {},
            headers={'If-Match': f'"v{locs["version"]}"'},
        )
        locs = api.json('GET', '/api/admin/locales')
    if locs['default_code'] == 'en' and any(item['code'] == 'vi' for item in locs['items']):
        api.json(
            'DELETE',
            '/api/admin/locales/vi',
            None,
            headers={'If-Match': f'"v{locs["version"]}"'},
        )
        locs = api.json('GET', '/api/admin/locales')
    if locs.get('multilingual_enabled'):
        api.json(
            'PUT',
            '/api/admin/locales/multilingual',
            {'enabled': False},
            headers={'If-Match': f'"v{locs["version"]}"'},
        )


def seed(binary, name, runtime_base=RUNTIME):
    """Create, verify, and populate an isolated opendashcms.com site."""
    fixture = load_fixture()
    site = fresh_root(name, base=runtime_base)
    receipt = {
        'fixture_id': FIXTURE_ID,
        'fixture_version': 1,
        'state': 'partial',
        'stage': 'created',
        'semantic_sha256': fixture['semantic_sha256'],
        'counts': fixture['manifest']['counts'],
        'credentials': {
            role: {
                'username': f'opendashcms_{role}',
                'password': 'Od!' + secrets.token_urlsafe(24),
            }
            for role in ['admin', 'editor']
        },
    }

    def stage(value):
        receipt['stage'] = value
        write_receipt(site, receipt)

    cloud_src = ROOT / 'cms/cloud-library'
    if (cloud_src / 'items').is_dir():
        subprocess.run(
            [
                sys.executable,
                str(ROOT / 'cms/scripts/build-cloud-library.py'),
                '--source-dir',
                str(cloud_src),
                '--output-dir',
                str(site / 'cloud-library/v1'),
            ],
            check=True,
        )

    stage('created')
    try:
        with running_server(binary, site) as api:
            stage('setup')
            admin = receipt['credentials']['admin']
            api.json('POST', '/auth/setup', admin)
            api.login(**admin)
            api.json('POST', '/api/admin/users', {**receipt['credentials']['editor'], 'role': 'editor'})
            _ensure_english_default_locale(api)
            api.update(
                '/api/admin/settings/general',
                {
                    'site_title': 'OpenDash CMS',
                    'tagline': 'The WordPress-familiar CMS, rebuilt as a single Rust binary.',
                    'timezone': 'UTC',
                    'cms_locale': 'en',
                },
            )
            api.update(
                '/api/admin/settings/public',
                {'public_origin': None, 'content_language': 'en', 'indexing_enabled': False},
            )
            _ensure_post_supports_excerpt(api)

            stage('theme-install')
            package = api.json('POST', '/api/admin/themes', package_theme(), content_type='application/zip')
            themes = api.json('GET', '/api/admin/themes')
            if themes.get('storage_format') != 2 or package.get('package_id') != THEME_ID:
                raise ValueError('opendashcms-site requires Storage Format 2 theme package API')
            selection_version = themes['active']['selection_version']
            api.json(
                'PUT',
                '/api/admin/themes/active',
                {'theme_id': THEME_ID},
                headers={'If-Match': f'"theme-selection-{selection_version}"'},
            )
            receipt['theme_id'] = THEME_ID
            receipt['install_generation'] = package['install_generation']

            stage('reading-and-pages')
            entries = _seed_pages(api, fixture['pages'])

            stage('taxonomies')
            terms = _seed_taxonomies(api, fixture)
            receipt['terms'] = terms

            stage('entries')
            entries.update(_seed_cpt_and_posts(api, fixture, terms))
            _populate_public_urls(api, entries)
            receipt['entries'] = entries

            stage('menus-and-options')
            receipt['menus'] = _seed_menus_and_options(api, fixture, entries, terms)

            routes = {'home': '/'}
            for keyed_slug, entry in entries.items():
                if entry.get('publication_status') == 'draft':
                    continue
                url = entry.get('public_url') or entry.get('url')
                if url:
                    routes[keyed_slug] = urlsplit(url).path
            receipt['routes'] = routes
            receipt['inspection'] = inspect_live(api, receipt)
            receipt['state'] = 'complete'
            stage('complete')
        return site, public_receipt(receipt)
    except Exception as error:
        receipt['state'] = 'failed'
        receipt['failure_type'] = type(error).__name__
        write_receipt(site, receipt)
        raise
