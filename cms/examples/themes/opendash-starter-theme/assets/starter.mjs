import { initPreferences } from './preferences.mjs';
import { initReader } from './reader-tools.mjs';
const active = new Map();
export function initialize(root = document) {
  active.get(root)?.abort();
  const controller = new AbortController(); active.set(root, controller);
  const announce = text => { const status = document.querySelector('[data-ods-status]'); if (status) status.textContent = text; };
  initPreferences(root, controller.signal, announce);
  initReader(root, controller.signal, announce);
  root.querySelectorAll('[data-ods-directory-input]').forEach(input => {
    input.hidden = false; input.closest('label').hidden = false;
    const directory = input.closest('[data-ods-directory]');
    const normalize = x => x.normalize('NFD').replace(/\p{M}/gu,'').replace(/[đĐ]/g,'d').toLowerCase();
    input.addEventListener('input', () => {
      const query = normalize(input.value.trim()); let count = 0;
      directory.querySelectorAll('[data-ods-term]').forEach(card => { card.hidden = !normalize(card.dataset.odsTerm).includes(query); if (!card.hidden) count++; });
      const empty = directory.querySelector('[data-ods-directory-empty]'); if (empty) empty.hidden = count > 0;
    }, {signal:controller.signal});
  });
  return () => { controller.abort(); active.delete(root); };
}
if (typeof document !== 'undefined') {
  const start = () => initialize();
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, {once:true}); else start();
  window.addEventListener('pagehide', () => { for (const controller of active.values()) controller.abort(); active.clear(); }, {once:true});
}
