import { initPreferences } from './preferences.mjs';
import { initReader } from './reader-tools.mjs';
const active = new Map();
export function initialize(root = document) {
  active.get(root)?.abort();
  const controller = new AbortController(); active.set(root, controller);
  const announce = text => { const status = document.querySelector('[data-ods-status]'); if (status) status.textContent = text; };
  initPreferences(root, controller.signal, announce);
  // The native entry-content node owns the article body in editable templates.
  // Bind the existing reader hook before TOC and code-copy initialization.
  root.querySelectorAll('.ods-article-layout .od-entry-content').forEach(article => {
    article.dataset.odsArticleContent = '';
  });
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
  root.querySelectorAll('form.builder-contact-form').forEach(form => {
    const endpoint = new URL(form.action, location.href);
    if (endpoint.origin !== location.origin || !/^\/api\/public\/contact\/[^/]+$/.test(endpoint.pathname)) return;
    const status = document.createElement('p'); status.setAttribute('role', 'status'); status.dataset.odsFormStatus = '';
    form.append(status); controller.signal.addEventListener('abort', () => status.remove(), {once:true});
    let pending = false;
    form.addEventListener('submit', async event => {
      event.preventDefault(); if (pending) return;
      pending = true; const button = form.querySelector('button[type="submit"]'); if (button) button.disabled = true;
      status.textContent = 'Đang gửi lời nhắn…';
      try {
        const response = await fetch(endpoint.href, {method:'POST', body:new URLSearchParams(new FormData(form)), credentials:'same-origin', signal:controller.signal});
        const destination = new URL(response.url);
        if (!response.ok || destination.origin !== location.origin || destination.pathname !== '/api/public/contact/received') throw Error('Submission not confirmed');
        location.assign(destination.href);
      } catch (error) {
        if (error.name !== 'AbortError') status.textContent = 'Chưa gửi được lời nhắn. Nội dung của bạn vẫn được giữ lại; vui lòng kiểm tra và thử lại.';
      } finally { pending = false; if (button) button.disabled = false; }
    }, {signal:controller.signal});
  });
  return () => { controller.abort(); active.delete(root); };
}
if (typeof document !== 'undefined') {
  const start = () => initialize();
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, {once:true}); else start();
  window.addEventListener('pagehide', () => { for (const controller of active.values()) controller.abort(); active.clear(); });
  window.addEventListener('pageshow', event => { if (event.persisted) initialize(); });
}
