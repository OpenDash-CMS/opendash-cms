import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { DashboardCounts } from '../../api/dashboard.ts';
import { formatNumber } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { DashboardActivityCard } from './DashboardActivityCard.tsx';

interface DashboardWidgetsProps {
  counts: DashboardCounts;
  isAdmin: boolean;
  retryVersion: number;
  cptTypes: OwnedContentTypeWithSettings[];
  busy?: boolean;
  onApiError: (error: unknown, fallback: string) => void;
}

export function DashboardWidgets({
  counts,
  isAdmin,
  retryVersion,
  cptTypes,
  busy = false,
  onApiError,
}: DashboardWidgetsProps) {
  const { __ } = useI18n();
  const cptMap = new Map<string, { label: string; draft: number; published: number }>();

  for (const ct of cptTypes) {
    const key = ct.descriptor.key;
    if (key === 'post' || key === 'page' || key === 'section' || key === 'pattern') continue;
    if (ct.descriptor.settings?.show_in_menu === false) continue;
    const label = ct.descriptor.settings?.menu_name?.trim() || metadataLabel(ct.descriptor, 'label', ct.descriptor.label);
    const stat = counts.cpt_counts?.[key] ?? { draft: 0, published: 0 };
    cptMap.set(key, { label, draft: stat.draft, published: stat.published });
  }
  for (const [key, stat] of Object.entries(counts.cpt_counts ?? {})) {
    if (key === 'post' || key === 'page' || key === 'section' || key === 'pattern' || cptMap.has(key)) continue;
    cptMap.set(key, { label: key, draft: stat.draft, published: stat.published });
  }
  const cptItems = Array.from(cptMap.entries());

  return (
    <div className="space-y-5" aria-busy={busy}>
      <nav className="flex flex-wrap gap-2.5" aria-label={__('Quick actions')}>
        <a
          href="#/posts/new"
          className="inline-flex h-9 items-center justify-center rounded-md bg-od-accent px-3.5 text-sm font-medium text-white shadow-2xs transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
        >
          {__('New post')}
        </a>
        <a
          href="#/pages/new"
          className="inline-flex h-9 items-center justify-center rounded-md border border-zinc-300 bg-white px-3.5 text-sm font-medium text-zinc-800 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
        >
          {__('New page')}
        </a>
        {isAdmin && (
          <a
            href="#/studio"
            data-testid="dashboard-open-studio"
            className="inline-flex h-9 items-center justify-center rounded-md border border-zinc-300 bg-white px-3.5 text-sm font-medium text-zinc-800 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Open Studio')}
          </a>
        )}
      </nav>

      {cptItems.length > 0 && (
        <section className="space-y-3" aria-labelledby="dashboard-cpt-heading" data-testid="dashboard-cpt-shortcuts">
          <div>
            <h3 id="dashboard-cpt-heading" className="text-sm font-semibold text-zinc-950">
              {__('Custom content types')}
            </h3>
            <p className="mt-0.5 text-xs text-zinc-500">
              {__('Shortcuts to manage active custom content types.')}
            </p>
          </div>
          <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {cptItems.map(([key, { label, draft, published }]) => (
              <article key={key} className="flex items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-4">
                <div className="min-w-0 space-y-1">
                  <h4 className="truncate text-sm font-semibold text-zinc-950">{label}</h4>
                  <p className="truncate text-xs text-zinc-500">/{key}</p>
                  <p className="flex flex-wrap items-center gap-1.5 text-xs text-zinc-600">
                    <a href={`#/cpt/${encodeURIComponent(key)}?status=draft`} className="hover:text-od-accent hover:underline">
                      {__('Draft')}: {formatNumber(draft)}
                    </a>
                    <span aria-hidden="true">·</span>
                    <a href={`#/cpt/${encodeURIComponent(key)}?status=published`} className="hover:text-od-accent hover:underline">
                      {__('Published')}: {formatNumber(published)}
                    </a>
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <a
                    href={`#/cpt/${encodeURIComponent(key)}`}
                    className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                  >
                    {__('List')}
                  </a>
                  <a
                    href={`#/cpt/${encodeURIComponent(key)}/new`}
                    className="inline-flex h-8 items-center rounded-md bg-od-accent px-2.5 text-xs font-medium text-white transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                  >
                    {__('+ New')}
                  </a>
                </div>
              </article>
            ))}
          </div>
        </section>
      )}

      <DashboardActivityCard isAdmin={isAdmin} retryVersion={retryVersion} onApiError={onApiError} />
    </div>
  );
}
