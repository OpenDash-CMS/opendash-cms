import React from 'react';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { DashboardCounts } from '../../api/dashboard.ts';
import { AdminBadge, AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { singleEditHashForEntry } from '../editor/singleEditHelpers.ts';

interface DashboardRecentEntriesCardProps {
  entries: DashboardCounts['recent_entries'];
  cptTypes: OwnedContentTypeWithSettings[];
}

function resolveTypeLabel(
  key: string,
  cptTypes: OwnedContentTypeWithSettings[],
  __: (msgid: string) => string,
): string {
  if (key === 'post') return __('Post');
  if (key === 'page') return __('Page');
  const match = cptTypes.find((ct) => ct.descriptor.key === key);
  if (!match) return key;
  return match.descriptor.settings?.menu_name?.trim() || metadataLabel(match.descriptor, 'label', match.descriptor.label);
}

export const DashboardRecentEntriesCard: React.FC<DashboardRecentEntriesCardProps> = ({ entries, cptTypes }) => {
  const { __ } = useI18n();
  const visible = entries.slice(0, 8);

  return (
    <section
      className="min-w-0 rounded-xl border border-zinc-200 bg-white p-4"
      aria-labelledby="dashboard-recent-entries-heading"
      data-testid="dashboard-recent-entries"
    >
      <div className="pb-3">
        <h3 id="dashboard-recent-entries-heading" className="text-sm font-semibold text-zinc-950">
          {__('Recent drafts & edits')}
        </h3>
        <p className="text-xs text-zinc-500">
          {__('Latest modified posts, pages, and custom content entries.')}
        </p>
      </div>

      {visible.length === 0 ? (
        <AdminEmptyState className="py-6">
          {__('No entries yet. Create a draft from Quick Draft or the actions above.')}
        </AdminEmptyState>
      ) : (
        <ul className="m-0 list-none divide-y divide-zinc-100 p-0">
          {visible.map((entry) => {
            const href = singleEditHashForEntry(entry.content_type_key, entry.id);
            const typeLabel = resolveTypeLabel(entry.content_type_key, cptTypes, __);
            return (
              <li
                key={`${entry.content_type_key}-${entry.id}`}
                data-testid="dashboard-recent-entry-row"
                className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-xs"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <a
                    href={href}
                    className="block truncate font-medium text-zinc-900 underline decoration-zinc-300 underline-offset-2 hover:text-od-accent hover:decoration-od-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                  >
                    {entry.title.trim() || __('(Untitled)')}
                  </a>
                  <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-zinc-500">
                    <span>{typeLabel}</span>
                    <AdminBadge tone={entry.publication_status === 'published' ? 'success' : 'neutral'}>
                      {enumLabel(entry.publication_status)}
                    </AdminBadge>
                    {entry.locale && <AdminBadge tone="neutral">{entry.locale}</AdminBadge>}
                  </div>
                </div>
                <time dateTime={entry.updated_at} className="shrink-0 text-[11px] text-zinc-500">
                  {formatSiteDateTime(entry.updated_at)}
                </time>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
};
