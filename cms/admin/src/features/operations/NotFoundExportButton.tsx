import { useState } from 'react';
import { exportNotFoundLogsCsv } from '../../api/redirects.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function NotFoundExportButton({ query, onApiError }: { query: string; onApiError: (reason: unknown) => void }) {
  const { __ } = useI18n();
  const [busy, setBusy] = useState(false);
  return <AdminButton variant="secondary" size="sm" disabled={busy} data-testid="not-found-export-csv" onClick={async () => {
    if (busy) return;
    setBusy(true);
    try {
      const blob = await exportNotFoundLogsCsv(query);
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url; anchor.download = 'opendash-404-logs.csv';
      document.body.appendChild(anchor); anchor.click(); anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (reason) { onApiError(reason); }
    finally { setBusy(false); }
  }}>{busy ? __("Exporting…") : __("Export CSV (up to 10,000 rows)")}</AdminButton>;
}
