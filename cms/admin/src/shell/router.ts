import type { Role } from '../types.ts';
import { parseLegacyBuilderRoute, parseStudioRoute, type StudioOptionsScope, type StudioPanelId, type StudioSubRoute } from './studioRouter.ts';

export type { StudioOptionsScope, StudioPanelId, StudioSubRoute };

export type AdminView =
  | 'dashboard'
  | 'posts'
  | 'pages'
  | 'patterns'
  | 'cpt'
  | 'media'
  | 'contact'
  | 'taxonomy'
  | 'themes'
  | 'studio'
  | 'studio-entry'
  | 'plugins'
  | 'users'
  | 'oauth-authorize'
  | 'profile'
  | 'tools'
  | 'settings'
  | 'content'
  | 'content-structure'
  | 'options-page'
  | 'plugin-page'
  | 'commerce'
  | 'forgot-password'
  | 'reset-password';

export interface ParsedRoute {
  view: AdminView;
  sub: string;
  typeKey?: string;
  entryId?: number;
  taxonomyKind?: string;
  taxonomyMode?: 'definitions' | 'list' | 'new' | 'edit' | 'invalid';
  templateRole?: string;
  themeId?: string;
  pluginId?: string;
  pluginPageKey?: string;
  studioPanel?: StudioPanelId;
  studioOptionsRoute?: StudioOptionsScope;
  studioSub?: StudioSubRoute;
  studioTemplateKey?: string;
  tab?: string;
  resetToken?: string;
  redirectHash?: string;
  rawHash: string;
  isLegacyContentRedirect?: boolean;
}

export function parseAdminRoute(hash: string, pathname: string = '/admin/'): ParsedRoute {
  if (!hash || hash === '#' || hash === '#/') {
    if (pathname.replace(/\/$/, '') === '/builder') {
      return {
        view: 'studio',
        sub: 'root',
        studioPanel: 'root',
        rawHash: '#/studio',
        redirectHash: '#/studio',
      };
    }
    return { view: 'dashboard', sub: 'dashboard', rawHash: '#/dashboard' };
  }

  const cleaned = hash.replace(/^#\/?/, '');
  const [pathPart, queryPart] = cleaned.split('?');
  // Preserve table filters in deep links (including direct reload and
  // edit→Back). The router still parses only path segments for identity.
  const tableSuffix = queryPart ? `?${queryPart}` : '';
  const segs = pathPart.split('/').filter(Boolean);
  const params = new URLSearchParams(queryPart ?? '');
  const first = segs[0] ?? 'dashboard';

  if (first === 'forgot-password') {
    return { view: 'forgot-password', sub: 'forgot-password', rawHash: '#/forgot-password' };
  }
  if (first === 'reset-password') {
    const resetToken = params.get('token')?.trim() || undefined;
    return {
      view: 'reset-password',
      sub: 'reset-password',
      ...(resetToken ? { resetToken } : {}),
      rawHash: '#/reset-password',
    };
  }
  if (first === 'content') {
    return {
      view: 'content-structure',
      sub: 'content-types',
      rawHash: '#/content',
      isLegacyContentRedirect: true,
    };
  }
  if (first === 'content-structure') {
    const sub = segs[1] ?? 'content-types';
    if (sub === 'content-types') {
      const typeKey = segs[2] ? decodeURIComponent(segs[2]) : undefined;
      return {
        view: 'content-structure',
        sub: 'content-types',
        typeKey,
        rawHash: typeKey
          ? `#/content-structure/content-types/${encodeURIComponent(typeKey)}`
          : '#/content-structure/content-types',
      };
    }
    if (sub === 'taxonomies') {
      return {
        view: 'content-structure',
        sub: 'taxonomies',
        rawHash: '#/content-structure/taxonomies',
      };
    }
    if (sub === 'field-groups' || sub === 'options-pages') {
      const typeKey = segs[2] ? decodeURIComponent(segs[2]) : undefined;
      return {
        view: 'content-structure',
        sub,
        typeKey,
        rawHash: typeKey
          ? `#/content-structure/${sub}/${encodeURIComponent(typeKey)}`
          : `#/content-structure/${sub}`,
      };
    }
    return { view: 'content-structure', sub: 'invalid', rawHash: hash };
  }
  if (first === 'options') {
    const pageKey = segs[1] ? decodeURIComponent(segs[1]) : undefined;
    if (pageKey && /^[a-z][a-z0-9_]{0,63}$/.test(pageKey)) {
      return {
        view: 'options-page',
        sub: 'view',
        typeKey: pageKey,
        rawHash: `#/options/${encodeURIComponent(pageKey)}`,
      };
    }
    return { view: 'options-page', sub: 'invalid', rawHash: hash };
  }
  if (first === 'plugin-pages') {
    const pluginId = segs[1] ? decodeURIComponent(segs[1]) : undefined;
    const pluginPageKey = segs[2] ? decodeURIComponent(segs[2]) : undefined;
    if (
      pluginId && pluginPageKey
      && /^[a-z0-9][a-z0-9_-]{0,63}$/.test(pluginId)
      && /^[a-z][a-z0-9_]{0,63}$/.test(pluginPageKey)
    ) {
      return {
        view: 'plugin-page',
        sub: 'view',
        pluginId,
        pluginPageKey,
        rawHash: `#/plugin-pages/${encodeURIComponent(pluginId)}/${encodeURIComponent(pluginPageKey)}`,
      };
    }
    return { view: 'plugin-page', sub: 'invalid', pluginId, pluginPageKey, rawHash: hash };
  }
  if (first === 'commerce') {
    const sub = segs[1];
    if (!sub || sub === 'overview') {
      return { view: 'commerce', sub: 'overview', rawHash: '#/commerce/overview' };
    }
    if (sub === 'products' || sub === 'inventory' || sub === 'customers') {
      return { view: 'commerce', sub, rawHash: `#/commerce/${sub}${tableSuffix}` };
    }
    if (sub === 'orders') {
      if (segs.length === 2) {
        return { view: 'commerce', sub: 'orders', rawHash: `#/commerce/orders${tableSuffix}` };
      }
      if (segs.length === 3 && /^[1-9]\d*$/.test(segs[2]) && Number.isSafeInteger(Number(segs[2]))) {
        return {
          view: 'commerce',
          sub: 'order-detail',
          entryId: Number(segs[2]),
          rawHash: `#/commerce/orders/${segs[2]}`,
        };
      }
      return { view: 'commerce', sub: 'invalid', rawHash: hash };
    }
    if (sub === 'discounts' || sub === 'reviews' || sub === 'attributes') {
      return { view: 'commerce', sub, rawHash: `#/commerce/${sub}` };
    }
    if (sub === 'settings') {
      const rawTab = params.get('tab')?.trim();
      const tab = rawTab === 'general' || rawTab === 'products' || rawTab === 'payments' || rawTab === 'shipping' ? rawTab : undefined;
      return { view: 'commerce', sub: 'settings', ...(tab ? { tab } : {}), rawHash: tab ? `#/commerce/settings?tab=${tab}` : '#/commerce/settings' };
    }
    return { view: 'commerce', sub: 'invalid', rawHash: hash };
  }
  if (first === 'dashboard') {
    return { view: 'dashboard', sub: 'dashboard', rawHash: '#/dashboard' };
  }
  if (first === 'posts') {
    if (segs[1] === 'categories' || segs[1] === 'tags') {
      const sub = segs[1];
      const taxonomyKind = sub === 'categories' ? 'category' : 'tag';
      if (segs[2] === 'new' && segs.length === 3) {
        return { view: 'taxonomy', sub, taxonomyKind, taxonomyMode: 'new', rawHash: `#/posts/${sub}/new` };
      }
      if (segs.length === 4 && segs[3] === 'edit' && /^[1-9]\d*$/.test(segs[2]) && Number.isSafeInteger(Number(segs[2]))) {
        return { view: 'taxonomy', sub, taxonomyKind, taxonomyMode: 'edit', entryId: Number(segs[2]), rawHash: `#/posts/${sub}/${segs[2]}/edit` };
      }
      if (segs.length === 2) return { view: 'taxonomy', sub, taxonomyKind, taxonomyMode: 'list', rawHash: `#/posts/${sub}` };
      return { view: 'taxonomy', sub, taxonomyKind, taxonomyMode: 'edit', entryId: 0, rawHash: hash };
    }
    if (segs[1] === 'new') return { view: 'posts', sub: 'new', rawHash: '#/posts/new' };
    if (segs[1] && segs[2] === 'edit' && /^\d+$/.test(segs[1])) {
      return { view: 'posts', sub: 'edit', entryId: Number(segs[1]), rawHash: `#/posts/${segs[1]}/edit${tableSuffix}` };
    }
    return { view: 'posts', sub: 'list', rawHash: `#/posts${tableSuffix}` };
  }
  if (first === 'pages') {
    if (segs[1] === 'new') return { view: 'pages', sub: 'new', rawHash: '#/pages/new' };
    if (segs[1] && segs[2] === 'edit' && /^\d+$/.test(segs[1])) {
      return { view: 'pages', sub: 'edit', entryId: Number(segs[1]), rawHash: `#/pages/${segs[1]}/edit${tableSuffix}` };
    }
    return { view: 'pages', sub: 'list', rawHash: `#/pages${tableSuffix}` };
  }
  if (first === 'cpt' && segs[1]) {
    const typeKey = decodeURIComponent(segs[1]);
    if (typeKey === 'pattern' || typeKey === 'section') {
      if (segs[2] === 'new' && segs.length === 3) return { view: 'patterns', sub: 'new', rawHash: '#/patterns/new' };
      if (segs[2] === 'theme' && segs.length === 3) return { view: 'patterns', sub: 'theme', rawHash: '#/patterns/theme' };
      if (segs[2] === 'cloud' && segs.length === 3) return { view: 'patterns', sub: 'cloud', rawHash: '#/patterns/cloud' };
      if (segs.length === 4 && segs[3] === 'edit' && /^[1-9]\d*$/.test(segs[2]) && Number.isSafeInteger(Number(segs[2]))) {
        return { view: 'patterns', sub: 'edit', entryId: Number(segs[2]), rawHash: `#/patterns/${segs[2]}/edit` };
      }
      return { view: 'patterns', sub: segs.length === 2 ? 'list' : 'invalid', rawHash: '#/patterns' };
    }
    if (segs[2] === 'taxonomy') {
      const taxKey = segs[3] ? decodeURIComponent(segs[3]) : '';
      const validType = /^[a-z][a-z0-9_]{0,63}$/.test(typeKey);
      const validTax = Boolean(taxKey && /^[a-z][a-z0-9_]{0,63}$/.test(taxKey) && taxKey !== 'pattern' && taxKey !== 'section');
      const root = `#/cpt/${encodeURIComponent(typeKey)}/taxonomy/${encodeURIComponent(taxKey)}`;
      if (validType && validTax && segs.length === 4) {
        return { view: 'taxonomy', sub: 'terms', typeKey, taxonomyKind: taxKey, taxonomyMode: 'list', rawHash: root };
      }
      if (validType && validTax && segs.length === 5 && segs[4] === 'new') {
        return { view: 'taxonomy', sub: 'terms', typeKey, taxonomyKind: taxKey, taxonomyMode: 'new', rawHash: `${root}/new` };
      }
      if (validType && validTax && segs.length === 6 && segs[5] === 'edit' && /^[1-9]\d*$/.test(segs[4]) && Number.isSafeInteger(Number(segs[4]))) {
        return { view: 'taxonomy', sub: 'terms', typeKey, taxonomyKind: taxKey, taxonomyMode: 'edit', entryId: Number(segs[4]), rawHash: `${root}/${segs[4]}/edit` };
      }
      return { view: 'taxonomy', sub: 'invalid', typeKey, taxonomyMode: 'invalid', rawHash: hash };
    }
    if (segs[2] === 'new') {
      return { view: 'cpt', sub: 'new', typeKey, rawHash: `#/cpt/${typeKey}/new` };
    }
    if (segs[2] && segs[3] === 'edit' && /^\d+$/.test(segs[2])) {
      return {
        view: 'cpt',
        sub: 'edit',
        typeKey,
        entryId: Number(segs[2]),
        rawHash: `#/cpt/${typeKey}/${segs[2]}/edit${tableSuffix}`,
      };
    }
    return { view: 'cpt', sub: 'list', typeKey, rawHash: `#/cpt/${typeKey}${tableSuffix}` };
  }
  // Existing private Section IDs are migrated to Pattern IDs by S02/0044.
  // Preserve bookmarks while using only the new Pattern routes and API.
  if (first === 'patterns' || first === 'sections') {
    if (segs[1] === 'new' && segs.length === 2) return { view: 'patterns', sub: 'new', rawHash: '#/patterns/new' };
    if (segs[1] === 'theme' && segs.length === 2) return { view: 'patterns', sub: 'theme', rawHash: '#/patterns/theme' };
    if (segs[1] === 'cloud' && segs.length === 2) return { view: 'patterns', sub: 'cloud', rawHash: '#/patterns/cloud' };
    if (segs.length === 3 && segs[2] === 'edit' && /^[1-9]\d*$/.test(segs[1]) && Number.isSafeInteger(Number(segs[1]))) {
      return { view: 'patterns', sub: 'edit', entryId: Number(segs[1]), rawHash: `#/patterns/${segs[1]}/edit` };
    }
    return { view: 'patterns', sub: segs.length === 1 ? 'list' : 'invalid', rawHash: segs.length === 1 ? '#/patterns' : hash };
  }
  if (first === 'media') {
    return { view: 'media', sub: segs[1] === 'upload' ? 'upload' : 'library', rawHash: `#/media${segs[1] === 'upload' ? '/upload' : ''}` };
  }
  if (first === 'taxonomy') {
    if (segs.length === 2 && segs[1] === 'definitions') {
      return { view: 'taxonomy', sub: 'definitions', taxonomyMode: 'definitions', rawHash: '#/taxonomy/definitions' };
    }
    // The old /taxonomy/categories|tags aliases continue to work.
    if (segs.length === 2 && (segs[1] === 'categories' || segs[1] === 'tags')) {
      const sub = segs[1];
      return { view: 'taxonomy', sub, taxonomyKind: sub === 'tags' ? 'tag' : 'category', taxonomyMode: 'list', rawHash: hash };
    }
    const key = segs[1];
    const validKey = Boolean(key && /^[a-z][a-z0-9_]{0,63}$/.test(key) && key !== 'pattern' && key !== 'section');
    if (validKey && segs[2] === 'terms') {
      const root = `#/taxonomy/${key}/terms`;
      if (segs.length === 3) return { view: 'taxonomy', sub: 'terms', taxonomyKind: key, taxonomyMode: 'list', rawHash: root };
      if (segs.length === 4 && segs[3] === 'new') {
        return { view: 'taxonomy', sub: 'terms', taxonomyKind: key, taxonomyMode: 'new', rawHash: `${root}/new` };
      }
      if (segs.length === 5 && segs[4] === 'edit' && /^[1-9]\d*$/.test(segs[3]) && Number.isSafeInteger(Number(segs[3]))) {
        return { view: 'taxonomy', sub: 'terms', taxonomyKind: key, taxonomyMode: 'edit', entryId: Number(segs[3]), rawHash: `${root}/${segs[3]}/edit` };
      }
    }
    return { view: 'taxonomy', sub: 'invalid', taxonomyMode: 'invalid', rawHash: hash };
  }
  if (first === 'appearance' || first === 'themes') {
    if (first === 'themes' && segs[1] === 'install') {
      return {
        view: 'themes',
        sub: 'install',
        rawHash: '#/themes/install',
        redirectHash: '#/appearance/themes/install',
      };
    }
    if (first === 'themes' && segs[1] === 'editor') {
      const themeId = segs[2] ? decodeURIComponent(segs[2]) : undefined;
      return {
        view: 'themes',
        sub: 'editor',
        themeId,
        rawHash: themeId ? `#/themes/editor/${encodeURIComponent(themeId)}` : '#/themes/editor',
        redirectHash: themeId
          ? `#/appearance/themes/editor/${encodeURIComponent(themeId)}`
          : '#/appearance/themes/editor',
      };
    }
    if (first === 'appearance' && segs[1] === 'themes' && segs[2] === 'install') {
      return { view: 'themes', sub: 'install', rawHash: '#/appearance/themes/install' };
    }
    if (first === 'appearance' && segs[1] === 'themes' && segs[2] === 'editor') {
      const themeId = segs[3] ? decodeURIComponent(segs[3]) : undefined;
      return {
        view: 'themes',
        sub: 'editor',
        themeId,
        rawHash: themeId
          ? `#/appearance/themes/editor/${encodeURIComponent(themeId)}`
          : '#/appearance/themes/editor',
      };
    }
    if (first === 'themes') {
      const rawTab = params.get('tab')?.trim();
      const tab = rawTab === 'installed' || rawTab === 'options' || rawTab === 'import' || rawTab === 'overrides' ? rawTab : undefined;
      return {
        view: 'themes',
        sub: 'themes',
        ...(tab ? { tab } : {}),
        rawHash: tab ? `#/themes?tab=${tab}` : '#/themes',
        redirectHash: tab ? `#/appearance/themes?tab=${tab}` : '#/appearance/themes',
      };
    }
    const sub = segs[1] ?? 'themes';
    if (sub === 'content-types') {
      const typeKey = segs[2] ? decodeURIComponent(segs[2]) : undefined;
      return {
        view: 'content-structure', sub: 'content-types', typeKey,
        rawHash: typeKey ? `#/appearance/content-types/${typeKey}` : '#/appearance/content-types',
      };
    }
    if (sub === 'library') {
      if (params.get('tab') === 'patterns') {
        return { view: 'themes', sub: 'library', rawHash: hash, redirectHash: '#/patterns' };
      }
      return {
        view: 'themes',
        sub: 'themes',
        tab: 'overrides',
        rawHash: '#/appearance/library',
        redirectHash: '#/appearance/themes?tab=overrides',
      };
    }
    if (sub === 'patterns') {
      if (segs[2] === 'theme' && segs.length === 3) return { view: 'patterns', sub: 'theme', rawHash: '#/patterns/theme' };
      if (segs[2] === 'cloud' && segs.length === 3) return { view: 'patterns', sub: 'cloud', rawHash: '#/patterns/cloud' };
      if (segs.length === 2) return { view: 'patterns', sub: 'list', rawHash: '#/patterns' };
    }
    if (sub === 'options') {
      return {
        view: 'studio',
        sub: 'options',
        studioPanel: 'options',
        studioOptionsRoute: { kind: 'index' },
        rawHash: '#/appearance/options',
        redirectHash: '#/studio/options',
      };
    }
    if (sub === 'menus') {
      return {
        view: 'studio',
        sub: 'menus',
        studioPanel: 'menus',
        rawHash: '#/appearance/menus',
        redirectHash: '#/studio/menus',
      };
    }
    const rawTab = params.get('tab')?.trim();
    const tab = rawTab === 'installed' || rawTab === 'options' || rawTab === 'import' || rawTab === 'overrides' ? rawTab : undefined;
    return {
      view: 'themes',
      sub: 'themes',
      ...(tab ? { tab } : {}),
      rawHash: tab ? `#/appearance/themes?tab=${tab}` : '#/appearance/themes',
    };
  }
  if (first === 'studio') {
    return parseStudioRoute(segs, params, hash);
  }
  if (first === 'builder') {
    return parseLegacyBuilderRoute(params, queryPart, hash);
  }
  if (first === 'contact') {
    const isInbox = segs[1] === 'inbox' || segs[1] === 'submissions';
    return {
      view: 'contact',
      sub: isInbox ? 'inbox' : 'forms',
      rawHash: isInbox ? `#/contact/${segs[1]}` : '#/contact',
    };
  }
  if (first === 'plugins') {
    if (segs[1] && segs[2] === 'code') {
      const pluginId = decodeURIComponent(segs[1]);
      return { view: 'plugins', sub: 'code', pluginId, rawHash: `#/plugins/${encodeURIComponent(pluginId)}/code` };
    }
    return { view: 'plugins', sub: segs[1] === 'install' ? 'install' : 'list', rawHash: `#/plugins${segs[1] === 'install' ? '/install' : ''}` };
  }
  if (first === 'oauth' && segs[1] === 'authorize') {
    return { view: 'oauth-authorize', sub: 'authorize', rawHash: hash };
  }
  if (first === 'users') {
    if (segs[1] === 'profile') {
      const tab = params.get('tab')?.trim() || undefined;
      return {
        view: 'profile',
        sub: 'profile',
        ...(tab ? { tab } : {}),
        rawHash: tab ? `#/users/profile?tab=${encodeURIComponent(tab)}` : '#/users/profile',
      };
    }
    return { view: 'users', sub: segs[1] === 'new' ? 'new' : 'list', rawHash: `#/users${segs[1] === 'new' ? '/new' : ''}` };
  }
  if (first === 'seo') return { view: 'settings', sub: 'seo', rawHash: '#/seo' };
  if (first === 'redirects') {
    const sub = segs[1] === '404-log' ? '404-log' : 'redirects';
    return { view: 'tools', sub, rawHash: sub === '404-log' ? '#/redirects/404-log' : '#/redirects' };
  }
  if (first === 'tools') {
    const rawSub = segs[1];
    if (rawSub === 'redirects' || rawSub === '404-log') {
      return { view: 'tools', sub: rawSub, rawHash: `#/tools/${rawSub}`, redirectHash: rawSub === '404-log' ? '#/redirects/404-log' : '#/redirects' };
    }
    const sub = rawSub === 'restore' ? 'backup' : (rawSub ?? 'backup');
    return { view: 'tools', sub, rawHash: `#/tools/${rawSub ?? 'backup'}` };
  }
  // Settings includes the multilingual management route. The shared
  // settings permission guard below applies to this deep link as well.
  if (first === 'settings') {
    const sub = segs[1] ?? 'general';
    if (sub === 'contact') {
      const isInbox = segs[2] === 'inbox' || segs[2] === 'submissions';
      return {
        view: 'contact',
        sub: isInbox ? 'inbox' : 'forms',
        rawHash: isInbox ? `#/settings/contact/${segs[2]}` : '#/settings/contact',
        redirectHash: isInbox ? '#/contact/inbox' : '#/contact',
      };
    }
    const typeKey = sub === 'content-types' && segs[2] ? decodeURIComponent(segs[2]) : undefined;
    if (sub === 'content-types') {
      return {
        view: 'content-structure',
        sub: 'content-types',
        typeKey,
        rawHash: typeKey ? `#/settings/content-types/${typeKey}` : '#/settings/content-types',
      };
    }
    if (segs.length > 2) {
      return { view: 'settings', sub: 'invalid', rawHash: hash };
    }
    if (sub === 'seo') {
      return { view: 'settings', sub: 'seo', rawHash: '#/settings/seo', redirectHash: '#/seo' };
    }
    if (sub === 'reading') {
      return { view: 'studio', sub: 'reading', studioPanel: 'reading', rawHash: '#/settings/reading', redirectHash: '#/studio/reading' };
    }
    if (sub === 'security') {
      return { view: 'settings', sub: 'general', tab: 'security', rawHash: '#/settings/security', redirectHash: '#/settings/general?tab=security' };
    }
    if (sub === 'mcp' || sub === 'api-mcp') {
      return { view: 'settings', sub: 'api', rawHash: `#/settings/${sub}`, redirectHash: '#/settings/api' };
    }
    const validSettingsSubs = new Set([
      'general', 'permalinks', 'multilingual', 'smtp', 'api', 'commerce',
    ]);
    if (!validSettingsSubs.has(sub)) {
      return { view: 'settings', sub: 'invalid', rawHash: hash };
    }
    const rawTab = sub === 'general' || sub === 'permalinks' ? params.get('tab')?.trim() : undefined;
    if (sub === 'general' && rawTab === 'public') {
      return { view: 'settings', sub: 'general', rawHash: '#/settings/general?tab=public', redirectHash: '#/settings/general' };
    }
    const tab = sub === 'general'
      ? (rawTab === 'general' || rawTab === 'security' ? rawTab : undefined)
      : sub === 'permalinks'
        ? (rawTab === 'posts' || rawTab === 'cpts' || rawTab === 'taxonomies' || rawTab === 'ecommerce' ? rawTab : undefined)
        : undefined;
    return {
      view: 'settings',
      sub,
      typeKey: undefined,
      ...(tab ? { tab } : {}),
      rawHash: tab ? `#/settings/${sub}?tab=${tab}` : `#/settings/${sub}`,
    };
  }

  return { view: 'dashboard', sub: 'dashboard', rawHash: '#/dashboard' };
}

export function isRouteAllowed(route: ParsedRoute, role: Role): boolean {
  if (route.view === 'patterns' && route.sub === 'invalid') return false;
  if (route.view === 'taxonomy' && route.taxonomyMode === 'invalid') return false;
  if (route.view === 'content-structure' && route.sub === 'invalid') return false;
  if (route.view === 'options-page' && route.sub === 'invalid') return false;
  if (route.view === 'plugin-page' && route.sub === 'invalid') return false;
  if (route.view === 'commerce' && route.sub === 'invalid') return false;
  if (route.view === 'studio' && (route.sub === 'invalid' || role !== 'admin')) return false;
  if (route.view === 'studio-entry') {
    if (route.typeKey === 'pattern' && role !== 'admin') return false;
    return route.sub === 'entry'
      && !!route.typeKey
      && route.typeKey !== 'section'
      && /^[a-z][a-z0-9_]{0,63}$/.test(route.typeKey)
      && Number.isSafeInteger(route.entryId)
      && (route.entryId ?? 0) > 0;
  }
  if (role === 'admin') return true;
  if (route.view === 'commerce' && (route.sub === 'attributes' || route.sub === 'customers' || route.sub === 'discounts' || route.sub === 'reviews' || route.sub === 'settings')) {
    return false;
  }
  if (route.view === 'patterns') return false;
  // Editors may list, create (guarded by `editor_can_create_terms`), and edit terms.
  if (route.view === 'taxonomy' && !['list', 'new', 'edit'].includes(route.taxonomyMode ?? '')) return false;
  if (
    route.view === 'contact' ||
    route.view === 'themes' ||
    route.view === 'plugins' ||
    route.view === 'users' ||
    route.view === 'oauth-authorize' ||
    route.view === 'tools' ||
    route.view === 'settings' ||
    route.view === 'content-structure'
  ) {
    return false;
  }
  return true;
}

export function parseAdminView(hash: string, pathname: string = '/admin/'): AdminView {
  return parseAdminRoute(hash, pathname).view;
}

export function isViewAllowed(view: AdminView, role: Role): boolean {
  if (role === 'admin') return true;
  return !['contact', 'themes', 'plugins', 'users', 'oauth-authorize', 'tools', 'settings', 'content-structure', 'patterns', 'studio'].includes(view);
}

let lastStudioReturnHash: string | null = null;

export function isStudioReturnOriginRoute(route: ParsedRoute): boolean {
  return (
    route.view !== 'studio' &&
    route.view !== 'studio-entry' &&
    route.view !== 'forgot-password' &&
    route.view !== 'reset-password' &&
    route.view !== 'oauth-authorize' &&
    route.sub !== 'invalid' &&
    route.taxonomyMode !== 'invalid' &&
    !route.redirectHash &&
    !route.isLegacyContentRedirect
  );
}

export function recordStudioOriginRoute(route: ParsedRoute): void {
  if (isStudioReturnOriginRoute(route)) {
    lastStudioReturnHash = route.rawHash;
  }
}

export function getStudioMode1ReturnHash(fallback = '#/appearance/themes'): string {
  return lastStudioReturnHash ?? fallback;
}

export function resetStudioMode1ReturnHashForTests(): void {
  lastStudioReturnHash = null;
}

export function isPlainLeftClick(event: {
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  button: number;
}): boolean {
  return !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey && event.button === 0;
}
