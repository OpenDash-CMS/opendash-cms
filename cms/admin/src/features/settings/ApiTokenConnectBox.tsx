import React, { useEffect, useRef, useState } from 'react';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export async function copyTextWithFallback(value: string): Promise<boolean> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(value);
      return true;
    } catch {
      // Fall back to execCommand copy in insecure contexts.
    }
  }
  if (typeof document === 'undefined' || !document.body) return false;
  const textarea = document.createElement('textarea');
  textarea.value = value;
  textarea.readOnly = true;
  textarea.setAttribute('aria-hidden', 'true');
  textarea.style.position = 'fixed';
  textarea.style.top = '-9999px';
  textarea.style.left = '-9999px';
  textarea.style.opacity = '0';
  textarea.style.pointerEvents = 'none';
  document.body.appendChild(textarea);
  try {
    textarea.focus();
    textarea.select();
    textarea.setSelectionRange(0, value.length);
    return document.execCommand('copy');
  } catch {
    return false;
  } finally {
    textarea.remove();
  }
}

interface ApiTokenConnectBoxProps {
  token: string;
}

type SnippetTab = 'http_mcp' | 'stdio_mcp' | 'curl';

export const ApiTokenConnectBox: React.FC<ApiTokenConnectBoxProps> = ({ token }) => {
  const { __ } = useI18n();
  const [tab, setTab] = useState<SnippetTab>('http_mcp');
  const [copiedToken, setCopiedToken] = useState(false);
  const [copiedSnippet, setCopiedSnippet] = useState(false);
  const [copyError, setCopyError] = useState(false);
  const tokenTimerRef = useRef<number | null>(null);
  const snippetTimerRef = useRef<number | null>(null);

  useEffect(() => () => {
    if (tokenTimerRef.current !== null) window.clearTimeout(tokenTimerRef.current);
    if (snippetTimerRef.current !== null) window.clearTimeout(snippetTimerRef.current);
  }, []);

  const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:18766';

  const snippet =
    tab === 'http_mcp'
      ? JSON.stringify({ mcpServers: { opendash: { url: `${origin}/mcp`, headers: { Authorization: `Bearer ${token}` } } } }, null, 2)
      : tab === 'stdio_mcp'
        ? JSON.stringify({ mcpServers: { opendash: { command: 'opendash', args: ['mcp'], env: { OPENDASH_URL: origin, OPENDASH_TOKEN: token } } } }, null, 2)
        : `curl -sS -H "Authorization: Bearer ${token}" "${origin}/api/v1/site/overview"`;

  const copyText = async (text: string, which: 'token' | 'snippet') => {
    const ok = await copyTextWithFallback(text);
    if (!ok) {
      setCopyError(true);
      return;
    }
    setCopyError(false);
    if (which === 'token') {
      if (tokenTimerRef.current !== null) window.clearTimeout(tokenTimerRef.current);
      setCopiedToken(true);
      tokenTimerRef.current = window.setTimeout(() => { setCopiedToken(false); tokenTimerRef.current = null; }, 2000);
    } else {
      if (snippetTimerRef.current !== null) window.clearTimeout(snippetTimerRef.current);
      setCopiedSnippet(true);
      snippetTimerRef.current = window.setTimeout(() => { setCopiedSnippet(false); snippetTimerRef.current = null; }, 2000);
    }
  };

  return (
    <div className="space-y-3">
      {copyError && <AdminAlert tone="error">{__('Copy failed')}</AdminAlert>}
      <AdminAlert tone="success" className="space-y-3">
        <p className="font-medium">{__('Token created. Copy it now — it will not be shown again:')}</p>
        <div className="flex flex-wrap items-center gap-2">
          <code className="break-all rounded border border-emerald-300 bg-white/80 px-2 py-1 font-mono text-xs text-zinc-900">
            {token}
          </code>
          <AdminButton type="button" variant="secondary" size="sm" onClick={() => void copyText(token, 'token')}>
            {copiedToken ? __('Copied') : __('Copy')}
          </AdminButton>
        </div>
        <div className="space-y-2 border-t border-emerald-200 pt-2">
          <div className="flex flex-wrap items-center gap-1.5">
            <AdminButton type="button" variant={tab === 'http_mcp' ? 'primary' : 'ghost'} size="sm" onClick={() => { setTab('http_mcp'); setCopiedSnippet(false); }}>
              {__('MCP HTTP (Recommended)')}
            </AdminButton>
            <AdminButton type="button" variant={tab === 'stdio_mcp' ? 'primary' : 'ghost'} size="sm" onClick={() => { setTab('stdio_mcp'); setCopiedSnippet(false); }}>
              {__('Claude Desktop (stdio)')}
            </AdminButton>
            <AdminButton type="button" variant={tab === 'curl' ? 'primary' : 'ghost'} size="sm" onClick={() => { setTab('curl'); setCopiedSnippet(false); }}>
              {__('REST API (curl)')}
            </AdminButton>
          </div>
          <pre className="overflow-x-auto rounded border border-emerald-200 bg-white/90 p-2.5 font-mono text-xs text-zinc-900">
            {snippet}
          </pre>
          <AdminButton type="button" variant="secondary" size="sm" onClick={() => void copyText(snippet, 'snippet')}>
            {copiedSnippet ? __('Copied') : __('Copy config')}
          </AdminButton>
        </div>
      </AdminAlert>
    </div>
  );
};
