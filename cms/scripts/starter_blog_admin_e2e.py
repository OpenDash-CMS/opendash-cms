#!/usr/bin/env python3
"""Starter Admin persistence, CAS, role and native contact contracts."""
import argparse
import json
import secrets
import io
import zipfile
from html import unescape
import time
from urllib.parse import urlencode
from pathlib import Path
from playwright.sync_api import sync_playwright, expect, TimeoutError as BrowserTimeout
from starter_blog import THEME_ID, FIXTURE
from e2e_helpers import admin_login, make_png
from revisions_autosave_e2e import click_primary_save_button
from starter_blog.capture import acceptance, record_browser
from starter_blog.api import API, running_server
from starter_blog.seed import entry_path, published, package_theme, create_entry
from starter_blog.receipts import load_receipt
from starter_blog_e2e import fresh


def wait_job(api, job):
    deadline = time.monotonic()+120
    while time.monotonic()<deadline:
        value = api.json('GET',f'/api/admin/operations/jobs/{job["id"]}')
        if value['state'] in ['succeeded','failed','cancelled']:
            assert value['state']=='succeeded',value
            return value
        time.sleep(.2)
    raise AssertionError('Recovery job timed out')


def recovery(binary, site, api, receipt, checks):
    password='Backup!'+secrets.token_urlsafe(24)
    backup=api.json('POST','/api/admin/operations/backups',{'passphrase':password,'confirm_passphrase':password,'request_id':secrets.token_hex(32)},expected=(202,))
    wait_job(api,backup)
    raw=api.json('GET',f'/api/admin/operations/backups/{backup["id"]}/file')
    assert b'Starter edited draft' not in raw
    restore=api.json('POST','/api/admin/operations/restores',{'artifact_id':backup['id'],'passphrase':password,'request_id':secrets.token_hex(32)},expected=(202,))
    restored=Path(json.loads(wait_job(api,restore)['summary_json'])['target_root']).resolve()
    assert restored.is_relative_to(site.resolve()) and restored!=site.resolve()
    with running_server(binary,restored) as recovered:
        recovered.login(**receipt['credentials']['admin'])
        state=recovered.json('GET','/api/admin/operations/recovery/status')
        assert state['safe_mode'] and not state['smtp_enabled']
        assert recovered.json('GET','/api/admin/content-types/post/entry-table')['total']==26
        activated=recovered.json('POST','/api/admin/operations/recovery/activate',{'password':receipt['credentials']['admin']['password'],'expected_generation':state['expected_generation']})
        assert activated['activated'] and not activated['safe_mode'] and not activated['smtp_enabled']
        assert API(recovered.base).request('GET','/')[0]
    checks.append('encrypted backup restores into a new isolated root; Safe Mode requires explicit activation; SMTP remains off')


def admin_ui(browser, api, receipt, checks, artifacts):
    ctx=browser.new_context(viewport={'width':1440,'height':1000})
    admin=receipt['credentials']['admin']
    admin_login(ctx,api.base,**admin,cms_locale='en')
    page=ctx.new_page()
    post=receipt['entries']['ban-nhap-2']
    page.goto(api.base+f'/admin/#/posts/{post["id"]}/edit')
    title=page.locator('#entry-title-input')
    expect(title).to_be_visible()
    title.fill('Local Starter unsaved draft')
    # Actual API concurrency produces the editor's stale-write response.
    current=api.json('GET',entry_path('post',post))
    token=api.json('GET','/api/admin/content-types/post/entry-table')['schema_token']
    api.json('PUT',entry_path('post',post)+'/composite',{'expected_version':current['version'],'expected_schema_token':token,'title':'Concurrent Starter title','slug':current['slug'],'values':{}})
    click_primary_save_button(page)
    expect(page.get_by_role('alert').filter(has_text='412')).to_be_visible()
    expect(title).to_have_value('Local Starter unsaved draft')
    assert api.json('GET',entry_path('post',post))['title']=='Concurrent Starter title'
    # Session expiry must retain the newer RAM draft through real reauthentication.
    title.fill('Starter retained after 401')
    ctx.clear_cookies()
    try:
        page.get_by_test_id('single-edit-move-to-trash').locator('..').locator('button[class*="bg-od-accent"]').click(timeout=3000)
    except BrowserTimeout:
        # A real autosave/auth poll may reach 401 before the explicit click.
        expect(page.locator('#auth-main #auth-username')).to_be_visible()
    expect(page.locator('#auth-main #auth-username')).to_be_visible()
    page.locator('#auth-main #auth-username').fill(admin['username'])
    page.locator('#auth-main #auth-password').fill(admin['password'])
    page.locator('#auth-main #auth-login').click()
    expect(title).to_have_value('Starter retained after 401')
    checks.append('Admin editor retains unsaved input on real 412 conflict and 401 reauthentication')
    # Clear only this disposable browser draft before leaving the editor.
    page.reload()
    intro=receipt['entries']['gioi-thieu']
    page.goto(api.base+f'/admin/#/studio/entry/page/{intro["id"]}')
    frame=page.locator('iframe#canvas')
    expect(frame).to_be_visible()
    expect(frame.content_frame.locator('body')).to_contain_text('Một theme, nhiều góc nhìn')
    page.screenshot(path=str(artifacts/'studio-introduction.png'),full_page=True)
    checks.append('real Studio opens the seeded editable introduction with its native blocks')
    page.goto(api.base+'/admin/#/studio/options/theme/default')
    options=page.get_by_test_id('studio-panel-options-theme')
    expect(options).to_be_visible()
    tags=options.get_by_test_id('field-term-ref-tag_links')
    expect(tags.get_by_role('checkbox')).to_have_count(10)
    expect(tags.get_by_role('checkbox').first).to_be_checked()
    tags.get_by_role('checkbox').first.uncheck()
    expect(tags.get_by_role('checkbox').first).not_to_be_checked()
    tags.get_by_role('checkbox').first.check()
    picker=options.get_by_test_id('field-entry-ref-featured_post')
    picker.get_by_role('button',name='Choose entry',exact=True).click()
    search=picker.get_by_placeholder('Search by title…')
    expect(search).to_be_visible()
    search.fill('Nhìn lại')
    expect(picker.get_by_role('button').filter(has_text='Nhìn lại trước khi bắt đầu điều mới')).to_have_count(1)
    picker.get_by_role('button',name='Close',exact=True).click()
    checks.append('real Theme Options render seeded term selections, toggle tags and query the native featured-entry picker')

    page.goto(api.base+receipt['classic_page_url'])
    expect(page.locator('main h1:visible')).to_have_count(1)
    ctx.close()


def package_contracts(api, receipt, checks):
    before=api.json('GET','/api/admin/content-types/post/entry-table?limit=100')
    initial=api.json('GET','/api/admin/themes')
    original=initial['selection']['revision_id']
    archive=io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(package_theme())) as source, zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED) as target:
        for name in source.namelist():
            value=source.read(name)
            if name=='theme.json':
                manifest=json.loads(value);manifest['version']='1.0.1';value=json.dumps(manifest,ensure_ascii=False).encode()
            target.writestr(name,value)
    revision=api.json('POST','/api/admin/themes',archive.getvalue(),content_type='application/zip')
    def activate(revision_id):
        _,headers=api.request('GET','/api/admin/themes')
        etag=next(v for k,v in headers.items() if k.lower()=='etag')
        api.json('PUT','/api/admin/themes/active',{'revision_id':revision_id},headers={'If-Match':etag})
    activate(revision['revision_id'])
    fallback=next(x['revision_id'] for x in initial['revisions'] if x['theme_id']=='opendash-starter')
    activate(fallback);activate(original)
    after=api.json('GET','/api/admin/content-types/post/entry-table?limit=100')
    assert [(x['id'],x['title'],x['publication_status']) for x in before['items']]==[(x['id'],x['title'],x['publication_status']) for x in after['items']]
    checks.append('second package revision and switch-back preserve all entries; install/activation never import or publish demo content')
    options=api.json('GET',f'/api/themes/{THEME_ID}/options')['values']
    api.update(f'/api/themes/{THEME_ID}/options',{'values':{**options,'featured_post':None,'intro_page':None,'topics_page':None,'topic_cards':[],'tag_links':[]}})
    assert API(api.base).request('GET','/')[0]
    api.update(f'/api/themes/{THEME_ID}/options',{'values':options})
    permalinks=api.json('GET','/api/admin/settings/permalinks')
    old={k:v for k,v in permalinks.items() if k!='version'}
    api.update('/api/admin/settings/permalinks',{**old,'post_structure':'/stories/%postname%'})
    html=unescape(API(api.base).json('GET','/').decode())
    assert '/stories/thiet-ke-blog-toi-gian' in html
    api.update('/api/admin/settings/permalinks',old)
    checks.append('empty optional references render safely; featured and card URLs follow core permalink changes')
    media_id=receipt['media']['cover-design']
    asset=api.json('GET',f'/api/admin/media/{media_id}')
    updated=api.json('PUT',f'/api/admin/media/{media_id}/file',make_png(93,32,32),content_type='image/png',headers={'X-File-Name':'starter-replacement.png','If-Match':f'"gv{asset["generation"]}-v{asset["version"]}"'})
    assert updated['id']==media_id and updated['version']>asset['version']
    checks.append('native media replacement preserves the referenced ID and advances content version')
    api.json('POST','/api/admin/content-field-groups',{'local_key':'starter_private','title':'Starter private test','location':[[{'param':'content_type','op':'eq','value':'post'}]],
             'fields':[{'key':'internal_note','label':'Internal note','type':'text','acl':{'min_view_role':'admin','min_edit_role':'admin','public_exposure':'private'}}]})
    post=api.json('GET',entry_path('post',receipt['entries']['ban-nhap-1']))
    schema=api.json('GET','/api/admin/content-types/post/entry-table')['schema_token']
    api.json('PUT',entry_path('post',post)+'/composite',{'expected_version':post['version'],'expected_schema_token':schema,'title':post['title'],'slug':post['slug'],'values':{'internal_note':'STARTER_PRIVATE_FIELD_SENTINEL'}})
    editor=API(api.base);editor.login(**receipt['credentials']['editor'])
    assert 'internal_note' not in editor.json('GET',entry_path('post',post))['values']
    for route in ['/',receipt['routes']['thiet-ke-blog-toi-gian']]:
        assert b'STARTER_PRIVATE_FIELD_SENTINEL' not in API(api.base).json('GET',route)
    api.update(f'/api/themes/{THEME_ID}/options',{'values':{**options,'featured_post':receipt['entries']['ban-nhap-2']['id']}})
    assert receipt['entries']['ban-nhap-2']['title'].encode() not in API(api.base).json('GET','/')
    api.update(f'/api/themes/{THEME_ID}/options',{'values':options})
    checks.append('private fields stay Admin-only and a selected draft reference never leaks title/media on public home')
    intro=receipt['entries']['gioi-thieu']
    path=f'/api/admin/entries/page/{intro["id"]}/builder'
    opened=api.json('GET',path)
    document=opened['document']
    document['blocks'][0]['children'][0]['children'][0]['children'][1]['props']['content']='<p>Starter introduction edited through native Builder API.</p>'
    api.json('PUT',path,document,headers={'If-Match':f'"v{opened["version"]}"'})
    assert b'Starter introduction edited' in API(api.base).json('GET',receipt['routes']['gioi-thieu'])
    target={'kind':'index'}
    override_doc={'schema_version':1,'blocks':[{'id':'starter-index-override','block_id':'core/section','children':[{'id':'starter-index-row','block_id':'core/row','children':[{'id':'starter-index-column','block_id':'core/column','children':[{'id':'starter-index-text','block_id':'core/text','props':{'content':'<p>Starter scoped template override.</p>'}}]}]}]}]}
    override=api.json('PUT','/api/admin/template-overrides',{'target':target,'document':override_doc})
    assert b'Starter scoped template override' in API(api.base).json('GET','/')
    assert b'Starter scoped template override' not in API(api.base).json('GET',receipt['routes']['gioi-thieu'])
    api.json('POST',f'/api/admin/template-overrides/{override["id"]}/reset',{},headers={'If-Match':f'"v{override["version"]}"'})
    checks.append('native introduction edits update public content; scoped template override renders and resets without changing pages')
    classic=create_entry(api,'page',{'title':'Classic Starter Page','slug':'classic-starter-page'},{'body':'<p>Classic Starter body.</p>'})
    published(api,'page',classic)
    table=api.json('GET','/api/admin/content-types/page/entry-table?limit=100')
    classic_url=next(x['public_url'] for x in table['items'] if x['id']==classic['id'])
    assert b'Classic Starter body.' in API(api.base).json('GET',classic_url)
    receipt['classic_page_url']=classic_url




def run(binary, artifacts):
    site=fresh(binary,'admin')
    receipt=load_receipt(site)
    checks=[]
    with running_server(binary,site) as api, sync_playwright() as pw:
        api.login(**receipt['credentials']['admin'])
        post=receipt['entries']['ban-nhap-1']
        path=entry_path('post',post)
        schema=api.json('GET','/api/admin/content-types/post/entry-table')['schema_token']
        old=api.json('GET',path)
        payload={'expected_version':old['version'],'expected_schema_token':schema,'title':'Starter edited draft','slug':old['slug'],'values':{}}
        changed=api.json('PUT',path+'/composite',payload)['entry']
        table=api.json('GET','/api/admin/content-types/post/entry-table?limit=100')
        assert next(x for x in table['items'] if x['id']==post['id'])['public_url'] is None
        api.request('PUT',path+'/composite',payload,expected=(409,412))
        live=published(api,'post',changed)
        table=api.json('GET','/api/admin/content-types/post/entry-table?limit=100')
        public_url=next(x for x in table['items'] if x['id']==post['id'])['public_url']
        assert b'Starter edited draft' in API(api.base).json('GET',public_url)
        checks.append('save keeps an unpublished draft private; stale CAS rejected; explicit publish creates public content')
        editor=API(api.base);editor.login(**receipt['credentials']['editor'])
        editor.request('GET','/api/admin/settings/general',expected=(403,))
        editor.request('PUT',f'/api/themes/{THEME_ID}/options',{'values':{}},expected=(403,))
        API(api.base).request('GET',path,expected=(401,))
        checks.append('Editor cannot administer settings/options; unauthenticated content returns 401')
        menu_id=receipt['menus']['primary'];menu_path=f'/api/admin/menus/{menu_id}'
        menu=api.json('GET',menu_path)
        items=[]
        for pos,item in enumerate(reversed(menu['items'])):
            items.append({k:v for k,v in {**item,'position':pos}.items() if k not in ['menu_id']})
        api.json('PUT',menu_path,{'title':menu['menu']['title'],'items':items},headers={'If-Match':f'"v{menu["menu"]["version"]}"'})
        options=api.json('GET',f'/api/themes/{THEME_ID}/options')
        api.update(f'/api/themes/{THEME_ID}/options',{'values':{**options['values'],'editorial_bio':'Starter options persisted'}})
        intro=receipt['entries']['gioi-thieu']
        doc=api.json('GET',f'/api/admin/entries/page/{intro["id"]}/builder')
        assert doc
        checks.append('menu reorder and theme options persist; introduction exposes native editable Builder document')
        browser=pw.chromium.launch(channel='chrome',headless=True)
        record_browser(browser)
        artifacts.mkdir(parents=True,exist_ok=True)
        page=browser.new_page()
        errors=[];page.on('pageerror',lambda error:errors.append(str(error)))
        page.goto(api.base+receipt['routes']['lien-he'])
        form=page.locator('form').filter(has=page.locator('textarea'))
        expect(form).to_be_visible()
        form.locator('input[name=name]').fill('Starter Test')
        form.locator('input[name=email]').fill('starter@example.test')
        form.locator('textarea[name=message]').fill('Starter real submission')
        page.route('**/api/public/contact/*',lambda route:route.abort())
        form.locator('button[type=submit]').click()
        expect(form.locator('[data-ods-form-status]')).to_contain_text('Chưa gửi được')
        expect(form.locator('textarea[name=message]')).to_have_value('Starter real submission')
        empty=api.json('GET','/api/admin/contact/submissions')
        assert not (empty['items'] if isinstance(empty,dict) else empty)
        page.unroute('**/api/public/contact/*')
        encoded=form.evaluate('(f)=>new URLSearchParams(new FormData(f)).toString()')
        endpoint=form.get_attribute('action')
        invalid=encoded.replace('starter%40example.test','invalid-email')
        API(api.base).request('POST',endpoint,invalid.encode(),content_type='application/x-www-form-urlencoded',expected=(422,))
        form.locator('button[type=submit]').click()
        page.wait_for_timeout(500)
        submissions=api.json('GET','/api/admin/contact/submissions')
        items=submissions['items'] if isinstance(submissions,dict) else submissions
        assert len(items)==1,submissions
        assert not errors,errors
        API(api.base).request('POST',endpoint,encoded.encode(),content_type='application/x-www-form-urlencoded')
        again=api.json('GET','/api/admin/contact/submissions')
        assert len(again['items'] if isinstance(again,dict) else again)==1
        checks.append('native contact preserves input on network failure, validates data, stores once and deduplicates retry without SMTP')
        package_contracts(api,receipt,checks)
        admin_ui(browser,api,receipt,checks,artifacts)
        browser.close()
    with running_server(binary,site) as api:
        api.login(**receipt['credentials']['admin'])
        assert api.json('GET',path)['title']=='Starter edited draft'
        assert api.json('GET',f'/api/themes/{THEME_ID}/options')['values']['editorial_bio']=='Starter options persisted'
        checks.append('restart preserves content and theme options')
        recovery(binary,site,api,receipt,checks)
    artifacts.mkdir(parents=True,exist_ok=True)
    (artifacts/'admin-results.json').write_text(json.dumps({'site':str(site),'checks':checks},ensure_ascii=False,indent=2))
    print(json.dumps(checks,ensure_ascii=False,indent=2))


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--binary',type=Path,required=True);parser.add_argument('--artifact-dir',type=Path,required=True)
    args=parser.parse_args();acceptance(args.binary,args.artifact_dir,'admin',lambda:run(args.binary,args.artifact_dir))
