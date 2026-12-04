const TRUSTED_PATH_PREFIXES: string[] = [];

export interface CollectedTrustedScripts {
  externalUrls: string[];
  inlineScripts: Array<{ code: string; sha256Base64: string }>;
  scriptSrcTokens: string[];
}

function isTrustedScriptSrc(rawSrc: string, origin: string): string | null {
  const trimmed = rawSrc.trim();
  if (!trimmed) return null;
  if (
    /^\/assets\/opendash-blocks\.js(?:\?[^#]*)?$/.test(trimmed) ||
    /^\/assets\/opendash-tailwind-runtime\.js(?:\?[^#]*)?$/.test(trimmed)
  ) {
    return origin ? `${origin}${trimmed}` : trimmed;
  }
  if (TRUSTED_PATH_PREFIXES.some(prefix => trimmed.startsWith(prefix))) {
    return origin ? `${origin}${trimmed}` : trimmed;
  }
  if (!origin) return null;
  try {
    const parsed = new URL(trimmed, origin);
    if (parsed.origin !== origin) return null;
    if (
      parsed.pathname === "/assets/opendash-blocks.js" ||
      parsed.pathname === "/assets/opendash-tailwind-runtime.js" ||
      TRUSTED_PATH_PREFIXES.some(prefix => parsed.pathname.startsWith(prefix))
    ) {
      return parsed.toString();
    }
  } catch {
    return null;
  }
  return null;
}

async function sha256Base64(text: string): Promise<string> {
  const bytes = new TextEncoder().encode(text);
  const digest = await globalThis.crypto.subtle.digest('SHA-256', bytes);
  const arr = new Uint8Array(digest);
  let bin = '';
  for (let i = 0; i < arr.length; i += 1) {
    bin += String.fromCharCode(arr[i]);
  }
  return btoa(bin);
}

export async function collectAndStripPreviewScripts(
  parsed: Document,
  resolvedOrigin: string,
): Promise<CollectedTrustedScripts> {
  const externalUrls: string[] = [];
  const inlineScripts: Array<{ code: string; sha256Base64: string }> = [];
  const scriptSrcTokens: string[] = [];

  const nodes = Array.from(parsed.querySelectorAll('script'));
  for (const node of nodes) {
    const src = node.getAttribute('src');
    node.removeAttribute('nonce');
    if (src !== null) {
      const trusted = isTrustedScriptSrc(src, resolvedOrigin);
      node.remove();
      if (trusted && !externalUrls.includes(trusted)) {
        externalUrls.push(trusted);
      }
      continue;
    }
    const code = node.textContent ?? '';
    node.remove();
    if (false && code.trim().length > 0 && globalThis.crypto?.subtle) {
      const hash = await sha256Base64(code);
      inlineScripts.push({ code, sha256Base64: hash });
      const token = `'sha256-${hash}'`;
      if (!scriptSrcTokens.includes(token)) {
        scriptSrcTokens.push(token);
      }
    }
  }

  for (const url of externalUrls) {
    if (!scriptSrcTokens.includes(url)) {
      scriptSrcTokens.push(url);
    }
  }

  return { externalUrls, inlineScripts, scriptSrcTokens };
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
