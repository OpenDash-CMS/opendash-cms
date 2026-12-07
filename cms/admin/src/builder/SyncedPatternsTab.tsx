import { metadataLabel } from '../i18n/metadata.ts';
import { useEffect, useState } from 'react';
import { listPatterns, type PatternRecord } from '../api/patterns.ts';
import { StudioBlockWireframe } from '../studio/StudioBlockWireframe.tsx';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
export function SyncedPatternsTab({ query, canInsert, onInsert, onApiError }: {
  query: string; canInsert: boolean; onInsert: (id: number, title: string) => boolean;
  onApiError: (error: unknown, fallback: string) => void;
}) {
  const [items, setItems] = useState<PatternRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    void listPatterns().then(result => { if (active) setItems(result.items); })
      .catch(error => { if (active) { setFailed(true); onApiError(error, __('Could not load synced patterns.')); } })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);
  if (loading) return <p role="status">{__('Loading patterns…')}</p>;
  if (failed) return <p role="alert">{__('Could not load synced patterns.')}</p>;
  return <div className="space-y-3">
    <p className="text-sm text-zinc-600">{canInsert ? __('Changes to a synced pattern appear everywhere it is used.') : __('Synced patterns can be inserted into content entries.')}</p>
    <div className="grid gap-3 md:grid-cols-2" data-testid="synced-pattern-grid">
      {items.filter(item => item.title.toLocaleLowerCase().includes(query.toLocaleLowerCase())).map(item => <article key={item.id} className="space-y-3 rounded-lg border p-3">
        <StudioBlockWireframe kind={item.slug} /><h3 className="font-semibold">{metadataLabel(item, 'title', item.title)}</h3>
        <AdminButton variant="primary" size="sm" disabled={!canInsert} onClick={() => onInsert(item.id, item.title)}>{__('Insert synced pattern')}</AdminButton>
      </article>)}
    </div>
    {!items.length && <p>{__('No synced patterns yet.')}</p>}
  </div>;
}
