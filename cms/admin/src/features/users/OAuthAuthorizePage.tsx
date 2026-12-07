import React, { useEffect, useState } from 'react';
import {
  getOAuthAuthorizeContext,
  submitOAuthAuthorizeDecision,
  type OAuthAuthorizeContext,
} from '../../api/oauth.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { N__, useI18n } from '../../i18n/index.tsx';

interface OAuthAuthorizePageProps {
  csrfToken: string | null;
  rawHash: string;
  onBackToDashboard: () => void;
}

export interface OAuthScopeDescription {
  title: string;
  description: string;
}

export const OAUTH_SCOPE_DESCRIPTIONS: Record<string, OAuthScopeDescription> = {
  'site:read': { title: N__('Read site info'), description: N__('View site title, settings metadata, themes, and active locales.') },
  'content:read': { title: N__('Read content'), description: N__('Read posts, pages, custom entries, taxonomies, and media metadata.') },
  'content:write': { title: N__('Create & edit content'), description: N__('Create and update draft posts, pages, custom entries, and terms.') },
  'content:publish': { title: N__('Publish content'), description: N__('Publish, schedule, unpublish, or trash entries.') },
  'builder:write': { title: N__('Edit Studio layouts'), description: N__('Modify Studio blocks, patterns, menus, and template overrides.') },
  'design:write': { title: N__('Edit design tokens'), description: N__('Update site design tokens, typography, and theme options.') },
  'media:write': { title: N__('Upload & manage media'), description: N__('Upload, replace, and update images and MP4 videos.') },
  'schema:write': { title: N__('Edit content models'), description: N__('Create or update content types, field groups, and taxonomies.') },
  'theme_code:write': { title: N__('Edit theme code'), description: N__('Create and edit theme templates, assets, and server-side functions.js.') },
  'plugin_code:write': { title: N__('Edit plugin code'), description: N__('Create and edit server-side folder plugins and plugin.js.') },
  'mcp:access': { title: N__('Use MCP server'), description: N__('Connect via the Model Context Protocol endpoint (/mcp).') },
  admin: { title: N__('Administrator access'), description: N__('Full administrative control across site content and configuration.') },
};

export function describeOAuthScope(scope: string, __: (msgid: string) => string): OAuthScopeDescription {
  const entry = OAUTH_SCOPE_DESCRIPTIONS[scope];
  return entry ? { title: __(entry.title), description: __(entry.description) } : { title: scope, description: __('Custom permission scope.') };
}

export const OAuthAuthorizePage: React.FC<OAuthAuthorizePageProps> = ({ csrfToken, rawHash, onBackToDashboard }) => {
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
      .then((res) => { if (active) setCtx(res); })
      .catch((err: unknown) => { if (active) setError(err instanceof Error ? err.message : __('Invalid OAuth request.')); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [queryPart, __]);

  const handleDecision = async (approve: boolean) => {
    if (!ctx || !csrfToken) return;
    setBusy(true);
    setError('');
    try {
      const res = await submitOAuthAuthorizeDecision({
        client_id: ctx.client_id, redirect_uri: ctx.redirect_uri, code_challenge: ctx.code_challenge,
        scopes: ctx.scopes, state: ctx.state, resource: ctx.resource, approve,
      }, csrfToken);
      window.location.assign(res.redirect_to);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : __('Could not complete OAuth authorization.'));
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center bg-od-canvas p-4">
      <div className="w-full max-w-lg space-y-5 rounded-2xl border border-zinc-200 bg-white p-6 sm:p-8">
        <div>
          <div className="mb-3 flex items-center gap-2.5">
            <div className="od-logo" aria-hidden="true">O</div>
            <span className="text-xs font-semibold uppercase tracking-widest text-od-accent">OpenDash CMS</span>
          </div>
          <h1 className="text-lg font-semibold text-zinc-950">{__('Authorize MCP Application')}</h1>
          <p className="mt-1 text-sm text-zinc-600">
            {__('Review the application and permissions before granting access to your OpenDash site.')}
          </p>
        </div>

        {loading && <p className="text-sm text-zinc-500">{__('Loading authorization details...')}</p>}
        {error && <AdminAlert tone="error">{error}</AdminAlert>}

        {ctx && (
          <div className="space-y-4">
            <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-4 text-sm">
              <div className="font-semibold text-zinc-950">{ctx.client_name}</div>
              <div className="mt-1.5 text-xs text-zinc-600">
                {__('Redirect destination:')}{' '}
                <code className="break-all rounded border border-zinc-200 bg-white px-1.5 py-0.5 text-zinc-900">
                  {ctx.redirect_origin}
                </code>
              </div>
            </div>

            {ctx.high_risk_theme_code && (
              <AdminAlert tone="warning" className="text-xs">
                <strong>{__('High-privilege scope requested:')}</strong>{' '}
                {__('theme_code:write allows editing theme templates, assets, and server-side functions.js.')}
              </AdminAlert>
            )}
            {ctx.high_risk_plugin_code && (
              <AdminAlert tone="warning" className="text-xs">
                <strong>{__('High-privilege scope requested:')}</strong>{' '}
                {__('plugin_code:write allows creating and editing server-side folder plugins and plugin.js.')}
              </AdminAlert>
            )}

            <div>
              <div className="mb-2 text-xs font-semibold uppercase tracking-wider text-zinc-500">
                {__('Requested permissions')}
              </div>
              <ul className="m-0 list-none divide-y divide-zinc-100 rounded-xl border border-zinc-200 bg-zinc-50/40 p-0">
                {ctx.scopes.map((s) => {
                  const info = describeOAuthScope(s, __);
                  const isHighRisk = s === 'theme_code:write' || s === 'plugin_code:write';
                  return (
                    <li key={s} className="flex flex-col gap-1 px-3.5 py-2.5 text-xs">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="font-semibold text-zinc-900">{info.title}</span>
                        <AdminBadge tone={isHighRisk ? 'warning' : 'neutral'}>{s}</AdminBadge>
                      </div>
                      <p className="m-0 text-zinc-600">{info.description}</p>
                    </li>
                  );
                })}
              </ul>
            </div>

            <div className="flex flex-wrap justify-end gap-2.5 pt-2">
              <AdminButton variant="secondary" disabled={busy || !csrfToken} onClick={() => void handleDecision(false)}>
                {__('Deny')}
              </AdminButton>
              <AdminButton variant="primary" loading={busy} disabled={busy || !csrfToken} onClick={() => void handleDecision(true)}>
                {__('Approve')}
              </AdminButton>
            </div>
          </div>
        )}

        {!loading && !ctx && (
          <div className="flex justify-end">
            <AdminButton variant="secondary" onClick={onBackToDashboard}>{__('Back to Dashboard')}</AdminButton>
          </div>
        )}
      </div>
    </div>
  );
};
