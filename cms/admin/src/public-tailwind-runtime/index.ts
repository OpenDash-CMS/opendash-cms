import { compile } from 'tailwindcss';
import { OPENDASH_BASE_CSS, VIRTUAL_STYLESHEETS } from 'virtual:od-tailwind-assets';

interface RuntimeWindow extends Window {
  __odTailwindRuntime?: {
    rebuild: () => Promise<void>;
    compileForMarkup?: (authorCssChunks: string[], candidates: string[]) => Promise<string>;
  };
}

interface CachedCompiler {
  sourceKey: string;
  candidates: Set<string>;
  build: (candidates: string[]) => string;
}

type BuildCssFn = (candidates: string[]) => string;

const STYLE_SELECTOR = 'style[type="text/tailwindcss"]';
const OUTPUT_ATTR = 'data-od-tailwind-runtime';
const MAX_MARKUP_COMPILERS = 4;

let cachedCompiler: CachedCompiler | null = null;
let rafPending = 0;
let rebuildChain: Promise<void> = Promise.resolve();
let lastRenderedCss = '';
const markupCompilerCache = new Map<string, Promise<BuildCssFn>>();

function hashText(input: string): string {
  let hash = 2166136261;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return `${input.length}:${(hash >>> 0).toString(16)}`;
}

function stripTailwindImport(raw: string): string {
  return raw.replace(/@import\s+["']tailwindcss["'][^;]*;/g, '').trim();
}

function buildCombinedSource(authorChunks: string[]): string {
  const cleaned = authorChunks.map(stripTailwindImport).filter(Boolean);
  return `@import "tailwindcss";\n${OPENDASH_BASE_CSS}\n${cleaned.join('\n')}\n`;
}

function collectCombinedSource(): string {
  const blocks = document.querySelectorAll<HTMLStyleElement>(STYLE_SELECTOR);
  const authorChunks: string[] = [];
  blocks.forEach((node) => {
    const raw = (node.textContent ?? '').trim();
    if (raw) {
      authorChunks.push(raw);
    }
  });
  return buildCombinedSource(authorChunks);
}

function collectCandidates(into: Set<string>): boolean {
  const root = document.documentElement;
  if (!root) return false;
  let added = false;
  const addClasses = (el: Element): void => {
    const raw = el.getAttribute('class');
    if (!raw) return;
    const parts = raw.trim().split(/\s+/);
    for (const token of parts) {
      if (token && !into.has(token)) {
        into.add(token);
        added = true;
      }
    }
  };
  addClasses(root);
  const elements = root.getElementsByTagName('*');
  for (let i = 0; i < elements.length; i += 1) {
    addClasses(elements[i]);
  }
  return added;
}

function resolveStylesheet(id: string): string | null {
  const normalized = id.replace(/^\.\//, '');
  return (
    VIRTUAL_STYLESHEETS[id] ??
    VIRTUAL_STYLESHEETS[normalized] ??
    VIRTUAL_STYLESHEETS[`tailwindcss/${normalized}`] ??
    null
  );
}

function ensureOutputStyleElement(): HTMLStyleElement | null {
  const host = document.head ?? document.documentElement;
  if (!host) return null;
  let el = document.querySelector<HTMLStyleElement>(`style[${OUTPUT_ATTR}="1"]`);
  if (!el) {
    el = document.createElement('style');
    el.setAttribute(OUTPUT_ATTR, '1');
    const anchor = host.querySelector('style#od-theme-tokens, link[rel="stylesheet"]');
    if (anchor) {
      host.insertBefore(el, anchor);
    } else {
      host.appendChild(el);
    }
  }
  return el;
}

async function runRebuild(): Promise<void> {
  if (typeof document === 'undefined' || !document.documentElement) return;
  const sourceCss = collectCombinedSource();
  const sourceKey = hashText(sourceCss);
  let sourceChanged = false;
  if (!cachedCompiler || cachedCompiler.sourceKey !== sourceKey) {
    const compiled = await compile(sourceCss, {
      base: '/',
      loadStylesheet: async (id: string, base: string) => {
        const content = resolveStylesheet(id);
        if (content === null) {
          throw new Error(`Unsupported stylesheet import in offline Tailwind runtime: ${id}`);
        }
        return { path: id, base: base || '/', content };
      },
    });
    cachedCompiler = {
      sourceKey,
      candidates: new Set<string>(),
      build: compiled.build,
    };
    sourceChanged = true;
  }
  const addedCandidates = collectCandidates(cachedCompiler.candidates);
  if (!sourceChanged && !addedCandidates && lastRenderedCss) {
    return;
  }
  const css = cachedCompiler.build(Array.from(cachedCompiler.candidates));
  const outputEl = ensureOutputStyleElement();
  if (outputEl && css !== lastRenderedCss) {
    outputEl.textContent = css;
    lastRenderedCss = css;
  }
}

function rebuild(): Promise<void> {
  rebuildChain = rebuildChain.then(() => runRebuild()).catch((err) => {
    console.warn('[opendash-tailwind-runtime] compile error:', err);
  });
  return rebuildChain;
}

function scheduleRebuild(): void {
  if (rafPending) return;
  const schedule =
    typeof requestAnimationFrame === 'function'
      ? requestAnimationFrame
      : (cb: FrameRequestCallback) => window.setTimeout(() => cb(0), 16);
  rafPending = schedule(() => {
    rafPending = 0;
    void rebuild();
  });
}

function startObserver(): void {
  const root = document.documentElement;
  if (!root || typeof MutationObserver === 'undefined') return;
  const observer = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.target instanceof Element && m.target.getAttribute(OUTPUT_ATTR) === '1') {
        continue;
      }
      scheduleRebuild();
      return;
    }
  });
  observer.observe(root, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ['class', 'type'],
    characterData: true,
  });
}

function getMarkupBuildFn(sourceCss: string): Promise<BuildCssFn> {
  const sourceKey = hashText(sourceCss);
  const existing = markupCompilerCache.get(sourceKey);
  if (existing) {
    markupCompilerCache.delete(sourceKey);
    markupCompilerCache.set(sourceKey, existing);
    return existing;
  }
  if (markupCompilerCache.size >= MAX_MARKUP_COMPILERS) {
    const oldestKey = markupCompilerCache.keys().next().value;
    if (oldestKey !== undefined) {
      markupCompilerCache.delete(oldestKey);
    }
  }
  const compilePromise = compile(sourceCss, {
    base: '/',
    loadStylesheet: async (id: string, base: string) => {
      const content = resolveStylesheet(id);
      if (content === null) {
        throw new Error(`Unsupported stylesheet import in offline Tailwind runtime: ${id}`);
      }
      return { path: id, base: base || '/', content };
    },
  })
    .then((compiled) => compiled.build)
    .catch((cause) => {
      markupCompilerCache.delete(sourceKey);
      throw cause;
    });
  markupCompilerCache.set(sourceKey, compilePromise);
  return compilePromise;
}

async function compileForMarkup(authorCssChunks: string[], candidates: string[]): Promise<string> {
  const sourceCss = buildCombinedSource(authorCssChunks);
  const buildFn = await getMarkupBuildFn(sourceCss);
  return buildFn(candidates);
}

function isCompilerOnlyScriptHost(): boolean {
  if (typeof document === 'undefined') return false;
  const current = document.currentScript;
  return Boolean(
    current &&
      typeof (current as Element).getAttribute === 'function' &&
      (current as Element).getAttribute('data-od-compiler-only') === '1',
  );
}

if (typeof window !== 'undefined') {
  (window as RuntimeWindow).__odTailwindRuntime = { rebuild, compileForMarkup };
  if (!isCompilerOnlyScriptHost()) {
    void rebuild();
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => {
        void rebuild();
      });
    }
    startObserver();
  }
}
