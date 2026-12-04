/**
 * Entry ESM orchestrator for opendashcms-theme.
 */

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

  return controller;
}

if (typeof document !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initSite(document), { once: true });
  } else {
    initSite(document);
  }
}
