import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import {
  createCommerceDiscount,
  deleteCommerceDiscount,
  listCommerceDiscounts,
  updateCommerceDiscount,
  type DiscountDto,
  type DiscountInput,
  type DiscountKind,
} from '../../api/commerce.ts';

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
  const [loading, setLoading] = useState(true);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [form, setForm] = useState<DiscountInput>(emptyForm);
  const [saving, setSaving] = useState(false);
  const { confirm, confirmDialogNode } = useConfirmDialog();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listCommerceDiscounts();
      setItems(res.items);
    } catch (err) {
      onApiError(err, __("Could not load discount codes."));
    } finally {
      setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || saving) return;
    setSaving(true);
    try {
      if (editingId !== null) {
        await updateCommerceDiscount(editingId, form, csrfToken);
      } else {
        await createCommerceDiscount(form, csrfToken);
      }
      setEditingId(null);
      setForm(emptyForm());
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
      <div>
        <h2 className="text-xl font-semibold text-zinc-950">{__("Discounts")}</h2>
        <p className="text-sm text-zinc-600">{__("Create coupon codes for percentage, fixed amount, or free shipping promotions.")}</p>
      </div>

      <form onSubmit={e => void handleSubmit(e)} className="grid grid-cols-1 gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-3">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Coupon code")}</span>
          <input
            type="text"
            required
            value={form.code}
            onChange={e => setForm(prev => ({ ...prev, code: e.target.value.toUpperCase() }))}
            placeholder={__("WELCOME10")}
            data-testid="discount-code-input"
            className="h-9 rounded-md border border-zinc-300 px-3 text-sm uppercase"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Discount type")}</span>
          <select
            value={form.kind}
            onChange={e => setForm(prev => ({ ...prev, kind: e.target.value as DiscountKind }))}
            data-testid="discount-kind-select"
            className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
          >
            <option value="percentage">{__("Percentage (bps, 1000 = 10%)")}</option>
            <option value="fixed_amount">{__("Fixed amount (minor units)")}</option>
            <option value="free_shipping">{__("Free shipping")}</option>
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Value (bps or minor)")}</span>
          <input
            type="number"
            min={0}
            value={form.value_minor}
            disabled={form.kind === 'free_shipping'}
            onChange={e => setForm(prev => ({ ...prev, value_minor: Number(e.target.value) || 0 }))}
            data-testid="discount-value-input"
            className="h-9 rounded-md border border-zinc-300 px-3 text-sm disabled:bg-zinc-100"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Min order subtotal (minor)")}</span>
          <input
            type="number"
            min={0}
            value={form.min_subtotal_minor}
            onChange={e => setForm(prev => ({ ...prev, min_subtotal_minor: Number(e.target.value) || 0 }))}
            className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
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
            className="h-9 rounded-md border border-zinc-300 px-3 text-sm"
          />
        </label>
        <label className="flex items-center gap-2 pt-5 text-sm text-zinc-800">
          <input
            type="checkbox"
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
              onClick={() => { setEditingId(null); setForm(emptyForm()); }}
            >
              {__("Cancel edit")}
            </AdminButton>
          )}
        </div>
      </form>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading discounts…")}</p>
      ) : items.length === 0 ? (
        <p className="text-sm text-zinc-500">{__("No discount codes yet.")}</p>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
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
                const kindLabel = d.kind;
                return (
                  <tr key={d.id}>
                    <td className="px-4 py-3 font-mono font-semibold text-zinc-900">{d.code}</td>
                    <td className="px-4 py-3 text-xs">{kindLabel}</td>
                    <td className="px-4 py-3">{d.kind === 'percentage' ? `${(d.value_minor / 100).toFixed(2)}%` : d.value_minor}</td>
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
