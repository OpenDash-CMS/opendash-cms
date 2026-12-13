import React from 'react';
import { __ } from '../../i18n/index.tsx';
import { ADMIN_CONTROL_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import type { CommerceSettingsV1 } from '../../api/commerce.ts';

export const VND_PRESET = {
  code: 'VND', symbol: '₫', symbol_position: 'after' as const,
  decimal_digits: 0, thousand_sep: '.', decimal_sep: ',',
};
export const USD_PRESET = {
  code: 'USD', symbol: '$', symbol_position: 'before' as const,
  decimal_digits: 2, thousand_sep: ',', decimal_sep: '.',
};

interface CommerceCurrencyTaxSectionProps {
  settings: CommerceSettingsV1;
  taxRatePct: string;
  disabled?: boolean;
  onChangeSettings: React.Dispatch<React.SetStateAction<CommerceSettingsV1 | null>>;
  onChangeTaxRatePct: (value: string) => void;
}

export const CommerceCurrencyTaxSection: React.FC<CommerceCurrencyTaxSectionProps> = ({
  settings,
  taxRatePct,
  disabled = false,
  onChangeSettings,
  onChangeTaxRatePct,
}) => (
  <>
    <section className="space-y-4 border-t border-zinc-200 pt-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-base font-semibold text-zinc-950">{__('Currency')}</h3>
        <div className="flex gap-2">
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={disabled}
            onClick={() => onChangeSettings((s) => (s ? { ...s, currency: VND_PRESET } : s))}
          >
            {__('Preset: VND')}
          </AdminButton>
          <AdminButton
            variant="secondary"
            size="sm"
            disabled={disabled}
            onClick={() => onChangeSettings((s) => (s ? { ...s, currency: USD_PRESET } : s))}
          >
            {__('Preset: USD')}
          </AdminButton>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Currency code')}</span>
          <input
            type="text"
            maxLength={3}
            data-testid="settings-currency-code"
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.currency.code}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, currency: { ...s.currency, code: e.target.value.toUpperCase() } } : s))}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Symbol')}</span>
          <input
            type="text"
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.currency.symbol}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, currency: { ...s.currency, symbol: e.target.value } } : s))}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Symbol position')}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.currency.symbol_position}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, currency: { ...s.currency, symbol_position: e.target.value as 'before' | 'after' } } : s))}
          >
            <option value="after">{__('After')}</option>
            <option value="before">{__('Before')}</option>
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Decimal digits')}</span>
          <input
            type="number"
            min={0}
            max={4}
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.currency.decimal_digits}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, currency: { ...s.currency, decimal_digits: Number(e.target.value) || 0 } } : s))}
          />
        </label>
      </div>
    </section>

    <section className="space-y-4 border-t border-zinc-200 pt-5">
      <h3 className="text-base font-semibold text-zinc-950">{__('Tax & Checkout')}</h3>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Tax mode')}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.tax.mode}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, tax: { ...s.tax, mode: e.target.value as CommerceSettingsV1['tax']['mode'] } } : s))}
          >
            <option value="none">{__('Disabled')}</option>
            <option value="exclusive">{__('Exclusive (added at checkout)')}</option>
            <option value="inclusive">{__('Inclusive (included in price)')}</option>
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Tax rate (%)')}</span>
          <input
            type="number"
            min={0}
            max={100}
            step="0.01"
            data-testid="settings-tax-rate"
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={taxRatePct}
            onChange={(e) => onChangeTaxRatePct(e.target.value)}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Tax label')}</span>
          <input
            type="text"
            maxLength={32}
            placeholder={__('VAT')}
            data-testid="settings-tax-label"
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.tax.label}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, tax: { ...s.tax, label: e.target.value } } : s))}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Order prefix')}</span>
          <input
            type="text"
            className={ADMIN_CONTROL_CLASS}
            disabled={disabled}
            value={settings.checkout.order_prefix}
            onChange={(e) => onChangeSettings((s) => (s ? { ...s, checkout: { ...s.checkout, order_prefix: e.target.value } } : s))}
          />
        </label>
      </div>
    </section>
  </>
);
