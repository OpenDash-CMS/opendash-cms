import React, { useEffect, useRef, useState } from 'react';
import {
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { copyTextWithFallback } from './ApiTokenConnectBox.tsx';
import { ApiTokensPanel } from './ApiTokensPanel.tsx';
import { OAuthAppsPanel } from './OAuthAppsPanel.tsx';

interface ApiMcpSettingsPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

export const ApiMcpSettingsPage: React.FC<ApiMcpSettingsPageProps> = ({ csrfToken, onApiError }) => {
  const { __ } = useI18n();
  const [copiedTarget, setCopiedTarget] = useState<'mcp' | 'rest' | null>(null);
  const [copyError, setCopyError] = useState(false);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => () => {
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
  }, []);

  const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:18766';
  const mcpUrl = `${origin}/mcp`;
  const restUrl = `${origin}/api/v1`;

  const handleCopy = async (target: 'mcp' | 'rest', value: string) => {
    const ok = await copyTextWithFallback(value);
    if (!ok) {
      setCopyError(true);
      return;
    }
    setCopyError(false);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    setCopiedTarget(target);
    copyTimerRef.current = window.setTimeout(() => {
      setCopiedTarget(null);
      copyTimerRef.current = null;
    }, 2000);
  };

  return (
    <div className="w-full min-w-0 space-y-6" data-testid="api-mcp-settings">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={__('API & MCP')}
        description={__('Configure MCP server access, REST API bearer tokens, connected OAuth apps, and recent agent activity.')}
      />

      <AdminSubPanel divider={false} aria-label={__('MCP and REST API Endpoints')} className="space-y-3">
        <div>
          <h3 className="text-sm font-semibold text-zinc-950">{__('MCP & REST API Endpoints')}</h3>
          <p className="mt-0.5 text-xs text-zinc-600">
            {__('Use the MCP URL for OAuth 2.1 clients or combine either endpoint with a Personal Access Token.')}
          </p>
        </div>

        {copyError && <AdminAlert tone="error">{__('Copy failed')}</AdminAlert>}

        <div className="space-y-2.5">
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <div className="min-w-0 flex-1 space-y-1">
              <div className="text-xs font-medium text-zinc-700">
                {__('MCP Server (Streamable HTTP + OAuth 2.1)')}
              </div>
              <code
                data-testid="mcp-endpoint-url"
                className="block w-full break-all rounded border border-zinc-200 bg-white px-2.5 py-1.5 font-mono text-xs text-zinc-900"
              >
                {mcpUrl}
              </code>
            </div>
            <AdminButton
              type="button"
              variant="secondary"
              size="sm"
              data-testid="copy-mcp-endpoint"
              aria-label={__('Copy MCP endpoint URL')}
              onClick={() => void handleCopy('mcp', mcpUrl)}
            >
              {copiedTarget === 'mcp' ? __('Copied') : __('Copy')}
            </AdminButton>
          </div>

          <div className="flex flex-col gap-2 border-t border-zinc-200/80 pt-2.5 sm:flex-row sm:items-center sm:justify-between">
            <div className="min-w-0 flex-1 space-y-1">
              <div className="text-xs font-medium text-zinc-700">
                {__('REST API v1 (Bearer token)')}
              </div>
              <code
                data-testid="rest-endpoint-url"
                className="block w-full break-all rounded border border-zinc-200 bg-white px-2.5 py-1.5 font-mono text-xs text-zinc-900"
              >
                {restUrl}
              </code>
            </div>
            <AdminButton
              type="button"
              variant="secondary"
              size="sm"
              data-testid="copy-rest-endpoint"
              aria-label={__('Copy REST API endpoint URL')}
              onClick={() => void handleCopy('rest', restUrl)}
            >
              {copiedTarget === 'rest' ? __('Copied') : __('Copy')}
            </AdminButton>
          </div>
        </div>
      </AdminSubPanel>

      <ApiTokensPanel csrfToken={csrfToken} onApiError={onApiError} />
      <OAuthAppsPanel csrfToken={csrfToken} onApiError={onApiError} />
    </div>
  );
};
