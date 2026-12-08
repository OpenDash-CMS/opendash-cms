import React, { useCallback, useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import {
  createExternalDigitalFile,
  deleteDigitalFile,
  listProductDigitalFiles,
  uploadProductDigitalFile,
  type DigitalFileDto,
} from '../../api/commercePhase2.ts';

interface ProductDigitalDownloadsSectionProps {
  entryId: number | null;
  csrfToken: string | null;
  disabled: boolean;
  requiresShipping?: boolean;
  onApiError: (error: unknown, fallback: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const ProductDigitalDownloadsSection: React.FC<ProductDigitalDownloadsSectionProps> = ({
  entryId,
  csrfToken,
  disabled,
  requiresShipping = true,
  onApiError,
}) => {
  const [files, setFiles] = useState<DigitalFileDto[]>([]);
  const [totalBlobBytes, setTotalBlobBytes] = useState(0);
  const [maxBlobBytes, setMaxBlobBytes] = useState(256 * 1024 * 1024);
  const [busy, setBusy] = useState(false);
  const [maxDownloads, setMaxDownloads] = useState('5');
  const [expiresDays, setExpiresDays] = useState('30');
  const [extTitle, setExtTitle] = useState('');
  const [extUrl, setExtUrl] = useState('');
  const [lastFileName, setLastFileName] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!entryId) return;
    try {
      const res = await listProductDigitalFiles(entryId);
      setFiles(res.items);
      setTotalBlobBytes(res.total_blob_bytes);
      setMaxBlobBytes(res.max_site_blob_bytes);
    } catch (err) {
      onApiError(err, __("Could not load digital files."));
    }
  }, [entryId, onApiError]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file || !entryId || !csrfToken || busy) return;
    setLastFileName(file.name);
    setBusy(true);
    try {
      const md = maxDownloads.trim() ? Number(maxDownloads) : null;
      const ed = expiresDays.trim() ? Number(expiresDays) : null;
      await uploadProductDigitalFile(
        entryId,
        file,
        { title: file.name, max_downloads: md, expires_days: ed },
        csrfToken,
      );
      await load();
    } catch (err) {
      onApiError(err, __("Could not upload digital file."));
    } finally {
      setBusy(false);
    }
  };

  const handleAddExternal = async () => {
    if (!entryId || !csrfToken || busy || !extTitle.trim() || !extUrl.trim()) return;
    setBusy(true);
    try {
      const md = maxDownloads.trim() ? Number(maxDownloads) : null;
      const ed = expiresDays.trim() ? Number(expiresDays) : null;
      await createExternalDigitalFile(
        entryId,
        { title: extTitle.trim(), external_url: extUrl.trim(), max_downloads: md, expires_days: ed },
        csrfToken,
      );
      setExtTitle('');
      setExtUrl('');
      await load();
    } catch (err) {
      onApiError(err, __("Could not save external digital file link."));
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (fileId: number) => {
    if (!csrfToken || busy) return;
    setBusy(true);
    try {
      await deleteDigitalFile(fileId, csrfToken);
      await load();
    } catch (err) {
      onApiError(err, __("Could not delete digital file."));
    } finally {
      setBusy(false);
    }
  };

  const quotaText = `${formatBytes(totalBlobBytes)} / ${formatBytes(maxBlobBytes)}`;

  return (
    <div className="border-t border-zinc-200 pt-4 space-y-3" data-testid="product-digital-downloads">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h4 className="text-xs font-semibold text-zinc-800">{__("Digital Downloads")}</h4>
          <p className="text-xs text-zinc-500">{__("Attach downloadable files (max 8 MiB) or verified HTTPS delivery links.")}</p>
        </div>
        {(!requiresShipping || files.length > 0) && <AdminBadge tone="neutral">{quotaText}</AdminBadge>}
      </div>

      {!entryId ? (
        <AdminAlert tone="info">
          {__("Save this product as a draft first before uploading or attaching digital download files.")}
        </AdminAlert>
      ) : (
        <>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Max downloads")}</span>
              <input
                type="number"
                min={1}
                max={1000}
                disabled={disabled || busy}
                value={maxDownloads}
                onChange={e => setMaxDownloads(e.target.value)}
                className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Expires after (days)")}</span>
              <input
                type="number"
                min={1}
                max={3650}
                disabled={disabled || busy}
                value={expiresDays}
                onChange={e => setExpiresDays(e.target.value)}
                className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none"
              />
            </label>
            <div className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Upload binary file (max 8 MiB)")}</span>
              <UploadFileButton
                buttonLabel={__("Choose file")}
                selectedFileName={lastFileName}
                emptyLabel={__("No file selected")}
                testId="digital-file-upload-input"
                disabled={disabled || busy || !csrfToken}
                onChange={e => void handleUpload(e)}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-12">
            <input
              type="text"
              disabled={disabled || busy}
              value={extTitle}
              onChange={e => setExtTitle(e.target.value)}
              placeholder={__("External asset title")}
              aria-label={__("External asset title")}
              data-testid="digital-external-title"
              className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus:border-od-accent focus:outline-none sm:col-span-4"
            />
            <input
              type="url"
              disabled={disabled || busy}
              value={extUrl}
              onChange={e => setExtUrl(e.target.value)}
              placeholder={__("https://cdn.example.com/package.zip")}
              aria-label={__("External HTTPS download URL")}
              data-testid="digital-external-url"
              className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus:border-od-accent focus:outline-none sm:col-span-6"
            />
            <AdminButton
              variant="secondary"
              size="sm"
              loading={busy}
              disabled={disabled || !csrfToken || !extTitle.trim() || !extUrl.trim()}
              onClick={() => void handleAddExternal()}
              data-testid="digital-external-add-btn"
              className="sm:col-span-2"
            >
              {__("Add link")}
            </AdminButton>
          </div>

          {files.length > 0 && (
            <div className="divide-y divide-zinc-100 rounded-lg border border-zinc-200">
              {files.map(f => {
                const fileTitleText = f.title;
                const kindLabel = f.delivery_kind === 'inline_blob' ? __("Stored file") : __("External HTTPS");
                const sizeText = f.delivery_kind === 'inline_blob' ? formatBytes(f.byte_size) : (f.external_url ?? '');
                return (
                  <div key={f.id} className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="font-semibold text-zinc-900">{fileTitleText}</span>
                        <AdminBadge tone="neutral">{kindLabel}</AdminBadge>
                      </div>
                      <div className="truncate text-zinc-500">{f.filename} · {sizeText}</div>
                    </div>
                    <AdminButton
                      variant="danger"
                      size="sm"
                      disabled={disabled || busy || !csrfToken}
                      onClick={() => void handleDelete(f.id)}
                    >
                      {__("Remove")}
                    </AdminButton>
                  </div>
                );
              })}
            </div>
          )}
        </>
      )}
    </div>
  );
};
