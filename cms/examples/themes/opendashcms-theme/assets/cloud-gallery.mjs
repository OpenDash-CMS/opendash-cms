/**
 * CSP-strict public Cloud Template Library gallery renderer using safe DOM APIs.
 */

function isSafeGalleryUrl(raw) {
  if (typeof raw !== 'string' || !raw) return false;
  if (raw.startsWith('/') && !raw.startsWith('//')) return true;
  if (raw.startsWith('https://')) return true;
  if (
    raw.startsWith('http://')
    && typeof window !== 'undefined'
    && (window.location.hostname === '127.0.0.1' || window.location.hostname === 'localhost')
  ) {
    return true;
  }
  return false;
}

function resolveCatalogRelativeUrl(catalogUrl, raw) {
  if (typeof raw !== 'string' || !raw.trim()) return null;
  if (isSafeGalleryUrl(raw)) return raw;
  try {
    const base = new URL(catalogUrl, window.location.origin);
    const resolved = new URL(raw, base);
    if (resolved.origin !== window.location.origin) return null;
    return resolved.pathname + resolved.search;
  } catch {
    return null;
  }
}

export function initCloudGallery(root = document, signal) {
  const containers = root.querySelectorAll('[data-cloud-gallery]');
  for (const container of containers) {
    setupGallery(container, signal);
  }
}

function setupGallery(container, signal) {
  const catalogUrl = container.dataset.cloudCatalogUrl || '/cloud-library/v1/index.json';
  if (!isSafeGalleryUrl(catalogUrl)) return;

  const t = {
    allCategories: container.dataset.i18nAllCategories || 'All categories',
    allCollections: container.dataset.i18nAllCollections || 'All collections',
    kindSection: container.dataset.i18nKindSection || 'Section',
    kindPage: container.dataset.i18nKindPage || 'Full Page',
    blocks: container.dataset.i18nBlocks || 'Blocks',
    preview: container.dataset.i18nPreview || 'Preview',
    empty: container.dataset.i18nEmpty || 'No templates match your current filter.',
    error: container.dataset.i18nError || 'Cloud catalog feed is unavailable.',
  };

  const grid = container.querySelector('[data-cloud-grid]');
  const statusEl = container.querySelector('[data-cloud-status]');
  const searchInput = container.querySelector('[data-cloud-search]');
  const catSelect = container.querySelector('[data-cloud-category]');
  const colSelect = container.querySelector('[data-cloud-collection]');
  const kindTabs = Array.from(container.querySelectorAll('[data-cloud-kind]'));
  const dialog = container.querySelector('[data-cloud-dialog]');
  const dialogTitle = container.querySelector('[data-cloud-dialog-title]');
  const dialogKind = container.querySelector('[data-cloud-dialog-kind]');
  const dialogDesc = container.querySelector('[data-cloud-dialog-desc]');
  const dialogFrame = container.querySelector('[data-cloud-dialog-frame]');
  const dialogClose = container.querySelector('[data-cloud-dialog-close]');
  const vpBtns = Array.from(container.querySelectorAll('[data-cloud-vp]'));

  if (!grid || !statusEl) return;

  let allItems = [];
  let activeKind = 'all';
  let activeViewport = 'desktop';
  let activeItem = null;

  const renderModalPreview = () => {
    if (!dialogFrame || !activeItem) return;
    dialogFrame.replaceChildren();
    dialogFrame.classList.toggle('is-mobile', activeViewport === 'mobile');
    const rawSrc = activeViewport === 'mobile' && activeItem.mobile_preview_url
      ? activeItem.mobile_preview_url
      : activeItem.preview_url;
    const src = resolveCatalogRelativeUrl(catalogUrl, rawSrc);
    if (src) {
      const img = document.createElement('img');
      img.src = src;
      img.alt = activeItem.title || activeItem.slug || '';
      img.className = 'odc-cloud-dialog-img';
      dialogFrame.appendChild(img);
    }
  };

  const openModal = (item) => {
    if (!dialog) return;
    activeItem = item;
    activeViewport = 'desktop';
    for (const btn of vpBtns) {
      btn.classList.toggle('is-active', btn.dataset.cloudVp === 'desktop');
    }
    if (dialogTitle) dialogTitle.textContent = item.title || item.slug || '';
    if (dialogKind) dialogKind.textContent = item.kind === 'page' ? t.kindPage : t.kindSection;
    if (dialogDesc) dialogDesc.textContent = item.description || '';
    renderModalPreview();
    if (typeof dialog.showModal === 'function') dialog.showModal();
  };

  const renderGrid = () => {
    const q = (searchInput?.value || '').trim().toLowerCase();
    const cat = catSelect?.value || 'all';
    const col = colSelect?.value || 'all';
    const filtered = allItems.filter(item => {
      if (activeKind !== 'all' && item.kind !== activeKind) return false;
      if (cat !== 'all' && item.category !== cat) return false;
      if (col !== 'all' && item.collection !== col) return false;
      if (q) {
        const hay = `${item.title || ''} ${item.description || ''} ${(item.tags || []).join(' ')}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    grid.replaceChildren();
    if (!filtered.length) {
      statusEl.textContent = t.empty;
      statusEl.hidden = false;
      return;
    }
    statusEl.textContent = '';
    statusEl.hidden = true;

    for (const item of filtered) {
      const card = document.createElement('article');
      card.className = 'odc-card odc-cloud-card';
      card.dataset.cloudCard = item.slug;

      const thumbSrc = resolveCatalogRelativeUrl(catalogUrl, item.preview_url);
      if (thumbSrc) {
        const img = document.createElement('img');
        img.src = thumbSrc;
        img.alt = item.title || item.slug || '';
        img.loading = 'lazy';
        img.className = 'odc-cloud-thumb';
        card.appendChild(img);
      }

      const meta = document.createElement('div');
      meta.className = 'odc-cloud-meta';
      const badge = document.createElement('span');
      badge.className = 'odc-badge odc-badge-accent';
      badge.textContent = item.kind === 'page' ? t.kindPage : t.kindSection;
      meta.appendChild(badge);
      const countBadge = document.createElement('span');
      countBadge.className = 'odc-badge';
      countBadge.textContent = `${item.block_count ?? 0} ${t.blocks}`;
      meta.appendChild(countBadge);
      card.appendChild(meta);

      const h3 = document.createElement('h3');
      h3.textContent = item.title || item.slug || '';
      card.appendChild(h3);

      if (item.description) {
        const p = document.createElement('p');
        p.textContent = item.description;
        card.appendChild(p);
      }

      const actions = document.createElement('div');
      actions.className = 'odc-cloud-card-actions';
      const previewBtn = document.createElement('button');
      previewBtn.type = 'button';
      previewBtn.className = 'odc-btn odc-btn-outline';
      previewBtn.dataset.cloudPreview = item.slug;
      previewBtn.textContent = t.preview;
      previewBtn.addEventListener('click', () => openModal(item), { signal });
      actions.appendChild(previewBtn);
      card.appendChild(actions);

      grid.appendChild(card);
    }
  };

  for (const tab of kindTabs) {
    tab.addEventListener('click', () => {
      activeKind = tab.dataset.cloudKind || 'all';
      for (const peer of kindTabs) {
        const active = peer === tab;
        peer.classList.toggle('is-active', active);
        peer.setAttribute('aria-selected', active ? 'true' : 'false');
      }
      renderGrid();
    }, { signal });
  }
  searchInput?.addEventListener('input', renderGrid, { signal });
  catSelect?.addEventListener('change', renderGrid, { signal });
  colSelect?.addEventListener('change', renderGrid, { signal });
  dialogClose?.addEventListener('click', () => dialog?.close(), { signal });
  for (const btn of vpBtns) {
    btn.addEventListener('click', () => {
      activeViewport = btn.dataset.cloudVp === 'mobile' ? 'mobile' : 'desktop';
      for (const peer of vpBtns) {
        peer.classList.toggle('is-active', peer === btn);
      }
      renderModalPreview();
    }, { signal });
  }

  fetch(catalogUrl, { credentials: 'same-origin', signal })
    .then(res => {
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return res.json();
    })
    .then(data => {
      allItems = Array.isArray(data?.items) ? data.items : [];
      if (catSelect) {
        catSelect.replaceChildren();
        const allOpt = document.createElement('option');
        allOpt.value = 'all';
        allOpt.textContent = t.allCategories;
        catSelect.appendChild(allOpt);
        for (const c of Array.isArray(data?.categories) ? data.categories : []) {
          const opt = document.createElement('option');
          opt.value = c.key;
          opt.textContent = c.label || c.key;
          catSelect.appendChild(opt);
        }
      }
      if (colSelect) {
        colSelect.replaceChildren();
        const allOpt = document.createElement('option');
        allOpt.value = 'all';
        allOpt.textContent = t.allCollections;
        colSelect.appendChild(allOpt);
        for (const c of Array.isArray(data?.collections) ? data.collections : []) {
          const opt = document.createElement('option');
          opt.value = c.key;
          opt.textContent = c.label || c.key;
          colSelect.appendChild(opt);
        }
      }
      renderGrid();
    })
    .catch(err => {
      if (err && err.name === 'AbortError') return;
      statusEl.textContent = t.error;
      statusEl.hidden = false;
    });
}
