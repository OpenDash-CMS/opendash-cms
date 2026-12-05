import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog } from '../../components/ModalDialog.tsx';
import { formatCommerceMoney } from '../../api/commerce.ts';
import {
  getAdminCommerceCustomerDetail,
  listAdminCommerceCustomers,
  patchAdminCustomerStatus,
  type AdminCommerceCustomerDetail,
  type AdminCommerceCustomerRow,
} from '../../api/commercePhase2.ts';
import type { CurrencyConfig } from '../../api/commerce.ts';

interface CommerceCustomersPageProps {
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceCustomersPage: React.FC<CommerceCustomersPageProps> = ({
  csrfToken,
  onNavigateHash,
  onApiError,
}) => {
  const [items, setItems] = useState<AdminCommerceCustomerRow[]>([]);
  const [currency, setCurrency] = useState<CurrencyConfig | undefined>(undefined);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [q, setQ] = useState('');
  const [status, setStatus] = useState('');
  const [loading, setLoading] = useState(true);
  const [detail, setDetail] = useState<AdminCommerceCustomerDetail | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await listAdminCommerceCustomers({ q: q.trim() || undefined, status: status || undefined, page, limit: 20 });
      setItems(res.items);
      setTotal(res.total);
      setCurrency(res.currency);
    } catch (err) {
      onApiError(err, __("Could not load customers."));
    } finally {
      setLoading(false);
    }
  }, [q, status, page, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const openDetail = async (id: number) => {
    setBusy(true);
    try {
      const d = await getAdminCommerceCustomerDetail(id);
      setDetail(d);
    } catch (err) {
      onApiError(err, __("Could not load customer details."));
    } finally {
      setBusy(false);
    }
  };

  const toggleStatus = async (c: AdminCommerceCustomerRow) => {
    if (!csrfToken || busy) return;
    setBusy(true);
    try {
      const nextStatus = c.status === 'active' ? 'disabled' : 'active';
      await patchAdminCustomerStatus(c.id, nextStatus, csrfToken);
      await load();
      if (detail?.customer.id === c.id) {
        const refreshed = await getAdminCommerceCustomerDetail(c.id);
        setDetail(refreshed);
      }
    } catch (err) {
      onApiError(err, __("Could not update customer status."));
    } finally {
      setBusy(false);
    }
  };

  const totalPages = Math.max(1, Math.ceil(total / 20));

  return (
    <div className="space-y-5" data-testid="commerce-customers-page">
      <div>
        <h2 className="text-xl font-semibold text-zinc-950">{__("Customers")}</h2>
        <p className="text-sm text-zinc-600">{__("Inspect customer lifetime value, saved shipping addresses, order history, and account status.")}</p>
      </div>

      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3">
        <input
          type="search"
          value={q}
          onChange={e => { setQ(e.target.value); setPage(1); }}
          placeholder={__("Search customer email or name…")}
          aria-label={__("Search customers")}
          className="od-input h-9 min-w-[200px] flex-1 px-3 text-sm"
        />
        <select
          value={status}
          onChange={e => { setStatus(e.target.value); setPage(1); }}
          aria-label={__("Filter customer status")}
          className="od-input h-9 px-3 text-sm"
        >
          <option value="">{__("All statuses")}</option>
          <option value="active">{__("Active")}</option>
          <option value="disabled">{__("Disabled")}</option>
        </select>
      </div>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading customers…")}</p>
      ) : items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-zinc-300 p-8 text-center text-sm text-zinc-600">
          {__("No customers found.")}
        </div>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="border-b border-zinc-200 bg-zinc-50 text-xs uppercase text-zinc-500">
              <tr>
                <th className="px-4 py-3">{__("Customer")}</th>
                <th className="px-4 py-3">{__("Orders")}</th>
                <th className="px-4 py-3 text-right">{__("Total Spent")}</th>
                <th className="px-4 py-3">{__("Addresses")}</th>
                <th className="px-4 py-3">{__("Status")}</th>
                <th className="px-4 py-3 text-right">{__("Actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100">
              {items.map(c => {
                const displayName = c.display_name;
                const activeState = c.status === 'active';
                return (
                  <tr key={c.id} className="hover:bg-zinc-50/70">
                    <td className="px-4 py-3">
                      <div className="font-semibold text-zinc-900">{displayName}</div>
                      <div className="text-xs text-zinc-500">{c.email}</div>
                    </td>
                    <td className="px-4 py-3 text-xs">{c.paid_orders_count} / {c.orders_count}</td>
                    <td className="px-4 py-3 text-right font-semibold">{formatCommerceMoney(c.total_spent_minor, currency)}</td>
                    <td className="px-4 py-3 text-xs">{c.saved_addresses_count}</td>
                    <td className="px-4 py-3">
                      <AdminBadge tone={activeState ? 'success' : 'danger'}>
                        {activeState ? __("Active") : __("Disabled")}
                      </AdminBadge>
                    </td>
                    <td className="px-4 py-3 text-right space-x-2">
                      <AdminButton variant="secondary" size="sm" onClick={() => void openDetail(c.id)}>
                        {__("Details")}
                      </AdminButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {totalPages > 1 && (
        <div className="flex items-center justify-between text-sm text-zinc-600">
          <span>{__("Page {{page}} of {{total}}", { page, total: totalPages })}</span>
          <div className="flex gap-2">
            <AdminButton variant="secondary" size="sm" disabled={page <= 1} onClick={() => setPage(p => Math.max(1, p - 1))}>
              {__("Previous")}
            </AdminButton>
            <AdminButton variant="secondary" size="sm" disabled={page >= totalPages} onClick={() => setPage(p => p + 1)}>
              {__("Next")}
            </AdminButton>
          </div>
        </div>
      )}

      {detail && (
        <ModalDialog
          testId="commerce-customer-modal"
          title={__("Customer Details")}
          onClose={() => setDetail(null)}
          busy={busy}
        >
          <div className="space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-3">
              <div>
                <h3 className="text-base font-semibold text-zinc-950">{detail.customer.display_name}</h3>
                <p className="text-xs text-zinc-500">{detail.customer.email}</p>
              </div>
              <div className="flex items-center gap-2">
                <AdminButton
                  variant={detail.customer.status === 'active' ? 'danger' : 'primary'}
                  size="sm"
                  loading={busy}
                  disabled={!csrfToken}
                  onClick={() => void toggleStatus(detail.customer)}
                >
                  {detail.customer.status === 'active' ? __("Disable Account") : __("Enable Account")}
                </AdminButton>
                <AdminButton variant="ghost" size="sm" onClick={() => setDetail(null)}>
                  {__("Close")}
                </AdminButton>
              </div>
            </div>

            <div className="space-y-2">
              <h4 className="text-xs font-semibold uppercase text-zinc-500">{__("Saved Addresses")}</h4>
              {detail.saved_addresses.length === 0 ? (
                <p className="text-xs text-zinc-500">{__("No saved addresses.")}</p>
              ) : (
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  {detail.saved_addresses.map(addr => {
                    const addrTag = addr.label;
                    const addrSummary = `${addr.address.recipient_name} · ${addr.address.phone} · ${addr.address.address_line1}, ${addr.address.city_or_province}`;
                    return (
                      <div key={addr.id} className="rounded-lg border border-zinc-200 p-2.5 text-xs">
                        <div className="font-semibold text-zinc-900">{addrTag}</div>
                        <div className="text-zinc-600">{addrSummary}</div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="space-y-2">
              <h4 className="text-xs font-semibold uppercase text-zinc-500">{__("Order History")}</h4>
              {detail.orders.length === 0 ? (
                <p className="text-xs text-zinc-500">{__("No orders placed yet.")}</p>
              ) : (
                <div className="divide-y divide-zinc-100 rounded-lg border border-zinc-200 text-xs">
                  {detail.orders.map(o => {
                    const payBadge = o.payment_status;
                    return (
                      <div key={o.id} className="flex items-center justify-between px-3 py-2">
                        <a
                          href={`#/commerce/orders/${o.id}`}
                          onClick={e => { e.preventDefault(); setDetail(null); onNavigateHash(`#/commerce/orders/${o.id}`); }}
                          className="font-mono font-semibold text-od-accent hover:underline"
                        >
                          {o.order_number}
                        </a>
                        <div className="flex items-center gap-2">
                          <AdminBadge tone="neutral">{payBadge}</AdminBadge>
                          <span className="font-semibold">{formatCommerceMoney(o.total_minor, detail.currency)}</span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </ModalDialog>
      )}
    </div>
  );
};
