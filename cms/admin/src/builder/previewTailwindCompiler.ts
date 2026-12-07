import type { CollectedTrustedScripts } from './previewScriptBridge.ts';

export type TailwindMarkupCompiler = (authorCssChunks: string[], candidates: string[]) => Promise<string>;

interface TailwindCompilerGlobal {
  __odTailwindRuntime?: {
    compileForMarkup?: TailwindMarkupCompiler;
  };
}

let sharedCompilerLoadPromise: Promise<TailwindMarkupCompiler> | null = null;
let loadedCompilerScriptUrl: string | null = null;

function isSameOriginRuntimeUrl(candidateUrl: string, baseOrigin: string): string | null {
  if (!baseOrigin) return null;
  try {
    const parsed = new URL(candidateUrl, baseOrigin);
    if (typeof (globalThis as { Origin?: { from?: unknown } }).Origin?.from === 'function') {
      const OriginApi = (globalThis as unknown as {
        Origin: { from: (value: string) => { isSameOrigin: (other: unknown) => boolean } };
      }).Origin;
      if (!OriginApi.from(parsed.toString()).isSameOrigin(OriginApi.from(baseOrigin))) {
        return null;
      }
    } else if (parsed.origin === 'null' || parsed.origin !== new URL(baseOrigin).origin) {
      return null;
    }
    if (parsed.pathname !== '/assets/opendash-tailwind-runtime.js') return null;
    return parsed.toString();
  } catch {
    return null;
  }
}

function throwIfAborted(signal: AbortSignal): void {
  if (signal.aborted) {
    throw new DOMException('Preview was cancelled.', 'AbortError');
  }
}

function raceWithAbort<T>(promise: Promise<T>, signal: AbortSignal): Promise<T> {
  if (signal.aborted) {
    return Promise.reject(new DOMException('Preview was cancelled.', 'AbortError'));
  }
  return new Promise<T>((resolve, reject) => {
    const onAbort = () => reject(new DOMException('Preview was cancelled.', 'AbortError'));
    signal.addEventListener('abort', onAbort, { once: true });
    promise.then(
      (value) => {
        signal.removeEventListener('abort', onAbort);
        resolve(value);
      },
      (cause) => {
        signal.removeEventListener('abort', onAbort);
        reject(cause);
      },
    );
  });
}

function resolveRuntimeScriptUrl(preferredUrl: string | null, resolvedOrigin: string): string {
  const hostOrigin = typeof window !== 'undefined' && window.location?.origin
    ? window.location.origin
    : resolvedOrigin;
  if (preferredUrl) {
    const safePreferred = isSameOriginRuntimeUrl(preferredUrl, hostOrigin);
    if (safePreferred) return safePreferred;
  }
  const fallback = hostOrigin
    ? `${hostOrigin}/assets/opendash-tailwind-runtime.js`
    : '/assets/opendash-tailwind-runtime.js';
  return isSameOriginRuntimeUrl(fallback, hostOrigin) ?? fallback;
}

function loadTailwindMarkupCompiler(
  preferredUrl: string | null,
  resolvedOrigin: string,
  signal: AbortSignal,
): Promise<TailwindMarkupCompiler> {
  const existing = (globalThis as unknown as TailwindCompilerGlobal).__odTailwindRuntime?.compileForMarkup;
  if (typeof existing === 'function') {
    return Promise.resolve(existing);
  }
  if (typeof document === 'undefined' || typeof window === 'undefined') {
    return Promise.reject(new Error('Tailwind compiler requires a browser host document.'));
  }

  const scriptUrl = resolveRuntimeScriptUrl(preferredUrl, resolvedOrigin);
  if (!sharedCompilerLoadPromise || loadedCompilerScriptUrl !== scriptUrl) {
    loadedCompilerScriptUrl = scriptUrl;
    sharedCompilerLoadPromise = new Promise<TailwindMarkupCompiler>((resolve, reject) => {
      const hostHead = document.head ?? document.documentElement;
      if (!hostHead) {
        sharedCompilerLoadPromise = null;
        reject(new Error('Admin host document has no <head>.'));
        return;
      }
      const script = document.createElement('script');
      script.src = scriptUrl;
      script.async = true;
      script.setAttribute('data-od-compiler-only', '1');
      const cleanup = () => {
        script.removeEventListener('load', onLoad);
        script.removeEventListener('error', onError);
      };
      const onLoad = () => {
        cleanup();
        const fn = (globalThis as unknown as TailwindCompilerGlobal).__odTailwindRuntime?.compileForMarkup;
        if (typeof fn === 'function') {
          resolve(fn);
        } else {
          script.remove();
          sharedCompilerLoadPromise = null;
          reject(new Error('Loaded opendash-tailwind-runtime.js without compileForMarkup().'));
        }
      };
      const onError = () => {
        cleanup();
        script.remove();
        sharedCompilerLoadPromise = null;
        reject(new Error(`Failed to load Tailwind runtime script: ${scriptUrl}`));
      };
      script.addEventListener('load', onLoad);
      script.addEventListener('error', onError);
      hostHead.appendChild(script);
    });
  }

  return raceWithAbort(sharedCompilerLoadPromise, signal);
}

/** Returns true when `parsed` contains `<style type="text/tailwindcss">`. */
export function hasTailwindRuntimeStyleTags(parsed: Document): boolean {
  return parsed.querySelector('style[type="text/tailwindcss"]') !== null;
}

/** Collects and strips `<style type="text/tailwindcss">` blocks in DOM order. */
export function collectAndStripTailwindStyleTags(parsed: Document): string[] {
  const chunks: string[] = [];
  parsed.querySelectorAll('style[type="text/tailwindcss"]').forEach((node) => {
    const css = (node.textContent ?? '').trim();
    if (css) chunks.push(css);
    node.remove();
  });
  return chunks;
}

/** Extracts unique utility class tokens across HTML and SVG elements. */
export function extractPreviewClassCandidates(parsed: Document): string[] {
  const root = parsed.documentElement;
  if (!root) return [];
  const seen = new Set<string>();
  const addFrom = (el: Element): void => {
    const raw = el.getAttribute('class');
    if (!raw) return;
    for (const token of raw.trim().split(/\s+/)) {
      if (token) seen.add(token);
    }
  };
  addFrom(root);
  const all = root.getElementsByTagName('*');
  for (let i = 0; i < all.length; i += 1) {
    addFrom(all[i]);
  }
  return Array.from(seen);
}

/** Compiles Tailwind v4 CSS in the parent window and injects static `<style>` into preview `<head>`. */
export async function compilePreviewTailwindIfNeeded(
  parsed: Document,
  head: HTMLHeadElement,
  collected: CollectedTrustedScripts,
  resolvedOrigin: string,
  signal: AbortSignal,
  customCompiler?: TailwindMarkupCompiler,
): Promise<void> {
  const authorChunks = collectAndStripTailwindStyleTags(parsed);
  if (!collected.usesTailwindRuntime && authorChunks.length === 0) {
    return;
  }

  throwIfAborted(signal);
  const candidates = extractPreviewClassCandidates(parsed);
  try {
    const compiler =
      customCompiler ??
      (await loadTailwindMarkupCompiler(collected.tailwindRuntimeUrl, resolvedOrigin, signal));
    throwIfAborted(signal);
    const compiledCss = await raceWithAbort(compiler(authorChunks, candidates), signal);
    throwIfAborted(signal);
    if (!compiledCss || !compiledCss.trim()) {
      return;
    }
    const styleEl = parsed.createElement('style');
    styleEl.setAttribute('data-od-tailwind-compiled', '1');
    styleEl.textContent = compiledCss;
    const anchor = head.querySelector(
      'style#od-theme-tokens, link[rel="stylesheet"], style:not([data-od-tailwind-compiled])',
    );
    if (anchor) {
      head.insertBefore(styleEl, anchor);
    } else {
      head.appendChild(styleEl);
    }
  } catch (cause) {
    if (signal.aborted || (cause instanceof DOMException && cause.name === 'AbortError')) {
      throw cause;
    }
    console.warn('[BuilderPreviewFrame] Failed to compile preview Tailwind CSS:', cause);
  }
}
