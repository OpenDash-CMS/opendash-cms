import { initPreferences } from './preferences.mjs';
import { initReader } from './reader-tools.mjs';
const active = new Map();
export function initialize(root = document) {
  active.get(root)?.abort();
  const controller = new AbortController(); active.set(root, controller);
  const announce = text => { const status = document.querySelector('[data-ods-status]'); if (status) status.textContent = text; };
  initPreferences(root, controller.signal, announce);
  // The native entry-content node owns the article body in editable templates.
  // Bind the existing reader hook before code-copy initialization.
  root.querySelectorAll('.ods-article-layout .od-entry-content').forEach(article => {
    article.dataset.odsArticleContent = '';
  });
  initReader(root, controller.signal, announce);
  root.querySelectorAll('form.builder-contact-form').forEach(form => {
    const endpoint = new URL(form.action, location.href);
    if (endpoint.origin !== location.origin || !/^\/api\/public\/contact\/[^/]+$/.test(endpoint.pathname)) return;
    const status = document.createElement('p'); status.setAttribute('role', 'status'); status.dataset.odsFormStatus = '';
    form.append(status); controller.signal.addEventListener('abort', () => status.remove(), {once:true});
    let pending = false;
    form.addEventListener('submit', async event => {
      event.preventDefault(); if (pending) return;
      pending = true; const button = form.querySelector('button[type="submit"]'); if (button) button.disabled = true;
      status.textContent = 'Sending message...';
      try {
        const response = await fetch(endpoint.href, {method:'POST', body:new URLSearchParams(new FormData(form)), credentials:'same-origin', signal:controller.signal});
        const destination = new URL(response.url);
        if (!response.ok || destination.origin !== location.origin || destination.pathname !== '/api/public/contact/received') throw Error('Submission not confirmed');
        location.assign(destination.href);
      } catch (error) {
        if (error.name !== 'AbortError') status.textContent = 'Could not send message. Your draft was preserved; please check and try again.';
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
