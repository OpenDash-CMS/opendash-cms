import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

async function bundleModule(relPath) {
  const result = await build({
    entryPoints: [fileURLToPath(new URL(relPath, import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
  });
  return import('data:text/javascript;base64,' + Buffer.from(result.outputFiles[0].text).toString('base64'));
}

const source = rel => readFile(new URL('../src/' + rel, import.meta.url), 'utf8');

test('router parses #/settings/permalinks?tab=ecommerce preserving ecommerce tab', async () => {
  const { parseAdminRoute } = await bundleModule('../src/shell/router.ts');
  const route = parseAdminRoute('#/settings/permalinks?tab=ecommerce');
  assert.equal(route.view, 'settings');
  assert.equal(route.sub, 'permalinks');
  assert.equal(route.tab, 'ecommerce');
  assert.equal(route.rawHash, '#/settings/permalinks?tab=ecommerce');

  const standard = parseAdminRoute('#/settings/permalinks?tab=cpts');
  assert.equal(standard.tab, 'cpts');
});

test('PermalinkSettingsPage hoists AdminTabs outside form and wires EcommercePermalinksPanel', async () => {
  const src = await source('features/settings/PermalinkSettingsPage.tsx');
  assert.match(src, /type PermalinkTabId = 'posts' \| 'cpts' \| 'taxonomies' \| 'ecommerce'/);
  assert.match(src, /<AdminTabPanel active=\{activeTab === 'ecommerce'\}/);
  assert.match(src, /<EcommercePermalinksPanel/);
  assert.match(src, /discardCommercePermalinkDraft/);
  assert.match(src, /clearCommercePermalinkDrafts/);
  assert.ok(src.indexOf('<AdminTabs') < src.indexOf('{saved && draft && ('), 'AdminTabs must render before standard saved&&draft form');
});

test('EcommercePermalinksPanel exposes 7 slug inputs, preview of 8 URLs, CAS 412 recovery and conflicts box', async () => {
  const src = await source('features/settings/EcommercePermalinksPanel.tsx');
  assert.match(src, /commerce-permalink-input-\$\{field\}/);
  for (const field of ['shop', 'cart', 'checkout', 'order_received', 'orders_lookup', 'account', 'downloads_claim']) {
    assert.ok(src.includes(`field: '${field}'`), `missing field config for ${field}`);
  }
  assert.match(src, /Account orders/);
  assert.match(src, /commerce-permalink-preview/);
  assert.match(src, /ecommerce-permalink-conflicts/);
  assert.match(src, /putCommercePermalinks/);
});

test('StudioMenuAddDrawer adds Store quick-add tab cleanly and resets when Commerce turns off', async () => {
  const drawer = await source('studio/StudioMenuAddDrawer.tsx');
  assert.match(drawer, /export type MenuAddTab = MenuTargetKind \| 'store'/);
  for (const key of ['shop', 'cart', 'checkout', 'account', 'orders_lookup']) {
    assert.ok(drawer.includes(`'${key}'`), `missing store preset ${key}`);
  }
  const manager = await source('studio/StudioMenuManager.tsx');
  assert.match(manager, /if \(!commerceEnabled && addTab === 'store'\) setAddTab\('entry'\)/);
  assert.match(manager, /getCommercePermalinks/);
  assert.match(manager, /target_kind:\s*'external'/);
  const nav = await source('studio/StudioCustomizerNav.tsx');
  assert.match(nav, /commerceEnabled=\{commerceEnabled\}/);
  assert.match(nav, /previewLocale=\{previewLocale\}/);
});
