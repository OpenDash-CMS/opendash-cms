/** Node unit regressions for Data Import API helpers, progress math, and formatting helpers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const reactStubPlugin = {
  name: 'react-stub',
  setup(pluginBuild) {
    pluginBuild.onResolve({ filter: /^react(\/jsx-runtime)?$/ }, (args) => ({
      path: args.path,
      namespace: 'react-stub',
    }));
    pluginBuild.onLoad({ filter: /.*/, namespace: 'react-stub' }, () => ({
      contents: `
        const noop = () => {};
        export const Fragment = Symbol('Fragment');
        export function createContext(v) { return { Provider: noop, _defaultValue: v }; }
        export function forwardRef(fn) { return fn; }
        export function createElement() { return null; }
        export function useCallback(fn) { return fn; }
        export function useContext(ctx) { return ctx?._defaultValue; }
        export function useEffect() {}
        export function useId() { return 'stub-id'; }
        export function useMemo(fn) { return fn(); }
        export function useRef(v) { return { current: v }; }
        export function useState(v) { return [typeof v === 'function' ? v() : v, noop]; }
        export function jsx() { return null; }
        export function jsxs() { return null; }
        export default { createContext, forwardRef, createElement, useCallback, useContext, useEffect, useId, useMemo, useRef, useState, Fragment };
      `,
      loader: 'js',
    }));
  },
};

const [{ outputFiles: [apiOut] }, { outputFiles: [historyOut] }] = await Promise.all([
  build({
    entryPoints: [fileURLToPath(new URL('../src/api/dataImport.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/features/operations/DataImportHistoryTable.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
]);

const dataImportApi = await import(
  `data:text/javascript;base64,${Buffer.from(apiOut.text).toString('base64')}`
);
const historyHelpers = await import(
  `data:text/javascript;base64,${Buffer.from(historyOut.text).toString('base64')}`
);

test('DEFAULT_WXR_RUN_OPTIONS sets safe defaults with external sideload disabled', () => {
  assert.deepEqual(dataImportApi.DEFAULT_WXR_RUN_OPTIONS, {
    conflict_mode: 'upsert',
    sideload_media: true,
    sideload_external_images: false,
    generate_redirects: true,
    force_draft: false,
    strip_shortcodes: true,
    preserve_publish_dates: true,
  });
});

test('isActiveImportState, computeImportProgressPercent, and importStateBadgeTone track states cleanly', () => {
  assert.equal(dataImportApi.isActiveImportState('queued'), true);
  assert.equal(dataImportApi.isActiveImportState('running'), true);
  assert.equal(dataImportApi.isActiveImportState('staged'), false);
  assert.equal(dataImportApi.isActiveImportState('succeeded'), false);
  assert.equal(dataImportApi.isActiveImportState('rolled_back'), false);

  assert.equal(
    dataImportApi.computeImportProgressPercent({
      phase: 'queued',
      terms_done: 0,
      terms_total: 0,
      entries_done: 0,
      entries_total: 0,
      media_downloaded: 0,
      media_reused: 0,
      redirects_created: 0,
      warnings_count: 0,
    }),
    0,
  );
  assert.equal(
    dataImportApi.computeImportProgressPercent({
      phase: 'entries',
      terms_done: 5,
      terms_total: 5,
      entries_done: 10,
      entries_total: 25,
      media_downloaded: 2,
      media_reused: 0,
      redirects_created: 1,
      warnings_count: 0,
    }),
    50,
  );
  assert.equal(
    dataImportApi.computeImportProgressPercent({
      phase: 'done',
      terms_done: 0,
      terms_total: 0,
      entries_done: 0,
      entries_total: 0,
      media_downloaded: 0,
      media_reused: 0,
      redirects_created: 0,
      warnings_count: 0,
    }),
    100,
  );

  assert.equal(dataImportApi.importStateBadgeTone('succeeded'), 'success');
  assert.equal(dataImportApi.importStateBadgeTone('running'), 'warning');
  assert.equal(dataImportApi.importStateBadgeTone('failed'), 'danger');
  assert.equal(dataImportApi.importStateBadgeTone('rolled_back'), 'neutral');
});

test('history helpers format states and warning codes deterministically', () => {
  const passThrough = (s, params) =>
    params ? s.replace(/\{\{(\w+)\}\}/g, (_, k) => String(params[k] ?? '')) : s;
  assert.equal(historyHelpers.formatImportJobState('staged', passThrough), 'Staged');
  assert.equal(historyHelpers.formatImportJobState('rolled_back', passThrough), 'Rolled back');
  assert.match(
    historyHelpers.formatImportWarningLine(
      { code: 'ignored_post_type', severity: 'warning', external_id: null, message: 'product x2' },
      passThrough,
    ),
    /product x2/,
  );
});

test('preflightWxrImport, startDataImportJob, and rollbackDataImportJob issue expected requests', async () => {
  const calls = [];
  const origFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), init });
    return new Response(JSON.stringify({ id: 'a'.repeat(64), state: 'staged' }), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    });
  };
  try {
    const fakeFile = new File(['<rss version="2.0"></rss>'], 'wp export.xml', {
      type: 'application/xml',
    });
    await dataImportApi.preflightWxrImport('csrf-123', fakeFile, {
      targetLocale: 'vi',
      sourceScope: 'https://legacy.example',
    });
    assert.equal(
      calls[0].url,
      '/api/admin/operations/imports/wxr/preflight?target_locale=vi&source_scope=https%3A%2F%2Flegacy.example',
    );
    assert.equal(calls[0].init.method, 'POST');
    assert.equal(calls[0].init.headers['X-CSRF-Token'], 'csrf-123');
    assert.equal(calls[0].init.headers['X-File-Name'], 'wp%20export.xml');

    const jobId = 'a'.repeat(64);
    await dataImportApi.startDataImportJob('csrf-123', jobId, 1, dataImportApi.DEFAULT_WXR_RUN_OPTIONS);
    assert.equal(calls[1].url, `/api/admin/operations/imports/${jobId}/start`);
    assert.deepEqual(JSON.parse(calls[1].init.body), {
      expected_version: 1,
      options: dataImportApi.DEFAULT_WXR_RUN_OPTIONS,
    });

    await dataImportApi.rollbackDataImportJob('csrf-123', jobId, 3);
    assert.equal(calls[2].url, `/api/admin/operations/imports/${jobId}/rollback`);
    assert.deepEqual(JSON.parse(calls[2].init.body), {
      expected_version: 3,
      confirm: true,
    });

    const wcFile = new File(['Name,Regular price\nTee,100000\n'], 'wc.csv', { type: 'text/csv' });
    await dataImportApi.preflightWooCommerceImport('csrf-123', wcFile, { targetLocale: 'vi' });
    assert.equal(calls[3].url, '/api/admin/operations/imports/woocommerce/preflight?target_locale=vi');

    const shpFile = new File(['Product Name,Price\nBag,200000\n'], 'shopee.csv', { type: 'text/csv' });
    await dataImportApi.preflightShopeeImport('csrf-123', shpFile, {
      targetLocale: 'vi',
      sourceScope: 'shop-2',
    });
    assert.equal(calls[4].url, '/api/admin/operations/imports/shopee/preflight?target_locale=vi&source_scope=shop-2');

    await dataImportApi.startCommerceImportJob('csrf-123', jobId, 2, dataImportApi.DEFAULT_COMMERCE_RUN_OPTIONS);
    assert.equal(calls[5].url, `/api/admin/operations/imports/${jobId}/start`);
    assert.deepEqual(JSON.parse(calls[5].init.body), {
      expected_version: 2,
      commerce_options: dataImportApi.DEFAULT_COMMERCE_RUN_OPTIONS,
    });

    const shopifyFile = new File(['Handle,Title,Variant Price\nmug,Mug,19.99\n'], 'shopify.csv', { type: 'text/csv' });
    await dataImportApi.preflightShopifyImport('csrf-123', shopifyFile, {
      targetLocale: 'vi',
      sourceScope: 'shopify-us',
    });
    assert.equal(calls[6].url, '/api/admin/operations/imports/shopify/preflight?target_locale=vi&source_scope=shopify-us');
  } finally {
    globalThis.fetch = origFetch;
  }
});

test('Wave 2 commerce helpers, toImportListItem parity, and warning translations behave deterministically', () => {
  assert.equal(dataImportApi.MAX_COMMERCE_UPLOAD_BYTES, 16 * 1024 * 1024);
  assert.equal(dataImportApi.isCommerceSourceKind('wordpress_wxr'), false);
  assert.equal(dataImportApi.isCommerceSourceKind('woocommerce_csv'), true);
  assert.equal(dataImportApi.isCommerceSourceKind('shopee_export'), true);
  assert.equal(dataImportApi.isCommerceSourceKind('shopify_csv'), true);
  assert.deepEqual(dataImportApi.DEFAULT_COMMERCE_RUN_OPTIONS, {
    conflict_mode: 'upsert',
    sideload_images: true,
    update_inventory: true,
    force_draft: false,
    strip_shortcodes: true,
    default_weight_unit: 'grams',
  });

  const item = dataImportApi.toImportListItem({
    id: 'b'.repeat(64),
    source_kind: 'woocommerce_csv',
    source_scope: 'default',
    target_locale: 'vi',
    version: 3,
    state: 'succeeded',
    original_filename: 'wc.csv',
    file_bytes: 512,
    progress: {
      phase: 'done',
      terms_done: 1,
      terms_total: 1,
      entries_done: 1,
      entries_total: 1,
      media_downloaded: 1,
      media_reused: 0,
      redirects_created: 0,
      warnings_count: 2,
    },
    summary: null,
    rollback_summary: null,
    warnings: [],
    warnings_total: 4,
    can_rollback: true,
    rollback_created_counts: { redirects: 0, entries: 1, terms: 1, media: 1, variants: 2 },
    error_code: null,
    error_message: null,
    error_message_display: null,
    created_at: '2026-12-25T00:00:00Z',
    started_at: null,
    finished_at: null,
    rolled_back_at: null,
  });
  assert.equal(item.warnings_count, 4);

  const passThrough = (s, params) =>
    params ? s.replace(/\{\{(\w+)\}\}/g, (_, k) => String(params[k] ?? '')) : s;
  assert.equal(historyHelpers.formatImportSourceLabel('woocommerce_csv', passThrough), 'WooCommerce');
  assert.equal(historyHelpers.formatImportSourceLabel('shopee_export', passThrough), 'Shopee');
  assert.equal(historyHelpers.formatImportSourceLabel('shopify_csv', passThrough), 'Shopify');
  assert.match(
    historyHelpers.formatImportWarningLine(
      { code: 'shopify_gift_card_skipped', severity: 'info', external_id: 'product:gc', message: 'GiftCard' },
      passThrough,
    ),
    /GiftCard/,
  );
  assert.match(
    historyHelpers.formatImportWarningLine(
      { code: 'sku_collision_cleared', severity: 'warning', external_id: 'p1', message: 'SKU-1' },
      passThrough,
    ),
    /SKU-1/,
  );
  assert.match(
    historyHelpers.formatImportWarningLine(
      { code: 'rollback_product_has_digital_files', severity: 'warning', external_id: 'p2', message: 'kept' },
      passThrough,
    ),
    /kept/,
  );
});
