#!/usr/bin/env python3
"""Native Starter reader journeys on a fresh isolated fixture."""
import argparse
import json
from pathlib import Path
import time
from playwright.sync_api import sync_playwright, expect
from starter_blog.capture import acceptance, browser_ready, record_browser
from starter_blog.api import API, running_server
from starter_blog.seed import seed
from starter_blog.receipts import load_receipt


def fresh(binary, prefix):
    return seed(binary,f'{prefix}-{time.time_ns()}')[0]


def ready(page):
    browser_ready(page)

def run(binary, artifacts):
    site = fresh(binary,'reader')
    receipt = load_receipt(site)
    checks = []
    with running_server(binary,site) as api, sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome',headless=True,ignore_default_args=['--disable-back-forward-cache'])
        record_browser(browser)
        ctx = browser.new_context(viewport={'width':1440,'height':1000})
        ctx.grant_permissions(['clipboard-read','clipboard-write'],origin=api.base)
        page = ctx.new_page()
        errors, bad = [], []
        page.on('pageerror', lambda error:errors.append(str(error)))
        page.on('response',lambda response:bad.append((response.status,response.url)) if response.status>=400 else None)
        page.add_init_script("document.addEventListener('securitypolicyviolation',e => (window.__csp ||= []).push(e.violatedDirective))")
        for name in ['home','chu-de','gioi-thieu','lien-he','thiet-ke-blog-toi-gian']:
            response = page.goto(api.base+receipt['routes'][name])
            assert response.status==200,(name,response.status)
            expect(page.locator('main h1:visible')).to_be_visible()
            assert 'STARTER_PRIVATE_DRAFT_SENTINEL' not in page.content()
            ready(page)
            assert page.evaluate('Array.from(document.images).every(i=>i.complete && i.naturalWidth>0)')
            assert not page.evaluate('window.__csp || []')
        checks.append('four reference surfaces, contact, local assets, CSP and private draft exclusion')
        page.goto(api.base+'/')
        seen = set()
        while True:
            urls = page.locator('.ods-post-card h2 a').evaluate_all('(nodes)=>nodes.map(n=>n.getAttribute("href"))')
            assert not seen.intersection(urls),'duplicated pagination entries'
            seen.update(urls)
            next_link = page.locator('a[rel=next]')
            if next_link.count()==0:break
            next_link.click()
        assert len(seen)==24,len(seen)
        checks.append('all 24 published posts reachable exactly once through native pagination')
        api.login(**receipt['credentials']['admin'])
        terms=api.json('GET','/api/admin/taxonomy/terms?kind=category&limit=100')
        terms=terms['items'] if isinstance(terms,dict) else terms
        urls={x['slug']:x['public_url'] for x in terms}
        page.goto(api.base+urls['thiet-ke'])
        assert page.locator('.ods-post-card').count()==20
        page.locator('a[rel=next]').click()
        assert page.locator('.ods-post-card').count()==1
        for slug in ['typography']:
            page.goto(api.base+urls[slug])
            assert page.locator('a[rel=next]').count()==0
        checks.append('populated category pagination and sparse/empty taxonomy archives')
        page.goto(api.base+receipt['routes']['thiet-ke-blog-toi-gian'])
        expect(page.locator('[data-ods-toc]').first).to_be_visible()
        ids = page.locator('[data-ods-article-content] h2,[data-ods-article-content] h3').evaluate_all('(nodes)=>nodes.map(n=>n.id)')
        page.locator('[data-ods-toc] a').first.click()
        assert page.locator('[data-ods-article-content] h2').first.bounding_box()['y']>=64
        assert len(ids)==len(set(ids)) and all(ids)
        button = page.locator('[data-ods-copy-code]').first
        expect(button).to_be_visible()
        expected_code=page.locator('pre > code').first.text_content()
        button.click()
        assert page.evaluate('navigator.clipboard.readText()')==expected_code
        page.locator('[data-ods-copy-link]').click()
        assert page.evaluate('navigator.clipboard.readText()')==page.evaluate("document.querySelector('link[rel=canonical]')?.href || document.querySelector('[data-ods-permalink]').href")
        bookmark = page.locator('[data-ods-bookmark]').first
        bookmark.click()
        expect(bookmark).to_have_attribute('aria-pressed','true')
        page.reload()
        expect(page.locator('[data-ods-bookmark]').first).to_have_attribute('aria-pressed','true')
        page.locator('[data-ods-color]').click()
        assert page.locator('html').get_attribute('data-ods-mode')=='dark'
        page.evaluate("import(document.querySelector('script[src*=starter]').src).then(m=>{m.initialize();m.initialize()})")
        assert page.locator('[data-ods-copy-code]').count()==1
        article_url=page.url
        page.goto(api.base+receipt['routes']['chu-de'])
        page.go_back(wait_until='commit')
        assert page.url==article_url
        expect(page.locator('[data-ods-copy-code]')).to_have_count(1)
        before_back=page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')
        page.locator('[data-ods-bookmark]').first.click()
        expect(page.locator('[data-ods-bookmark]').first).to_have_attribute('aria-pressed','false' if before_back=='true' else 'true')
        # Also force the cache lifecycle events so the regression is covered when Chrome chooses not to cache under automation.
        page.evaluate("dispatchEvent(new PageTransitionEvent('pagehide',{persisted:true}));dispatchEvent(new PageTransitionEvent('pageshow',{persisted:true}))")
        expect(page.locator('[data-ods-copy-code]')).to_have_count(1)
        page.locator('[data-ods-copy-code]').click()
        assert page.evaluate('navigator.clipboard.readText()')==expected_code
        page.evaluate("() => { Storage.prototype.setItem=function(){throw new DOMException('Quota exceeded','QuotaExceededError')}; }")
        before=page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')
        page.locator('[data-ods-bookmark]').first.click()
        expect(page.locator('[data-ods-status]')).to_contain_text('Không lưu được')
        assert page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')==before
        checks.append('duplicate heading IDs, exact clipboard output, persisted bookmarks, honest quota failure, dark mode, Back/cache restoration and idempotent initialization')
        page.goto(api.base+receipt['routes']['chu-de'])
        page.locator('[data-ods-directory-input]').fill('thiet ke')
        assert page.locator('[data-ods-term]:visible').count()==1
        for width in [320,390,768,1440]:
            page.set_viewport_size({'width':width,'height':844})
            for slug in ['home','chu-de','gioi-thieu','thiet-ke-blog-toi-gian']:
                page.goto(api.base+receipt['routes'][slug]);ready(page)
                assert page.evaluate('document.documentElement.scrollWidth <= innerWidth+1'),(slug,width)
        checks.append('accent-insensitive topic directory and four-width reflow')
        page.goto(api.base+'/?s=thi%E1%BA%BFt+k%E1%BA%BF')
        assert page.locator('.ods-search-results article').count()>0
        page.goto(api.base+'/?s=zzznomatchingstarterzzz')
        assert page.locator('.ods-search-results article').count()==0
        assert not errors,errors
        assert not bad,bad
        ctx.close()
        nojs = browser.new_context(java_script_enabled=False)
        plain = nojs.new_page()
        for slug in ['home','chu-de','gioi-thieu','thiet-ke-blog-toi-gian']:
            assert plain.goto(api.base+receipt['routes'][slug]).status==200
            expect(plain.locator('main h1:visible')).to_be_visible()
        plain.set_viewport_size({'width':390,'height':844})
        plain.goto(api.base+'/')
        menu=plain.locator('.ods-mobile-menu')
        menu.locator('summary').focus();menu.locator('summary').press('Enter')
        expect(menu).to_have_attribute('open','')
        menu.get_by_role('link',name='Chủ đề',exact=True).focus()
        menu.get_by_role('link',name='Chủ đề',exact=True).press('Enter')
        expect(plain.locator('main h1')).to_contain_text('Khám phá')
        assert plain.goto(api.base+'/starter-does-not-exist').status==404
        nojs.close();browser.close()
        anonymous = API(api.base)
        draft = receipt['entries']['ban-nhap-1']
        if draft.get('public_url'):
            anonymous.request('GET',draft['public_url'],expected=(404,))
        anonymous.request('GET',f'/media/{receipt["media"]["draft-only"]}/file',expected=(404,))
        checks.append('search accents/empty, JS-disabled reading, real 404 and draft-only media exclusion')
    artifacts.mkdir(parents=True,exist_ok=True)
    (artifacts/'reader-results.json').write_text(json.dumps({'site':str(site),'checks':checks},ensure_ascii=False,indent=2))
    print(json.dumps(checks,ensure_ascii=False,indent=2))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--artifact-dir',type=Path,required=True)
    args=parser.parse_args();acceptance(args.binary,args.artifact_dir,'reader',lambda:run(args.binary,args.artifact_dir))


if __name__=='__main__':main()
