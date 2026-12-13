import React, { useCallback, useEffect, useState } from 'react';
import {
  listOAuthClients,
  revokeOAuthClient,
  type OAuthClientSummary,
} from '../../api/oauth.ts';
import { AdminBadge, AdminButton, AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { ELEVATED_API_SCOPES } from './ApiTokensPanel.tsx';

interface OAuthAppsPanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

export const OAuthAppsPanel: React.FC<OAuthAppsPanelProps> = ({ csrfToken, onApiError }) => {
  const { __ } = useI18n();
  const [clients, setClients] = useState<OAuthClientSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [revoking, setRevoking] = useState<OAuthClientSummary | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listOAuthClients();
      setClients(res.items);
    } catch (error) {
      onApiError(error, __('Could not load connected OAuth apps.'));
    } finally {
      setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleRevoke = async () => {
    if (!csrfToken || !revoking) return;
    setBusy(true);
    try {
      await revokeOAuthClient(revoking.client_id, csrfToken);
      setRevoking(null);
      await refresh();
    } catch (error) {
      onApiError(error, __('Could not revoke OAuth app.'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-4 border-t border-zinc-200 pt-5" aria-label={__('Connected OAuth Apps')}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__('Connected OAuth Apps (MCP)')}</h3>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__('Applications registered via OAuth 2.1 / Dynamic Client Registration.')}
          </p>
        </div>
        <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void refresh()}>
          {__('Refresh')}
        </AdminButton>
      </div>

      {clients.length === 0 ? (
        <AdminEmptyState>
          {loading ? __('Loading…') : __('No connected OAuth applications.')}
        </AdminEmptyState>
      ) : (
        <div className="w-full overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Application')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Scopes')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Status')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {clients.map((c) => (
                <tr key={c.client_id}>
                  <td className="px-3 py-2.5">
                    <div className="font-medium text-zinc-950">{c.client_name}</div>
                    <div className="text-xs text-zinc-500">{c.client_id}</div>
                  </td>
                  <td className="px-3 py-2.5">
                    <div className="flex flex-wrap gap-1">
                      {c.scopes.map((s) => (
                        <AdminBadge key={s} tone={ELEVATED_API_SCOPES.has(s) ? 'warning' : 'neutral'}>
                          {s}
                        </AdminBadge>
                      ))}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    {c.revoked_at ? (
                      <AdminBadge tone="neutral">{__('Revoked')}</AdminBadge>
                    ) : (
                      <AdminBadge tone="success">{__('Active')}</AdminBadge>
                    )}
                  </td>
                  <td className="px-3 py-2.5">
                    {!c.revoked_at && (
                      <AdminButton
                        variant="danger"
                        size="sm"
                        disabled={busy || !csrfToken}
                        onClick={() => setRevoking(c)}
                      >
                        {__('Revoke')}
                      </AdminButton>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <ConfirmDialog
        open={revoking !== null}
        title={__('Revoke OAuth Application')}
        description={__('All active MCP access and refresh tokens for this application will be revoked immediately.')}
        confirmLabel={__('Revoke')}
        busy={busy}
        onConfirm={() => void handleRevoke()}
        onCancel={() => setRevoking(null)}
      />
    </section>
  );
};
