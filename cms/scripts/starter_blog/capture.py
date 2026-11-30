"""Small explicit capture command; full visual comparison lives in the E2E suite."""
from .receipts import load_receipt
from .api import running_server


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
            page.evaluate('document.fonts.ready')
            page.screenshot(path=str(output/f'{name}.png'),full_page=True)
        browser.close()
    return output
