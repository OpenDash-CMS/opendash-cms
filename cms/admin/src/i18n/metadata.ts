/** Locale views never replace mutable schemas, values or serialized drafts. */
export interface DisplayI18n {
  locale: string;
  catalog_version: string;
  labels: Record<string, string>;
}
const metadataAliases = new WeakMap<object, object>();
const provenanceRoot = Symbol('metadata-provenance-root');
const displayLeaves = new WeakMap<object, Map<string, string>>();
const views = new WeakMap<object, { own?: Map<string, string>; children: unknown[]; view: object }>();
const authored = new Set(['display_i18n', 'values', 'props', 'data', 'rows', 'default', 'defaults', 'presets', 'default_children', 'use_field_set', 'pick', 'omit', 'flatten', 'field_conditions', 'field_css_vars']);

export function metadataLabel<T extends string | null | undefined>(object: object, key: string, raw: T): T {
  const source = metadataAliases.get(object) ?? object;
  if (source !== object && (source as Record<string, unknown>)[key] !== raw) return raw;
  return (displayLeaves.get(source)?.get(key) ?? raw) as T;
}

/** A read-only flat DTO adapter retains the original display authority and raw values. */
export function inheritMetadataDisplay<T extends object>(view: T, raw: object): T {
  metadataAliases.set(view, raw);
  return view;
}

/** A stable display copy for value controls; label-editing controls use the raw DTO. */
export function displayMetadata<T>(raw: T): T {
  if (!raw || typeof raw !== 'object') return raw;
  const object = raw as Record<string, unknown>;
  const own = displayLeaves.get(object);
  const entries = Object.entries(object);
  const children = entries.map(([key, value]) => authored.has(key) ? value : displayMetadata(value));
  const cached = views.get(object);
  if (cached && cached.own === own && cached.children.length === children.length && children.every((v, i) => v === cached.children[i])) return cached.view as T;
  const changed = entries.some(([key, value], i) => children[i] !== value || (own?.has(key) && own.get(key) !== value));
  if (!changed) return raw;
  const view = Array.isArray(raw) ? children : Object.fromEntries(entries.map(([key], i) => [key, own?.get(key) ?? children[i]]));
  views.set(object, { own, children, view });
  return view as T;
}

function applyDisplay(value: object, display: DisplayI18n): boolean {
  if (!display || !display.labels || typeof display.labels !== 'object' || Array.isArray(display.labels)) return false;
  let changed = false;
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
      // Keep the authoritative view root alive while any of its raw field objects
      // is still used after an API adapter unwraps/clones the outer envelope.
      Object.defineProperty(parent, provenanceRoot, { value, configurable: true });
      const current = displayLeaves.get(parent);
      if (current?.get(leaf) !== text) {
        const labels = new Map(current);
        labels.set(leaf, text);
        displayLeaves.set(parent, labels);
        changed = true;
      }
    }
  }
  Object.defineProperty(value, 'display_i18n', { value: display, enumerable: false, configurable: true, writable: true });
  return changed;
}

function visitMetadata(value: unknown, apply: (object: object) => void): void {
  if (!value || typeof value !== 'object') return;
  apply(value);
  for (const [key, child] of Object.entries(value)) if (!authored.has(key)) visitMetadata(child, apply);
}
function notify(): void {
  if (typeof window !== 'undefined') window.dispatchEvent(new Event('od:metadata-display'));
}
export function hasMetadataDisplay(value: unknown): boolean {
  let found = false;
  visitMetadata(value, object => { if (Object.hasOwn(object, 'display_i18n')) found = true; });
  return found;
}
export function registerMetadataDisplay<T>(data: T): T {
  let changed = false;
  visitMetadata(data, object => {
    const display = (object as { display_i18n?: DisplayI18n }).display_i18n;
    if (display) changed = applyDisplay(object, display) || changed;
  });
  if (changed) notify();
  return data;
}

/** Reuse pointers only after exact raw DTO equality, including array order/tokens. */
export function refreshMetadataDisplay(current: unknown, fresh: unknown): boolean {
  const same = JSON.stringify(current) === JSON.stringify(fresh);
  let changed = false;
  // A provider/catalog may disappear while the raw DTO stays identical.
  // Remove the old view before installing the fresh authoritative bindings.
  visitMetadata(current, object => {
    if (displayLeaves.has(object)) { displayLeaves.delete(object); changed = true; }
    if (Object.hasOwn(object, 'display_i18n')) delete (object as { display_i18n?: DisplayI18n }).display_i18n;
  });
  if (!same) { if (changed) notify(); return false; }
  function pair(a: unknown, b: unknown): void {
    if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return;
    const display = (b as { display_i18n?: DisplayI18n }).display_i18n;
    if (display) changed = applyDisplay(a, display) || changed;
    for (const [key, child] of Object.entries(a)) if (!authored.has(key)) pair(child, (b as Record<string, unknown>)[key]);
  }
  pair(current, fresh);
  if (changed) notify();
  return changed;
}
