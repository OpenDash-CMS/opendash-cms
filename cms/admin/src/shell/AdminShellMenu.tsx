import { metadataLabel } from '../i18n/metadata.ts';
import React from 'react';
import { __, _x } from '../i18n/index.tsx';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';
import type { PluginAdminPageItem } from '../api/plugins.ts';
import { CoreIconSvg } from '../components/CoreIcon.tsx';
import { lookupCoreIconPaths } from '../fields/icons.ts';
import {
  isRouteAllowed,
  isViewAllowed,
  parseAdminRoute,
  parseAdminView,
  type AdminView,
  type ParsedRoute,
} from './router.ts';

export interface OptionsPageMenuItem {
  page_key: string;
  menu_label: string;
  parent_menu?: 'content' | 'appearance' | 'system' | 'settings' | 'top_level';
  menu_icon?: string | null;
  menu_position: number;
  min_edit_role: 'admin' | 'editor';
  provider_status?: string;
  declaration_state?: 'declared' | 'withdrawn';
}

export function isActiveDeclaredOptionsPage(page: OptionsPageMenuItem): boolean {
  return (page.provider_status ?? 'active') === 'active'
    && (page.declaration_state ?? 'declared') === 'declared';
}

export {
  isRouteAllowed,
  isViewAllowed,
  parseAdminRoute,
  parseAdminView,
  type AdminView,
  type ParsedRoute,
};

export interface SubMenuItem {
  label: string;
  hash: string;
  adminOnly?: boolean;
}

export type NavigationGroup = 'content' | 'appearance' | 'site-tools' | 'system';

export interface ParentMenuItem {
  id: string;
  label: string;
  icon: string;
  hash: string;
  group?: NavigationGroup;
  adminOnly?: boolean;
  children?: SubMenuItem[];
}

export function buildMenuTree(
  cptTypes: OwnedContentTypeWithSettings[],
  isAdmin: boolean = true,
  cptTaxonomies: Record<string, Array<{ key: string; label: string }>> = {},
  optionsPages: OptionsPageMenuItem[] = [],
  pluginPages: PluginAdminPageItem[] = [],
  hubMode: boolean = false,
  commerceEnabled: boolean = false,
): ParentMenuItem[] {
  const customTypes = cptTypes
    .filter(
      ct =>
        ct.descriptor.key !== 'post' &&
        ct.descriptor.key !== 'page' &&
        ct.descriptor.key !== 'section' &&
        ct.descriptor.key !== 'pattern' &&
        ct.descriptor.key !== 'product' &&
        ct.descriptor.settings?.show_in_menu !== false,
    )
    .slice()
    .sort((a, b) => {
      const posA = a.descriptor.settings?.menu_position ?? 50;
      const posB = b.descriptor.settings?.menu_position ?? 50;
      if (posA !== posB) return posA - posB;
      return a.descriptor.label.localeCompare(b.descriptor.label);
    });
  const visibleOptionsPages = optionsPages
    .filter(page => isAdmin || page.min_edit_role === 'editor')
    .slice()
    .sort((a, b) => a.menu_position - b.menu_position || a.menu_label.localeCompare(b.menu_label));
  const visiblePluginPages = pluginPages
    .filter(p => isAdmin || p.required_role === 'editor')
    .slice()
    .sort((a, b) => a.order - b.order || a.plugin_id.localeCompare(b.plugin_id) || a.local_key.localeCompare(b.local_key));
  const pluginPageChildrenMap = new Map<string, SubMenuItem[]>();
  const pluginTopPages: ParentMenuItem[] = [];
  for (const p of visiblePluginPages) {
    const hash = `#/plugin-pages/${encodeURIComponent(p.plugin_id)}/${encodeURIComponent(p.local_key)}`;
    if (p.parent_menu === 'settings') continue;
    if (p.parent_menu.startsWith('plugin:')) {
      const parentKey = `plugin-page:${p.plugin_id}:${p.parent_menu.slice('plugin:'.length)}`;
      const list = pluginPageChildrenMap.get(parentKey) ?? [];
      list.push({ label: p.menu_label, hash, adminOnly: p.required_role === 'admin' });
      pluginPageChildrenMap.set(parentKey, list);
      continue;
    }
    const group =
      p.parent_menu === 'content' || p.parent_menu === 'appearance' || p.parent_menu === 'site-tools' || p.parent_menu === 'system'
        ? p.parent_menu
        : undefined;
    pluginTopPages.push({
      id: `plugin-page:${p.plugin_id}:${p.local_key}`,
      label: p.menu_label,
      icon: p.menu_icon?.trim() || 'plugins',
      hash,
      group,
      adminOnly: p.required_role === 'admin',
    });
  }
  for (const item of pluginTopPages) {
    const kids = pluginPageChildrenMap.get(item.id);
    if (kids && kids.length > 0) {
      item.children = [{ label: item.label, hash: item.hash, adminOnly: item.adminOnly }, ...kids];
    }
  }
  return [
    { id: 'dashboard', label: _x("Dashboard", "shell.dashboard"), icon: 'dashboard', hash: '#/dashboard' },
    {
      id: 'posts',
      label: __("Posts"),
      icon: 'posts',
      hash: '#/posts',
      group: 'content',
      children: [
        { label: __("All posts"), hash: '#/posts' },
        { label: __("Add new post"), hash: '#/posts/new' },
        { label: __("Categories"), hash: '#/posts/categories' },
        { label: __("Tags"), hash: '#/posts/tags' },
      ],
    },
    {
      id: 'pages',
      label: __("Pages"),
      icon: 'pages',
      hash: '#/pages',
      group: 'content',
      children: [
        { label: __("All pages"), hash: '#/pages' },
        { label: __("Add new page"), hash: '#/pages/new' },
      ],
    },
    ...customTypes.map(ct => {
      const displayLabel = ct.descriptor.settings?.menu_name?.trim() || metadataLabel(ct.descriptor, 'label', ct.descriptor.label);
      return {
        id: `cpt:${ct.descriptor.key}`,
        label: displayLabel,
        icon: ct.descriptor.settings?.menu_icon?.trim() || 'content',
        hash: `#/cpt/${ct.descriptor.key}`,
        group: 'content' as const,
        children: [
          { label: __("All {{label}}", { label: displayLabel }), hash: `#/cpt/${ct.descriptor.key}` },
          { label: __("Add new"), hash: `#/cpt/${ct.descriptor.key}/new` },
          ...(cptTaxonomies[ct.descriptor.key] ?? []).map(tax => ({
            label: tax.label,
            hash: `#/cpt/${encodeURIComponent(ct.descriptor.key)}/taxonomy/${encodeURIComponent(tax.key)}`,
          })),
        ],
      };
    }),
    ...(commerceEnabled
      ? [
          {
            id: 'commerce',
            label: __("Commerce"),
            icon: 'commerce',
            hash: '#/commerce/overview',
            group: 'content' as const,
            children: [
              { label: __("Overview"), hash: '#/commerce/overview' },
              { label: __("Products"), hash: '#/commerce/products' },
              { label: __("Add product"), hash: '#/cpt/product/new' },
              { label: __("Categories"), hash: '#/cpt/product/taxonomy/product_cat' },
              { label: __("Tags"), hash: '#/cpt/product/taxonomy/product_tag' },
              { label: __("Inventory"), hash: '#/commerce/inventory' },
              { label: __("Orders"), hash: '#/commerce/orders' },
              { label: __("Customers"), hash: '#/commerce/customers', adminOnly: true },
              { label: __("Discounts"), hash: '#/commerce/discounts', adminOnly: true },
              { label: __("Reviews"), hash: '#/commerce/reviews', adminOnly: true },
              { label: __("Store settings"), hash: '#/commerce/settings', adminOnly: true },
            ],
          },
        ]
      : []),
    ...visibleOptionsPages
      .filter(page => !(page.parent_menu === 'settings' && isAdmin) && !(page.parent_menu === 'appearance' && isAdmin))
      .filter(page => !(page.parent_menu === 'appearance' && !isAdmin && !isActiveDeclaredOptionsPage(page)))
      .map(page => ({
        id: `options:${page.page_key}`,
        label: page.menu_label,
        icon: page.menu_icon?.trim() || 'settings',
        hash: `#/options/${encodeURIComponent(page.page_key)}`,
        group: (page.parent_menu === 'top_level'
          ? undefined
          : page.parent_menu === 'appearance'
            ? (isAdmin ? 'appearance' : 'content')
            : page.parent_menu === 'system' || page.parent_menu === 'settings'
              ? 'system'
              : 'content') as NavigationGroup | undefined,
        adminOnly: page.min_edit_role === 'admin',
      })),
    {
      id: 'media',
      label: __("Media library"),
      icon: 'media',
      hash: '#/media',
      group: 'content',
    },
    {
      id: 'contact',
      label: __("Contact"),
      icon: 'mail',
      hash: '#/contact',
      group: 'content',
      adminOnly: true,
    },
    {
      id: 'schema',
      label: __("Content Models"),
      icon: 'schema',
      hash: '#/content-structure/content-types',
      group: 'content',
      adminOnly: true,
      children: [
        { label: __("Content types"), hash: '#/content-structure/content-types' },
        { label: __("Taxonomies"), hash: '#/content-structure/taxonomies' },
        { label: __("Field groups"), hash: '#/content-structure/field-groups' },
        { label: __("Options pages"), hash: '#/content-structure/options-pages' },
      ],
    },
    {
      id: 'themes',
      label: __("Themes"),
      icon: 'themes',
      hash: '#/appearance/themes',
      group: 'appearance',
      adminOnly: true,
      children: [
        { label: __("Installed themes"), hash: '#/appearance/themes' },
        { label: __("Install theme"), hash: '#/appearance/themes/install' },
        { label: __("Theme code editor"), hash: '#/appearance/themes/editor' },
        { label: __("Template library"), hash: '#/appearance/library' },
      ],
    },
    {
      id: 'studio',
      label: __("Customize Studio"),
      icon: 'builder',
      hash: '#/studio',
      group: 'appearance',
      adminOnly: true,
      children: [
        { label: __("Site identity"), hash: '#/studio/identity' },
        { label: __("Options"), hash: '#/studio/options' },
        { label: __("Menus"), hash: '#/studio/menus' },
        { label: __("Homepage & reading"), hash: '#/studio/reading' },
        ...(isAdmin
          ? visibleOptionsPages
              .filter(page => page.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(page))
              .map(page => ({
                label: page.menu_label,
                hash: `#/studio/options/custom/${encodeURIComponent(page.page_key)}`,
              }))
          : []),
        { label: __("Templates"), hash: '#/studio/templates' },
      ],
    },
    {
      id: 'patterns',
      label: __("Patterns"),
      icon: 'patterns',
      hash: '#/patterns',
      group: 'appearance',
      adminOnly: true,
      children: [
        { label: __("All patterns"), hash: '#/patterns' },
        { label: __("Add pattern"), hash: '#/patterns/new' },
        { label: __("Theme patterns"), hash: '#/patterns/theme' },
        { label: __("Cloud library"), hash: '#/patterns/cloud' },
      ],
    },
    {
      id: 'seo',
      label: __("SEO"),
      icon: 'search',
      hash: '#/settings/seo',
      group: 'site-tools',
      adminOnly: true,
    },
    {
      id: 'redirects',
      label: __("Redirects & 404"),
      icon: 'arrow-right',
      hash: '#/tools/redirects',
      group: 'site-tools',
      adminOnly: true,
    },
    {
      id: 'tools',
      label: __("Utilities"),
      icon: 'tools',
      hash: '#/tools/activity',
      group: 'site-tools',
      adminOnly: true,
      children: [
        { label: __("Activity history"), hash: '#/tools/activity' },
        { label: __("Backup & restore"), hash: '#/tools/backup' },
        { label: __("Search index"), hash: '#/tools/search' },
        { label: __("Media reconciliation"), hash: '#/tools/media-reconcile' },
        { label: __("System health"), hash: '#/tools/health' },
        { label: __("Official updates"), hash: '#/tools/updates' },
        ...(hubMode ? [{ label: __("Hub publisher"), hash: '#/tools/hub-publisher' }] : []),
      ],
    },
    {
      id: 'users',
      label: __("Users"),
      icon: 'users',
      hash: '#/users',
      group: 'system',
      adminOnly: true,
      children: [
        { label: __("All users"), hash: '#/users', adminOnly: true },
        { label: __("Add user"), hash: '#/users/new', adminOnly: true },
      ],
    },
    {
      id: 'plugins',
      label: __("Plugins"),
      icon: 'plugins',
      hash: '#/plugins',
      group: 'system',
      adminOnly: true,
      children: [
        { label: _x("Installed plugins", "shell.installed_plugins"), hash: '#/plugins' },
        { label: _x("Install plugin", "shell.install_plugin"), hash: '#/plugins/install' },
      ],
    },
    ...pluginTopPages,
    {
      id: 'settings',
      label: __("Settings"),
      icon: 'settings',
      hash: '#/settings/general',
      group: 'system',
      adminOnly: true,
      children: [
        { label: __("General"), hash: '#/settings/general' },
        { label: __("Homepage & reading"), hash: '#/settings/reading' },
        { label: __("Permalinks"), hash: '#/settings/permalinks' },
        { label: __("Multilingual"), hash: '#/settings/multilingual', adminOnly: true },
        { label: __("Email notifications"), hash: '#/settings/smtp' },
        { label: __("API & MCP"), hash: '#/settings/api' },
        ...(!commerceEnabled ? [{ label: __("Commerce"), hash: '#/settings/commerce', adminOnly: true }] : []),
        ...(isAdmin
          ? visibleOptionsPages
              .filter(page => page.parent_menu === 'settings')
              .map(page => ({
                label: page.menu_label,
                hash: `#/options/${encodeURIComponent(page.page_key)}`,
              }))
          : []),
        ...(isAdmin
          ? visiblePluginPages
              .filter(p => p.parent_menu === 'settings')
              .map(p => ({
                label: p.menu_label,
                hash: `#/plugin-pages/${encodeURIComponent(p.plugin_id)}/${encodeURIComponent(p.local_key)}`,
              }))
          : []),
      ],
    },
  ];
}

export function resolvePluginPageParentId(
  route: ParsedRoute,
  pluginPages: PluginAdminPageItem[],
): string | null {
  if (route.view !== 'plugin-page' || !route.pluginId || !route.pluginPageKey) return null;
  const page = pluginPages.find(
    p => p.plugin_id === route.pluginId && p.local_key === route.pluginPageKey,
  );
  if (!page) return `plugin-page:${route.pluginId}:${route.pluginPageKey}`;
  if (page.parent_menu === 'settings') return 'settings';
  if (page.parent_menu.startsWith('plugin:')) {
    return `plugin-page:${page.plugin_id}:${page.parent_menu.slice('plugin:'.length)}`;
  }
  return `plugin-page:${page.plugin_id}:${page.local_key}`;
}

export function getAdminSubLabel(
  sub: string,
  __: (s: string) => string,
  _x: (s: string, ctx: string) => string,
): string | undefined {
  const map: Record<string, string> = {
    list: __("List"), new: __("Add new"), edit: _x("Edit", "shell.edit"), library: __("Library"), theme: __("Theme patterns"), cloud: __("Cloud library"),
    general: __("General"), multilingual: __("Multilingual"), reading: __("Homepage & reading"),
    permalinks: __("Permalinks"), seo: __("SEO"), forms: _x("Contact forms", "shell.contact"), inbox: _x("Contact inbox", "shell.contact"),
    contact: __("Contact"), smtp: __("Email notifications"), api: __("API & MCP"), 'content-types': __("Content types"),
    taxonomies: __("Taxonomies"), 'field-groups': __("Field groups"), 'options-pages': __("Options pages"),
    view: __("Options page"), themes: __("Themes"), editor: __("Theme code editor"),
    code: __("Plugin code editor"), menus: __("Menus"), definitions: __("Custom taxonomies"),
    terms: _x("Terms", "shell.terms"), options: __("Theme options"), health: __("System health"),
    'media-reconcile': __("Media reconciliation"), backup: __("Backup & restore"),
    redirects: __("Redirects"), '404-log': __("404 Monitor"), search: __("Search index"),
    updates: __("Official updates"), 'hub-publisher': __("Hub publisher"), install: __("Install"), profile: __("My profile"),
    overview: __("Overview"), products: __("Products"), inventory: __("Inventory"),
    customers: __("Customers"), orders: __("Orders"), 'order-detail': __("Order details"),
    discounts: __("Discounts"), reviews: __("Reviews"), settings: __("Store settings"), commerce: __("Commerce"),
  };
  return map[sub];
}


/** Resolve standalone Site Tools links before the generic settings/tools parent. */
export function getSiteToolMenuId(route: ParsedRoute): string | null {
  if (route.view === 'settings' && route.sub === 'seo') return 'seo';
  if (route.view === 'tools') {
    if (route.sub === 'redirects' || route.sub === '404-log') return 'redirects';
    return 'tools';
  }
  return null;
}

export function resolveActiveParentId({
  route,
  isAdmin,
  activeOptionsPageMeta,
  pluginPages,
  commerceEnabled = false,
}: {
  route: ParsedRoute;
  isAdmin: boolean;
  activeOptionsPageMeta: OptionsPageMenuItem | null;
  pluginPages: PluginAdminPageItem[];
  commerceEnabled?: boolean;
}): string {
  if (commerceEnabled && (
    route.view === 'commerce'
    || (route.view === 'settings' && route.sub === 'commerce')
    || (route.view === 'cpt' && route.typeKey === 'product')
    || (route.view === 'taxonomy' && route.typeKey === 'product')
  )) {
    return 'commerce';
  }
  const pluginParent = resolvePluginPageParentId(route, pluginPages);
  if (pluginParent) return pluginParent;
  const toolParent = getSiteToolMenuId(route);
  if (toolParent) return toolParent;
  if (route.view === 'contact') return 'contact';
  if (route.view === 'cpt' && route.typeKey) return `cpt:${route.typeKey}`;
  if (route.view === 'content-structure') return 'schema';
  if (route.view === 'options-page') {
    if (isAdmin && activeOptionsPageMeta?.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(activeOptionsPageMeta)) return 'studio';
    if (isAdmin && activeOptionsPageMeta?.parent_menu === 'settings') return 'settings';
    return route.typeKey ? `options:${route.typeKey}` : 'schema';
  }
  if (route.view === 'taxonomy') {
    if (route.typeKey) return `cpt:${route.typeKey}`;
    return route.taxonomyMode === 'definitions' || (route.taxonomyKind !== 'category' && route.taxonomyKind !== 'tag')
      ? 'schema'
      : 'posts';
  }
  if (route.view === 'profile') return 'profile';
  if (route.view === 'studio' || route.view === 'studio-entry') return 'studio';
  if (route.view === 'themes') return 'themes';
  if (route.view === 'settings' && route.sub === 'content-types') return 'schema';
  if (route.view === 'settings' && route.sub === 'contact') return 'contact';
  return route.view;
}

export function resolveSelectedNavHash({
  route,
  isAdmin,
  activeOptionsPageMeta,
  commerceEnabled = false,
}: {
  route: ParsedRoute;
  isAdmin: boolean;
  activeOptionsPageMeta: OptionsPageMenuItem | null;
  commerceEnabled?: boolean;
}): string {
  if (commerceEnabled && route.view === 'settings' && route.sub === 'commerce') {
    return '#/commerce/settings';
  }
  if (route.view === 'commerce') {
    return route.sub === 'order-detail' ? '#/commerce/orders' : `#/commerce/${route.sub}`;
  }
  if (route.view === 'content-structure') return `#/content-structure/${route.sub}`;
  if (route.view === 'options-page' && route.typeKey) {
    return isAdmin && activeOptionsPageMeta?.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(activeOptionsPageMeta)
      ? `#/studio/options/custom/${encodeURIComponent(route.typeKey)}`
      : `#/options/${encodeURIComponent(route.typeKey)}`;
  }
  if (route.view === 'plugin-page' && route.pluginId && route.pluginPageKey) {
    return `#/plugin-pages/${encodeURIComponent(route.pluginId)}/${encodeURIComponent(route.pluginPageKey)}`;
  }
  if (route.view === 'themes') {
    if (route.sub === 'install') return '#/appearance/themes/install';
    if (route.sub === 'editor') return '#/appearance/themes/editor';
    if (route.sub === 'library') return '#/appearance/library';
    return '#/appearance/themes';
  }
  if (route.view === 'taxonomy') {
    if (route.typeKey && route.taxonomyKind) {
      return `#/cpt/${encodeURIComponent(route.typeKey)}/taxonomy/${encodeURIComponent(route.taxonomyKind)}`;
    }
    return route.taxonomyMode === 'definitions' || (route.taxonomyKind !== 'category' && route.taxonomyKind !== 'tag')
      ? '#/content-structure/taxonomies'
      : `#/posts/${route.taxonomyKind === 'tag' ? 'tags' : 'categories'}`;
  }
  if (route.view === 'contact') return '#/contact';
  if (route.view === 'profile') return '#/users/profile';
  if (route.view === 'studio') {
    if (route.studioPanel === 'identity') return '#/studio/identity';
    if (route.studioPanel === 'menus') return '#/studio/menus';
    if (route.studioPanel === 'reading') return '#/studio/reading';
    if (route.studioPanel === 'templates') return '#/studio/templates';
    if (route.studioPanel === 'options') {
      return route.studioOptionsRoute?.kind === 'custom'
        ? `#/studio/options/custom/${encodeURIComponent(route.studioOptionsRoute.pageKey)}`
        : '#/studio/options';
    }
    return '#/studio';
  }
  if (route.view === 'tools') return `#/tools/${route.sub}`;
  if (route.view === 'settings') {
    return route.sub === 'content-types' ? '#/content-structure/content-types' : `#/settings/${route.sub}`;
  }
  if (route.view === 'media') return '#/media';
  if (route.view === 'plugins') return route.sub === 'install' ? '#/plugins/install' : '#/plugins';
  if (route.view === 'users') return route.sub === 'new' ? '#/users/new' : '#/users';
  return route.rawHash.split('?')[0];
}

export function NavIcon({ name }: { name: string }) {
  if (lookupCoreIconPaths(name)) {
    return <CoreIconSvg name={name} size={19} />;
  }
  const paths: Record<string, React.ReactNode> = {
    dashboard: <><rect x="3" y="3" width="7" height="7" rx="1" /><rect x="14" y="3" width="7" height="7" rx="1" /><rect x="3" y="14" width="7" height="7" rx="1" /><rect x="14" y="14" width="7" height="7" rx="1" /></>,
    posts: <><path d="M8 3h9l4 4v14H8z" /><path d="M17 3v5h4M11 12h7M11 16h7M3 7v14" /></>,
    pages: <><path d="M5 3h10l4 4v14H5zM15 3v5h4M9 12h6M9 16h6" /></>,
    content: <><path d="M4 5h16v14H4zM8 9h3v3H8zM14 9h3M14 13h3M8 16h9" /></>,
    media: <><rect x="3" y="4" width="18" height="16" rx="2" /><circle cx="8" cy="9" r="1.5" /><path d="m4 17 5-5 4 3 3-4 5 6" /></>,
    mail: <><rect x="3" y="5" width="18" height="14" rx="2" /><path d="m3 7 9 6 9-6" /></>,
    builder: <><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16M9 11h12" /></>,
    menus: <><path d="M4 6h16M4 12h16M4 18h10" /><circle cx="19" cy="18" r="1.5" /></>,
    patterns: <><rect x="3" y="3" width="8" height="8" rx="1.5" /><rect x="13" y="3" width="8" height="4" rx="1" /><rect x="13" y="9" width="8" height="12" rx="1.5" /><rect x="3" y="13" width="8" height="8" rx="1.5" /></>,
    themes: <><path d="M12 3 3 8l9 5 9-5-9-5ZM3 12l9 5 9-5M3 16l9 5 9-5" /></>,
    palette: <><circle cx="12" cy="12" r="9" /><circle cx="9" cy="10" r="1" /><circle cx="14" cy="9" r="1" /><circle cx="16" cy="13" r="1" /><circle cx="10" cy="15" r="1" /></>,
    schema: <><ellipse cx="12" cy="5" rx="8" ry="3" /><path d="M4 5v6c0 1.66 3.58 3 8 3s8-1.34 8-3V5M4 11v6c0 1.66 3.58 3 8 3s8-1.34 8-3v-6" /></>,
    plugins: <><path d="M9 3h6v5h5v5h-5v8H9v-8H4V8h5z" /></>,
    users: <><circle cx="9" cy="8" r="3" /><path d="M3 21v-2a6 6 0 0 1 12 0v2M17 5a3 3 0 0 1 0 6M18 15a5 5 0 0 1 3 5v1" /></>,
    commerce: <><path d="M6 7h12l1 13H5L6 7z" /><path d="M9 7a3 3 0 0 1 6 0" /></>,
    tools: <><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" /></>,
    settings: <><circle cx="12" cy="12" r="3" /><path d="m10 2-1 3-3 1-3-1-2 4 3 2v2l-3 2 2 4 3-1 3 1 1 3h4l1-3 3-1 3 1 2-4-3-2v-2l3-2-2-4-3 1-3-1-1-3z" /></>,
  };
  return <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" strokeLinecap="round">{paths[name] ?? paths.content}</svg>;
}

