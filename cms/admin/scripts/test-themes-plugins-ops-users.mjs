import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

const adminSrcDir = fileURLToPath(new URL('../src', import.meta.url));
const mockPages = [
  {
    total: 3,
    items: [
      { id: 3, username: 'charlie', email: 'c@example.com', role: 'editor', totp_enabled: false, version: 1, created_at: '2026-01-03T00:00:00Z' },
      { id: 1, username: 'alice', email: 'a@example.com', role: 'admin', totp_enabled: true, version: 1, created_at: '2026-01-01T00:00:00Z' },
    ],
  },
  {
    total: 3,
    items: [
      { id: 2, username: 'bob', email: 'b@example.com', role: 'editor', totp_enabled: true, version: 1, created_at: '2026-01-02T00:00:00Z' },
    ],
  },
];

let listUsersCalls = [];
globalThis.__OPENDASH_TEST_LIST_USERS__ = async (limit, offset, filters) => {
  listUsersCalls.push({ limit, offset, filters });
  return offset === 0 ? mockPages[0] : mockPages[1];
};

const result = await build({
  stdin: {
    contents: `
      export {
        sameOwnerOptionValues,
        normalizeOwnerValuesForFields,
        buildOwnerOptionsSubmitPayload,
      } from './features/shared/OwnerOptionsForm.tsx';
      export { sampleGroupLabel } from './features/themes/ThemeImportDryRunPreview.tsx';
      export { ThemeRevisionActions } from './features/themes/ThemeRevisionActions.tsx';
      export { PluginCronJobsSection, pluginJobStatusTone } from './features/plugins/PluginCronJobsSection.tsx';
      export { hasPurgeableQuarantine } from './features/operations/ReconcilePanel.tsx';
      export { isBackupPassphraseLengthValid } from './features/operations/BackupsPanel.tsx';
      export { filterAndSortUsers, fetchAllMatchingUsers } from './features/users/userAccountHelpers.ts';
      export { UserRowActionsMenu } from './features/users/UserRowActionsMenu.tsx';
    `,
    resolveDir: adminSrcDir,
    loader: 'tsx',
  },
  bundle: true,
  write: false,
  platform: 'node',
  format: 'cjs',
  external: ['react', 'react/jsx-runtime'],
  plugins: [
    {
      name: 'opendash-unit-mocks',
      setup(pluginBuild) {
        pluginBuild.onResolve({ filter: /i18n\/index\.tsx$/ }, () => ({
          path: 'mock-i18n',
          namespace: 'test-mocks',
        }));
        pluginBuild.onLoad({ filter: /.*/, namespace: 'test-mocks' }, (args) => {
          if (args.path === 'mock-i18n') {
            return {
              contents: `
                export const getUiLocale = () => 'en';
                export const getEffectiveBcp47 = () => 'en-US';
                export const getSiteTimezone = () => 'UTC';
                export const getSiteDateFormat = () => 'yyyy-MM-dd';
                export const getSiteTimeFormat = () => 'HH:mm';
                export const __ = (msgid, params) => {
                  if (!params) return msgid;
                  return Object.entries(params).reduce(
                    (acc, [k, v]) => acc.replaceAll('{{' + k + '}}', String(v)),
                    msgid,
                  );
                };
                export const _x = (msgid, _ctx, params) => __(msgid, params);
                export const _n = (singular, plural, count, params) => __(count === 1 ? singular : plural, params);
                export const _nx = (singular, plural, count, _ctx, params) => _n(singular, plural, count, params);
                export const N__ = (msgid) => msgid;
                export const useI18n = () => ({ __, _x, _n, _nx, locale: 'en' });
              `,
              loader: 'js',
            };
          }
          if (args.path === 'mock-auth') {
            return {
              contents: `
                export async function listUsers(limit, offset, filters) {
                  return globalThis.__OPENDASH_TEST_LIST_USERS__(limit, offset, filters);
                }
                export function isApiError() { return false; }
              `,
              loader: 'js',
            };
          }
          return undefined;
        });
        pluginBuild.onResolve({ filter: /api\/auth\.ts$/ }, () => ({
          path: 'mock-auth',
          namespace: 'test-mocks',
        }));
      },
    },
  ],
});

const moduleObj = { exports: {} };
new Function('require', 'module', 'exports', result.outputFiles[0].text)(
  createRequire(import.meta.url),
  moduleObj,
  moduleObj.exports,
);

const {
  sameOwnerOptionValues,
  normalizeOwnerValuesForFields,
  buildOwnerOptionsSubmitPayload,
  sampleGroupLabel,
  ThemeRevisionActions,
  PluginCronJobsSection,
  pluginJobStatusTone,
  hasPurgeableQuarantine,
  isBackupPassphraseLengthValid,
  filterAndSortUsers,
  fetchAllMatchingUsers,
  UserRowActionsMenu,
} = moduleObj.exports;

const render = (Component, props) => renderToStaticMarkup(React.createElement(Component, props));

test('OwnerOptionsForm dirty tracking and submit payload normalization handle secrets, media, spacing, and subset saves', () => {
  const fields = [
    { key: 'intro', type: 'heading', label: 'Intro' },
    { key: 'hero_title', type: 'text', label: 'Hero title' },
    { key: 'logo', type: 'media', label: 'Logo' },
    { key: 'padding', type: 'spacing', label: 'Padding' },
    { key: 'api_key', type: 'secret', label: 'API key' },
    { key: 'webhook_secret', type: 'secret', label: 'Webhook secret' },
  ];
  const baseline = {
    hero_title: 'Hello',
    logo: null,
    padding: {},
    api_key: { configured: true },
    webhook_secret: { configured: true },
  };
  const normalized = normalizeOwnerValuesForFields(
    { hero_title: 'Hello', logo: '' },
    fields,
    baseline,
  );
  assert.equal(sameOwnerOptionValues(normalized, baseline), true);

  const edited = {
    ...normalized,
    hero_title: 'Updated',
    webhook_secret: { clear: true },
  };
  assert.equal(sameOwnerOptionValues(edited, baseline), false);
  assert.deepEqual(buildOwnerOptionsSubmitPayload(fields, edited), {
    hero_title: 'Updated',
    logo: null,
    padding: {},
    api_key: null,
    webhook_secret: { clear: true },
  });
  assert.deepEqual(
    buildOwnerOptionsSubmitPayload(fields, { ...edited, api_key: 'new-secret' }, new Set(['api_key', 'intro'])),
    { api_key: 'new-secret' },
  );
});

test('sampleGroupLabel translates known import sample groups and preserves custom keys', () => {
  const tx = (s) => `VI:${s}`;
  assert.equal(sampleGroupLabel('pages', tx), 'VI:Pages');
  assert.equal(sampleGroupLabel('menus', tx), 'VI:Menus');
  assert.equal(sampleGroupLabel('media', tx), 'VI:Media');
  assert.equal(sampleGroupLabel('settings', tx), 'VI:Settings');
  assert.equal(sampleGroupLabel('blocks', tx), 'blocks');
});

test('ThemeRevisionActions renders Theme Code button and safe default delete button without folder purge warning on closed state', () => {
  const html = render(ThemeRevisionActions, {
    revision: {
      revision_id: 'rev-1',
      theme_id: 'starter-child',
      name: 'Starter Child',
      version: '1.0.0',
      source_kind: 'folder',
    },
    isActive: false,
    isDevTheme: false,
    selectionVersion: 2,
    csrfToken: 'csrf',
    busy: false,
    onDeleted() {},
    onError() {},
  });
  assert.match(html, /data-testid="edit-theme-code-starter-child"/);
  assert.match(html, /Theme Code/);
  assert.doesNotMatch(html, /permanently removes the theme folder/);
  assert.doesNotMatch(html, /type="checkbox"[^>]*checked/);
});

test('pluginJobStatusTone and read-only PluginCronJobsSection omit mutation buttons', () => {
  assert.equal(pluginJobStatusTone('succeeded'), 'success');
  assert.equal(pluginJobStatusTone('failed'), 'danger');
  assert.equal(pluginJobStatusTone('running'), 'warning');
  assert.equal(pluginJobStatusTone('queued'), 'neutral');

  const html = render(PluginCronJobsSection, {
    pluginId: 'demo-plugin',
    hasCronPermission: true,
    reloadTick: 0,
  });
  assert.match(html, /Scheduled cron &amp; background jobs/);
  assert.match(html, /Read-only view/);
  assert.doesNotMatch(html, /Run now|Retry|Edit schedule/i);
});

test('ReconcilePanel purge eligibility and BackupsPanel passphrase boundaries', () => {
  assert.equal(hasPurgeableQuarantine(null), false);
  assert.equal(
    hasPurgeableQuarantine({
      purgeable_quarantine_dirs: 0,
      purgeable_secret_blobs: 0,
    }),
    false,
  );
  assert.equal(
    hasPurgeableQuarantine({
      purgeable_quarantine_dirs: 1,
      purgeable_secret_blobs: 0,
    }),
    true,
  );
  assert.equal(
    hasPurgeableQuarantine({
      purgeable_quarantine_dirs: 0,
      purgeable_secret_blobs: 2,
    }),
    true,
  );

  assert.equal(isBackupPassphraseLengthValid('a'.repeat(15)), false);
  assert.equal(isBackupPassphraseLengthValid('a'.repeat(16)), true);
  assert.equal(isBackupPassphraseLengthValid('a'.repeat(128)), true);
  assert.equal(isBackupPassphraseLengthValid('a'.repeat(129)), false);
});

test('userAccountHelpers filters by 2FA, sorts consistently, and pages fetchAllMatchingUsers', async () => {
  listUsersCalls = [];
  const all = await fetchAllMatchingUsers({ q: 'a', role: 'editor' });
  assert.deepEqual(
    all.map((u) => u.username),
    ['charlie', 'alice', 'bob'],
  );
  assert.deepEqual(listUsersCalls.map((c) => c.offset), [0, 2]);
  assert.deepEqual(listUsersCalls[0].filters, { q: 'a', role: 'editor' });

  assert.deepEqual(
    filterAndSortUsers(all, { twoFaFilter: 'enabled', sortBy: 'username_asc' }).map((u) => u.username),
    ['alice', 'bob'],
  );
  assert.deepEqual(
    filterAndSortUsers(all, { twoFaFilter: 'disabled', sortBy: 'id_asc' }).map((u) => u.username),
    ['charlie'],
  );
  assert.deepEqual(
    filterAndSortUsers(all, { twoFaFilter: '', sortBy: 'created_desc' }).map((u) => u.id),
    [3, 2, 1],
  );
  assert.deepEqual(
    filterAndSortUsers(all, { twoFaFilter: '', sortBy: 'created_asc' }).map((u) => u.id),
    [1, 2, 3],
  );
});

test('UserRowActionsMenu renders accessible overflow trigger for a row', () => {
  const html = render(UserRowActionsMenu, {
    person: { id: 7, username: 'ops_editor', email: 'e@example.com', role: 'editor', totp_enabled: true, version: 1, created_at: '' },
    isCurrentUser: false,
    disabled: false,
    canMutate: true,
    onChangePassword() {},
    onSessions() {},
    onReset2fa() {},
    onDelete() {},
  });
  assert.match(html, /data-testid="user-actions-menu-7"/);
  assert.match(html, /More actions for ops_editor/);
  assert.match(html, /aria-haspopup="menu"/);
});
