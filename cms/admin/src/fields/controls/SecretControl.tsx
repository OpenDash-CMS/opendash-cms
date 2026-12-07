import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useId, useState } from 'react';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { FIELD_CONTROL_GRID_CLASS, fieldInputClass, useFieldVariant } from '../fieldControlTheme.ts';
import type { FieldSpec } from '../types.ts';
import { FieldLabelHeader } from './BasicControls.tsx';
function isConfiguredSentinel(value: unknown): boolean {
  return Boolean(
    value &&
      typeof value === 'object' &&
      !Array.isArray(value) &&
      (value as { configured?: unknown }).configured === true,
  );
}

function isClearMarker(value: unknown): boolean {
  return Boolean(
    value &&
      typeof value === 'object' &&
      !Array.isArray(value) &&
      (value as { clear?: unknown }).clear === true,
  );
}

export const SecretControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  savedValue?: unknown;
  disabled?: boolean;
  onChange: (next: unknown) => void;
}> = ({ field, value, savedValue, disabled = false, onChange }) => {
  const { __, _x } = useI18n();
  const id = useId();
  const variant = useFieldVariant();
  const [replacing, setReplacing] = useState(false);

  const savedConfigured = isConfiguredSentinel(savedValue) || isConfiguredSentinel(value);
  const markedClear = isClearMarker(value);
  const draftPlain = typeof value === 'string' ? value : '';
  const effectiveReplacing = replacing || (!savedConfigured && !markedClear);

  return (
    <div className={FIELD_CONTROL_GRID_CLASS} data-testid={`field-secret-${field.key}`}>
      <FieldLabelHeader htmlFor={id} label={metadataLabel(field, 'label', field.label)} required={field.required && !savedConfigured} />
      <div className="col-span-full">
        {markedClear ? (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-200 bg-amber-50 px-2.5 py-2 text-xs text-amber-900">
            <span>{__("Marked to clear secret on save.")}</span>
            <AdminButton
              size="sm"
              variant="secondary"
              disabled={disabled}
              onClick={() => {
                setReplacing(false);
                onChange(savedValue ?? null);
              }}
            >
              {__("Keep existing")}
            </AdminButton>
          </div>
        ) : savedConfigured && !effectiveReplacing ? (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-2 text-xs">
            <span className="font-mono text-zinc-700">{__("Configured (write-only)")}</span>
            <div className="flex items-center gap-1.5">
              <AdminButton
                size="sm"
                variant="secondary"
                disabled={disabled}
                onClick={() => {
                  setReplacing(true);
                  onChange('');
                }}
              >
                {__("Replace")}
              </AdminButton>
              {!field.required && (
                <AdminButton
                  size="sm"
                  variant="danger"
                  disabled={disabled}
                  onClick={() => {
                    setReplacing(false);
                    onChange({ clear: true });
                  }}
                >
                  {__("Clear secret")}
                </AdminButton>
              )}
            </div>
          </div>
        ) : (
          <div className="flex items-center gap-2">
            <input
              id={id}
              type="password"
              autoComplete="new-password"
              value={draftPlain}
              placeholder={field.placeholder ?? __("Enter new secret value…")}
              disabled={disabled}
              onChange={e => onChange(e.target.value)}
              className={`${fieldInputClass(variant)} flex-1`}
            />
            {savedConfigured && (
              <AdminButton
                size="sm"
                variant="ghost"
                disabled={disabled}
                onClick={() => {
                  setReplacing(false);
                  onChange(savedValue ?? null);
                }}
              >
                {_x("Cancel", "fields.common")}
              </AdminButton>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
