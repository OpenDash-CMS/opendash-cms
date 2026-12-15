import { CoreIconSvg } from '../../components/CoreIcon.tsx';
import { useGallerySort } from './useGallerySort.ts';
import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useRef, useState } from 'react';
import { mediaThumbnailUrl, type MediaKind } from '../../api/media.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS } from '../fieldControlTheme.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';
export const GalleryControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  csrfToken: string | null;
  disabled?: boolean;
  onChange: (nextIds: string[]) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ field, value, csrfToken, disabled = false, onChange, onApiError }) => {
  const { __, _x, _n } = useI18n();
  const [pickerOpen, setPickerOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const close = () => {
    setPickerOpen(false);
    requestAnimationFrame(() => trigger.current?.focus());
  };
  const ids = Array.isArray(value)
    ? value.filter((v): v is string => typeof v === 'string' && v.length > 0)
    : [];
  const maxItems = Math.max(1, Math.min(50, field.max_items ?? 50));
  const acceptKind: MediaKind | 'any' =
    field.media_kind === 'video' ? 'video' : field.media_kind === 'any' ? 'any' : 'image';

  return (
    <div className={FIELD_CONTROL_GRID_CLASS + " od-gallery"} data-testid={`field-gallery-${field.key}`}>
      <FieldLabelHeader
        label={metadataLabel(field, 'label', field.label)}
        required={field.required}
        badge={_n("{{count}} / {{max}} item", "{{count}} / {{max}} items", ids.length, { max: maxItems })}
      />
      <div className="col-span-full flex flex-wrap items-center gap-1.5">
        <AdminButton
          size="sm"
          variant="secondary"
          disabled={disabled}
          ref={trigger} onClick={() => setPickerOpen(true)}
        >
          {ids.length ? __("Edit gallery") : _x("Select media", "fields.gallery")}
        </AdminButton>
        {ids.length > 0 && (
          <AdminButton
            size="sm"
            variant="ghost"
            disabled={disabled}
            onClick={() => onChange([])}
          >
            {__("Clear")}
          </AdminButton>
        )}
      </div>

      <div className="col-span-full">
        {ids.length === 0 && (
          <div className="rounded-lg border border-dashed border-zinc-300 bg-zinc-50/70 px-3 py-4 text-center text-xs text-zinc-500">
            {__("No media items selected yet.")}
          </div>
        )}
        <GalleryGrid ids={ids} video={acceptKind === 'video'} disabled={disabled} onChange={onChange} trigger={trigger} />
      </div>

      {pickerOpen && (
        <MediaPicker
          mode="gallery"
          acceptKind={acceptKind}
          selectedIds={ids}
          maxItems={maxItems}
          csrfToken={csrfToken}
          onApply={next => {
            onChange(next.slice(0, maxItems));
            close();
          }}
          onClose={close}
          onError={onApiError}
        />
      )}
    </div>
  );
};

export function GalleryGrid({ ids, video = false, disabled, onChange, trigger, removeLabel }: {
  ids: string[];
  video?: boolean;
  disabled: boolean;
  onChange: (ids: string[]) => void;
  trigger: React.RefObject<HTMLButtonElement>;
  removeLabel?: string;
}) {
  const { __ } = useI18n();
  const [announcement, announce] = useState('');
  const list = useRef<HTMLUListElement>(null);
  const focusItem = (index: number) => requestAnimationFrame(() => {
    const item = list.current?.children[index] as HTMLElement | undefined;
    (item?.querySelector<HTMLButtonElement>('[data-sort]') ?? trigger.current)?.focus();
  });
  const sort = useGallerySort(ids, disabled, (from, to) => {
    if (disabled || from === to || to < 0 || to >= ids.length) return;
    const copy = [...ids];
    copy.splice(to, 0, ...copy.splice(from, 1));
    onChange(copy);
    announce(__('Moved to position {{value1}}.', { value1: to + 1 }));
    focusItem(to);
  });
  const hint = __('Drag or use the arrow keys to reorder.');

  const remove = (index: number) => {
    onChange(ids.filter((_, i) => i !== index));
    focusItem(Math.min(index, ids.length - 2));
  };

  return <>
    <span role="status" className="sr-only">{announcement}</span>
    {ids.length > 0 && (
      <ul ref={list} className="od-gallery-list">
        {ids.map((id, idx) => (
          <li key={id} className="od-gallery-item">
            <button type="button" data-sort="" disabled={disabled} {...sort(idx)}
              aria-label={'#' + (idx + 1) + ' · ' + hint} title={hint}
              aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown Home End"
              className="od-gallery-handle rounded-lg">
              <GalleryPreview id={id} video={video} />
              <span aria-hidden="true" className="absolute bottom-1 left-1 rounded bg-black/65 px-1.5 text-[11px] font-medium leading-5 text-white">
                {idx + 1}
              </span>
            </button>
            <button type="button" disabled={disabled} aria-label={removeLabel ?? __('Remove')} title={removeLabel ?? __('Remove')}
              onClick={() => remove(idx)}
              className="absolute right-0 top-0 size-8 rounded-full text-zinc-700 hover:text-rose-700 disabled:opacity-50">
              <span className="absolute right-1 top-1 grid size-6 place-items-center rounded-full bg-white/95 shadow-sm">
                <CoreIconSvg name="x" size={15} />
              </span>
            </button>
          </li>
        ))}
      </ul>
    )}
  </>;
}

function GalleryPreview({ id, video }: { id: string; video: boolean }) {
  const [missing, setMissing] = useState(false);
  const { __ } = useI18n();
  return video || missing
    ? <span className="od-thumbnail grid place-items-center rounded bg-zinc-100 text-xs"
        role="img" title={video ? id : __('Unavailable')} aria-label={video ? id : __('Unavailable')}>
        {video ? 'MP4' : <svg width="20" height="20" viewBox="0 0 20 20" fill="none"
          aria-hidden="true" stroke="currentColor" strokeWidth="1.5">
          <rect x="2" y="3" width="16" height="14" rx="2" />
          <path d="M2 13l5-5 4 4 2-2 5 5M2 1l16 18" />
        </svg>}
      </span>
    : <img draggable={false} src={mediaThumbnailUrl(id)} alt={id} onError={() => setMissing(true)}
        className="od-thumbnail rounded bg-zinc-100 object-cover" />;
}
