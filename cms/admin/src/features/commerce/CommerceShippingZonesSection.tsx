import React from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import type { ShippingRateKind } from '../../api/commerce.ts';
import { majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';
import {
  formatCountryCodes,
  parseCountryCodes,
  type ShippingZoneDraft,
} from './commerceCountryCodes.ts';

interface CommerceShippingZonesSectionProps {
  zones: ShippingZoneDraft[];
  currencyCode: string;
  currencyDecimals: number;
  disabled?: boolean;
  onChange: React.Dispatch<React.SetStateAction<ShippingZoneDraft[]>>;
}

export const CommerceShippingZonesSection: React.FC<CommerceShippingZonesSectionProps> = ({
  zones,
  currencyCode,
  currencyDecimals,
  disabled = false,
  onChange,
}) => (
  <section className="space-y-4 border-t border-zinc-200 pt-5">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <h3 className="text-base font-semibold text-zinc-950">{__('Shipping Zones & Rates')}</h3>
      <AdminButton
        variant="secondary"
        size="sm"
        disabled={disabled}
        onClick={() => onChange((prev) => [
          ...prev,
          {
            name: 'Vietnam',
            countries: ['VN'],
            countriesInput: 'VN',
            active: true,
            rates: [{
              label: __('Standard shipping'),
              kind: 'flat',
              amount_minor: 30000,
              min_subtotal_minor: 0,
              min_weight_grams: 0,
              max_weight_grams: null,
              active: true,
            }],
          },
        ])}
      >
        {__('+ Add zone')}
      </AdminButton>
    </div>
    {zones.map((z, zi) => (
      <AdminSubPanel key={zi} className="space-y-3">
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Zone name')}</span>
            <input
              type="text"
              className={ADMIN_CONTROL_CLASS}
              disabled={disabled}
              value={z.name}
              onChange={(e) => onChange((prev) => prev.map((item, idx) => (idx === zi ? { ...item, name: e.target.value } : item)))}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Country codes (comma-separated or *)')}</span>
            <input
              type="text"
              className={ADMIN_CONTROL_CLASS}
              disabled={disabled}
              placeholder="VN, US"
              value={z.countriesInput}
              onChange={(e) => onChange((prev) => prev.map((item, idx) => (idx === zi ? { ...item, countriesInput: e.target.value } : item)))}
              onBlur={() => onChange((prev) => prev.map((item, idx) => {
                if (idx !== zi) return item;
                const parsed = parseCountryCodes(item.countriesInput);
                return { ...item, countries: parsed, countriesInput: formatCountryCodes(parsed) };
              }))}
            />
          </label>
          <div className="flex items-end justify-end gap-2">
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={disabled}
              onClick={() => onChange((prev) => prev.map((item, idx) => (idx === zi ? {
                ...item,
                rates: [...item.rates, { label: __('Flat rate'), kind: 'flat', amount_minor: 25000, min_subtotal_minor: 0, min_weight_grams: 0, max_weight_grams: null, active: true }],
              } : item)))}
            >
              {__('+ Add rate')}
            </AdminButton>
            <AdminButton
              variant="danger"
              size="sm"
              disabled={disabled}
              onClick={() => onChange((prev) => prev.filter((_, idx) => idx !== zi))}
            >
              {__('Remove zone')}
            </AdminButton>
          </div>
        </div>
        {z.rates.map((r, ri) => (
          <div key={ri} className="grid grid-cols-1 items-end gap-2.5 rounded-lg border border-zinc-200 bg-white p-3 sm:grid-cols-12">
            <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-4">
              <span>{__('Rate label')}</span>
              <input
                type="text"
                className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                disabled={disabled}
                value={r.label}
                onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, label: e.target.value } : rt)) } : zone)))}
              />
            </label>
            <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-3">
              <span>{__('Rate kind')}</span>
              <select
                className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                disabled={disabled}
                value={r.kind}
                onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, kind: e.target.value as ShippingRateKind } : rt)) } : zone)))}
              >
                <option value="flat">{__('Flat rate')}</option>
                <option value="free_over_subtotal">{__('Free over subtotal')}</option>
                <option value="local_pickup">{__('Local pickup')}</option>
                <option value="weight_tier">{__('Weight tier')}</option>
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-2">
              <span>{__('Fee ({{currency}})', { currency: currencyCode })}</span>
              <input
                type="number"
                min={0}
                step={currencyDecimals > 0 ? '0.01' : '1'}
                className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                disabled={disabled}
                value={minorToMajorStr(r.amount_minor, currencyDecimals)}
                onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, amount_minor: majorStrToMinor(e.target.value, currencyDecimals) } : rt)) } : zone)))}
              />
            </label>
            <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600 sm:col-span-2">
              <span>{__('Min order ({{currency}})', { currency: currencyCode })}</span>
              <input
                type="number"
                min={0}
                step={currencyDecimals > 0 ? '0.01' : '1'}
                className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                disabled={disabled}
                value={minorToMajorStr(r.min_subtotal_minor, currencyDecimals)}
                onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, min_subtotal_minor: majorStrToMinor(e.target.value, currencyDecimals) } : rt)) } : zone)))}
              />
            </label>
            <div className="flex justify-end sm:col-span-1">
              <AdminButton
                variant="ghost"
                size="sm"
                disabled={disabled}
                onClick={() => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.filter((_, rIdx) => rIdx !== ri) } : zone)))}
                className="text-rose-700 hover:bg-rose-50"
              >
                {__('Remove')}
              </AdminButton>
            </div>
            {r.kind === 'weight_tier' && (
              <div className="grid grid-cols-1 gap-2.5 border-t border-zinc-100 pt-2.5 sm:col-span-12 sm:grid-cols-2">
                <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600">
                  <span>{__('Min weight (g)')}</span>
                  <input
                    type="number"
                    min={0}
                    data-testid={`shipping-rate-min-weight-${zi}-${ri}`}
                    className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                    disabled={disabled}
                    value={r.min_weight_grams}
                    onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, min_weight_grams: Math.max(0, Number(e.target.value) || 0) } : rt)) } : zone)))}
                  />
                </label>
                <label className="flex flex-col gap-1 text-[11px] font-medium text-zinc-600">
                  <span>{__('Max weight (g)')}</span>
                  <input
                    type="number"
                    min={0}
                    placeholder={__('Unlimited')}
                    data-testid={`shipping-rate-max-weight-${zi}-${ri}`}
                    className="h-8 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-60"
                    disabled={disabled}
                    value={r.max_weight_grams ?? ''}
                    onChange={(e) => onChange((prev) => prev.map((zone, idx) => (idx === zi ? { ...zone, rates: zone.rates.map((rt, rIdx) => (rIdx === ri ? { ...rt, max_weight_grams: e.target.value === '' ? null : Math.max(0, Number(e.target.value) || 0) } : rt)) } : zone)))}
                  />
                </label>
              </div>
            )}
          </div>
        ))}
      </AdminSubPanel>
    ))}
  </section>
);
