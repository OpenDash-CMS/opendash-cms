#!/usr/bin/env python3
"""Pinned browser pixel comparison. Baseline writes require --update-baselines."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import platform
from playwright.sync_api import sync_playwright
from starter_blog import FIXTURE
from starter_blog.capture import acceptance, record_browser
from starter_blog.api import running_server
from starter_blog.receipts import load_receipt
from starter_blog_e2e import fresh, ready


def data_url(path):
    return 'data:image/png;base64,'+base64.b64encode(path.read_bytes()).decode()


def run(binary, artifacts, update=False):
    site=fresh(binary,'visual');receipt=load_receipt(site)
    baseline=FIXTURE/'visual-baselines'
    artifacts.mkdir(parents=True,exist_ok=True)
    baseline.mkdir(exist_ok=True)
    manifest_path=baseline/'manifest.json'
    with running_server(binary,site) as api, sync_playwright() as pw:
        browser=pw.chromium.launch(channel='chrome',headless=True)
        record_browser(browser)
        environment={'browser':browser.version,'os':platform.system(),'machine':platform.machine(),'fixture_sha256':receipt['semantic_sha256'],'threshold':0.2,'max_difference':0.01}
        old=json.loads(manifest_path.read_text()) if manifest_path.exists() else None
        if not update and (not old or old['environment']!=environment):
            raise AssertionError('Baseline environment differs/missing. Review changes and explicitly use --update-baselines.')
        manifest={'environment':environment,'images':{}}
        comparisons={}
        for width,height,suffix in [(1440,1000,'desktop'),(390,844,'mobile')]:
            page=browser.new_page(viewport={'width':width,'height':height},device_scale_factor=1,color_scheme='light')
            for name,slug in [('home','home'),('topics','chu-de'),('post','thiet-ke-blog-toi-gian'),('about','gioi-thieu')]:
                page.goto(api.base+receipt['routes'][slug]);ready(page)
                page.add_style_tag(content='*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}')
                page.locator('time').evaluate_all("nodes=>nodes.forEach(n=>n.textContent='30.11.2026')")
                file=f'{name}-{suffix}.png';actual=artifacts/file
                page.screenshot(path=str(actual),full_page=True)
                manifest['images'][file]={'width':width,'height':height,'sha256':hashlib.sha256(actual.read_bytes()).hexdigest(),'route_key':slug}
                expected=baseline/file
                if update:
                    expected.write_bytes(actual.read_bytes())
                    if name=='home' and suffix=='desktop':
                        from starter_blog import THEME
                        session=page.context.new_cdp_session(page)
                        shot=session.send('Page.captureScreenshot',{'format':'webp','quality':85,'clip':{'x':0,'y':0,'width':1200,'height':800,'scale':1}})
                        (THEME/'assets/screenshot.webp').write_bytes(base64.b64decode(shot['data']))
                        session.detach()
                else:
                    if not expected.exists():raise AssertionError(f'Missing baseline: {file}')
                    assert hashlib.sha256(expected.read_bytes()).hexdigest()==old['images'][file]['sha256'],f'Baseline hash differs: {file}'
                    result=page.evaluate('''async ([a,b])=>{const load=src=>new Promise((ok,no)=>{let i=new Image;i.onload=()=>ok(i);i.onerror=no;i.src=src});let [x,y]=await Promise.all([load(a),load(b)]);if(x.width!==y.width||x.height!==y.height)return {dimensionMismatch:true};let c=document.createElement('canvas');c.width=x.width;c.height=x.height;let ctx=c.getContext('2d');ctx.fillStyle='#f7f9fb';ctx.fillRect(0,0,c.width,c.height);ctx.drawImage(x,0,0);let d=ctx.getImageData(0,0,c.width,c.height);ctx.fillRect(0,0,c.width,c.height);ctx.drawImage(y,0,0);let e=ctx.getImageData(0,0,c.width,c.height),n=0;for(let i=0;i<d.data.length;i+=4){let bad=[0,1,2].some(k=>Math.abs(d.data[i+k]-e.data[i+k])/255>0.2);if(bad)n++;e.data[i]=bad?255:230;e.data[i+1]=bad?0:230;e.data[i+2]=bad?0:230;e.data[i+3]=255;}ctx.putImageData(e,0,0);return {ratio:n/(c.width*c.height),diff:c.toDataURL('image/png')};}''',[data_url(expected),data_url(actual)])
                    comparisons[file]=result.get('ratio','dimensions')
                    if result.get('dimensionMismatch') or result['ratio']>0:
                        (artifacts/f'{name}-{suffix}-expected.png').write_bytes(expected.read_bytes())
                        if 'diff' in result:(artifacts/f'{name}-{suffix}-diff.png').write_bytes(base64.b64decode(result['diff'].split(',')[1]))
                    if result.get('dimensionMismatch') or result['ratio']>.01:
                        if 'diff' in result:(artifacts/f'{name}-{suffix}-diff.png').write_bytes(base64.b64decode(result['diff'].split(',')[1]))
                        raise AssertionError(f'Visual difference {file}: {result.get("ratio","dimensions")}')
            page.close()
        for slug in ['home','thiet-ke-blog-toi-gian']:
            page=browser.new_page(viewport={'width':1440,'height':1000},color_scheme='dark')
            page.goto(api.base+receipt['routes'][slug]);ready(page)
            assert page.evaluate("getComputedStyle(document.body).backgroundColor")=='rgb(17, 24, 32)'
            page.screenshot(path=str(artifacts/f'dark-{slug}.png'),full_page=True);page.close()
        browser.close()
    if update:manifest_path.write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
    (artifacts/'visual-results.json').write_text(json.dumps({'updated_baselines':update,'environment':environment,'images':list(manifest['images']),'comparisons':comparisons},indent=2))
    print('PASS: eight reference captures and two dark-mode captures')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--binary',type=Path,required=True);parser.add_argument('--artifact-dir',type=Path,required=True);parser.add_argument('--update-baselines',action='store_true')
    args=parser.parse_args();acceptance(args.binary,args.artifact_dir,'visual',lambda:run(args.binary,args.artifact_dir,args.update_baselines))
