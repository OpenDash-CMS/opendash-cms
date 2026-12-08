import React, { useCallback, useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  gcHubVault,
  getHubStatus,
  importHubTemplateZip,
  prepareHubUpdates,
  publishHubUpdates,
  rollbackHubFeed,
  syncHubTemplates,
  uploadHubPackageZip,
  type HubPackageUploadResult,
  type HubPreparedUpdatesResponse,
  type HubStatusResponse,
  type HubTemplateImportResult,
  type OfficialPackageKind,
  type UpdatesIndexSignatureV1,
} from '../../api/hub.ts';
import {
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { UpdatesSignModal } from './UpdatesSignModal.tsx';

interface HubPublisherPageProps {
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  onNavigateHash: (hash: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const HubPublisherPage: React.FC<HubPublisherPageProps> = ({
  csrfToken,
  onApiError,
  onNavigateHash,
}) => {
  const { __ } = useI18n();
  const [status, setStatus] = useState<HubStatusResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');

  const [templateZipFile, setTemplateZipFile] = useState<File | null>(null);
  const [importedTemplate, setImportedTemplate] = useState<HubTemplateImportResult | null>(null);

  const [packageZipFile, setPackageZipFile] = useState<File | null>(null);
  const [packageKind, setPackageKind] = useState<'auto' | OfficialPackageKind>('auto');
  const [uploadedPkg, setUploadedPkg] = useState<HubPackageUploadResult | null>(null);

  const [expiresDays, setExpiresDays] = useState(14);
  const [preparedUpdates, setPreparedUpdates] = useState<HubPreparedUpdatesResponse | null>(null);

  const loadStatus = useCallback(
    async (signal?: AbortSignal) => {
      setError('');
      try {
        const res = await getHubStatus(signal);
        if (!signal?.aborted) setStatus(res);
      } catch (cause) {
        if (signal?.aborted) return;
        setError(cause instanceof Error ? cause.message : __('Could not load Hub Publisher status.'));
        if (cause instanceof ApiClientError && cause.status === 401) {
          onApiError(cause, __('Your session has expired.'));
        }
      } finally {
        if (!signal?.aborted) setLoading(false);
      }
    },
    [onApiError, __],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadStatus(controller.signal);
    return () => controller.abort();
  }, [loadStatus]);

  const runAction = async (key: string, fn: () => Promise<void>) => {
    setBusyAction(key);
    setError('');
    setNotice('');
    try {
      await fn();
      await loadStatus();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : __('Hub Publisher operation failed.'));
      if (cause instanceof ApiClientError && cause.status === 401) {
        onApiError(cause, __('Your session has expired.'));
      }
    } finally {
      setBusyAction(null);
    }
  };

  const handleSyncTemplates = () => {
    void runAction('sync-cloud', async () => {
      const report = await syncHubTemplates(csrfToken);
      setNotice(
        __('Synced Cloud Library feed ({{gen}}): {{count}} published templates.', {
          gen: report.generation,
          count: report.published_count,
        }),
      );
    });
  };

  const handleImportTemplateZip = () => {
    if (!templateZipFile) return;
    void runAction('import-template', async () => {
      const res = await importHubTemplateZip(templateZipFile, csrfToken);
      setImportedTemplate(res);
      setTemplateZipFile(null);
      setNotice(
        __('Imported draft Cloud Template "{{title}}" ({{imported}} new media, {{reused}} reused).', {
          title: res.title,
          imported: res.imported_assets,
          reused: res.reused_assets,
        }),
      );
    });
  };

  const handleUploadPackageZip = () => {
    if (!packageZipFile) return;
    void runAction('upload-pkg', async () => {
      const res = await uploadHubPackageZip(packageZipFile, packageKind, csrfToken);
      setUploadedPkg(res);
      setPackageZipFile(null);
      setNotice(
        __('Stored {{kind}} release {{id}} v{{ver}} in Hub Vault.', {
          kind: res.kind,
          id: res.package_id,
          ver: res.version,
        }),
      );
    });
  };

  const handlePrepareUpdates = () => {
    void runAction('prepare-updates', async () => {
      const candidate = await prepareHubUpdates(expiresDays, csrfToken);
      setPreparedUpdates(candidate);
    });
  };

  const handlePublishUpdates = async (
    rawIndexJson: string,
    signature: UpdatesIndexSignatureV1,
  ) => {
    setBusyAction('publish-updates');
    setError('');
    try {
      const res = await publishHubUpdates(rawIndexJson, signature, csrfToken);
      setPreparedUpdates(null);
      setNotice(
        __('Published signed Updates Feed sequence #{{seq}} ({{gen}}, {{count}} packages).', {
          seq: res.sequence,
          gen: res.generation,
          count: res.package_count,
        }),
      );
      await loadStatus();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : __('Could not publish signed Updates Feed.'));
      throw cause;
    } finally {
      setBusyAction(null);
    }
  };

  const handleRollback = (feed: 'cloud_library' | 'updates') => {
    void runAction(`rollback-${feed}`, async () => {
      const res = await rollbackHubFeed(feed, csrfToken);
      if (res.mode === 'swapped') {
        setNotice(
          __('Rolled back Cloud Library feed to generation {{gen}}.', {
            gen: res.active_generation,
          }),
        );
      } else {
        setPreparedUpdates(res.candidate);
        setNotice(
          __('Loaded previous Updates feed candidate at monotonic sequence #{{seq}}. Sign locally to publish.', {
            seq: res.candidate.sequence,
          }),
        );
      }
    });
  };

  const handleVaultGc = () => {
    void runAction('vault-gc', async () => {
      const report = await gcHubVault(csrfToken);
      setNotice(
        __('Vault cleanup removed {{zips}} unused ZIPs and {{gens}} old generations ({{bytes}} freed).', {
          zips: report.removed_vault_zips,
          gens: report.removed_feed_generations,
          bytes: formatBytes(report.freed_bytes),
        }),
      );
    });
  };

  return (
    <section className="space-y-4" data-testid="hub-publisher-page">
      <AdminPageHeader
        eyebrow={__('Official OpenDash Hub')}
        title={__('Hub Publisher')}
        description={__(
          'Publish Cloud Library templates, upload Theme/Plugin release ZIPs to private Hub Vault, and sign Updates V1 feeds locally via browser WebCrypto Ed25519.',
        )}
        actions={(
          <AdminButton
            variant="secondary"
            size="sm"
            loading={busyAction === 'refresh'}
            onClick={() => {
              void loadStatus();
            }}
          >
            {__('Refresh status')}
          </AdminButton>
        )}
      />

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {loading && !status ? (
        <div className="rounded-xl border border-zinc-200 bg-white p-6 text-sm text-zinc-500">
          {__('Loading Hub Publisher telemetry...')}
        </div>
      ) : status && (
        <>
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            {[
              { key: 'cloud_template', heading: __('Cloud Templates'), count: status.published_counts.cloud_templates },
              { key: 'theme_package', heading: __('Theme Packages'), count: status.published_counts.theme_packages },
              { key: 'plugin_package', heading: __('Plugin Packages'), count: status.published_counts.plugin_packages },
              { key: 'core_release', heading: __('Core Releases'), count: status.published_counts.core_releases },
            ].map((card) => (
              <div
                key={card.key}
                className="flex items-center justify-between rounded-xl border border-zinc-200 bg-white p-4"
              >
                <div>
                  <p className="text-xs font-medium text-zinc-500">{card.heading}</p>
                  <p className="mt-1 text-2xl font-bold text-zinc-950">{card.count}</p>
                </div>
                <AdminButton
                  size="sm"
                  variant="ghost"
                  onClick={() => onNavigateHash(`#/cpt/${card.key}`)}
                >
                  {__('Manage')}
                </AdminButton>
              </div>
            ))}
          </div>

          <div className="grid gap-4 lg:grid-cols-2">
            <div className="rounded-xl border border-zinc-200 bg-white p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-base font-semibold text-zinc-950">
                    {__('Cloud Library V1 Feed')}
                  </h3>
                  <p className="text-xs text-zinc-500">
                    {__('Generation: {{gen}} · Items: {{count}}', {
                      gen: status.cloud_feed.active_generation ?? __('Direct root'),
                      count: status.cloud_feed.item_count,
                    })}
                  </p>
                </div>
                <div className="flex flex-wrap gap-2">
                  <AdminButton
                    size="sm"
                    variant="secondary"
                    loading={busyAction === 'rollback-cloud_library'}
                    disabled={!status.cloud_feed.prev_generation || Boolean(busyAction)}
                    onClick={() => handleRollback('cloud_library')}
                  >
                    {__('Rollback')}
                  </AdminButton>
                  <AdminButton
                    size="sm"
                    variant="primary"
                    loading={busyAction === 'sync-cloud'}
                    disabled={Boolean(busyAction)}
                    data-testid="hub-sync-templates-btn"
                    onClick={handleSyncTemplates}
                  >
                    {__('Sync Cloud Feed')}
                  </AdminButton>
                </div>
              </div>

              {status.template_warnings.length > 0 && (
                <AdminAlert tone="warning">
                  <p className="font-semibold">{__('Template portability warnings')}</p>
                  <ul className="mt-1 list-disc pl-4 text-xs">
                    {status.template_warnings.map((w) => (
                      <li key={w.entry_id}>
                        {__('{{slug}}: {{reason}}', { slug: w.slug, reason: w.message })}
                      </li>
                    ))}
                  </ul>
                </AdminAlert>
              )}

              <div className="border-t border-zinc-100 pt-3 space-y-2">
                <p className="text-xs font-medium text-zinc-700">
                  {__('Import Studio Cloud Template ZIP (saved as Draft)')}
                </p>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <UploadFileButton
                    accept=".zip,application/zip"
                    buttonLabel={__('Choose Cloud ZIP')}
                    selectedFileName={templateZipFile?.name}
                    disabled={Boolean(busyAction)}
                    testId="hub-template-import-input"
                    onChange={(e) => setTemplateZipFile(e.target.files?.[0] ?? null)}
                  />
                  <AdminButton
                    size="sm"
                    variant="secondary"
                    loading={busyAction === 'import-template'}
                    disabled={!templateZipFile || Boolean(busyAction)}
                    data-testid="hub-template-import-btn"
                    onClick={handleImportTemplateZip}
                  >
                    {__('Import Draft')}
                  </AdminButton>
                </div>
                {importedTemplate && (
                  <p className="text-xs text-zinc-600">
                    {__('Imported slug: {{slug}}', { slug: importedTemplate.slug })}{' '}
                    <AdminButton
                      size="sm"
                      variant="ghost"
                      onClick={() => onNavigateHash(`#/cpt/cloud_template/${importedTemplate.entry_id}/edit`)}
                    >
                      {__('Open draft')}
                    </AdminButton>
                  </p>
                )}
              </div>
            </div>

            <div className="rounded-xl border border-zinc-200 bg-white p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="text-base font-semibold text-zinc-950">
                      {__('Official Updates V1 Feed')}
                    </h3>
                    {status.updates_feed.expiry_warning && (
                      <AdminBadge tone="warning">{__('Expiring < 72h')}</AdminBadge>
                    )}
                  </div>
                  <p className="text-xs text-zinc-500">
                    {__('Sequence #{{seq}} · Packages: {{count}} · Expires: {{date}}', {
                      seq: status.updates_feed.sequence ?? 0,
                      count: status.updates_feed.item_count,
                      date: status.updates_feed.expires_at
                        ? formatSiteDate(status.updates_feed.expires_at)
                        : __('Unpublished'),
                    })}
                  </p>
                </div>
                <div className="flex flex-wrap gap-2">
                  <AdminButton
                    size="sm"
                    variant="secondary"
                    loading={busyAction === 'rollback-updates'}
                    disabled={!status.updates_feed.prev_generation || Boolean(busyAction)}
                    onClick={() => handleRollback('updates')}
                  >
                    {__('Prepare Rollback')}
                  </AdminButton>
                  <AdminButton
                    size="sm"
                    variant="primary"
                    loading={busyAction === 'prepare-updates'}
                    disabled={Boolean(busyAction)}
                    data-testid="hub-prepare-updates-btn"
                    onClick={handlePrepareUpdates}
                  >
                    {__('Prepare & Sign Updates')}
                  </AdminButton>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-600">
                <label htmlFor="hub-expires-days">{__('Feed validity window')}</label>
                <select
                  className={ADMIN_TOOLBAR_SELECT_CLASS}
                  id="hub-expires-days"
                  value={expiresDays}
                  onChange={(e) => setExpiresDays(Number(e.target.value))}
                  disabled={Boolean(busyAction)}
                >
                  <option value={7}>{__('7 days')}</option>
                  <option value={14}>{__('14 days')}</option>
                  <option value={30}>{__('30 days')}</option>
                </select>
              </div>

              <div className="border-t border-zinc-100 pt-3 space-y-2">
                <p className="text-xs font-medium text-zinc-700">
                  {__('Upload Theme / Plugin Release ZIP to Hub Vault')}
                </p>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <select
                      className={ADMIN_TOOLBAR_SELECT_CLASS}
                      aria-label={__('Package kind')}
                      value={packageKind}
                      onChange={(e) => setPackageKind(e.target.value as 'auto' | OfficialPackageKind)}
                      disabled={Boolean(busyAction)}
                    >
                      <option value="auto">{__('Auto-detect')}</option>
                      <option value="theme">{__('Theme (.zip)')}</option>
                      <option value="plugin">{__('Plugin (v4 .zip)')}</option>
                    </select>
                    <UploadFileButton
                      accept=".zip,application/zip"
                      buttonLabel={__('Choose Release ZIP')}
                      selectedFileName={packageZipFile?.name}
                      disabled={Boolean(busyAction)}
                      testId="hub-package-upload-input"
                      onChange={(e) => setPackageZipFile(e.target.files?.[0] ?? null)}
                    />
                  </div>
                  <AdminButton
                    size="sm"
                    variant="secondary"
                    loading={busyAction === 'upload-pkg'}
                    disabled={!packageZipFile || Boolean(busyAction)}
                    data-testid="hub-package-upload-btn"
                    onClick={handleUploadPackageZip}
                  >
                    {__('Upload & Validate')}
                  </AdminButton>
                </div>
                {uploadedPkg && (
                  <p className="font-mono text-[11px] text-zinc-600">
                    {__('{{id}} v{{version}} · sha256: {{sha}}…', {
                      id: uploadedPkg.package_id,
                      version: uploadedPkg.version,
                      sha: uploadedPkg.zip_sha256.slice(0, 12),
                    })}
                  </p>
                )}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-100 pt-3 text-xs text-zinc-600">
                <span>
                  {__('Vault: {{count}} ZIPs ({{size}}) · Unreferenced: {{orphan}}', {
                    count: status.vault_zip_count,
                    size: formatBytes(status.vault_total_bytes),
                    orphan: status.unreferenced_vault_zips,
                  })}
                </span>
                <AdminButton
                  size="sm"
                  variant="ghost"
                  loading={busyAction === 'vault-gc'}
                  disabled={Boolean(busyAction)}
                  data-testid="hub-vault-gc-btn"
                  onClick={handleVaultGc}
                >
                  {__('Clean up unused ZIPs')}
                </AdminButton>
              </div>
            </div>
          </div>
        </>
      )}

      <UpdatesSignModal
        prepared={preparedUpdates}
        busy={busyAction === 'publish-updates'}
        onClose={() => setPreparedUpdates(null)}
        onPublish={handlePublishUpdates}
      />
    </section>
  );
};
