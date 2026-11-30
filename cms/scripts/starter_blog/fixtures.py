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
        if (post['category'] and post['category'] not in categories) or not set(post['tags']) <= tags:
            raise ValueError('Unresolved fixture taxonomy relationship')
    result['semantic_sha256'] = hashlib.sha256(json.dumps(manifest,sort_keys=True).encode()).hexdigest()
    return result


def inspect_live(api, receipt):
    """Read actual CMS state instead of trusting input counts in a receipt."""
    posts = api.json('GET','/api/admin/content-types/post/entry-table?limit=100')
    pages = api.json('GET','/api/admin/content-types/page/entry-table?limit=100')
    _, media_headers = api.request('GET','/api/admin/media?limit=100')
    media_count = int(next(v for k,v in media_headers.items() if k.lower()=='x-total-count'))
    actual = {'published_posts':posts['status_counts']['published'],'draft_posts':posts['status_counts']['draft'],
              'published_pages':pages['status_counts']['published'],'media':media_count}
    for kind,key in [('category','categories'),('tag','tags')]:
        terms = api.json('GET',f'/api/admin/taxonomy/terms?kind={kind}&limit=100')
        actual[key] = terms['total'] if isinstance(terms,dict) else len(terms)
    expected = receipt['counts']
    if actual != expected:
        raise ValueError(f'CMS counts differ from fixture: {actual}')
    rows = {x['id']:x for x in [*posts['items'],*pages['items']]}
    semantics = []
    media_names = {value:key for key,value in receipt['media'].items()}
    term_names = {value['id']:key for key,value in receipt['terms'].items()}
    for slug,entry in receipt['entries'].items():
        live = api.json('GET',f'/api/admin/content-types/{entry["content_type_key"]}/entries/{entry["id"]}')
        if live['slug']!=slug or live['publication_status']!=entry['publication_status']:
            raise ValueError(f'Entry state differs from seeded fixture: {slug}')
        values=json.dumps(live['values'],sort_keys=True,ensure_ascii=False)
        for media_id,logical in media_names.items():
            values=values.replace(media_id,logical)
        semantics.append({'slug':slug,'type':live['content_type_key'],'title':live['title'],'status':live['publication_status'],'public':bool(rows[live['id']]['public_url']),
                          'values':json.loads(values),'terms':sorted(term_names[x] for x in live['term_ids'])})
    resources={'entries':sorted(semantics,key=lambda x:x['slug']),**site_relations(api,receipt,media_names)}
    return {'counts':actual,'resources_sha256':hashlib.sha256(json.dumps(resources,sort_keys=True,ensure_ascii=False).encode()).hexdigest()}


def normalize_ids(value, media_names):
    encoded=json.dumps(value,sort_keys=True,ensure_ascii=False)
    for media_id,name in media_names.items():
        encoded=encoded.replace(media_id,name)
    return json.loads(encoded)


def site_relations(api, receipt, media_names):
    """Inspect Builder, menu, options, form and stored media relationships too."""
    from . import THEME_ID
    entry_names={value['id']:key for key,value in receipt['entries'].items()}
    term_names={value['id']:key for key,value in receipt['terms'].items()}
    builders={}
    for slug,entry in receipt['entries'].items():
        if entry['content_type_key']=='page':
            opened=api.json('GET',f'/api/admin/entries/page/{entry["id"]}/builder')
            doc=normalize_ids(opened['document'],media_names)
            if doc:
                normalize_form_refs(doc['blocks'],receipt['contact_form_id'])
            builders[slug]=doc
    menus={}
    menu_keys={}
    for slot,menu_id in receipt['menus'].items():
        menu=api.json('GET',f'/api/admin/menus/{menu_id}')
        menu_keys[menu_id]=menu['menu']['menu_key']
        parent_labels={item['id']:item['label'] for item in menu['items']}
        menus[slot]=[{'label':x['label'],'position':x['position'],'parent':parent_labels.get(x['parent_id']),
                      'kind':x['target_kind'],'entry':entry_names.get(x['target_entry_id']),
                      'term':term_names.get(x['target_term_id']),'external':x['external_url']} for x in menu['items']]
    slots=api.json('GET',f'/api/admin/menu-slots/{THEME_ID}')['assignments']
    options=api.json('GET',f'/api/themes/{THEME_ID}/options')['values']
    manifest=json.loads((THEME/'theme.json').read_text())
    def normalize_option(spec,value):
        if value is None:return None
        kind=spec['type']
        if kind in ['entry_ref','term_ref']:
            names=entry_names if kind=='entry_ref' else term_names
            return [names.get(x) for x in value] if isinstance(value,list) else names.get(value)
        if kind=='repeater':
            return [{child['key']:normalize_option(child,item.get(child['key'])) for child in spec['fields']} for item in value]
        return normalize_ids(value,media_names)
    options={spec['key']:normalize_option(spec,options.get(spec['key'])) for spec in manifest['options']}
    form=api.json('GET',f'/api/admin/contact/forms/{receipt["contact_form_id"]}')
    form={key:form[key] for key in ['slug','title','status','schema']}
    media={name:hashlib.sha256(api.json('GET',f'/api/admin/media/{media_id}/file')).hexdigest() for media_id,name in media_names.items()}
    return {'builders':builders,'menus':menus,'slots':{key:menu_keys.get(value) for key,value in slots.items()},'options':options,'form':form,'media':media}


def normalize_form_refs(nodes, expected_id):
    for node in nodes:
        if node['block_id']=='core/contact-form':
            if str(node['props'].get('form_id')) != str(expected_id):
                raise ValueError('Unexpected Builder contact-form relationship')
            node['props']['form_id']='starter-contact'
        normalize_form_refs(node.get('children',[]),expected_id)
