import { compile } from 'tailwindcss';
import { OPENDASH_BASE_CSS, VIRTUAL_STYLESHEETS } from 'virtual:od-tailwind-assets';

interface RuntimeWindow extends Window {
  __odTailwindRuntime?: {
    rebuild: () => Promise<void>;
  };
}

interface CachedCompiler {
  sourceKey: string;
  candidates: Set<string>;
  build: (candidates: string[]) => string;
}

const STYLE_SELECTOR = 'style[type="text/tailwindcss"]';
const OUTPUT_ATTR = 'data-od-tailwind-runtime';

let cachedCompiler: CachedCompiler | null = null;
let rafPending = 0;
let rebuildChain: Promise<void> = Promise.resolve();
let lastRenderedCss = '';

function hashText(input: string): string {
  let hash = 2166136261;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return `${input.length}:${(hash >>> 0).toString(16)}`;
}

function collectCombinedSource(): string {
  const blocks = document.querySelectorAll<HTMLStyleElement>(STYLE_SELECTOR);
  const authorChunks: string[] = [];
  blocks.forEach((node) => {
    const raw = (node.textContent ?? '').trim();
    if (!raw) return;
    const stripped = raw.replace(/@import\s+["']tailwindcss["']\s*;?/g, '').trim();
    if (stripped) {
      authorChunks.push(stripped);
    }
  });
  return `@import "tailwindcss";\n${OPENDASH_BASE_CSS}\n${authorChunks.join('\n')}\n`;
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

if (typeof window !== 'undefined') {
  (window as RuntimeWindow).__odTailwindRuntime = { rebuild };
  void rebuild();
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
      void rebuild();
    });
  }
  startObserver();
}
