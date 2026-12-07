import { ApiClientError } from '../../api/client.ts';
import { useI18n } from '../../i18n/index.tsx';
import React, { useEffect, useRef, useState } from 'react';
import type { AuthUser } from '../../types.ts';
import {
  searchMedia, bulkDeleteMedia,
  uploadMedia,
  uploadVideo,
} from '../../api/media.ts';
import type { MediaAsset, MediaAssetDetails, MediaKind } from '../../api/media.ts';
import { MediaDetailsDrawer } from './MediaDetailsDrawer.tsx';
import { MediaLibraryToolbar, MediaLibraryMoreActions } from './MediaLibraryToolbar.tsx';
import { MediaLibraryGrid } from './MediaLibraryGrid.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { captureMediaSelection, reconcileMediaSelection, mediaDeleteFailures, type MediaDeleteFailure } from './library/bulkSelection.ts';
import { MediaUploadValidationError, validateImageUpload, validateVideoUpload } from './library/fileValidation.ts';
import './media-library.css';

export interface MediaLibraryPageProps {
  user: AuthUser | null;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  uploadHint?: boolean;
}

const PAGE_SIZE = 36;

export const MediaLibraryPage: React.FC<MediaLibraryPageProps> = ({ user, csrfToken, onApiError }) => {
  const { __ } = useI18n();
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [offset, setOffset] = useState(0);
  const [kindFilter, setKindFilter] = useState<'all' | MediaKind>('all');
  const [refreshVersion, setRefreshVersion] = useState(0);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState('newest');
  const [total, setTotal] = useState(0);
  const [checked, setChecked] = useState<string[]>([]);
  const [uploadOpen, setUploadOpen] = useState(false);
  const [confirmItems, setConfirmItems] = useState<MediaAsset[] | null>(null);
  const [deleting, setDeleting] = useState(false);
  const deleteLock = useRef(false);
  const [deleteFailures, setDeleteFailures] = useState<MediaDeleteFailure[]>([]);
  useEffect(() => { const timer = window.setTimeout(() => { setQuery(search.trim()); setOffset(0); }, 250); return () => window.clearTimeout(timer); }, [search]);
  const [loading, setLoading] = useState(true);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState('');
  const [uploadError, setUploadError] = useState('');
  const [notice, setNotice] = useState('');
  const busy = uploading || deleting || confirmItems !== null;
  const [uploadProgress, setUploadProgress] = useState('');
  const fileUploadRef = useRef<HTMLInputElement>(null);
  const errorHandler = useRef(onApiError);
  errorHandler.current = onApiError;
  const activeUser = useRef(user?.id);
  activeUser.current = user?.id;
  const prevQueryRef = useRef<{ userId: number | undefined; offset: number; kindFilter: 'all' | MediaKind; query: string; sort: string }>({
    userId: user?.id,
    offset,
    kindFilter, query, sort,
  });

  useEffect(() => {
    const prev = prevQueryRef.current;
    const queryChanged = prev.userId !== user?.id || prev.offset !== offset || prev.kindFilter !== kindFilter || prev.query !== query || prev.sort !== sort;
    prevQueryRef.current = { userId: user?.id, offset, kindFilter, query, sort };

    if (!user) {
      setAssets([]);
      setSelectedId(null);
      setChecked([]); setTotal(0); setConfirmItems(null); setDeleteFailures([]);
      setLoading(false);
      return;
    }
    let active = true;
    setLoading(true);
    setError('');
    if (queryChanged) {
      setChecked([]);
      setAssets([]);
      setSelectedId(null);
    }
    searchMedia(PAGE_SIZE, offset, kindFilter === 'all' ? undefined : kindFilter, query, sort)
      .then(result => {
        if (active) {
          setAssets(result.items); setTotal(result.total);
          setChecked(previous => reconcileMediaSelection(previous, result.items));
          setSelectedId(previous => result.items.some(item => item.id === previous) ? previous : null);
          if (offset > 0 && offset >= result.total) setOffset(Math.max(0, Math.ceil(result.total / PAGE_SIZE) - 1) * PAGE_SIZE);
        }
      })
      .catch(cause => {
        if (!active) return;
        setError(cause instanceof Error ? cause.message : __("Could not load images."));
        errorHandler.current(cause, __("Could not load the image library."));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => { active = false; };
  }, [user?.id, offset, refreshVersion, kindFilter, query, sort]);

  const refresh = () => setRefreshVersion(previous => previous + 1);

  const handleReplaced = (updated: MediaAssetDetails) => {
    setAssets(previous => previous.map(item => (item.id === updated.id ? { ...item, ...updated } : item)));
    setNotice(__("Replaced media file (now v{{value1}} · generation {{value2}}).", {
      value1: updated.version,
      value2: updated.generation,
    }));
    refresh();
  };

  const handleDeleted = (deleteNotice: string) => {
    setNotice(deleteNotice);
    setSelectedId(null);
    refresh();
  };

  const isVideoFile = (file: File): boolean =>
    file.type === 'video/mp4' || file.name.toLowerCase().endsWith('.mp4');

  const onUploadFiles = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(event.currentTarget.files ?? []);
    event.currentTarget.value = '';
    if (!files.length || !csrfToken || !user || busy || loading) return;

    setUploading(true);
    setNotice('');
    setUploadError('');
    let completed = 0;
    try {
      for (const [index, file] of files.entries()) {
        const video = isVideoFile(file);
        setUploadProgress(__("Checking and uploading {{value1}} {{value2}}/{{value3}}: {{value4}}", { value1: video ? __("video") : __("image"), value2: index + 1, value3: files.length, value4: file.name }));
        try {
          if (video) {
            validateVideoUpload(file);
            await uploadVideo(file, csrfToken);
          } else {
            await validateImageUpload(file);
            await uploadMedia(file, csrfToken);
          }
          completed += 1;
        } catch (cause) {
          const reason = cause instanceof Error ? cause.message : __("Could not upload the file.");
          setUploadError(__("Could not upload “{{value1}}”: {{value2}}", { value1: file.name, value2: reason }));
          if (completed > 0) {
            setNotice(__("Uploaded {{value1}}/{{value2}} files before an error occurred. The remaining {{value3}} files were not uploaded.", { value1: completed, value2: files.length, value3: files.length - index - 1 }));
          }
          // Only API failures reach the parent auth handler (especially expired sessions).
          if (!(cause instanceof MediaUploadValidationError)) {
            errorHandler.current(cause, __("Could not upload the media file."));
          }
          if (cause instanceof ApiClientError && cause.status === 401) break;
          continue;
        }
      }
      if (completed > 0) {
        setNotice(__("Uploaded {{value1}} files. The library has been updated.", { value1: completed }));
      }
    } finally {
      setUploadProgress('');
      setUploading(false);
      if (completed > 0) {
        setOffset(0);
        refresh();
      }
    }
  };

  const deleteSelected = async () => {
    if (!csrfToken || user?.role !== 'admin' || !confirmItems?.length || deleteLock.current) return;
    const snapshot = confirmItems;
    const operationUser = user.id;
    deleteLock.current = true; setDeleting(true); setDeleteFailures([]); setNotice('');
    try {
      const result = await bulkDeleteMedia(snapshot, csrfToken);
      if (activeUser.current !== operationUser) return;
      const failures = mediaDeleteFailures(snapshot, result);
      setDeleteFailures(failures);
      setChecked(failures.map(item => item.id));
      setSelectedId(previous => previous && result.deleted.includes(previous) ? null : previous);
      setNotice(__('Deleted {{count}} files.', { count: result.deleted.length }));
    } catch (cause) {
      if (activeUser.current !== operationUser) return;
      setDeleteFailures(snapshot.map(item => ({ id: item.id, filename: item.filename, reason: 'failed' })));
      setNotice(__('Could not confirm deletion. Reloaded the library to check file status.'));
      errorHandler.current(cause, __('Could not delete media.'));
    } finally {
      deleteLock.current = false; setDeleting(false); setConfirmItems(null);
      if (activeUser.current === operationUser) refresh();
    }
  };

  if (!user) {
    return <section className="od-media-library" aria-label={__("Media library")}><p>{__("Sign in to view the media library.")}</p></section>;
  }

  const selected = assets.find(asset => asset.id === selectedId) ?? null;
  const hasNext = offset + assets.length < total;
  const selectedAssets = captureMediaSelection(assets, checked);
  const canSelect = !busy && !loading && !error && search.trim() === query && assets.length > 0 && Boolean(csrfToken);

  return (
    <div className="od-media-library space-y-3.5" aria-label={__("Media library")} onDragOver={event => { event.preventDefault(); }} onDrop={event => {
      event.preventDefault(); if (fileUploadRef.current && event.dataTransfer.files.length) { fileUploadRef.current.files = event.dataTransfer.files; void onUploadFiles({ currentTarget: fileUploadRef.current } as React.ChangeEvent<HTMLInputElement>); }
    }}>
      <input ref={fileUploadRef} className="od-media-upload-file" id="od-media-files" type="file" multiple
        accept="image/jpeg,image/png,image/webp,video/mp4,.jpg,.jpeg,.png,.webp,.mp4"
        onChange={onUploadFiles} disabled={!csrfToken || loading || busy} tabIndex={-1} />
      <ConfirmDialog open={uploadOpen} title={__('Upload files')} tone="primary"
        description={__('JPEG/PNG/WebP images (≤ 8 MiB) and H.264/AAC MP4 videos (≤ 100 MiB). Select multiple files at once.')}
        confirmLabel={__('Choose files')} onCancel={() => setUploadOpen(false)}
        onConfirm={() => { setUploadOpen(false); fileUploadRef.current?.click(); }} testId="media-upload-dialog" />
      <ConfirmDialog open={confirmItems !== null} title={__('Delete selected media?')}
        description={__('Delete {{count}} selected files? Files still in use will be kept. Deleted files are moved to quarantine.', { count: confirmItems?.length ?? 0 })}
        confirmLabel={deleting ? __('Deleting…') : __('Delete selected')} busy={deleting}
        onCancel={() => setConfirmItems(null)} onConfirm={() => void deleteSelected()} testId="media-bulk-delete-dialog" />
      <MediaLibraryToolbar kind={kindFilter} search={search} sort={sort} total={total} busy={busy} loading={loading}
        isAdmin={user.role === 'admin'} canSelect={canSelect} allChecked={assets.length > 0 && selectedAssets.length === assets.length}
        checkedCount={selectedAssets.length}
        actions={
          <>
            <MediaLibraryMoreActions isAdmin={user.role === 'admin'} busy={busy || loading} onReload={refresh} />
            <AdminButton variant="primary" size="md" data-testid="media-upload" loading={uploading}
              onClick={() => setUploadOpen(true)} disabled={!csrfToken || loading || busy}>
              {__('+ Upload files')}
            </AdminButton>
          </>
        }
        onKind={kind => { setChecked([]); setKindFilter(kind); setOffset(0); }}
        onSearch={value => { setChecked([]); setSearch(value); }}
        onSort={value => { setChecked([]); setSort(value); setOffset(0); }}
        onSelectAll={() => { if (canSelect) setChecked(assets.map(asset => asset.id)); }} onClear={() => setChecked([])}
        onDelete={() => { if (canSelect && selectedAssets.length) setConfirmItems(selectedAssets); }} />
      {deleteFailures.length > 0 && (
        <AdminAlert tone="error" role="alert">
          <p className="m-0 font-medium">{__('Some files could not be deleted:')}</p>
          <ul className="mt-1.5 list-disc space-y-0.5 pl-5">{deleteFailures.map(item => <li key={item.id}><strong>{item.filename}</strong>: {item.reason === 'in-use'
            ? __('This file is in use and was kept.') : item.reason === 'changed'
            ? __('This file changed or is busy. Reload before trying again.')
            : __('Deletion could not be confirmed. Check file status before trying again.')}</li>)}</ul>
        </AdminAlert>
      )}

      {uploadProgress && <AdminAlert tone="info" role="status">{uploadProgress}</AdminAlert>}
      {notice && <AdminAlert tone="success" role="status">{notice}</AdminAlert>}
      {uploadError && <AdminAlert tone="error" role="alert">{uploadError}</AdminAlert>}
      {error && (
        <AdminAlert tone="error" role="alert" className="flex flex-wrap items-center justify-between gap-2">
          <span>{error}</span>
          <AdminButton variant="secondary" size="sm" onClick={refresh} disabled={loading || busy}>{__("Retry loading the list")}</AdminButton>
        </AdminAlert>
      )}

      <div className="od-media-content">
        <section className="od-media-gallery" aria-label={__("Media list")}>
          {loading && assets.length === 0 && <p className="py-12 text-center text-sm text-zinc-500" role="status">{__("Loading the media library…")}</p>}
          {!loading && !error && assets.length === 0 && (
            <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed border-zinc-300 bg-zinc-50/70 px-6 py-12 text-center">
              <p className="m-0 max-w-md text-sm text-zinc-600">{__("No media files on this page. Upload files or go back to the previous page.")}</p>
              {offset === 0 && (
                <AdminButton variant="secondary" size="sm" onClick={() => setUploadOpen(true)} disabled={!csrfToken || loading || busy}>
                  {__('Upload files')}
                </AdminButton>
              )}
            </div>
          )}
          {assets.length > 0 && <MediaLibraryGrid assets={assets} checked={checked} selectedId={selectedId}
            isAdmin={user.role === 'admin'} disabled={busy || loading || !!error || search.trim() !== query}
            onOpen={setSelectedId} onCheck={(id, isChecked) => { if (canSelect) setChecked(previous => isChecked ? [...new Set([...previous, id])] : previous.filter(value => value !== id)); }} />}
        </section>

        {total > 0 && (
          <nav className="mt-3.5 flex flex-wrap items-center justify-between gap-3 text-xs text-zinc-600" aria-label={__("Library pagination")}>
            <span aria-live="polite">
              {__("Showing {{value1}}–{{value2}} / {{value3}}", {
                value1: formatNumber(assets.length ? offset + 1 : 0),
                value2: formatNumber(Math.min(offset + assets.length, total)),
                value3: formatNumber(total),
              })}
            </span>
            <div className="flex items-center gap-2">
              <AdminButton variant="secondary" size="sm" disabled={loading || busy || offset === 0}
                onClick={() => setOffset(previous => Math.max(0, previous - PAGE_SIZE))}>{__("Previous page")}</AdminButton>
              <span className="tabular-nums">
                {__("Page {{page}}", { page: formatNumber(Math.floor(offset / PAGE_SIZE) + 1) })} / {formatNumber(Math.max(1, Math.ceil(total / PAGE_SIZE)))}
              </span>
              <AdminButton variant="secondary" size="sm" disabled={loading || busy || !!error || !hasNext}
                onClick={() => setOffset(previous => previous + PAGE_SIZE)}>{__("Next page")}</AdminButton>
            </div>
          </nav>
        )}

        {selected && <MediaDetailsDrawer key={selected.id} selected={selected} user={user} csrfToken={csrfToken}
          busy={busy} onClose={() => setSelectedId(null)} onReplaced={handleReplaced} onDeleted={handleDeleted}
          onRefreshRequested={refresh} onApiError={(cause, fallback) => errorHandler.current(cause, fallback)} />}

      </div>
    </div>
  );
};
