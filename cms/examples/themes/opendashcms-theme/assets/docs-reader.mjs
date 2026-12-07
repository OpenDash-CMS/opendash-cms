/**
 * Progressive docs reader: Vietnamese-folded heading IDs, TOC scroll-spy,
 * mobile sidebar drawer, and leaf-only sidebar Prev/Next pagination.
 */

export function slugifyHeading(rawText, used = new Set()) {
  const normalized = String(rawText || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  const base = normalized || 'section';
  let candidate = base;
  let index = 2;
  while (used.has(candidate)) {
    candidate = `${base}-${index}`;
    index += 1;
  }
  used.add(candidate);
  return candidate;
}

function normalizePath(href) {
  try {
    const url = new URL(href, window.location.origin);
    if (url.origin !== window.location.origin) {
      return null;
    }
    const clean = url.pathname.replace(/\/+$/, '');
    return clean || '/';
  } catch {
    return null;
  }
}

function setupSidebarDrawer(root, signal) {
  const sidebar = root.querySelector('[data-odc-sidebar]');
  const backdrop = root.querySelector('[data-odc-sidebar-backdrop]');
  const openBtn = root.querySelector('[data-odc-sidebar-open]');
  const closeBtn = root.querySelector('[data-odc-sidebar-close]');
  if (!sidebar || !openBtn) {
    return;
  }

  let lastTrigger = null;
  const setOpen = (isOpen) => {
    sidebar.classList.toggle('is-open', isOpen);
    if (backdrop) {
      backdrop.hidden = !isOpen;
    }
    if (root.body) {
      root.body.style.overflow = isOpen ? 'hidden' : '';
    }
    openBtn.setAttribute('aria-expanded', isOpen ? 'true' : 'false');
    if (isOpen) {
      lastTrigger = root.activeElement instanceof HTMLElement ? root.activeElement : openBtn;
      if (closeBtn instanceof HTMLElement) {
        closeBtn.focus();
      }
    } else if (lastTrigger instanceof HTMLElement) {
      lastTrigger.focus();
      lastTrigger = null;
    }
  };

  openBtn.addEventListener('click', () => setOpen(true), { signal });
  if (closeBtn) {
    closeBtn.addEventListener('click', () => setOpen(false), { signal });
  }
  if (backdrop) {
    backdrop.addEventListener('click', () => setOpen(false), { signal });
  }
  sidebar.addEventListener(
    'click',
    (event) => {
      if (event.target instanceof Element && event.target.closest('a[data-odc-sidebar-doc]')) {
        setOpen(false);
      }
    },
    { signal },
  );
  signal.addEventListener(
    'abort',
    () => {
      if (root.body) {
        root.body.style.overflow = '';
      }
    },
    { once: true },
  );
  root.addEventListener(
    'keydown',
    (event) => {
      if (event.key === 'Escape' && sidebar.classList.contains('is-open')) {
        event.preventDefault();
        setOpen(false);
      }
    },
    { signal },
  );
}

function setupSidebarGroups(root, signal) {
  const sidebar = root.querySelector('[data-odc-sidebar]');
  if (!sidebar) {
    return;
  }
  for (const toggle of sidebar.querySelectorAll('[data-odc-sidebar-toggle]')) {
    toggle.addEventListener(
      'click',
      () => {
        const group = toggle.closest('[data-odc-sidebar-section]');
        const list = group ? group.querySelector('ul') : null;
        const nextExpanded = toggle.getAttribute('aria-expanded') !== 'true';
        toggle.setAttribute('aria-expanded', nextExpanded ? 'true' : 'false');
        if (group) {
          if (nextExpanded) {
            group.setAttribute('data-odc-sidebar-open', 'true');
          } else {
            group.removeAttribute('data-odc-sidebar-open');
          }
        }
        if (list) {
          list.hidden = !nextExpanded;
        }
      },
      { signal },
    );
  }
}

function setupTableOfContents(root, signal) {
  const rail = root.querySelector('[data-odc-toc-rail]');
  const tocNav = root.querySelector('[data-odc-toc]');
  const content = root.querySelector('[data-odc-doc-content], .odc-doc-content, .odc-docs-main .od-entry-content');
  if (!rail || !tocNav || !content) {
    return;
  }

  const headings = [...content.querySelectorAll('h2, h3')].filter((h) => h.textContent.trim().length > 0);
  if (headings.length < 2) {
    rail.hidden = true;
    return;
  }

  const used = new Set();
  for (const el of root.querySelectorAll('[id]')) {
    used.add(el.id);
  }
  const items = [];
  for (const heading of headings) {
    if (!heading.id || used.has(heading.id)) {
      const candidate = slugifyHeading(heading.textContent.trim(), used);
      heading.id = candidate;
    } else {
      used.add(heading.id);
    }
    items.push({ id: heading.id, text: heading.textContent.trim(), level: heading.tagName, el: heading });
  }

  const list = document.createElement('ol');
  const linkById = new Map();
  for (const item of items) {
    const li = document.createElement('li');
    const a = document.createElement('a');
    a.href = `#${item.id}`;
    a.textContent = item.text;
    if (item.level === 'H3') {
      a.style.paddingLeft = '22px';
    }
    li.appendChild(a);
    list.appendChild(li);
    linkById.set(item.id, a);
  }

  tocNav.replaceChildren(list);
  rail.hidden = false;

  const isMobileViewport = () =>
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(max-width: 768px)').matches;
  const tocDetails = rail.querySelector('details');
  if (tocDetails) {
    tocDetails.open = !isMobileViewport();
    tocNav.addEventListener(
      'click',
      (event) => {
        if (isMobileViewport() && event.target instanceof Element && event.target.closest('a')) {
          tocDetails.open = false;
        }
      },
      { signal },
    );
  }

  if (typeof IntersectionObserver !== 'undefined') {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) {
            continue;
          }
          for (const link of linkById.values()) {
            link.removeAttribute('aria-current');
          }
          const active = linkById.get(entry.target.id);
          if (active) {
            active.setAttribute('aria-current', 'location');
          }
        }
      },
      { rootMargin: '-88px 0px -65% 0px', threshold: 0.1 },
    );
    for (const item of items) {
      observer.observe(item.el);
    }
    signal.addEventListener('abort', () => observer.disconnect(), { once: true });
  }
}

function setupSidebarPager(root) {
  const sidebar = root.querySelector('[data-odc-sidebar]');
  const pager = root.querySelector('[data-odc-pager]');
  if (!sidebar || !pager) {
    return;
  }

  const seen = new Set();
  const leaves = [];
  for (const anchor of sidebar.querySelectorAll('a[data-odc-sidebar-doc]')) {
    const path = normalizePath(anchor.href);
    if (!path || seen.has(path)) {
      continue;
    }
    seen.add(path);
    leaves.push({
      path,
      href: anchor.getAttribute('href') || path,
      label: anchor.textContent.trim(),
      isCurrent: anchor.getAttribute('aria-current') === 'page',
    });
  }

  const currentPath = normalizePath(window.location.href);
  let activeIndex = leaves.findIndex((item) => item.isCurrent);
  if (activeIndex < 0 && currentPath) {
    activeIndex = leaves.findIndex((item) => item.path === currentPath);
  }
  if (activeIndex < 0 || leaves.length < 2) {
    return;
  }

  const prev = activeIndex > 0 ? leaves[activeIndex - 1] : null;
  const next = activeIndex + 1 < leaves.length ? leaves[activeIndex + 1] : null;
  if (!prev && !next) {
    return;
  }

  const buildLink = (entry, dirLabel, alignRight) => {
    const a = document.createElement('a');
    a.href = entry.href;
    if (alignRight) {
      a.classList.add('odc-pager-next');
    }
    const hint = document.createElement('span');
    hint.className = 'odc-mono';
    hint.style.fontSize = '11px';
    hint.style.color = 'var(--odc-muted)';
    hint.textContent = dirLabel;
    const title = document.createElement('strong');
    title.style.fontSize = '14px';
    title.textContent = entry.label;
    a.append(hint, title);
    return a;
  };

  pager.replaceChildren();
  if (prev) {
    pager.appendChild(buildLink(prev, pager.dataset.prevLabel || 'Previous', false));
  }
  if (next) {
    pager.appendChild(buildLink(next, pager.dataset.nextLabel || 'Next', true));
  }
  pager.hidden = false;

  const fallbackNav = root.querySelector('.odc-entry-nav-slot');
  if (fallbackNav instanceof HTMLElement) {
    fallbackNav.hidden = true;
  }
}

function setupResponsiveTables(root) {
  const containers = root.querySelectorAll('[data-odc-doc-content], .odc-doc-content, .odc-docs-main .od-entry-content');
  for (const container of containers) {
    for (const table of container.querySelectorAll('table')) {
      if (table.closest('.odc-table-wrap') || !table.parentNode) {
        continue;
      }
      const wrap = document.createElement('div');
      wrap.className = 'odc-table-wrap odc-doc-table-wrap';
      wrap.setAttribute('tabindex', '0');
      wrap.setAttribute('role', 'region');
      wrap.setAttribute('aria-label', 'Data table');
      table.parentNode.insertBefore(wrap, table);
      wrap.appendChild(table);
    }
  }
}

export function initDocsReader(root = document, signal) {
  setupSidebarDrawer(root, signal);
  setupSidebarGroups(root, signal);
  setupTableOfContents(root, signal);
  setupSidebarPager(root);
  setupResponsiveTables(root);
}
