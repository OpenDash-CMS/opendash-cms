export const BOOKMARK_KEY = 'opendash-starter-theme:bookmarks:v1';
export const COLOR_KEY = 'opendash-starter-theme:color:v1';
export function bookmarkTarget(button) {
  return button.dataset.odsBookmark || button.closest('article')?.querySelector('h2 a[href]')?.href || (typeof document !== 'undefined' ? document.querySelector('[data-ods-permalink]')?.href || document.querySelector('link[rel=canonical]')?.href : '') || '';
}
export function bookmarkPath(value, origin) {
  if (typeof value !== 'string' || !value.trim()) return null;
  try {
    const url = new URL(value, origin);
    if (url.origin !== origin || url.username || url.password || url.search || !/^https?:$/.test(url.protocol)) return null;
    if (/^\/(admin|api|auth)(\/|$)/.test(url.pathname)) return null;
    return url.pathname;
  } catch { return null; }
}
export function readBookmarks(storage, origin) {
  try {
    const data = JSON.parse(storage.getItem(BOOKMARK_KEY) || '[]');
    if (!Array.isArray(data)) return [];
    return [...new Set(data.filter(x => typeof x === 'string').map(x => bookmarkPath(x, origin)).filter(Boolean))].slice(0, 100);
  } catch { return []; }
}
export function toggleBookmark(storage, value, origin) {
  const path = bookmarkPath(value, origin);
  if (!path) throw new Error('Unavailable bookmark');
  const items = readBookmarks(storage, origin), saved = !items.includes(path);
  const next = saved ? [path, ...items].slice(0, 100) : items.filter(x => x !== path);
  storage.setItem(BOOKMARK_KEY, JSON.stringify(next));
  return { saved, items: next };
}
export function colorPreference(storage) {
  try { const value = storage.getItem(COLOR_KEY); return ['light','dark','system'].includes(value) ? value : 'system'; }
  catch { return 'system'; }
}
export function initPreferences(root, signal, announce) {
  let storage;
  try { storage = window.localStorage; } catch { storage = {getItem(){return null;},setItem(){throw Error('Storage unavailable');}}; }
  let mode = colorPreference(storage);
  const apply = () => { if (mode === 'system') delete document.documentElement.dataset.odsMode; else document.documentElement.dataset.odsMode = mode; };
  apply();
  root.querySelectorAll('[data-ods-color]').forEach(button => {
    button.hidden = false;
    button.removeAttribute('aria-disabled');
    button.addEventListener('click', () => {
      const dark = mode === 'dark' || (mode === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
      mode = dark ? 'light' : 'dark'; apply();
      try { storage.setItem(COLOR_KEY, mode); } catch { announce('Could not save preference in this browser.'); }
      button.setAttribute('aria-label', mode === 'dark' ? 'Switch to light mode' : 'Switch to dark mode');
    }, {signal});
  });
  const sync = () => {
    const saved = readBookmarks(storage, location.origin);
    root.querySelectorAll('[data-ods-bookmark]').forEach(button => button.setAttribute('aria-pressed', String(saved.includes(bookmarkPath(bookmarkTarget(button), location.origin)))));
  };
  sync();
  root.querySelectorAll('[data-ods-bookmark]').forEach(button => {
    button.hidden = false;
    button.removeAttribute('aria-disabled');
    button.addEventListener('click', () => {
      try { const result = toggleBookmark(storage, bookmarkTarget(button), location.origin); sync(); announce(result.saved ? 'Saved in this browser.' : 'Removed from saved articles.'); }
      catch { announce('Could not save article in this browser.'); }
    }, {signal});
  });
  window.addEventListener('storage', sync, {signal});
}
