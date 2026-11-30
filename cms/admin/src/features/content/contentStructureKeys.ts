/** Shared site-owned content/taxonomy identifier suggestion. Never rewrites manual keys. */
export function contentStructureKey(label: string): string {
  const key = label.replace(/[đĐ]/g, 'd').normalize('NFD').replace(/[\u0300-\u036f]/g, '')
    .toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '');
  if (!key) return '';
  return (/^[a-z]/.test(key) ? key : `content_${key}`).slice(0, 64);
}
