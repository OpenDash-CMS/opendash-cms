/** Keep translated display leaves outside mutable DTOs and serialized drafts. */
export interface DisplayI18n {
  locale: string;
  catalog_version: string;
  labels: Record<string, string>;
}
const displayLeaves = new WeakMap<object, Map<string, string>>();

export function metadataLabel(object: object, key: string, raw: string): string {
  return displayLeaves.get(object)?.get(key) ?? raw;
}

export function registerMetadataDisplay<T>(data: T): T {
  const visited = new WeakSet<object>();
  function visit(value: unknown): void {
    if (!value || typeof value !== 'object' || visited.has(value)) return;
    visited.add(value);
    const record = value as Record<string, unknown>;
    const display = record.display_i18n as DisplayI18n | undefined;
    if (display && display.labels && typeof display.labels === 'object' && !Array.isArray(display.labels)) {
      for (const [pointer, text] of Object.entries(display.labels)) {
        if (!pointer.startsWith('/') || typeof text !== 'string') continue;
        const parts = pointer.slice(1).split('/').map(p => p.replace(/~1/g, '/').replace(/~0/g, '~'));
        const leaf = parts.pop();
        let parent: unknown = value;
        for (const part of parts) {
          if (!parent || typeof parent !== 'object' || !Object.hasOwn(parent, part)) { parent = null; break; }
          parent = (parent as Record<string, unknown>)[part];
        }
        if (parent && typeof parent === 'object' && leaf && Object.hasOwn(parent, leaf)) {
          const labels = displayLeaves.get(parent) ?? new Map<string, string>();
          labels.set(leaf, text);
          displayLeaves.set(parent, labels);
        }
      }
    }
    if (display) Object.defineProperty(record, 'display_i18n', { enumerable: false });
    for (const [key, child] of Object.entries(record)) if (!['display_i18n', 'values', 'props', 'data', 'default'].includes(key)) visit(child);
  }
  visit(data);
  return data;
}
