/**
 * Unit tests for public commerce micro-JS helper opendash-commerce.js (`initProductSliders`).
 * Zero external runtime dependencies; mocks minimal DOM primitives.
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const adminDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(adminDir, '../..');
const sourcePath = join(repoRoot, 'cms/crates/opendash-server/src/builtin_themes/opendash-commerce.js');

class MockEl {
  constructor(tag, attrs = {}, parent = null) {
    this.tagName = tag.toUpperCase();
    this.attributes = new Map(Object.entries(attrs).map(([k, v]) => [k, String(v)]));
    this.children = [];
    this.parentElement = parent;
    this.listeners = new Map();
    this.dataset = {};
    this.style = {};
    this._classList = {
      set: new Set((attrs.class || '').split(/\s+/).filter(Boolean)),
      add: (c) => this._classList.set.add(c),
      remove: (c) => this._classList.set.delete(c),
      contains: (c) => this._classList.set.has(c),
      toggle: (c, force) => {
        if (force === undefined) {
          if (this._classList.set.has(c)) {
            this._classList.set.delete(c);
            return false;
          }
          this._classList.set.add(c);
          return true;
        }
        if (force) this._classList.set.add(c);
        else this._classList.set.delete(c);
        return Boolean(force);
      },
    };
    this.textContent = '';
    this._text = '';
    this.hidden = attrs.hidden !== undefined;
    this.disabled = attrs.disabled !== undefined;
    this.open = false;
    this.value = attrs.value != null ? String(attrs.value) : '';
    this.checked = attrs.checked !== undefined;
    this.name = attrs.name != null ? String(attrs.name) : '';
    this.type = attrs.type != null ? String(attrs.type) : '';
    this.min = attrs.min != null ? String(attrs.min) : '';
    this.max = attrs.max != null ? String(attrs.max) : '';
    this.scrollLeft = 0;
    this.clientWidth = 300;
    this.scrollWidth = 300;
    this.elements = [];
    this.scrollHistory = [];
    this._doc = parent ? parent._doc : null;
    if (parent) parent.children.push(this);
  }
  get classList() {
    return this._classList;
  }
  set classList(v) {
    this._classList = v;
  }
  get firstChild() {
    return this.children[0] || null;
  }
  get textContent() {
    if (this.children.length) return this.children.map((c) => c.textContent || '').join('');
    return this._text;
  }
  set textContent(v) {
    this.children.forEach((c) => {
      c.parentElement = null;
    });
    this.children = [];
    this._text = v == null ? '' : String(v);
  }
  get className() {
    return [...this._classList.set].join(' ');
  }
  set className(v) {
    this.setAttribute('class', v);
  }
  set innerHTML(v) {
    if (v === '') {
      this.children.forEach((c) => {
        c.parentElement = null;
      });
      this.children = [];
    }
  }
  appendChild(c) {
    const attachDoc = (node, doc) => {
      node._doc = doc;
      for (const ch of node.children || []) attachDoc(ch, doc);
    };
    c.parentElement = this;
    if (this._doc) attachDoc(c, this._doc);
    this._text = '';
    this.children.push(c);
    return c;
  }
  removeChild(c) {
    const idx = this.children.indexOf(c);
    if (idx !== -1) {
      this.children.splice(idx, 1);
      c.parentElement = null;
    }
    return c;
  }
  remove() {
    if (this.parentElement) this.parentElement.removeChild(this);
  }
  focus() {
    if (this._doc) this._doc.activeElement = this;
  }
  showModal() {
    this.open = true;
    this.setAttribute('open', '');
  }
  close() {
    const wasOpen = this.open || this.hasAttribute('open');
    this.open = false;
    this.removeAttribute('open');
    if (wasOpen) this.dispatchEvent({ type: 'close', bubbles: false });
  }
  getAttribute(k) {
    if (k === 'name' && this.name) return this.name;
    return this.attributes.has(k) ? this.attributes.get(k) : null;
  }
  setAttribute(k, v) {
    this.attributes.set(k, String(v));
    if (k === 'class') this._classList.set = new Set(String(v).split(/\s+/).filter(Boolean));
    if (k === 'name') this.name = String(v);
    if (k === 'value') this.value = String(v);
    if (k === 'hidden') this.hidden = true;
    if (k === 'disabled') this.disabled = true;
    if (k === 'open') this.open = true;
  }
  removeAttribute(k) {
    this.attributes.delete(k);
    if (k === 'hidden') this.hidden = false;
    if (k === 'disabled') this.disabled = false;
    if (k === 'open') this.open = false;
  }
  hasAttribute(k) {
    if (k === 'open' && this.open) return true;
    if (k === 'disabled' && this.disabled) return true;
    if (k === 'hidden' && this.hidden) return true;
    return this.attributes.has(k);
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  dispatchEvent(ev) {
    ev.target = ev.target || this;
    ev.preventDefault = ev.preventDefault || (() => { ev.defaultPrevented = true; });
    for (const fn of [...(this.listeners.get(ev.type) || [])]) {
      fn(ev);
    }
    if (ev.bubbles) {
      if (this.parentElement) this.parentElement.dispatchEvent(ev);
      else if (this._doc && typeof this._doc.dispatchEvent === 'function') this._doc.dispatchEvent(ev);
    }
  }
  matches(sel) {
    const matchSingle = (part) => {
      if (!part) return false;
      const notMatches = [];
      let stripped = part.replace(/:not\(([^)]+)\)/g, (_, inner) => {
        notMatches.push(inner.trim());
        return '';
      });
      for (const neg of notMatches) {
        if (matchSingle(neg)) return false;
      }
      let checkChecked = false;
      let checkEnabled = false;
      stripped = stripped.replace(/:checked\b/g, () => { checkChecked = true; return ''; });
      stripped = stripped.replace(/:enabled\b/g, () => { checkEnabled = true; return ''; });
      if (checkChecked && !this.checked) return false;
      if (checkEnabled && this.disabled) return false;
      const attrTokens = [];
      stripped = stripped.replace(/\[([^\]=]+)(?:=(?:"([^"]*)"|'([^']*)'|([^\]]*)))?\]/g, (_, k, q1, q2, q3) => {
        attrTokens.push([k.trim(), q1 !== undefined ? q1 : q2 !== undefined ? q2 : q3 !== undefined ? q3 : null]);
        return '';
      });
      for (const [ak, av] of attrTokens) {
        if (av === null) {
          if (!this.hasAttribute(ak)) return false;
        } else if (this.getAttribute(ak) !== av) {
          return false;
        }
      }
      const clsTokens = [];
      stripped = stripped.replace(/\.([a-zA-Z0-9_-]+)/g, (_, c) => {
        clsTokens.push(c);
        return '';
      });
      for (const c of clsTokens) {
        if (!this._classList.contains(c)) return false;
      }
      const tagPart = stripped.trim();
      if (tagPart && tagPart !== '*' && this.tagName !== tagPart.toUpperCase()) return false;
      return Boolean(tagPart || clsTokens.length || attrTokens.length || checkChecked || checkEnabled);
    };
    return sel
      .split(',')
      .map((s) => s.trim())
      .some(matchSingle);
  }
  closest(sel) {
    let cur = this;
    while (cur) {
      if (cur.matches && cur.matches(sel)) return cur;
      cur = cur.parentElement;
    }
    return null;
  }
  querySelectorAll(sel) {
    const parts = sel.split(',').map((s) => s.trim()).filter(Boolean);
    const out = [];
    const seen = new Set();
    const walk = (n) => {
      for (const c of n.children || []) {
        if (c.matches) {
          for (const p of parts) {
            if (p.includes(' ')) {
              const segs = p.split(/\s+/);
              const last = segs[segs.length - 1];
              const anc = segs.slice(0, -1).join(' ');
              if (c.matches(last) && c.parentElement && c.parentElement.closest(anc)) {
                if (!seen.has(c)) { seen.add(c); out.push(c); }
              }
            } else if (c.matches(p)) {
              if (!seen.has(c)) { seen.add(c); out.push(c); }
            }
          }
        }
        walk(c);
      }
    };
    walk(this);
    return out;
  }
  querySelector(sel) {
    return this.querySelectorAll(sel)[0] || null;
  }
  scrollTo({ left, behavior }) {
    const max = Math.max(0, this.scrollWidth - this.clientWidth);
    this.scrollLeft = Math.max(0, Math.min(max, left));
    this.scrollHistory.push({ type: 'scrollTo', left: this.scrollLeft, behavior });
    this.dispatchEvent({ type: 'scroll', bubbles: false });
  }
  scrollBy({ left, behavior }) {
    this.scrollTo({ left: this.scrollLeft + left, behavior });
  }
}

async function runCommerceEnv({
  locale = 'en',
  reducedMotion = false,
  initialCookie = '',
  initialStorage = {},
  labels = {},
  fetchHandler = null,
  sectionsFn,
}) {
  const html = new MockEl('html', { lang: locale });
  const body = new MockEl('body', {}, html);
  const cfg = new MockEl('script', { id: 'od-commerce-config', type: 'application/json' }, body);
  cfg.textContent = JSON.stringify({ locale, account_url: '/account', checkout_url: '/checkout', labels });
  const docListeners = new Map();
  const winListeners = new Map();
  const intervals = [];
  const fetchCalls = [];
  const reloads = [];
  const navigations = [];
  const storageMap = new Map(Object.entries(initialStorage).map(([k, v]) => [k, String(v)]));
  const cookieMap = new Map();
  const applyCookieString = (raw) => {
    const parts = String(raw || '').split(';');
    const first = (parts[0] || '').trim();
    const eq = first.indexOf('=');
    if (eq === -1) return;
    const name = first.slice(0, eq).trim();
    const val = first.slice(eq + 1).trim();
    const isMaxAgeZero = parts.slice(1).some((p) => p.trim().toLowerCase() === 'max-age=0');
    if (isMaxAgeZero || val === '') cookieMap.delete(name);
    else cookieMap.set(name, val);
  };
  if (initialCookie) {
    for (const seg of String(initialCookie).split(';')) applyCookieString(seg);
  }
  let nextTimerId = 1;
  let clockOffset = 0;
  const RealDate = Date;
  function MockDate(...args) {
    if (args.length === 0) return new RealDate(RealDate.now() + clockOffset);
    return new RealDate(...args);
  }
  MockDate.now = () => RealDate.now() + clockOffset;
  MockDate.parse = RealDate.parse;
  MockDate.prototype = RealDate.prototype;

  const document = {
    documentElement: html,
    body,
    activeElement: body,
    get cookie() {
      return [...cookieMap.entries()].map(([k, v]) => `${k}=${v}`).join('; ');
    },
    set cookie(v) {
      applyCookieString(v);
    },
    getElementById(id) {
      if (id === 'od-commerce-config') return cfg;
      const walk = (n) => {
        for (const c of n.children || []) {
          if (c.getAttribute && c.getAttribute('id') === id) return c;
          const found = walk(c);
          if (found) return found;
        }
        return null;
      };
      return walk(body);
    },
    createElement(tag) {
      const el = new MockEl(tag);
      el._doc = document;
      return el;
    },
    createTextNode(t) {
      return new MockEl('#text', {});
    },
    contains(node) {
      let cur = node;
      while (cur) {
        if (cur === body || cur === html) return true;
        cur = cur.parentElement;
      }
      return false;
    },
    querySelectorAll(sel) {
      return body.querySelectorAll(sel);
    },
    querySelector(sel) {
      return body.querySelector(sel);
    },
    addEventListener(type, fn) {
      if (!docListeners.has(type)) docListeners.set(type, []);
      docListeners.get(type).push(fn);
    },
    dispatchEvent(ev) {
      for (const fn of [...(docListeners.get(ev.type) || [])]) {
        fn(ev);
      }
    },
  };
  document.createTextNode = (t) => {
    const n = new MockEl('#text', {});
    n._text = String(t || '');
    return n;
  };
  html._doc = document;
  body._doc = document;
  cfg._doc = document;

  const sandboxWindow = {
    document,
    Date: MockDate,
    encodeURIComponent,
    decodeURIComponent,
    Number,
    Math,
    JSON,
    URLSearchParams,
    location: {
      search: '',
      reload: () => reloads.push(true),
      assign: (u) => navigations.push(u),
    },
    localStorage: {
      getItem: (k) => (storageMap.has(k) ? storageMap.get(k) : null),
      setItem: (k, v) => storageMap.set(k, String(v)),
      removeItem: (k) => storageMap.delete(k),
    },
    fetch: async (url, opts = {}) => {
      fetchCalls.push({ url, opts });
      if (fetchHandler) {
        const res = await fetchHandler(url, opts);
        const status = res.status ?? 200;
        const bodyObj = res.body ?? {};
        const ok = status >= 200 && status < 300;
        return {
          ok,
          status,
          headers: { get: () => 'application/json', has: () => false },
          text: async () => (typeof bodyObj === 'string' ? bodyObj : JSON.stringify(bodyObj)),
          json: async () => bodyObj,
        };
      }
      return {
        ok: true,
        status: 200,
        headers: { get: () => 'application/json', has: () => false },
        text: async () => '{}',
        json: async () => ({}),
      };
    },
    Event: class Event {
      constructor(type, init = {}) {
        this.type = type;
        this.bubbles = Boolean(init.bubbles);
      }
    },
    FormData: class FormData {
      constructor(form) {
        this._map = new Map();
        for (const el of form.querySelectorAll('input, select, textarea')) {
          const name = el.getAttribute('name') || el.name;
          if (!name || el.disabled) continue;
          if ((el.type === 'radio' || el.type === 'checkbox') && !el.checked) continue;
          this._map.set(name, el.value ?? '');
        }
      }
      get(k) {
        return this._map.has(k) ? this._map.get(k) : null;
      }
    },
    matchMedia: (q) => ({ matches: reducedMotion && q.includes('prefers-reduced-motion'), addEventListener: () => {} }),
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
    },
    dispatchEvent(ev) {
      for (const fn of [...(winListeners.get(ev.type) || [])]) fn(ev);
    },
    setInterval(fn, ms) {
      const entry = { id: nextTimerId++, fn, ms, cleared: false };
      intervals.push(entry);
      return entry.id;
    },
    clearInterval(id) {
      const found = intervals.find((e) => e.id === id);
      if (found) found.cleared = true;
    },
    setTimeout,
    clearTimeout,
    CustomEvent: class CustomEvent {
      constructor(type, init = {}) {
        this.type = type;
        this.detail = init.detail;
      }
    },
  };
  sandboxWindow.window = sandboxWindow;

  const built = sectionsFn(body);
  const code = await readFile(sourcePath, 'utf8');
  vm.runInNewContext(code, sandboxWindow, { filename: 'opendash-commerce.js' });
  for (const fn of docListeners.get('DOMContentLoaded') || []) {
    fn({ type: 'DOMContentLoaded' });
  }
  const flush = async () => {
    for (let i = 0; i < 4; i++) await new Promise((r) => setTimeout(r, 0));
  };
  await flush();
  return {
    ...built,
    body,
    document,
    docListeners,
    intervals,
    winListeners,
    fetchCalls,
    storageMap,
    reloads,
    navigations,
    flush,
    advanceTime: (ms) => {
      clockOffset += ms;
    },
  };
}

{
  // Multi-column category slider: 4 items in 3 cols (scrollWidth=400, clientWidth=300, maxScroll=100).
  const { track, dotsHost, prevBtn, nextBtn, intervals } = await runCommerceEnv({
    locale: 'vi',
    sectionsFn(body) {
      const sec = new MockEl('section', { class: 'od-product-categories min-w-0' }, body);
      const prevBtn = new MockEl('button', { type: 'button', 'data-od-slider-prev': '' }, sec);
      const nextBtn = new MockEl('button', { type: 'button', 'data-od-slider-next': '' }, sec);
      const track = new MockEl(
        'div',
        {
          class: 'od-product-slider',
          'data-od-product-slider': '',
          'data-loop': 'false',
          'data-autoplay': '3',
          'data-show-dots': 'true',
        },
        sec
      );
      track.clientWidth = 300;
      track.scrollWidth = 400;
      const dotsHost = new MockEl('div', { class: 'od-slider-dots', 'data-od-slider-dots': '' }, sec);
      return { sec, track, dotsHost, prevBtn, nextBtn };
    },
  });

  assert.equal(track.dataset.odSliderInit, '1');
  assert.equal(dotsHost.children.length, 2);
  assert.equal(dotsHost.children[0].getAttribute('aria-label'), 'Trang 1');
  assert.equal(dotsHost.children[1].getAttribute('aria-label'), 'Trang 2');
  assert.equal(dotsHost.children[0].getAttribute('aria-current'), 'true');
  assert.equal(dotsHost.children[1].getAttribute('aria-current'), null);

  // Clicking dot 2 scrolls to maxScroll (100) and highlights dot 2!
  dotsHost.children[1].dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(track.scrollLeft, 100);
  assert.equal(dotsHost.children[1].getAttribute('aria-current'), 'true');
  assert.equal(dotsHost.children[0].getAttribute('aria-current'), null);

  // Manual Prev returns to 0 cleanly; Next returns to 100.
  prevBtn.dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(track.scrollLeft, 0);
  nextBtn.dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(track.scrollLeft, 100);

  // With loop=false, autoplay stops cleanly once already at maxScroll.
  assert.equal(intervals.length, 1);
  assert.equal(intervals[0].cleared, false);
  intervals[0].fn();
  assert.equal(intervals[0].cleared, true);
}

{
  // Loop=true + reducedMotion=true disables autoplay and sets behavior: 'auto'.
  const { track, prevBtn, nextBtn, dotsHost, intervals } = await runCommerceEnv({
    locale: 'en',
    reducedMotion: true,
    sectionsFn(body) {
      const sec = new MockEl('section', { class: 'od-product-categories min-w-0' }, body);
      const prevBtn = new MockEl('button', { type: 'button', 'data-od-slider-prev': '' }, sec);
      const nextBtn = new MockEl('button', { type: 'button', 'data-od-slider-next': '' }, sec);
      const track = new MockEl(
        'div',
        {
          class: 'od-product-slider',
          'data-od-product-slider': '',
          'data-loop': 'true',
          'data-autoplay': '5',
          'data-show-dots': 'true',
        },
        sec
      );
      track.clientWidth = 300;
      track.scrollWidth = 900;
      const dotsHost = new MockEl('div', { class: 'od-slider-dots', 'data-od-slider-dots': '' }, sec);
      return { sec, track, prevBtn, nextBtn, dotsHost };
    },
  });

  assert.equal(intervals.length, 0, 'reducedMotion must disable autoplay intervals');
  assert.equal(dotsHost.children.length, 3);
  assert.equal(dotsHost.children[0].getAttribute('aria-label'), 'Slide 1');
  prevBtn.dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(track.scrollLeft, 600, 'Prev at start with loop=true wraps to maxScroll');
  assert.equal(track.scrollHistory.at(-1).behavior, 'auto');
  nextBtn.dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(track.scrollLeft, 0, 'Next at maxScroll with loop=true wraps to 0');
}

console.log('test-public-commerce-js: all slider suites passed');

{
  // Wave 3 #1: Anonymous boot with no od_customer_logged_in cookie makes zero wishlist/me calls,
  // and guest wishlist toggles & 100-item cap work without exceeding 100.
  const fullGuest = Array.from({ length: 100 }, (_, i) => ({ entry_id: 1000 + i, variant_id: null }));
  const env1 = await runCommerceEnv({
    locale: 'en',
    initialCookie: '',
    initialStorage: { od_wishlist_v1: JSON.stringify(fullGuest) },
    labels: { wishlist_limit_reached: 'Max 100 items!' },
    sectionsFn(body) {
      const badge = new MockEl('button', { type: 'button', 'data-od-wishlist-badge': '', 'data-od-wishlist-trigger': 'drawer' }, body);
      const count = new MockEl('span', { 'data-od-wishlist-badge-count': '' }, badge);
      const overBtn = new MockEl('button', { type: 'button', 'data-od-wishlist-toggle': '', 'data-entry-id': '9999' }, body);
      const existingBtn = new MockEl('button', { type: 'button', 'data-od-wishlist-toggle': '', 'data-entry-id': '1000' }, body);
      return { badge, count, overBtn, existingBtn };
    },
  });
  assert.equal(env1.fetchCalls.length, 0, 'anonymous boot must emit zero customer/wishlist API calls');
  assert.equal(env1.count.textContent, '100');
  assert.equal(env1.existingBtn.getAttribute('aria-pressed'), 'true');
  assert.equal(env1.overBtn.getAttribute('aria-pressed'), 'false');

  // Attempt to add 101st item must block and keep length === 100.
  env1.badge.dispatchEvent({ type: 'click', bubbles: true });
  await env1.flush();
  env1.overBtn.dispatchEvent({ type: 'click', bubbles: true });
  await env1.flush();
  assert.equal(JSON.parse(env1.storageMap.get('od_wishlist_v1')).length, 100);
  const drawerMsg = env1.body.querySelector('[data-od-wishlist-msg]');
  assert.equal(drawerMsg.textContent, 'Max 100 items!');

  // Removing an existing item drops count to 99 and flips aria-pressed to false.
  env1.existingBtn.dispatchEvent({ type: 'click', bubbles: true });
  await env1.flush();
  assert.equal(JSON.parse(env1.storageMap.get('od_wishlist_v1')).length, 99);
  assert.equal(env1.existingBtn.getAttribute('aria-pressed'), 'false');
  assert.equal(env1.count.textContent, '99');
}

{
  // Wave 3 #2 & #3: apiJson header merge + login/register auto-merge (only clearing od_wishlist_v1 on 200)
  // + logout clearing cookie hint while preserving od_compare_v1.
  let mergeShouldFail = true;
  const guestWl = [{ entry_id: 10, variant_id: 20 }];
  const envFail = await runCommerceEnv({
    locale: 'en',
    initialStorage: {
      od_wishlist_v1: JSON.stringify(guestWl),
      od_compare_v1: JSON.stringify([10, 11]),
    },
    fetchHandler: async (url) => {
      if (url.startsWith('/api/customer/login')) {
        return { status: 200, body: { customer: { id: 1 }, csrf_token: 'csrf-tok-1' } };
      }
      if (url.startsWith('/api/public/commerce/account/wishlist/merge')) {
        if (mergeShouldFail) return { status: 500, body: { error: 'boom' } };
        return { status: 200, body: { merged_count: 1, skipped_count: 0, items: [], total: 1 } };
      }
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const acct = new MockEl('section', { 'data-od-account-page': 'account' }, body);
      const loginForm = new MockEl('form', { 'data-od-customer-login': '' }, acct);
      new MockEl('input', { name: 'email', value: 'a@b.com' }, loginForm);
      new MockEl('input', { name: 'password', value: 'secret12345' }, loginForm);
      return { loginForm };
    },
  });
  envFail.loginForm.dispatchEvent({ type: 'submit', bubbles: true });
  await envFail.flush();
  assert.ok(envFail.storageMap.has('od_wishlist_v1'), 'failed merge must NOT clear guest wishlist');
  assert.equal(envFail.reloads.length, 1);

  mergeShouldFail = false;
  const envOk = await runCommerceEnv({
    locale: 'en',
    initialCookie: 'od_customer_logged_in=1',
    initialStorage: {
      od_wishlist_v1: JSON.stringify(guestWl),
      od_compare_v1: JSON.stringify([10, 11]),
    },
    fetchHandler: async (url) => {
      if (url.startsWith('/api/public/commerce/account/wishlist/merge')) {
        return {
          status: 200,
          body: { merged_count: 1, skipped_count: 0, items: [{ entry_id: 10, variant_id: 20, product: { entry_id: 10, title: 'Cap', price_formatted: '99k' } }], total: 1 },
        };
      }
      if (url === '/api/customer/me') return { status: 200, body: { csrf_token: 'csrf-tok-2' } };
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const acct = new MockEl('section', { 'data-od-account-page': 'account' }, body);
      const logoutBtn = new MockEl('button', { type: 'button', 'data-od-customer-logout': '' }, acct);
      const badge = new MockEl('span', { 'data-od-wishlist-badge-count': '' }, body);
      return { logoutBtn, badge };
    },
  });
  const mergeCall = envOk.fetchCalls.find((c) => c.url.includes('/wishlist/merge'));
  assert.ok(mergeCall, 'boot with od_customer_logged_in=1 & guest wishlist must auto-merge');
  assert.equal(mergeCall.opts.headers['Content-Type'], 'application/json');
  assert.equal(mergeCall.opts.headers['x-customer-csrf'], 'csrf-tok-2');
  assert.equal(envOk.storageMap.has('od_wishlist_v1'), false, '200 OK merge clears od_wishlist_v1');
  assert.equal(envOk.badge.textContent, '1');

  envOk.logoutBtn.dispatchEvent({ type: 'click', bubbles: true });
  await envOk.flush();
  const logoutCall = envOk.fetchCalls.find((c) => c.url === '/api/customer/logout');
  assert.equal(logoutCall.opts.headers['x-customer-csrf'], 'csrf-tok-2');
  assert.equal(envOk.document.cookie, '');
  assert.equal(envOk.storageMap.get('od_compare_v1'), '[10,11]', 'logout preserves od_compare_v1');
}

{
  // Wave 3 #4: Compare 4-item limit + modal attribute table rendering + pruning omitted IDs.
  const envCmp = await runCommerceEnv({
    locale: 'en',
    labels: { compare_limit_reached: 'Max 4 compare!' },
    fetchHandler: async (url) => {
      if (url.startsWith('/api/public/commerce/products/batch')) {
        return {
          status: 200,
          body: {
            items: [
              { entry_id: 1, title: 'A <script>', url: '/a', price_formatted: '$10', in_stock: true, default_sku: 'SKU1', categories: [{ name: 'Tops' }], attributes: [{ code: 'mat', name: 'Material', unit: null, values: ['Cotton'] }] },
              { entry_id: 2, title: 'B', url: '/b', price_formatted: '$20', in_stock: false, default_sku: 'SKU2', categories: [], attributes: [{ code: 'wt', name: 'Weight', unit: 'g', values: ['120'] }] },
            ],
          },
        };
      }
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const btns = [1, 2, 3, 4, 5].map((id) => new MockEl('button', { type: 'button', 'data-od-compare-toggle': '', 'data-entry-id': String(id) }, body));
      return { btns };
    },
  });
  for (const b of envCmp.btns) b.dispatchEvent({ type: 'click', bubbles: true });
  await envCmp.flush();
  assert.deepEqual(JSON.parse(envCmp.storageMap.get('od_compare_v1')), [1, 2, 3, 4]);
  assert.equal(envCmp.body.querySelector('[data-od-compare-status]').textContent, 'Max 4 compare!');
  const openBtn = envCmp.body.querySelector('[data-od-compare-open]');
  openBtn.dispatchEvent({ type: 'click', bubbles: true });
  await envCmp.flush();
  const table = envCmp.body.querySelector('table.od-compare-table');
  assert.ok(table, 'compare modal renders comparison table');
  assert.ok(table.textContent.includes('A <script>'));
  assert.ok(table.textContent.includes('Weight (g)'));
  assert.deepEqual(JSON.parse(envCmp.storageMap.get('od_compare_v1')), [1, 2], 'prunes draft/missing IDs returned omitted by /batch');
}

{
  // Wave 3 #5: Quick View variant switching + Escape focus restoration.
  const envQv = await runCommerceEnv({
    locale: 'en',
    fetchHandler: async (url) => {
      if (url.startsWith('/api/public/commerce/products/11')) {
        return {
          status: 200,
          body: {
            product: {
              entry_id: 11,
              title: 'Quick Shirt',
              url: '/shop/quick-shirt',
              currency: { code: 'USD', symbol: '$', symbol_position: 'before', decimal_digits: 2, thousand_sep: ',', decimal_sep: '.' },
              sales_count: 5,
              options: [{ position: 0, name: 'Size', values: ['S', 'M'] }],
              variants: [
                { id: 101, sku: 'QS-S', option1: 'S', price_minor: 1000, price_formatted: '$10.00', in_stock: true, available_qty: 5, is_default: true },
                { id: 102, sku: 'QS-M', option1: 'M', price_minor: 1500, price_formatted: '$15.00', in_stock: true, available_qty: 3, is_default: false },
              ],
            },
          },
        };
      }
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const qvBtn = new MockEl('button', { type: 'button', 'data-od-quick-view': '11' }, body);
      return { qvBtn };
    },
  });
  envQv.qvBtn.focus();
  envQv.qvBtn.dispatchEvent({ type: 'click', bubbles: true });
  await envQv.flush();
  const dlg = envQv.body.querySelector('dialog[data-od-quick-view-dialog]');
  assert.equal(dlg.open, true);
  assert.equal(dlg.querySelector('[data-od-price]').textContent, '$10.00');
  const mOpt = dlg.querySelector('[data-od-opt-idx="0"][data-od-opt-val="M"]');
  mOpt.dispatchEvent({ type: 'click', bubbles: true });
  assert.equal(dlg.querySelector('[data-od-price]').textContent, '$15.00');
  assert.equal(dlg.querySelector('[data-od-sku]').textContent, 'QS-M');
  assert.equal(dlg.querySelector('[data-od-wishlist-toggle]').getAttribute('data-variant-id'), '102');

  dlg.dispatchEvent({ type: 'keydown', key: 'Escape', bubbles: false });
  assert.equal(dlg.open, false);
  assert.equal(envQv.document.activeElement, envQv.qvBtn, 'Escape must restore focus back to quick-view trigger');
}

{
  // Wave 3 #6: Flash Sale countdown expiry reverts price cleanly & calls /batch, then clears interval.
  const futureIso = new Date(Date.now() + 2500).toISOString();
  const envFs = await runCommerceEnv({
    locale: 'en',
    fetchHandler: async (url) => {
      if (url.startsWith('/api/public/commerce/products/batch')) {
        return {
          status: 200,
          body: { items: [{ entry_id: 77, price_formatted: '300.000 ₫', in_stock: true, discount_percent: null, active_flash_sale: null }] },
        };
      }
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const card = new MockEl('article', { class: 'od-product-card' }, body);
      const badge = new MockEl('span', { class: 'od-status-badge od-badge-flash', 'data-od-flash-sale-badge': '' }, card);
      const time = new MockEl('time', { 'data-entry-id': '77', 'data-od-countdown-end': futureIso, 'data-regular-price': '300.000 ₫' }, card);
      const priceDiv = new MockEl('div', { class: 'text-sm font-semibold tabular-nums' }, card);
      priceDiv.textContent = '199.000 ₫';
      return { card, badge, time, priceDiv };
    },
  });
  const fsTimer = envFs.intervals.find((i) => !i.cleared);
  assert.ok(fsTimer, 'active countdown starts 1s interval');
  envFs.advanceTime(4000);
  fsTimer.fn();
  await envFs.flush();
  assert.equal(envFs.badge.hidden, true);
  assert.equal(envFs.priceDiv.textContent, '300.000 ₫');
  assert.equal(fsTimer.cleared, true, 'interval clears once zero countdowns remain');
  assert.ok(envFs.fetchCalls.some((c) => c.url.includes('/api/public/commerce/products/batch?ids=77')));
}

{
  // Wave 3 #7: Checkout sends expected_total_minor, recovers cleanly from 409 price_changed,
  // and regenerates a fresh idempotency_key on subsequent submit.
  const checkoutBodies = [];
  const envChk = await runCommerceEnv({
    locale: 'en',
    labels: { price_changed_retry: 'Prices updated, please confirm again.' },
    fetchHandler: async (url, opts) => {
      if (url === '/api/public/commerce/checkout/reserve') return { status: 200, body: { checkout_token: 'resv-1' } };
      if (url === '/api/public/commerce/shipping-quote') return { status: 200, body: { rates: [{ rate_id: 5, label: 'Std', amount_minor: 30000 }] } };
      if (url === '/api/public/commerce/checkout') {
        const body = JSON.parse(opts.body);
        checkoutBodies.push(body);
        if (checkoutBodies.length === 1) {
          return {
            status: 409,
            body: {
              code: 'price_changed',
              message: 'Expired flash sale',
              updated_total_minor: 180000,
              updated_total_formatted: '180.000 đ',
              cart: { total_minor: 150000, item_count: 1, items: [], currency: { code: 'VND', symbol: 'đ', symbol_position: 'after', decimal_digits: 0, thousand_sep: '.' } },
            },
          };
        }
        return { status: 201, body: { order_number: 'OD-100', redirect_url: '/order-received?order=OD-100' } };
      }
      return { status: 200, body: {} };
    },
    sectionsFn(body) {
      const sec = new MockEl('section', { 'data-od-transaction': 'checkout', 'data-working': 'Working...' }, body);
      const form = new MockEl('form', { 'data-od-checkout-form': '', 'data-od-managed-form': '' }, sec);
      new MockEl('input', { name: 'customer_name', value: 'An' }, form);
      new MockEl('input', { name: 'customer_phone', value: '0901234567' }, form);
      new MockEl('input', { name: 'address_line1', value: '1 Le Loi' }, form);
      new MockEl('input', { name: 'city_or_province', value: 'HCM' }, form);
      const country = new MockEl('select', { name: 'country_code', value: 'VN' }, form);
      const ratesWrap = new MockEl('div', { 'data-od-shipping-rates': '', 'data-country': 'VN' }, form);
      ratesWrap.dataset.country = 'VN';
      new MockEl('input', { type: 'radio', name: 'shipping_rate_id', value: '5', 'data-od-rate-amount': '30000', checked: '' }, ratesWrap);
      new MockEl('input', { type: 'radio', name: 'payment_method', value: 'cod', checked: '' }, form);
      const summary = new MockEl('aside', {
        'data-od-checkout-summary': '',
        'data-base-total': '100000',
        'data-requires-shipping': '1',
        'data-currency': JSON.stringify({ code: 'VND', symbol: 'đ', symbol_position: 'after', decimal_digits: 0, thousand_sep: '.' }),
      }, form);
      const totalEl = new MockEl('dd', { 'data-od-summary-total': '' }, summary);
      const msgEl = new MockEl('p', { 'data-od-checkout-msg': '' }, form);
      const submitBtn = new MockEl('button', { type: 'submit' }, form);
      return { form, summary, totalEl, msgEl, submitBtn, country };
    },
  });
  envChk.form.dispatchEvent({ type: 'submit', bubbles: true });
  await envChk.flush();
  assert.equal(checkoutBodies[0].expected_total_minor, 130000);
  assert.equal(envChk.summary.getAttribute('data-base-total'), '150000');
  assert.equal(envChk.totalEl.textContent, '180.000 đ');
  assert.equal(envChk.msgEl.textContent, 'Prices updated, please confirm again.');
  assert.equal(envChk.submitBtn.disabled, false);

  envChk.form.dispatchEvent({ type: 'submit', bubbles: true });
  await envChk.flush();
  assert.equal(checkoutBodies.length, 2);
  assert.equal(checkoutBodies[1].expected_total_minor, 180000);
  assert.notEqual(checkoutBodies[1].idempotency_key, checkoutBodies[0].idempotency_key, '409 price_changed recovery must regenerate idempotency_key');
}

console.log('test-public-commerce-js: all Wave 3 JS suites passed');
