import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useRef, useState } from 'react';
import { mediaThumbnailUrl, type MediaKind } from '../../api/media.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldMicroButtonClass, useFieldVariant } from '../fieldControlTheme.ts';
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
  const variant = useFieldVariant();
  const microBtnClass = fieldMicroButtonClass(variant);
  const [pickerOpen, setPickerOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const list = useRef<HTMLUListElement>(null);
  const close = () => {
    setPickerOpen(false);
    requestAnimationFrame(() => trigger.current?.focus());
  };
  const focusItem = (index: number) => requestAnimationFrame(() => {
    const item = list.current?.children[index] as HTMLElement | undefined;
    (item ?? trigger.current)?.focus();
  });
  const ids = Array.isArray(value)
    ? value.filter((v): v is string => typeof v === 'string' && v.length > 0)
    : [];
  const maxItems = Math.max(1, Math.min(50, field.max_items ?? 50));
  const acceptKind: MediaKind | 'any' =
    field.media_kind === 'video' ? 'video' : field.media_kind === 'any' ? 'any' : 'image';

  const move = (index: number, delta: -1 | 1) => {
    const nextIdx = index + delta;
    if (nextIdx < 0 || nextIdx >= ids.length) return;
    const copy = [...ids];
    [copy[index], copy[nextIdx]] = [copy[nextIdx], copy[index]];
    onChange(copy);
    focusItem(nextIdx);
  };

  const remove = (index: number) => {
    onChange(ids.filter((_, i) => i !== index));
    focusItem(Math.min(index, ids.length - 2));
  };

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
          onClick={event => { trigger.current = event.currentTarget; setPickerOpen(true); }}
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
        {ids.length === 0 ? (
          <div className="rounded-lg border border-dashed border-zinc-300 bg-zinc-50/70 px-3 py-4 text-center text-xs text-zinc-500">
            {__("No media items selected yet.")}
          </div>
        ) : (
          <ul ref={list} className="od-gallery-list">
            {ids.map((id, idx) => (
              <li
                key={id} tabIndex={-1}
                className="od-gallery-item rounded-lg border border-zinc-200 bg-white p-1.5"
              >
                <GalleryPreview id={id} video={acceptKind === 'video'} />
                <div className="flex min-w-0 flex-1 flex-wrap items-center justify-between gap-1">
                  <span className="truncate font-mono text-xs text-zinc-600" title={id}>
                    #{idx + 1}
                  </span>
                  <div className="flex flex-wrap items-center gap-1">
                    <button
                      type="button"
                      disabled={disabled || idx === 0}
                      aria-label={_x("Move up", "fields.common")}
                      onClick={() => move(idx, -1)}
                      className={microBtnClass}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      disabled={disabled || idx === ids.length - 1}
                      aria-label={_x("Move down", "fields.common")}
                      onClick={() => move(idx, 1)}
                      className={microBtnClass}
                    >
                      ↓
                    </button>
                    <button
                      type="button"
                      disabled={disabled}
                      aria-label={__("Remove")}
                      onClick={() => remove(idx)}
                      className={`${microBtnClass} text-rose-600 hover:bg-rose-50 hover:text-rose-700`}
                    >
                      ✕
                    </button>
                  </div>
                </div>
              </li>
            ))}
          </ul>
        )}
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
    : <img src={mediaThumbnailUrl(id)} alt={id} onError={() => setMissing(true)}
        className="od-thumbnail rounded bg-zinc-100 object-cover" />;
}
