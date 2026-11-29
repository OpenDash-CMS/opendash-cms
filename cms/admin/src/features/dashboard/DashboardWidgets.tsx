import type { DashboardCounts } from '../../api/dashboard.ts';
import { useI18n } from '../../i18n/index.tsx';
export function DashboardWidgets({ counts }: { counts: DashboardCounts }) {
  const { __ } = useI18n();
  return <div className="space-y-4">
    <nav className="flex flex-wrap gap-3" aria-label={__('Quick actions')}><a href="#/posts/new">{__('New post')}</a><a href="#/pages/new">{__('New page')}</a><a href="#/studio">{__('Open Studio')}</a></nav>
    <div className="grid gap-3 sm:grid-cols-2">{Object.entries(counts.cpt_counts ?? {}).map(([key, value]) => <a className="rounded-xl border p-4" key={key} href={`#/cpt/${encodeURIComponent(key)}`}><strong>{key}</strong><p>{__('Draft')}: {value.draft} · {__('Published')}: {value.published}</p></a>)}</div>
    <section className="rounded-xl border p-4"><h3>{__('Recent entries')}</h3><ul className="divide-y">{(counts.recent_entries ?? []).map(entry => <li key={entry.id} className="flex flex-wrap justify-between gap-2 py-2"><a href={`#/${entry.content_type_key === 'post' ? 'posts' : entry.content_type_key === 'page' ? 'pages' : `cpt/${encodeURIComponent(entry.content_type_key)}`}/${entry.id}/edit`}>{entry.title}</a><span>{entry.locale} · {entry.publication_status}</span></li>)}</ul></section>
    <div className="flex flex-wrap gap-3">{counts.recent_contact_count != null && <a href="#/contact/inbox">{__('Contact submissions (7 days)')}: {counts.recent_contact_count}</a>}{counts.recent_404_count != null && <a href="#/tools/404-log">{__('404 pages (7 days)')}: {counts.recent_404_count}</a>}</div>
  </div>;
}
