import { LanguageSelector } from './LanguageSelector.tsx';
import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  deleteLanguagePack,
  listLanguagePacks,
  uploadLanguagePack,
  type L10nPackScope,
  type LanguageDomainSummary,
} from '../../api/locales.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { useI18n } from '../../i18n/index.tsx';
import { packSourceLabel } from './languagePackLabels.ts';

interface Props {
  onDirtyChange?: (dirty: boolean) => void;
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
  resetSignal?: number;
}

const FIELD = 'h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-50';
const CELL = 'px-3 py-2';
const TH = 'whitespace-nowrap px-3 py-2';

function bytesToBase64(bytes: Uint8Array): string {
  let binary = '';
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

export function LanguagePacksPanel({ csrfToken, onApiError, onDirtyChange, resetSignal = 0 }: Props) {
  const { __, _x, refreshBootstrap } = useI18n();
  const [domains, setDomains] = useState<LanguageDomainSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [selectedTarget, setSelectedTarget] = useState('core:opendash');
  const [locale, setLocale] = useState('');
  const [file, setFile] = useState<File | null>(null);

  const load = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    setError(null);
    try {
      const res = await listLanguagePacks(signal);
      if (signal?.aborted) return;
      setDomains(res.domains);
      setSelectedTarget(previous => res.domains.some(dom => `${dom.scope}:${dom.domain}` === previous) ? previous : res.domains[0] ? `${res.domains[0].scope}:${res.domains[0].domain}` : '');
    } catch (reason) {
      if (!signal?.aborted) {
        onApiError(reason);
        setError(reason instanceof Error ? reason.message : __("Could not load language packs."));
      }
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [__, onApiError]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  const handleUpload = async (event: FormEvent) => {
    event.preventDefault();
    if (!csrfToken || !file) return;
    const [scopeRaw, ...domainParts] = selectedTarget.split(':');
    const scope = (scopeRaw || 'core') as L10nPackScope;
    const domain = domainParts.join(':');
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const buf = await file.arrayBuffer();
      const res = await uploadLanguagePack(
        {
          scope,
          domain,
          locale: locale.trim(),
          filename: file.name,
          content_base64: bytesToBase64(new Uint8Array(buf)),
        },
        csrfToken,
      );
      setNotice(__("Uploaded language pack for {{domain}} ({{locale}}).", { domain: res.domain, locale: res.locale }));
      setLocale('');
      setFile(null);
      await refreshBootstrap();
      await load();
    } catch (reason) {
      onApiError(reason);
      setError(reason instanceof Error ? reason.message : __("Could not upload language pack."));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => { onDirtyChange?.(Boolean(file || locale)); }, [file, locale, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);
  useEffect(() => {
    if (resetSignal > 0) {
      setFile(null);
      setLocale('');
      setError(null);
    }
  }, [resetSignal]);
  const [deleteTarget, setDeleteTarget] = useState<{ scope: L10nPackScope; domain: string; locale: string } | null>(null);

  const handleDelete = async (scope: L10nPackScope, domain: string, packLocale: string) => {
    if (!csrfToken) return;
    setDeleteTarget(null);
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await deleteLanguagePack(scope, domain, packLocale, csrfToken);
      setNotice(__("Removed custom language pack for {{domain}} ({{locale}}).", { domain, locale: packLocale }));
      await refreshBootstrap();
      await load();
    } catch (reason) {
      onApiError(reason);
      setError(reason instanceof Error ? reason.message : __("Could not delete language pack."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div data-testid="language-packs-section" className="space-y-6">
      <div className="space-y-1">
        <h3 className="text-base font-semibold text-zinc-950">{__("Gettext language packs (.po / .mo)")}</h3>
        <p className="text-sm text-zinc-600">
          {__("Upload custom .po or .mo translation files for OpenDash Core, the active theme, or installed plugins. Uploaded .po files are compiled to .mo automatically.")}
        </p>
      </div>

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      <form onSubmit={handleUpload} className="grid gap-3 rounded-xl border border-zinc-200 bg-zinc-50/70 p-4 sm:grid-cols-2 lg:grid-cols-4 sm:items-start">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Package")}</span>
          <select
            className={FIELD}
            data-testid="l10n-pack-target"
            disabled={busy || !domains.length}
            value={selectedTarget}
            onChange={(event) => setSelectedTarget(event.target.value)}
          >
            {domains.map((dom) => (
              <option key={`${dom.scope}:${dom.domain}`} value={`${dom.scope}:${dom.domain}`}>
                {__('{{name}} ({{scope}}: {{domain}})', { name: dom.name, scope: enumLabel(dom.scope), domain: dom.domain })}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("BCP47 code")}</span>
          <LanguageSelector testId="l10n-pack-locale" value={locale} disabled={busy} onChange={code => setLocale(code)} />
        </label>
        <div className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Translation file (.po / .mo)")}</span>
          <UploadFileButton
            accept=".po,.mo"
            testId="l10n-pack-file"
            disabled={busy}
            required
            size="md"
            buttonLabel={__("Choose file")}
            selectedFileName={file?.name ?? null}
            ariaLabel={__("Translation file (.po / .mo)")}
            onChange={(event) => setFile(event.target.files?.[0] ?? null)}
          />
        </div>
        <div className="flex flex-wrap items-center gap-2 sm:pt-5">
          <AdminButton
            type="submit"
            variant="primary"
            size="md"
            loading={busy}
            disabled={busy || loading || !selectedTarget || !csrfToken || !file || !locale.trim()}
            data-testid="l10n-pack-upload-submit"
          >
            {__("Upload pack")}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            size="md"
            disabled={busy || (!file && !locale.trim())}
            data-testid="l10n-pack-clear"
            onClick={() => {
              setFile(null);
              setLocale('');
              setError(null);
            }}
          >
            {__("Clear")}
          </AdminButton>
        </div>
      </form>

      {loading ? (
        <p className="text-sm text-zinc-500">{__("Loading language packs…")}</p>
      ) : (
        <div className="space-y-4">
          {domains.map((dom) => (
            <div key={`${dom.scope}:${dom.domain}`} className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 bg-zinc-50 px-3.5 py-2.5">
                <div className="flex min-w-0 flex-wrap items-center gap-2 text-sm font-semibold text-zinc-900">
                  <span>{dom.name}</span>
                  <AdminBadge tone="neutral">{enumLabel(dom.scope)}</AdminBadge>
                  <code className="text-xs text-zinc-500">{dom.domain}</code>
                </div>
                {dom.reference_count !== null && (
                  <span className="whitespace-nowrap text-xs text-zinc-500">
                    {__("{{count}} reference strings", { count: dom.reference_count })}
                  </span>
                )}
              </div>
              {dom.packs.length === 0 ? (
                <p className="px-3.5 py-4 text-sm text-zinc-500">{__("No custom or bundled language packs installed.")}</p>
              ) : (
                <div className="overflow-x-auto">
                <table className="w-full min-w-[520px] text-left text-sm">
                  <thead className="border-b border-zinc-200 bg-zinc-50 text-xs font-semibold text-zinc-600">
                    <tr>
                      <th className={TH}>{__("Locale")}</th>
                      <th className={TH}>{__("Source")}</th>
                      <th className={TH}>{__("Entries")}</th>
                      <th className={TH}>{__("Coverage")}</th>
                      <th className={TH}>{__("Actions")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-zinc-200">
                    {dom.packs.map((pack) => (
                      <tr key={pack.locale} data-testid={`l10n-pack-row-${dom.scope}-${dom.domain}-${pack.locale}`}>
                        <td className={CELL}><code>{pack.locale}</code></td>
                        <td className={CELL}>{packSourceLabel(pack.source)}</td>
                        <td className={CELL}>{pack.entries}</td>
                        <td className={CELL}>{`${pack.coverage_pct}%`}</td>
                        <td className={CELL}>
                          {pack.has_override ? (
                            <AdminButton
                              variant="danger"
                              size="sm"
                              disabled={busy || !csrfToken}
                              data-testid={`l10n-pack-delete-${dom.scope}-${dom.domain}-${pack.locale}`}
                              onClick={() => setDeleteTarget({ scope: dom.scope, domain: dom.domain, locale: pack.locale })}
                            >
                              {_x("Delete override", "l10n.pack.delete")}
                            </AdminButton>
                          ) : (
                            <span className="text-xs text-zinc-400">{__("Built-in")}</span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                </div>
              )}
            </div>
          ))}
        </div>
      )}

      <ConfirmDialog
        open={Boolean(deleteTarget)}
        title={__("Remove custom language pack?")}
        description={__("Delete custom translation override for {{domain}} ({{locale}})? The site will fall back to built-in strings.", { domain: deleteTarget?.domain ?? '', locale: deleteTarget?.locale ?? '' })}
        confirmLabel={busy ? __("Deleting…") : _x("Delete override", "l10n.pack.delete")}
        busy={busy}
        testId="confirm-delete-l10n-pack-dialog"
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => {
          if (!deleteTarget) return;
          void handleDelete(deleteTarget.scope, deleteTarget.domain, deleteTarget.locale);
        }}
      />
    </div>
  );
}
