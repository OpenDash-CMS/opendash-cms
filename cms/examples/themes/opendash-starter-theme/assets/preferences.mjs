export const BOOKMARK_KEY = 'opendash-starter-theme:bookmarks:v1';
export const COLOR_KEY = 'opendash-starter-theme:color:v1';
// Block templates keep URLs in typed href slots. Bookmark controls read the
// same approved card destination rather than duplicating it into data attrs.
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
      try { storage.setItem(COLOR_KEY, mode); } catch { announce('Không lưu được tùy chọn trên trình duyệt này.'); }
      button.setAttribute('aria-label', mode === 'dark' ? 'Chuyển sang giao diện sáng' : 'Chuyển sang giao diện tối');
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
      try { const result = toggleBookmark(storage, bookmarkTarget(button), location.origin); sync(); announce(result.saved ? 'Đã lưu trên trình duyệt này.' : 'Đã bỏ lưu trên trình duyệt này.'); }
      catch { announce('Không lưu được bài viết. Bạn vẫn có thể tiếp tục đọc.'); }
    }, {signal});
  });
  window.addEventListener('storage', sync, {signal});
}
