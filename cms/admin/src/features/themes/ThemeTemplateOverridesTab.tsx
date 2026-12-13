import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  getTemplateOverrides,
  resetTemplateOverride,
  type TypedTemplateOverride,
} from '../../api/builder.ts';
import { ApiClientError } from '../../api/client.ts';
import { getStudioTemplateDocument } from '../../api/studio.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
  type AdminAlertTone,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';

interface ThemeTemplateOverridesTabProps {
  active: boolean;
  csrfToken: string | null;
  themeRevision: number;
  onNavigateHash?: (hash: string) => void;
  onApiError: (cause: unknown, fallback: string) => void;
  onResetComplete?: () => void;
}

export const ThemeTemplateOverridesTab: React.FC<ThemeTemplateOverridesTabProps> = ({
  active,
  csrfToken,
  themeRevision,
  onNavigateHash,
  onApiError,
  onResetComplete,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const [items, setItems] = useState<TypedTemplateOverride[]>([]);
  const [loading, setLoading] = useState(false);
  const [resettingKey, setResettingKey] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [notice, setNotice] = useState<{ tone: AdminAlertTone; text: string } | null>(null);
  const seqRef = useRef(0);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;

  const loadOverrides = useCallback(() => {
    if (!csrfToken) return;
    const seq = ++seqRef.current;
    setLoading(true);
    void getTemplateOverrides()
      .then(rows => {
        if (seq !== seqRef.current) return;
        setItems(rows.items);
      })
      .catch(cause => {
        if (seq !== seqRef.current) return;
        setNotice({
          tone: 'error',
          text: cause instanceof Error ? cause.message : __('Could not load template overrides.'),
        });
        onErrorRef.current(cause, __('Could not load template overrides.'));
      })
      .finally(() => {
        if (seq === seqRef.current) setLoading(false);
      });
  }, [csrfToken]);

  useEffect(() => {
    if (!active || !csrfToken) return;
    loadOverrides();
    return () => {
      seqRef.current += 1;
    };
  }, [active, csrfToken, themeRevision, loadOverrides]);

  const handleReset = async (item: TypedTemplateOverride) => {
    if (!csrfToken || resettingKey) return;
    const seq = seqRef.current;
    const key = item.canonical_target_key;
    const confirmed = await confirmActionMessage(
      __('Reset site template “{{value1}}” to the next theme/core source? The customized layout will be removed and cannot be recovered.', { value1: key }),
    );
    if (!confirmed) return;
    setResettingKey(key);
    setNotice(null);
    try {
      const snapshot = await getStudioTemplateDocument(key, '');
      if (seq !== seqRef.current) return;
      if (snapshot.override_id !== item.id || snapshot.version !== item.version) {
        setNotice({ tone: 'error', text: __('Conflict 412: the server version changed; reset canceled. Reopen and compare.') });
        return;
      }
      const result = await resetTemplateOverride(item.id, item.version, csrfToken, snapshot.source_token);
      if (seq !== seqRef.current) return;
      setNotice({
        tone: 'success',
        text: __('Reset {{value1}}. Effective source: {{value2}}.', {
          value1: result.canonical_target_key,
          value2: result.next_effective_source.label,
        }),
      });
      setItems(prev => prev.filter(row => row.id !== item.id));
      onResetComplete?.();
    } catch (cause) {
      if (seq !== seqRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 412) {
        setNotice({ tone: 'error', text: __('Conflict 412: the server version changed; reset canceled. Reopen and compare.') });
      } else {
        setNotice({
          tone: 'error',
          text: cause instanceof Error ? cause.message : __('Could not reset the site template override.'),
        });
        onErrorRef.current(cause, __('Could not reset the site template override.'));
      }
    } finally {
      if (seq === seqRef.current) setResettingKey(null);
    }
  };

  const query = search.trim().toLocaleLowerCase();
  const filtered = query
    ? items.filter(item => item.canonical_target_key.toLocaleLowerCase().includes(query))
    : items;

  return (
    <section className="space-y-4" aria-label={__('Site template overrides')} data-testid="themes-overrides-tab">
      <AdminSubPanel divider={false} className="flex flex-wrap items-center justify-between gap-3">
        <div className="space-y-0.5">
          <h3 className="text-base font-semibold text-zinc-950">
            {__('Site template overrides ({{count}})', { count: items.length })}
          </h3>
          <p className="text-xs text-zinc-600">
            {__('Your customized layouts replace the theme defaults. Reset a layout to return to the theme design without changing other layouts.')}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {onNavigateHash && (
            <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/studio/templates')}>
              {__('Open Templates in Studio')}
            </AdminButton>
          )}
          <AdminButton variant="secondary" size="sm" loading={loading} disabled={Boolean(resettingKey)} onClick={loadOverrides}>
            {__('Reload list')}
          </AdminButton>
        </div>
      </AdminSubPanel>

      <input
        type="search"
        aria-label={__('Search template overrides')}
        placeholder={__('Search template overrides…')}
        value={search}
        onChange={event => setSearch(event.target.value)}
        className={ADMIN_TOOLBAR_INPUT_CLASS}
      />

      {notice && <AdminAlert tone={notice.tone}>{notice.text}</AdminAlert>}

      {filtered.length > 0 ? (
        <div className="divide-y divide-zinc-200 border-t border-zinc-200">
          {filtered.map(item => (
            <article key={item.id} className="flex min-w-0 flex-wrap items-center justify-between gap-3 py-3.5">
              <div className="min-w-0">
                <strong className="break-all text-sm font-semibold text-zinc-950">{item.canonical_target_key}</strong>
                <p className="text-xs text-zinc-600">{item.effective_source?.label ?? __('Site override')}</p>
                <p className="break-all text-xs text-zinc-500">
                  {__('Original theme: {{theme}}', { theme: item.base_theme_id ?? __('Default') })}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                {onNavigateHash && (
                  <AdminButton
                    variant="secondary"
                    size="sm"
                    onClick={() => onNavigateHash(`#/studio/templates/${encodeURIComponent(item.canonical_target_key)}`)}
                  >
                    {__('Customize in Studio')}
                  </AdminButton>
                )}
                <AdminButton
                  variant="danger"
                  size="sm"
                  loading={resettingKey === item.canonical_target_key}
                  disabled={Boolean(resettingKey) || loading}
                  onClick={() => void handleReset(item)}
                >
                  {resettingKey === item.canonical_target_key ? __('Resetting…') : __('Reset override')}
                </AdminButton>
              </div>
            </article>
          ))}
        </div>
      ) : (
        <AdminEmptyState
          action={query ? (
            <AdminButton variant="secondary" size="sm" onClick={() => setSearch('')}>
              {__('Reset search')}
            </AdminButton>
          ) : undefined}
        >
          {items.length === 0
            ? __('No customized layouts. The website uses its theme defaults.')
            : __('No site template overrides match your search.')}
        </AdminEmptyState>
      )}
    </section>
  );
};
