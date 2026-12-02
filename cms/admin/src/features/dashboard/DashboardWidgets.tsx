import type { DashboardCounts } from '../../api/dashboard.ts';
import { useI18n } from '../../i18n/index.tsx';
import { DashboardActivityCard } from './DashboardActivityCard.tsx';

interface DashboardWidgetsProps {
  counts: DashboardCounts;
  isAdmin: boolean;
  retryVersion: number;
  onApiError: (error: unknown, fallback: string) => void;
}

export function DashboardWidgets({
  counts,
  isAdmin,
  retryVersion,
  onApiError,
}: DashboardWidgetsProps) {
  const { __ } = useI18n();
  return (
    <div className="space-y-4">
      <nav className="flex flex-wrap gap-2.5" aria-label={__('Quick actions')}>
        <a href="#/posts/new" className="inline-flex items-center rounded-lg bg-od-accent px-3.5 py-2 text-sm font-medium text-white shadow-2xs transition-colors hover:bg-od-accent-hover">{__('New post')}</a>
        <a href="#/pages/new" className="inline-flex items-center rounded-lg border border-zinc-300 bg-white px-3.5 py-2 text-sm font-medium text-zinc-800 shadow-2xs transition-colors hover:bg-zinc-50">{__('New page')}</a>
        <a href="#/studio" className="inline-flex items-center rounded-lg border border-zinc-300 bg-white px-3.5 py-2 text-sm font-medium text-zinc-800 shadow-2xs transition-colors hover:bg-zinc-50">{__('Open Studio')}</a>
      </nav>
      <div className="grid gap-3 sm:grid-cols-2">
        {Object.entries(counts.cpt_counts ?? {}).map(([key, value]) => (
          <a className="rounded-xl border p-4" key={key} href={`#/cpt/${encodeURIComponent(key)}`}>
            <strong>{key}</strong>
            <p>
              {__('Draft')}: {value.draft} · {__('Published')}: {value.published}
            </p>
          </a>
        ))}
      </div>
      <DashboardActivityCard
        isAdmin={isAdmin}
        retryVersion={retryVersion}
        onApiError={onApiError}
      />
      <div className="flex flex-wrap gap-3">
        {counts.recent_contact_count != null && (
          <a href="#/contact/inbox" className="inline-flex items-center gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm font-medium text-zinc-700 transition-colors hover:bg-zinc-100">
            {__('Unread contact messages')}: <span className="font-semibold text-zinc-950">{counts.recent_contact_count}</span>
          </a>
        )}
        {counts.recent_404_count != null && (
          <a href="#/tools/404-log" className="inline-flex items-center gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm font-medium text-zinc-700 transition-colors hover:bg-zinc-100">
            {__('404 pages (7 days)')}: <span className="font-semibold text-zinc-950">{counts.recent_404_count}</span>
          </a>
        )}
      </div>
    </div>
  );
}
