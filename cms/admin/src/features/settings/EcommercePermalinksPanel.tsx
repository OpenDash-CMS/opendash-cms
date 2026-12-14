import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiClientError, type PermalinkConflictItem } from '../../api/client.ts';
import {
  getCommercePermalinks,
  putCommercePermalinks,
  type CommercePermalinksSnapshot,
  type StorefrontSlugs,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useI18n, _x } from '../../i18n/index.tsx';

interface Props {
  active: boolean;
  siteInstanceId: string;
  actorId: number | null;
  csrfToken: string | null;
  commerceEnabled?: boolean;
  onApiError?: (error: unknown) => void;
  onDirtyChange: (dirty: boolean) => void;
}

const DEFAULT_SLUGS: StorefrontSlugs = {
  shop: 'shop',
  cart: 'cart',
  checkout: 'checkout',
  order_received: 'order-received',
  orders_lookup: 'orders/lookup',
  account: 'account',
  downloads_claim: 'downloads/claim',
};

type DraftRecord = { baselineVersion: number; draft: StorefrontSlugs };
const pendingCommerceDrafts = new Map<string, DraftRecord>();

export function discardCommercePermalinkDraft(siteId: string, userId: number): void {
  pendingCommerceDrafts.delete(`${siteId}:${userId}`);
}

export function clearCommercePermalinkDrafts(): void {
  pendingCommerceDrafts.clear();
}

function sameSlugs(a: StorefrontSlugs, b: StorefrontSlugs): boolean {
  return a.shop === b.shop
    && a.cart === b.cart
    && a.checkout === b.checkout
    && a.order_received === b.order_received
    && a.orders_lookup === b.orders_lookup
    && a.account === b.account
    && a.downloads_claim === b.downloads_claim;
}

function cleanPreviewSegment(raw: string, fallback: string): string {
  const clean = raw.trim().replace(/^\/+|\/+$/g, '');
  return clean || fallback;
}

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : _x("Unable to connect to the server.", "permalink.network_error");
}

export function EcommercePermalinksPanel({
  active,
  siteInstanceId,
  actorId,
  csrfToken,
  commerceEnabled,
  onApiError,
  onDirtyChange,
}: Props) {
  const { __ } = useI18n();
  const confirmActionMessage = useAdminConfirm();
  const key = actorId === null ? null : `${siteInstanceId}:${actorId}`;
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onDirtyRef = useRef(onDirtyChange);
  onDirtyRef.current = onDirtyChange;
  const mounted = useRef(true);

  const [saved, setSaved] = useState<CommercePermalinksSnapshot | null>(null);
  const [draft, setDraft] = useState<StorefrontSlugs | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [stale, setStale] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [conflicts, setConflicts] = useState<PermalinkConflictItem[]>([]);
  const draftRef = useRef<StorefrontSlugs | null>(null);
  draftRef.current = draft;
  const loadSerialRef = useRef(0);
  const loadInFlightRef = useRef(false);

  const dirty = Boolean(saved && draft && !sameSlugs(draft, saved.slugs));
  useEffect(() => { onDirtyRef.current(dirty); }, [dirty]);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; onDirtyRef.current(false); };
  }, []);

  const updateDraft = useCallback((next: StorefrontSlugs) => {
    setDraft(next);
    setConflicts([]);
    setNotice(null);
    if (key && saved) {
      if (sameSlugs(next, saved.slugs)) pendingCommerceDrafts.delete(key);
      else pendingCommerceDrafts.set(key, { baselineVersion: saved.version, draft: next });
    }
  }, [key, saved]);

  const load = useCallback(async (signal?: AbortSignal) => {
    if (key === null) return;
    const serial = ++loadSerialRef.current;
    loadInFlightRef.current = true;
    setLoading(true);
    setError(null);
    setConflicts([]);
    try {
      const snap = await getCommercePermalinks(signal);
      if (signal?.aborted || !mounted.current || serial !== loadSerialRef.current) return;
      setSaved(snap);
      const remembered = pendingCommerceDrafts.get(key);
      if (remembered) {
        setDraft({ ...remembered.draft });
        setStale(remembered.baselineVersion !== snap.version);
      } else {
        setDraft({ ...snap.slugs });
        setStale(false);
      }
    } catch (reason) {
      if (signal?.aborted || !mounted.current || serial !== loadSerialRef.current) return;
      setError(errorText(reason));
      onApiErrorRef.current?.(reason);
    } finally {
      if (!signal?.aborted && mounted.current && serial === loadSerialRef.current) {
        loadInFlightRef.current = false;
        setLoading(false);
      }
    }
  }, [key]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const discardStaleAndReload = useCallback(() => {
    if (!key) return;
    pendingCommerceDrafts.delete(key);
    setDraft(null);
    setStale(false);
    setConflicts([]);
    setNotice(__("Draft discarded; loading the latest server version."));
    void load();
  }, [key, load, __]);

  const submitSave = useCallback(async () => {
    if (!saved || !draft || !key || !csrfToken || !dirty || stale || saving || loadInFlightRef.current) return;
    const payload = draft;
    const baselineVersion = saved.version;
    setSaving(true);
    setError(null);
    setConflicts([]);
    setNotice(null);
    try {
      const result = await putCommercePermalinks(payload, baselineVersion, csrfToken);
      if (!mounted.current) return;
      setSaved(result);
      const latest = draftRef.current;
      if (latest && !sameSlugs(latest, payload)) {
        pendingCommerceDrafts.set(key, { baselineVersion: result.version, draft: latest });
      } else {
        pendingCommerceDrafts.delete(key);
        setDraft({ ...result.slugs });
      }
      setStale(false);
      setNotice(__("Commerce storefront URLs saved. Matching navigation menu items were updated automatically."));
    } catch (reason) {
      if (!mounted.current) return;
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(__("Settings were changed in another session (412). Your draft is retained; load the latest version and compare before saving again."));
      } else if (reason instanceof ApiClientError && reason.status === 409) {
        setError(__("URL conflict (409). Server response: {{message}}. No changes were saved.", { message: errorText(reason) }));
        setConflicts(reason.conflicts ?? []);
      } else {
        setError(errorText(reason));
      }
      onApiErrorRef.current?.(reason);
    } finally {
      if (mounted.current) setSaving(false);
    }
  }, [saved, draft, key, csrfToken, dirty, stale, saving, __]);

  useAdminSaveShortcut(
    Boolean(active && saved && draft && key && csrfToken && dirty && !stale && !saving && !loadInFlightRef.current),
    () => { void submitSave(); },
  );

  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitSave();
  }

  const fields: Array<{ field: keyof StorefrontSlugs; label: string; hint: string; maxSegments: string }> = [
    { field: 'shop', label: __("Shop"), hint: __("Main storefront catalog page, e.g. cua-hang"), maxSegments: '1-2' },
    { field: 'cart', label: __("Cart"), hint: __("Shopping cart page, e.g. gio-hang"), maxSegments: '1-2' },
    { field: 'checkout', label: __("Checkout"), hint: __("Checkout form page, e.g. thanh-toan"), maxSegments: '1-2' },
    { field: 'order_received', label: __("Order received"), hint: __("Order confirmation route after checkout"), maxSegments: '1-2' },
    { field: 'orders_lookup', label: __("Order lookup"), hint: __("Guest order tracking route, e.g. orders/lookup or tra-cuu-don"), maxSegments: '1-2' },
    { field: 'account', label: __("Customer account"), hint: __("Account dashboard; order history automatically uses /{account}/orders"), maxSegments: '1-2' },
    { field: 'downloads_claim', label: __("Digital downloads"), hint: __("Download claim link used in fulfillment emails"), maxSegments: '1-2' },
  ];

  const previewUrls = draft ? [
    { label: __("Shop"), path: `/${cleanPreviewSegment(draft.shop, 'shop')}` },
    { label: __("Cart"), path: `/${cleanPreviewSegment(draft.cart, 'cart')}` },
    { label: __("Checkout"), path: `/${cleanPreviewSegment(draft.checkout, 'checkout')}` },
    { label: __("Order received"), path: `/${cleanPreviewSegment(draft.order_received, 'order-received')}` },
    { label: __("Order lookup"), path: `/${cleanPreviewSegment(draft.orders_lookup, 'orders/lookup')}` },
    { label: __("Account"), path: `/${cleanPreviewSegment(draft.account, 'account')}` },
    { label: __("Account orders"), path: `/${cleanPreviewSegment(draft.account, 'account')}/orders` },
    { label: __("Digital downloads"), path: `/${cleanPreviewSegment(draft.downloads_claim, 'downloads/claim')}` },
  ] : [];

  return (
    <div className="space-y-5" data-testid="ecommerce-permalinks-panel">
      {commerceEnabled === false && (
        <AdminAlert tone="info">
          {__("Commerce is currently disabled. Changes here are saved for when you enable Commerce in Settings -> Commerce.")}
        </AdminAlert>
      )}
      {loading && <p role="status" className="text-sm text-zinc-500">{__("Loading storefront permalink settings…")}</p>}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {conflicts.length > 0 && (
        <div role="alert" className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-3 text-sm text-rose-900" data-testid="ecommerce-permalink-conflicts">
          <p className="font-semibold">{__("Conflicting URLs (up to 20 items from the server):")}</p>
          <ul className="mt-2 list-inside list-disc space-y-1 break-all font-mono text-xs">
            {conflicts.map((item, index) => (
              <li key={`${item.path}:${item.new_target}:${index}`}>
                <span className="font-semibold">{item.path}</span> — {__("{{newTarget}} conflicts with {{existingTarget}}", { newTarget: item.new_target, existingTarget: item.existing_target })}
              </li>
            ))}
          </ul>
        </div>
      )}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {stale && (
        <AdminAlert tone="warning" className="space-y-2">
          <p>{__("Server settings are newer than the version you started editing. Your draft is retained and Save is temporarily disabled to prevent overwriting.")}</p>
          <div className="flex flex-wrap gap-2">
            <AdminButton variant="secondary" size="sm" disabled={loading || saving} onClick={() => { void load(); }}>
              {__("Check latest version")}
            </AdminButton>
            <AdminButton variant="secondary" size="sm" disabled={loading || saving} onClick={discardStaleAndReload}>
              {__("Discard draft and use latest version")}
            </AdminButton>
          </div>
        </AdminAlert>
      )}
      {!loading && (!saved || !draft) && (
        <AdminButton variant="primary" onClick={() => { void load(); }}>{__("Try reloading")}</AdminButton>
      )}
      {saved && draft && (
        <form onSubmit={onSubmit} className="space-y-6">
          <p className="text-xs text-zinc-600">
            {__("Customize storefront routes using 1 or 2 lowercase kebab-case segments (e.g. shop or orders/lookup). Leading slashes and trailing slashes are normalized automatically; in multilingual mode, active secondary locales prefix these routes cleanly.")}
          </p>
          <div className="grid gap-x-8 gap-y-5 sm:grid-cols-2">
            {fields.map(({ field, label: fieldLabel, maxSegments, hint }) => (
              <div key={field} className="space-y-1.5 border-t border-zinc-100 pt-3.5 text-sm text-zinc-800">
                <label htmlFor={`commerce-permalink-${field}`} className="block font-medium text-zinc-900">
                  {fieldLabel} <span className="font-normal text-zinc-500">({maxSegments})</span>
                </label>
                <div className="flex items-center gap-1.5">
                  <span className="font-mono text-xs text-zinc-500">/</span>
                  <input
                    id={`commerce-permalink-${field}`}
                    data-testid={`commerce-permalink-input-${field}`}
                    className={`${ADMIN_CONTROL_CLASS} font-mono`}
                    disabled={loading || saving}
                    value={draft[field]}
                    onChange={event => updateDraft({ ...draft, [field]: event.target.value })}
                    placeholder={DEFAULT_SLUGS[field]}
                  />
                </div>
                <p className="text-xs text-zinc-500">{hint}</p>
              </div>
            ))}
          </div>

          <div className="space-y-1.5 border-t border-zinc-200 pt-4" data-testid="commerce-permalink-preview">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-zinc-500">{__("Storefront URL preview")}</h3>
            <div className="grid gap-x-6 gap-y-1.5 sm:grid-cols-2 text-sm">
              {previewUrls.map(({ label: previewLabel, path }) => (
                <p key={previewLabel} className="break-all">
                  <span className="mr-2 font-medium text-zinc-800">{previewLabel}:</span>
                  <code className="font-mono text-xs text-zinc-700">{path}</code>
                </p>
              ))}
            </div>
          </div>

          {dirty && (
            <AdminAlert tone="warning">
              {__("Changing storefront URLs updates matching menu items automatically, while old bookmarked URLs will stop resolving unless you add rules in")} <a href="#/redirects" className="underline transition-colors hover:text-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent">{__("Redirects & 404")}</a>.
            </AdminAlert>
          )}

          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <AdminButton type="submit" variant="primary" loading={saving} disabled={!csrfToken || !dirty || stale || loading}>
              {saving ? __("Saving…") : __("Save store permalinks")}
            </AdminButton>
            <AdminButton variant="secondary" disabled={!dirty || stale || saving} onClick={async () => {
              if (!key || !saved) return;
              if (await confirmActionMessage(__("Discard unsaved Commerce permalink changes?"))) {
                pendingCommerceDrafts.delete(key);
                setDraft({ ...saved.slugs });
                setConflicts([]);
                setError(null);
              }
            }}>
              {__("Discard changes")}
            </AdminButton>
            <AdminButton variant="ghost" disabled={loading || saving || sameSlugs(draft, DEFAULT_SLUGS)} onClick={() => {
              updateDraft({ ...DEFAULT_SLUGS });
            }}>
              {__("Restore defaults")}
            </AdminButton>
            <span className="text-xs text-zinc-500">{dirty ? __("Unsaved changes") : __("Synced")}</span>
          </div>
        </form>
      )}
    </div>
  );
}
