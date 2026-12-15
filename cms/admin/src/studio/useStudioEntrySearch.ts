import { useEffect, useState } from 'react';
import { listContentTypes, queryContentEntryTable } from '../api/content.ts';
import type { EntryTableRow } from '../features/content/types.ts';

/** Bounded, cancellable server search for the link picker, including custom types. */
export function useStudioEntrySearch(open: boolean, search: string, locale?: string | null, pagesAndPostsOnly = false) {
  const [attempt, setAttempt] = useState(0);
  const [entries, setEntries] = useState<EntryTableRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    setEntries([]);
    setError('');
    setLoading(open);
    if (!open) return;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      const sources = pagesAndPostsOnly ? Promise.resolve(['page', 'post']) :
        listContentTypes().then(types => types.map(type => type.descriptor.key).filter(key => key !== 'pattern' && key !== 'section'));
      void sources.then(async keys => {
        const results: EntryTableRow[] = [];
        // Limit concurrency; each type query searches its entire eligible collection.
        for (let i = 0; i < keys.length; i += 4) {
          if (controller.signal.aborted) return;
          const batch = await Promise.allSettled(keys.slice(i, i + 4).map(key =>
            queryContentEntryTable(key, { q: search.trim() || undefined, status: 'published', limit: 25,
              locale: locale ?? undefined }, controller.signal)));
          if (controller.signal.aborted) return;
          for (const result of batch) {
            if (result.status === 'fulfilled') results.push(...result.value.items);
            else setError(String(result.reason));
          }
        }
        if (!controller.signal.aborted) setEntries(results);
      }).catch(cause => { if (!controller.signal.aborted) { setEntries([]); setError(String(cause)); } })
        .finally(() => { if (!controller.signal.aborted) setLoading(false); });
    }, 250);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [open, search, locale, attempt, pagesAndPostsOnly]);
  return { entries, loading, error, retry: () => setAttempt(n => n + 1) };
}
