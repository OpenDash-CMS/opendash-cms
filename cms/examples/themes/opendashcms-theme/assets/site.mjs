/**
 * Entry ESM orchestrator for opendashcms-theme.
 */

import { initDocsReader } from './docs-reader.mjs';
import { initCodeCopy } from './code-copy.mjs';
import { initDocsSearch } from './docs-search.mjs';
import { initCloudGallery } from './cloud-gallery.mjs';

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
    const headerRoot = root.querySelector('.odc-header');
    const navCol = headerNav.closest('.od-part-navigation-column');
    const mobileActions = root.querySelector('[data-odc-mobile-nav-actions]');
    if (mobileActions && navCol && mobileActions.parentElement !== navCol) {
      navCol.appendChild(mobileActions);
    }
    const setNavOpen = (isOpen) => {
      headerNav.classList.toggle('is-open', isOpen);
      if (navCol) {
        navCol.classList.toggle('is-open', isOpen);
      }
      if (mobileActions) {
        mobileActions.classList.toggle('is-open', isOpen);
        mobileActions.hidden = !isOpen;
      }
      navToggle.setAttribute('aria-expanded', isOpen ? 'true' : 'false');
    };
    navToggle.addEventListener(
      'click',
      () => setNavOpen(!headerNav.classList.contains('is-open')),
      { signal },
    );
    (navCol || headerNav).addEventListener(
      'click',
      (event) => {
        if (event.target instanceof Element && event.target.closest('a')) {
          setNavOpen(false);
        }
      },
      { signal },
    );
    root.addEventListener(
      'click',
      (event) => {
        if (
          headerNav.classList.contains('is-open') &&
          headerRoot &&
          event.target instanceof Node &&
          !headerRoot.contains(event.target)
        ) {
          setNavOpen(false);
        }
      },
      { signal },
    );
    root.addEventListener(
      'keydown',
      (event) => {
        if (event.key === 'Escape' && headerNav.classList.contains('is-open')) {
          setNavOpen(false);
          if (navToggle instanceof HTMLElement) {
            navToggle.focus();
          }
        }
      },
      { signal },
    );
  }

  initDocsReader(root, signal);
  initCodeCopy(root, signal);
  initDocsSearch(root, signal);
  initCloudGallery(root, signal);

  return controller;
}

if (typeof document !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initSite(document), { once: true });
  } else {
    initSite(document);
  }
}
