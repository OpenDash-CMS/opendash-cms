/** Node-only unit regressions for P1-B Activity watermark, Quick Draft, OAuth scopes, MediaPicker, and Contact helpers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const reactStubPlugin = {
  name: 'react-stub',
  setup(pluginBuild) {
    pluginBuild.onResolve({ filter: /^react(\/jsx-runtime)?$/ }, args => ({ path: args.path, namespace: 'react-stub' }));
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

const bundleTs = async (rel) => {
  const { outputFiles: [out] } = await build({
    entryPoints: [fileURLToPath(new URL(rel, import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022', plugins: [reactStubPlugin],
  });
  return import(`data:text/javascript;base64,${Buffer.from(out.text).toString('base64')}`);
};

const [bell, quickDraft, oauth, mediaPicker, contactDetails, fieldHelpers] = await Promise.all([
  bundleTs('../src/shell/ActivityBellButton.tsx'),
  bundleTs('../src/features/dashboard/DashboardQuickDraftCard.tsx'),
  bundleTs('../src/features/users/OAuthAuthorizePage.tsx'),
  bundleTs('../src/features/media/MediaPicker.tsx'),
  bundleTs('../src/features/contact/ContactMessageDetails.tsx'),
  bundleTs('../src/features/field-groups/fieldBuilderHelpers.ts'),
]);

test('ActivityBellButton watermark migrates legacy integers, marks single items, and prunes to 50', () => {
  assert.deepEqual(bell.parseActivityWatermark(null), { lastSeenId: 0, readIds: [] });
  assert.deepEqual(bell.parseActivityWatermark('42'), { lastSeenId: 42, readIds: [] });
  assert.deepEqual(bell.parseActivityWatermark('bad-json'), { lastSeenId: 0, readIds: [] });

  let state = bell.parseActivityWatermark(JSON.stringify({ lastSeenId: 10, readIds: [5, 10, 12, 12] }));
  assert.deepEqual(state, { lastSeenId: 10, readIds: [12] });
  assert.equal(bell.isWatermarkItemUnread(12, state), false);
  assert.equal(bell.isWatermarkItemUnread(13, state), true);

  state = bell.markWatermarkItemRead(state, 13);
  assert.equal(bell.isWatermarkItemUnread(13, state), false);
  assert.equal(bell.isWatermarkItemUnread(14, state), true);

  for (let i = 20; i < 85; i += 1) state = bell.markWatermarkItemRead(state, i);
  assert.equal(state.readIds.length, 50);

  state = bell.markWatermarkAllRead(state, 99);
  assert.deepEqual(state, { lastSeenId: 99, readIds: [] });
});

test('DashboardQuickDraftCard filters draft_publish CPTs and safely escapes notes HTML', () => {
  const cpts = [
    { descriptor: { key: 'post', label: 'Posts', settings: { publication: 'draft_publish' } } },
    { descriptor: { key: 'product', label: 'Products', settings: { publication: 'immediate' } } },
    { descriptor: { key: 'case_study', label: 'Case Studies', settings: { publication: 'draft_publish', menu_name: 'Case Study' } } },
    { descriptor: { key: 'pattern', label: 'Patterns', settings: { publication: 'draft_publish' } } },
  ];
  const picked = quickDraft.pickQuickDraftTypes(cpts, s => s);
  assert.deepEqual(picked.map(x => x.key), ['post', 'page', 'case_study']);
  assert.equal(picked[2].label, 'Case Study');

  assert.equal(quickDraft.plainTextToHtmlParagraphs('   '), '');
  assert.equal(
    quickDraft.plainTextToHtmlParagraphs('Hello <script> & "world"\nLine 2\n\nPara 2'),
    '<p>Hello &lt;script&gt; &amp; &quot;world&quot;<br />Line 2</p><p>Para 2</p>',
  );
});

test('OAuthAuthorizePage maps all 11 supported scopes + admin and handles custom scopes', () => {
  const expectedScopes = [
    'site:read', 'content:read', 'content:write', 'content:publish',
    'builder:write', 'design:write', 'media:write', 'schema:write',
    'theme_code:write', 'plugin_code:write', 'mcp:access', 'admin',
  ];
  for (const scope of expectedScopes) {
    assert.ok(scope in oauth.OAUTH_SCOPE_DESCRIPTIONS, scope);
    const desc = oauth.describeOAuthScope(scope, s => s);
    assert.ok(desc.title && desc.description);
  }
  assert.equal(oauth.describeOAuthScope('unknown:scope', s => s).title, 'unknown:scope');
});

test('MediaPicker upload notice never flashes success on 0 uploaded files', () => {
  assert.equal(mediaPicker.formatMediaPickerUploadNotice(0, (s) => s), '');
  assert.equal(mediaPicker.formatMediaPickerUploadNotice(1, (s) => s), 'Uploaded {{count}} media file.');
  assert.equal(mediaPicker.formatMediaPickerUploadNotice(3, (_s, p) => p), 'Uploaded {{count}} media files.');
});

test('Contact helpers localize booleans, map sheet sync tones, and prevent field key collisions', () => {
  assert.equal(contactDetails.formatContactFieldValue(true, s => s), 'Yes');
  assert.equal(contactDetails.formatContactFieldValue(false, s => s), 'No');
  assert.equal(contactDetails.formatContactFieldValue('Alice', s => s), 'Alice');
  assert.equal(contactDetails.sheetSyncBadgeTone('sent'), 'success');
  assert.equal(contactDetails.sheetSyncBadgeTone('sending'), 'warning');
  assert.equal(contactDetails.sheetSyncBadgeTone('failed'), 'danger');
  assert.equal(contactDetails.sheetSyncBadgeTone('disabled'), 'neutral');

  assert.equal(fieldHelpers.uniqueFieldKey('field', [{ key: 'field' }, { key: 'field_2' }]), 'field_3');
});
