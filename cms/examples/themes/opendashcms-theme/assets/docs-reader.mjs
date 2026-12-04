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
  const openBtn = root.querySelector('[data-odc-sidebar-open]');
  const closeBtn = root.querySelector('[data-odc-sidebar-close]');
  if (!sidebar || !openBtn) {
    return;
  }

  let lastTrigger = null;
  const setOpen = (isOpen) => {
    sidebar.classList.toggle('is-open', isOpen);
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
      a.style.marginLeft = 'auto';
      a.style.textAlign = 'right';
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

export function initDocsReader(root = document, signal) {
  setupSidebarDrawer(root, signal);
  setupTableOfContents(root, signal);
  setupSidebarPager(root);
}
