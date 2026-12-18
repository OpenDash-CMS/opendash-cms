import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { mediaOriginalUrl, mediaPublicUrl, mediaThumbnailUrl, searchMedia, uploadMedia, uploadVideo, type MediaAsset, type MediaKind } from '../../api/media.ts';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminTabs,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { MediaUploadValidationError, validateImageUpload, validateVideoUpload } from './library/fileValidation.ts';
import { formatMediaBytes } from './library/format.ts';

type PickerMode = 'browse' | 'image' | 'gallery';

interface MediaPickerProps {
  mode: PickerMode;
  acceptKind?: MediaKind | 'any';
  selectedIds: string[];
  maxItems?: number;
  csrfToken: string | null;
  onApply: (ids: string[]) => void;
  onClose: () => void;
  onError: (error: unknown, fallback: string) => void;
}

const PAGE_SIZE = 48;
const DEFAULT_MAX_ITEMS = 50;

export function formatMediaPickerUploadNotice(
  uploadedCount: number,
  _n: (singular: string, plural: string, count: number) => string,
): string {
  if (uploadedCount <= 0) return '';
  return _n('Uploaded {{count}} media file.', 'Uploaded {{count}} media files.', uploadedCount);
}

export const MediaPicker: React.FC<MediaPickerProps> = ({
  mode, acceptKind = 'image', selectedIds, maxItems = DEFAULT_MAX_ITEMS, csrfToken, onApply, onClose, onError,
}) => {
  const { __, _x, _n } = useI18n();
  const effectiveMaxItems = Math.max(1, Math.min(50, Math.floor(maxItems)));
  const [assets, setAssets] = useState<MediaAsset[]>([]);
  const [picked, setPicked] = useState<string[]>(selectedIds);
  const [inspected, setInspected] = useState<MediaAsset | null>(null);
  const [filter, setFilter] = useState<'all' | MediaKind>(acceptKind === 'any' ? 'all' : acceptKind);
  const [offset, setOffset] = useState(0);
  const [search, setSearch] = useState('');
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState('newest');
  const [total, setTotal] = useState(0);
  const [refreshVersion, setRefreshVersion] = useState(0);
  useEffect(() => { const timer = window.setTimeout(() => { setQuery(search.trim()); setOffset(0); }, 250); return () => window.clearTimeout(timer); }, [search]);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [dragActive, setDragActive] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const dragDepthRef = useRef(0);
  const requestSeqRef = useRef(0);
  const queryKind = acceptKind === 'any' ? (filter === 'all' ? undefined : filter) : acceptKind;
  const acceptsVideo = acceptKind === 'video' || acceptKind === 'any';
  const acceptsImage = acceptKind === 'image' || acceptKind === 'any';

  useEffect(() => {
    const reqId = ++requestSeqRef.current;
    setLoading(true);
    searchMedia(PAGE_SIZE, offset, queryKind, query, sort)
      .then((result) => { if (requestSeqRef.current === reqId) { setAssets(result.items); setTotal(result.total); } })
      .catch((cause) => {
        if (requestSeqRef.current !== reqId) return;
        setError(cause instanceof Error ? cause.message : __('Could not load the library.'));
        onError(cause, __('Could not load the media library.'));
      })
      .finally(() => { if (requestSeqRef.current === reqId) setLoading(false); });
  }, [offset, queryKind, query, sort, refreshVersion]);

  const refresh = () => setRefreshVersion((prev) => prev + 1);

  const uploadFiles = async (files: File[]) => {
    if (!csrfToken || files.length === 0 || busy) return;
    setBusy(true); setError(''); setNotice('');
    const uploaded: MediaAsset[] = [];
    try {
      for (const file of files) {
        try {
          const isVideo = file.type === 'video/mp4' || file.name.toLowerCase().endsWith('.mp4');
          if (isVideo) {
            if (!acceptsVideo) throw new MediaUploadValidationError(__('This field accepts images only.'));
            validateVideoUpload(file);
            const normalized = file.type === 'video/mp4' ? file
              : new File([file], file.name, { type: 'video/mp4', lastModified: file.lastModified });
            uploaded.push(await uploadVideo(normalized, csrfToken));
          } else {
            if (!acceptsImage) throw new MediaUploadValidationError(__('This field accepts MP4 video only.'));
            await validateImageUpload(file);
            uploaded.push(await uploadMedia(file, csrfToken));
          }
        } catch (cause) {
          setError(cause instanceof Error ? cause.message : __('Upload failed.'));
          if (!(cause instanceof MediaUploadValidationError)) onError(cause, __('Could not upload media.'));
          if (cause instanceof ApiClientError && cause.status === 401) break;
        }
      }
      if (uploaded.length > 0) {
        setOffset(0);
        if (acceptKind === 'any') setFilter('all');
        refresh();
        setNotice(formatMediaPickerUploadNotice(uploaded.length, _n));
        if (mode === 'image' && uploaded.length === 1) setPicked([uploaded[0].id]);
        if (mode === 'gallery') setPicked((prev) => [...new Set([...prev, ...uploaded.map((item) => item.id)])].slice(0, effectiveMaxItems));
      }
    } finally {
      setBusy(false);
    }
  };

  const upload = (event: React.ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(event.target.files ?? []);
    event.target.value = '';
    void uploadFiles(files);
  };

  const toggle = (asset: MediaAsset) => {
    if (mode === 'browse') { setInspected(asset); return; }
    if (mode !== 'image' && !picked.includes(asset.id) && picked.length >= effectiveMaxItems) {
      setNotice(__('Maximum selection reached ({{count}}).', { count: effectiveMaxItems }));
      return;
    }
    if (mode === 'image') setPicked((prev) => (prev[0] === asset.id ? [] : [asset.id]));
    else {
      setPicked((prev) => (prev.includes(asset.id)
        ? prev.filter((id) => id !== asset.id)
        : prev.length < effectiveMaxItems ? [...prev, asset.id] : prev));
    }
  };

  const pagePages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const currentPage = Math.floor(offset / PAGE_SIZE) + 1;
  const hasFilter = Boolean(query) || (acceptKind === 'any' && filter !== 'all');
  const subtitle = acceptKind === 'image' ? __('JPEG/PNG/WebP images, up to 8 MiB.')
    : acceptKind === 'video' ? __('MP4 video, up to 100 MiB.')
      : __('JPEG/PNG/WebP images (up to 8 MiB) and MP4 video (up to 100 MiB).');

  return (
    <ModalDialog
      testId="media-picker-dialog"
      onClose={onClose}
      busy={busy}
      ariaLabelledBy="media-picker-title"
      maxWidthClass="w-[min(56rem,calc(100vw-2rem))]"
    >
      <div
        className={`flex min-h-0 flex-1 flex-col gap-3 rounded-lg transition-colors ${dragActive ? 'ring-2 ring-dashed ring-od-accent bg-od-accent-soft/20' : ''}`}
        onDragEnter={(event) => { if (event.dataTransfer?.types?.includes('Files')) { event.preventDefault(); dragDepthRef.current += 1; setDragActive(true); } }}
        onDragOver={(event) => event.preventDefault()}
        onDragLeave={() => { dragDepthRef.current = Math.max(0, dragDepthRef.current - 1); if (dragDepthRef.current === 0) setDragActive(false); }}
        onDrop={(event) => {
          event.preventDefault(); dragDepthRef.current = 0; setDragActive(false);
          if (!busy) void uploadFiles(Array.from(event.dataTransfer.files));
        }}
      >
        <ModalDialogHeader
          title={mode === 'browse' ? __('Media library') : __('Select media from the media library')}
          titleId="media-picker-title"
          onClose={onClose}
          busy={busy}
        />
        <p className="-mt-3 m-0 text-xs text-zinc-600">{subtitle}</p>

        {acceptKind === 'any' && (
          <AdminTabs
            tabs={[
              { id: 'all' as const, label: __('All'), disabled: busy || loading },
              { id: 'image' as const, label: __('Images'), disabled: busy || loading },
              { id: 'video' as const, label: __('Video'), disabled: busy || loading },
            ]}
            activeId={filter}
            onChange={(next) => { setFilter(next); setOffset(0); }}
            ariaLabel={__('Filter by media type')}
          />
        )}

        <div className="flex flex-wrap items-end gap-2.5 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3">
          <UploadFileButton
            accept={acceptKind === 'any' ? 'image/jpeg,image/png,image/webp,video/mp4' : acceptKind === 'video' ? 'video/mp4' : 'image/jpeg,image/png,image/webp'}
            multiple={mode !== 'image'}
            disabled={!csrfToken || busy}
            buttonLabel={acceptKind === 'image' ? __('+ Upload image') : acceptKind === 'video' ? __('+ Upload video') : __('+ Upload media')}
            ariaLabel={__('Upload media to the media library')}
            showFileName={false}
            onChange={upload}
          />
          <label className="flex min-w-[200px] flex-1 flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Search media library')}</span>
            <input type="search" className={`${ADMIN_TOOLBAR_INPUT_CLASS} sm:w-full`} value={search}
              placeholder={__('Filename or media ID')} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Sort')}</span>
            <select aria-label={__('Sort media')} className={ADMIN_TOOLBAR_SELECT_CLASS} value={sort}
              onChange={(e) => { setSort(e.target.value); setOffset(0); }}>
              <option value="newest">{__('Newest')}</option>
              <option value="oldest">{__('Oldest')}</option>
              <option value="largest">{__('Largest')}</option>
              <option value="name">{__('Name')}</option>
            </select>
          </label>
          {mode === 'gallery' && (
            <div className="flex items-center gap-1.5">
              <AdminButton variant="secondary" size="sm" disabled={busy || loading || assets.length === 0}
                onClick={() => setPicked((prev) => [...new Set([...prev, ...assets.map((a) => a.id)])].slice(0, effectiveMaxItems))}>
                {__('Select all on page')}
              </AdminButton>
              {picked.length > 0 && (
                <AdminButton variant="ghost" size="sm" disabled={busy} onClick={() => setPicked([])}>
                  {__('Clear selection')}
                </AdminButton>
              )}
            </div>
          )}
          {busy && <span role="status" className="text-xs font-medium text-od-accent">{__('Uploading and creating thumbnails…')}</span>}
        </div>

        <div className="min-h-0 flex-1 space-y-3 overflow-y-auto pr-0.5" aria-busy={loading}>
          {error && <AdminAlert tone="error">{error}</AdminAlert>}
          {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
          {mode === 'browse' && inspected && (
            <AdminAlert tone="info" className="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="min-w-0">
                <strong className="truncate">{inspected.filename}</strong>{' '}
                <span className="text-zinc-600">({inspected.width} × {inspected.height} · {formatMediaBytes(inspected.byte_size)})</span>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                <AdminButton variant="secondary" size="sm" onClick={() => {
                  void navigator.clipboard.writeText(`${location.origin}${mediaPublicUrl(inspected)}`)
                    .then(() => setNotice(__('URL copied.')))
                    .catch(() => setError(__('Could not copy URL.')));
                }}>{__('Copy URL')}</AdminButton>
                <a href={mediaOriginalUrl(inspected.id, inspected.version)} target="_blank" rel="noopener noreferrer" className="font-medium underline">
                  {__('Open original')}
                </a>
              </div>
            </AdminAlert>
          )}
          {assets.length > 0 && (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4" role="list" aria-label={__('Media in the library')}>
              {assets.map((asset) => {
                const orderIdx = picked.indexOf(asset.id);
                const selected = mode === 'browse' ? inspected?.id === asset.id : orderIdx >= 0;
                return (
                  <div role="listitem" key={asset.id}>
                    <AdminButton
                      variant="ghost"
                      className={`!flex !h-auto !w-full !flex-col !items-stretch !justify-start !gap-1.5 !whitespace-normal !rounded-xl !border !p-2 !text-left ${
                        selected ? '!border-od-accent !bg-od-accent-soft ring-1 ring-od-accent' : '!border-zinc-200 !bg-white hover:!border-zinc-300 hover:!bg-zinc-50'
                      }`}
                      aria-pressed={selected}
                      onClick={() => toggle(asset)}
                      onDoubleClick={() => { if (mode === 'image' && !busy) { setPicked([asset.id]); onApply([asset.id]); } }}
                      disabled={busy}
                      title={asset.filename}
                    >
                      {asset.kind === 'video' ? (
                        <div className="flex h-28 w-full items-center justify-center rounded-lg border border-zinc-200 bg-zinc-100 text-xs font-semibold text-zinc-800">
                          MP4 · {formatNumber((asset.duration_ms ?? 0) / 1000, { minimumFractionDigits: 1, maximumFractionDigits: 1 })}s
                        </div>
                      ) : (
                        <img src={mediaThumbnailUrl(asset.id, asset.version)} alt={asset.filename} loading="lazy"
                          width={asset.thumb_width ?? undefined} height={asset.thumb_height ?? undefined} className="h-28 w-full rounded-lg bg-zinc-100 object-cover" />
                      )}
                      <span className="truncate text-xs font-semibold text-zinc-900">{asset.filename}</span>
                      <small className="text-[11px] text-zinc-500">
                        {asset.kind === 'video' ? 'Video MP4' : `${asset.width} × ${asset.height}`} · {formatMediaBytes(asset.byte_size)}
                      </small>
                      {mode !== 'browse' && (
                        <span className="flex items-center justify-between gap-1">
                          <strong className={`text-xs ${selected ? 'text-od-accent' : 'text-zinc-700'}`}>
                            {selected ? __('✓ Selected') : _x('Select media', 'feature.media')}
                          </strong>
                          {mode === 'gallery' && orderIdx >= 0 && <AdminBadge tone="neutral">#{orderIdx + 1}</AdminBadge>}
                        </span>
                      )}
                    </AdminButton>
                  </div>
                );
              })}
            </div>
          )}
          {!loading && assets.length === 0 && (
            <AdminEmptyState
              action={hasFilter ? (
                <AdminButton variant="secondary" size="sm" onClick={() => { setSearch(''); setQuery(''); if (acceptKind === 'any') setFilter('all'); setOffset(0); }}>
                  {__('Clear filters')}
                </AdminButton>
              ) : undefined}
            >
              {hasFilter ? __('No media matches your search or filter.') : __('No media found. Upload a new file.')}
            </AdminEmptyState>
          )}
          {loading && assets.length === 0 && <p className="text-sm text-zinc-600">{__('Loading the library…')}</p>}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-200 pt-3">
          <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-600">
            <AdminButton variant="secondary" size="sm" disabled={busy || loading || offset === 0} onClick={() => setOffset((prev) => Math.max(0, prev - PAGE_SIZE))}>
              {__('Previous')}
            </AdminButton>
            <span className="tabular-nums">
              {__('Showing {{start}}–{{end}} / {{total}} · Page {{page}} / {{pages}}', {
                start: formatNumber(assets.length ? offset + 1 : 0),
                end: formatNumber(Math.min(offset + assets.length, total)),
                total: formatNumber(total),
                page: formatNumber(currentPage),
                pages: formatNumber(pagePages),
              })}
            </span>
            <AdminButton variant="secondary" size="sm" disabled={busy || loading || offset + assets.length >= total} onClick={() => setOffset((prev) => prev + PAGE_SIZE)}>
              {__('Next')}
            </AdminButton>
            <AdminButton variant="secondary" size="sm" disabled={busy || loading} onClick={refresh}>{__('Reload')}</AdminButton>
          </div>
          {mode !== 'browse' && (
            <AdminButton variant="primary" size="sm" onClick={() => onApply(picked)} disabled={busy || (mode !== 'gallery' && picked.length === 0)}>
              {mode === 'gallery' ? _n('Use {{count}} selected file', 'Use {{count}} selected files', picked.length) : __('Use selected media')}
            </AdminButton>
          )}
        </div>
      </div>
    </ModalDialog>
  );
};
