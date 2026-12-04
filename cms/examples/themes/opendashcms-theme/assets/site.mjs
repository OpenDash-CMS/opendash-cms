/**
 * Entry ESM orchestrator for opendashcms-theme.
 */

import { initDocsReader } from './docs-reader.mjs';
import { initCodeCopy } from './code-copy.mjs';
import { initDocsSearch } from './docs-search.mjs';

const CONTROLLERS = new WeakMap();

export function initSite(root = document) {
  const previous = CONTROLLERS.get(root);
  if (previous) {
    previous.abort();
  }
  const controller = new AbortController();
  CONTROLLERS.set(root, controller);
  const { signal } = controller;

  for (const el of root.querySelectorAll('.odc-docs-main .odc-doc-content, .odc-docs-main .od-entry-content, .odc-prose .od-entry-content')) {
    el.dataset.odcDocContent = '';
  }

  const navToggle = root.querySelector('[data-odc-nav-toggle]');
  const headerNav = root.querySelector('.odc-header nav');
  if (navToggle && headerNav) {
    navToggle.addEventListener(
      'click',
      () => {
        const open = headerNav.classList.toggle('is-open');
        navToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
      },
      { signal },
    );
  }

  initDocsReader(root, signal);
  initCodeCopy(root, signal);
  initDocsSearch(root, signal);

  return controller;
}

if (typeof document !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initSite(document), { once: true });
  } else {
    initSite(document);
  }
}
