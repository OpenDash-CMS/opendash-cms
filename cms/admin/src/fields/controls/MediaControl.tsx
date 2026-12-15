import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useId, useState } from 'react';
import { MediaCardControl } from '../../builder/StudioFieldControls.tsx';
import { MediaPicker } from '../../features/media/MediaPicker.tsx';
import type { MediaKind } from '../../api/media.ts';
import { useFieldVariant } from '../fieldControlTheme.ts';
import type { FieldSpec } from '../types.ts';
function mapMediaAcceptKind(kind: FieldSpec['media_kind']): MediaKind | 'any' {
  if (kind === 'video') return 'video';
  if (kind === 'file' || kind === 'any') return 'any';
  return 'image';
}

export const MediaControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  csrfToken: string | null;
  disabled?: boolean;
  onChange: (nextId: string | null) => void;
  onApiError: (error: unknown, fallback: string) => void;
}> = ({ field, value, csrfToken, disabled = false, onChange, onApiError }) => {
  const id = useId();
  const variant = useFieldVariant();
  const [pickerOpen, setPickerOpen] = useState(false);
  const close = () => {
    setPickerOpen(false);
    requestAnimationFrame(() => document.getElementById(id)?.focus());
  };
  const currentId = typeof value === 'string' ? value : '';
  const acceptKind = mapMediaAcceptKind(field.media_kind);
  const cardKind = acceptKind === 'video' ? 'video' : acceptKind === 'any' ? 'any' : 'image';

  return (
    <>
      <MediaCardControl
        id={id}
        label={metadataLabel(field, 'label', field.label)}
        value={currentId}
        acceptKind={cardKind}
        disabled={disabled}
        variant={variant}
        testId={`field-media-${field.key}`}
        onPick={() => setPickerOpen(true)}
        onClear={() => onChange(null)}
      />
      {pickerOpen && (
        <MediaPicker
          mode="image"
          acceptKind={acceptKind}
          selectedIds={currentId ? [currentId] : []}
          csrfToken={csrfToken}
          onApply={ids => {
            onChange(ids[0] ?? null);
            close();
          }}
          onClose={close}
          onError={onApiError}
        />
      )}
    </>
  );
};
