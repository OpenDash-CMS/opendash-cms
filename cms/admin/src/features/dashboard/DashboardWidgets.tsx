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
      <nav className="flex flex-wrap gap-3" aria-label={__('Quick actions')}>
        <a href="#/posts/new">{__('New post')}</a>
        <a href="#/pages/new">{__('New page')}</a>
        <a href="#/studio">{__('Open Studio')}</a>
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
          <a href="#/contact/inbox">
            {__('Unread contact messages')}: {counts.recent_contact_count}
          </a>
        )}
        {counts.recent_404_count != null && (
          <a href="#/tools/404-log">
            {__('404 pages (7 days)')}: {counts.recent_404_count}
          </a>
        )}
      </div>
    </div>
  );
}
