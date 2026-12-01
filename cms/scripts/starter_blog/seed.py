"""Ordered HTTP seed. Each completed stage is receipted; activation is not atomic."""
import copy
import io
import secrets
import zipfile
from urllib.parse import urlsplit
from . import FIXTURE, FIXTURE_ID, THEME, THEME_ID
from .api import running_server
from .fixtures import load_fixture, inspect_live
from .receipts import fresh_root, write_receipt, public_receipt


def package_theme():
    output = io.BytesIO()
    with zipfile.ZipFile(output,'w',zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(THEME.rglob('*')):
            if path.is_file() and path.name != 'README.md':
                archive.write(path,path.relative_to(THEME).as_posix())
    return output.getvalue()


def entry_path(kind, entry):
    return f'/api/admin/content-types/{kind}/entries/{entry["id"]}'


def published(api, kind, entry):
    return api.json('POST',entry_path(kind,entry)+'/publication',{'status':'published'},headers={'If-Match':f'"v{entry["version"]}"'})


def create_entry(api, kind, source, values, term_ids=None):
    token = api.json('GET',f'/api/admin/content-types/{kind}/entry-table')['schema_token']
    return api.json('POST',f'/api/admin/content-types/{kind}/entries/composite',{
        'expected_schema_token':token,'locale':'vi','title':source['title'],'slug':source['slug'],
        'publication_status':'draft','values':values, **({'term_ids':term_ids} if term_ids else {}),
    })['entry']


def seed(binary, name):
    fixture = load_fixture()  # fail before creating root
    site = fresh_root(name)
    receipt = {'fixture_id':FIXTURE_ID,'fixture_version':1,'state':'partial','stage':'created',
               'semantic_sha256':fixture['semantic_sha256'],'counts':fixture['manifest']['counts'],
               'credentials':{role:{'username':f'starter_{role}','password':'Od!'+secrets.token_urlsafe(24)} for role in ['admin','editor']}}
    def stage(value):
        receipt['stage'] = value
        write_receipt(site,receipt)
    stage('created')
    try:
        with running_server(binary,site) as api:
            stage('setup')
            admin = receipt['credentials']['admin']
            api.json('POST','/auth/setup',admin)
            api.login(**admin)
            api.json('POST','/api/admin/users',{**receipt['credentials']['editor'],'role':'editor'})
            locales = api.json('GET','/api/admin/locales')
            if not any(x['code']=='vi' for x in locales['items']):
                api.json('POST','/api/admin/locales',{'code':'vi','label':'Tiếng Việt'},headers={'If-Match':f'"v{locales["version"]}"'})
            locales = api.json('GET','/api/admin/locales')
            if locales['default_code'] != 'vi':
                api.json('POST','/api/admin/locales/vi/set-default',{},headers={'If-Match':f'"v{locales["version"]}"'})
            api.json('POST','/api/admin/blueprint/apply?mode=create_only',fixture['blueprint'])
            api.update('/api/admin/settings/general',{'site_title':'OpenDash','tagline':fixture['blueprint']['site']['tagline'],'timezone':'Asia/Ho_Chi_Minh','cms_locale':'vi'})
            api.update('/api/admin/settings/public',{'public_origin':None,'content_language':'vi','indexing_enabled':False})
            post_type = next(x for x in api.json('GET','/api/admin/content-types') if x['descriptor']['key']=='post')
            descriptor = copy.deepcopy(post_type['descriptor'])
            if 'excerpt' not in descriptor['settings']['supports']:
                descriptor['settings']['supports'].append('excerpt')
                api.json('PUT','/api/admin/content-types/post',descriptor,headers={'If-Match':f'"v{post_type["version"]}"'})
            stage('media')
            media = {}
            for path in sorted((FIXTURE/'media').glob('*.webp')):
                asset = api.json('POST','/api/admin/media',path.read_bytes(),content_type='image/webp',headers={'X-File-Name':path.name})
                api.json('PATCH',f'/api/admin/media/{asset["id"]}',{'title':path.stem.replace('-',' ').title(),'alt_text':'Minh họa không gian làm việc OpenDash'},headers={'If-Match':f'"mv{asset["metadata_version"]}"'})
                media[path.stem] = asset['id']
            receipt['media'] = media
            stage('theme-install')
            package = api.json('POST', '/api/admin/themes', package_theme(), content_type='application/zip')
            themes = api.json('GET', '/api/admin/themes')
            if themes.get('storage_format') != 2 or package.get('package_id') != THEME_ID:
                raise ValueError('Starter demo requires the current theme package API and storage format 2')
            selection_version = themes['active']['selection_version']
            api.json(
                'PUT', '/api/admin/themes/active', {'theme_id': THEME_ID},
                headers={'If-Match': f'"theme-selection-{selection_version}"'},
            )
            receipt['theme_id'] = THEME_ID
            receipt['install_generation'] = package['install_generation']
            stage('taxonomy')
            terms = {}
            for kind, key in [('category','categories'),('tag','tags')]:
                for source in fixture['relations'][key]:
                    payload = {'kind':kind,'name':source['name'],'slug':source['slug'],'locale':'vi'}
                    if source.get('parent'):
                        payload['parent_id'] = terms[source['parent']]['id']
                    terms[source['slug']] = api.json('POST','/api/admin/taxonomy/terms',payload)
            receipt['terms'] = terms
            stage('posts')
            entries = {}
            for source in fixture['content']['posts']:
                body = source['body']
                if source['slug']=='thiet-ke-blog-toi-gian':
                    body += '<h2>Thư viện minh họa</h2>' + ''.join(f'<figure><img src="/media/{media[key]}/file" data-od-media-id="{media[key]}" alt="Không gian làm việc OpenDash"><figcaption>Minh họa {index+1}</figcaption></figure>' for index,key in enumerate(['showcase-editorial','showcase-studio']))
                values = {'body':body,'excerpt':source['excerpt']}
                if source['cover']:
                    values['featured_image'] = media[source['cover']]
                entry = create_entry(api,'post',source,values,[terms[x]['id'] for x in dict.fromkeys([source['category'],*source.get('extra_categories',[]),*source['tags']]) if x])
                if source['status']=='published':
                    entry = published(api,'post',entry)
                entries[source['slug']] = entry
            stage('contact-form')
            form = api.json('POST','/api/admin/contact/forms',{'slug':'starter-contact','title':'Liên hệ OpenDash','status':'active','schema':{'version':1,'fields':[
                {'key':'name','label':'Họ tên','kind':'text','required':True},{'key':'email','label':'Email','kind':'email','required':True},{'key':'message','label':'Lời nhắn','kind':'textarea','required':True}], 'reply_to_field':'email'}})
            receipt['contact_form_id'] = form['id']
            stage('pages')
            for source in fixture['content']['pages']:
                entry = create_entry(api,'page',source,{'body':''})
                blocks = copy.deepcopy(source['blocks'])
                if source['slug']=='gioi-thieu':
                    showcase = next(x for x in blocks if x.get('meta',{}).get('html_id')=='du-an')
                    cards = [c['children'][0] for row in showcase['children'][1:] for c in row['children']]
                    for index,card in enumerate(cards):
                        card['children'].insert(0,{'id':f'showcase-image-{index}','block_id':'core/image','props':{'image':media[['showcase-editorial','showcase-studio','cover-reading','cover-design'][index]],'alt':'OpenDash Starter showcase'}})
                if source['slug']=='lien-he':
                    blocks[0]['children'][0]['children'][0]['children'].append({'id':'starter-contact-form','block_id':'core/contact-form','props':{'form_id':str(form['id']),'submit_label':'Gửi lời nhắn'}})
                if blocks:
                    api.json('PUT',f'/api/admin/entries/page/{entry["id"]}/builder',{'schema_version':1,'blocks':blocks},headers={'If-Match':f'"v{entry["version"]}"'})
                    entry = api.json('GET',entry_path('page',entry))
                entries[source['slug']] = published(api,'page',entry)
            for kind in ['post','page']:
                table = api.json('GET',f'/api/admin/content-types/{kind}/entry-table?limit=100')
                urls = {x['id']:x['public_url'] for x in table['items']}
                for entry in entries.values():
                    if entry['content_type_key']==kind:
                        entry['public_url']=urls[entry['id']]
            receipt['entries'] = entries
            stage('menus-and-options')
            menus = {}
            for slot in ['primary','footer']:
                result = api.json('POST','/api/admin/menus',{'menu_key':f'starter_{slot}','title':f'Starter {slot}'})
                menu = result['menu']
                items = []
                for pos,slug in enumerate(['chu-de','gioi-thieu','lien-he']):
                    items.append({'client_key':slug,'position':pos,'label':{'chu-de':'Chủ đề','gioi-thieu':'Giới thiệu','lien-he':'Liên hệ'}[slug],'target_kind':'entry','target_entry_id':entries[slug]['id']})
                api.json('PUT',f'/api/admin/menus/{menu["id"]}',{'title':menu['title'],'items':items},headers={'If-Match':f'"v{menu["version"]}"'})
                menus[slot] = menu['id']
            api.update(f'/api/admin/menu-slots/{THEME_ID}',{'assignments':menus})
            def link(slug,label):
                url = entries[slug].get('public_url') or entries[slug].get('url')
                if not url:
                    raise RuntimeError(f'Missing canonical URL for {slug}')
                return {'url':url,'label':label}
            options = {'featured_post':entries['thiet-ke-blog-toi-gian']['id'],'topics_page':entries['chu-de']['id'],'intro_page':entries['gioi-thieu']['id'],
                       'editorial_avatar':media['avatar-editorial'],'hero_primary':link('chu-de','Khám phá chủ đề'),'hero_secondary':link('gioi-thieu','Về Starter Theme'),
                       'contact_cta':link('lien-he','Bắt đầu trò chuyện'),'posts_link':{'url':'/','label':'Tất cả bài viết'},
                       'topic_cards':[{'term':terms[t['slug']]['id'],'description':t['description'],'icon':'book-open'} for t in fixture['relations']['categories'] if not t.get('parent')],
                       'tag_links':[terms[t['slug']]['id'] for t in fixture['relations']['tags']]}
            api.update(f'/api/themes/{THEME_ID}/options',{'values':options})
            routes = {'home':'/'}
            for slug,entry in entries.items():
                if entry.get('publication_status')=='draft' or slug.startswith('ban-nhap'):
                    continue
                url = entry.get('public_url') or entry.get('url')
                if url:
                    routes[slug] = urlsplit(url).path
            receipt['routes'] = routes
            receipt['menus'] = menus
            receipt['inspection'] = inspect_live(api,receipt)
            receipt['state'] = 'complete'
            stage('complete')
        return site, public_receipt(receipt)
    except Exception as error:
        receipt['state'] = 'failed'
        receipt['failure_type'] = type(error).__name__
        write_receipt(site,receipt)
        raise
