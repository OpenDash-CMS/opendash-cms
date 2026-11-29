import { useEffect, useRef } from 'react';
import { listContentTypes, queryContentEntryTable } from '../api/content.ts';
import { sameSitePreviewHref } from '../builder/previewFrameHelpers.ts';
import { __ } from '../i18n/index.tsx';

export function useStudioBrowseLinks({ onNavigateHash, onMessage, scope }: {
  onNavigateHash: (hash: string) => void; onMessage: (message: string) => void; scope: string;
}) {
  const seq = useRef(0);
  useEffect(() => { seq.current++; return () => { seq.current++; }; }, [scope]);
  return async (href: string) => {
    const url = sameSitePreviewHref(href, location.origin);
    if (!url) { onMessage(__("This link is outside the website.")); return; }
    if (url.pathname === '/') { onNavigateHash('#/studio/templates/index'); return; }
    const request = ++seq.current;
    let query: string;
    try { query = decodeURIComponent(url.pathname.split('/').filter(Boolean).pop() ?? ''); }
    catch { onMessage(__('No editable content was found for this link.')); return; }
    try {
      const types = await listContentTypes();
      for (const type of types) {
        if (request !== seq.current) return;
        const key = type.descriptor.key;
        if (key === 'section' || key === 'pattern') continue;
        const page = await queryContentEntryTable(key, { q: query, status: 'published', limit: 50 });
        const match = page.items.find(row => row.public_url && new URL(row.public_url, location.origin).pathname.replace(/\/$/, '') === url.pathname.replace(/\/$/, ''));
        if (match) { if (request === seq.current) onNavigateHash(`#/studio/entry/${encodeURIComponent(key)}/${match.id}`); return; }
      }
      if (request === seq.current) onMessage(__("No editable content was found for this link."));
    } catch { if (request === seq.current) onMessage(__("Could not resolve this link. Try again.")); }
  };
}
