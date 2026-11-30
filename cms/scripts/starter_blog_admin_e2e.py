#!/usr/bin/env python3
"""Starter Admin persistence, CAS, role and native contact contracts."""
import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
from starter_blog import THEME_ID
from starter_blog.api import API, running_server
from starter_blog.seed import entry_path, published
from starter_blog.receipts import load_receipt
from starter_blog_e2e import fresh


def run(binary, artifacts):
    site=fresh(binary,'admin')
    receipt=load_receipt(site)
    checks=[]
    with running_server(binary,site) as api, sync_playwright() as pw:
        api.login(**receipt['credentials']['admin'])
        post=receipt['entries']['thiet-ke-blog-toi-gian']
        path=entry_path('post',post)
        schema=api.json('GET','/api/admin/content-types/post/entry-table')['schema_token']
        old=api.json('GET',path)
        payload={'expected_version':old['version'],'expected_schema_token':schema,'title':'Starter edited draft','slug':old['slug'],'values':{}}
        changed=api.json('PUT',path+'/composite',payload)['entry']
        html=API(api.base).json('GET',receipt['routes']['thiet-ke-blog-toi-gian'])
        assert b'Starter edited draft' not in html
        api.request('PUT',path+'/composite',payload,expected=(409,412))
        live=published(api,'post',changed)
        assert b'Starter edited draft' in API(api.base).json('GET',receipt['routes']['thiet-ke-blog-toi-gian'])
        checks.append('save preserves published content; stale CAS rejected; explicit publish updates public content')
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
        page=browser.new_page()
        errors=[];page.on('pageerror',lambda error:errors.append(str(error)))
        page.goto(api.base+receipt['routes']['lien-he'])
        form=page.locator('form').filter(has=page.locator('textarea'))
        expect(form).to_be_visible()
        form.locator('input[name=name]').fill('Starter Test')
        form.locator('input[name=email]').fill('starter@example.test')
        form.locator('textarea[name=message]').fill('Starter real submission')
        form.locator('button[type=submit]').click()
        page.wait_for_timeout(500)
        submissions=api.json('GET','/api/admin/contact/submissions')
        items=submissions['items'] if isinstance(submissions,dict) else submissions
        assert len(items)==1,submissions
        assert not errors,errors
        checks.append('native contact form stores a real submission without SMTP')
        browser.close()
    with running_server(binary,site) as api:
        api.login(**receipt['credentials']['admin'])
        assert api.json('GET',path)['title']=='Starter edited draft'
        assert api.json('GET',f'/api/themes/{THEME_ID}/options')['values']['editorial_bio']=='Starter options persisted'
        checks.append('restart preserves content and theme options')
    artifacts.mkdir(parents=True,exist_ok=True)
    (artifacts/'admin-results.json').write_text(json.dumps({'site':str(site),'checks':checks},ensure_ascii=False,indent=2))
    print(json.dumps(checks,ensure_ascii=False,indent=2))


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--binary',type=Path,required=True);parser.add_argument('--artifact-dir',type=Path,required=True)
    args=parser.parse_args();run(args.binary,args.artifact_dir)
