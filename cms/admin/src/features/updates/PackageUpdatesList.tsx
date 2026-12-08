import React, { useMemo, useState } from 'react';
import type { PackageUpdateItemDto } from '../../api/updates.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

type PackageFilterTab = 'all' | 'updates' | 'theme' | 'plugin';

interface PackageUpdatesListProps {
  packages: PackageUpdateItemDto[];
  safeMode: boolean;
  updatesDisabled: boolean;
  busy: boolean;
  onRequestApply: (item: PackageUpdateItemDto) => void;
  onRequestRollback: (item: PackageUpdateItemDto) => void;
  onToggleAutoUpdate: (item: PackageUpdateItemDto, enabled: boolean) => void;
}

export const PackageUpdatesList: React.FC<PackageUpdatesListProps> = ({
  packages,
  safeMode,
  updatesDisabled,
  busy,
  onRequestApply,
  onRequestRollback,
  onToggleAutoUpdate,
}) => {
  const { __ } = useI18n();
  const [filter, setFilter] = useState<PackageFilterTab>('all');

  const tabs: { id: PackageFilterTab; label: string; badge?: number }[] = [
    { id: 'all', label: __('All packages'), badge: packages.length },
    {
      id: 'updates',
      label: __('Updates available'),
      badge: packages.filter((p) => p.update_available && !p.managed_by_core).length,
    },
    { id: 'theme', label: __('Themes') },
    { id: 'plugin', label: __('Plugins') },
  ];

  const visible = useMemo(() => {
    return packages.filter((item) => {
      if (filter === 'updates') return item.update_available && !item.managed_by_core;
      if (filter === 'theme') return item.kind === 'theme';
      if (filter === 'plugin') return item.kind === 'plugin';
      return true;
    });
  }, [packages, filter]);

  return (
    <AdminSubPanel
      as="section"
      className="space-y-3"
      aria-labelledby="updates-packages-heading"
      data-testid="updates-packages-section"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 id="updates-packages-heading" className="text-base font-semibold text-zinc-950">
            {__('Official themes & plugins')}
          </h3>
          <p className="text-xs text-zinc-600">
            {__('All downloads come strictly from the verified Official OpenDash registry with atomic swap and 1-click rollback.')}
          </p>
        </div>
      </div>

      <AdminTabs
        tabs={tabs}
        activeId={filter}
        onChange={setFilter}
        ariaLabel={__('Filter official packages')}
        testId="updates-packages-filter-tabs"
        wrap
      />

      {visible.length === 0 ? (
        <AdminEmptyState>{__('No official packages match this filter.')}</AdminEmptyState>
      ) : (
        <ul className="space-y-3 pl-0 list-none" data-testid="updates-packages-list">
          {visible.map((item) => {
            const displayName = item.name;
            const kindLabel = item.kind === 'theme' ? __('Theme') : __('Plugin');
            const installedVerText = item.installed_version
              ? __('Installed: v{{ver}}', { ver: item.installed_version })
              : __('Not installed');
            const latestVerText = item.latest_version
              ? __('Official: v{{ver}}', { ver: item.latest_version })
              : __('No official release metadata');
            const summaryText = item.changelog_summary;
            const releaseNotesHref = item.release_url;
            const minCmsText = item.min_cms_version
              ? __('Requires OpenDash >= {{ver}}', { ver: item.min_cms_version })
              : '';
            const rollbackLabel = item.rollback_version
              ? __('Roll back to v{{ver}}', { ver: item.rollback_version })
              : __('Roll back');
            const pkgKey = `${item.kind}:${item.package_id}`;
            const canApply = Boolean(
              item.latest_version
                && item.update_available
                && item.compatible_with_cms
                && !item.managed_by_core
                && !item.dev_overlay_active
                && !safeMode
                && !updatesDisabled
                && !busy,
            );
            const canRollback = Boolean(
              item.rollback_available
                && !item.managed_by_core
                && !item.dev_overlay_active
                && !safeMode
                && !busy,
            );
            const autoUpdateDisabled = Boolean(
              item.managed_by_core
                || item.dev_overlay_active
                || !item.installed_version
                || safeMode
                || busy,
            );
            const checkboxId = `updates-auto-${item.kind}-${item.package_id}`;

            return (
              <li
                key={pkgKey}
                className="rounded-xl border border-zinc-200 bg-zinc-50/50 p-4"
                data-testid={`update-package-row-${item.kind}-${item.package_id}`}
              >
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <h4 className="break-words text-sm font-semibold text-zinc-950">
                        {displayName}
                      </h4>
                      <AdminBadge tone="neutral">{kindLabel}</AdminBadge>
                      {item.managed_by_core && (
                        <AdminBadge tone="neutral">{__('Managed by Core')}</AdminBadge>
                      )}
                      {item.dev_overlay_active && (
                        <AdminBadge tone="warning">{__('DEV MODE')}</AdminBadge>
                      )}
                      {item.security_advisory && (
                        <AdminBadge tone="danger">{__('Security advisory')}</AdminBadge>
                      )}
                      {item.update_available && !item.managed_by_core && (
                        <AdminBadge tone="warning">{__('Update available')}</AdminBadge>
                      )}
                      {item.local_modified && (
                        <AdminBadge tone="danger">{__('Modified on disk')}</AdminBadge>
                      )}
                      {!item.compatible_with_cms && (
                        <AdminBadge tone="danger">{__('Requires newer CMS')}</AdminBadge>
                      )}
                      {item.plugin_db_schema_changed && (
                        <AdminBadge tone="warning">{__('DB schema changed')}</AdminBadge>
                      )}
                    </div>
                    <p className="break-all font-mono text-xs text-zinc-500">
                      {item.package_id} · {installedVerText} · {latestVerText}
                    </p>
                    {summaryText && <p className="text-xs text-zinc-700">{summaryText}</p>}
                    {minCmsText && !item.compatible_with_cms && (
                      <p className="text-xs font-medium text-rose-700">{minCmsText}</p>
                    )}
                    {item.modified_files.length > 0 && (
                      <p className="break-all font-mono text-[11px] text-rose-700">
                        {__('Modified:')} {item.modified_files.join(', ')}
                      </p>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    {releaseNotesHref && (
                      <a
                        href={releaseNotesHref}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                      >
                        {__('Changelog')}
                      </a>
                    )}
                    {item.rollback_available && (
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        disabled={!canRollback}
                        onClick={() => onRequestRollback(item)}
                        data-testid={`update-rollback-btn-${item.kind}-${item.package_id}`}
                      >
                        {rollbackLabel}
                      </AdminButton>
                    )}
                    {item.update_available && !item.managed_by_core && (
                      <AdminButton
                        variant="primary"
                        size="sm"
                        disabled={!canApply}
                        onClick={() => onRequestApply(item)}
                        data-testid={`update-apply-btn-${item.kind}-${item.package_id}`}
                      >
                        {item.installed_version ? __('Update now') : __('Install')}
                      </AdminButton>
                    )}
                  </div>
                </div>

                {!item.managed_by_core && item.installed_version && (
                  <div className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-zinc-200/70 pt-2.5">
                    <label htmlFor={checkboxId} className="inline-flex items-center gap-2 text-xs text-zinc-700">
                      <input
                        id={checkboxId}
                        type="checkbox"
                        className={ADMIN_CHECKBOX_CLASS}
                        checked={item.auto_update_enabled}
                        disabled={autoUpdateDisabled}
                        data-testid={`update-auto-checkbox-${item.kind}-${item.package_id}`}
                        onChange={(e) => onToggleAutoUpdate(item, e.target.checked)}
                      />
                      <span>{__('Enable automatic patch/minor updates')}</span>
                    </label>
                    <span className="text-[11px] text-zinc-500">
                      {item.auto_update_eligible
                        ? __('Eligible for background patch/minor auto-update')
                        : __('Manual approval required (local edits or major/dev constraint)')}
                    </span>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </AdminSubPanel>
  );
};
