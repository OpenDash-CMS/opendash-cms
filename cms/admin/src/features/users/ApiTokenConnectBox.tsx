import React, { useState } from 'react';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

interface ApiTokenConnectBoxProps {
  token: string;
}

type SnippetTab = 'http_mcp' | 'stdio_mcp' | 'curl';

export const ApiTokenConnectBox: React.FC<ApiTokenConnectBoxProps> = ({ token }) => {
  const { __ } = useI18n();
  const [tab, setTab] = useState<SnippetTab>('http_mcp');
  const [copiedToken, setCopiedToken] = useState(false);
  const [copiedSnippet, setCopiedSnippet] = useState(false);

  const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:18766';

  const snippet =
    tab === 'http_mcp'
      ? JSON.stringify(
          {
            mcpServers: {
              opendash: {
                url: `${origin}/mcp`,
                headers: {
                  Authorization: `Bearer ${token}`,
                },
              },
            },
          },
          null,
          2,
        )
      : tab === 'stdio_mcp'
        ? JSON.stringify(
            {
              mcpServers: {
                opendash: {
                  command: 'opendash',
                  args: ['mcp'],
                  env: {
                    OPENDASH_URL: origin,
                    OPENDASH_TOKEN: token,
                  },
                },
              },
            },
            null,
            2,
          )
        : `curl -sS -H "Authorization: Bearer ${token}" "${origin}/api/v1/site/overview"`;

  const copyText = async (text: string, which: 'token' | 'snippet') => {
    if (!navigator.clipboard) return;
    await navigator.clipboard.writeText(text);
    if (which === 'token') {
      setCopiedToken(true);
    } else {
      setCopiedSnippet(true);
    }
  };

  return (
    <AdminAlert tone="success" className="space-y-3">
      <p className="font-medium">
        {__('Token created. Copy it now — it will not be shown again:')}
      </p>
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
          <AdminButton
            type="button"
            variant={tab === 'http_mcp' ? 'primary' : 'ghost'}
            size="sm"
            onClick={() => {
              setTab('http_mcp');
              setCopiedSnippet(false);
            }}
          >
            {__('MCP HTTP (Recommended)')}
          </AdminButton>
          <AdminButton
            type="button"
            variant={tab === 'stdio_mcp' ? 'primary' : 'ghost'}
            size="sm"
            onClick={() => {
              setTab('stdio_mcp');
              setCopiedSnippet(false);
            }}
          >
            {__('Claude Desktop (stdio)')}
          </AdminButton>
          <AdminButton
            type="button"
            variant={tab === 'curl' ? 'primary' : 'ghost'}
            size="sm"
            onClick={() => {
              setTab('curl');
              setCopiedSnippet(false);
            }}
          >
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
  );
};
