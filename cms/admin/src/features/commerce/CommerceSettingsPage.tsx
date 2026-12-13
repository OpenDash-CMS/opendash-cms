import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { ApiClientError } from '../../api/client.ts';
import { type AdminLocaleState } from '../../api/locales.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import {
  getCommerceSettings,
  listCommerceShippingZones,
  putCommerceSettings,
  putCommerceShippingZones,
  type CommerceSettingsV1,
  type ShippingZoneInput,
} from '../../api/commerce.ts';
import { CommerceCurrencyTaxSection } from './CommerceCurrencyTaxSection.tsx';
import {
  toShippingZoneDrafts,
  toShippingZonePayload,
  type ShippingZoneDraft,
} from './commerceCountryCodes.ts';
import { CommerceShippingZonesSection } from './CommerceShippingZonesSection.tsx';

type StoreSettingsTabId = 'general' | 'products' | 'payments' | 'shipping';

interface CommerceSettingsPageProps {
  context?: 'settings' | 'commerce';
  initialTab?: string;
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  onDirtyChange?: (dirty: boolean) => void;
  onStatusChanged: () => void;
  onNavigateHash?: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

type SavedSnapshot = {
  settings: CommerceSettingsV1;
  taxRatePct: string;
  zones: ShippingZoneInput[];
};

const DEFAULT_REVIEWS = {
  enabled: true,
  require_verified_purchase: false,
  auto_approve_verified: false,
};

function normalizeSettings(settings: CommerceSettingsV1): CommerceSettingsV1 {
  return {
    ...settings,
    reviews: {
      enabled: settings.reviews?.enabled ?? true,
      require_verified_purchase: settings.reviews?.require_verified_purchase ?? false,
      auto_approve_verified: settings.reviews?.auto_approve_verified ?? false,
    },
  };
}

function formatTaxPct(bps: number): string {
  return String(Number((bps / 100).toFixed(2)));
}

function resolveStoreTabId(tab?: string): StoreSettingsTabId {
  if (tab === 'products' || tab === 'payments' || tab === 'shipping') return tab;
  return 'general';
}

export const CommerceSettingsPage: React.FC<CommerceSettingsPageProps> = ({
  context: _context = 'commerce',
  initialTab,
  csrfToken,
  localeState: _localeState,
  onDirtyChange,
  onStatusChanged: _onStatusChanged,
  onNavigateHash,
  onApiError,
}) => {
  const confirmAction = useAdminConfirm();
  const [version, setVersion] = useState(1);
  const [settings, setSettings] = useState<CommerceSettingsV1 | null>(null);
  const [zones, setZones] = useState<ShippingZoneDraft[]>([]);
  const [savedSnapshot, setSavedSnapshot] = useState<SavedSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [stale, setStale] = useState(false);
  const [zonesPendingRetry, setZonesPendingRetry] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [taxRatePct, setTaxRatePct] = useState('0');
  const [activeTab, setActiveTab] = useState<StoreSettingsTabId>(() => resolveStoreTabId(initialTab));
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;
  const onDirtyChangeRef = useRef(onDirtyChange);
  onDirtyChangeRef.current = onDirtyChange;

  useEffect(() => {
    setActiveTab(resolveStoreTabId(initialTab));
  }, [initialTab]);

  const handleTabSelect = (nextTab: StoreSettingsTabId) => {
    setActiveTab(nextTab);
    onNavigateHash?.(nextTab === 'general' ? '#/commerce/settings' : `#/commerce/settings?tab=${nextTab}`);
  };

  const load = useCallback(async (opts?: { preserveDraft?: boolean }) => {
    const preserveDraft = Boolean(opts?.preserveDraft);
    setLoading(true);
    setLoadError(null);
    if (!preserveDraft) setErrorMessage(null);
    try {
      const [snap, zRes] = await Promise.all([
        getCommerceSettings(),
        listCommerceShippingZones(),
      ]);
      const normalized = normalizeSettings(snap.settings);
      const nextTaxPct = formatTaxPct(normalized.tax.default_rate_bps);
      const zoneDrafts = toShippingZoneDrafts(zRes.zones);
      const zonesPayload = toShippingZonePayload(zoneDrafts);
      setVersion(snap.version);
      setSavedSnapshot({ settings: normalized, taxRatePct: nextTaxPct, zones: zonesPayload });
      if (!preserveDraft) {
        setSettings(normalized);
        setTaxRatePct(nextTaxPct);
        setZones(zoneDrafts);
        setZonesPendingRetry(false);
      }
      setStale(false);
      if (preserveDraft) setErrorMessage(null);
    } catch (err) {
      const msg = err instanceof Error ? err.message : __('Could not load commerce settings.');
      setLoadError(msg);
      if (preserveDraft) setErrorMessage(msg);
      onApiErrorRef.current(err, __('Could not load commerce settings.'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const zonesPayload = useMemo(() => toShippingZonePayload(zones), [zones]);

  const generalDirty = useMemo(() => {
    if (!settings || !savedSnapshot) return false;
    return (
      taxRatePct !== savedSnapshot.taxRatePct ||
      JSON.stringify(settings.currency) !== JSON.stringify(savedSnapshot.settings.currency) ||
      JSON.stringify(settings.tax) !== JSON.stringify(savedSnapshot.settings.tax) ||
      JSON.stringify(settings.checkout) !== JSON.stringify(savedSnapshot.settings.checkout)
    );
  }, [settings, savedSnapshot, taxRatePct]);

  const productsDirty = useMemo(() => {
    if (!settings || !savedSnapshot) return false;
    return (
      JSON.stringify(settings.reviews ?? DEFAULT_REVIEWS) !==
      JSON.stringify(savedSnapshot.settings.reviews ?? DEFAULT_REVIEWS)
    );
  }, [settings, savedSnapshot]);

  const paymentsDirty = useMemo(() => {
    if (!settings || !savedSnapshot) return false;
    return JSON.stringify(settings.payments) !== JSON.stringify(savedSnapshot.settings.payments);
  }, [settings, savedSnapshot]);

  const shippingDirty = useMemo(() => {
    if (!settings || !savedSnapshot) return false;
    return zonesPendingRetry || JSON.stringify(zonesPayload) !== JSON.stringify(savedSnapshot.zones);
  }, [settings, savedSnapshot, zonesPendingRetry, zonesPayload]);

  const dirty = generalDirty || productsDirty || paymentsDirty || shippingDirty;

  useEffect(() => {
    onDirtyChangeRef.current?.(dirty || stale);
  }, [dirty, stale]);
  useEffect(() => () => { onDirtyChangeRef.current?.(false); }, []);

  const submitSave = useCallback(async () => {
    if (!csrfToken || !settings || saving || stale || !dirty) return;
    setSaving(true);
    setNotice(null);
    setErrorMessage(null);
    const rateBps = Math.max(0, Math.min(10000, Math.round((Number(taxRatePct) || 0) * 100)));
    const nextSettings = normalizeSettings({
      ...settings,
      tax: { ...settings.tax, default_rate_bps: rateBps },
    });
    const nextTaxPct = formatTaxPct(rateBps);
    const settingsChanged = !savedSnapshot || JSON.stringify(nextSettings) !== JSON.stringify(savedSnapshot.settings);
    let currentSavedSettings = savedSnapshot?.settings ?? nextSettings;
    let currentSavedTaxPct = savedSnapshot?.taxRatePct ?? nextTaxPct;

    try {
      if (settingsChanged) {
        const saved = await putCommerceSettings(nextSettings, version, csrfToken);
        const normalizedSaved = normalizeSettings(saved.settings);
        currentSavedSettings = normalizedSaved;
        currentSavedTaxPct = formatTaxPct(normalizedSaved.tax.default_rate_bps);
        setSettings(normalizedSaved);
        setTaxRatePct(currentSavedTaxPct);
        setVersion(saved.version);
        setSavedSnapshot((prev) => ({
          settings: normalizedSaved,
          taxRatePct: currentSavedTaxPct,
          zones: prev?.zones ?? [],
        }));
      }
      try {
        const zRes = await putCommerceShippingZones(zonesPayload, csrfToken);
        const savedDrafts = toShippingZoneDrafts(zRes.zones);
        const cleanZones = toShippingZonePayload(savedDrafts);
        setZones(savedDrafts);
        setZonesPendingRetry(false);
        setSavedSnapshot({
          settings: currentSavedSettings,
          taxRatePct: currentSavedTaxPct,
          zones: cleanZones,
        });
        setStale(false);
        setNotice(__('Commerce settings and shipping zones saved.'));
      } catch (zoneErr) {
        setZonesPendingRetry(true);
        const msg = zoneErr instanceof Error ? zoneErr.message : __('Could not save shipping zones.');
        setErrorMessage(
          settingsChanged
            ? __('Store settings were saved, but shipping zones failed to save: {{message}}. Fix and save again.', { message: msg })
            : msg,
        );
        onApiErrorRef.current(zoneErr, __('Could not save commerce settings.'));
      }
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 412) {
        setStale(true);
        setErrorMessage(__('Store settings changed in another tab. Your draft is preserved. Reload to see the latest version.'));
      } else {
        setErrorMessage(err instanceof Error ? err.message : __('Could not save commerce settings.'));
      }
      onApiErrorRef.current(err, __('Could not save commerce settings.'));
    } finally {
      setSaving(false);
    }
  }, [csrfToken, settings, saving, stale, dirty, taxRatePct, savedSnapshot, version, zonesPayload, __]);

  const handleSaveAll = (e: React.FormEvent) => {
    e.preventDefault();
    void submitSave();
  };

  const handleDiscard = async () => {
    if (!savedSnapshot || !dirty || saving) return;
    if (!(await confirmAction(__('Discard unsaved store settings changes?')))) return;
    setSettings(normalizeSettings(savedSnapshot.settings));
    setTaxRatePct(savedSnapshot.taxRatePct);
    setZones(toShippingZoneDrafts(savedSnapshot.zones));
    setZonesPendingRetry(false);
    setStale(false);
    setErrorMessage(null);
    setNotice(null);
  };

  const handleReload = async () => {
    if (saving || loading) return;
    if (dirty && !(await confirmAction(__('Discard unsaved store settings and reload?')))) return;
    setNotice(null);
    await load({ preserveDraft: false });
  };

  useAdminSaveShortcut(
    Boolean(dirty && !saving && !stale && csrfToken && settings),
    () => { void submitSave(); },
  );

  const headerNode = <AdminPageHeader title={__('Store settings')} />;

  if (loading && !settings) {
    return (
      <div className="space-y-6" data-testid="commerce-settings-page">
        {headerNode}
        <p role="status" className="text-sm text-zinc-500">{__('Loading commerce settings…')}</p>
      </div>
    );
  }

  if (!settings) {
    return (
      <div className="space-y-6" data-testid="commerce-settings-page">
        {headerNode}
        <AdminAlert tone="error">{loadError ?? __('Could not load commerce settings.')}</AdminAlert>
        <div>
          <AdminButton variant="primary" onClick={() => void load({ preserveDraft: false })}>
            {__('Retry')}
          </AdminButton>
        </div>
      </div>
    );
  }

  const currencyCode = settings.currency.code || 'VND';
  const currencyDecimals = settings.currency.decimal_digits ?? 0;
  const reviewsCfg = settings.reviews ?? DEFAULT_REVIEWS;

  return (
    <div className="space-y-5" data-testid="commerce-settings-page">
      {headerNode}

      <AdminTabs<StoreSettingsTabId>
        tabs={[
          { id: 'general', label: __('General'), dirty: generalDirty },
          { id: 'products', label: __('Products'), dirty: productsDirty },
          { id: 'payments', label: __('Payments'), dirty: paymentsDirty },
          { id: 'shipping', label: __('Shipping'), dirty: shippingDirty },
        ]}
        activeId={activeTab}
        onChange={handleTabSelect}
        ariaLabel={__('Store settings')}
        testId="commerce-settings-tabs"
        idPrefix="commerce-settings"
        wrap
      />

      {stale && errorMessage && (
        <AdminAlert tone="warning" className="space-y-2">
          <p>{errorMessage}</p>
          <div className="flex flex-wrap gap-2">
            <AdminButton size="sm" variant="secondary" disabled={saving || loading} onClick={() => void load({ preserveDraft: true })}>
              {__('Refresh version (keep draft)')}
            </AdminButton>
            <AdminButton size="sm" variant="secondary" disabled={saving || loading} onClick={() => void load({ preserveDraft: false })}>
              {__('Discard & reload')}
            </AdminButton>
          </div>
        </AdminAlert>
      )}
      {!stale && errorMessage && <AdminAlert tone="error">{errorMessage}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <form onSubmit={handleSaveAll} className="space-y-6">
        <AdminTabPanel
          active={activeTab === 'general'}
          id="commerce-settings-panel-general"
          labelledBy="commerce-settings-tab-general"
          className="max-w-3xl space-y-6"
        >
          <CommerceCurrencyTaxSection
            settings={settings}
            taxRatePct={taxRatePct}
            disabled={saving}
            onChangeSettings={setSettings}
            onChangeTaxRatePct={setTaxRatePct}
          />
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'products'}
          id="commerce-settings-panel-products"
          labelledBy="commerce-settings-tab-products"
          className="max-w-3xl space-y-4"
        >
          <section className="space-y-4">
            <h3 className="text-base font-semibold text-zinc-950">{__('Product Reviews & Moderation')}</h3>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <label className="flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  disabled={saving}
                  checked={reviewsCfg.enabled}
                  data-testid="settings-reviews-enabled"
                  onChange={(e) => setSettings({ ...settings, reviews: { ...reviewsCfg, enabled: e.target.checked } })}
                />
                <span>{__('Enable product reviews')}</span>
              </label>
              <label className="flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  disabled={saving}
                  checked={reviewsCfg.require_verified_purchase}
                  data-testid="settings-reviews-verified-only"
                  onChange={(e) => setSettings({ ...settings, reviews: { ...reviewsCfg, require_verified_purchase: e.target.checked } })}
                />
                <span>{__('Require verified purchase')}</span>
              </label>
              <label className="flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  disabled={saving}
                  checked={reviewsCfg.auto_approve_verified}
                  data-testid="settings-reviews-auto-approve"
                  onChange={(e) => setSettings({ ...settings, reviews: { ...reviewsCfg, auto_approve_verified: e.target.checked } })}
                />
                <span>{__('Auto-approve verified buyers')}</span>
              </label>
            </div>
          </section>
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'payments'}
          id="commerce-settings-panel-payments"
          labelledBy="commerce-settings-tab-payments"
          className="max-w-3xl space-y-4"
        >
          <section className="space-y-4">
            <h3 className="text-base font-semibold text-zinc-950">{__('Payment Methods (COD & VietQR)')}</h3>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  disabled={saving}
                  checked={settings.payments.cod_enabled}
                  onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, cod_enabled: e.target.checked } })}
                />
                <span>{__('Enable Cash on Delivery (COD)')}</span>
              </label>
              <label className="flex items-center gap-2 text-sm text-zinc-800">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  disabled={saving}
                  checked={settings.payments.bank_transfer_enabled}
                  onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, bank_transfer_enabled: e.target.checked } })}
                />
                <span>{__('Enable Bank Transfer (VietQR)')}</span>
              </label>
            </div>

            {settings.payments.bank_transfer_enabled && (
              <div className="grid grid-cols-1 gap-4 border-t border-zinc-200 pt-4 sm:grid-cols-2">
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__('Napas Bank BIN (6 digits)')}</span>
                  <input
                    type="text"
                    placeholder={__('970436')}
                    data-testid="settings-bank-bin"
                    className={ADMIN_CONTROL_CLASS}
                    disabled={saving}
                    value={settings.payments.bank_bin}
                    onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, bank_bin: e.target.value } })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__('Bank name')}</span>
                  <input
                    type="text"
                    placeholder={__('Vietcombank')}
                    data-testid="settings-bank-name"
                    className={ADMIN_CONTROL_CLASS}
                    disabled={saving}
                    value={settings.payments.bank_name}
                    onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, bank_name: e.target.value } })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__('Bank account number')}</span>
                  <input
                    type="text"
                    data-testid="settings-account-number"
                    className={ADMIN_CONTROL_CLASS}
                    disabled={saving}
                    value={settings.payments.account_number}
                    onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, account_number: e.target.value } })}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__('Account holder name')}</span>
                  <input
                    type="text"
                    data-testid="settings-account-name"
                    className={ADMIN_CONTROL_CLASS}
                    disabled={saving}
                    value={settings.payments.account_name}
                    onChange={(e) => setSettings({ ...settings, payments: { ...settings.payments, account_name: e.target.value } })}
                  />
                </label>
              </div>
            )}
          </section>
        </AdminTabPanel>

        <AdminTabPanel
          active={activeTab === 'shipping'}
          id="commerce-settings-panel-shipping"
          labelledBy="commerce-settings-tab-shipping"
          className="space-y-4"
        >
          <CommerceShippingZonesSection
            zones={zones}
            currencyCode={currencyCode}
            currencyDecimals={currencyDecimals}
            disabled={saving}
            onChange={setZones}
          />
        </AdminTabPanel>

        <div className="flex flex-wrap items-center gap-2.5 border-t border-zinc-200 pt-4">
          <AdminButton
            type="submit"
            variant="primary"
            loading={saving}
            disabled={!csrfToken || !dirty || stale}
            data-testid="commerce-settings-save"
          >
            {saving ? __('Saving…') : __('Save Commerce Settings')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            disabled={!dirty || saving}
            data-testid="commerce-settings-discard"
            onClick={() => { void handleDiscard(); }}
          >
            {__('Discard changes')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            disabled={saving || loading}
            data-testid="commerce-settings-reload"
            onClick={() => { void handleReload(); }}
          >
            {__('Reload')}
          </AdminButton>
          {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved changes')}</span>}
        </div>
      </form>
    </div>
  );
};
