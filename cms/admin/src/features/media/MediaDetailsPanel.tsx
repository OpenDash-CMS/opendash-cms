import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import {
  deleteMedia, updateMediaMetadata,
  formatMediaIfMatch,
  getMedia,
  MediaDeleteConflictError,
  mediaOriginalUrl,
  replaceMedia,
  type MediaAsset,
  type MediaAssetDetails,
  type MediaPinSummary,
} from '../../api/media.ts';
import { useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import { MediaUploadValidationError, validateReplaceMediaFile } from './library/fileValidation.ts';
import { formatMediaBytes, formatMediaDate } from './library/format.ts';

export interface MediaDetailsPanelProps {
  selected: MediaAsset;
  user: AuthUser | null;
  csrfToken: string | null;
  busy: boolean;
  onReplaced: (updated: MediaAssetDetails) => void;
  onDeleted: (notice: string) => void;
  onRefreshRequested: () => void;
  onApiError: (error: unknown, fallback: string) => void;
  onStateChange?: (state: { dirty: boolean; busy: boolean }) => void;
  onNavigate?: (hash: string) => void;
}

export const MediaDetailsPanel: React.FC<MediaDetailsPanelProps> = ({
  selected,
  user,
  csrfToken,
  busy,
  onReplaced,
  onDeleted,
  onRefreshRequested,
  onApiError,
  onStateChange,
  onNavigate,
}) => {
  const { __ } = useI18n();
  const [details, setDetails] = useState<MediaAssetDetails | null>(null);
  const [loadingDetails, setLoadingDetails] = useState(true);
  const [detailsError, setDetailsError] = useState('');
  const [title, setTitle] = useState(selected.title);
  const [alt, setAlt] = useState(selected.alt_text);
  const [metadataBusy, setMetadataBusy] = useState(false);
  const [metadataNotice, setMetadataNotice] = useState('');
  const [metadataNoticeIsError, setMetadataNoticeIsError] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const [replaceError, setReplaceError] = useState('');
  const [deleting, setDeleting] = useState(false);
  const [deleteDiagnostics, setDeleteDiagnostics] = useState<{
    message: string;
    pins: MediaPinSummary | null;
  } | null>(null);
  const replaceInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    let active = true;
    setLoadingDetails(true);
    setDetailsError('');
    setReplaceError('');
    setDeleteDiagnostics(null);
    getMedia(selected.id)
      .then(loaded => {
        if (active) { setDetails(loaded); setTitle(loaded.title); setAlt(loaded.alt_text); setMetadataNotice(''); setMetadataNoticeIsError(false); }
      })
      .catch(cause => {
        if (!active) return;
        setDetailsError(cause instanceof Error ? cause.message : __("Could not load media details."));
        onApiError(cause, __("Could not load media details."));
      })
      .finally(() => {
        if (active) setLoadingDetails(false);
      });
    return () => { active = false; };
  }, [selected.id, selected.generation, selected.version]);

  const active = details && details.id === selected.id ? details : selected;
  const isAdmin = user?.role === 'admin' && Boolean(csrfToken);
  const originalHref = mediaOriginalUrl(active.id, active.version);
  const currentEtag = details && details.id === selected.id
    ? details.etag
    : formatMediaIfMatch(active.generation, active.version);
  const operationBusy = busy || replacing || deleting || metadataBusy;
  const actionDisabled = operationBusy || loadingDetails;
  useEffect(() => {
    onStateChange?.({
      dirty: title !== active.title || alt !== active.alt_text,
      busy: operationBusy,
    });
  }, [active.title, active.alt_text, title, alt, operationBusy, onStateChange]);

  const handleReplaceSelect = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = '';
    if (!file || !csrfToken || !isAdmin || actionDisabled) return;

    setReplacing(true);
    setReplaceError('');
    setDeleteDiagnostics(null);
    try {
      await validateReplaceMediaFile(file, active.kind);
      const uploadFile = active.kind === 'video' && file.type !== 'video/mp4'
        ? new File([file], file.name, { type: 'video/mp4', lastModified: file.lastModified })
        : file;
      const updated = await replaceMedia(
        active.id,
        uploadFile,
        { generation: active.generation, version: active.version, etag: currentEtag },
        csrfToken,
      );
      setDetails(updated);
      onReplaced(updated);
    } catch (cause) {
      if (cause instanceof MediaUploadValidationError) {
        setReplaceError(cause.message);
      } else if (cause instanceof ApiClientError && cause.status === 409 && cause.message.toLowerCase().includes('readers_active')) {
        setReplaceError(__("This file is currently open or streaming. Wait a moment and try replacing it again."));
      } else if (cause instanceof ApiClientError && cause.status === 412) {
        setReplaceError(__("Media version changed concurrently (ETag mismatch). Latest details have been reloaded."));
        try {
          const fresh = await getMedia(active.id);
          setDetails(fresh);
        } catch {
          // Best-effort refresh after 412.
        }
        onRefreshRequested();
      } else if (cause instanceof ApiClientError && cause.status === 422) {
        setReplaceError(__("Cannot replace across media kinds: images must be JPEG/PNG/WebP and videos must be MP4."));
      } else {
        setReplaceError(cause instanceof Error ? cause.message : __("Could not replace the media file."));
        onApiError(cause, __("Could not replace the media file."));
      }
    } finally {
      setReplacing(false);
    }
  };

  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);

  const handleDelete = async () => {
    if (!csrfToken || !isAdmin || actionDisabled) return;
    setConfirmDeleteOpen(false);
    setDeleting(true);
    setDeleteDiagnostics(null);
    setReplaceError('');
    try {
      const job = await deleteMedia(active.id, active.generation, active.version, csrfToken);
      const notice = job.phase === 'finalized'
        ? __("Moved media to quarantine ({{value1}}…).", { value1: job.job_id.slice(0, 8) })
        : __("Deletion is pending ({{value1}}, job {{value2}}…).", { value1: job.phase, value2: job.job_id.slice(0, 8) });
      onDeleted(notice);
    } catch (cause) {
      if (cause instanceof MediaDeleteConflictError) {
        setDeleteDiagnostics({ message: cause.message, pins: cause.pins });
      } else {
        setDeleteDiagnostics({
          message: cause instanceof Error ? cause.message : __("Could not delete media."),
          pins: null,
        });
        onApiError(cause, __("Could not delete media."));
      }
    } finally {
      setDeleting(false);
    }
  };

  const fieldClass =
    'w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 ' +
    'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent disabled:bg-zinc-50 disabled:opacity-60';

  return (
    <div className="space-y-4">
      <div className="od-media-original">
        {active.kind === 'video' ? (
          <video
            key={`${active.id}-v${active.version}`}
            src={originalHref}
            controls
            preload="metadata"
            playsInline
            style={{ width: '100%', maxHeight: 260 }}
          />
        ) : (
          <img
            key={`${active.id}-v${active.version}`}
            src={originalHref}
            alt={__("Preview image {{value1}}", { value1: active.filename })}
          />
        )}
      </div>
      <div className="space-y-3">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Title')}</span>
          <input className={`${fieldClass} h-9`} value={title} maxLength={200} disabled={actionDisabled} onChange={event => setTitle(event.target.value)} />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Alt text')}</span>
          <textarea className={`${fieldClass} min-h-20 resize-y py-2`} value={alt} maxLength={300} disabled={actionDisabled} onChange={event => setAlt(event.target.value)} />
        </label>
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton variant="primary" size="sm" loading={metadataBusy} disabled={!csrfToken || actionDisabled || loadingDetails} onClick={async () => {
            if (!csrfToken) return; setMetadataBusy(true); setMetadataNotice(''); setMetadataNoticeIsError(false);
            try {
              const updated = await updateMediaMetadata(active, title, alt, csrfToken);
              setDetails(previous => previous ? { ...previous, ...updated } : previous);
              setMetadataNotice(__('Saved media metadata.'));
              setMetadataNoticeIsError(false);
              onRefreshRequested();
            } catch (cause) {
              setMetadataNoticeIsError(true);
              if (cause instanceof ApiClientError && cause.status === 412) {
                try {
                  const fresh = await getMedia(active.id);
                  setDetails(fresh);
                  setMetadataNotice(__('Metadata changed. Your draft is retained; review it before saving again.'));
                } catch (reloadError) {
                  onApiError(reloadError, __('Could not load media details.'));
                }
              } else {
                setMetadataNotice(cause instanceof Error ? cause.message : __('Could not save metadata.'));
                onApiError(cause, __('Could not save metadata.'));
              }
            } finally {
              setMetadataBusy(false);
            }
          }}>
            {__('Save metadata')}
          </AdminButton>
          <AdminButton variant="secondary" size="sm" onClick={() => {
            void navigator.clipboard.writeText(`${location.origin}/media/${active.id}/file`)
              .then(() => { setMetadataNotice(__('URL copied.')); setMetadataNoticeIsError(false); })
              .catch(() => { setMetadataNotice(__('Could not copy URL.')); setMetadataNoticeIsError(true); });
          }}>
            {__('Copy URL')}
          </AdminButton>
        </div>
        {metadataNotice && (
          <AdminAlert tone={metadataNoticeIsError ? 'error' : 'success'} role="status" className="px-3 py-2 text-xs">
            {metadataNotice}
          </AdminAlert>
        )}
      </div>
      {details && details.pins?.length > 0 && (
        <section className="space-y-1.5 rounded-lg border border-zinc-200 bg-zinc-50/70 p-3">
          <h4 className="m-0 text-xs font-semibold text-zinc-700">{__('Used in')}</h4>
          <ul className="m-0 list-none space-y-1 p-0 text-xs">
            {details.pins.map((pin, index) => (
              <li key={`${pin.source_kind}:${pin.entity_id}:${index}`} className="flex flex-wrap items-center justify-between gap-2">
                <a href={pin.admin_hash} aria-disabled={actionDisabled}
                  className="font-medium text-od-accent hover:underline"
                  onClick={event => {
                    if (actionDisabled || onNavigate) event.preventDefault();
                    if (!actionDisabled) onNavigate?.(pin.admin_hash);
                  }}>{pin.label || pin.entity_id}</a>
                <AdminBadge tone="neutral">{pin.source_kind}</AdminBadge>
              </li>
            ))}
          </ul>
        </section>
      )}
      <details className="rounded-lg border border-zinc-200 bg-white px-3 py-2">
        <summary className="cursor-pointer py-1 text-xs font-semibold text-zinc-800">{__('Technical details')}</summary>
        <dl>
          <dt>{__("Filename")}</dt><dd className="od-media-break">{active.filename}</dd>
          <dt>{__("Format")}</dt><dd>{active.extension.toUpperCase()} · {active.mime_type}</dd>
          <dt>{__("Dimensions")}</dt><dd>{active.width} × {active.height} px</dd>
          <dt>{__("File size")}</dt><dd>{formatMediaBytes(active.byte_size)}</dd>
          {active.kind !== 'video' && (
            <>
              <dt>{__("Thumbnail")}</dt><dd>{active.thumb_width ?? '-'} × {active.thumb_height ?? '-'} px</dd>
            </>
          )}
          <dt>{__("Version")}</dt><dd>{__("v{{value1}} · generation {{value2}}", { value1: active.version, value2: active.generation })}</dd>
          <dt>{__("ETag")}</dt><dd className="od-media-break"><code className="od-media-code">{currentEtag}</code></dd>
          <dt>{__("Uploaded")}</dt><dd>{formatMediaDate(active.created_at)}</dd>
          {active.updated_at && (
            <>
              <dt>{__("Updated")}</dt><dd>{formatMediaDate(active.updated_at)}</dd>
            </>
          )}
        </dl>
      </details>
      <a href={originalHref} target="_blank" rel="noopener noreferrer" className="inline-flex items-center text-xs font-medium text-od-accent hover:underline">
        {__("Open original file in a new tab")}
      </a>

      {active.kind === 'image' && (
        <details className="rounded-lg border border-zinc-200 bg-white px-3 py-2">
          <summary className="flex cursor-pointer items-center justify-between gap-2 py-1 text-xs font-semibold text-zinc-800">
            <span>{__("Responsive variants")}</span>
            <AdminBadge tone={active.variants_ready_version >= active.version ? 'success' : 'warning'}>
              {active.variants_ready_version >= active.version
                ? __("Ready (v{{value1}})", { value1: active.version })
                : __("Pending generation")}
            </AdminBadge>
          </summary>
          {loadingDetails && !details && <p className="mt-2 text-xs text-zinc-500">{__("Loading variant details…")}</p>}
          {detailsError && <AdminAlert tone="error" role="alert" className="mt-2 px-3 py-2 text-xs">{detailsError}</AdminAlert>}
          {details && details.variants.length > 0 && (
            <ul className="od-media-variants-list">
              {details.variants.map(variant => (
                <li key={`${variant.spec}-${variant.format}`} className="od-media-variant-row">
                  <span>
                    <strong>{variant.spec}</strong> · {variant.format.toUpperCase()}
                    <small> · {variant.width}×{variant.height} · {formatMediaBytes(variant.byte_size)}</small>
                  </span>
                  <a href={variant.url} target="_blank" rel="noopener noreferrer">{__("Open")}</a>
                </li>
              ))}
            </ul>
          )}
          {details && details.variants.length === 0 && (
            <p className="mt-2 text-xs text-zinc-500">{__("No responsive variants stored (fits base size limit).")}</p>
          )}
          {details && (details.webp_srcset || details.fallback_srcset) && (
            <details className="od-media-srcset-details">
              <summary>{__("View srcset markup")}</summary>
              {details.webp_srcset && (
                <div className="od-media-srcset-block">
                  <span>{__("WebP srcset")}</span>
                  <code className="od-media-code od-media-break">{details.webp_srcset}</code>
                </div>
              )}
              {details.fallback_srcset && (
                <div className="od-media-srcset-block">
                  <span>{__("Fallback srcset")}</span>
                  <code className="od-media-code od-media-break">{details.fallback_srcset}</code>
                </div>
              )}
            </details>
          )}
        </details>
      )}

      {isAdmin && (
        <div className="space-y-2.5 border-t border-zinc-200 pt-3">
          <div className="flex flex-wrap gap-2">
            <AdminButton
              variant="secondary"
              size="sm"
              loading={replacing}
              disabled={actionDisabled}
              onClick={() => replaceInputRef.current?.click()}
            >
              {replacing ? __("Replacing…") : __("Replace file")}
            </AdminButton>
            <input
              ref={replaceInputRef}
              className="od-media-upload-file"
              type="file"
              accept={active.kind === 'video' ? 'video/mp4,.mp4' : 'image/jpeg,image/png,image/webp,.jpg,.jpeg,.png,.webp'}
              onChange={handleReplaceSelect}
              disabled={actionDisabled}
              aria-label={__("Choose replacement file (keeps current media ID)")}
              tabIndex={-1}
            />
            <AdminButton
              variant="danger"
              size="sm"
              loading={deleting}
              disabled={actionDisabled}
              onClick={() => setConfirmDeleteOpen(true)}
            >
              {deleting ? __("Deleting…") : __("Delete media (quarantine)")}
            </AdminButton>
          </div>
          <ConfirmDialog
            open={confirmDeleteOpen}
            title={__("Move media to quarantine?")}
            description={__("Move “{{filename}}” to quarantine? Files still referenced by published content or settings will be blocked automatically.", { filename: active.filename })}
            confirmLabel={deleting ? __("Deleting…") : __("Move to quarantine")}
            busy={deleting}
            testId="confirm-delete-media-dialog"
            onCancel={() => setConfirmDeleteOpen(false)}
            onConfirm={() => void handleDelete()}
          />
          <p className="m-0 text-xs text-zinc-500">{__("Replacing keeps the existing media ID and bumps its version query token.")}</p>
          {replaceError && <AdminAlert tone="error" role="alert" className="px-3 py-2 text-xs">{replaceError}</AdminAlert>}
          {deleteDiagnostics && (
            <AdminAlert tone="error" role="alert" className="px-3 py-2 text-xs">
              <p className="m-0 font-medium">{deleteDiagnostics.message}</p>
              {deleteDiagnostics.pins && deleteDiagnostics.pins.pins.length > 0 && (
                <ul className="mt-1.5 list-disc space-y-0.5 pl-5">
                  {deleteDiagnostics.pins.pins.map((pin, idx) => (
                    <li key={`${pin.source_kind}-${pin.entity_id}-${idx}`}>
                      {pin.source_kind}: {pin.entity_id}
                    </li>
                  ))}
                </ul>
              )}
            </AdminAlert>
          )}
        </div>
      )}
      <p className="m-0 text-xs text-zinc-500">{__("The original file requires a signed-in session. Draft media has no public URL.")}</p>
    </div>
  );
};
