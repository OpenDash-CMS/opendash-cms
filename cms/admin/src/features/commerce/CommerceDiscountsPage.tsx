import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import {
  createCommerceDiscount,
  deleteCommerceDiscount,
  formatCommerceMoney,
  getCommerceSettings,
  listCommerceDiscounts,
  updateCommerceDiscount,
  type CurrencyConfig,
  type DiscountDto,
  type DiscountInput,
  type DiscountKind,
} from '../../api/commerce.ts';
import { discountKindLabel, majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

interface CommerceDiscountsPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

const emptyForm = (): DiscountInput => ({
  code: '',
  kind: 'percentage',
  value_minor: 1000,
  min_subtotal_minor: 0,
  max_uses: null,
  starts_at: null,
  ends_at: null,
  active: true,
});

export const CommerceDiscountsPage: React.FC<CommerceDiscountsPageProps> = ({
  csrfToken,
  onApiError,
}) => {
  const [items, setItems] = useState<DiscountDto[]>([]);
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [loading, setLoading] = useState(true);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [form, setForm] = useState<DiscountInput>(emptyForm);
  const [valueInput, setValueInput] = useState('10');
  const [minSubtotalInput, setMinSubtotalInput] = useState('0');
  const [saving, setSaving] = useState(false);
  const { confirm, confirmDialogNode } = useConfirmDialog();
  const currencyCode = currency?.code ?? 'VND';
  const currencyDecimals = currency?.decimal_digits ?? 0;

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [res, snap] = await Promise.all([
        listCommerceDiscounts(),
        getCommerceSettings().catch(() => null),
      ]);
      setItems(res.items);
      if (snap?.settings?.currency) setCurrency(snap.settings.currency);
    } catch (err) {
      onApiError(err, __("Could not load discount codes."));
    } finally {
      setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const resetForm = (decimals = currencyDecimals) => {
    setEditingId(null);
    setForm(emptyForm());
    setValueInput('10');
    setMinSubtotalInput(minorToMajorStr(0, decimals));
  };

  const handleKindChange = (nextKind: DiscountKind) => {
    setForm(prev => ({ ...prev, kind: nextKind }));
    if (nextKind === 'percentage') setValueInput('10');
    else if (nextKind === 'free_shipping') setValueInput('0');
    else setValueInput(minorToMajorStr(form.value_minor, currencyDecimals));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || saving) return;
    setSaving(true);
    const valMinor = form.kind === 'percentage'
      ? Math.max(0, Math.min(10000, Math.round((Number(valueInput) || 0) * 100)))
      : form.kind === 'free_shipping'
        ? 0
        : majorStrToMinor(valueInput, currencyDecimals);
    const payload: DiscountInput = {
      ...form,
      value_minor: valMinor,
      min_subtotal_minor: majorStrToMinor(minSubtotalInput, currencyDecimals),
    };
    try {
      if (editingId !== null) {
        await updateCommerceDiscount(editingId, payload, csrfToken);
      } else {
        await createCommerceDiscount(payload, csrfToken);
      }
      resetForm();
      await load();
    } catch (err) {
      onApiError(err, __("Could not save discount code."));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: number) => {
    if (!csrfToken || saving) return;
    const ok = await confirm({
      title: __("Delete discount code?"),
      description: __("This discount code can no longer be applied at checkout."),
      confirmLabel: __("Delete"),
      tone: 'danger',
    });
    if (!ok) return;
    setSaving(true);
    try {
      await deleteCommerceDiscount(id, csrfToken);
      await load();
    } catch (err) {
      onApiError(err, __("Could not delete discount code."));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-6" data-testid="commerce-discounts-page">
      {confirmDialogNode}
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Discounts")}
        description={__("Create coupon codes for percentage, fixed amount, or free shipping promotions.")}
      />

      <AdminSubPanel>
        <form onSubmit={e => void handleSubmit(e)} className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Coupon code")}</span>
            <input
              type="text"
              required
              value={form.code}
              onChange={e => setForm(prev => ({ ...prev, code: e.target.value.toUpperCase() }))}
              placeholder={__("WELCOME10")}
              data-testid="discount-code-input"
              className={`${ADMIN_CONTROL_CLASS} uppercase`}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Discount type")}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={form.kind}
              onChange={e => handleKindChange(e.target.value as DiscountKind)}
              data-testid="discount-kind-select"
            >
              <option value="percentage">{__("Percentage (%)")}</option>
              <option value="fixed_amount">{__("Fixed amount ({{currency}})", { currency: currencyCode })}</option>
              <option value="free_shipping">{__("Free shipping")}</option>
            </select>
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>
              {form.kind === 'percentage'
                ? __("Discount (%)")
                : __("Discount amount ({{currency}})", { currency: currencyCode })}
            </span>
            <input
              type="number"
              min={0}
              max={form.kind === 'percentage' ? 100 : undefined}
              step={form.kind === 'percentage' || currencyDecimals > 0 ? '0.01' : '1'}
              value={valueInput}
              disabled={form.kind === 'free_shipping'}
              onChange={e => setValueInput(e.target.value)}
              data-testid="discount-value-input"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Min order subtotal ({{currency}})", { currency: currencyCode })}</span>
            <input
              type="number"
              min={0}
              step={currencyDecimals > 0 ? '0.01' : '1'}
              value={minSubtotalInput}
              onChange={e => setMinSubtotalInput(e.target.value)}
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Usage limit")}</span>
            <input
              type="number"
              min={1}
              value={form.max_uses ?? ''}
              onChange={e => setForm(prev => ({ ...prev, max_uses: e.target.value ? Number(e.target.value) : null }))}
              placeholder={__("Unlimited")}
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Start date")}</span>
            <input
              type="date"
              value={(form.starts_at ?? '').slice(0, 10)}
              onChange={e => setForm(prev => ({ ...prev, starts_at: e.target.value || null }))}
              data-testid="discount-starts-at"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("End date")}</span>
            <input
              type="date"
              value={(form.ends_at ?? '').slice(0, 10)}
              onChange={e => setForm(prev => ({ ...prev, ends_at: e.target.value || null }))}
              data-testid="discount-ends-at"
              className={ADMIN_CONTROL_CLASS}
            />
          </label>
          <label className="flex items-center gap-2 pt-5 text-sm text-zinc-800">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={form.active}
              onChange={e => setForm(prev => ({ ...prev, active: e.target.checked }))}
            />
            <span>{__("Active")}</span>
          </label>
          <div className="flex items-center gap-2 sm:col-span-3">
            <AdminButton
              variant="primary"
              type="submit"
              loading={saving}
              disabled={!csrfToken}
              data-testid="discount-save-btn"
            >
              {editingId !== null ? __("Update discount") : __("Create discount")}
            </AdminButton>
            {editingId !== null && (
              <AdminButton
                variant="secondary"
                onClick={() => resetForm()}
              >
                {__("Cancel edit")}
              </AdminButton>
            )}
          </div>
        </form>
      </AdminSubPanel>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading discounts…")}</p>
      ) : items.length === 0 ? (
        <AdminEmptyState>{__("No discount codes yet.")}</AdminEmptyState>
      ) : (
        <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="px-4 py-3">{__("Code")}</th>
                <th className="px-4 py-3">{__("Type")}</th>
                <th className="px-4 py-3">{__("Value")}</th>
                <th className="px-4 py-3">{__("Uses")}</th>
                <th className="px-4 py-3">{__("Active")}</th>
                <th className="px-4 py-3 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(d => {
                const valueDisplay = d.kind === 'percentage'
                  ? `${Number((d.value_minor / 100).toFixed(2))}%`
                  : d.kind === 'free_shipping'
                    ? __("Free shipping")
                    : formatCommerceMoney(d.value_minor, currency);
                return (
                  <tr key={d.id}>
                    <td className="px-4 py-3">
                      <span className="font-mono font-semibold text-zinc-900">{d.code}</span>
                      {(d.starts_at || d.ends_at) && (
                        <div className="text-[11px] text-zinc-500">
                          {d.starts_at ? d.starts_at.slice(0, 10) : '…'} → {d.ends_at ? d.ends_at.slice(0, 10) : '…'}
                        </div>
                      )}
                    </td>
                    <td className="px-4 py-3 text-xs"><AdminBadge tone="neutral">{discountKindLabel(d.kind)}</AdminBadge></td>
                    <td className="px-4 py-3 tabular-nums">{valueDisplay}</td>
                    <td className="px-4 py-3">{d.max_uses != null ? `${d.used_count} / ${d.max_uses}` : d.used_count}</td>
                    <td className="px-4 py-3"><AdminBadge tone={d.active ? 'success' : 'neutral'}>{d.active ? __("Active") : __("Inactive")}</AdminBadge></td>
                    <td className="px-4 py-3 text-right space-x-2">
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        onClick={() => {
                          setEditingId(d.id);
                          setForm({
                            code: d.code,
                            kind: d.kind,
                            value_minor: d.value_minor,
                            min_subtotal_minor: d.min_subtotal_minor,
                            max_uses: d.max_uses,
                            starts_at: d.starts_at,
                            ends_at: d.ends_at,
                            active: d.active,
                          });
                          setValueInput(
                            d.kind === 'percentage'
                              ? String(Number((d.value_minor / 100).toFixed(2)))
                              : minorToMajorStr(d.value_minor, currencyDecimals),
                          );
                          setMinSubtotalInput(minorToMajorStr(d.min_subtotal_minor, currencyDecimals));
                        }}
                      >
                        {__("Edit")}
                      </AdminButton>
                      <AdminButton variant="danger" size="sm" onClick={() => void handleDelete(d.id)}>
                        {__("Delete")}
                      </AdminButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
