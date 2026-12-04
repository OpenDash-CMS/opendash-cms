import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ASSETS_DIR = path.resolve(__dirname, '../examples/themes/opendashcms-theme/assets');

const { slugifyHeading } = await import(path.join(ASSETS_DIR, 'docs-reader.mjs'));
const { buildSearchUrl } = await import(path.join(ASSETS_DIR, 'docs-search.mjs'));
const { extractCodeText } = await import(path.join(ASSETS_DIR, 'code-copy.mjs'));

// 1. Vietnamese diacritic folding (including đ / Đ)
const used = new Set();
assert.equal(
  slugifyHeading('Cấu hình tiếng Việt & Đổi mật khẩu', used),
  'cau-hinh-tieng-viet-doi-mat-khau',
);

// 2. Collision-free duplicate heading suffixing
const dupUsed = new Set();
assert.equal(slugifyHeading('Configuration', dupUsed), 'configuration');
assert.equal(slugifyHeading('Configuration', dupUsed), 'configuration-2');
assert.equal(slugifyHeading('Configuration', dupUsed), 'configuration-3');

// 3. Empty/symbol-only fallback slug
assert.equal(slugifyHeading('---', new Set()), 'section');

// 4. buildSearchUrl encoding + docs type scope
assert.equal(
  buildSearchUrl('  Wasmi & MCP ', 'VI', 'doc'),
  '/api/public/search?s=Wasmi+%26+MCP&limit=10&locale=vi&type=doc',
);
assert.equal(
  buildSearchUrl('Quickstart', 'en', ''),
  '/api/public/search?s=Quickstart&limit=10&locale=en',
);

// 5. extractCodeText handles mock DOM element cleanly
assert.equal(
  extractCodeText({
    querySelector: () => ({ textContent: './opendash serve' }),
    textContent: 'fallback',
  }),
  './opendash serve',
);

// 6. Security scan: zero innerHTML sinks across theme ESM modules
for (const entry of fs.readdirSync(ASSETS_DIR)) {
  if (entry.endsWith('.mjs')) {
    const src = fs.readFileSync(path.join(ASSETS_DIR, entry), 'utf8');
    assert.equal(
      src.includes('innerHTML'),
      false,
      `Forbidden innerHTML usage found in ${entry}`,
    );
  }
}

console.log('test_opendashcms_theme_browser: PASS');
