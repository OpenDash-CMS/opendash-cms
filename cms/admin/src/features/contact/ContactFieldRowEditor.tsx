import { useEffect, useState } from 'react';
import type { ContactFieldKind, ContactFormField } from '../../api/contact.ts';
import { ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

interface Props {
  field: ContactFormField;
  idx: number;
  uid: string;
  totalFields: number;
  allowAutoKey: boolean;
  optionBuffer: string | undefined;
  onUpdateField: (idx: number, nextField: ContactFormField) => void;
  onMarkManualKey: (uid: string) => void;
  onRemoveField: (idx: number) => void;
  onMoveField: (from: number, to: number) => void;
  onOptionBufferChange: (uid: string, value: string, opts: string[]) => void;
  deriveAutoKey: (label: string, idx: number, currentKey: string) => string;
}

const PRESET_COL_SPANS = new Set([4, 6, 8, 12]);

export function ContactFieldRowEditor({
  field,
  idx,
  uid,
  totalFields,
  allowAutoKey,
  optionBuffer,
  onUpdateField,
  onMarkManualKey,
  onRemoveField,
  onMoveField,
  onOptionBufferChange,
  deriveAutoKey,
}: Props) {
  const { __, _x } = useI18n();
  const [advancedOpen, setAdvancedOpen] = useState(field.kind === 'select');
  useEffect(() => {
    if (field.kind === 'select') setAdvancedOpen(true);
  }, [field.kind]);

  const hasCustomSpan = field.col_span != null && !PRESET_COL_SPANS.has(field.col_span);
  const currentSpan = field.col_span ?? 12;

  return (
    <div className="space-y-2 rounded-lg border border-zinc-200 bg-zinc-50/60 p-3">
      <div className="grid grid-cols-1 items-center gap-2 sm:grid-cols-12">
        <div className="min-w-0 sm:col-span-4">
          <span className="mb-1 block text-[11px] font-medium text-zinc-500 sm:hidden">{__('Label')}</span>
          <input
            type="text"
            className={ADMIN_CONTROL_CLASS}
            value={field.label}
            aria-label={__('Field label {{value1}}', { value1: idx + 1 })}
            onChange={(e) => {
              const nextKey = allowAutoKey ? deriveAutoKey(e.target.value, idx, field.key) : field.key;
              onUpdateField(idx, { ...field, label: e.target.value, key: nextKey });
            }}
          />
        </div>
        <div className="min-w-0 sm:col-span-3">
          <span className="mb-1 block text-[11px] font-medium text-zinc-500 sm:hidden">{__('Key')}</span>
          <input
            type="text"
            className={ADMIN_CONTROL_CLASS}
            value={field.key}
            aria-label={__('Field key {{value1}}', { value1: idx + 1 })}
            onChange={(e) => {
              onMarkManualKey(uid);
              onUpdateField(idx, { ...field, key: e.target.value });
            }}
          />
        </div>
        <div className="min-w-0 sm:col-span-3">
          <span className="mb-1 block text-[11px] font-medium text-zinc-500 sm:hidden">{__('Type')}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={field.kind}
            aria-label={__('Field type {{value1}}', { value1: idx + 1 })}
            onChange={(e) => {
              const kind = e.target.value as ContactFieldKind;
              const options = kind === 'select' ? field.options ?? [__('Option 1')] : undefined;
              const nextDefault =
                kind === 'checkbox'
                  ? field.default_value === 'true' || field.default_value === 'false' ? field.default_value : undefined
                  : kind === 'select'
                    ? field.default_value && options?.includes(field.default_value) ? field.default_value : undefined
                    : kind === 'email' && field.default_value && !field.default_value.includes('@')
                      ? undefined
                      : field.kind === 'checkbox' ? undefined : field.default_value;
              onUpdateField(idx, {
                ...field,
                kind,
                options,
                placeholder: kind === 'checkbox' ? undefined : field.placeholder,
                default_value: nextDefault,
              });
            }}
          >
            <option value="text">{_x('Text', 'feature.contact')}</option>
            <option value="email">{__('Email')}</option>
            <option value="textarea">{__('Text area')}</option>
            <option value="select">{__('Select')}</option>
            <option value="checkbox">{__('Checkbox')}</option>
          </select>
        </div>
        <div className="flex items-center justify-between gap-2 sm:col-span-2 sm:grid sm:grid-cols-2">
          <label className="flex items-center gap-1.5 text-xs text-zinc-700 sm:justify-center" title={__('Required')}>
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={field.required}
              aria-label={__('Required field {{value1}}', { value1: idx + 1 })}
              onChange={(e) => onUpdateField(idx, { ...field, required: e.target.checked })}
            />
            <span className="sm:hidden">{__('Required')}</span>
          </label>
          <AdminButton
            type="button"
            variant="danger"
            size="sm"
            disabled={totalFields <= 1}
            onClick={() => onRemoveField(idx)}
            className="h-8 w-8 !px-0 sm:mx-auto"
            title={_x('Remove field', 'feature.contact')}
            aria-label={__('Remove field {{value1}}', { value1: idx + 1 })}
          >
            ×
          </AdminButton>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
        <div className="flex items-center gap-1.5">
          <AdminButton type="button" variant="secondary" size="sm" disabled={idx === 0} onClick={() => onMoveField(idx, idx - 1)}>
            {__('Move up')}
          </AdminButton>
          <AdminButton type="button" variant="secondary" size="sm" disabled={idx === totalFields - 1} onClick={() => onMoveField(idx, idx + 1)}>
            {__('Move down')}
          </AdminButton>
        </div>
        <AdminButton type="button" variant="ghost" size="sm" aria-expanded={advancedOpen} onClick={() => setAdvancedOpen((v) => !v)}>
          {advancedOpen ? __('Hide advanced options') : __('Advanced options')}
        </AdminButton>
      </div>

      {advancedOpen && (
        <div className="grid grid-cols-1 gap-2.5 border-t border-zinc-200/80 pt-2.5 sm:grid-cols-12">
          {field.kind !== 'checkbox' && (
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-4">
              <span>{__('Placeholder')}</span>
              <input
                type="text"
                className={ADMIN_CONTROL_CLASS}
                value={field.placeholder ?? ''}
                aria-label={__('Placeholder {{value1}}', { value1: idx + 1 })}
                placeholder={__('Placeholder text')}
                onChange={(e) => onUpdateField(idx, { ...field, placeholder: e.target.value.trim() ? e.target.value : undefined })}
              />
            </label>
          )}
          <label className={`flex flex-col gap-1 text-xs font-medium text-zinc-700 ${field.kind === 'checkbox' ? 'sm:col-span-8' : 'sm:col-span-4'}`}>
            <span>{__('Default value')}</span>
            {field.kind === 'checkbox' ? (
              <select
                className={ADMIN_CONTROL_CLASS}
                value={field.default_value ?? ''}
                aria-label={__('Default value {{value1}}', { value1: idx + 1 })}
                onChange={(e) => onUpdateField(idx, { ...field, default_value: e.target.value || undefined })}
              >
                <option value="">{__('None')}</option>
                <option value="true">{__('Checked')}</option>
                <option value="false">{__('Unchecked')}</option>
              </select>
            ) : field.kind === 'select' ? (
              <select
                className={ADMIN_CONTROL_CLASS}
                value={field.default_value ?? ''}
                aria-label={__('Default value {{value1}}', { value1: idx + 1 })}
                onChange={(e) => onUpdateField(idx, { ...field, default_value: e.target.value || undefined })}
              >
                <option value="">{__('None')}</option>
                {(field.options ?? []).map((opt) => <option key={opt} value={opt}>{opt}</option>)}
              </select>
            ) : (
              <input
                type={field.kind === 'email' ? 'email' : 'text'}
                className={ADMIN_CONTROL_CLASS}
                value={field.default_value ?? ''}
                aria-label={__('Default value {{value1}}', { value1: idx + 1 })}
                placeholder={__('Default value')}
                onChange={(e) => onUpdateField(idx, { ...field, default_value: e.target.value.trim() ? e.target.value : undefined })}
              />
            )}
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-4">
            <span>{__('Width')}</span>
            <select
              className={ADMIN_CONTROL_CLASS}
              value={String(currentSpan)}
              aria-label={__('Field width {{value1}}', { value1: idx + 1 })}
              onChange={(e) => {
                const val = Number(e.target.value);
                onUpdateField(idx, { ...field, col_span: Number.isFinite(val) && val >= 1 && val < 12 ? val : undefined });
              }}
            >
              <option value="12">{__('Full width (12/12)')}</option>
              <option value="6">{__('1/2 width (6/12)')}</option>
              <option value="4">{__('1/3 width (4/12)')}</option>
              <option value="8">{__('2/3 width (8/12)')}</option>
              {hasCustomSpan && <option value={String(currentSpan)}>{__('{{cols}}/12 width', { cols: currentSpan })}</option>}
            </select>
          </label>
          {field.kind === 'select' && (
            <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700 sm:col-span-12">
              <span>{__('Options')}</span>
              <input
                type="text"
                className={ADMIN_CONTROL_CLASS}
                value={optionBuffer ?? (field.options ?? []).join(', ')}
                aria-label={__('Field options {{value1}}', { value1: idx + 1 })}
                placeholder={__('Option 1, Option 2')}
                onChange={(e) => {
                  const opts = e.target.value.split(',').map((s) => s.trim()).filter(Boolean);
                  onOptionBufferChange(uid, e.target.value, opts);
                }}
              />
            </label>
          )}
        </div>
      )}
    </div>
  );
}
