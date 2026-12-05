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
  const cptEntries = Object.entries(counts.cpt_counts ?? {});
  const hasQuickCounters = counts.recent_contact_count != null || counts.recent_404_count != null;
  return (
    <div className="space-y-4">
      <nav className="flex flex-wrap gap-2.5" aria-label={__('Quick actions')}>
        <a href="#/posts/new" className="inline-flex h-9 items-center justify-center rounded-md bg-od-accent px-3.5 text-sm font-medium text-white shadow-2xs transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__('New post')}</a>
        <a href="#/pages/new" className="inline-flex h-9 items-center justify-center rounded-md border border-zinc-300 bg-white px-3.5 text-sm font-medium text-zinc-800 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__('New page')}</a>
        <a href="#/studio" className="inline-flex h-9 items-center justify-center rounded-md border border-zinc-300 bg-white px-3.5 text-sm font-medium text-zinc-800 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__('Open Studio')}</a>
      </nav>
      {cptEntries.length > 0 && (
        <div className="grid gap-3 sm:grid-cols-2">
          {cptEntries.map(([key, value]) => (
            <a
              className="rounded-xl border border-zinc-200 bg-white p-4 transition-colors hover:border-zinc-300 hover:bg-zinc-50/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              key={key}
              href={`#/cpt/${encodeURIComponent(key)}`}
            >
              <p className="text-sm font-semibold text-zinc-950">{key}</p>
              <p className="mt-1 text-xs text-zinc-500">
                {__('Draft')}: {value.draft} · {__('Published')}: {value.published}
              </p>
            </a>
          ))}
        </div>
      )}
      <DashboardActivityCard
        isAdmin={isAdmin}
        retryVersion={retryVersion}
        onApiError={onApiError}
      />
      {hasQuickCounters && (
        <div className="flex flex-wrap gap-2.5">
          {counts.recent_contact_count != null && (
            <a href="#/contact/inbox" className="inline-flex items-center gap-2 rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs font-medium text-zinc-700 transition-colors hover:border-zinc-300 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">
              {__('Unread contact messages')}: <span className="font-semibold tabular-nums text-zinc-950">{counts.recent_contact_count}</span>
            </a>
          )}
          {counts.recent_404_count != null && (
            <a href="#/tools/404-log" className="inline-flex items-center gap-2 rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs font-medium text-zinc-700 transition-colors hover:border-zinc-300 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">
              {__('404 pages (7 days)')}: <span className="font-semibold tabular-nums text-zinc-950">{counts.recent_404_count}</span>
            </a>
          )}
        </div>
      )}
    </div>
  );
}
