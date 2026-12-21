import React, { useState } from 'react';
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

type PackageFilterTab = 'all' | 'theme' | 'plugin';

interface PackageUpdatesListProps {
  packages: PackageUpdateItemDto[];
  preferences: React.ReactNode;
  fresh: boolean;
  canSave: boolean;
  safeMode: boolean;
  updatesDisabled: boolean;
  busy: boolean;
  onRequestApply: (item: PackageUpdateItemDto) => void;
  onRequestRollback: (item: PackageUpdateItemDto) => void;
  onToggleAutoUpdate: (item: PackageUpdateItemDto, enabled: boolean) => void;
}

export const PackageUpdatesList: React.FC<PackageUpdatesListProps> = ({
  packages,
  preferences,
  fresh,
  canSave,
  safeMode,
  updatesDisabled,
  busy,
  onRequestApply,
  onRequestRollback,
  onToggleAutoUpdate,
}) => {
  const { __ } = useI18n();
  const [filter, setFilter] = useState<PackageFilterTab>('all');

  const due = packages
    .filter((p) => p.update_available && !p.managed_by_core)
    .sort(
      (a, b) =>
        Number(b.security_advisory) - Number(a.security_advisory) ||
        a.name.localeCompare(b.name) ||
        a.package_id.localeCompare(b.package_id),
    );
  const visible = due.filter((p) => filter === 'all' || filter === p.kind);
  const rest = packages.filter((p) => !due.includes(p));
  const current = rest.filter(
    (p) =>
      fresh &&
      !p.managed_by_core &&
      p.compatible_with_cms &&
      !!p.installed_version &&
      p.latest_version === p.installed_version &&
      /^\d+\.\d+\.\d+$/.test(p.installed_version),
  );
  const other = rest.filter((p) => !current.includes(p));
  const rollback = packages.filter((p) => p.rollback_available && !p.managed_by_core);
  const automatic = packages.filter((p) => !p.managed_by_core);
  const tabs: { id: PackageFilterTab; label: string; badge: number }[] = [
    { id: 'all', label: __('All'), badge: due.length },
    { id: 'theme', label: __('Themes'), badge: due.filter((p) => p.kind === 'theme').length },
    { id: 'plugin', label: __('Plugins'), badge: due.filter((p) => p.kind === 'plugin').length },
  ];
  const key = (p: PackageUpdateItemDto) => p.kind + '-' + p.package_id;
  function identity(p: PackageUpdateItemDto) {
    return (
      <div className="min-w-0 flex-1 break-words">
        <div className="flex flex-wrap items-center gap-2">
          <strong>{p.name}</strong>
          {p.update_available && p.security_advisory && <AdminBadge tone="danger">{__('Security')}</AdminBadge>}
          {p.local_modified && <AdminBadge tone="warning">{__('Modified on disk')}</AdminBadge>}
        </div>
        <span className="text-xs text-zinc-600">
          {p.kind === 'theme' ? __('Theme') : __('Plugin')} · {p.is_active ? __('Active') : __('Inactive')}
        </span>
      </div>
    );
  }
  const row = 'flex flex-col gap-3 border-t border-zinc-100 py-4 sm:flex-row sm:items-center sm:justify-between';
  return (
    <AdminSubPanel as="section" className="space-y-4 text-sm" data-testid="updates-packages-section">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold">{__('Installed themes & plugins')}</h2>
          <p className="text-xs text-zinc-600">{__('Only items installed on this site are shown.')}</p>
        </div>
        {!!due.length && (
          <AdminTabs
            tabs={tabs}
            activeId={filter}
            onChange={setFilter}
            ariaLabel={__('Filter installed packages')}
            testId="updates-packages-filter-tabs"
            wrap
          />
        )}
      </div>
      {!packages.length ? (
        <AdminEmptyState>{__('No installed packages to display.')}</AdminEmptyState>
      ) : (
        !visible.length && (
          <p>
            {due.length
              ? __('No updates match this filter.')
              : current.length === packages.length
                ? __('All up to date')
                : __('No verified updates to show.')}
          </p>
        )
      )}
      <div data-testid="updates-packages-list">
        {visible.map((p) => (
          <div key={key(p)} data-testid={'update-package-row-' + key(p)} className={row}>
            <div className="min-w-0 flex-1">
              {identity(p)}
              {p.dev_overlay_active && <p>{__('Development mode')}</p>}
              {!p.compatible_with_cms && (
                <p>{__('Requires OpenDash >= {{ver}}', { ver: p.min_cms_version ?? '—' })}</p>
              )}
              {(p.changelog_summary || p.release_url) && (
                <details className="mt-2 text-xs text-zinc-600">
                  <summary className="cursor-pointer">{__('Release notes')}</summary>
                  <p className="break-words">{p.changelog_summary}</p>
                  {p.release_url && (
                    <a href={p.release_url} target="_blank" rel="noopener noreferrer">
                      {__('View release')}
                    </a>
                  )}
                </details>
              )}
            </div>
            <div className="break-all font-mono text-xs">
              <span className="sm:sr-only">{__('Installed')} </span>
              {p.installed_version} → <span className="sm:sr-only">{__('Latest')} </span>
              {p.latest_version}
            </div>
            {fresh && (
              <AdminButton
                size="sm"
                disabled={!p.compatible_with_cms || p.dev_overlay_active || safeMode || updatesDisabled || busy}
                onClick={() => onRequestApply(p)}
                data-testid={'update-apply-btn-' + key(p)}
              >
                {__('Update')}
              </AdminButton>
            )}
          </div>
        ))}
      </div>
      {!!current.length && (
        <details>
          <summary className="cursor-pointer font-medium">
            {__('Up to date')} ({current.length})
          </summary>
          {current.map((p) => (
            <div key={key(p)} className={row}>
              {identity(p)}
              <span>{p.installed_version}</span>
            </div>
          ))}
        </details>
      )}
      {other.map((p) => (
        <div key={key(p)} className={row}>
          {identity(p)}
          <span>{p.installed_version || __('Unknown')}</span>
          <AdminBadge>
            {p.managed_by_core
              ? __('Managed by Core')
              : !p.latest_version
                ? __('No official release metadata')
                : !fresh
                  ? __('Unknown')
                  : !p.compatible_with_cms
                    ? __('Incompatible')
                    : p.installed_version &&
                        /^\d+\.\d+\.\d+$/.test(p.installed_version) &&
                        p.latest_version !== p.installed_version
                      ? __('Newer local version')
                      : __('Unknown')}
          </AdminBadge>
        </div>
      ))}
      <details data-testid="update-preferences" className="border-t border-zinc-200 pt-4">
        <summary className="cursor-pointer font-semibold">{__('Update preferences')}</summary>
        {preferences}
        {automatic.map((p) => (
          <label key={key(p)} className="flex flex-wrap items-center gap-3 py-2">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              data-testid={'update-auto-checkbox-' + key(p)}
              checked={p.auto_update_enabled}
              disabled={safeMode || busy || !canSave || p.dev_overlay_active}
              onChange={(e) => onToggleAutoUpdate(p, e.target.checked)}
            />
            {p.name} · {p.kind === 'theme' ? __('Theme') : __('Plugin')}
          </label>
        ))}
      </details>
      {!!rollback.length && (
        <details className="border-t border-zinc-200 pt-4" data-testid="rollback-options">
          <summary className="cursor-pointer font-semibold">{__('Rollback options')}</summary>
          {rollback.map((p) => (
            <div key={key(p)} className={row}>
              {identity(p)}
              <AdminButton
                variant="secondary"
                disabled={safeMode || p.dev_overlay_active || busy}
                data-testid={'update-rollback-btn-' + key(p)}
                onClick={() => onRequestRollback(p)}
              >
                {__('Roll back to v{{ver}}', { ver: p.rollback_version ?? '—' })}
              </AdminButton>
            </div>
          ))}
        </details>
      )}
    </AdminSubPanel>
  );
};
