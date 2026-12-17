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
    this.classList = {
      set: new Set((attrs.class || '').split(/\s+/).filter(Boolean)),
      add: (c) => this.classList.set.add(c),
      remove: (c) => this.classList.set.delete(c),
      contains: (c) => this.classList.set.has(c),
    };
    this.textContent = '';
    this.scrollLeft = 0;
    this.clientWidth = 300;
    this.scrollWidth = 300;
    this.elements = [];
    this.scrollHistory = [];
    if (parent) parent.children.push(this);
  }
  get className() {
    return [...this.classList.set].join(' ');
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
    c.parentElement = this;
    this.children.push(c);
    return c;
  }
  getAttribute(k) {
    return this.attributes.has(k) ? this.attributes.get(k) : null;
  }
  setAttribute(k, v) {
    this.attributes.set(k, String(v));
    if (k === 'class') this.classList.set = new Set(String(v).split(/\s+/).filter(Boolean));
  }
  removeAttribute(k) {
    this.attributes.delete(k);
  }
  hasAttribute(k) {
    return this.attributes.has(k);
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  dispatchEvent(ev) {
    ev.target = ev.target || this;
    for (const fn of [...(this.listeners.get(ev.type) || [])]) {
      fn(ev);
    }
    if (ev.bubbles && this.parentElement) this.parentElement.dispatchEvent(ev);
  }
  matches(sel) {
    return sel
      .split(',')
      .map((s) => s.trim())
      .some((part) => {
        if (part.startsWith('.')) return this.classList.contains(part.slice(1));
        if (part.startsWith('[') && part.endsWith(']')) {
          return this.hasAttribute(part.slice(1, -1));
        }
        return this.tagName === part.toUpperCase();
      });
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
    const out = [];
    const walk = (n) => {
      for (const c of n.children) {
        if (c.matches && c.matches(sel)) out.push(c);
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

async function runCommerceEnv({ locale = 'en', reducedMotion = false, sectionsFn }) {
  const html = new MockEl('html', { lang: locale });
  const body = new MockEl('body', {}, html);
  const cfg = new MockEl('script', { id: 'od-commerce-config', type: 'application/json' }, body);
  cfg.textContent = JSON.stringify({ locale });
  const docListeners = new Map();
  const winListeners = new Map();
  const intervals = [];
  let nextTimerId = 1;

  const document = {
    documentElement: html,
    body,
    getElementById(id) {
      if (id === 'od-commerce-config') return cfg;
      return null;
    },
    createElement(tag) {
      return new MockEl(tag);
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
  };

  const sandboxWindow = {
    document,
    location: { search: '' },
    URLSearchParams,
    localStorage: { getItem: () => null, setItem: () => {}, removeItem: () => {} },
    matchMedia: (q) => ({ matches: reducedMotion && q.includes('prefers-reduced-motion') }),
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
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
  return { ...built, docListeners, intervals, winListeners };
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
