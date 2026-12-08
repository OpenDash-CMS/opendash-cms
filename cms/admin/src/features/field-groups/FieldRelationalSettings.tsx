import React from 'react';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { TaxonomyDefinition } from '../../api/taxonomy.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import type { FieldSpec, TermPickerStyle } from '../../fields/types.ts';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';

interface FieldRelationalSettingsProps {
  field: FieldSpec;
  disabled?: boolean;
  canSyncEntryTerms: boolean;
  contentTypes: readonly OwnedContentTypeWithSettings[];
  taxonomies: readonly TaxonomyDefinition[];
  onUpdate: (patch: Partial<FieldSpec>) => void;
}

export const FieldRelationalSettings: React.FC<FieldRelationalSettingsProps> = ({
  field,
  disabled = false,
  canSyncEntryTerms,
  contentTypes,
  taxonomies,
  onUpdate,
}) => {
  if (field.type === 'entry_ref') {
    const selected = field.target_types ?? [];
    const activeCpts = contentTypes.filter(
      ct => ct.descriptor.key !== 'pattern' && ct.descriptor.key !== 'section',
    );
    const knownKeys = new Set(activeCpts.map(ct => ct.descriptor.key));
    const unknownSelected = selected.filter(k => k !== '*' && !knownKeys.has(k));
    const isWildcard = selected.includes('*');

    const toggleCpt = (key: string, checked: boolean) => {
      const cleaned = selected.filter(item => item !== '*');
      const next = checked
        ? Array.from(new Set([...cleaned, key]))
        : cleaned.filter(item => item !== key);
      onUpdate({ target_types: next });
    };

    return (
      <div className="space-y-3">
        <div className="space-y-1.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-xs font-medium text-zinc-700">{__("Target content types")}</span>
            <label className="inline-flex items-center gap-1.5 text-xs text-zinc-700">
              <input
                type="checkbox"
                className={ADMIN_CHECKBOX_CLASS}
                checked={isWildcard}
                disabled={disabled}
                onChange={e => onUpdate({ target_types: e.target.checked ? ['*'] : ['post'] })}
              />
              <span>{__("All content types (*)")}</span>
            </label>
          </div>
          {!isWildcard && (
            <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2 md:grid-cols-3">
              {activeCpts.map(ct => {
                const key = ct.descriptor.key;
                const checked = selected.includes(key);
                return (
                  <label
                    key={key}
                    className="flex cursor-pointer items-center gap-2 rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-xs text-zinc-800 hover:border-zinc-300"
                  >
                    <input
                      type="checkbox"
                      className={ADMIN_CHECKBOX_CLASS}
                      checked={checked}
                      disabled={disabled}
                      onChange={e => toggleCpt(key, e.target.checked)}
                    />
                    <span className="truncate">{metadataLabel(ct.descriptor, 'label', ct.descriptor.label)} ({key})</span>
                  </label>
                );
              })}
            </div>
          )}
          {unknownSelected.length > 0 && (
            <div className="flex flex-wrap items-center gap-1.5 pt-1">
              {unknownSelected.map(missingKey => (
                <span
                  key={missingKey}
                  className="inline-flex items-center gap-1 rounded-full border border-amber-300 bg-amber-50 px-2 py-0.5 text-xs text-amber-900"
                >
                  <span>{missingKey}</span>
                  <AdminButton
                    type="button"
                    size="sm"
                    variant="ghost"
                    disabled={disabled}
                    aria-label={__("Remove {{value1}}", { value1: missingKey })}
                    onClick={() => onUpdate({ target_types: selected.filter(item => item !== missingKey) })}
                    className="h-5 px-1 text-amber-900"
                  >
                    ×
                  </AdminButton>
                </span>
              ))}
            </div>
          )}
        </div>

        <label className="inline-flex items-center gap-2 text-xs text-zinc-700">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={Boolean(field.multiple)}
            disabled={disabled}
            onChange={e => onUpdate({ multiple: e.target.checked })}
          />
          <span>{__("Allow multiple entries")}</span>
        </label>
      </div>
    );
  }

  if (field.type === 'term_ref') {
    const currentTax = field.taxonomy ?? '';
    const hasCurrentTax = Boolean(currentTax) && taxonomies.some(t => t.key === currentTax);

    return (
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Taxonomy")}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={currentTax}
            disabled={disabled}
            onChange={e => onUpdate({ taxonomy: e.target.value || undefined })}
          >
            <option value="">{__("— Select taxonomy —")}</option>
            {currentTax && !hasCurrentTax && (
              <option value={currentTax}>{currentTax} ({__("unavailable")})</option>
            )}
            {taxonomies.map(tax => (
              <option key={tax.key} value={tax.key}>
                {metadataLabel(tax, 'label', tax.label)} ({tax.key})
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Picker UI style")}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={field.picker_style ?? 'auto'}
            disabled={disabled}
            onChange={e => onUpdate({ picker_style: e.target.value as TermPickerStyle })}
          >
            <option value="auto">{__("Auto (follows taxonomy)")}</option>
            <option value="checklist">{__("Checklist")}</option>
            <option value="tags">{__("Tag input")}</option>
            <option value="select">{__("Dropdown select")}</option>
            <option value="radio">{__("Radio buttons")}</option>
          </select>
        </label>
        <label className="flex items-center gap-1.5 self-end pb-2 text-xs text-zinc-700">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={Boolean(field.multiple)}
            disabled={disabled}
            onChange={e => onUpdate({ multiple: e.target.checked })}
          />
          <span>{__("Multiple terms")}</span>
        </label>
        <label className="flex items-center gap-1.5 self-end pb-2 text-xs text-zinc-700">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={Boolean(field.sync_entry_terms)}
            disabled={disabled || !canSyncEntryTerms}
            onChange={e => onUpdate({ sync_entry_terms: e.target.checked })}
          />
          <span>{__("Sync to entry taxonomy")}</span>
        </label>
      </div>
    );
  }

  return null;
};
