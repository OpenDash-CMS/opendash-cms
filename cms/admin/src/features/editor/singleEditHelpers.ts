/**
 * Convert an entry title into a backend-compatible kebab-case slug (`[a-z][a-z0-9-]*`).
 * Preserves Vietnamese `đ`/`Đ` as `d` and handles leading digits deterministically
 * instead of regenerating random timestamps on every keystroke.
 */
export function slugFromTitle(title: string): string {
  const s = title
    .replace(/[\u0111\u0110]/g, 'd')
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 64);
  if (!s) return title.trim() ? 'item' : '';
  return /^[a-z]/.test(s) ? s : `item-${s}`.slice(0, 64).replace(/-+$/g, '');
}

/** Resolve canonical Admin edit hash for any entry type, including private patterns. */
export function singleEditHashForEntry(entryTypeKey: string, entryId: number): string {
  if (entryTypeKey === 'page') return `#/pages/${entryId}/edit`;
  if (entryTypeKey === 'post') return `#/posts/${entryId}/edit`;
  if (entryTypeKey === 'pattern') return `#/patterns/${entryId}/edit`;
  return `#/cpt/${encodeURIComponent(entryTypeKey)}/${entryId}/edit`;
}
