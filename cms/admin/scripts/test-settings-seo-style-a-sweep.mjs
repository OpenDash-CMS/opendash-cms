import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { build, transform } from 'esbuild';

let mockUpdate = async () => ({});
let mockDelete = async () => {};
class MockApiClientError extends Error {
  constructor(status, message = 'error') { super(message); this.status = status; }
}
globalThis.__P2_REDIRECT_MOCKS__ = {
  updateManualRedirect: (...args) => mockUpdate(...args),
  deleteManualRedirect: (...args) => mockDelete(...args),
  ApiClientError: MockApiClientError,
};

const commonStubs = {
  name: 'p2-stubs',
  setup(b) {
    b.onResolve({ filter: /^react(\/jsx-runtime)?$/ }, args => ({ path: args.path, namespace: 'react-stub' }));
    b.onLoad({ filter: /.*/, namespace: 'react-stub' }, () => ({
      contents: `
        const noop = () => {};
        export const Fragment = Symbol('Fragment');
        export function createContext(v) { return { Provider: noop, _defaultValue: v }; }
        export function createElement(type, props, ...children) { return { type, props: props ?? {}, children }; }
        export function useState(v) { return [typeof v === 'function' ? v() : v, noop]; }
        export function useEffect() {}
        export function useCallback(fn) { return fn; }
        export function useMemo(fn) { return fn(); }
        export function useRef(v) { return { current: v }; }
        export function useContext(ctx) { return ctx?._defaultValue; }
        export const jsx = (type, props) => ({ type, props: props ?? {} });
        export const jsxs = jsx;
        export default { createContext, createElement, useState, useEffect, useCallback, useMemo, useRef, useContext, Fragment };
      `,
      loader: 'js',
    }));
    b.onResolve({ filter: /i18n[\\/]index\.tsx$/ }, () => ({ path: 'i18n-stub', namespace: 'i18n-stub' }));
    b.onLoad({ filter: /.*/, namespace: 'i18n-stub' }, () => ({
      contents: `
        export const __ = s => s;
        export const N__ = s => s;
        export const _n = (a, b, n) => (n === 1 ? a : b);
        export const _x = s => s;
        export function useI18n() { return { __: s => s, N__: s => s, _n, _x, locale: 'en' }; }
      `,
      loader: 'js',
    }));
    b.onResolve({ filter: /AdminPrimitives\.tsx$/ }, () => ({ path: 'prims-stub', namespace: 'prims-stub' }));
    b.onLoad({ filter: /.*/, namespace: 'prims-stub' }, () => ({
      contents: `
        export const ADMIN_CHECKBOX_CLASS = 'chk';
        export const ADMIN_CONTROL_CLASS = 'ctrl';
        export const ADMIN_TOOLBAR_INPUT_CLASS = 't-in';
        export const ADMIN_TOOLBAR_SELECT_CLASS = 't-sel';
        export function AdminAlert() { return null; }
        export function AdminBadge() { return null; }
        export function AdminButton() { return null; }
        export function AdminEmptyState() { return null; }
        export function AdminSubPanel() { return null; }
        export function AdminTabs(props) { return { type: 'AdminTabs', props }; }
      `,
      loader: 'js',
    }));
    b.onResolve({ filter: /api[\\/]redirects\.ts$/ }, () => ({ path: 'redir-api', namespace: 'redir-api' }));
    b.onLoad({ filter: /.*/, namespace: 'redir-api' }, () => ({
      contents: `
        export const updateManualRedirect = (...a) => globalThis.__P2_REDIRECT_MOCKS__.updateManualRedirect(...a);
        export const deleteManualRedirect = (...a) => globalThis.__P2_REDIRECT_MOCKS__.deleteManualRedirect(...a);
      `,
      loader: 'js',
    }));
    b.onResolve({ filter: /api[\\/]client\.ts$/ }, () => ({ path: 'client-api', namespace: 'client-api' }));
    b.onLoad({ filter: /.*/, namespace: 'client-api' }, () => ({
      contents: `
        export const ApiClientError = globalThis.__P2_REDIRECT_MOCKS__.ApiClientError;
        export async function requestJson() { return {}; }
      `,
      loader: 'js',
    }));
  },
};

async function loadBundled(relPath) {
  const { outputFiles } = await build({
    entryPoints: [fileURLToPath(new URL(relPath, import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022', plugins: [commonStubs],
  });
  return import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].text).toString('base64')}`);
}

const [{ code: pollCode }, { code: robotsCode }, { code: tzCode }, { code: cloudCode }, bulkMod, localeMod, countryMod, packLabelsMod, attrMod, dashMod, pageJumpMod] = await Promise.all([
  transform(await readFile(new URL('../src/features/seo/sitemapPolling.ts', import.meta.url), 'utf8'), { loader: 'ts', format: 'esm' }),
  loadBundled('../src/features/seo/RobotsFields.tsx').then(m => ({ code: m })),
  loadBundled('../src/features/system/GeneralDateTimeFields.tsx').then(m => ({ code: m })),
  loadBundled('../src/features/cloud-library/CloudLibraryBrowser.tsx').then(m => ({ code: m })),
  loadBundled('../src/features/operations/redirectBulkActions.ts'),
  loadBundled('../src/components/LocaleTabs.tsx'),
  loadBundled('../src/features/commerce/commerceCountryCodes.ts'),
  loadBundled('../src/features/settings/languagePackLabels.ts'),
  loadBundled('../src/features/commerce/CommerceAttributes.tsx'),
  loadBundled('../src/api/dashboard.ts'),
  loadBundled('../src/components/AdminPageJump.tsx'),
]);

const { shouldPollSitemapStatus } = await import(`data:text/javascript;base64,${Buffer.from(pollCode).toString('base64')}`);
const { robotOptionLabel } = robotsCode;
const { filterTimezoneOptions } = tzCode;
const { resolveCloudTaxonomyLabel, cloudPatternDisableReason } = cloudCode;
const { reconcileSelectedRedirectIds, createManualRedirectDraft, editManualRedirectDraft, csvImportRedirectDraft, executeRedirectBulkAction } = bulkMod;
const { LocaleTabs } = localeMod;
const { parseCountryCodes, formatCountryCodes, toShippingZoneDrafts, toShippingZonePayload } = countryMod;
const { packSourceLabel } = packLabelsMod;
const { resolveAttributeLabel, pruneEmptyLabels } = attrMod;
const { formatCmsVersionTag } = dashMod;
const { parsePageJumpTarget } = pageJumpMod;

test('shouldPollSitemapStatus pauses when inactive, hidden, or settled ready', () => {
  const ready = { phase: 'ready', dirty_count: 0 };
  assert.equal(shouldPollSitemapStatus({ active: false, visible: true, status: null, rebuilding: true }), false);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: false, status: null, rebuilding: true }), false);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: true, status: ready, rebuilding: false }), false);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: true, status: null, rebuilding: false }), true);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: true, status: ready, rebuilding: true }), true);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: true, status: { phase: 'building', dirty_count: 0 }, rebuilding: false }), true);
  assert.equal(shouldPollSitemapStatus({ active: true, visible: true, status: { phase: 'ready', dirty_count: 2 }, rebuilding: false }), true);
});

test('robotOptionLabel maps directive keys cleanly', () => {
  assert.match(robotOptionLabel('noindex', s => s), /noindex/);
  assert.match(robotOptionLabel('nofollow', s => s), /nofollow/);
  assert.match(robotOptionLabel('nosnippet', s => s), /nosnippet/);
});

test('redirectBulkActions reconciles IDs, handles enable/disable/delete and partial 412 conflicts', async () => {
  const rows = [
    { id: 1, source_path: '/a', target_url: '/b', status_code: 301, enabled: true, note: '', version: 2, hits: 0, created_at: '', updated_at: '' },
    { id: 2, source_path: '/c', target_url: '/d', status_code: 302, enabled: true, note: 'hi', version: 3, hits: 0, created_at: '', updated_at: '' },
    { id: 3, source_path: '/e', target_url: '/f', status_code: 301, enabled: false, note: '', version: 1, hits: 0, created_at: '', updated_at: '' },
  ];
  assert.deepEqual(reconcileSelectedRedirectIds(rows, [1, 99, 2]), [1, 2]);
  assert.equal(createManualRedirectDraft().dirty, false);
  assert.equal(editManualRedirectDraft(rows[1]).statusCode, 302);
  assert.equal(csvImportRedirectDraft().modalMode, 'csv_import');

  const updatedIds = [];
  mockUpdate = async (id) => {
    if (id === 2) throw new MockApiClientError(412, 'Stale version');
    updatedIds.push(id);
    return {};
  };
  const outcome = await executeRedirectBulkAction('disable', [1, 2, 3, 77], rows, 'csrf');
  assert.deepEqual(updatedIds, [1]);
  assert.deepEqual(outcome, { succeeded: 1, failed: 1, conflicts: 1, skipped: 2, firstError: 'Stale version' });

  const deletedIds = [];
  mockDelete = async (id) => { deletedIds.push(id); };
  const delOutcome = await executeRedirectBulkAction('delete', [1, 2], rows, 'csrf');
  assert.deepEqual(deletedIds, [1, 2]);
  assert.equal(delOutcome.succeeded, 2);
});

test('filterTimezoneOptions retains current selected timezone across search filters', () => {
  const zones = ['UTC', 'Asia/Ho_Chi_Minh', 'Asia/Tokyo', 'America/New_York'];
  assert.deepEqual(filterTimezoneOptions(zones, '', 'UTC'), zones);
  assert.deepEqual(filterTimezoneOptions(zones, 'tokyo', 'Asia/Ho_Chi_Minh'), ['Asia/Ho_Chi_Minh', 'Asia/Tokyo']);
  assert.deepEqual(filterTimezoneOptions(zones, 'america', 'America/New_York'), ['America/New_York']);
  assert.deepEqual(filterTimezoneOptions(zones, 'tokyo', 'Unknown/Zone'), ['Asia/Tokyo']);
});

test('Cloud Library resolves taxonomy labels and explains core/list or compat blocks', () => {
  const cats = [{ key: 'hero', label: 'Hero Sections' }, { key: 'blank', label: '  ' }];
  assert.equal(resolveCloudTaxonomyLabel('hero', cats, 'Uncategorized'), 'Hero Sections');
  assert.equal(resolveCloudTaxonomyLabel('blank', cats, 'Uncategorized'), 'blank');
  assert.equal(resolveCloudTaxonomyLabel('', cats, 'Uncategorized'), 'Uncategorized');

  assert.equal(cloudPatternDisableReason({ isCompatible: true, hasListBlock: true, mode: 'admin', allowPageSections: true, canSavePattern: true, hasCsrfToken: true, busy: false }), 'Uses core/list, which cannot be saved as a reusable pattern.');
  assert.equal(cloudPatternDisableReason({ isCompatible: true, hasListBlock: true, mode: 'studio', allowPageSections: false, canSavePattern: true, hasCsrfToken: true, busy: false }), 'Contains core/list, which cannot be inserted here.');
  assert.equal(cloudPatternDisableReason({ isCompatible: false, requiresNewerCms: true, hasListBlock: false, mode: 'admin', allowPageSections: true, canSavePattern: true, hasCsrfToken: true, busy: false }), 'Requires a newer version of OpenDash CMS.');
  assert.equal(cloudPatternDisableReason({ isCompatible: true, hasListBlock: true, mode: 'studio', allowPageSections: true, canSavePattern: true, hasCsrfToken: true, busy: false }), '');
});

test('LocaleTabs defaults wrap=true and forwards dirtyByLocale badges', () => {
  const tree = LocaleTabs({
    localeState: {
      hasMultipleLocales: true,
      defaultLocale: { code: 'en', label: 'English', is_default: true, enabled: true },
      allLocales: [
        { code: 'en', label: 'English', is_default: true, enabled: true },
        { code: 'vi', label: 'Tieng Viet', is_default: false, enabled: true },
      ],
    },
    activeLocale: 'en',
    onSelectLocale: () => {},
    dirtyByLocale: { vi: true },
  });
  assert.equal(tree.props.wrap, true);
  assert.equal(tree.props.tabs[0].dirty, false);
  assert.equal(tree.props.tabs[1].dirty, true);
});

test('commerceCountryCodes normalizes country lists and strips draft-only countriesInput', () => {
  assert.deepEqual(parseCountryCodes(' vn , us, VN , '), ['VN', 'US']);
  assert.deepEqual(parseCountryCodes(' ,  , '), ['*']);
  assert.equal(formatCountryCodes([' vn ', '', 'US']), 'VN, US');
  assert.equal(formatCountryCodes([]), '*');

  const drafts = toShippingZoneDrafts([
    {
      id: 'z1',
      name: 'Domestic',
      countries: ['VN', 'SG'],
      position: 0,
      active: true,
      rates: [{ id: 'r1', zone_id: 'z1', label: 'Std', amount_minor: 30000, position: 0 }],
    },
  ]);
  assert.equal(drafts[0].countriesInput, 'VN, SG');
  drafts[0].countriesInput = ' vn, jp, VN ';
  const payload = toShippingZonePayload(drafts);
  assert.deepEqual(payload, [
    { id: 'z1', name: 'Domestic', countries: ['VN', 'JP'], active: true, rates: [{ id: 'r1', label: 'Std', amount_minor: 30000 }] },
  ]);
  assert.equal('countriesInput' in payload[0], false);
  assert.equal('position' in payload[0].rates[0], false);
  assert.equal('zone_id' in payload[0].rates[0], false);
});

test('packSourceLabel maps known package sources and falls back to raw source', () => {
  assert.equal(packSourceLabel('embedded_core'), 'Embedded core');
  assert.equal(packSourceLabel('package_bundled'), 'Bundled with package');
  assert.equal(packSourceLabel('site_override'), 'Custom upload');
  assert.equal(packSourceLabel('dev_overlay'), 'Developer overlay');
  assert.equal(packSourceLabel('custom_source'), 'custom_source');
});

test('CommerceAttributes helpers resolve localized labels and prune blanks', () => {
  assert.equal(resolveAttributeLabel({ en: 'Color', vi: 'Màu sắc', fr: 'Couleur' }, 'fr', 'color'), 'Couleur');
  assert.equal(resolveAttributeLabel({ en: 'Color', vi: 'Màu sắc' }, 'ja', 'color'), 'Color');
  assert.equal(resolveAttributeLabel({ vi: 'Màu sắc' }, 'ja', 'color'), 'Màu sắc');
  assert.equal(resolveAttributeLabel({ de: ' Farbe ' }, 'ja', 'color'), 'Farbe');
  assert.equal(resolveAttributeLabel({ en: '   ' }, 'en', 'color'), 'color');

  assert.deepEqual(pruneEmptyLabels({ ' en ': ' Color ', vi: '  ', ' ': 'x', fr: ' Couleur' }), {
    en: 'Color',
    fr: 'Couleur',
  });
});

test('formatCmsVersionTag formats patch-zero and patch-nonzero semver strings cleanly', () => {
  assert.equal(formatCmsVersionTag('0.4.0'), 'v0.4');
  assert.equal(formatCmsVersionTag('0.4.2'), 'v0.4.2');
  assert.equal(formatCmsVersionTag('v1.2.0'), 'v1.2');
  assert.equal(formatCmsVersionTag(''), null);
  assert.equal(formatCmsVersionTag(null), null);
});

test('parsePageJumpTarget validates numeric page input, clamps bounds, and skips no-ops', () => {
  assert.equal(parsePageJumpTarget('3', 1, 10), 3);
  assert.equal(parsePageJumpTarget(' 25 ', 1, 10), 10);
  assert.equal(parsePageJumpTarget('0', 3, 10), 1);
  assert.equal(parsePageJumpTarget('1', 1, 10), null);
  assert.equal(parsePageJumpTarget('', 1, 10), null);
  assert.equal(parsePageJumpTarget('abc', 1, 10), null);
});
