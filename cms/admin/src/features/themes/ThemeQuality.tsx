import React, { useEffect, useRef, useState } from 'react';
import { auditTheme } from '../../api/themeReadiness.ts';
import type { ThemeRevisionSummary } from '../../api/themes.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { __ } from '../../i18n/index.tsx';
import { AuditPages, type AuditReport } from './auditPages.ts';

type Props = { theme: ThemeRevisionSummary; token: string };
export function ThemeQuality({ theme, token }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <AdminButton size="sm" data-testid={'quality-' + theme.theme_id} onClick={() => setOpen(true)}>
        {__('Check theme')}
      </AdminButton>
      {open && <QualityDialog theme={theme} token={token} close={() => setOpen(false)} />}
    </>
  );
}
function QualityDialog({ theme, token, close }: Props & { close: () => void }) {
  const [report, show] = useState<AuditReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const request = useRef<AbortController | null>(null);
  const pages = useRef(new AuditPages());
  const [version, restart] = useState(0);
  const [detail, setDetail] = useState(0);
  const load = async (reset: boolean, index?: number) => {
    request.current?.abort();
    const control = new AbortController();
    request.current = control;
    if (reset) {
      pages.current = new AuditPages();
      show(null);
    }
    const state = pages.current;
    setError('');
    setBusy(true);
    try {
      if (index !== undefined) {
        const r = await auditTheme(theme, token, state.pages[index].cursor, control.signal);
        if (control.signal.aborted) return;
        state.verifyPage(r, index);
        setDetail(index);
        show(r);
        return;
      }
      let bytes = 0;
      for (let i = 0; i < 8 && bytes < 4194304; i++) {
        const r = await auditTheme(theme, token, state.cursor, control.signal);
        if (control.signal.aborted) return;
        if (
          r.theme.theme_id !== theme.theme_id ||
          r.theme.revision_id !== theme.revision_id ||
          (theme.revision_digest && theme.revision_digest !== r.theme.digest)
        )
          throw Error('invalid_inventory');
        state.accept(r);
        setDetail(state.pages.length - 1);
        bytes += new TextEncoder().encode(JSON.stringify(r)).length;
        show(r);
        if (!state.cursor) break;
      }
    } catch (e) {
      if (!control.signal.aborted) {
        show(null);
        setError(
          e instanceof Error && e.message !== 'invalid_inventory' && !(e instanceof TypeError)
            ? e.message
            : __('Incomplete or changed audit. Reload the theme list and try again.'),
        );
      }
    } finally {
      if (!control.signal.aborted) setBusy(false);
    }
  };
  useEffect(() => {
    void load(true);
    return () => request.current?.abort();
  }, [theme.revision_id, token, version]);
  const state = pages.current;
  const title = __('Check theme');
  const statuses: Record<string, string> = {
    pass: __('Passed'),
    review: __('Review needed'),
    fail: __('Failed'),
    not_run: __('Not run'),
  };
  const checks: Record<string, string> = {
    source: __('Theme files'),
    overrides: __('Template overrides'),
    documents: __('Documents'),
    blueprint: __('Blueprint'),
    browser: __('Browser'),
    install: __('Installation'),
    reinstall: __('Reinstall'),
  };
  return (
    <ModalDialog title={title} testId="quality-dialog" onClose={close}>
      <ModalDialogHeader title={title} onClose={close} />
      <div className="min-w-0 space-y-3 break-words text-sm">
        <strong>
          {theme.name} · {theme.version}
        </strong>
        <p className="break-all font-mono text-xs">{theme.revision_id}</p>
        <p>{__('This check reads saved data. It does not install the theme or test it in a browser.')}</p>
        {busy && (
          <p role="status">
            {__('Checking theme…')} {state.counts.blocks}
          </p>
        )}
        {error && <AdminAlert tone="error">{error}</AdminAlert>}
        {report && (
          <>
            <div role="status" className="border-y border-zinc-200 py-3">
              <strong>{busy || state.cursor ? __('Partial results') : statuses[report.status]}</strong>
              <p>
                {report.theme.active
                  ? __('Active theme')
                  : __('Inactive theme. Site documents are not checked.')}
              </p>
              <p>
                {__('Errors')} {report.counts.errors} · {__('Warnings')} {report.counts.warnings} ·{' '}
                {__('Documents')} {report.counts.documents}
              </p>
              {report.truncated && (
                <AdminAlert tone="warning">
                  {__('Some details were omitted.')} {report.diagnostics_omitted}
                </AdminAlert>
              )}
            </div>
            {report.diagnostics.map((d, i) => (
              <div key={i} className="break-all">
                <strong>
                  {d.target} {d.path}
                </strong>
                <p>
                  {d.message} · {d.code}
                </p>
              </div>
            ))}
            <dl className="grid grid-cols-2 gap-2">
              {Object.entries(report.checks).map(([k, v]) => (
                <React.Fragment key={k}>
                  <dt>{checks[k] ?? k}</dt>
                  <dd>
                    {statuses[v.status] ?? v.status} · {v.checked}
                  </dd>
                </React.Fragment>
              ))}
            </dl>
            <p data-testid="audit-counts">
              {__('Blocks')} {state.counts.blocks}/{report.editability.scanned.blocks} · {__('References')}{' '}
              {state.counts.references}/{report.editability.scanned.references}
            </p>
            <p>
              {__('Named')} {state.named} · {__('Protected')} {state.protectedCount} · {__('Opaque')}{' '}
              {state.opaque}
            </p>
            <p>
              {Object.entries(state.refs)
                .map(([key, n]) => key + ' ' + n)
                .join(' · ')}
            </p>
            <details>
              <summary data-testid="audit-detail">
                {__('Inventory page')} {detail + 1}/{state.pages.length}
              </summary>
              <div className="flex gap-2">
                <AdminButton
                  size="sm"
                  disabled={busy || detail === 0}
                  data-testid="audit-previous"
                  onClick={() => void load(false, detail - 1)}
                >
                  {__('Previous')}
                </AdminButton>
                <AdminButton
                  size="sm"
                  disabled={busy || detail + 1 >= state.pages.length}
                  data-testid="audit-next"
                  onClick={() => void load(false, detail + 1)}
                >
                  {__('Next')}
                </AdminButton>
              </div>
              {report.editability.rows.map(({ data: d, row_type: k }, i) => (
                <p key={i} className="break-all font-mono text-xs">
                  {String(d.target)} · {String(d.path ?? k)} · {String(d.kind ?? d.block_type ?? '')}
                </p>
              ))}
            </details>
          </>
        )}
        <div className="flex flex-wrap gap-2">
          {!busy && !error && state.cursor && (
            <AdminButton onClick={() => void load(false)}>{__('Continue')}</AdminButton>
          )}
          {!busy && <AdminButton onClick={() => restart((x) => x + 1)}>{__('Check again')}</AdminButton>}
          <AdminButton onClick={close}>{busy ? __('Cancel') : __('Close')}</AdminButton>
        </div>
      </div>
    </ModalDialog>
  );
}
