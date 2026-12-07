"""Seed helpers for Cloud Template Library, Themes, Plugins, and Core Releases CPTs."""
import io
import json
import zipfile


def build_cloud_template_zip(cloud_root, item_path):
    """Package one cms/cloud-library item JSON + assets/previews into an importable ZIP."""
    raw_bytes = item_path.read_bytes()
    item = json.loads(raw_bytes.decode('utf-8'))
    slug = item['slug']
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, 'w', zipfile.ZIP_DEFLATED) as zf:
        zf.writestr('package.json', raw_bytes)
        zf.writestr(
            'item.json',
            json.dumps(
                {
                    'slug': slug,
                    'title': item['title'],
                    'kind': item['kind'],
                    'category': item['category'],
                    'collection': item.get('collection'),
                    'tags': item.get('tags', []),
                    'description': item.get('description'),
                    'preview_url': item.get('preview_url'),
                    'mobile_preview_url': item.get('mobile_preview_url'),
                    'item_url': f'items/{slug}.json',
                    'block_count': 0,
                    'required_blocks': [],
                    'content_sha256': '0' * 64,
                },
                ensure_ascii=False,
            ),
        )
        for asset in item.get('assets', []):
            rel = asset['url'].lstrip('./')
            asset_file = cloud_root / rel
            if asset_file.is_file():
                zf.write(asset_file, rel)
        for suffix in ('', '-mobile'):
            preview_rel = f'previews/{slug}{suffix}.webp'
            preview_file = cloud_root / preview_rel
            if preview_file.is_file():
                zf.write(preview_file, preview_rel)
    return buf.getvalue()


def seed_hub_taxonomies(api, fixture, cloud_root):
    """Create template_category, template_collection, theme_category, and plugin_category terms."""
    terms = {}
    cloud_cats = json.loads((cloud_root / 'categories.json').read_text(encoding='utf-8'))
    cloud_cols = json.loads((cloud_root / 'collections.json').read_text(encoding='utf-8'))
    groups = [
        ('template_category', [{'slug': c['key'], 'name': c['label'], 'description': c.get('description', '')} for c in cloud_cats]),
        ('template_collection', [{'slug': c['key'], 'name': c['label'], 'description': c.get('description', '')} for c in cloud_cols]),
        ('theme_category', fixture['hub_catalog']['theme_categories']),
        ('plugin_category', fixture['hub_catalog']['plugin_categories']),
    ]
    for group_idx, (kind, rows) in enumerate(groups):
        for pos, row in enumerate(rows):
            payload = {
                'kind': kind,
                'name': row['name'],
                'slug': row['slug'],
                'description': row.get('description', ''),
                'sort_order': (pos + 1) * 10 + group_idx,
                'locale': 'en',
            }
            terms[f'{kind}:{row["slug"]}'] = api.json('POST', '/api/admin/taxonomy/terms', payload)
    return terms


def seed_hub_entries(api, fixture, terms, cloud_root, create_entry, publish, with_link_defaults):
    """Import/publish 26 Cloud Templates plus Theme, Plugin, Core Release CPTs & draft canaries."""
    entries = {}

    for item_path in sorted((cloud_root / 'items').glob('*.json')):
        zip_bytes = build_cloud_template_zip(cloud_root, item_path)
        imported = api.json(
            'POST',
            '/api/admin/hub/templates/import-zip',
            zip_bytes,
            content_type='application/zip',
        )
        entry = api.json('GET', f'/api/admin/content-types/cloud_template/entries/{imported["entry_id"]}')
        entry = publish(api, 'cloud_template', entry)
        entries[f'cloud_template:{entry["slug"]}'] = entry

    for draft_tpl in fixture['hub_catalog']['draft_templates']:
        meta = draft_tpl.get('meta', {})
        values = {
            'body': '',
            'excerpt': draft_tpl['excerpt'],
            'template_kind': meta.get('template_kind', 'section'),
            'min_cms_version': meta.get('min_cms_version', '0.2.0'),
            'tags_csv': meta.get('tags_csv', ''),
        }
        created = create_entry(
            api,
            'cloud_template',
            draft_tpl,
            values,
            menu_order=draft_tpl['menu_order'],
        )
        entries[f'cloud_template:{draft_tpl["slug"]}'] = created

    for item in fixture['hub_catalog']['theme_packages']:
        meta = item.get('meta', {})
        values = {
            'body': item['body'],
            'excerpt': item['excerpt'],
            'package_id': meta['package_id'],
            'latest_version': meta['latest_version'],
            'min_cms_version': meta.get('min_cms_version', ''),
            'security_advisory': bool(meta.get('security_advisory', False)),
            'changelog_summary': meta.get('changelog_summary', ''),
        }
        if meta.get('live_demo_url'):
            values['live_demo_url'] = with_link_defaults(meta['live_demo_url'])
        if meta.get('source_repo_url'):
            values['source_repo_url'] = with_link_defaults(meta['source_repo_url'])
        created = create_entry(
            api,
            'theme_package',
            item,
            values,
            term_ids=[terms[f'theme_category:{item["category"]}']['id']],
            menu_order=item['menu_order'],
        )
        if item['status'] == 'published':
            created = publish(api, 'theme_package', created)
        entries[f'theme_package:{item["slug"]}'] = created

    for item in fixture['hub_catalog']['plugin_packages']:
        meta = item.get('meta', {})
        values = {
            'body': item['body'],
            'excerpt': item['excerpt'],
            'package_id': meta['package_id'],
            'runtime_kind': meta.get('runtime_kind', 'wasm'),
            'latest_version': meta['latest_version'],
            'min_cms_version': meta.get('min_cms_version', ''),
            'security_advisory': bool(meta.get('security_advisory', False)),
            'changelog_summary': meta.get('changelog_summary', ''),
            'permissions_summary': meta.get('permissions_summary', ''),
        }
        if meta.get('source_repo_url'):
            values['source_repo_url'] = with_link_defaults(meta['source_repo_url'])
        created = create_entry(
            api,
            'plugin_package',
            item,
            values,
            term_ids=[terms[f'plugin_category:{item["category"]}']['id']],
            menu_order=item['menu_order'],
        )
        if item['status'] == 'published':
            created = publish(api, 'plugin_package', created)
        entries[f'plugin_package:{item["slug"]}'] = created

    for rel in fixture['hub_catalog']['releases']:
        meta = rel.get('meta', {})
        values = {
            'body': rel['body'],
            'excerpt': rel['excerpt'],
            'release_version': meta['release_version'],
            'security_advisory': bool(meta.get('security_advisory', False)),
            'release_url': meta.get('release_url', ''),
            'changelog_highlights': meta.get('changelog_highlights', []),
        }
        created = create_entry(
            api,
            'core_release',
            rel,
            values,
            menu_order=rel['menu_order'],
        )
        if rel['status'] == 'published':
            created = publish(api, 'core_release', created)
        entries[f'core_release:{rel["slug"]}'] = created

    sync_report = api.json('POST', '/api/admin/hub/templates/sync', {})
    if sync_report.get('published_count', 0) < 26:
        raise RuntimeError(f'Expected >= 26 synced cloud templates, got {sync_report}')
    return entries
