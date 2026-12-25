/** Node-only unit regressions for Admin shell routing, RBAC guards, and sidebar IA. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const reactStubPlugin = {
  name: 'react-stub',
  setup(pluginBuild) {
    pluginBuild.onResolve({ filter: /^react(\/jsx-runtime)?$/ }, args => ({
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

const [{ outputFiles: [routerOut] }, { outputFiles: [menuOut] }, { outputFiles: [helpersOut] }, { outputFiles: [breadcrumbsOut] }, { outputFiles: [paletteOut] }] = await Promise.all([
  build({
    entryPoints: [fileURLToPath(new URL('../src/shell/router.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/shell/AdminShellMenu.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/auth/authSessionHelpers.ts', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/shell/AdminBreadcrumbs.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
  build({
    entryPoints: [fileURLToPath(new URL('../src/shell/AdminCommandPalette.tsx', import.meta.url))],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    target: 'es2022',
    plugins: [reactStubPlugin],
  }),
]);

const {
  parseAdminRoute,
  parseAdminView,
  isRouteAllowed,
  isViewAllowed,
  isStudioReturnOriginRoute,
  recordStudioOriginRoute,
  getStudioMode1ReturnHash,
  resetStudioMode1ReturnHashForTests,
} = await import(`data:text/javascript;base64,${Buffer.from(routerOut.text).toString('base64')}`);

const { buildMenuTree, getAdminSubLabel, getSiteToolMenuId, resolveActiveParentId, resolveSelectedNavHash } = await import(
  `data:text/javascript;base64,${Buffer.from(menuOut.text).toString('base64')}`
);

const {
  mandatoryTwoFactorTargetHash,
  isGuestAllowedHash,
} = await import(`data:text/javascript;base64,${Buffer.from(helpersOut.text).toString('base64')}`);

const { resolveShellHeaderMeta, buildBreadcrumbSegments } = await import(
  `data:text/javascript;base64,${Buffer.from(breadcrumbsOut.text).toString('base64')}`
);

const { buildCommandPaletteItems } = await import(
  `data:text/javascript;base64,${Buffer.from(paletteOut.text).toString('base64')}`
);

test('contact routes normalize canonical #/contact and keep legacy aliases', () => {
  assert.deepEqual(parseAdminRoute('#/contact'), {
    view: 'contact',
    sub: 'forms',
    rawHash: '#/contact',
  });
  assert.deepEqual(parseAdminRoute('#/contact/inbox'), {
    view: 'contact',
    sub: 'inbox',
    rawHash: '#/contact/inbox',
  });
  assert.deepEqual(parseAdminRoute('#/contact/submissions'), {
    view: 'contact',
    sub: 'inbox',
    rawHash: '#/contact/submissions',
  });
  assert.deepEqual(parseAdminRoute('#/contact/unknown'), {
    view: 'contact',
    sub: 'forms',
    rawHash: '#/contact',
  });
  assert.deepEqual(parseAdminRoute('#/settings/contact'), {
    view: 'contact',
    sub: 'forms',
    rawHash: '#/settings/contact',
    redirectHash: '#/contact',
  });
  assert.deepEqual(parseAdminRoute('#/settings/contact/submissions'), {
    view: 'contact',
    sub: 'inbox',
    rawHash: '#/settings/contact/submissions',
    redirectHash: '#/contact/inbox',
  });
});

test('themes install route and legacy Template Library redirect (#/appearance/library -> #/appearance/themes?tab=overrides)', () => {
  assert.deepEqual(parseAdminRoute('#/appearance/themes'), {
    view: 'themes',
    sub: 'themes',
    rawHash: '#/appearance/themes',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/themes/install'), {
    view: 'themes',
    sub: 'install',
    rawHash: '#/appearance/themes/install',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/themes/editor'), {
    view: 'themes',
    sub: 'editor',
    themeId: undefined,
    rawHash: '#/appearance/themes/editor',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/themes/editor/hmrc-vintage'), {
    view: 'themes',
    sub: 'editor',
    themeId: 'hmrc-vintage',
    rawHash: '#/appearance/themes/editor/hmrc-vintage',
  });
  assert.deepEqual(parseAdminRoute('#/themes/install'), {
    view: 'themes',
    sub: 'install',
    rawHash: '#/themes/install',
    redirectHash: '#/appearance/themes/install',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/library'), {
    view: 'themes',
    sub: 'themes',
    tab: 'overrides',
    rawHash: '#/appearance/library',
    redirectHash: '#/appearance/themes?tab=overrides',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/library?tab=patterns'), {
    view: 'themes',
    sub: 'library',
    rawHash: '#/appearance/library?tab=patterns',
    redirectHash: '#/patterns',
  });
  assert.deepEqual(parseAdminRoute('#/patterns/theme'), {
    view: 'patterns',
    sub: 'theme',
    rawHash: '#/patterns/theme',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/patterns/theme'), {
    view: 'patterns',
    sub: 'theme',
    rawHash: '#/patterns/theme',
  });
  assert.equal(getAdminSubLabel('theme', s => s, s => s), 'Theme patterns');
  assert.deepEqual(parseAdminRoute('#/appearance/menus'), {
    view: 'studio',
    sub: 'menus',
    studioPanel: 'menus',
    rawHash: '#/appearance/menus',
    redirectHash: '#/studio/menus',
  });
  assert.deepEqual(parseAdminRoute('#/appearance/options'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'index' },
    rawHash: '#/appearance/options',
    redirectHash: '#/studio/options',
  });
});

test('Studio path sub-routes and legacy single-pass redirects parse cleanly', () => {
  assert.deepEqual(parseAdminRoute('#/studio/identity'), {
    view: 'studio',
    sub: 'identity',
    studioPanel: 'identity',
    rawHash: '#/studio/identity',
  });
  assert.deepEqual(parseAdminRoute('#/studio/options'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'index' },
    rawHash: '#/studio/options',
  });
  assert.deepEqual(parseAdminRoute('#/studio/options/global/acc_social_links'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'global', section: 'acc_social_links' },
    rawHash: '#/studio/options/global/acc_social_links',
  });
  assert.deepEqual(parseAdminRoute('#/studio/options/theme'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'theme' },
    rawHash: '#/studio/options/theme',
  });
  assert.deepEqual(parseAdminRoute('#/studio/options/custom/optheme_options'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'custom', pageKey: 'optheme_options' },
    rawHash: '#/studio/options/custom/optheme_options',
  });
  assert.deepEqual(parseAdminRoute('#/studio/options/custom/optheme_options/site%3Abrand_grp'), {
    view: 'studio',
    sub: 'options',
    studioPanel: 'options',
    studioOptionsRoute: { kind: 'custom', pageKey: 'optheme_options', groupId: 'site:brand_grp' },
    rawHash: '#/studio/options/custom/optheme_options/site%3Abrand_grp',
  });
  assert.deepEqual(parseAdminRoute('#/studio/templates/part%3Aheader'), {
    view: 'studio',
    sub: 'templates',
    studioPanel: 'templates',
    studioTemplateKey: 'part:header',
    rawHash: '#/studio/templates/part%3Aheader',
  });
  assert.deepEqual(parseAdminRoute('#/studio/styles'), {
    view: 'studio',
    sub: 'styles',
    studioPanel: 'styles',
    rawHash: '#/studio/styles',
  });
  assert.deepEqual(parseAdminRoute('#/studio/styles/colors'), {
    view: 'studio',
    sub: 'styles',
    studioPanel: 'styles',
    studioSub: { stylesSection: 'colors' },
    rawHash: '#/studio/styles/colors',
  });
  assert.deepEqual(parseAdminRoute('#/studio/contact-social/acc_social_links'), {
    view: 'studio',
    sub: 'contact-social',
    studioPanel: 'contact-social',
    studioSub: { contactSection: 'acc_social_links' },
    rawHash: '#/studio/contact-social/acc_social_links',
  });
  assert.deepEqual(parseAdminRoute('#/studio/templates-group/blog'), {
    view: 'studio',
    sub: 'templates-group',
    studioPanel: 'templates-group',
    studioSub: { templateGroupKey: 'blog' },
    rawHash: '#/studio/templates-group/blog',
  });
  assert.deepEqual(parseAdminRoute('#/studio/commerce/templates'), {
    view: 'studio',
    sub: 'commerce',
    studioPanel: 'commerce',
    studioSub: { commerceSection: 'templates' },
    rawHash: '#/studio/commerce/templates',
  });
  assert.equal(parseAdminRoute('#/studio/commerce/styles').sub, 'invalid');
  assert.equal(parseAdminRoute('#/studio/commerce/transactions').sub, 'invalid');
  // Legacy query & builder single-pass redirects
  assert.equal(parseAdminRoute('#/studio?panel=theme-options').redirectHash, '#/studio/options');
  assert.equal(parseAdminRoute('#/studio?panel=menus').redirectHash, '#/studio/menus');
  assert.equal(parseAdminRoute('#/studio?panel=templates&template=part:header').redirectHash, '#/studio/templates/part%3Aheader');
  assert.equal(parseAdminRoute('#/builder?template=header').redirectHash, '#/studio/templates/part%3Aheader');
  // Malformed URI encoding never throws and marks sub as invalid
  assert.equal(parseAdminRoute('#/studio/options/custom/%E0%A4%A').sub, 'invalid');
});

test('content-structure canonical routes and legacy aliases parse cleanly', () => {
  assert.deepEqual(parseAdminRoute('#/content-structure/content-types'), {
    view: 'content-structure',
    sub: 'content-types',
    typeKey: undefined,
    rawHash: '#/content-structure/content-types',
  });
  assert.deepEqual(parseAdminRoute('#/content-structure/content-types/project'), {
    view: 'content-structure',
    sub: 'content-types',
    typeKey: 'project',
    rawHash: '#/content-structure/content-types/project',
  });
  assert.deepEqual(parseAdminRoute('#/content-structure/taxonomies'), {
    view: 'content-structure',
    sub: 'taxonomies',
    rawHash: '#/content-structure/taxonomies',
  });
  assert.deepEqual(parseAdminRoute('#/content-structure/field-groups'), {
    view: 'content-structure',
    sub: 'field-groups',
    typeKey: undefined,
    rawHash: '#/content-structure/field-groups',
  });
  assert.deepEqual(parseAdminRoute('#/content-structure/options-pages'), {
    view: 'content-structure',
    sub: 'options-pages',
    typeKey: undefined,
    rawHash: '#/content-structure/options-pages',
  });
  assert.deepEqual(parseAdminRoute('#/options/brand_config'), {
    view: 'options-page',
    sub: 'view',
    typeKey: 'brand_config',
    rawHash: '#/options/brand_config',
  });
  assert.deepEqual(parseAdminRoute('#/content-structure'), {
    view: 'content-structure',
    sub: 'content-types',
    typeKey: undefined,
    rawHash: '#/content-structure/content-types',
  });
  // Legacy deep links continue parsing without forced URL rewriting.
  assert.equal(parseAdminRoute('#/appearance/content-types/page').rawHash, '#/appearance/content-types/page');
  assert.equal(parseAdminRoute('#/settings/content-types/legacy_cpt').rawHash, '#/settings/content-types/legacy_cpt');
  assert.equal(parseAdminRoute('#/taxonomy/definitions').rawHash, '#/taxonomy/definitions');
  assert.equal(parseAdminRoute('#/content').isLegacyContentRedirect, true);
});

test('RBAC blocks editor from contact, themes install, library, content-structure, users, tools, settings, and studio', () => {
  const adminRoutes = [
    '#/contact',
    '#/contact/inbox',
    '#/settings/contact',
    '#/appearance/themes',
    '#/appearance/themes/install',
    '#/appearance/themes/editor',
    '#/appearance/themes/editor/hmrc-vintage',
    '#/appearance/library',
    '#/studio',
    '#/studio/options',
    '#/studio/options/custom/optheme_options',
    '#/studio/menus',
    '#/studio?panel=menus',
    '#/patterns',
    '#/content-structure/content-types',
    '#/content-structure/taxonomies',
    '#/content-structure/field-groups',
    '#/content-structure/options-pages',
    '#/users',
    '#/seo',
    '#/redirects',
    '#/redirects/404-log',
    '#/tools/redirects',
    '#/tools/404-log',
    '#/tools/activity',
    '#/tools/updates', '#/system', '#/system/updates', '#/system/overview', '#/settings/performance',
    '#/settings/seo',
    '#/plugins',
    '#/settings/general',
    '#/settings/api',
    '#/settings/mcp',
    '#/settings/api-mcp',
  ];
  for (const hash of adminRoutes) {
    const parsed = parseAdminRoute(hash);
    assert.equal(isRouteAllowed(parsed, 'admin'), true, `admin must access ${hash}`);
    assert.equal(isRouteAllowed(parsed, 'editor'), false, `editor must be blocked from ${hash}`);
  }

  const editorAllowed = ['#/dashboard', '#/posts', '#/posts/new', '#/pages', '#/media', '#/users/profile'];
  for (const hash of editorAllowed) {
    const parsed = parseAdminRoute(hash);
    assert.equal(isRouteAllowed(parsed, 'editor'), true, `editor must access ${hash}`);
  }
  assert.equal(isViewAllowed('contact', 'editor'), false);
  assert.equal(isViewAllowed('contact', 'admin'), true);
  assert.equal(parseAdminView('#/contact'), 'contact');
});

test('buildMenuTree matches reorganized IA order, icons, groups, and clean Editor visibility', () => {
  const sampleCpts = [
    { descriptor: { key: 'post', label: 'Posts' } },
    { descriptor: { key: 'page', label: 'Pages' } },
    { descriptor: { key: 'pattern', label: 'Patterns' } },
    { descriptor: { key: 'project', label: 'Projects' } },
  ];
  const sampleTaxonomies = {
    project: [
      { key: 'project_category', label: 'Project Categories' },
      { key: 'tag', label: 'Tags' },
    ],
  };

  const sampleOptionsPages = [
    {
      page_key: 'optheme_options',
      menu_label: 'OPTheme options',
      parent_menu: 'appearance',
      menu_position: 10,
      min_edit_role: 'admin',
      provider_status: 'active',
      declaration_state: 'declared',
    },
    {
      page_key: 'editor_banner',
      menu_label: 'Editor Banner',
      parent_menu: 'appearance',
      menu_position: 20,
      min_edit_role: 'editor',
      provider_status: 'active',
      declaration_state: 'declared',
    },
    {
      page_key: 'inactive_theme_page',
      menu_label: 'Inactive Page',
      parent_menu: 'appearance',
      menu_position: 30,
      min_edit_role: 'admin',
      provider_status: 'provider_inactive',
      declaration_state: 'declared',
    },
  ];

  const fullTree = buildMenuTree(sampleCpts, true, sampleTaxonomies, sampleOptionsPages);
  assert.deepEqual(
    fullTree.map(item => item.id),
    [
      'dashboard',
      'posts',
      'pages',
      'cpt:project',
      'media',
      'contact',
      'schema',
      'themes',
      'studio',
      'patterns',
      'seo',
      'redirects',
      'tools',
      'users',
      'plugins',
      'settings', 'system',
    ],
  );

  // Verify Appearance ordering, Customize Studio submenu & active-only appearance options pages
  const appearance = fullTree.filter(item => item.group === 'appearance');
  assert.deepEqual(appearance.map(item => item.id), ['themes', 'studio', 'patterns']);
  assert.deepEqual(appearance[0].children, [
    { label: 'Installed themes', hash: '#/appearance/themes' },
    { label: 'Install new theme', hash: '#/appearance/themes/install' },
    { label: 'Theme code editor', hash: '#/appearance/themes/editor' },
  ]);
  assert.equal(appearance[1].label, 'Customize Studio');
  assert.equal(appearance[1].hash, '#/studio');
  assert.equal(appearance[1].children, undefined);
  assert.equal(appearance[2].icon, 'patterns');
  assert.deepEqual(appearance[2].children, [
    { label: 'All patterns', hash: '#/patterns' },
    { label: 'Add pattern', hash: '#/patterns/new' },
    { label: 'Theme patterns', hash: '#/patterns/theme' },
    { label: 'Cloud library', hash: '#/patterns/cloud' },
  ]);

  // Verify Contact, Content structure, Users, Tools, Settings
  const contact = fullTree.find(item => item.id === 'contact');
  assert.equal(contact.hash, '#/contact');
  assert.equal(contact.adminOnly, true);

  const schema = fullTree.find(item => item.id === 'schema');
  assert.equal(schema.label, 'Content Models');
  assert.equal(fullTree.filter(item => item.group === 'content').at(-1), schema);
  assert.deepEqual(fullTree.filter(item => item.group === 'site-tools').map(item => [item.label, item.hash]), [
    ['SEO', '#/seo'],
    ['Redirects & 404', '#/redirects'],
    ['Utilities', '#/tools/activity'],
  ]);
  assert.deepEqual(fullTree.filter(item => item.group === 'system').map(item => item.id), ['users', 'plugins', 'settings', 'system']);
  assert.deepEqual(schema.children, [
    { label: 'Content types', hash: '#/content-structure/content-types' },
    { label: 'Taxonomies', hash: '#/content-structure/taxonomies' },
    { label: 'Field groups', hash: '#/content-structure/field-groups' },
    { label: 'Options pages', hash: '#/content-structure/options-pages' },
  ]);

  const users = fullTree.find(item => item.id === 'users');
  assert.equal(users.adminOnly, true);
  assert.deepEqual(
    users.children.map(c => c.hash),
    ['#/users', '#/users/new'],
  );

  const tools = fullTree.find(item => item.id === 'tools');
  assert.deepEqual(
    tools.children.map(c => c.hash),
    ['#/tools/activity', '#/tools/backup', '#/tools/search', '#/tools/media-reconcile', '#/tools/import'],
  );
  assert.equal(getAdminSubLabel('import', s => s, s => s), 'Data import');

  const plugins = fullTree.find(item => item.id === 'plugins');
  assert.deepEqual(plugins.children, [
    { label: 'Installed plugins', hash: '#/plugins' },
    { label: 'Install new plugin', hash: '#/plugins/install' },
  ]);

  const settings = fullTree.find(item => item.id === 'settings');
  assert.deepEqual(
    settings.children.map(c => [c.label, c.hash]),
    [
      ['General', '#/settings/general'],
      ['Permalinks', '#/settings/permalinks'],
      ['Multilingual', '#/settings/multilingual'],
      ['Email notifications', '#/settings/smtp'],
      ['API & MCP', '#/settings/api'],
      ['Commerce', '#/settings/commerce'], ['Performance', '#/settings/performance'],
    ],
  );
  assert.equal(getAdminSubLabel('api', s => s, s => s), 'API & MCP');
  assert.deepEqual(parseAdminRoute('#/settings/api'), {
    view: 'settings',
    sub: 'api',
    typeKey: undefined,
    rawHash: '#/settings/api',
  });
  assert.deepEqual(parseAdminRoute('#/settings/mcp'), {
    view: 'settings',
    sub: 'api',
    rawHash: '#/settings/mcp',
    redirectHash: '#/settings/api',
  });
  assert.deepEqual(parseAdminRoute('#/settings/api-mcp'), {
    view: 'settings',
    sub: 'api',
    rawHash: '#/settings/api-mcp',
    redirectHash: '#/settings/api',
  });

  // Verify Editor sees ONLY ungrouped Dashboard + Content (excluding Contact); zero Appearance/System items;
  // appearance options page granted min_edit_role='editor' falls back cleanly into Content -> #/options/:key.
  const editorTree = buildMenuTree(sampleCpts, false, sampleTaxonomies, sampleOptionsPages);
  const editorVisible = editorTree.filter(item => !item.adminOnly);
  assert.deepEqual(
    editorVisible.map(item => item.id),
    ['dashboard', 'posts', 'pages', 'cpt:project', 'options:editor_banner', 'media'],
  );
  const editorBanner = editorVisible.find(item => item.id === 'options:editor_banner');
  assert.equal(editorBanner.hash, '#/options/editor_banner');
  assert.equal(editorBanner.group, 'content');
  assert.equal(editorVisible.some(item => item.group === 'system' || item.group === 'appearance' || item.group === 'site-tools'), false);
});


test('Site Tools active parent follows deep links and legacy restore alias', () => {
  for (const [hash, expected] of [
    ['#/seo', 'seo'],
    ['#/settings/seo', 'seo'],
    ['#/redirects', 'redirects'],
    ['#/redirects/404-log', 'redirects'],
    ['#/tools/redirects', 'redirects'],
    ['#/tools/404-log', 'redirects'],
    ['#/tools/activity', 'tools'],
    ['#/tools/backup', 'tools'],
    ['#/tools/restore', 'tools'],
    ['#/tools/search', 'tools'],
    ['#/tools/media-reconcile', 'tools'],
    ['#/tools/import', 'tools'],
    ['#/tools/health', null],
    ['#/tools/updates', null],
    ['#/settings/general', null],
    ['#/plugins', null],
    ['#/content-structure/content-types', null],
  ]) assert.equal(getSiteToolMenuId(parseAdminRoute(hash)), expected, hash);

  const tree = buildMenuTree([], true, {}, [
    { page_key: 'brand', menu_label: 'Brand', parent_menu: 'content', menu_position: 999, min_edit_role: 'admin' },
    { page_key: 'ops', menu_label: 'Operations', parent_menu: 'system', menu_position: 1, min_edit_role: 'admin' },
  ]);
  assert.equal(tree.filter(item => item.group === 'content').at(-1).id, 'schema');
  assert.equal(tree.find(item => item.id === 'options:ops').group, 'system');
  for (const hash of ['#/seo', '#/redirects', '#/redirects/404-log']) {
    const active = tree.find(item => item.id === getSiteToolMenuId(parseAdminRoute(hash)));
    assert.equal(active.hash, hash === '#/redirects/404-log' ? '#/redirects' : hash);
    assert.equal(active.children, undefined);
  }
});

test('Commerce routes, RBAC, and Commerce menu toggle when commerceEnabled', () => {
  assert.deepEqual(parseAdminRoute('#/commerce'), { view: 'commerce', sub: 'overview', rawHash: '#/commerce/overview' });
  assert.deepEqual(parseAdminRoute('#/commerce/overview'), { view: 'commerce', sub: 'overview', rawHash: '#/commerce/overview' });
  assert.deepEqual(parseAdminRoute('#/commerce/products'), { view: 'commerce', sub: 'products', rawHash: '#/commerce/products' });
  assert.deepEqual(parseAdminRoute('#/commerce/inventory'), { view: 'commerce', sub: 'inventory', rawHash: '#/commerce/inventory' });
  assert.deepEqual(parseAdminRoute('#/commerce/customers'), { view: 'commerce', sub: 'customers', rawHash: '#/commerce/customers' });
  assert.deepEqual(parseAdminRoute('#/commerce/reviews'), { view: 'commerce', sub: 'reviews', rawHash: '#/commerce/reviews' });
  assert.deepEqual(parseAdminRoute('#/commerce/attributes'), { view: 'commerce', sub: 'attributes', rawHash: '#/commerce/attributes' });
  assert.deepEqual(parseAdminRoute('#/commerce/settings?tab=payments'), { view: 'commerce', sub: 'settings', tab: 'payments', rawHash: '#/commerce/settings?tab=payments' });
  assert.deepEqual(parseAdminRoute('#/commerce/settings?tab=bogus'), { view: 'commerce', sub: 'settings', rawHash: '#/commerce/settings' });
  assert.deepEqual(parseAdminRoute('#/commerce/orders/42'), { view: 'commerce', sub: 'order-detail', entryId: 42, rawHash: '#/commerce/orders/42' });
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/overview'), 'editor'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/products'), 'editor'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/inventory'), 'editor'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/orders/42'), 'editor'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/attributes'), 'editor'), false);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/customers'), 'editor'), false);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/discounts'), 'editor'), false);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/reviews'), 'editor'), false);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/settings'), 'editor'), false);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/attributes'), 'admin'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/customers'), 'admin'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/discounts'), 'admin'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/reviews'), 'admin'), true);
  assert.equal(isRouteAllowed(parseAdminRoute('#/commerce/invalid'), 'admin'), false);

  const productCpt = [{ descriptor: { key: 'product', label: 'Products', settings: { show_in_menu: true, menu_position: 25 } } }];
  const disabledTree = buildMenuTree(productCpt, true, {}, [], [], false, false);
  assert.equal(disabledTree.some(i => i.id === 'commerce' || i.id === 'cpt:product'), false);
  const enabledTree = buildMenuTree(productCpt, true, {}, [], [], false, true);
  const comm = enabledTree.find(i => i.id === 'commerce');
  assert.ok(comm);
  assert.equal(comm.hash, '#/commerce/overview');
  assert.equal(enabledTree.some(i => i.id === 'cpt:product'), false);
  assert.ok(comm.children.some(c => c.hash === '#/commerce/overview'));
  const tagsIdx = comm.children.findIndex(c => c.hash === '#/cpt/product/taxonomy/product_tag');
  const attrsIdx = comm.children.findIndex(c => c.hash === '#/commerce/attributes');
  assert.equal(attrsIdx, tagsIdx + 1);
  assert.equal(comm.children[attrsIdx].adminOnly, true);
  assert.ok(comm.children.some(c => c.hash === '#/commerce/inventory'));
  assert.ok(comm.children.some(c => c.hash === '#/commerce/orders'));
  assert.ok(comm.children.some(c => c.hash === '#/commerce/customers' && c.adminOnly === true));
  assert.ok(comm.children.some(c => c.hash === '#/commerce/discounts' && c.adminOnly === true));
  assert.ok(comm.children.some(c => c.hash === '#/commerce/reviews' && c.adminOnly === true));
});

test('auth security routes, profile tab parsing, and mandatory 2FA onboarding lock', () => {
  const forgot = parseAdminRoute('#/forgot-password');
  assert.deepEqual(forgot, {
    view: 'forgot-password',
    sub: 'forgot-password',
    rawHash: '#/forgot-password',
  });
  assert.equal(isGuestAllowedHash('#/forgot-password', forgot.view), true);

  const reset = parseAdminRoute('#/reset-password?token=abc123');
  assert.deepEqual(reset, {
    view: 'reset-password',
    sub: 'reset-password',
    resetToken: 'abc123',
    rawHash: '#/reset-password',
  });
  assert.equal(isGuestAllowedHash('#/reset-password?token=abc123', reset.view), true);
  assert.equal(isRouteAllowed(reset, 'editor'), true);

  const secProfile = parseAdminRoute('#/users/profile?tab=security');
  assert.deepEqual(secProfile, {
    view: 'profile',
    sub: 'profile',
    tab: 'security',
    rawHash: '#/users/profile?tab=security',
  });
  assert.equal(mandatoryTwoFactorTargetHash(secProfile, true), null);

  const sessionsProfile = parseAdminRoute('#/users/profile?tab=sessions');
  assert.equal(mandatoryTwoFactorTargetHash(sessionsProfile, true), null);

  const accountProfile = parseAdminRoute('#/users/profile?tab=account');
  assert.equal(mandatoryTwoFactorTargetHash(accountProfile, true), '#/users/profile?tab=security');
  assert.equal(mandatoryTwoFactorTargetHash(parseAdminRoute('#/posts'), true), '#/users/profile?tab=security');
  assert.equal(mandatoryTwoFactorTargetHash(parseAdminRoute('#/posts'), false), null);
});

test('themes workspace ?tab query parsing preserves valid tabs and ignores unknown tabs', () => {
  assert.deepEqual(parseAdminRoute('#/appearance/themes'), {
    view: 'themes',
    sub: 'themes',
    rawHash: '#/appearance/themes',
  });
  for (const tab of ['installed', 'options', 'import', 'overrides']) {
    assert.deepEqual(parseAdminRoute(`#/appearance/themes?tab=${tab}`), {
      view: 'themes',
      sub: 'themes',
      tab,
      rawHash: `#/appearance/themes?tab=${tab}`,
    });
    assert.deepEqual(parseAdminRoute(`#/themes?tab=${tab}`), {
      view: 'themes',
      sub: 'themes',
      tab,
      rawHash: `#/themes?tab=${tab}`,
      redirectHash: `#/appearance/themes?tab=${tab}`,
    });
  }
  assert.deepEqual(parseAdminRoute('#/appearance/themes?tab=bogus'), {
    view: 'themes',
    sub: 'themes',
    rawHash: '#/appearance/themes',
  });
});

test('Studio Mode 1 origin tracking records safe non-Studio routes and ignores redirects or Studio subroutes', () => {
  resetStudioMode1ReturnHashForTests();
  assert.equal(getStudioMode1ReturnHash(), '#/appearance/themes');
  assert.equal(getStudioMode1ReturnHash('#/custom-fallback'), '#/custom-fallback');

  const themesOptions = parseAdminRoute('#/appearance/themes?tab=options');
  assert.equal(isStudioReturnOriginRoute(themesOptions), true);
  recordStudioOriginRoute(themesOptions);
  assert.equal(getStudioMode1ReturnHash(), '#/appearance/themes?tab=options');

  const settingsPermalinks = parseAdminRoute('#/settings/permalinks');
  recordStudioOriginRoute(settingsPermalinks);
  assert.equal(getStudioMode1ReturnHash(), '#/settings/permalinks');

  // Entering Studio, navigating inside Studio, aliases/redirects, guest auth, and invalid routes do not overwrite origin.
  for (const hash of [
    '#/studio',
    '#/studio/options',
    '#/studio/entry/post/42',
    '#/themes',
    '#/appearance/options',
    '#/settings/reading',
    '#/settings/seo',
    '#/tools/redirects',
    '#/tools/404-log',
    '#/settings/general?tab=public',
    '#/forgot-password',
    '#/patterns/invalid/extra',
    '#/posts',
  ]) {
    const parsed = parseAdminRoute(hash);
    if (hash === '#/posts') {
      // Simulate blocked/cancelled navigation where recordStudioOriginRoute is not called.
      continue;
    }
    assert.equal(isStudioReturnOriginRoute(parsed), false, hash);
    recordStudioOriginRoute(parsed);
  }
  assert.equal(getStudioMode1ReturnHash(), '#/settings/permalinks');
});

test('P1-B shell header meta, breadcrumbs, plugin-page selection, and command palette RBAC', () => {
  const __ = (s, params) => (params ? s.replace(/\{\{(\w+)\}\}/g, (_, k) => String(params[k] ?? '')) : s);
  const _x = s => s;
  assert.equal(getAdminSubLabel('forms', __, _x), 'Contact forms');
  assert.equal(getAdminSubLabel('inbox', __, _x), 'Contact inbox');

  const pluginPage = {
    plugin_id: 'shop', local_key: 'orders', menu_label: 'Orders',
    parent_menu: 'system', required_role: 'admin', order: 10,
  };
  const pluginRoute = parseAdminRoute('#/plugin-pages/shop/orders');
  assert.equal(
    resolveSelectedNavHash({ route: pluginRoute, isAdmin: true, activeOptionsPageMeta: null }),
    '#/plugin-pages/shop/orders',
  );
  const pluginMeta = resolveShellHeaderMeta({
    route: pluginRoute,
    routeForbidden: false,
    user: { id: 1, username: 'admin', role: 'admin' },
    activeParent: { label: 'Orders', hash: '#/plugin-pages/shop/orders' },
    activePluginPage: pluginPage,
    activeGroupLabel: 'System',
    __,
    _x,
  });
  assert.equal(pluginMeta.pageTitle, 'Orders');

  const optMeta = resolveShellHeaderMeta({
    route: parseAdminRoute('#/options/brand_settings'),
    routeForbidden: false,
    user: { id: 1, username: 'admin', role: 'admin' },
    activeOptionsPageMeta: { page_key: 'brand_settings', menu_label: 'Brand Settings', parent_menu: 'content', menu_position: 10, min_edit_role: 'editor' },
    activeGroupLabel: 'Content',
    __,
    _x,
  });
  assert.equal(optMeta.pageTitle, 'Brand Settings');
  assert.equal(
    resolveShellHeaderMeta({
      route: parseAdminRoute('#/media/upload'),
      routeForbidden: false,
      user: { id: 1, username: 'admin', role: 'admin' },
      __,
      _x,
    }).pageTitle,
    'Upload media',
  );
  assert.equal(
    resolveShellHeaderMeta({
      route: parseAdminRoute('#/contact/inbox'),
      routeForbidden: false,
      user: { id: 1, username: 'admin', role: 'admin' },
      activeParent: { label: 'Contact', hash: '#/contact' },
      activeGroupLabel: 'Content',
      __,
      _x,
    }).pageTitle,
    'Contact inbox',
  );

  const segments = buildBreadcrumbSegments({
    pageTitle: 'Template overrides',
    activeGroupLabel: 'Appearance',
    activeParent: { label: 'Themes', hash: '#/appearance/themes' },
    __,
  });
  assert.deepEqual(segments, [
    { label: 'Administration', hash: '#/dashboard' },
    { label: 'Appearance' },
    { label: 'Themes', hash: '#/appearance/themes' },
    { label: 'Template overrides' },
  ]);

  const sampleCpts = [{ descriptor: { key: 'project', label: 'Projects', settings: { show_in_menu: true, menu_position: 10 } } }];
  const adminItems = buildCommandPaletteItems({
    visibleMenu: buildMenuTree(sampleCpts, true),
    cptTypes: sampleCpts,
    optionsPages: [{ page_key: 'brand', menu_label: 'Brand', parent_menu: 'content', menu_position: 1, min_edit_role: 'editor' }],
    pluginPages: [pluginPage],
    isAdmin: true,
    __,
    _x,
  });
  assert.ok(adminItems.some(i => i.hash === '#/cpt/project/new' && i.label.includes('Projects')));
  assert.ok(adminItems.some(i => i.hash === '#/tools/backup'));
  assert.ok(adminItems.some(i => i.hash === '#/studio'));
  assert.equal(new Set(adminItems.map(i => i.hash)).size, adminItems.length);

  const editorMenu = buildMenuTree(sampleCpts, false).filter(i => !i.adminOnly);
  const editorItems = buildCommandPaletteItems({
    visibleMenu: editorMenu,
    cptTypes: sampleCpts,
    optionsPages: [{ page_key: 'brand', menu_label: 'Brand', parent_menu: 'content', menu_position: 1, min_edit_role: 'editor' }],
    pluginPages: [pluginPage],
    isAdmin: false,
    __,
    _x,
  });
  assert.equal(editorItems.some(i => i.hash.startsWith('#/studio') || i.hash.startsWith('#/tools') || i.hash.startsWith('#/settings') || i.hash === '#/contact'), false);
  assert.ok(editorItems.some(i => i.hash === '#/options/brand'));
  assert.equal(resolveActiveParentId({ route: parseAdminRoute('#/contact'), isAdmin: true, activeOptionsPageMeta: null, pluginPages: [] }), 'contact');
});

test('Hub publisher navigation is hidden by default and exposed when hubMode is active', () => {
  const defaultTree = buildMenuTree([], true, {}, [], [], false);
  const toolsDefault = defaultTree.find(item => item.id === 'tools');
  assert.equal(toolsDefault.children.some(c => c.hash === '#/tools/hub-publisher'), false);

  const hubTree = buildMenuTree([], true, {}, [], [], true);
  const toolsHub = hubTree.find(item => item.id === 'tools');
  assert.equal(toolsHub.children.some(c => c.hash === '#/tools/hub-publisher'), true);
  assert.equal(getSiteToolMenuId(parseAdminRoute('#/tools/hub-publisher')), 'tools');
  assert.equal(getAdminSubLabel('hub-publisher', s => s, s => s), 'Hub publisher');
});

test('Settings IA and compact Site Tools routes (#/seo, #/redirects, #/settings/reading -> #/studio/reading)', () => {
  const __ = (s) => s;
  const _x = (s) => s;

  assert.deepEqual(parseAdminRoute('#/seo'), { view: 'settings', sub: 'seo', rawHash: '#/seo' });
  assert.equal(parseAdminRoute('#/settings/seo').redirectHash, '#/seo');
  assert.deepEqual(parseAdminRoute('#/redirects'), { view: 'tools', sub: 'redirects', rawHash: '#/redirects' });
  assert.deepEqual(parseAdminRoute('#/redirects/404-log'), { view: 'tools', sub: '404-log', rawHash: '#/redirects/404-log' });
  assert.equal(parseAdminRoute('#/tools/redirects').redirectHash, '#/redirects');
  assert.equal(parseAdminRoute('#/tools/404-log').redirectHash, '#/redirects/404-log');
  assert.equal(parseAdminRoute('#/settings/reading').redirectHash, '#/studio/reading');
  assert.equal(parseAdminRoute('#/settings/general?tab=public').redirectHash, '#/settings/general');

  const generalSec = parseAdminRoute('#/settings/general?tab=security');
  assert.equal(generalSec.view, 'settings');
  assert.equal(generalSec.sub, 'general');
  assert.equal(generalSec.tab, 'security');
  assert.equal(generalSec.rawHash, '#/settings/general?tab=security');

  const generalBogus = parseAdminRoute('#/settings/general?tab=bogus');
  assert.equal(generalBogus.view, 'settings');
  assert.equal(generalBogus.sub, 'general');
  assert.equal(generalBogus.tab, undefined);
  assert.equal(generalBogus.rawHash, '#/settings/general');

  const securityAlias = parseAdminRoute('#/settings/security');
  assert.equal(securityAlias.view, 'settings');
  assert.equal(securityAlias.sub, 'general');
  assert.equal(securityAlias.tab, 'security');
  assert.equal(securityAlias.redirectHash, '#/settings/general?tab=security');

  for (const badHash of ['#/settings/nonexistent', '#/settings/general/extra']) {
    const invalidRoute = parseAdminRoute(badHash);
    assert.equal(invalidRoute.view, 'settings');
    assert.equal(invalidRoute.sub, 'invalid');
    assert.equal(isRouteAllowed(invalidRoute, 'admin'), true);
    assert.equal(isRouteAllowed(invalidRoute, 'editor'), false);
    assert.equal(
      resolveShellHeaderMeta({
        route: invalidRoute,
        routeForbidden: false,
        user: { id: 1, username: 'admin', role: 'admin' },
        __,
        _x,
      }).pageTitle,
      'Settings page not found',
    );
  }

  const disabledMenu = buildMenuTree([], true, {}, [], [], false, false);
  const disabledSettings = disabledMenu.find(item => item.id === 'settings');
  assert.equal(disabledSettings.children.some(c => c.hash === '#/settings/commerce'), true);
  assert.equal(disabledMenu.some(item => item.id === 'commerce'), false);

  const enabledMenu = buildMenuTree([], true, {}, [], [], false, true);
  const enabledSettings = enabledMenu.find(item => item.id === 'settings');
  const enabledCommerce = enabledMenu.find(item => item.id === 'commerce');
  assert.equal(enabledSettings.children.some(c => c.hash === '#/settings/commerce'), true);
  assert.equal(enabledCommerce.children.some(c => c.hash === '#/commerce/settings'), true);
  const flashSalesMenu = enabledCommerce.children.find(c => c.hash === '#/commerce/flash-sales');
  assert.ok(flashSalesMenu && flashSalesMenu.adminOnly === true);

  const flashSalesRoute = parseAdminRoute('#/commerce/flash-sales');
  assert.deepEqual(flashSalesRoute, {
    view: 'commerce',
    sub: 'flash-sales',
    rawHash: '#/commerce/flash-sales',
  });
  assert.equal(isRouteAllowed(flashSalesRoute, 'admin'), true);
  assert.equal(isRouteAllowed(flashSalesRoute, 'editor'), false);
  assert.equal(
    resolveSelectedNavHash({
      route: flashSalesRoute,
      isAdmin: true,
      activeOptionsPageMeta: null,
      commerceEnabled: true,
    }),
    '#/commerce/flash-sales',
  );
  assert.equal(getAdminSubLabel('flash-sales', s => s, s => s), 'Flash sales');

  const settingsCommerceRoute = parseAdminRoute('#/settings/commerce');
  assert.equal(
    resolveActiveParentId({
      route: settingsCommerceRoute,
      isAdmin: true,
      activeOptionsPageMeta: null,
      pluginPages: [],
      commerceEnabled: true,
    }),
    'settings',
  );
  assert.equal(
    resolveSelectedNavHash({
      route: settingsCommerceRoute,
      isAdmin: true,
      activeOptionsPageMeta: null,
      commerceEnabled: true,
    }),
    '#/settings/commerce',
  );
  assert.equal(
    resolveActiveParentId({
      route: settingsCommerceRoute,
      isAdmin: true,
      activeOptionsPageMeta: null,
      pluginPages: [],
      commerceEnabled: false,
    }),
    'settings',
  );
  assert.equal(
    resolveSelectedNavHash({
      route: settingsCommerceRoute,
      isAdmin: true,
      activeOptionsPageMeta: null,
      commerceEnabled: false,
    }),
    '#/settings/commerce',
  );

  const studioReading = parseAdminRoute('#/studio/reading');
  assert.equal(studioReading.view, 'studio');
  assert.equal(studioReading.studioPanel, 'reading');
  assert.equal(
    resolveSelectedNavHash({
      route: studioReading,
      isAdmin: true,
      activeOptionsPageMeta: null,
    }),
    '#/studio',
  );
});

test('legacy system URLs redirect once and preserve role guards', () => {
  for (const [alias, target] of [['#/tools/health', '#/system/overview'], ['#/tools/updates', '#/system/updates'], ['#/system', '#/system/overview']]) {
    assert.equal(parseAdminRoute(alias).redirectHash, target);
    assert.equal(resolveActiveParentId({route:parseAdminRoute(alias),isAdmin:true,activeOptionsPageMeta:null,pluginPages:[]}), 'system');
    assert.equal(parseAdminRoute(target).redirectHash, undefined);
    assert.equal(isRouteAllowed(parseAdminRoute(alias), 'editor'), false);
  }
  assert.equal(parseAdminRoute('#/system/random').sub, 'invalid');
});
