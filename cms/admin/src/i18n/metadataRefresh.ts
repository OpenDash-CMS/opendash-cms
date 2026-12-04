import { refreshMetadataDisplay } from './metadata.ts';
const tracked: Array<{ url: string; path: string[]; value: WeakRef<object> }> = [];
let sequence = 0;

export function isMetadataEndpoint(url: string): boolean {
  if (!url.startsWith('/api/')) return false;
  const path = url.split('?')[0];
  return path === '/api/admin/themes' || path === '/api/admin/plugins' || path === '/api/admin/builder/blocks' || path === '/api/admin/fields/options-source' || path === '/api/admin/content-types'
    || path.startsWith('/api/admin/content-types/') && path.split('/').length === 5
    || path.startsWith('/api/admin/content-field-groups') || path.startsWith('/api/admin/taxonomy/definitions')
    || path.endsWith('/effective-editor-config') || path.startsWith('/api/admin/options-pages')
    || path === '/api/admin/themes/active/functions/settings'
    || path.startsWith('/api/admin/plugins/') && (path.endsWith('/settings') || path.endsWith('/ui-schema'))
    || path.startsWith('/api/themes/') && path.endsWith('/options')
    || path === '/api/admin/dashboard/widgets' || path.endsWith('/effective-list-config');
}

export function trackMetadataResponse(url: string, method: string, value: unknown): void {
  if (!['GET', 'PUT', 'PATCH'].includes(method) || !isMetadataEndpoint(url)) return;
  for (let i = tracked.length - 1; i >= 0; i--) if (!tracked[i].value.deref()) tracked.splice(i, 1);
  const visit = (node: unknown, path: string[]) => {
    if (!node || typeof node !== 'object') return;
    if (Object.hasOwn(node, 'display_i18n')) {
      if (tracked.length >= 256) tracked.shift();
      tracked.push({ url, path, value: new WeakRef(node) });
      return;
    }
    for (const [key, child] of Object.entries(node)) visit(child, [...path, key]);
  };
  visit(value, []);
}
const atPath = (value: unknown, path: string[]): unknown => path.reduce<unknown>((node, key) =>
  node && typeof node === 'object' && Object.hasOwn(node, key) ? (node as Record<string, unknown>)[key] : undefined, value);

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
        if (!current) continue;
        let candidate = atPath(fresh, target.path);
        if (JSON.stringify(current) !== JSON.stringify(candidate)) {
          const siblings = atPath(fresh, target.path.slice(0, -1));
          if (Array.isArray(siblings)) candidate = siblings.find(item => JSON.stringify(item) === JSON.stringify(current));
        }
        // A changed/withdrawn source clears stale overlays, without replacing raw drafts.
        refreshMetadataDisplay(current, candidate);
      }
    } catch { /* Keep raw schemas and drafts if auth or connectivity changed. */ }
  }
}
