import React from 'react';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { ADMIN_CONTROL_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';

export const SingleEditTrashedGuard: React.FC<{
  reason: string;
  listHashPrefix: string;
  onNavigateHash: (hash: string) => void;
}> = ({ reason, listHashPrefix, onNavigateHash }) => (
  <div
    className="max-w-xl space-y-3 rounded-xl border border-amber-200 bg-amber-50 p-5 text-sm text-amber-950"
    role="alert"
    data-testid="single-edit-trashed-guard"
  >
    <p className="font-semibold">{__('This entry is not available for direct editing')}</p>
    <p className="text-xs leading-5 text-amber-900">{reason}</p>
    <p className="text-xs text-amber-800">
      {__('If the entry is in Trash, restore it from the Trash view first. Any authorized unsaved draft in this session has been preserved.')}
    </p>
    <div className="flex flex-wrap gap-2 pt-1">
      <AdminButton
        variant="primary"
        size="sm"
        data-testid="single-edit-open-trash-btn"
        onClick={() => onNavigateHash(`${listHashPrefix}?status=trash`)}
      >
        {__('Open Trash')}
      </AdminButton>
      <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(listHashPrefix)}>
        {__('Back to list')}
      </AdminButton>
    </div>
  </div>
);

export const SingleEditTemplateSelector: React.FC<{
  typeKey: string;
  selectedThemeKey: string | null;
  templateChoices: Array<{ key: string; label: string }>;
  disabled: boolean;
  dirty: boolean;
  onChange: (choice: string | null) => void;
}> = ({ typeKey, selectedThemeKey, templateChoices, disabled, dirty, onChange }) => (
  <div className="space-y-1.5" data-testid="theme-template-selection">
    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700" htmlFor="entry-theme-selector">
      <span>{typeKey === 'page' ? __('Page Template / Layout') : __('Custom Single Template')}</span>
      <select
        id="entry-theme-selector"
        className={ADMIN_CONTROL_CLASS}
        value={selectedThemeKey ?? ''}
        disabled={disabled}
        onChange={event => onChange(event.target.value || null)}
      >
        <option value="">{__('Theme default')}</option>
        {templateChoices.map(choice => (
          <option key={choice.key} value={choice.key}>
            {metadataLabel(choice, 'label', choice.label)}
          </option>
        ))}
        {selectedThemeKey && !templateChoices.some(choice => choice.key === selectedThemeKey) && (
          <option value={selectedThemeKey}>
            {selectedThemeKey} {__('(no longer provided by current theme — preserved)')}
          </option>
        )}
      </select>
    </label>
    {dirty && <p className="text-xs font-medium text-amber-700">{__('● Unsaved')}</p>}
  </div>
);
