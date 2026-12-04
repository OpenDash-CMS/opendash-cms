import { hasMetadataDisplay, refreshMetadataDisplay } from './metadata.ts';
const tracked: Array<{ url: string; value: WeakRef<object> }> = [];
let sequence = 0;

export function isMetadataEndpoint(url: string): boolean {
  if (!url.startsWith('/api/')) return false;
  const path = url.split('?')[0];
  return path === '/api/admin/builder/blocks' || path === '/api/admin/fields/options-source' || path === '/api/admin/content-types'
    || path.startsWith('/api/admin/content-types/') && path.split('/').length === 5
    || path.startsWith('/api/admin/content-field-groups') || path.startsWith('/api/admin/taxonomy/definitions')
    || path.endsWith('/effective-editor-config') || path.startsWith('/api/admin/options-pages')
    || path === '/api/admin/themes/active/functions/settings'
    || path.startsWith('/api/admin/plugins/') && (path.endsWith('/settings') || path.endsWith('/ui-schema'))
    || path.startsWith('/api/themes/') && path.endsWith('/options')
    || path === '/api/admin/dashboard/widgets' || path.endsWith('/effective-list-config');
}

export function trackMetadataResponse(url: string, method: string, value: unknown): void {
  if (method !== 'GET' || !value || typeof value !== 'object' || !hasMetadataDisplay(value)) return;
  for (let i = tracked.length - 1; i >= 0; i--) if (!tracked[i].value.deref()) tracked.splice(i, 1);
  if (tracked.length >= 256) tracked.shift();
  tracked.push({ url, value: new WeakRef(value) });
}

export async function refreshMetadataResponses(load: (url: string) => Promise<unknown>): Promise<void> {
  const serial = ++sequence;
  const targets = tracked.slice();
  for (const url of new Set(targets.map(t => t.url))) {
    if (serial !== sequence) return;
    try {
      const fresh = await load(url);
      if (serial !== sequence) return;
      for (const target of targets.filter(t => t.url === url)) {
        const current = target.value.deref();
        if (current) refreshMetadataDisplay(current, fresh);
      }
    } catch { /* Keep raw schemas and drafts if auth or connectivity changed. */ }
  }
}
