import React, { useMemo, useState } from 'react';
import type {
  HubPreparedUpdatesResponse,
  UpdatesIndexSignatureV1,
} from '../../api/hub.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminTabPanel,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import {
  isWebCryptoEd25519Available,
  signUpdatesIndexWithPkcs8File,
} from './ed25519BrowserSign.ts';

interface ParsedUpdatesDiff {
  sequence: number;
  coreVersion: string;
  securityAdvisory: boolean;
  expiresAt: string;
  packages: Array<{
    kind: string;
    package_id: string;
    version: string;
    zip_size_bytes: number;
    security_advisory?: boolean;
  }>;
}

interface UpdatesSignModalProps {
  prepared: HubPreparedUpdatesResponse | null;
  busy: boolean;
  onClose: () => void;
  onPublish: (rawIndexJson: string, signature: UpdatesIndexSignatureV1) => Promise<void>;
}

function parsePreparedPreview(rawJson: string): ParsedUpdatesDiff | null {
  try {
    const obj = JSON.parse(rawJson) as Record<string, unknown>;
    const core = (obj.core ?? {}) as Record<string, unknown>;
    const pkgs = Array.isArray(obj.packages) ? obj.packages : [];
    return {
      sequence: typeof obj.sequence === 'number' ? obj.sequence : 0,
      coreVersion: typeof core.latest_version === 'string' ? core.latest_version : '',
      securityAdvisory: Boolean(core.security_advisory),
      expiresAt: typeof obj.expires_at === 'string' ? obj.expires_at : '',
      packages: pkgs
        .filter((p): p is Record<string, unknown> => Boolean(p && typeof p === 'object'))
        .map((p) => ({
          kind: String(p.kind ?? ''),
          package_id: String(p.package_id ?? ''),
          version: String(p.version ?? ''),
          zip_size_bytes: Number(p.zip_size_bytes ?? 0),
          security_advisory: Boolean(p.security_advisory),
        })),
    };
  } catch {
    return null;
  }
}

export const UpdatesSignModal: React.FC<UpdatesSignModalProps> = ({
  prepared,
  busy,
  onClose,
  onPublish,
}) => {
  const { __ } = useI18n();
  const webCryptoSupported = isWebCryptoEd25519Available();
  const [activeTab, setActiveTab] = useState<'browser' | 'offline'>(
    webCryptoSupported ? 'browser' : 'offline',
  );
  const [keyId, setKeyId] = useState('opendash-2026-primary');
  const [pk8File, setPk8File] = useState<File | null>(null);
  const [offlineSigJson, setOfflineSigJson] = useState('');
  const [localBusy, setLocalBusy] = useState(false);
  const [signError, setSignError] = useState('');

  const preview = useMemo(
    () => (prepared ? parsePreparedPreview(prepared.raw_index_json) : null),
    [prepared],
  );

  if (!prepared) return null;

  const isWorking = busy || localBusy;

  const handleBrowserSignAndPublish = async () => {
    if (!pk8File) {
      setSignError(__('Select your local ed25519.pk8 private key file first.'));
      return;
    }
    setLocalBusy(true);
    setSignError('');
    try {
      const signature = await signUpdatesIndexWithPkcs8File(
        pk8File,
        prepared.raw_index_json,
        keyId,
      );
      await onPublish(prepared.raw_index_json, signature);
    } catch (cause) {
      if (cause instanceof Error && cause.name === 'NotSupportedError') {
        setActiveTab('offline');
        setSignError(
          __('WebCrypto Ed25519 is unsupported in this browser context. Switched to Offline Signature JSON.'),
        );
      } else {
        setSignError(cause instanceof Error ? cause.message : __('Failed to sign index JSON.'));
      }
    } finally {
      setLocalBusy(false);
    }
  };

  const handleOfflinePublish = async () => {
    setLocalBusy(true);
    setSignError('');
    try {
      const parsed = JSON.parse(offlineSigJson) as UpdatesIndexSignatureV1;
      await onPublish(prepared.raw_index_json, parsed);
    } catch (cause) {
      setSignError(
        cause instanceof Error ? cause.message : __('Invalid signature JSON payload.'),
      );
    } finally {
      setLocalBusy(false);
    }
  };

  const handleDownloadIndex = () => {
    const blob = new Blob([prepared.raw_index_json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `updates-index-seq-${prepared.sequence}.json`;
    link.click();
    URL.revokeObjectURL(url);
  };

  return (
    <ModalDialog
      title={__('Sign & Publish Updates Feed')}
      testId="hub-updates-sign-modal"
      busy={isWorking}
      onClose={onClose}
      maxWidthClass="w-[min(54rem,calc(100vw-2rem))]"
    >
      <ModalDialogHeader
        title={__('Sign & Publish Updates Feed')}
        busy={isWorking}
        onClose={onClose}
      />

      <div className="space-y-4 text-sm text-zinc-700">
        {signError && <AdminAlert tone="error">{signError}</AdminAlert>}

        {prepared.skipped_packages.length > 0 && (
          <AdminAlert tone="warning">
            <p className="font-semibold">{__('Skipped unpublished or missing vault packages')}</p>
            <ul className="mt-1 list-disc pl-4 text-xs">
              {prepared.skipped_packages.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </AdminAlert>
        )}

        <div className="rounded-lg border border-zinc-200 bg-zinc-50/70 p-3.5 space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            <AdminBadge tone="neutral">
              {__('Sequence #{{seq}}', { seq: preview?.sequence ?? prepared.sequence })}
            </AdminBadge>
            <AdminBadge tone={preview?.securityAdvisory ? 'danger' : 'success'}>
              {__('Core {{version}}', { version: preview?.coreVersion || prepared.core_version })}
            </AdminBadge>
            <span className="text-xs text-zinc-500">
              {__('Expires: {{date}}', { date: formatSiteDate(prepared.expires_at) })}
            </span>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead>
                <tr className="border-b border-zinc-200 text-zinc-500">
                  <th className="py-1.5 pr-3 font-medium">{__('Kind')}</th>
                  <th className="py-1.5 pr-3 font-medium">{__('Package ID')}</th>
                  <th className="py-1.5 pr-3 font-medium">{__('Version')}</th>
                  <th className="py-1.5 font-medium">{__('Size')}</th>
                </tr>
              </thead>
              <tbody>
                {(preview?.packages ?? []).length === 0 ? (
                  <tr>
                    <td colSpan={4} className="py-2 text-zinc-500">
                      {__('No packages in this release index.')}
                    </td>
                  </tr>
                ) : (
                  (preview?.packages ?? []).map((pkg) => (
                    <tr key={`${pkg.kind}:${pkg.package_id}`} className="border-b border-zinc-100">
                      <td className="py-1.5 pr-3 uppercase text-zinc-600">{pkg.kind}</td>
                      <td className="py-1.5 pr-3 font-mono text-zinc-900">{pkg.package_id}</td>
                      <td className="py-1.5 pr-3 font-mono text-zinc-800">{pkg.version}</td>
                      <td className="py-1.5 text-zinc-600">
                        {__('{{kb}} KB', { kb: Math.max(1, Math.round(pkg.zip_size_bytes / 1024)) })}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        <AdminTabs
          ariaLabel={__('Updates signing mode')}
          activeId={activeTab}
          onChange={setActiveTab}
          testId="hub-signing-tabs"
          tabs={[
            {
              id: 'browser',
              label: __('Browser Ed25519 Key (.pk8)'),
              disabled: !webCryptoSupported,
            },
            {
              id: 'offline',
              label: __('Offline Signature JSON (.sig)'),
            },
          ]}
        />

        <AdminTabPanel active={activeTab === 'browser'} className="space-y-3 pt-1">
          <p className="text-xs text-zinc-600">
            {__('Your ed25519.pk8 private key never leaves your browser. WebCrypto signs the exact feed JSON locally.')}
          </p>
          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label htmlFor="hub-key-id" className="mb-1 block text-xs font-medium text-zinc-700">
                {__('Signing Key ID')}
              </label>
              <input
                id="hub-key-id"
                data-testid="hub-key-id-input"
                type="text"
                value={keyId}
                onChange={(e) => setKeyId(e.target.value)}
                disabled={isWorking}
                className={ADMIN_CONTROL_CLASS}
              />
            </div>
            <div>
              <span className="mb-1 block text-xs font-medium text-zinc-700">
                {__('PKCS#8 Private Key (.pk8)')}
              </span>
              <UploadFileButton
                accept=".pk8,application/pkcs8,application/octet-stream"
                buttonLabel={__('Select ed25519.pk8')}
                selectedFileName={pk8File?.name}
                disabled={isWorking}
                testId="hub-pk8-file-input"
                onChange={(e) => setPk8File(e.target.files?.[0] ?? null)}
              />
            </div>
          </div>
          <div className="flex flex-wrap justify-end gap-2 pt-2">
            <AdminButton variant="secondary" disabled={isWorking} onClick={onClose}>
              {__('Cancel')}
            </AdminButton>
            <AdminButton
              variant="primary"
              loading={isWorking}
              disabled={!pk8File || !keyId.trim()}
              data-testid="hub-sign-publish-btn"
              onClick={() => {
                void handleBrowserSignAndPublish();
              }}
            >
              {__('Sign Locally & Publish')}
            </AdminButton>
          </div>
        </AdminTabPanel>

        <AdminTabPanel active={activeTab === 'offline'} className="space-y-3 pt-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-xs text-zinc-600">
              {__('Download index JSON, sign offline, then paste the index.json.sig payload below.')}
            </p>
            <AdminButton variant="secondary" size="sm" onClick={handleDownloadIndex}>
              {__('Download index.json')}
            </AdminButton>
          </div>
          <textarea
            className="w-full rounded-md border border-zinc-300 bg-white p-2.5 font-mono text-xs text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none"
            rows={5}
            value={offlineSigJson}
            onChange={(e) => setOfflineSigJson(e.target.value)}
            placeholder={__('Paste UpdatesIndexSignatureV1 JSON here')}
            disabled={isWorking}
            data-testid="hub-offline-sig-textarea"
          />
          <div className="flex flex-wrap justify-end gap-2 pt-2">
            <AdminButton variant="secondary" disabled={isWorking} onClick={onClose}>
              {__('Cancel')}
            </AdminButton>
            <AdminButton
              variant="primary"
              loading={isWorking}
              disabled={!offlineSigJson.trim()}
              data-testid="hub-offline-publish-btn"
              onClick={() => {
                void handleOfflinePublish();
              }}
            >
              {__('Verify & Publish Feed')}
            </AdminButton>
          </div>
        </AdminTabPanel>
      </div>
    </ModalDialog>
  );
};
