import { __ } from '../../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import { analyzeSeoSnapshot, getSeoContext, emptySeoAuthoring, type SeoAnalysis, type SeoContext } from '../../api/seoAuthoring.ts';
import type { SeoWorkspace } from './seoDraft.ts';
export function useSeoWorkspace(workspace: SeoWorkspace | undefined, csrfToken: string | null) {
  const [context, setContext] = useState<SeoContext | null>(null); const [analysis, setAnalysis] = useState<SeoAnalysis | null>(null); const [error, setError] = useState(''); const [loading, setLoading] = useState(false); const [refresh, setRefresh] = useState(0);
  const typeKey = workspace?.typeKey; const id = workspace?.entryId; const version = workspace?.draft?.version;
  useEffect(() => {
    let active = true; setContext(null); setAnalysis(null); setError('');
    if (typeKey && id != null) void getSeoContext(typeKey, id).then(value => { if (active) setContext(value); }).catch(e => { if (active) setError(e instanceof Error ? e.message : String(e)); });
    return () => { active = false; };
  }, [typeKey, id, version, refresh]);
  const snapshot = workspace?.draft ? JSON.stringify({ source: 'snapshot', expected_version: workspace.draft.version, schema_token: workspace.schemaToken, locale: workspace.draft.locale, title: workspace.draft.title, values: workspace.draft.values, seo: { title: workspace.draft.seo?.title?.trim() || null, description: workspace.draft.seo?.description?.trim() || null, og_image_id: workspace.draft.seo?.og_image_id?.trim() || null, canonical_url: workspace.draft.seo?.canonical_url?.trim() || null, noindex: Boolean(workspace.draft.seo?.noindex) }, seo_authoring: workspace.draft.seo_authoring ?? emptySeoAuthoring() }) : null;
  const generation = useRef(0);
  useEffect(() => {
    const request = ++generation.current; setAnalysis(null);
    if (!typeKey || id === undefined || !csrfToken || !snapshot) return;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      if (new TextEncoder().encode(snapshot).byteLength > 512 * 1024) { setError(__('Analysis snapshot exceeds 512 KiB.')); return; }
      setLoading(true);
      void analyzeSeoSnapshot(typeKey, id, JSON.parse(snapshot), csrfToken, controller.signal).then(value => { if (request === generation.current) { setAnalysis(value); setError(''); } }).catch(e => { if (!controller.signal.aborted && request === generation.current) setError(e instanceof Error ? e.message : String(e)); }).finally(() => { if (request === generation.current) setLoading(false); });
    }, 350);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [typeKey, id, snapshot, csrfToken, refresh]);
  return { context, analysis, error, loading, refresh: () => setRefresh(value => value + 1) };
}
