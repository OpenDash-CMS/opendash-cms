"""Small explicit capture command; full visual comparison lives in the E2E suite."""
from .receipts import load_receipt
from .api import running_server

_active_report = None

def record_browser(browser):
    if _active_report is not None:
        _active_report["browser_version"] = browser.version



def browser_ready(page):
    page.evaluate('document.fonts.ready')
    page.evaluate('Promise.all([...document.images].map(i => { i.loading="eager"; return i.decode().catch(() => {}); }))')


def capture(binary, site):
    from playwright.sync_api import sync_playwright
    receipt = load_receipt(site)
    output = site / 'captures'
    output.mkdir(exist_ok=True)
    with running_server(binary,site) as api, sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome',headless=True)
        page = browser.new_page(viewport={'width':1440,'height':1000})
        for name,slug in [('home','home'),('topics','chu-de'),('post','thiet-ke-blog-toi-gian'),('about','gioi-thieu')]:
            page.goto(api.base+receipt['routes'][slug])
            browser_ready(page)
            page.screenshot(path=str(output/f'{name}.png'),full_page=True)
        browser.close()
    return output


def acceptance(binary, artifacts, name, action):
    """Always retain environment identity and PASS/FAIL evidence, without credentials."""
    import hashlib
    import json
    import subprocess
    import time
    import platform
    global _active_report
    from . import ROOT, FIXTURE, THEME
    from .seed import package_theme
    started = time.monotonic()
    artifacts.mkdir(parents=True, exist_ok=True)
    report = {
        'source_sha':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
        'source_dirty':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT,text=True).strip()),
        'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),
        'binary_version':subprocess.check_output([str(binary.resolve()),'--version'],text=True).strip(),
        'suite':name,
        'platform':platform.platform(),
        'machine':platform.machine(),
        'fixture_version':json.loads((FIXTURE/'manifest.json').read_text())['version'],
        'theme_version':json.loads((THEME/'theme.json').read_text())['version'],
        'theme_sha256_before':hashlib.sha256(package_theme()).hexdigest(),
    }
    _active_report = report
    try:
        action()
        report['result']='PASS'
    except Exception as error:
        report['result']='FAIL'
        report['failure_type']=type(error).__name__
        raise
    finally:
        report['theme_sha256_after']=hashlib.sha256(package_theme()).hexdigest()
        _active_report = None
        report['elapsed_seconds']=round(time.monotonic()-started,3)
        (artifacts/f'{name}-evidence.json').write_text(json.dumps(report,indent=2)+'\n')
