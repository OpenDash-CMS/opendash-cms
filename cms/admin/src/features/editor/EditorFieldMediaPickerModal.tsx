import React from 'react';
import { ApiClientError } from '../../api/client.ts';
import type { ContentFieldValue, EffectiveEditorConfigProjection } from '../content/types.ts';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { editorDraftStore, type EditorDraftPayload } from './EditorDraftStore.ts';
import { matchesMediaPickerKind, supportAllowsField } from './editorFieldValidation.ts';
import { effectiveContentTypeSettings, type EffectiveEditorConfigWithSettings } from '../../api/content.ts';
import type { AuthUser } from '../../types.ts';

export interface FieldMediaPickerTarget {
  fieldKey: string;
  kind: 'image' | 'gallery';
  scopeKey: string;
  sessionEpoch: number;
  schemaToken: string;
}

interface Props {
  target: FieldMediaPickerTarget | null;
  mediaScopeKey: string;
  csrfToken: string | null;
  user: AuthUser | null;
  config: EffectiveEditorConfigWithSettings | null;
  typeKey: string;
  draftValues: Record<string, ContentFieldValue> | undefined;
  onApply: (target: FieldMediaPickerTarget, ids: string[]) => void;
  onClose: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const EditorFieldMediaPickerModal: React.FC<Props> = ({
  target,
  mediaScopeKey,
  csrfToken,
  user,
  config,
  typeKey,
  draftValues,
  onApply,
  onClose,
  onApiError,
}) => {
  if (
    !target
    || target.scopeKey !== mediaScopeKey
    || !csrfToken
    || !user
    || !config
    || config.schema_token !== target.schemaToken
    || editorDraftStore.getSessionEpoch() !== target.sessionEpoch
    || !config.effective_fields[target.fieldKey]?.editable
    || config.effective_fields[target.fieldKey]?.effective_status !== 'active'
    || !supportAllowsField(typeKey, target.fieldKey, effectiveContentTypeSettings(typeKey, config.settings))
    || !matchesMediaPickerKind(config.effective_fields[target.fieldKey]?.definition.type, target.kind)
  ) {
    return null;
  }

  const raw = draftValues?.[target.fieldKey];
  const selectedIds = Array.isArray(raw)
    ? raw.map(String)
    : typeof raw === 'string'
      ? (target.kind === 'gallery' ? raw.split(/[\n,]+/).map(id => id.trim()).filter(Boolean) : raw ? [raw] : [])
      : [];

  return (
    <MediaPicker
      key={`${target.scopeKey}:${target.fieldKey}`}
      mode={target.kind}
      selectedIds={selectedIds}
      csrfToken={csrfToken}
      onApply={ids => onApply(target, ids)}
      onClose={onClose}
      onError={(error, fallback) => {
        if (error instanceof ApiClientError && error.status === 401) {
          editorDraftStore.quarantineAll();
          onClose();
        }
        onApiError(error, fallback);
      }}
    />
  );
};

export type { EffectiveEditorConfigProjection, EditorDraftPayload };
