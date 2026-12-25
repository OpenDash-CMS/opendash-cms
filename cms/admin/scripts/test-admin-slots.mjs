/** Node-only unit regressions for Wave 1 Admin & Login declarative UI slot helpers and Style A components. */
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
        export function createElement(type, props, ...children) {
          return { type, props: { ...(props || {}), children } };
        }
        export function useCallback(fn) { return fn; }
        export function useContext(ctx) { return ctx?._defaultValue; }
        export function useEffect() {}
        export function useId() { return 'stub-id'; }
        export function useMemo(fn) { return fn(); }
        export function useRef(v) { return { current: v }; }
        export function useState(v) { return [typeof v === 'function' ? v() : v, noop]; }
        export function jsx(type, props) { return { type, props: props || {} }; }
        export function jsxs(type, props) { return { type, props: props || {} }; }
        export default { createContext, forwardRef, createElement, useCallback, useContext, useEffect, useId, useMemo, useRef, useState, Fragment };
      `,
      loader: 'js',
    }));
    pluginBuild.onResolve({ filter: /\/i18n\/index\.tsx$/ }, () => ({
      path: 'i18n-stub',
      namespace: 'i18n-stub',
    }));
    pluginBuild.onLoad({ filter: /.*/, namespace: 'i18n-stub' }, () => ({
      contents: `
        function interpolate(msg, params) {
          if (!params) return msg;
          return msg.replace(/\\{\\{(\\w+)\\}\\}/g, (_, k) => String(params[k] ?? ''));
        }
        export const __ = interpolate;
        export const _x = (msg, _ctx, params) => interpolate(msg, params);
        export const _n = (s, p, c, params) => interpolate(c === 1 ? s : p, params);
        export const _nx = (s, p, c, _ctx, params) => interpolate(c === 1 ? s : p, params);
        export function useI18n() {
          return {
            uiLocale: 'en',
            bootstrap: { effective_locale: 'en', effective_bcp47: 'en-US', effective_direction: 'ltr' },
            __, _x, _n, _nx,
          };
        }
      `,
      loader: 'js',
    }));
  },
};

function expandTree(node) {
  if (node == null || typeof node === 'boolean') return null;
  if (typeof node === 'string' || typeof node === 'number') return node;
  if (Array.isArray(node)) return node.map(expandTree);
  if (typeof node === 'object') {
    if (typeof node.type === 'function') {
      return expandTree(node.type(node.props || {}));
    }
    const nextProps = { ...(node.props || {}) };
    if ('children' in nextProps) {
      nextProps.children = expandTree(nextProps.children);
    }
    return { ...node, props: nextProps };
  }
  return node;
}

function findNodes(root, predicate, out = []) {
  if (!root || typeof root !== 'object') return out;
  if (Array.isArray(root)) {
    for (const child of root) findNodes(child, predicate, out);
    return out;
  }
  if (predicate(root)) out.push(root);
  if (root.props && 'children' in root.props) {
    findNodes(root.props.children, predicate, out);
  }
  return out;
}

function collectText(node) {
  if (node == null || typeof node === 'boolean') return '';
  if (typeof node === 'string' || typeof node === 'number') return String(node);
  if (Array.isArray(node)) return node.map(collectText).join('');
  if (typeof node === 'object' && node.props && 'children' in node.props) {
    return collectText(node.props.children);
  }
  return '';
}

const [
  { outputFiles: [authApiOut] },
  { outputFiles: [contentApiOut] },
  { outputFiles: [loginSlotsOut] },
  { outputFiles: [shellSlotsOut] },
  { outputFiles: [rowActionsOut] },
] = await Promise.all([
  build({
    entryPoints: [fileURLToPath(new URL('../src/api/auth.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/api/content.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/features/extensions/LoginExtensionSlots.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/features/extensions/AdminShellSlots.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/features/content/EntryRowActionsCell.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
]);

const authApi = await import(`data:text/javascript;base64,${Buffer.from(authApiOut.text).toString('base64')}`);
const contentApi = await import(`data:text/javascript;base64,${Buffer.from(contentApiOut.text).toString('base64')}`);
const { LoginExtensionSlots } = await import(
  `data:text/javascript;base64,${Buffer.from(loginSlotsOut.text).toString('base64')}`
);
const {
  CANONICAL_ADMIN_SLOT_VIEWS,
  buildNoticeDismissKey,
  AdminShellBadgeSlots,
  AdminNoticeSlots,
} = await import(`data:text/javascript;base64,${Buffer.from(shellSlotsOut.text).toString('base64')}`);
const { EntryRowActionsCell, executeEntryRowAction } = await import(
  `data:text/javascript;base64,${Buffer.from(rowActionsOut.text).toString('base64')}`
);

test('getAuthLoginSlots, getAdminUiSlots, and getAdminRowActions issue expected requests and cap 100 IDs', async () => {
  const calls = [];
  const origFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), init });
    return new Response(JSON.stringify({ items: [], notices: [], shell_slots: [], items_by_entry_id: {} }), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    });
  };
  try {
    await authApi.getAuthLoginSlots('forgot_password');
    assert.equal(calls[0].url, '/api/auth/login-slots?mode=forgot_password');

    await authApi.getAdminUiSlots('cpt', 'landing page');
    assert.equal(calls[1].url, '/api/admin/ui-slots?view=cpt&type_key=landing+page');

    const manyIds = Array.from({ length: 120 }, (_, i) => i + 1);
    await contentApi.getAdminRowActions('product', manyIds, 'vi');
    const url = new URL(calls[2].url, 'http://localhost');
    assert.equal(url.pathname, '/api/admin/content-types/product/row-actions');
    assert.equal(url.searchParams.get('ids').split(',').length, 100);
    assert.equal(url.searchParams.get('locale'), 'vi');
  } finally {
    globalThis.fetch = origFetch;
  }
});

test('LoginExtensionSlots gates Quick-Fill strictly to mode=login and displays external host badge', async () => {
  const quickFilled = [];
  const items = [
    {
      kind: 'callout',
      owner_kind: 'plugin',
      owner_id: 'pg-login',
      external_host: 'idp.example.com',
      position: 'before_form',
      tone: 'info',
      title: 'Playground Demo',
      message: 'Use demo credentials',
      credentials: [
        {
          label: 'Admin',
          username: 'demo_user',
          password: 'demo_password',
          role_badge: 'admin',
          allow_copy: true,
          allow_quick_fill: true,
        },
      ],
      facts: [{ label: 'Reset', value: 'Every 60m', copyable: false }],
      link: { label: 'Login SSO', href: 'https://idp.example.com/sso' },
    },
    {
      kind: 'link_button',
      owner_kind: 'plugin',
      owner_id: 'pg-login',
      external_host: null,
      position: 'after_form',
      label: 'Help',
      href: '/help',
      variant: 'secondary',
    },
  ];

  const loginTree = expandTree(
    LoginExtensionSlots({
      items,
      position: 'before_form',
      mode: 'login',
      onQuickFill: (u, p) => quickFilled.push({ u, p }),
    }),
  );
  const text = collectText(loginTree);
  assert.match(text, /Playground Demo/);
  assert.match(text, /idp\.example\.com/);

  const quickFillBtns = findNodes(
    loginTree,
    (n) =>
      typeof n.props?.onClick === 'function' &&
      (n.props?.['data-testid'] === 'login-slot-quickfill-0' || collectText(n).includes('Fill credentials')),
  );
  assert.equal(quickFillBtns.length, 1);
  quickFillBtns[0].props.onClick();
  assert.deepEqual(quickFilled, [{ u: 'demo_user', p: 'demo_password' }]);

  const setupTree = expandTree(
    LoginExtensionSlots({
      items,
      position: 'before_form',
      mode: 'setup',
      onQuickFill: (u, p) => quickFilled.push({ u, p }),
    }),
  );
  const setupQuickFillBtns = findNodes(
    setupTree,
    (n) =>
      typeof n.props?.onClick === 'function' &&
      (n.props?.['data-testid'] === 'login-slot-quickfill-0' || collectText(n).includes('Fill credentials')),
  );
  assert.equal(setupQuickFillBtns.length, 0, 'Quick-Fill must be suppressed outside mode=login');
});

test('AdminShellSlots canonical views, notice dismiss keys, and navigation helpers', () => {
  assert.equal(CANONICAL_ADMIN_SLOT_VIEWS.has('dashboard'), true);
  assert.equal(CANONICAL_ADMIN_SLOT_VIEWS.has('posts'), true);
  assert.equal(CANONICAL_ADMIN_SLOT_VIEWS.has('not_a_view'), false);

  assert.equal(
    buildNoticeDismissKey('site-abc', 42, { owner_kind: 'plugin', owner_id: 'seo', id: 'tip_1' }),
    'od:notice-dismissed:site-abc:42:plugin:seo:tip_1',
  );

  const navigated = [];
  const badgeTree = expandTree(
    AdminShellBadgeSlots({
      position: 'topbar_start',
      onNavigateHash: (h) => navigated.push(h),
      slots: [
        {
          owner_kind: 'plugin',
          owner_id: 'pg',
          id: 'env',
          position: 'topbar_start',
          tone: 'warning',
          label: 'Sandbox',
          tooltip: 'Demo mode',
          href: '#/plugins',
        },
        {
          owner_kind: 'plugin',
          owner_id: 'pg',
          id: 'other',
          position: 'sidebar_footer',
          tone: 'neutral',
          label: 'Footer',
          tooltip: null,
          href: null,
        },
      ],
    }),
  );
  const badgeButtons = findNodes(
    badgeTree,
    (n) => n.type === 'button' && typeof n.props?.onClick === 'function' && collectText(n).includes('Sandbox'),
  );
  assert.equal(badgeButtons.length, 1);
  badgeButtons[0].props.onClick();
  assert.deepEqual(navigated, ['#/plugins']);

  const noticesTree = expandTree(
    AdminNoticeSlots({
      siteInstanceId: 'site-abc',
      userId: 42,
      view: 'posts',
      csrfToken: 'csrf-tok',
      onNavigateHash: (h) => navigated.push(h),
      notices: [
        {
          owner_kind: 'plugin',
          owner_id: 'pg',
          id: 'banner_1',
          tone: 'info',
          title: 'Notice Title',
          message: 'Hello Admin',
          dismissible: true,
          link: { label: 'View Logs', href: '#/operations' },
          action_id: 'clear_cache',
          action_label: 'Clear Cache',
        },
      ],
    }),
  );
  assert.match(collectText(noticesTree), /Notice Title/);
});

test('EntryRowActionsCell renders link/action items and executeEntryRowAction runs admin-actions POST', async () => {
  const navigated = [];
  const triggered = [];
  const tree = expandTree(
    EntryRowActionsCell({
      busy: false,
      compact: false,
      onNavigateHash: (h) => navigated.push(h),
      onRunAction: (a) => triggered.push(a.id),
      items: [
        {
          owner_kind: 'plugin',
          owner_id: 'p1',
          id: 'open_hash',
          label: 'Edit SEO',
          kind: 'link',
          tone: 'muted',
          action_id: null,
          href: '#/plugins/p1',
          confirm_message: null,
          entry_version: 3,
        },
        {
          owner_kind: 'plugin',
          owner_id: 'p1',
          id: 'open_public',
          label: 'Public View',
          kind: 'link',
          tone: 'muted',
          action_id: null,
          href: '/p/hello',
          confirm_message: null,
          entry_version: 3,
        },
        {
          owner_kind: 'plugin',
          owner_id: 'p1',
          id: 'sync_now',
          label: 'Sync',
          kind: 'action',
          tone: 'accent',
          action_id: 'sync_entry',
          href: null,
          confirm_message: 'Sync now?',
          entry_version: 3,
        },
      ],
    }),
  );
  const hashBtns = findNodes(
    tree,
    (n) => n.type === 'button' && typeof n.props?.onClick === 'function' && collectText(n).includes('Edit SEO'),
  );
  assert.equal(hashBtns.length, 1);
  hashBtns[0].props.onClick();
  assert.deepEqual(navigated, ['#/plugins/p1']);

  const anchors = findNodes(tree, (n) => n.type === 'a' && n.props?.href === '/p/hello');
  assert.equal(anchors.length, 1);

  const buttons = findNodes(tree, (n) => typeof n.props?.onClick === 'function' && collectText(n).includes('Sync'));
  assert.equal(buttons.length, 1);
  buttons[0].props.onClick();
  assert.deepEqual(triggered, ['sync_now']);

  const origFetch = globalThis.fetch;
  const fetchCalls = [];
  globalThis.fetch = async (url, init) => {
    fetchCalls.push({ url: String(url), init });
    return new Response(JSON.stringify({ success: true, result: { ok: true } }), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    });
  };
  let refreshed = 0;
  const notices = [];
  try {
    await executeEntryRowAction({
      typeKey: 'post',
      row: { id: 9, title: 'Hello', slug: 'hello', status: 'published', version: 1, updated_at: '' },
      action: {
        owner_kind: 'plugin',
        owner_id: 'p1',
        id: 'sync_now',
        label: 'Sync',
        kind: 'action',
        tone: 'accent',
        action_id: 'sync_entry',
        href: null,
        confirm_message: 'Confirm sync?',
        entry_version: 3,
      },
      csrfToken: 'csrf-123',
      scope: 'post',
      scopeRef: { current: 'post' },
      aliveRef: { current: true },
      providerBusyRef: { current: false },
      setProviderBusy: () => {},
      setProviderNotice: (msg) => notices.push(msg),
      setPendingProviderConfirmation: () => {},
      confirmActionMessage: async () => true,
      onSuccessRefresh: () => {
        refreshed += 1;
      },
      onApiError: (err) => {
        throw err;
      },
    });
  } finally {
    globalThis.fetch = origFetch;
  }
  assert.equal(fetchCalls.length, 1);
  assert.equal(fetchCalls[0].url, '/api/admin/content-types/post/entries/9/admin-actions/p1/sync_entry');
  assert.equal(fetchCalls[0].init.method, 'POST');
  assert.equal(fetchCalls[0].init.headers['X-CSRF-Token'], 'csrf-123');
  assert.equal(fetchCalls[0].init.headers['If-Match'], '"v3"');
  assert.equal(refreshed, 1);
  assert.equal(notices.length, 2);
});
