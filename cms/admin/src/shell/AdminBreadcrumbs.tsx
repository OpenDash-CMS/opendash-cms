import React from 'react';
import type { PluginAdminPageItem } from '../api/plugins.ts';
import type { AuthUser } from '../types.ts';
import {
  getAdminSubLabel,
  type OptionsPageMenuItem,
  type ParentMenuItem,
  type SubMenuItem,
} from './AdminShellMenu.tsx';
import { isPlainLeftClick, type ParsedRoute } from './router.ts';

export interface BreadcrumbSegment {
  label: string;
  hash?: string;
}

export function buildBreadcrumbSegments({
  pageTitle,
  activeGroupLabel,
  activeParent,
  __,
}: {
  pageTitle: string;
  activeGroupLabel?: string | null;
  activeParent?: Pick<ParentMenuItem, 'label' | 'hash'>;
  __: (s: string) => string;
}): BreadcrumbSegment[] {
  const raw: BreadcrumbSegment[] = [{ label: __("Administration"), hash: '#/dashboard' }];
  if (activeGroupLabel) raw.push({ label: activeGroupLabel });
  if (activeParent?.label) raw.push({ label: activeParent.label, hash: activeParent.hash });
  if (pageTitle && pageTitle !== activeParent?.label) raw.push({ label: pageTitle });
  const deduped = raw.filter((seg, idx) => idx === 0 || seg.label !== raw[idx - 1].label);
  return deduped.map((seg, idx) => (idx === deduped.length - 1 ? { label: seg.label } : seg));
}

export function resolveShellHeaderMeta({
  route,
  routeForbidden,
  user,
  activeParent,
  activeChild,
  activeOptionsPageMeta,
  activePluginPage,
  activeGroupLabel,
  __,
  _x,
}: {
  route: ParsedRoute;
  routeForbidden: boolean;
  user: AuthUser | null;
  activeParent?: Pick<ParentMenuItem, 'label' | 'hash'>;
  activeChild?: Pick<SubMenuItem, 'label' | 'hash'>;
  activeOptionsPageMeta?: OptionsPageMenuItem | null;
  activePluginPage?: PluginAdminPageItem | null;
  activeGroupLabel?: string | null;
  __: (s: string) => string;
  _x: (s: string, ctx: string) => string;
}): { pageTitle: string; documentSection: string; segments: BreadcrumbSegment[] } {
  let pageTitle: string;
  if (routeForbidden) {
    pageTitle = __("403 Access denied");
  } else if (route.view === 'media') {
    pageTitle = route.sub === 'upload' ? __("Upload media") : __("Media library");
  } else if (route.view === 'plugins' && route.sub === 'code') {
    pageTitle = getAdminSubLabel('code', __, _x) ?? __("Plugin code editor");
  } else if (route.view === 'options-page') {
    pageTitle =
      activeOptionsPageMeta?.menu_label ??
      activeChild?.label ??
      activeParent?.label ??
      getAdminSubLabel(route.sub, __, _x) ??
      _x("Dashboard", "shell.dashboard");
  } else if (route.view === 'plugin-page') {
    pageTitle =
      activePluginPage?.menu_label ??
      activeChild?.label ??
      activeParent?.label ??
      getAdminSubLabel(route.sub, __, _x) ??
      _x("Dashboard", "shell.dashboard");
  } else if (route.view === 'settings' && route.sub === 'invalid') {
    pageTitle = __("Settings page not found");
  } else {
    pageTitle =
      activeChild?.label ??
      (route.sub === 'edit'
        ? `${activeParent?.label ?? ''} · ${_x("Edit", "shell.edit")} #${route.entryId ?? ''}`
        : getAdminSubLabel(route.sub, __, _x)) ??
      activeParent?.label ??
      _x("Dashboard", "shell.dashboard");
  }
  const documentSection = user ? pageTitle : __("Admin sign in");
  const segments = buildBreadcrumbSegments({ pageTitle, activeGroupLabel, activeParent, __ });
  return { pageTitle, documentSection, segments };
}

export const AdminBreadcrumbs: React.FC<{
  segments: BreadcrumbSegment[];
  onNavigateHash: (hash: string) => void;
  ariaLabel: string;
}> = ({ segments, onNavigateHash, ariaLabel }) => (
  <nav aria-label={ariaLabel} data-testid="breadcrumb" className="text-[11px] font-medium leading-4 text-zinc-500">
    <ol className="m-0 flex list-none flex-wrap items-center gap-x-0.5 p-0">
      {segments.map(({ label: segLabel, hash: segHash }, idx) => {
        const isLast = idx === segments.length - 1;
        return (
          <li key={`${idx}-${segLabel}`} className="inline-flex items-center">
            {idx > 0 && (
              <span aria-hidden="true" className="text-zinc-400">
                {' / '}
              </span>
            )}
            {!isLast && segHash ? (
              <a
                href={segHash}
                onClick={event => {
                  if (isPlainLeftClick(event)) {
                    event.preventDefault();
                    onNavigateHash(segHash);
                  }
                }}
                className="rounded text-zinc-500 no-underline transition-colors hover:text-zinc-900 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {segLabel}
              </a>
            ) : (
              <span aria-current={isLast ? 'page' : undefined} className={isLast ? 'text-zinc-700' : undefined}>
                {segLabel}
              </span>
            )}
          </li>
        );
      })}
    </ol>
  </nav>
);
