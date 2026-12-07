const TRUSTED_PATH_PREFIXES: string[] = [];

export interface CollectedTrustedScripts {
  externalUrls: string[];
  inlineScripts: Array<{ code: string; sha256Base64: string }>;
  scriptSrcTokens: string[];
  usesTailwindRuntime: boolean;
  tailwindRuntimeUrl: string | null;
}

export interface CollectPreviewScriptsOptions {
  allowBlocksRuntime?: boolean;
}

function isSameOriginUrl(candidateUrl: string, baseOrigin: string): boolean {
  if (!baseOrigin) return false;
  try {
    const parsed = new URL(candidateUrl, baseOrigin);
    if (typeof (globalThis as { Origin?: { from?: unknown } }).Origin?.from === 'function') {
      const OriginApi = (globalThis as unknown as {
        Origin: { from: (value: string) => { isSameOrigin: (other: unknown) => boolean } };
      }).Origin;
      return OriginApi.from(parsed.toString()).isSameOrigin(OriginApi.from(baseOrigin));
    }
    return parsed.origin !== 'null' && parsed.origin === new URL(baseOrigin).origin;
  } catch {
    return false;
  }
}

function matchTrustedAssetUrl(
  rawSrc: string,
  origin: string,
): { url: string; kind: 'blocks' | 'tailwind-runtime' | 'extra' } | null {
  const trimmed = rawSrc.trim();
  if (!trimmed) return null;
  if (/^\/assets\/opendash-blocks\.js(?:\?[^#]*)?$/.test(trimmed)) {
    return { url: origin ? `${origin}${trimmed}` : trimmed, kind: 'blocks' };
  }
  if (/^\/assets\/opendash-tailwind-runtime\.js(?:\?[^#]*)?$/.test(trimmed)) {
    return { url: origin ? `${origin}${trimmed}` : trimmed, kind: 'tailwind-runtime' };
  }
  if (TRUSTED_PATH_PREFIXES.some(prefix => trimmed.startsWith(prefix))) {
    return { url: origin ? `${origin}${trimmed}` : trimmed, kind: 'extra' };
  }
  if (!origin) return null;
  try {
    const parsed = new URL(trimmed, origin);
    if (!isSameOriginUrl(parsed.toString(), origin)) return null;
    if (parsed.pathname === '/assets/opendash-blocks.js') {
      return { url: parsed.toString(), kind: 'blocks' };
    }
    if (parsed.pathname === '/assets/opendash-tailwind-runtime.js') {
      return { url: parsed.toString(), kind: 'tailwind-runtime' };
    }
    if (TRUSTED_PATH_PREFIXES.some(prefix => parsed.pathname.startsWith(prefix))) {
      return { url: parsed.toString(), kind: 'extra' };
    }
  } catch {
    return null;
  }
  return null;
}

export async function collectAndStripPreviewScripts(
  parsed: Document,
  resolvedOrigin: string,
  options: CollectPreviewScriptsOptions = {},
): Promise<CollectedTrustedScripts> {
  const allowBlocksRuntime = options.allowBlocksRuntime !== false;
  const externalUrls: string[] = [];
  const inlineScripts: Array<{ code: string; sha256Base64: string }> = [];
  const scriptSrcTokens: string[] = [];
  let usesTailwindRuntime = false;
  let tailwindRuntimeUrl: string | null = null;

  const nodes = Array.from(parsed.querySelectorAll('script'));
  for (const node of nodes) {
    const src = node.getAttribute('src');
    node.removeAttribute('nonce');
    if (src !== null) {
      const matched = matchTrustedAssetUrl(src, resolvedOrigin);
      node.remove();
      if (!matched) continue;
      if (matched.kind === 'tailwind-runtime') {
        usesTailwindRuntime = true;
        if (!tailwindRuntimeUrl) {
          tailwindRuntimeUrl = matched.url;
        }
        continue;
      }
      if (matched.kind === 'blocks' && !allowBlocksRuntime) {
        continue;
      }
      if (!externalUrls.includes(matched.url)) {
        externalUrls.push(matched.url);
      }
      continue;
    }
    node.remove();
  }

  for (const url of externalUrls) {
    if (!scriptSrcTokens.includes(url)) {
      scriptSrcTokens.push(url);
    }
  }

  return {
    externalUrls,
    inlineScripts,
    scriptSrcTokens,
    usesTailwindRuntime,
    tailwindRuntimeUrl,
  };
}

export function appendCollectedPreviewScripts(
  parsed: Document,
  body: HTMLElement,
  collected: CollectedTrustedScripts,
): void {
  for (const url of collected.externalUrls) {
    const extScript = parsed.createElement('script');
    extScript.setAttribute('src', url);
    extScript.setAttribute('defer', '');
    body.appendChild(extScript);
  }
  for (const inlineItem of collected.inlineScripts) {
    const inlineEl = parsed.createElement('script');
    inlineEl.textContent = inlineItem.code;
    body.appendChild(inlineEl);
  }
}
