import { useI18n, __ } from '../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import * as api from '../api/index.ts';
import { type BuilderDocument, type BuilderViewport, VIEWPORT_WIDTHS, locate } from './document.ts';
import { applyPreviewMediaRewrites, collectPrivateMediaPaths } from './previewMediaRewrite.ts';
import { appendCollectedPreviewScripts, collectAndStripPreviewScripts } from './previewScriptBridge.ts';

import { BRIDGE_SCRIPT, BRIDGE_SCRIPT_SHA256 } from './previewFrameBridge.ts';
import { usePreviewScale } from './previewFrameHelpers.ts';

const MEDIA_PREVIEW_LIMIT = 64;
const MEDIA_PREVIEW_BYTES_LIMIT = 48 * 1024 * 1024;


function generateStudioNonce(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
}

export interface PreparePreviewOptions {
  interactive?: boolean;
  allowTrustedScripts?: boolean;
  nonce?: string;
  scroll?: { x: number; y: number };
  selectedId?: string | null;
  origin?: string;
}

/**
 * Prepares server-rendered preview HTML for an opaque-origin sandbox iframe:
 * - Resolves authenticated private `/api/admin/media/{id}/file` images as data URLs
 *   (because opaque origins do not transmit SameSite session cookies).
 * - Strips any scripts/CSP tags from parsed HTML as defense-in-depth.
 * - Rewrites public theme and media URLs and the built-in Tailwind asset to explicit `origin` URLs so CSS,
 *   fonts, and media load cleanly in `sandbox="allow-scripts"` (without allow-same-origin).
 * - Prepends a static SHA-256 script-src CSP and injects the nonced canvas bridge.
 */
export async function preparePreviewMarkup(
  html: string,
  signal: AbortSignal,
  options: PreparePreviewOptions = {},
): Promise<{ html: string; skipped: number }> {
  const parsed = new DOMParser().parseFromString(html, 'text/html');
  const resolvedOrigin = options.origin ?? (typeof window !== 'undefined' ? window.location.origin : '');
  const collectedScripts = await collectAndStripPreviewScripts(parsed, resolvedOrigin);
  if (options.interactive) {
    const runtime = `${resolvedOrigin}/assets/opendash-blocks.js`;
    if (!collectedScripts.externalUrls.some(url => url.split('?')[0] === runtime)) {
      collectedScripts.externalUrls.push(runtime); collectedScripts.scriptSrcTokens.push(runtime);
    }
  }
  parsed.querySelectorAll('meta').forEach(node => {
    const httpEquiv = (node.getAttribute('http-equiv') ?? '').toLowerCase();
    const name = (node.getAttribute('name') ?? '').toLowerCase();
    if (httpEquiv === 'content-security-policy' || name.startsWith('od-studio-')) {
      node.remove();
    }
  });

  // Resolve private admin media paths into inline raster data URLs.
  const scopedStyles = Array.from(parsed.querySelectorAll<HTMLStyleElement>('style[data-od-block-styles], style[data-builder-responsive]'));
  const mediaPaths = collectPrivateMediaPaths(parsed, scopedStyles);
  const replacements = new Map<string, string>();
  let skipped = Math.max(0, mediaPaths.length - MEDIA_PREVIEW_LIMIT);
  let bytes = 0;
  for (const path of mediaPaths.slice(0, MEDIA_PREVIEW_LIMIT)) {
    if (signal.aborted) throw new DOMException(__("Preview was cancelled."), 'AbortError');
    let blob: Blob;
    try {
      blob = await api.getPrivatePreviewMedia(path, signal);
    } catch (cause) {
      if (cause instanceof api.ApiClientError && cause.status === 401) throw cause;
      if (signal.aborted) throw cause;
      skipped += 1;
      continue;
    }
    if (
      !['image/png', 'image/jpeg', 'image/webp', 'video/mp4'].includes(blob.type) ||
      !blob.size ||
      bytes + blob.size > MEDIA_PREVIEW_BYTES_LIMIT
    ) {
      skipped += 1;
      continue;
    }
    bytes += blob.size;
    const dataUrl = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(reader.error ?? new Error(__("Could not read preview image.")));
      reader.onabort = () => reject(new DOMException(__("Preview was cancelled."), 'AbortError'));
      if (signal.aborted) reader.abort();
      else reader.readAsDataURL(blob);
    });
    replacements.set(path, dataUrl);
  }

  // Rewrite root-relative theme and media URLs (including srcset) and inline private media.
  applyPreviewMediaRewrites(parsed, scopedStyles, replacements, resolvedOrigin);

  let head = parsed.querySelector('head');
  if (!head) {
    head = parsed.createElement('head');
    parsed.documentElement.insertBefore(head, parsed.body);
  }
  let body = parsed.querySelector('body');
  if (!body) {
    body = parsed.createElement('body');
    parsed.documentElement.appendChild(body);
  }

  head.querySelectorAll('style,link[rel="stylesheet"]').forEach(node => node.setAttribute('data-od-preview-style', '1'));
  const originSource = resolvedOrigin ? ` ${resolvedOrigin}` : '';
  const interactive = Boolean(options.interactive);
  const allowTrustedScripts = Boolean(interactive || options.allowTrustedScripts);
  const scriptTokens: string[] = [];
  if (interactive) scriptTokens.push(`'sha256-${BRIDGE_SCRIPT_SHA256}'`);
  if (allowTrustedScripts) scriptTokens.push(...collectedScripts.scriptSrcTokens);
  const scriptSrcDirective = scriptTokens.length > 0 ? scriptTokens.join(' ') : `'none'`;
  const cspContent =
    `default-src 'none'; ` +
    `style-src 'unsafe-inline'${originSource} https:; ` +
    `img-src data: blob:${originSource} https: http:; ` +
    `media-src data: blob:${originSource} https: http:; ` +
    `font-src data:${originSource} https:; ` +
    `frame-src 'self' https:${originSource}; ` +
    `script-src ${scriptSrcDirective}; ` +
    `object-src 'none'; ` +
    `base-uri 'none'; ` +
    `form-action 'none';`;

  const cspMeta = parsed.createElement('meta');
  cspMeta.setAttribute('http-equiv', 'Content-Security-Policy');
  cspMeta.setAttribute('content', cspContent);
  head.insertBefore(cspMeta, head.firstChild);

  if (interactive) {
    const nonce = options.nonce || generateStudioNonce();
    const scrollX = Math.max(0, Math.round(options.scroll?.x ?? 0));
    const scrollY = Math.max(0, Math.round(options.scroll?.y ?? 0));

    const nonceMeta = parsed.createElement('meta');
    nonceMeta.setAttribute('name', 'od-studio-nonce');
    nonceMeta.setAttribute('content', nonce);
    head.appendChild(nonceMeta);

    const scrollMeta = parsed.createElement('meta');
    scrollMeta.setAttribute('name', 'od-studio-scroll');
    scrollMeta.setAttribute('content', `${scrollX},${scrollY}`);
    head.appendChild(scrollMeta);

    // Keep the bridge script constant; translated strings travel as inert metadata.
    for (const [name, label] of [
      ['section', __("Section actions")],
      ['container', __("Container actions")],
      ['block', __("Block actions")],
      ['title', __("Block actions")],
    ]) {
      const labelMeta = parsed.createElement('meta');
      labelMeta.setAttribute('name', 'od-studio-gear-' + name);
      labelMeta.setAttribute('content', label);
      head.appendChild(labelMeta);
    }

    if (options.selectedId) {
      const selMeta = parsed.createElement('meta');
      selMeta.setAttribute('name', 'od-studio-selected');
      selMeta.setAttribute('content', options.selectedId);
      head.appendChild(selMeta);
    }

    const highlightStyle = parsed.createElement('style');
    highlightStyle.textContent = [
      ':where([data-od-editable="1"]){position:relative;cursor:pointer;transition:outline-color .1s ease;}',
      '[data-od-editable="1"][data-od-hover="1"]{outline:1px dashed #2563eb;outline-offset:-1px;}',
      '[data-od-editable="1"][data-od-selected="1"]{outline:2px solid #2563eb;outline-offset:-1px;}',
      '.od-canvas-gear{position:absolute;top:4px;left:4px;right:auto;z-index:20;display:flex;align-items:center;justify-content:center;width:24px;height:24px;box-sizing:border-box;margin:0 !important;padding:0;border:1px solid #cbd5e1;border-radius:5px;background:#fff;color:#334155;opacity:0;pointer-events:none;box-shadow:0 1px 3px rgba(15,23,42,.12);cursor:pointer;line-height:1;transition:opacity .12s ease;}',
      ':where([data-od-editable="1"]:hover, [data-od-editable="1"][data-od-hover="1"], [data-od-editable="1"][data-od-selected="1"]) > .od-canvas-gear, .od-canvas-gear:focus-visible{opacity:.95;pointer-events:auto;}',
      ':where([data-od-kind="section"]) > .od-canvas-gear{left:4px;right:auto;z-index:15;}',
      ':where([data-od-selected="1"]) > .od-canvas-gear{background:#2563eb;border-color:#2563eb;color:#fff;opacity:1;pointer-events:auto;}',
      'html[data-od-browse="1"] [data-od-editable="1"]{outline:none !important;cursor:default;}',
      'html[data-od-browse="1"] .od-canvas-gear{display:none !important;}',
    ].join('\n');
    head.appendChild(highlightStyle);

    const bridgeEl = parsed.createElement('script');
    bridgeEl.textContent = BRIDGE_SCRIPT;
    body.appendChild(bridgeEl);
  }

  if (allowTrustedScripts) {
    appendCollectedPreviewScripts(parsed, body, collectedScripts);
  }

  return { html: '<!doctype html>' + parsed.documentElement.outerHTML, skipped };
}

export interface BuilderPreviewFrameProps {
  html: string;
  viewport: BuilderViewport;
  interactive?: boolean;
  allowTrustedScripts?: boolean;
  selectedId?: string | null;
  document?: BuilderDocument;
  onSelectNode?: (id: string) => void;
  onEditNode?: (id: string) => void;
  onOpenNodeMenu?: (id: string, mode: 'open' | 'toggle', anchor?: { x: number; y: number } | null) => void;
  onHoverNode?: (id: string | null) => void;
  onApiError?: (error: unknown, fallback: string) => void;
  title?: string;
  className?: string;
  frameClassName?: string;
  browseLinks?: boolean;
  onNavigateHref?: (href: string) => void;
  onPrepared?: (stats: { skipped: number }) => void;
}

export function BuilderPreviewFrame({
  html,
  viewport,
  interactive = false,
  allowTrustedScripts = false,
  selectedId = null,
  document: builderDocument,
  onSelectNode,
  onEditNode,
  onOpenNodeMenu,
  onHoverNode,
  onApiError,
  title,
  className = '',
  frameClassName = '!h-[650px] !border-0',
  onPrepared,
  browseLinks = false,
  onNavigateHref,
}: BuilderPreviewFrameProps) {
  const { __ } = useI18n();
  const [preparedHtml, setPreparedHtml] = useState<string>('');
  const readyRef = useRef(false);
  const loadedModeRef = useRef<boolean | null>(null);
  const pendingSwapRef = useRef<string | null>(null);
  const navigateRef = useRef(onNavigateHref); navigateRef.current = onNavigateHref;
  const browseRef = useRef(browseLinks); browseRef.current = browseLinks;
  const viewportRef = useRef<HTMLDivElement>(null);
  const scale = usePreviewScale(viewportRef, VIEWPORT_WIDTHS[viewport], viewport !== 'desktop');
  const [preparing, setPreparing] = useState<boolean>(false);
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const nonceRef = useRef<string>(generateStudioNonce());
  const scrollRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const selectedIdRef = useRef<string | null>(selectedId);
  const occurrenceRef = useRef<{ nodeId: string; occurrence: string } | null>(null);
  if (occurrenceRef.current?.nodeId !== selectedId) occurrenceRef.current = null;
  selectedIdRef.current = selectedId;
  const documentRef = useRef<BuilderDocument | undefined>(builderDocument);
  documentRef.current = builderDocument;
  const lastPickedFromIframeRef = useRef<string | null>(null);
  const seqRef = useRef(0);
  const onSelectNodeRef = useRef(onSelectNode);
  onSelectNodeRef.current = onSelectNode;
  const onEditNodeRef = useRef(onEditNode);
  onEditNodeRef.current = onEditNode;
  const onOpenNodeMenuRef = useRef(onOpenNodeMenu);
  onOpenNodeMenuRef.current = onOpenNodeMenu;
  const onHoverNodeRef = useRef(onHoverNode);
  onHoverNodeRef.current = onHoverNode;
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onPreparedRef = useRef(onPrepared);
  onPreparedRef.current = onPrepared;

  useEffect(() => {
    const seq = ++seqRef.current;
    if (!html) {
      setPreparedHtml('');
      setPreparing(false);
      return;
    }
    const controller = new AbortController();
    const changingMode = loadedModeRef.current !== interactive;
    const nextNonce = changingMode ? generateStudioNonce() : nonceRef.current;
    setPreparing(true);
    void preparePreviewMarkup(html, controller.signal, {
      interactive,
      allowTrustedScripts,
      nonce: nextNonce,
      scroll: scrollRef.current,
      selectedId: selectedIdRef.current,
    })
      .then(result => {
        if (controller.signal.aborted || seq !== seqRef.current) return;
        nonceRef.current = nextNonce;
        if (!interactive || changingMode || !iframeRef.current) {
          loadedModeRef.current = interactive;
          readyRef.current = false;
          pendingSwapRef.current = null;
          setPreparedHtml(result.html);
        } else {
          pendingSwapRef.current = result.html;
          if (readyRef.current) {
            iframeRef.current.contentWindow?.postMessage({ type: 'od-studio-swap', nonce: nextNonce, html: result.html, selectedId: selectedIdRef.current, occurrence: occurrenceRef.current?.occurrence }, '*');
            pendingSwapRef.current = null;
          }
        }
        onPreparedRef.current?.({ skipped: result.skipped });
      })
      .catch(cause => {
        if (controller.signal.aborted || seq !== seqRef.current) return;
        setPreparedHtml('');
        onApiErrorRef.current?.(cause, __("Could not prepare preview data."));
      })
      .finally(() => {
        if (seq === seqRef.current) setPreparing(false);
      });
    return () => {
      controller.abort();
    };
  }, [html, interactive, allowTrustedScripts]);

  useEffect(() => {
    if (!interactive) return;
    const onMessage = (event: MessageEvent<unknown>) => {
      const targetWindow = iframeRef.current?.contentWindow;
      if (!targetWindow || event.source !== targetWindow) return;
      if (!event.data || typeof event.data !== 'object') return;
      const data = event.data as Record<string, unknown>;
      if (data.nonce !== nonceRef.current) return;

      if (data.type === 'od-studio-shortcut' && ['save', 'duplicate', 'delete'].includes(String(data.action))) {
        const key = data.action === 'save' ? 's' : data.action === 'duplicate' ? 'd' : 'Delete';
        window.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey: key !== 'Delete', cancelable: true })); return;
      }
      if (data.type === 'od-studio-navigate-href'  && browseRef.current && typeof data.href === 'string') {
        navigateRef.current?.(data.href); return;
      }
      if (data.type === 'od-studio-scroll') {
        const x = typeof data.x === 'number' && Number.isFinite(data.x) ? Math.max(0, Math.round(data.x)) : 0;
        const y = typeof data.y === 'number' && Number.isFinite(data.y) ? Math.max(0, Math.round(data.y)) : 0;
        scrollRef.current = { x, y };
        return;
      }

      if (data.type === 'od-studio-pick') {
        const nodeId = typeof data.nodeId === 'string' ? data.nodeId : null;
        if (!nodeId) return;
        const doc = documentRef.current;
        if (doc && !locate(doc, nodeId)) return;
        occurrenceRef.current = typeof data.occurrence === 'string' && data.occurrence.length <= 512 ? { nodeId, occurrence: data.occurrence } : null;
        lastPickedFromIframeRef.current = nodeId;
        onSelectNodeRef.current?.(nodeId);
        return;
      }

      if (data.type === 'od-studio-edit') {
        const nodeId = typeof data.nodeId === 'string' ? data.nodeId : null;
        const doc = documentRef.current;
        if (!nodeId || !doc || !locate(doc, nodeId)) return;
        occurrenceRef.current = typeof data.occurrence === 'string' && data.occurrence.length <= 512 ? { nodeId, occurrence: data.occurrence } : null;
        lastPickedFromIframeRef.current = nodeId;
        onEditNodeRef.current?.(nodeId);
        return;
      }

      if (data.type === 'od-studio-menu') {
        const nodeId = typeof data.nodeId === 'string' ? data.nodeId : null;
        const mode = data.mode === 'open' || data.mode === 'toggle' ? data.mode : null;
        const doc = documentRef.current;
        if (!nodeId || !mode || !doc || !locate(doc, nodeId)) return;
        occurrenceRef.current = typeof data.occurrence === 'string' && data.occurrence.length <= 512 ? { nodeId, occurrence: data.occurrence } : null;
        lastPickedFromIframeRef.current = nodeId;
        let anchor: { x: number; y: number } | null = null;
        const frameRect = iframeRef.current?.getBoundingClientRect();
        const rectObj = data.rect && typeof data.rect === 'object' ? (data.rect as Record<string, unknown>) : null;
        if (frameRect && rectObj && typeof rectObj.left === 'number' && typeof rectObj.top === 'number') {
          const ratio = iframeRef.current?.clientWidth ? frameRect.width / iframeRef.current.clientWidth : 1;
          anchor = {
            x: Math.round(frameRect.left + rectObj.left * ratio),
            y: Math.round(frameRect.top + rectObj.top * ratio),
          };
        }
        onOpenNodeMenuRef.current?.(nodeId, mode, anchor);
        return;
      }

      if (data.type === 'od-studio-hover') {
        if (data.nodeId === null) {
          onHoverNodeRef.current?.(null);
          return;
        }
        const nodeId = typeof data.nodeId === 'string' ? data.nodeId : null;
        if (!nodeId) return;
        const doc = documentRef.current;
        if (doc && !locate(doc, nodeId)) return;
        onHoverNodeRef.current?.(nodeId);
      }
    };

    window.addEventListener('message', onMessage);
    return () => window.removeEventListener('message', onMessage);
  }, [interactive]);

  const sendHighlight = () => {
    if (!interactive) return;
    const targetWindow = iframeRef.current?.contentWindow;
    if (!targetWindow) return;
    const shouldScroll = lastPickedFromIframeRef.current !== selectedIdRef.current;
    if (lastPickedFromIframeRef.current === selectedIdRef.current) {
      lastPickedFromIframeRef.current = null;
    }
    targetWindow.postMessage(
      {
        type: 'od-highlight',
        nonce: nonceRef.current,
        selectedId: selectedIdRef.current ?? null,
        scroll: shouldScroll,
        occurrence: occurrenceRef.current?.occurrence,
      },
      '*',
    );
  };

  useEffect(() => {
    sendHighlight();
  }, [interactive, selectedId, preparedHtml]);

  const sendBrowse = () => iframeRef.current?.contentWindow?.postMessage({ type: 'od-studio-browse', nonce: nonceRef.current, enabled: browseLinks }, '*');
  useEffect(sendBrowse, [browseLinks, interactive]);
  const width = VIEWPORT_WIDTHS[viewport];

  return (
    <div
      ref={viewportRef}
      className={`overflow-auto ${className}`.trim()}
      data-testid="builder-preview-viewport"
      data-viewport={viewport}
      data-viewport-width={width}
      aria-busy={preparing}
    >
      {preparedHtml ? (
        <iframe
          key={`${interactive ? 'interactive' : 'static'}-${allowTrustedScripts ? 'scripts' : 'noscripts'}`}
          ref={iframeRef}
          id="canvas"
          title={title ?? __("Builder preview (opaque sandbox)")}
          sandbox={interactive || allowTrustedScripts ? 'allow-scripts' : ''}
          referrerPolicy="no-referrer"
          onLoad={() => {
            readyRef.current = true;
            const pending = pendingSwapRef.current;
            if (interactive && pending) {
              iframeRef.current?.contentWindow?.postMessage({ type: 'od-studio-swap', nonce: nonceRef.current, html: pending, selectedId: selectedIdRef.current, occurrence: occurrenceRef.current?.occurrence }, '*');
              pendingSwapRef.current = null;
            }
            sendHighlight(); sendBrowse();
          }}
          className={`mx-auto bg-white shadow-xs ${frameClassName}`.trim()}
          style={{
            width: viewport === 'desktop' ? '100%' : width,
            minWidth: viewport === 'desktop' ? undefined : width,
            maxWidth: 'none',
            display: 'block',
            transform: scale < 1 ? `scale(${scale})` : undefined,
            transformOrigin: 'top left',
            marginInline: scale < 1 ? 0 : undefined,
            height: scale < 1 ? `${100 / scale}%` : undefined,
          }}
          srcDoc={preparedHtml}
        />
      ) : (
        <div
          className={`mx-auto flex items-center justify-center bg-white text-xs text-zinc-500 shadow-xs ${frameClassName}`.trim()}
          style={{
            width: viewport === 'desktop' ? '100%' : width,
            minWidth: viewport === 'desktop' ? undefined : width,
            maxWidth: 'none',
          }}
          data-testid="builder-preview-preparing"
        >
          {__("Preparing preview…")}
        </div>
      )}
    </div>
  );
}
