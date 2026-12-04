/**
 * Cmd+K / Ctrl+K modal live search backed by /api/public/search with SSR /?s= fallback.
 */

export function buildSearchUrl(query, localeCode = 'en', typeKey = '') {
  const params = new URLSearchParams();
  params.set('s', String(query || '').trim());
  params.set('limit', '10');
  params.set('locale', String(localeCode || 'en').trim().toLowerCase() || 'en');
  if (typeKey) {
    params.set('type', String(typeKey));
  }
  return `/api/public/search?${params.toString()}`;
}

export function initDocsSearch(root = document, signal) {
  const modal = root.querySelector('[data-odc-search-modal]');
  if (!modal || typeof modal.showModal !== 'function') {
    return;
  }

  const input = modal.querySelector('[data-odc-search-input]');
  const closeBtn = modal.querySelector('[data-odc-search-close]');
  const resultsEl = modal.querySelector('[data-odc-search-results]');
  const statusEl = modal.querySelector('[data-odc-search-status]');
  const formEl = modal.querySelector('[data-odc-search-form]');
  if (!input || !resultsEl || !formEl) {
    return;
  }

  const localeCode = (root.documentElement && root.documentElement.dataset.odcLocale) || 'en';
  let lastTrigger = null;
  let debounceTimer = null;
  let inflight = null;
  let activeIdx = -1;

  const updateSelection = (nextIndex) => {
    const links = [...resultsEl.querySelectorAll('a')];
    if (!links.length) {
      activeIdx = -1;
      return;
    }
    activeIdx = ((nextIndex % links.length) + links.length) % links.length;
    links.forEach((link, idx) => {
      link.setAttribute('aria-selected', idx === activeIdx ? 'true' : 'false');
    });
  };

  const renderMessage = (text) => {
    resultsEl.replaceChildren();
    const li = document.createElement('li');
    li.style.padding = '12px';
    li.style.color = 'var(--odc-muted)';
    li.style.fontSize = '13px';
    li.textContent = text;
    resultsEl.appendChild(li);
    if (statusEl) {
      statusEl.textContent = text;
    }
  };

  const renderItems = (items) => {
    resultsEl.replaceChildren();
    activeIdx = -1;
    if (!items.length) {
      renderMessage('No matching published content found.');
      return;
    }
    for (const item of items) {
      const li = document.createElement('li');
      const a = document.createElement('a');
      a.href = item.url || '/';
      a.setAttribute('role', 'option');
      a.setAttribute('aria-selected', 'false');

      const top = document.createElement('div');
      top.style.display = 'flex';
      top.style.justifyContent = 'space-between';
      top.style.alignItems = 'center';
      top.style.gap = '8px';

      const title = document.createElement('strong');
      title.style.fontSize = '14px';
      title.textContent = item.title || item.slug || 'Untitled';

      const kind = document.createElement('span');
      kind.className = 'odc-badge';
      kind.textContent = item.content_type_label || item.content_type_key || 'entry';
      top.append(title, kind);
      a.appendChild(top);

      if (item.excerpt) {
        const snippet = document.createElement('div');
        snippet.style.fontSize = '12px';
        snippet.style.color = 'var(--odc-muted)';
        snippet.style.marginTop = '4px';
        snippet.textContent = String(item.excerpt).slice(0, 140);
        a.appendChild(snippet);
      }
      li.appendChild(a);
      resultsEl.appendChild(li);
    }
    if (statusEl) {
      statusEl.textContent = `${items.length} results available.`;
    }
  };

  const runSearch = async (query) => {
    const trimmed = query.trim();
    if (!trimmed) {
      resultsEl.replaceChildren();
      activeIdx = -1;
      return;
    }
    if (inflight) {
      inflight.abort();
    }
    inflight = new AbortController();
    const isDocsRoute = window.location.pathname.startsWith('/docs');
    const url = buildSearchUrl(trimmed, localeCode, isDocsRoute ? 'doc' : '');
    try {
      const resp = await fetch(url, { signal: inflight.signal });
      if (resp.status === 429) {
        renderMessage('Search rate limited. Press Enter to use full search.');
        return;
      }
      if (!resp.ok) {
        renderMessage('Search unavailable. Press Enter to use full search.');
        return;
      }
      const data = await resp.json();
      const items = Array.isArray(data.items) ? data.items : [];
      renderItems(items);
    } catch (err) {
      if (err && err.name === 'AbortError') {
        return;
      }
      renderMessage('Search request failed.');
    }
  };

  const openModal = (trigger) => {
    lastTrigger = trigger instanceof HTMLElement ? trigger : root.activeElement;
    if (!modal.open) {
      modal.showModal();
    }
    input.focus();
    input.select();
  };

  const closeModal = () => {
    if (modal.open) {
      modal.close();
    }
    if (lastTrigger instanceof HTMLElement) {
      lastTrigger.focus();
      lastTrigger = null;
    }
  };

  for (const trigger of root.querySelectorAll('[data-odc-search-open]')) {
    trigger.addEventListener(
      'click',
      (event) => {
        event.preventDefault();
        openModal(trigger);
      },
      { signal },
    );
  }

  if (closeBtn) {
    closeBtn.addEventListener('click', closeModal, { signal });
  }
  modal.addEventListener(
    'click',
    (event) => {
      if (event.target === modal) {
        closeModal();
      }
    },
    { signal },
  );
  modal.addEventListener(
    'cancel',
    (event) => {
      event.preventDefault();
      closeModal();
    },
    { signal },
  );
  modal.addEventListener(
    'keydown',
    (event) => {
      if (event.key === 'Escape' && modal.open) {
        event.preventDefault();
        closeModal();
      }
    },
    { signal },
  );

  input.addEventListener(
    'input',
    () => {
      window.clearTimeout(debounceTimer);
      debounceTimer = window.setTimeout(() => runSearch(input.value), 200);
    },
    { signal },
  );

  input.addEventListener(
    'keydown',
    (event) => {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        updateSelection(activeIdx + 1);
      } else if (event.key === 'ArrowUp') {
        event.preventDefault();
        updateSelection(activeIdx - 1);
      } else if (event.key === 'Enter' && activeIdx >= 0) {
        const links = resultsEl.querySelectorAll('a');
        if (links[activeIdx]) {
          event.preventDefault();
          window.location.assign(links[activeIdx].href);
        }
      }
    },
    { signal },
  );

  root.addEventListener(
    'keydown',
    (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        const tag = event.target instanceof HTMLElement ? event.target.tagName : '';
        if (['INPUT', 'TEXTAREA', 'SELECT'].includes(tag) || event.target?.isContentEditable) {
          return;
        }
        event.preventDefault();
        openModal(root.activeElement);
      }
    },
    { signal },
  );
}
