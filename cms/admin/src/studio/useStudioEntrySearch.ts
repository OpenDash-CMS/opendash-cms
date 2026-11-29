import { useEffect, useState } from 'react';
import { listContentTypes, queryContentEntryTable } from '../api/content.ts';
import type { EntryTableRow } from '../features/content/types.ts';

/** Bounded, cancellable server search for the link picker, including custom types. */
export function useStudioEntrySearch(open: boolean, search: string) {
  const [entries, setEntries] = useState<EntryTableRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      setLoading(true); setError('');
      void listContentTypes().then(async types => {
        const keys = types.map(type => type.descriptor.key).filter(key => key !== 'pattern' && key !== 'section');
        const results: EntryTableRow[] = [];
        // Limit concurrency; each type query searches its entire eligible collection.
        for (let i = 0; i < keys.length; i += 4) {
          if (controller.signal.aborted) return;
          const batch = await Promise.all(keys.slice(i, i + 4).map(key => queryContentEntryTable(key, { q: search.trim() || undefined, status: 'published', limit: 25 }, controller.signal)));
          results.push(...batch.flatMap(page => page.items));
        }
        if (!controller.signal.aborted) setEntries(results);
      }).catch(cause => { if (!controller.signal.aborted) { setEntries([]); setError(String(cause)); } })
        .finally(() => { if (!controller.signal.aborted) setLoading(false); });
    }, 250);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [open, search]);
  return { entries, loading, error };
}
