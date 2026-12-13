import React, { useCallback, useEffect, useState } from 'react';
import {
  createApiToken,
  listApiTokens,
  revokeApiToken,
  type AdminApiTokenSummary,
} from '../../api/auth.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { ApiAuditLogPanel } from './ApiAuditLogPanel.tsx';
import { ApiTokenConnectBox } from './ApiTokenConnectBox.tsx';

interface ApiTokensPanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

export const ELEVATED_API_SCOPES = new Set(['theme_code:write', 'plugin_code:write', 'admin']);

export const ApiTokensPanel: React.FC<ApiTokensPanelProps> = ({ csrfToken, onApiError }) => {
  const { __, _n } = useI18n();
  const [tokens, setTokens] = useState<AdminApiTokenSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [name, setName] = useState('');
  const [preset, setPreset] = useState('safe_draft_assistant');
  const [expiresDays, setExpiresDays] = useState('30');
  const [revealedToken, setRevealedToken] = useState<string | null>(null);
  const [revoking, setRevoking] = useState<AdminApiTokenSummary | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listApiTokens();
      setTokens(res.items);
    } catch (error) {
      onApiError(error, __('Could not load API tokens.'));
    } finally {
      setLoading(false);
    }
  }, [onApiError, __]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !name.trim()) return;
    const daysNum = expiresDays.trim() ? Number(expiresDays) : null;
    setBusy(true);
    setRevealedToken(null);
    try {
      const created = await createApiToken(name.trim(), daysNum, csrfToken, { preset });
      setRevealedToken(created.token);
      setName('');
      await refresh();
    } catch (error) {
      onApiError(error, __('Could not create API token.'));
    } finally {
      setBusy(false);
    }
  };

  const handleRevoke = async () => {
    if (!csrfToken || !revoking) return;
    setBusy(true);
    try {
      await revokeApiToken(revoking.id, csrfToken);
      setRevoking(null);
      await refresh();
    } catch (error) {
      onApiError(error, __('Could not revoke API token.'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-4 border-t border-zinc-200 pt-5" aria-label={__('API Tokens')}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__('Admin API Tokens')}</h3>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__('Use Bearer tokens for AI agents, MCP servers, and automation scripts.')}
          </p>
        </div>
        <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void refresh()}>
          {__('Refresh')}
        </AdminButton>
      </div>

      {revealedToken && <ApiTokenConnectBox token={revealedToken} />}

      <AdminSubPanel divider={false}>
        <form className="flex flex-wrap items-end gap-3" onSubmit={handleCreate}>
          <label className="flex min-w-[200px] flex-1 flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Token name')}</span>
            <input
              className={ADMIN_CONTROL_CLASS}
              required
              maxLength={80}
              placeholder="cursor-agent"
              value={name}
              onChange={(e) => setName(e.target.value)}
              disabled={busy}
            />
          </label>
          <label className="flex min-w-[180px] flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Permission preset')}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={preset}
              onChange={(e) => setPreset(e.target.value)}
              disabled={busy}
            >
              <option value="safe_draft_assistant">{__('Safe Draft Assistant (Recommended)')}</option>
              <option value="full_site_builder">{__('Full Site Builder')}</option>
              <option value="theme_developer">{__('Theme Developer (Code + functions.js)')}</option>
              <option value="full_stack_developer">{__('Full-Stack Developer (Theme + Plugin + Publish)')}</option>
              <option value="read_only">{__('Read-only (Headless)')}</option>
            </select>
          </label>
          <label className="flex w-36 flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Expires (days)')}</span>
            <input
              type="number"
              min={1}
              max={365}
              className={ADMIN_CONTROL_CLASS}
              value={expiresDays}
              onChange={(e) => setExpiresDays(e.target.value)}
              disabled={busy}
            />
          </label>
          <AdminButton type="submit" variant="primary" size="md" loading={busy} disabled={!csrfToken || !name.trim()}>
            {__('Create token')}
          </AdminButton>
        </form>
      </AdminSubPanel>

      {tokens.length === 0 ? (
        <AdminEmptyState>
          {loading ? __('Loading…') : __('No API tokens yet.')}
        </AdminEmptyState>
      ) : (
        <div className="w-full overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold uppercase tracking-wider text-zinc-600">
              <tr>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Name')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Account')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Prefix')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Scopes')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Status')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Last used')}</th>
                <th className="whitespace-nowrap px-3 py-2.5">{__('Actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {tokens.map((tok) => (
                <tr key={tok.id} className="hover:bg-zinc-50/70">
                  <td className="px-3 py-2.5 font-medium text-zinc-950">{tok.name}</td>
                  <td className="px-3 py-2.5 text-xs text-zinc-700">{tok.username}</td>
                  <td className="px-3 py-2.5 font-mono text-xs text-zinc-600">{tok.token_prefix}...</td>
                  <td className="px-3 py-2.5">
                    <div className="flex flex-wrap gap-1">
                      <AdminBadge tone="neutral">
                        {_n('{{count}} scope', '{{count}} scopes', tok.scopes.length)}
                      </AdminBadge>
                      {tok.scopes
                        .filter((s) => ELEVATED_API_SCOPES.has(s))
                        .map((s) => (
                          <AdminBadge key={s} tone="warning">
                            {s}
                          </AdminBadge>
                        ))}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    <AdminBadge tone={tok.revoked_at ? 'neutral' : 'success'}>
                      {tok.revoked_at ? __('Revoked') : __('Active')}
                    </AdminBadge>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 tabular-nums text-xs text-zinc-500">
                    {tok.last_used_at ? formatSiteDateTime(tok.last_used_at) : __('Never')}
                  </td>
                  <td className="px-3 py-2.5">
                    {!tok.revoked_at && (
                      <AdminButton
                        variant="danger"
                        size="sm"
                        disabled={busy || !csrfToken}
                        onClick={() => setRevoking(tok)}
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

      <ApiAuditLogPanel onApiError={onApiError} />

      <ConfirmDialog
        open={revoking !== null}
        title={__('Revoke API token?')}
        description={
          revoking
            ? __('Agents using "{{name}}" will immediately lose access.', { name: revoking.name })
            : ''
        }
        confirmLabel={__('Revoke')}
        busy={busy}
        onCancel={() => setRevoking(null)}
        onConfirm={() => void handleRevoke()}
      />
    </section>
  );
};
