import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
  type AdminBadgeTone,
} from '../../components/AdminPrimitives.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import { getCommerceSettings, type CurrencyConfig } from '../../api/commerce.ts';
import {
  createFlashSale,
  deleteFlashSale,
  getFlashSale,
  listFlashSales,
  updateFlashSale,
  type FlashSaleInput,
  type FlashSaleStatus,
  type FlashSaleSummaryDto,
} from '../../api/commerceFlashSales.ts';
import { minorToMajorStr } from './commerceLabels.ts';
import {
  FlashSaleEditorForm,
  isoToLocalInput,
  type FlashSaleEditorState,
} from './FlashSaleEditorForm.tsx';

interface CommerceFlashSalesPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
}

const defaultWindowIso = (offsetHours: number) => {
  const d = new Date(Date.now() + offsetHours * 3600_000);
  d.setSeconds(0, 0);
  return isoToLocalInput(d.toISOString());
};

const emptyEditor = (): FlashSaleEditorState => ({
  id: null,
  version: null,
  name: '',
  slug: '',
  starts_at: defaultWindowIso(0),
  ends_at: defaultWindowIso(24),
  status: 'draft',
  priority: 0,
  items: [],
});

const statusTone = (status: FlashSaleStatus): AdminBadgeTone => {
  if (status === 'active') return 'success';
  if (status === 'ended') return 'neutral';
  return 'warning';
};

const statusLabel = (status: FlashSaleStatus): string => {
  if (status === 'active') return __("Active");
  if (status === 'ended') return __("Ended");
  return __("Draft");
};

export const CommerceFlashSalesPage: React.FC<CommerceFlashSalesPageProps> = ({
  csrfToken,
  onApiError,
}) => {
  const [items, setItems] = useState<FlashSaleSummaryDto[]>([]);
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [editor, setEditor] = useState<FlashSaleEditorState>(emptyEditor);
  const { confirm, confirmDialogNode } = useConfirmDialog();
  const decimals = currency?.decimal_digits ?? 0;

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [res, snap] = await Promise.all([
        listFlashSales(),
        getCommerceSettings().catch(() => null),
      ]);
      setItems(res.items);
      if (snap?.settings?.currency) setCurrency(snap.settings.currency);
    } catch (err) {
      onApiError(err, __("Could not load flash sale campaigns."));
    } finally {
      setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleSave = async (
    payload: FlashSaleInput,
    editingId: number | null,
    version: number | null,
  ) => {
    if (!csrfToken || saving) return;
    setSaving(true);
    try {
      if (editingId !== null && version !== null) {
        await updateFlashSale(editingId, payload, version, csrfToken);
      } else {
        await createFlashSale(payload, csrfToken);
      }
      setEditor(emptyEditor());
      await load();
    } catch (err) {
      onApiError(err, __("Could not save flash sale campaign."));
    } finally {
      setSaving(false);
    }
  };

  const handleEdit = async (id: number) => {
    setSaving(true);
    try {
      const detail = await getFlashSale(id);
      setEditor({
        id: detail.id,
        version: detail.version,
        name: detail.name,
        slug: detail.slug,
        starts_at: isoToLocalInput(detail.starts_at),
        ends_at: isoToLocalInput(detail.ends_at),
        status: detail.status,
        priority: detail.priority,
        items: detail.items.map(item => ({
          variant_id: item.variant_id,
          product_title: item.product_title,
          variant_title: item.variant_title,
          sku: item.sku,
          regular_price_minor: item.regular_price_minor,
          sale_price_input: minorToMajorStr(item.sale_price_minor, decimals),
          quota_total: item.quota_total,
          quota_sold: item.quota_sold,
          per_customer_limit: item.per_customer_limit !== null ? String(item.per_customer_limit) : '',
        })),
      });
    } catch (err) {
      onApiError(err, __("Could not load flash sale campaign."));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (campaign: FlashSaleSummaryDto) => {
    if (!csrfToken || saving) return;
    const ok = await confirm({
      title: __("Delete flash sale campaign?"),
      description: __("Campaigns with existing reservations or orders cannot be deleted."),
      confirmLabel: __("Delete"),
      tone: 'danger',
    });
    if (!ok) return;
    setSaving(true);
    try {
      await deleteFlashSale(campaign.id, csrfToken);
      if (editor.id === campaign.id) {
        setEditor(emptyEditor());
      }
      await load();
    } catch (err) {
      onApiError(err, __("Could not delete flash sale campaign."));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-6" data-testid="commerce-flash-sales-page">
      {confirmDialogNode}
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Flash sales")}
        description={__("Schedule limited-quota variant promotions with countdown windows and per-customer caps.")}
      />

      <FlashSaleEditorForm
        editor={editor}
        setEditor={setEditor}
        currency={currency}
        csrfToken={csrfToken}
        saving={saving}
        onSave={handleSave}
        onCancel={() => setEditor(emptyEditor())}
        onApiError={onApiError}
      />

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading flash sales…")}</p>
      ) : items.length === 0 ? (
        <AdminEmptyState>{__("No flash sale campaigns yet.")}</AdminEmptyState>
      ) : (
        <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="px-4 py-3">{__("Campaign")}</th>
                <th className="px-4 py-3">{__("Window (UTC)")}</th>
                <th className="px-4 py-3">{__("Items")}</th>
                <th className="px-4 py-3">{__("Sold / Quota")}</th>
                <th className="px-4 py-3">{__("Status")}</th>
                <th className="px-4 py-3 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(c => (
                <tr key={c.id}>
                  <td className="px-4 py-3">
                    <div className="font-medium text-zinc-900">{c.name}</div>
                    <div className="font-mono text-xs text-zinc-500">{c.slug}</div>
                  </td>
                  <td className="px-4 py-3 text-xs tabular-nums text-zinc-600">
                    {c.starts_at} → {c.ends_at}
                  </td>
                  <td className="px-4 py-3 tabular-nums">{c.item_count}</td>
                  <td className="px-4 py-3 tabular-nums">{c.total_sold} / {c.total_quota}</td>
                  <td className="px-4 py-3">
                    <AdminBadge tone={statusTone(c.status)}>{statusLabel(c.status)}</AdminBadge>
                  </td>
                  <td className="px-4 py-3 text-right space-x-2">
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      disabled={saving}
                      onClick={() => void handleEdit(c.id)}
                    >
                      {__("Edit")}
                    </AdminButton>
                    <AdminButton
                      variant="danger"
                      size="sm"
                      disabled={saving}
                      onClick={() => void handleDelete(c)}
                    >
                      {__("Delete")}
                    </AdminButton>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
};
