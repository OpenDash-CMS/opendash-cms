import type { AdminLocaleState } from '../../api/locales.ts';
import { CommerceAttributes } from './CommerceAttributes.tsx';
import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import {
  getCommerceSettings,
  listCommerceShippingZones,
  putCommerceSettings,
  putCommerceShippingZones,
  type CommerceSettingsV1,
  type ShippingRateKind,
  type ShippingZoneInput,
} from '../../api/commerce.ts';
import { CommerceToggleCard } from './CommerceToggleCard.tsx';
import { majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

interface CommerceSettingsPageProps {
  context?: 'settings' | 'commerce';
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  onDirtyChange?: (dirty: boolean) => void;
  onStatusChanged: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

const VND_PRESET = { code: 'VND', symbol: '₫', symbol_position: 'after' as const, decimal_digits: 0, thousand_sep: '.', decimal_sep: ',' };
const USD_PRESET = { code: 'USD', symbol: '$', symbol_position: 'before' as const, decimal_digits: 2, thousand_sep: ',', decimal_sep: '.' };

export const CommerceSettingsPage: React.FC<CommerceSettingsPageProps> = ({
  csrfToken,
  onStatusChanged,
  onApiError,
}) => {
  const [enabled, setEnabled] = useState(false);
  const [version, setVersion] = useState(1);
  const [settings, setSettings] = useState<CommerceSettingsV1 | null>(null);
  const [zones, setZones] = useState<ShippingZoneInput[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [taxRatePct, setTaxRatePct] = useState('0');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [snap, zRes] = await Promise.all([
        getCommerceSettings(),
        listCommerceShippingZones(),
      ]);
      setEnabled(snap.enabled);
      setVersion(snap.version);
      setSettings(snap.settings);
      setTaxRatePct(String(Number((snap.settings.tax.default_rate_bps / 100).toFixed(2))));
      setZones(
        zRes.zones.map(z => ({
          id: z.id,
          name: z.name,
          countries: z.countries,
          active: z.active,
          rates: z.rates.map(r => ({
            id: r.id,
            label: r.label,
            kind: r.kind,
            amount_minor: r.amount_minor,
            min_subtotal_minor: r.min_subtotal_minor,
            min_weight_grams: r.min_weight_grams,
            max_weight_grams: r.max_weight_grams,
            active: r.active,
          })),
        })),
      );
    } catch (err) {
      onApiError(err, __("Could not load commerce settings."));
    } finally {
      setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleSaveAll = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !settings || saving) return;
    setSaving(true);
    setNotice(null);
    try {
      const rateBps = Math.max(0, Math.min(10000, Math.round((Number(taxRatePct) || 0) * 100)));
      const nextSettings: CommerceSettingsV1 = {
        ...settings,
        tax: { ...settings.tax, default_rate_bps: rateBps },
        reviews: settings.reviews ?? {
          enabled: true,
          require_verified_purchase: false,
          auto_approve_verified: false,
        },
      };
      const saved = await putCommerceSettings(nextSettings, version, csrfToken);
      setSettings(saved.settings);
      setVersion(saved.version);
      await putCommerceShippingZones(zones, csrfToken);
      setNotice(__("Commerce settings and shipping zones saved."));
      await load();
    } catch (err) {
      onApiError(err, __("Could not save commerce settings."));
    } finally {
      setSaving(false);
    }
  };

  if (loading || !settings) {
    return <p className="text-sm text-zinc-500">{__("Loading commerce settings…")}</p>;
  }

  const currencyCode = settings.currency.code || 'VND';
  const currencyDecimals = settings.currency.decimal_digits ?? 0;
  const reviewsCfg = settings.reviews ?? {
    enabled: true,
    require_verified_purchase: false,
    auto_approve_verified: false,
  };

  return (
    <div className="space-y-6" data-testid="commerce-settings-page">
      <AdminPageHeader
        eyebrow={__("Settings")}
        title={__("Commerce Settings")}
        description={__("Configure store status, currency, VAT tax, checkout, VietQR bank transfer, and shipping zones.")}
      />

      <CommerceToggleCard
        enabled={enabled}
        csrfToken={csrfToken}
        onStatusChanged={() => {
          onStatusChanged();
          void load();
        }}
        onApiError={onApiError}
      />

      <CommerceAttributes csrfToken={csrfToken} onApiError={onApiError} />
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <form onSubmit={e => void handleSaveAll(e)} className="space-y-6">
        <section className="border-t border-zinc-200 pt-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__("Currency")}</h3>
            <div className="flex gap-2">
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => setSettings(s => (s ? { ...s, currency: VND_PRESET } : s))}
              >
                {__("Preset: VND")}
              </AdminButton>
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => setSettings(s => (s ? { ...s, currency: USD_PRESET } : s))}
              >
                {__("Preset: USD")}
              </AdminButton>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Currency code")}</span>
              <input
                type="text"
                maxLength={3}
                value={settings.currency.code}
                onChange={e => setSettings({ ...settings, currency: { ...settings.currency, code: e.target.value.toUpperCase() } })}
                data-testid="settings-currency-code"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Symbol")}</span>
              <input
                type="text"
                value={settings.currency.symbol}
                onChange={e => setSettings({ ...settings, currency: { ...settings.currency, symbol: e.target.value } })}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Symbol position")}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                value={settings.currency.symbol_position}
                onChange={e => setSettings({ ...settings, currency: { ...settings.currency, symbol_position: e.target.value as 'before' | 'after' } })}
              >
                <option value="after">{__("After")}</option>
                <option value="before">{__("Before")}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Decimal digits")}</span>
              <input
                type="number"
                min={0}
                max={4}
                value={settings.currency.decimal_digits}
                onChange={e => setSettings({ ...settings, currency: { ...settings.currency, decimal_digits: Number(e.target.value) || 0 } })}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
          </div>
        </section>

        <section className="border-t border-zinc-200 pt-5 space-y-4">
          <h3 className="text-base font-semibold text-zinc-950">{__("Tax & Checkout")}</h3>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Tax mode")}</span>
              <select
                className={ADMIN_CONTROL_CLASS}
                value={settings.tax.mode}
                onChange={e => setSettings({ ...settings, tax: { ...settings.tax, mode: e.target.value as CommerceSettingsV1['tax']['mode'] } })}
              >
                <option value="none">{__("Disabled")}</option>
                <option value="exclusive">{__("Exclusive (added at checkout)")}</option>
                <option value="inclusive">{__("Inclusive (included in price)")}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Tax rate (%)")}</span>
              <input
                type="number"
                min={0}
                max={100}
                step="0.01"
                value={taxRatePct}
                onChange={e => setTaxRatePct(e.target.value)}
                data-testid="settings-tax-rate"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Tax label")}</span>
              <input
                type="text"
                maxLength={32}
                value={settings.tax.label}
                onChange={e => setSettings({ ...settings, tax: { ...settings.tax, label: e.target.value } })}
                placeholder={__("VAT")}
                data-testid="settings-tax-label"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Order prefix")}</span>
              <input
                type="text"
                value={settings.checkout.order_prefix}
                onChange={e => setSettings({ ...settings, checkout: { ...settings.checkout, order_prefix: e.target.value } })}
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
          </div>
        </section>

        <section className="border-t border-zinc-200 pt-5 space-y-4">
          <h3 className="text-base font-semibold text-zinc-950">{__("Payment Methods (COD & VietQR)")}</h3>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={settings.payments.cod_enabled}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, cod_enabled: e.target.checked } })}
              />
              <span>{__("Enable Cash on Delivery (COD)")}</span>
            </label>
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={settings.payments.bank_transfer_enabled}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, bank_transfer_enabled: e.target.checked } })}
              />
              <span>{__("Enable Bank Transfer (VietQR)")}</span>
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Napas Bank BIN (6 digits)")}</span>
              <input
                type="text"
                value={settings.payments.bank_bin}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, bank_bin: e.target.value } })}
                placeholder={__("970436")}
                data-testid="settings-bank-bin"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Bank name")}</span>
              <input
                type="text"
                value={settings.payments.bank_name}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, bank_name: e.target.value } })}
                placeholder={__("Vietcombank")}
                data-testid="settings-bank-name"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Bank account number")}</span>
              <input
                type="text"
                value={settings.payments.account_number}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, account_number: e.target.value } })}
                data-testid="settings-account-number"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Account holder name")}</span>
              <input
                type="text"
                value={settings.payments.account_name}
                onChange={e => setSettings({ ...settings, payments: { ...settings.payments, account_name: e.target.value } })}
                data-testid="settings-account-name"
                className={ADMIN_CONTROL_CLASS}
              />
            </label>
          </div>
        </section>

        <section className="border-t border-zinc-200 pt-5 space-y-4">
          <h3 className="text-base font-semibold text-zinc-950">{__("Product Reviews & Moderation")}</h3>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={reviewsCfg.enabled}
                data-testid="settings-reviews-enabled"
                onChange={e => setSettings({ ...settings, reviews: { ...reviewsCfg, enabled: e.target.checked } })}
              />
              <span>{__("Enable product reviews")}</span>
            </label>
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={reviewsCfg.require_verified_purchase}
                data-testid="settings-reviews-verified-only"
                onChange={e => setSettings({ ...settings, reviews: { ...reviewsCfg, require_verified_purchase: e.target.checked } })}
              />
              <span>{__("Require verified purchase")}</span>
            </label>
            <label className="flex items-center gap-2 text-sm text-zinc-800">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={reviewsCfg.auto_approve_verified}
                data-testid="settings-reviews-auto-approve"
                onChange={e => setSettings({ ...settings, reviews: { ...reviewsCfg, auto_approve_verified: e.target.checked } })}
              />
              <span>{__("Auto-approve verified buyers")}</span>
            </label>
          </div>
        </section>

        <section className="border-t border-zinc-200 pt-5 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__("Shipping Zones & Rates")}</h3>
            <AdminButton
              variant="secondary"
              size="sm"
              onClick={() => setZones(prev => [
                ...prev,
                { name: 'Vietnam', countries: ['VN'], active: true, rates: [{ label: __("Standard shipping"), kind: 'flat', amount_minor: 30000, min_subtotal_minor: 0, min_weight_grams: 0, max_weight_grams: null, active: true }] },
              ])}
            >
              {__("+ Add zone")}
            </AdminButton>
          </div>
          {zones.map((z, zi) => (
            <AdminSubPanel key={zi} className="space-y-3">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Zone name")}</span>
                  <input
                    type="text"
                    value={z.name}
                    onChange={e => setZones(prev => prev.map((item, idx) => (idx === zi ? { ...item, name: e.target.value } : item)))}
                    className={ADMIN_CONTROL_CLASS}
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Country codes (comma-separated or *)")}</span>
                  <input
                    type="text"
                    value={z.countries.join(', ')}
                    onChange={e => {
                      const cc = e.target.value.split(',').map(s => s.trim().toUpperCase()).filter(Boolean);
                      setZones(prev => prev.map((item, idx) => (idx === zi ? { ...item, countries: cc.length ? cc : ['*'] } : item)));
                    }}
                    className={ADMIN_CONTROL_CLASS}
                  />
                </label>
                <div className="flex items-end justify-end gap-2">
                  <AdminButton
                    variant="secondary"
                    size="sm"
                    onClick={() => setZones(prev => prev.map((item, idx) => (idx === zi ? {
                      ...item,
                      rates: [...item.rates, { label: __("Flat rate"), kind: 'flat', amount_minor: 25000, min_subtotal_minor: 0, min_weight_grams: 0, max_weight_grams: null, active: true }],
                    } : item)))}
                  >
                    {__("+ Add rate")}
                  </AdminButton>
                  <AdminButton
                    variant="danger"
                    size="sm"
                    onClick={() => setZones(prev => prev.filter((_, idx) => idx !== zi))}
                  >
                    {__("Remove zone")}
                  </AdminButton>
                </div>
              </div>
              {z.rates.map((r, ri) => (
                <div key={ri} className="grid grid-cols-1 items-end gap-2.5 rounded-lg border border-zinc-200 bg-white p-3 sm:grid-cols-12">
                  <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-4">
                    <span>{__("Rate label")}</span>
                    <input
                      type="text"
                      value={r.label}
                      onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, label: e.target.value } : rt)) } : zone)))}
                      className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                    />
                  </label>
                  <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-3">
                    <span>{__("Rate kind")}</span>
                    <select
                      className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                      value={r.kind}
                      onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, kind: e.target.value as ShippingRateKind } : rt)) } : zone)))}
                    >
                      <option value="flat">{__("Flat rate")}</option>
                      <option value="free_over_subtotal">{__("Free over subtotal")}</option>
                      <option value="local_pickup">{__("Local pickup")}</option>
                      <option value="weight_tier">{__("Weight tier")}</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-2">
                    <span>{__("Fee ({{currency}})", { currency: currencyCode })}</span>
                    <input
                      type="number"
                      min={0}
                      step={currencyDecimals > 0 ? '0.01' : '1'}
                      value={minorToMajorStr(r.amount_minor, currencyDecimals)}
                      onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, amount_minor: majorStrToMinor(e.target.value, currencyDecimals) } : rt)) } : zone)))}
                      className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                    />
                  </label>
                  <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-2">
                    <span>{__("Min order ({{currency}})", { currency: currencyCode })}</span>
                    <input
                      type="number"
                      min={0}
                      step={currencyDecimals > 0 ? '0.01' : '1'}
                      value={minorToMajorStr(r.min_subtotal_minor, currencyDecimals)}
                      onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, min_subtotal_minor: majorStrToMinor(e.target.value, currencyDecimals) } : rt)) } : zone)))}
                      className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                    />
                  </label>
                  <div className="flex justify-end sm:col-span-1">
                    <AdminButton
                      variant="ghost"
                      size="sm"
                      onClick={() => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.filter((_, rIdx) => rIdx !== ri) } : zone)))}
                      className="text-rose-700 hover:bg-rose-50"
                    >
                      {__("Remove")}
                    </AdminButton>
                  </div>
                  {r.kind === 'weight_tier' && (
                    <div className="sm:col-span-12 grid grid-cols-1 gap-2.5 border-t border-zinc-100 pt-2.5 sm:grid-cols-2">
                      <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600">
                        <span>{__("Min weight (g)")}</span>
                        <input
                          type="number"
                          min={0}
                          value={r.min_weight_grams}
                          data-testid={`shipping-rate-min-weight-${zi}-${ri}`}
                          onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, min_weight_grams: Math.max(0, Number(e.target.value) || 0) } : rt)) } : zone)))}
                          className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                        />
                      </label>
                      <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600">
                        <span>{__("Max weight (g)")}</span>
                        <input
                          type="number"
                          min={0}
                          value={r.max_weight_grams ?? ''}
                          placeholder={__("Unlimited")}
                          data-testid={`shipping-rate-max-weight-${zi}-${ri}`}
                          onChange={e => setZones(prev => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, max_weight_grams: e.target.value === '' ? null : Math.max(0, Number(e.target.value) || 0) } : rt)) } : zone)))}
                          className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                        />
                      </label>
                    </div>
                  )}
                </div>
              ))}
            </AdminSubPanel>
          ))}
        </section>

        <AdminButton
          type="submit"
          variant="primary"
          loading={saving}
          disabled={!csrfToken}
          data-testid="commerce-settings-save"
        >
          {saving ? __("Saving…") : __("Save Commerce Settings")}
        </AdminButton>
      </form>
    </div>
  );
};
