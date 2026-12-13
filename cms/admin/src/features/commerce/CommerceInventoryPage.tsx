import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import {
  adjustInventoryStock,
  listInventoryLedger,
  type InventoryLedgerEntryDto,
  type InventoryVariantStockDto,
} from '../../api/commercePhase2.ts';
import { formatAdminDateTime, ledgerReasonLabel } from './commerceLabels.ts';

interface CommerceInventoryPageProps {
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceInventoryPage: React.FC<CommerceInventoryPageProps> = ({
  csrfToken,
  onNavigateHash,
  onApiError,
}) => {
  const [variants, setVariants] = useState<InventoryVariantStockDto[]>([]);
  const [ledger, setLedger] = useState<InventoryLedgerEntryDto[]>([]);
  const [q, setQ] = useState('');
  const [reason, setReason] = useState('');
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<number | null>(null);
  const [stockEdits, setStockEdits] = useState<Record<number, string>>({});
  const [notes, setNotes] = useState<Record<number, string>>({});

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listInventoryLedger({ q: q.trim() || undefined, reason: reason || undefined, limit: 100 });
      setVariants(res.variants);
      setLedger(res.ledger);
    } catch (err) {
      onApiError(err, __("Could not load inventory ledger."));
    } finally {
      setLoading(false);
    }
  }, [q, reason, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleAdjust = async (v: InventoryVariantStockDto) => {
    if (!csrfToken || busyId !== null) return;
    const raw = stockEdits[v.variant_id];
    const target = raw !== undefined && raw.trim() !== '' ? Number(raw) : v.stock_qty;
    if (!Number.isInteger(target) || target < 0) return;
    setBusyId(v.variant_id);
    try {
      await adjustInventoryStock(
        { variant_id: v.variant_id, set_stock_qty: target, note: notes[v.variant_id]?.trim() || undefined },
        v.version,
        csrfToken,
      );
      setNotes(prev => ({ ...prev, [v.variant_id]: '' }));
      await load();
    } catch (err) {
      onApiError(err, __("Could not adjust stock quantity."));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="space-y-6" data-testid="commerce-inventory-page">
      <AdminPageHeader
        eyebrow={__("Commerce")}
        title={__("Inventory & Stock Ledger")}
        description={__("Adjust tracked variant quantities safely with version locking and inspect audit movements.")}
      />

      <AdminSubPanel divider={false} className="flex flex-wrap items-center gap-3">
        <input
          type="search"
          value={q}
          onChange={e => setQ(e.target.value)}
          placeholder={__("Search SKU, product, or variant…")}
          aria-label={__("Search inventory")}
          className={`${ADMIN_TOOLBAR_INPUT_CLASS} flex-1 sm:min-w-[200px]`}
        />
        <select
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={reason}
          onChange={e => setReason(e.target.value)}
          aria-label={__("Filter ledger reason")}
        >
          <option value="">{__("All ledger reasons")}</option>
          <option value="checkout_reserve">{__("Checkout reserve")}</option>
          <option value="checkout_confirm">{__("Checkout confirm")}</option>
          <option value="reservation_release">{__("Reservation release")}</option>
          <option value="cancel_restock">{__("Cancel restock")}</option>
          <option value="return_restock">{__("Return restock")}</option>
          <option value="admin_adjustment">{__("Admin adjustment")}</option>
        </select>
      </AdminSubPanel>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading inventory…")}</p>
      ) : (
        <>
          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-950">{__("Tracked Variants")}</h3>
            {variants.length === 0 ? (
              <AdminEmptyState>{__("No tracked variants match this filter.")}</AdminEmptyState>
            ) : (
              <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
                <table className="w-full min-w-[680px] text-left text-xs">
                  <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-500 uppercase">
                    <tr>
                      <th className="px-3 py-2">{__("Product / Variant")}</th>
                      <th className="px-3 py-2">{__("SKU")}</th>
                      <th className="px-3 py-2">{__("Reserved / Available")}</th>
                      <th className="px-3 py-2">{__("New Stock")}</th>
                      <th className="px-3 py-2">{__("Reason Note")}</th>
                      <th className="px-3 py-2 text-right">{__("Action")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-100">
                    {variants.map(v => {
                      const pText = v.product_title;
                      const vText = v.variant_title;
                      const valStr = stockEdits[v.variant_id] ?? String(v.stock_qty);
                      return (
                        <tr key={v.variant_id}>
                          <td className="px-3 py-2.5">
                            <a
                              href={`#/cpt/product/${v.entry_id}/edit`}
                              onClick={e => { e.preventDefault(); onNavigateHash(`#/cpt/product/${v.entry_id}/edit`); }}
                              className="font-semibold text-zinc-900 hover:text-od-accent"
                            >
                              {pText}
                            </a>
                            <div className="text-zinc-500">{vText}</div>
                          </td>
                          <td className="px-3 py-2.5 font-mono text-zinc-600">{v.sku ?? '-'}</td>
                          <td className="px-3 py-2.5">
                            <AdminBadge tone={v.available_qty > 0 ? 'success' : 'danger'}>
                              {v.reserved_qty} / {v.available_qty}
                            </AdminBadge>
                          </td>
                          <td className="px-3 py-2.5">
                            <input
                              type="number"
                              min={0}
                              disabled={!v.track_inventory || busyId === v.variant_id}
                              value={valStr}
                              aria-label={__("Stock quantity")}
                              data-testid={`inventory-stock-input-${v.variant_id}`}
                              onChange={e => setStockEdits(prev => ({ ...prev, [v.variant_id]: e.target.value }))}
                              className="h-8 w-20 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                            />
                          </td>
                          <td className="px-3 py-2.5">
                            <input
                              type="text"
                              disabled={!v.track_inventory || busyId === v.variant_id}
                              value={notes[v.variant_id] ?? ''}
                              placeholder={__("Optional adjustment note")}
                              aria-label={__("Optional adjustment note")}
                              onChange={e => setNotes(prev => ({ ...prev, [v.variant_id]: e.target.value }))}
                              className="h-8 w-40 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
                            />
                          </td>
                          <td className="px-3 py-2.5 text-right">
                            <AdminButton
                              variant="secondary"
                              size="sm"
                              loading={busyId === v.variant_id}
                              disabled={!v.track_inventory || !csrfToken}
                              onClick={() => void handleAdjust(v)}
                              data-testid={`inventory-save-${v.variant_id}`}
                            >
                              {__("Save")}
                            </AdminButton>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>

          <section className="border-t border-zinc-200 pt-5 space-y-3">
            <h3 className="text-sm font-semibold text-zinc-950">{__("Movement Audit Log")}</h3>
            {ledger.length === 0 ? (
              <AdminEmptyState>{__("No inventory ledger movements recorded.")}</AdminEmptyState>
            ) : (
              <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
                <table className="w-full min-w-[600px] text-left text-xs">
                  <thead className="border-b border-zinc-200 bg-zinc-50 text-zinc-500 uppercase">
                    <tr>
                      <th className="px-3 py-2">{__("Date")}</th>
                      <th className="px-3 py-2">{__("Product / Variant")}</th>
                      <th className="px-3 py-2">{__("Reason")}</th>
                      <th className="px-3 py-2 text-right">{__("Delta")}</th>
                      <th className="px-3 py-2">{__("Actor")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-100">
                    {ledger.map(entry => {
                      const pHead = entry.product_title;
                      const vSub = entry.variant_title;
                      const sign = entry.delta_qty > 0 ? `+${entry.delta_qty}` : String(entry.delta_qty);
                      return (
                        <tr key={entry.id}>
                          <td className="px-3 py-2 text-zinc-500 whitespace-nowrap" title={entry.created_at}>{formatAdminDateTime(entry.created_at)}</td>
                          <td className="px-3 py-2 font-medium text-zinc-900">{pHead} ({vSub})</td>
                          <td className="px-3 py-2"><AdminBadge tone="neutral">{ledgerReasonLabel(entry.reason)}</AdminBadge></td>
                          <td className={`px-3 py-2 text-right font-mono font-semibold ${entry.delta_qty >= 0 ? 'text-emerald-700' : 'text-rose-700'}`}>
                            {sign}
                          </td>
                          <td className="px-3 py-2 text-zinc-600">{entry.actor_label}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
};
