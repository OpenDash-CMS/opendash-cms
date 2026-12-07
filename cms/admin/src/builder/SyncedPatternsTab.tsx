import { useEffect, useState } from 'react';
import { listPatterns, type PatternRecord } from '../api/patterns.ts';
import { AdminAlert, AdminButton, AdminEmptyState } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import { StudioBlockWireframe } from '../studio/StudioBlockWireframe.tsx';

export function SyncedPatternsTab({ query, canInsert, onInsert, onApiError }: {
  query: string; canInsert: boolean; onInsert: (id: number, title: string) => boolean;
  onApiError: (error: unknown, fallback: string) => void;
}) {
  const [items, setItems] = useState<PatternRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    void listPatterns()
      .then(result => { if (active) setItems(result.items); })
      .catch(error => {
        if (active) {
          setFailed(true);
          onApiError(error, __('Could not load synced patterns.'));
        }
      })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);

  if (loading) return <p role="status" className="text-xs text-zinc-500">{__('Loading patterns…')}</p>;
  if (failed) return <AdminAlert tone="error">{__('Could not load synced patterns.')}</AdminAlert>;

  const filtered = items.filter(item => item.title.toLocaleLowerCase().includes(query.toLocaleLowerCase()));

  return (
    <div className="space-y-3">
      <p className="text-sm text-zinc-600">
        {canInsert ? __('Changes to a synced pattern appear everywhere it is used.') : __('Synced patterns can be inserted into content entries.')}
      </p>
      {filtered.length > 0 ? (
        <div className="grid gap-3 md:grid-cols-2" data-testid="synced-pattern-grid">
          {filtered.map(item => (
            <article key={item.id} className="space-y-3 rounded-xl border border-zinc-200 bg-white p-3.5">
              <StudioBlockWireframe kind={item.slug} />
              <h3 className="text-sm font-semibold text-zinc-950">{metadataLabel(item, 'title', item.title)}</h3>
              <AdminButton
                variant="primary"
                size="sm"
                disabled={!canInsert}
                onClick={() => onInsert(item.id, item.title)}
              >
                {__('Insert synced pattern')}
              </AdminButton>
            </article>
          ))}
        </div>
      ) : (
        <AdminEmptyState>{__('No synced patterns yet.')}</AdminEmptyState>
      )}
    </div>
  );
}
