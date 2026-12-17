/**
 * Unit tests for public micro-JS pack opendash-blocks.js (Tabs, Slider, Lightbox, Share, Popup).
 * Zero external runtime dependencies; mocks strict DOM primitives.
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const adminDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(adminDir, '../..');
const sourcePath = join(repoRoot, 'cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js');

function registerListener(map, type, fn, options) {
  if (!map.has(type)) map.set(type, []);
  const entry = { fn, capture: options === true || Boolean(options?.capture) };
  map.get(type).push(entry);
  options?.signal?.addEventListener('abort', () => map.set(type, (map.get(type) || []).filter(listener => listener !== entry)), { once: true });
}

class MockEl {
  constructor(tag, attrs = {}, parent = null) {
    this.tagName = tag.toUpperCase();
    this.attributes = new Map(Object.entries(attrs).map(([k, v]) => [k, String(v)]));
    this.children = [];
    this.parentElement = parent;
    this.listeners = new Map();
    this.dataset = {};
    this.style = { display: '', props: new Map(), setProperty: (k, v) => this.style.props.set(k, String(v)), removeProperty: (k) => this.style.props.delete(k) };
    this.classList = {
      set: new Set((attrs.class || '').split(/\s+/).filter(Boolean)),
      add: (c) => this.classList.set.add(c),
      remove: (c) => this.classList.set.delete(c),
      toggle: (c, f) => (f === undefined ? (this.classList.set.has(c) ? this.classList.set.delete(c) : this.classList.set.add(c)) : f ? this.classList.set.add(c) : this.classList.set.delete(c)),
      contains: (c) => this.classList.set.has(c),
    };
    this.textContent = '';
    this.src = attrs.src || '';
    this.alt = attrs.alt || '';
    this.id = attrs.id || '';
    this.open = this.attributes.has('open');
    this.disabled = false;
    this.scrollLeft = 0;
    this.offsetLeft = 0;
    this.isConnected = true;
    this.paused = false;
    this.played = false;
    this._rect = { left: 100, top: 100, right: 400, bottom: 400 };
    if (parent) parent.children.push(this);
  }
  get nextElementSibling() {
    if (!this.parentElement) return null;
    const i = this.parentElement.children.indexOf(this);
    return i >= 0 && i + 1 < this.parentElement.children.length ? this.parentElement.children[i + 1] : null;
  }
  get target() { return this.getAttribute('target') || ''; }
  get className() { return [...this.classList.set].join(' '); }
  set className(v) { this.setAttribute('class', v); }
  appendChild(c) { c.parentElement = this; this.children.push(c); return c; }
  removeChild(c) { this.children = this.children.filter((x) => x !== c); c.parentElement = null; return c; }
  replaceChild(n, o) { const i = this.children.indexOf(o); if (i < 0) return o; this.children[i] = n; n.parentElement = this; o.parentElement = null; return o; }
  contains(t) { let cur = t; while (cur) { if (cur === this) return true; cur = cur.parentElement; } return false; }
  getAttribute(k) { return this.attributes.has(k) ? this.attributes.get(k) : null; }
  setAttribute(k, v) { this.attributes.set(k, String(v)); if (k === 'id') this.id = String(v); if (k === 'open') this.open = true; if (k === 'class') this.classList.set = new Set(String(v).split(/\s+/).filter(Boolean)); }
  removeAttribute(k) { this.attributes.delete(k); if (k === 'open') this.open = false; }
  hasAttribute(k) { return this.attributes.has(k); }
  addEventListener(type, fn, options) { registerListener(this.listeners, type, fn, options); }
  dispatchEvent(ev) {
    ev.target = ev.target || this; if (ev.cancelable === undefined) ev.cancelable = true;
    for (const entry of [...(this.listeners.get(ev.type) || [])]) if (!ev.propagationStopped) entry.fn(ev);
    if (ev.bubbles && !ev.propagationStopped && this.parentElement) this.parentElement.dispatchEvent(ev);
    return !ev.defaultPrevented;
  }
  matches(sel) {
    return sel.split(',').map((s) => s.trim()).some((part) => {
      if (part === '[data-od-tabs-root]') return this.hasAttribute('data-od-tabs-root');
      if (part === '[data-od-slider-root]') return this.hasAttribute('data-od-slider-root');
      if (part === '.od-gallery') return this.classList.contains('od-gallery');
      if (part === '.od-slider-track') return this.classList.contains('od-slider-track');
      if (part === '.od-popup-surface') return this.classList.contains('od-popup-surface');
      if (part === '[role="tab"]') return this.getAttribute('role') === 'tab';
      if (part === '[role="tabpanel"][data-od-panel-index]') return this.getAttribute('role') === 'tabpanel' && this.hasAttribute('data-od-panel-index');
      if (part === '[role="tabpanel"]') return this.getAttribute('role') === 'tabpanel';
      if (part === '[data-od-slide-index]') return this.hasAttribute('data-od-slide-index');
      if (part === '[data-od-lb-trigger]') return this.hasAttribute('data-od-lb-trigger');
      if (part === '[data-od-lb-img]') return this.hasAttribute('data-od-lb-img');
      if (part === '[data-od-lb-caption]') return this.hasAttribute('data-od-lb-caption');
      if (part === '[data-od-lb-counter]') return this.hasAttribute('data-od-lb-counter');
      if (part === '[data-od-lb-prev]') return this.hasAttribute('data-od-lb-prev');
      if (part === '[data-od-lb-next]') return this.hasAttribute('data-od-lb-next');
      if (part === '[data-od-lb-close]') return this.hasAttribute('data-od-lb-close');
      if (part === '[data-od-copy-url]') return this.hasAttribute('data-od-copy-url');
      if (part === '[data-od-share-href][data-od-share-path]') return this.hasAttribute('data-od-share-href') && this.hasAttribute('data-od-share-path');
      if (part === '[data-od-slider-status]') return this.hasAttribute('data-od-slider-status');
      if (part === '[data-od-slide-dir="prev"]') return this.getAttribute('data-od-slide-dir') === 'prev';
      if (part === '[data-od-slide-dir="next"]') return this.getAttribute('data-od-slide-dir') === 'next';
      if (part === '[data-od-slide-to]') return this.hasAttribute('data-od-slide-to');
      if (part === '[data-od-slider-toggle]') return this.hasAttribute('data-od-slider-toggle');
      if (part === 'dialog.od-lightbox-dialog') return this.tagName === 'DIALOG' && this.classList.contains('od-lightbox-dialog');
      if (part === 'dialog[data-od-popup-dialog]') return this.tagName === 'DIALOG' && this.hasAttribute('data-od-popup-dialog');
      if (part === '[data-od-popup-close]') return this.hasAttribute('data-od-popup-close');
      if (part === '[data-od-popup-trigger]') return this.hasAttribute('data-od-popup-trigger');
      if (part === 'a[href]') return this.tagName === 'A' && this.hasAttribute('href');
      if (part === 'dialog[data-od-menu-drawer="1"]') return this.tagName === 'DIALOG' && this.getAttribute('data-od-menu-drawer') === '1';
      if (part === '.od-embed [data-od-embed-trigger]') return this.hasAttribute('data-od-embed-trigger') && Boolean(this.parentElement?.closest('.od-embed'));
      if (part === 'video[data-od-bg-video="1"]') return this.tagName === 'VIDEO' && this.getAttribute('data-od-bg-video') === '1';
      if (part === '[data-od-editable="1"]') return this.getAttribute('data-od-editable') === '1';
      if (['.od-toc', '.od-entry-content', '.od-embed'].includes(part)) return this.classList.contains(part.slice(1));
      if (part.startsWith('[data-od-cd-unit="') && part.endsWith('"]')) return this.getAttribute('data-od-cd-unit') === part.slice(18, -2);
      if (['[id]', '[data-od-toc]', '[data-od-toc-list]', '[data-od-countdown]', '[data-od-cd-grid]', '[data-od-cd-expired]', '[data-od-reveal]'].includes(part)) return this.hasAttribute(part.slice(1, -1));
      if (part === 'details.od-menu-sub[open]') return this.tagName === 'DETAILS' && this.classList.contains('od-menu-sub') && this.hasAttribute('open');
      if (part === 'details.od-menu-sub') return this.tagName === 'DETAILS' && this.classList.contains('od-menu-sub');
      if (part === 'dialog[open]') return this.tagName === 'DIALOG' && this.hasAttribute('open');
      if (part === 'summary a[href]') return this.tagName === 'A' && this.hasAttribute('href') && Boolean(this.parentElement?.closest('summary'));
      if (['summary', 'main', 'article', 'dialog', 'nav', 'header', 'footer', 'h2', 'h3', 'h4', 'video', 'audio'].includes(part)) return this.tagName === part.toUpperCase();
      return false;
    });
  }
  closest(sel) { let cur = this; while (cur) { if (cur.matches && cur.matches(sel)) return cur; cur = cur.parentElement; } return null; }
  querySelectorAll(sel) {
    const out = [];
    const walk = (n) => { for (const c of n.children) { if (c.matches && c.matches(sel)) out.push(c); walk(c); } };
    walk(this); return out;
  }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
  focus() { this.ownerDoc.activeElement = this; }
  select() {}
  getBoundingClientRect() { return this._rect; }
  scrollIntoView() {}
  scrollTo({ left }) { this.scrollLeft = left; }
  pause() { this.paused = true; }
  play() { this.played = true; return Promise.resolve(); }
}

function createEnv({ allowDiscrete = true, overlay = true, reduced = false, hash = '', useIO = false } = {}) {
  const root = new MockEl('html');
  const body = new MockEl('body', {}, root);
  const docListeners = new Map();
  const winListeners = new Map();
  const mqListeners = new Map();
  const activeTimers = new Set();
  const observers = [];
  let clipboardText = null;
  let execCopied = false;

  const doc = {
    readyState: 'complete',
    documentElement: root,
    body,
    activeElement: body,
    hidden: false,
    execCommand: (cmd) => { if (cmd === 'copy') { execCopied = true; return true; } return false; },
    createElement: (tag) => { const el = new MockEl(tag); el.ownerDoc = doc; return el; },
    getElementById: (id) => {
      const walk = (n) => { for (const c of n.children) { if (c.id === id) return c; const hit = walk(c); if (hit) return hit; } return null; };
      return walk(root);
    },
    querySelectorAll: (sel) => root.querySelectorAll(sel),
    querySelector: (sel) => root.querySelector(sel),
    addEventListener: (t, fn, options) => registerListener(docListeners, t, fn, options),
    dispatchEvent: (ev) => {
      const list = [...(docListeners.get(ev.type) || [])];
      for (const entry of list) if (entry.capture && !ev.propagationStopped) entry.fn(ev);
      for (const entry of list) if (!entry.capture && !ev.propagationStopped) entry.fn(ev);
      return !ev.defaultPrevented;
    },
  };
  body.ownerDoc = doc;
  root.ownerDoc = doc;

  const el = (tag, attrs, parent) => {
    const node = new MockEl(tag, attrs, parent);
    node.ownerDoc = doc;
    return node;
  };

  const win = {
    location: new URL('https://example.test/page' + hash),
    navigator: {
      clipboard: {
        writeText: async (text) => { clipboardText = text; },
      },
    },
    CSS: {
      supports: (p, v) => {
        if (p === 'order' && v === 'sibling-count()') return false;
        if (p === 'transition-behavior' && v === 'allow-discrete') return allowDiscrete;
        if (p === 'overlay' && v === 'auto') return overlay;
        return false;
      },
    },
    matchMedia: (q) => ({
      matches: String(q).includes('reduced-motion') ? reduced : false,
      addEventListener: (t, fn, o) => registerListener(mqListeners, t, fn, o),
    }),
    getComputedStyle: () => ({ direction: 'ltr' }),
    addEventListener: (t, fn, options) => registerListener(winListeners, t, fn, options),
    innerHeight: 800,
    setTimeout,
    clearTimeout,
    setInterval: (fn, ms) => { const id = setInterval(fn, ms); activeTimers.add(id); return id; },
    clearInterval: (id) => { activeTimers.delete(id); clearInterval(id); },
    Date,
    URL,
    Promise,
    AbortController,
  };
  if (useIO) {
    win.IntersectionObserver = class {
      constructor(cb) { this.cb = cb; this.observed = []; observers.push(this); }
      observe(target) { this.observed.push(target); }
      unobserve(target) { this.observed = this.observed.filter((x) => x !== target); }
      disconnect() { this.observed = []; }
      trigger(target, isIntersecting = true) { this.cb([{ target, isIntersecting }]); }
    };
  }
  win.document = doc;
  win.window = win;

  function makeEvent(type, target, extra = {}) {
    return {
      type,
      target,
      defaultPrevented: false,
      propagationStopped: false,
      button: 0,
      metaKey: false,
      ctrlKey: false,
      shiftKey: false,
      altKey: false,
      bubbles: true,
      preventDefault() { this.defaultPrevented = true; },
      stopPropagation() { this.propagationStopped = true; },
      ...extra,
    };
  }

  return {
    root,
    body,
    doc,
    win,
    el,
    makeEvent,
    listenerCounts: () => [...docListeners.values(), ...winListeners.values(), ...mqListeners.values()].map(listeners => listeners.length),
    observers,
    clearTimers: () => { for (const id of activeTimers) clearInterval(id); activeTimers.clear(); },
    emitMediaChange: (matches) => { for (const entry of mqListeners.get('change') || []) entry.fn({ matches }); },
    getClipboard: () => clipboardText,
    didExecCopy: () => execCopied,
    emitDocClick: (target, extra) => {
      const ev = makeEvent('click', target, extra);
      doc.dispatchEvent(ev);
      return ev;
    },
    emitWinEvent: (type) => {
      for (const entry of winListeners.get(type) || []) entry.fn({ type });
    },
  };
}

async function runTests() {
  const code = await readFile(sourcePath, 'utf8');

  // Test 1: Nested Tabs + RTL + beforematch + hash reveal
  {
    const env = createEnv({ hash: '#deep-anchor' });
    const outer = env.el('div', { 'data-od-tabs-root': '' }, env.body);
    const t0 = env.el('button', { role: 'tab', 'data-od-tab-index': '0', 'aria-selected': 'true', tabindex: '0' }, outer);
    const t1 = env.el('button', { role: 'tab', 'data-od-tab-index': '1', 'aria-selected': 'false', tabindex: '-1' }, outer);
    const p0 = env.el('div', { role: 'tabpanel', 'data-od-panel-index': '0', tabindex: '0' }, outer);
    const p1 = env.el('div', { role: 'tabpanel', 'data-od-panel-index': '1', hidden: 'until-found' }, outer);
    const inner = env.el('div', { 'data-od-tabs-root': '' }, p1);
    const it0 = env.el('button', { role: 'tab', 'data-od-tab-index': '0', 'aria-selected': 'true', tabindex: '0' }, inner);
    const it1 = env.el('button', { role: 'tab', 'data-od-tab-index': '1', 'aria-selected': 'false', tabindex: '-1' }, inner);
    const ip0 = env.el('div', { role: 'tabpanel', 'data-od-panel-index': '0', tabindex: '0' }, inner);
    const ip1 = env.el('div', { role: 'tabpanel', 'data-od-panel-index': '1', hidden: 'until-found' }, inner);
    env.el('span', { id: 'deep-anchor' }, ip1);

    vm.runInNewContext(code, { ...env.win, window: env.win, document: env.doc, navigator: env.win.navigator, CSS: env.win.CSS, URL });

    // Initial #deep-anchor reveals both outer p1 and inner ip1
    assert.equal(p1.hasAttribute('hidden'), false);
    assert.equal(ip1.hasAttribute('hidden'), false);
    assert.equal(p0.getAttribute('hidden'), 'until-found');
    assert.equal(t1.getAttribute('aria-selected'), 'true');
    assert.equal(it1.getAttribute('aria-selected'), 'true');

    // Keyboard navigation on outer tabs preserves inner tab state independently
    const keyEv = env.makeEvent('keydown', t1, { key: 'Home' });
    env.doc.dispatchEvent(keyEv);
    assert.equal(p0.hasAttribute('hidden'), false);
    assert.equal(t0.getAttribute('aria-selected'), 'true');
    assert.equal(p1.getAttribute('hidden'), 'until-found');
    assert.equal(it1.getAttribute('aria-selected'), 'true');
    assert.equal(ip1.hasAttribute('hidden'), false);

    // beforematch on hidden nested anchor re-opens both without error
    env.doc.dispatchEvent(env.makeEvent('beforematch', ip1));
    assert.equal(p1.hasAttribute('hidden'), false);
    assert.equal(ip1.hasAttribute('hidden'), false);
  }

  // Test 2: Slider finite focus redirect & order-loop CSS vars
  {
    const env = createEnv();
    const slider = env.el('section', {
      'data-od-slider-root': '',
      'data-od-slider-spv': '1',
      'data-od-slider-loop': 'true',
      'data-od-label-slide': 'Slide {n}/{total}',
    }, env.body);
    const prev = env.el('button', { 'data-od-slide-dir': 'prev' }, slider);
    const next = env.el('button', { 'data-od-slide-dir': 'next' }, slider);
    const track = env.el('div', { class: 'od-slider-track' }, slider);
    const s0 = env.el('div', { 'data-od-slide-index': '0' }, track); s0.offsetLeft = 0;
    const s1 = env.el('div', { 'data-od-slide-index': '1' }, track); s1.offsetLeft = 400;
    const s2 = env.el('div', { 'data-od-slide-index': '2' }, track); s2.offsetLeft = 800;
    const status = env.el('p', { 'data-od-slider-status': '' }, slider);

    // Finite multi-column slider for focus redirect check
    const finite = env.el('section', {
      'data-od-slider-root': '',
      'data-od-slider-spv': 'multi',
      'data-od-slider-loop': 'false',
    }, env.body);
    const fPrev = env.el('button', { 'data-od-slide-dir': 'prev' }, finite);
    const fNext = env.el('button', { 'data-od-slide-dir': 'next' }, finite);
    const fTrack = env.el('div', { class: 'od-slider-track' }, finite);
    env.el('div', { 'data-od-slide-index': '0' }, fTrack);
    const fs1 = env.el('div', { 'data-od-slide-index': '1' }, fTrack); fs1.offsetLeft = 300;

    vm.runInNewContext(code, { ...env.win, window: env.win, document: env.doc, navigator: env.win.navigator, CSS: env.win.CSS, URL });
    assert.equal(slider.style.props.get('--children-count'), '3');
    next.dispatchEvent(env.makeEvent('click', next));
    assert.equal(slider.style.props.get('--current'), '1');
    assert.equal(status.textContent, 'Slide 2/3');
    prev.dispatchEvent(env.makeEvent('click', prev));
    assert.equal(slider.style.props.get('--current'), '0');

    // Finite boundary disables fNext on last slide and redirects focus to fPrev
    fNext.focus();
    fNext.dispatchEvent(env.makeEvent('click', fNext));
    assert.equal(fNext.disabled, true);
    assert.equal(env.doc.activeElement, fPrev);
  }

  // Test 3: Gallery Lightbox regex + Share relative URL + Copy fallback
  {
    const env = createEnv();
    const validSrc = '/media/' + 'a'.repeat(64) + '/file?v=2';
    const uploadsSrc = '/uploads/2026/12/s1-bb3a0804.png';
    const gallery = env.el('div', { class: 'od-gallery' }, env.body);
    const trigValid = env.el('button', { 'data-od-lb-trigger': '', 'data-od-lb-src': validSrc, 'data-od-lb-alt': 'Hero' }, gallery);
    const trigUploads = env.el('button', { 'data-od-lb-trigger': '', 'data-od-lb-src': uploadsSrc, 'data-od-lb-alt': 'Upload' }, gallery);
    const trigBad = env.el('button', { 'data-od-lb-trigger': '', 'data-od-lb-src': '/api/admin/media/abc' }, gallery);
    const trigTraversal = env.el('button', { 'data-od-lb-trigger': '', 'data-od-lb-src': '/uploads/2026/12/bad..path.png' }, gallery);
    const lbDlg = env.el('dialog', { class: 'od-lightbox-dialog' }, gallery);
    lbDlg.showModal = function () { this.open = true; this.setAttribute('open', ''); };
    lbDlg.close = function () { this.open = false; this.removeAttribute('open'); this.dispatchEvent({ type: 'close' }); };
    const lbImg = env.el('img', { 'data-od-lb-img': '' }, lbDlg);

    const shareLink = env.el('a', {
      href: '#share',
      'data-od-share-href': 'https://example.invalid/?u=__OD_SHARE_URL__',
      'data-od-share-path': '/bai-viet/demo',
    }, env.body);
    const copyWrap = env.el('div', {}, env.body);
    const copyBtn = env.el('button', {
      'data-od-copy-url': '/bai-viet/demo',
      'data-od-copied-label': 'Đã chép',
    }, copyWrap);
    const copyStatus = env.el('span', { role: 'status' }, copyWrap);

    vm.runInNewContext(code, { ...env.win, window: env.win, document: env.doc, navigator: env.win.navigator, CSS: env.win.CSS, URL });

    // Rejects invalid /api/admin/media and malformed /uploads traversal src
    trigBad.dispatchEvent(env.makeEvent('click', trigBad));
    assert.equal(lbDlg.open, false);
    trigTraversal.dispatchEvent(env.makeEvent('click', trigTraversal));
    assert.equal(lbDlg.open, false);

    // Accepts valid /media/<64hex>/file?v=2 and canonical /uploads/YYYY/MM/... URLs
    trigUploads.dispatchEvent(env.makeEvent('click', trigUploads));
    assert.equal(lbDlg.open, true);
    assert.equal(lbImg.src, uploadsSrc);
    lbDlg.close();

    trigValid.dispatchEvent(env.makeEvent('click', trigValid));
    assert.equal(lbDlg.open, true);
    assert.equal(lbImg.src, validSrc);

    // Relative share link resolved with zero http:// constant in JS
    assert.equal(shareLink.getAttribute('href'), 'https://example.invalid/?u=' + encodeURIComponent('https://example.test/bai-viet/demo'));

    // Copy Link updates sibling role="status" and does not disable button
    env.emitDocClick(copyBtn);
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(env.getClipboard(), 'https://example.test/bai-viet/demo');
    assert.equal(copyBtn.disabled, false);
    assert.equal(copyBtn.getAttribute('data-copied'), '1');
    assert.equal(copyStatus.textContent.trim(), 'Đã chép');
  }

  // Test 4: Popup — #id trigger, same-doc guard, Firefox/Safari [data-closing] + closedby fallback, video pause, focus guard
  {
    const env = createEnv({ allowDiscrete: true, overlay: false, hash: '#promo' });
    const trigOther = env.el('a', { href: '/other-page#promo' }, env.body);
    const trigBlank = env.el('a', { href: '#promo', target: '_blank' }, env.body);
    const trigGood = env.el('a', { href: '#drawer-nav' }, env.body);

    const promoDlg = env.el('dialog', {
      id: 'od-popup-dlg-s1',
      'data-od-popup-dialog': 'promo',
      'data-od-popup-hash': 'true',
      'data-od-popup-backdrop-close': 'false',
    }, env.body);
    const navDlg = env.el('dialog', {
      id: 'od-popup-dlg-s2',
      'data-od-popup-dialog': 'drawer-nav',
      'data-od-popup-hash': 'false',
      'data-od-popup-backdrop-close': 'true',
    }, env.body);
    for (const d of [promoDlg, navDlg]) {
      let animResolve;
      d.showModal = function () { this.open = true; this.setAttribute('open', ''); };
      d.close = function () { this.open = false; this.removeAttribute('open'); this.dispatchEvent({ type: 'close' }); };
      d.getAnimations = () => [{ finished: new Promise((res) => { animResolve = res; d.__finishAnim = animResolve; }) }];
    }
    const navSurface = env.el('div', { class: 'od-popup-surface' }, navDlg);
    const navVid = env.el('video', {}, navSurface);
    const sectionLink = env.el('a', { href: '#features' }, navSurface);

    vm.runInNewContext(code, { ...env.win, window: env.win, document: env.doc, navigator: env.win.navigator, CSS: env.win.CSS, URL });

    // Open on hash when trigger === null: open without crashing on close
    assert.equal(promoDlg.open, true);

    // Other-page or target="_blank" links must NOT hijack navigation
    const otherEv = env.emitDocClick(trigOther);
    assert.equal(otherEv.defaultPrevented, false);
    const blankEv = env.emitDocClick(trigBlank);
    assert.equal(blankEv.defaultPrevented, false);

    // Clicking #drawer-nav closes promoDlg, opens navDlg, sets aria-expanded="true"
    trigGood.focus();
    const openEv = env.emitDocClick(trigGood);
    assert.equal(openEv.defaultPrevented, true);
    assert.equal(promoDlg.open, false);
    assert.equal(navDlg.open, true);
    assert.equal(trigGood.getAttribute('aria-expanded'), 'true');

    // Safari backdrop fallback when backdrop-close=true triggers [data-closing] (since overlay=false)
    navDlg.dispatchEvent(env.makeEvent('pointerdown', navDlg, { clientX: 10, clientY: 10 }));
    navDlg.dispatchEvent(env.makeEvent('pointerup', navDlg, { clientX: 10, clientY: 10 }));
    assert.equal(navDlg.dataset.closing, '1');
    assert.equal(navDlg.open, true);
    navDlg.__finishAnim();
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(navDlg.open, false);
    assert.equal(navVid.paused, true);
    assert.equal(trigGood.getAttribute('aria-expanded'), 'false');
    assert.equal(env.doc.activeElement, trigGood);

    // Re-open drawer, click internal #features link -> initiates drawer close cleanly without defaultPrevented
    env.emitDocClick(trigGood);
    assert.equal(navDlg.open, true);
    const secEv = env.emitDocClick(sectionLink);
    assert.equal(secEv.defaultPrevented, false);
    assert.equal(navDlg.dataset.closing, '1');
    navDlg.__finishAnim();
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(navDlg.open, false);
  }

  // Test 5: Menu Off-Canvas Drawer (summary a[href="#"], nav close skipFocus, mq change, pagehide)
  {
    const env = createEnv({ allowDiscrete: true, overlay: true });
    const trig = env.el('button', { 'data-od-popup-trigger': 'od-menu-m1' }, env.body);
    const dlg = env.el('dialog', { id: 'od-menu-dlg-m1', 'data-od-popup-dialog': 'od-menu-m1', 'data-od-menu-drawer': '1', 'data-od-popup-backdrop-close': 'true' }, env.body);
    dlg.showModal = function () { this.open = true; this.setAttribute('open', ''); };
    dlg.close = function () { this.open = false; this.removeAttribute('open'); this.dispatchEvent({ type: 'close' }); };
    const subWrap = env.el('details', {}, dlg);
    const sum = env.el('summary', {}, subWrap);
    const sumLink = env.el('a', { href: '#' }, sum);
    const navLink = env.el('a', { href: '/pricing' }, dlg);

    vm.runInNewContext(code, env.win);
    env.emitDocClick(trig);
    assert.equal(dlg.open, true);
    env.emitDocClick(sumLink);
    assert.equal(dlg.open, true);
    trig.focus();
    env.emitDocClick(navLink);
    assert.equal(dlg.open, false);
    assert.equal(env.doc.activeElement, trig);
    // Reopen -> matchMedia('(min-width: 768px)') change and pagehide close drawer
    env.emitDocClick(trig);
    assert.equal(dlg.open, true);
    env.emitMediaChange(true);
    assert.equal(dlg.open, false);
    env.emitDocClick(trig);
    assert.equal(dlg.open, true);
    env.emitWinEvent('pagehide');
    assert.equal(dlg.open, false);
  }

  // Test 6: TOC (.od-entry-content priority, exclusion, Vietnamese slugs, empty nav hide)
  {
    const env = createEnv();
    const toc = env.el('nav', { 'data-od-toc': '', 'data-od-toc-max': 'h4' }, env.body);
    const tocList = env.el('ol', { 'data-od-toc-list': '' }, toc);
    const hdr = env.el('header', {}, env.body);
    const hSkip = env.el('h2', {}, hdr); hSkip.textContent = 'Header Ignored';
    const entry = env.el('div', { class: 'od-entry-content' }, env.body);
    const h1 = env.el('h2', {}, entry); h1.textContent = 'Đánh Giá Thiết Kế';
    const h2 = env.el('h2', {}, entry); h2.textContent = 'Đánh Giá Thiết Kế';
    const h3 = env.el('h3', {}, entry); h3.textContent = 'Chi Tiết Lưới';
    const h4 = env.el('h4', {}, entry); h4.textContent = 'Mục Con';

    vm.runInNewContext(code, env.win);
    assert.equal(h1.id, 'danh-gia-thiet-ke');
    assert.equal(h2.id, 'danh-gia-thiet-ke-2');
    assert.equal(tocList.children.length, 4);
    assert.equal(tocList.children[2].className, 'pl-3');
    assert.equal(tocList.children[3].className, 'pl-6');

    // 0 headings hides <nav data-od-toc>
    const envEmpty = createEnv();
    const emptyNav = envEmpty.el('nav', { 'data-od-toc': '' }, envEmpty.body);
    envEmpty.el('ol', { 'data-od-toc-list': '' }, emptyNav);
    vm.runInNewContext(code, envEmpty.win);
    assert.equal(emptyNav.style.display, 'none');
  }

  // Test 7: Embed Click-to-Load Facade + Countdown + Reveal/Bg-Video
  {
    const env = createEnv({ useIO: true });
    const wrap = env.el('figure', { class: 'od-embed' }, env.body);
    const btn = env.el('button', { 'data-od-embed-trigger': '', 'data-od-embed-src': 'https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ', 'data-od-embed-title': 'Demo' }, wrap);
    const badBtn = env.el('button', { 'data-od-embed-trigger': '', 'data-od-embed-src': 'javascript:alert(1)' }, wrap);
    const outBtn = env.el('button', { 'data-od-embed-trigger': '', 'data-od-embed-src': 'https://example.test/x' }, env.body);

    const cdFuture = env.el('div', { 'data-od-countdown': '', 'data-od-cd-target': new Date(Date.now() + 90065000).toISOString() }, env.body);
    const cdGrid = env.el('div', { 'data-od-cd-grid': '' }, cdFuture);
    env.el('div', { 'data-od-cd-unit': 'd' }, cdGrid);
    const uH = env.el('div', { 'data-od-cd-unit': 'h' }, cdGrid);
    const cdExp = env.el('p', { 'data-od-cd-expired': '', class: 'hidden' }, cdFuture);

    const cdPast = env.el('div', { 'data-od-countdown': '', 'data-od-cd-target': '2020-01-01T00:00:00Z' }, env.body);
    const pastGrid = env.el('div', { 'data-od-cd-grid': '' }, cdPast);
    const pastExp = env.el('p', { 'data-od-cd-expired': '', class: 'hidden' }, cdPast);

    const vid = env.el('video', { 'data-od-bg-video': '1' }, env.body);
    const revAbove = env.el('section', { 'data-od-reveal': 'fade_up' }, env.body); revAbove._rect.top = 120;
    const revBelow = env.el('section', { 'data-od-reveal': 'fade_up' }, env.body); revBelow._rect.top = 1200;

    vm.runInNewContext(code, env.win);
    env.emitDocClick(badBtn);
    env.emitDocClick(outBtn);
    assert.equal(wrap.children.includes(badBtn), true);
    assert.equal(env.body.children.includes(outBtn), true);
    env.emitDocClick(btn);
    const iframe = wrap.children.find((c) => c.tagName === 'IFRAME');
    assert.ok(iframe && iframe.getAttribute('sandbox')?.includes('allow-scripts'));
    assert.equal(uH.textContent, '01');
    assert.equal(cdExp.classList.contains('hidden'), true);
    assert.equal(pastGrid.classList.contains('hidden'), true);
    assert.equal(pastExp.classList.contains('hidden'), false);
    assert.equal(vid.played, true);
    assert.equal(revAbove.hasAttribute('data-od-reveal-pending'), false);
    assert.equal(revBelow.getAttribute('data-od-reveal-pending'), '1');
    env.observers[0].trigger(revBelow, true);
    assert.equal(revBelow.hasAttribute('data-od-reveal-pending'), false);
    env.clearTimers();

    // Reduced motion + Studio preview keep everything immediately visible and video paused
    const envStudio = createEnv({ reduced: true });
    const studioVid = envStudio.el('video', { 'data-od-bg-video': '1' }, envStudio.body);
    envStudio.el('div', { 'data-od-editable': '1' }, envStudio.body);
    const studioRev = envStudio.el('section', { 'data-od-reveal': 'fade_up', 'data-od-reveal-pending': '1' }, envStudio.body);
    studioRev._rect.top = 1400;
    vm.runInNewContext(code, envStudio.win);
    assert.equal(studioVid.played, false);
    assert.equal(studioRev.hasAttribute('data-od-reveal-pending'), false);
  }

  {
    const env = createEnv({});
    vm.runInNewContext(code, env.win);
    assert.equal(typeof env.win.__odBlocksInit, 'function');
    const originalCounts = env.listenerCounts();
    env.win.__odBlocksInit(); env.win.__odBlocksInit();
    assert.deepEqual(env.listenerCounts(), originalCounts, 'rebind must replace global listeners rather than accumulate them');
  }

  // Test 9: Submenu dismissal (outside click, focusout/focusin, capture Escape inside <dialog open> vs document)
  {
    const env = createEnv({});
    const outsideBtn = env.el('button', {}, env.body);
    const nav = env.el('nav', { class: 'od-menu' }, env.body);
    const docSub = env.el('details', { class: 'od-menu-sub', open: '' }, nav);
    const docSum = env.el('summary', {}, docSub);
    const docSumLink = env.el('a', { href: '#' }, docSum);
    const docChildLink = env.el('a', { href: '/child' }, docSub);

    const dlg = env.el('dialog', { open: '' }, env.body);
    const dlgSub = env.el('details', { class: 'od-menu-sub', open: '' }, dlg);
    const dlgSum = env.el('summary', {}, dlgSub);
    const dlgChild = env.el('a', { href: '/nested' }, dlgSub);

    let bubbleDialogEscCount = 0;
    env.doc.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') bubbleDialogEscCount += 1;
    });

    vm.runInNewContext(code, { ...env.win, window: env.win, document: env.doc, navigator: env.win.navigator, CSS: env.win.CSS, URL });

    // First Escape inside open <dialog> closes inner dlgSub and stops propagation before bubble handler
    dlgChild.focus();
    const esc1 = env.makeEvent('keydown', dlgChild, { key: 'Escape' });
    env.doc.dispatchEvent(esc1);
    assert.equal(dlgSub.hasAttribute('open'), false);
    assert.equal(esc1.defaultPrevented, true);
    assert.equal(esc1.propagationStopped, true);
    assert.equal(env.doc.activeElement, dlgSum);
    assert.equal(bubbleDialogEscCount, 0);
    assert.equal(docSub.hasAttribute('open'), true);

    // Second Escape when no submenu is open inside <dialog> must NOT intercept dialog closing
    const esc2 = env.makeEvent('keydown', dlgSum, { key: 'Escape' });
    env.doc.dispatchEvent(esc2);
    assert.equal(esc2.defaultPrevented, false);
    assert.equal(esc2.propagationStopped, false);
    assert.equal(bubbleDialogEscCount, 1);

    // Document-level submenu Escape closes docSub & restores focus to summary
    dlg.removeAttribute('open');
    dlg.open = false;
    docChildLink.focus();
    const escDoc = env.makeEvent('keydown', docChildLink, { key: 'Escape' });
    env.doc.dispatchEvent(escDoc);
    assert.equal(docSub.hasAttribute('open'), false);
    assert.equal(escDoc.defaultPrevented, true);
    assert.equal(env.doc.activeElement, docSum);

    // Outside click & hash-only summary anchor click
    docSub.setAttribute('open', '');
    const hashClick = env.emitDocClick(docSumLink);
    assert.equal(hashClick.defaultPrevented, true);
    assert.equal(docSub.hasAttribute('open'), true);
    env.emitDocClick(outsideBtn);
    assert.equal(docSub.hasAttribute('open'), false);

    // focusin outside open submenu closes it
    docSub.setAttribute('open', '');
    env.doc.dispatchEvent(env.makeEvent('focusin', outsideBtn));
    assert.equal(docSub.hasAttribute('open'), false);
  }
  process.stdout.write('PASS test-public-blocks-js: 9/9 suites passed (Tabs, Slider, Lightbox+Share, Popup, Drawer, TOC, Embed+Countdown+Reveal, Rebind, Submenus)\n');
}

await runTests();
