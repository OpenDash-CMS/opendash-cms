import React, { useEffect, useState } from 'react';
import {
  getOAuthAuthorizeContext,
  submitOAuthAuthorizeDecision,
  type OAuthAuthorizeContext,
} from '../../api/oauth.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

interface OAuthAuthorizePageProps {
  csrfToken: string | null;
  rawHash: string;
  onBackToDashboard: () => void;
}

export const OAuthAuthorizePage: React.FC<OAuthAuthorizePageProps> = ({
  csrfToken,
  rawHash,
  onBackToDashboard,
}) => {
  const { __ } = useI18n();
  const [ctx, setCtx] = useState<OAuthAuthorizeContext | null>(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);

  const queryPart = rawHash.includes('?') ? rawHash.split('?').slice(1).join('?') : '';

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    void getOAuthAuthorizeContext(queryPart)
      .then((res) => {
        if (active) setCtx(res);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(err instanceof Error ? err.message : __('Invalid OAuth request.'));
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [queryPart, __]);

  const handleDecision = async (approve: boolean) => {
    if (!ctx || !csrfToken) return;
    setBusy(true);
    setError('');
    try {
      const res = await submitOAuthAuthorizeDecision(
        {
          client_id: ctx.client_id,
          redirect_uri: ctx.redirect_uri,
          code_challenge: ctx.code_challenge,
          scopes: ctx.scopes,
          state: ctx.state,
          resource: ctx.resource,
          approve,
        },
        csrfToken,
      );
      window.location.assign(res.redirect_to);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : __('Could not complete OAuth authorization.'));
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center bg-zinc-50 p-4">
      <div className="w-full max-w-lg space-y-5 rounded-2xl border border-zinc-200 bg-white p-6 shadow-sm">
        <div>
          <h1 className="text-lg font-semibold text-zinc-950">{__('Authorize MCP Application')}</h1>
          <p className="mt-1 text-sm text-zinc-600">
            {__('Review the application and permissions before granting access to your OpenDash site.')}
          </p>
        </div>

        {loading && <p className="text-sm text-zinc-500">{__('Loading authorization details...')}</p>}
        {error && (
          <div className="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">
            {error}
          </div>
        )}

        {ctx && (
          <div className="space-y-4">
            <div className="rounded-xl border border-zinc-200 bg-zinc-50 p-4 text-sm">
              <div className="font-semibold text-zinc-950">{ctx.client_name}</div>
              <div className="mt-1 text-xs text-zinc-600">
                {__('Redirect destination:')}{' '}
                <code className="rounded bg-white px-1.5 py-0.5">{ctx.redirect_origin}</code>
              </div>
            </div>

            {ctx.high_risk_theme_code && (
              <div className="rounded-xl border border-amber-300 bg-amber-50 p-3.5 text-xs text-amber-950">
                <strong>{__('High-privilege scope requested:')}</strong>{' '}
                {__('theme_code:write allows editing theme templates, assets, and server-side functions.js.')}
              </div>
            )}
            {ctx.high_risk_plugin_code && (
              <div className="rounded-xl border border-amber-300 bg-amber-50 p-3.5 text-xs text-amber-950">
                <strong>{__('High-privilege scope requested:')}</strong>{' '}
                {__('plugin_code:write allows creating and editing server-side folder plugins and plugin.js.')}
              </div>
            )}

            <div>
              <div className="mb-2 text-xs font-semibold uppercase tracking-wider text-zinc-500">
                {__('Requested permissions')}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {ctx.scopes.map((s) => (
                  <AdminBadge key={s} tone={s === 'theme_code:write' || s === 'plugin_code:write' ? 'warning' : 'neutral'}>
                    {s}
                  </AdminBadge>
                ))}
              </div>
            </div>

            <div className="flex flex-wrap justify-end gap-2.5 pt-2">
              <AdminButton
                variant="secondary"
                disabled={busy || !csrfToken}
                onClick={() => void handleDecision(false)}
              >
                {__('Deny')}
              </AdminButton>
              <AdminButton
                variant="primary"
                disabled={busy || !csrfToken}
                onClick={() => void handleDecision(true)}
              >
                {__('Approve')}
              </AdminButton>
            </div>
          </div>
        )}

        {!loading && !ctx && (
          <div className="flex justify-end">
            <AdminButton variant="secondary" onClick={onBackToDashboard}>
              {__('Back to Dashboard')}
            </AdminButton>
          </div>
        )}
      </div>
    </div>
  );
};
