import React from 'react';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { ADMIN_CONTROL_CLASS, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';

export interface SingleEditHeaderBarProps {
  listHref: string;
  listLabel: string;
  entryTitle: string;
  publicationPolicy: 'draft_publish' | 'immediate';
  persistedStatus: 'draft' | 'published';
  trashed: boolean;
  dirty: boolean;
  saving: boolean;
  canSave: boolean;
  canDiscard: boolean;
  hasStaleConflict: boolean;
  primaryActionLabel: string;
  publicUrl: string | null;
  previewLabel: string;
  onSavePrimary: () => void;
  onDiscardChanges: () => void;
}

/** Sticky Style A top action bar rendered inside Single Edit `core:header_bar`. */
export const SingleEditHeaderBar: React.FC<SingleEditHeaderBarProps> = ({
  listHref,
  listLabel,
  entryTitle,
  publicationPolicy,
  persistedStatus,
  trashed,
  dirty,
  saving,
  canSave,
  canDiscard,
  hasStaleConflict,
  primaryActionLabel,
  publicUrl,
  previewLabel,
  onSavePrimary,
  onDiscardChanges,
}) => {
  const statusBadge = trashed ? (
    <AdminBadge tone="danger">{__('In Trash')}</AdminBadge>
  ) : publicationPolicy === 'immediate' ? (
    <AdminBadge tone="success">{__('Live')}</AdminBadge>
  ) : persistedStatus === 'published' ? (
    <AdminBadge tone="success">{__('Published')}</AdminBadge>
  ) : (
    <AdminBadge tone="neutral">{__('Draft')}</AdminBadge>
  );

  return (
    <header
      data-testid="single-edit-header-bar"
      className="sticky top-0 z-20 -mx-1 rounded-xl border border-zinc-200 bg-zinc-50/95 px-3 py-2.5 backdrop-blur-sm sm:px-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2">
          <a
            href={listHref}
            data-testid="single-edit-back-link"
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent"
          >
            <span aria-hidden="true">←</span>
            <span>{listLabel}</span>
          </a>
          <h2 className="min-w-0 max-w-full truncate text-sm font-semibold text-zinc-950 sm:text-base">
            {entryTitle.trim() || __('(Untitled)')}
          </h2>
          {statusBadge}
          {dirty && (
            <AdminBadge tone="warning" data-testid="single-edit-dirty-badge">
              {__('Unsaved changes')}
            </AdminBadge>
          )}
          {hasStaleConflict && (
            <AdminBadge tone="danger" data-testid="single-edit-conflict-badge">
              {__('Conflict (412)')}
            </AdminBadge>
          )}
        </div>

        <div className="flex shrink-0 flex-wrap items-center gap-2">
          {publicUrl && (
            <a
              href={publicUrl}
              target="_blank"
              rel="noopener noreferrer"
              data-testid="single-edit-preview-link"
              className="inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent"
            >
              {previewLabel}
            </a>
          )}
          <AdminButton
            variant="ghost"
            size="sm"
            data-testid="single-edit-discard-btn"
            disabled={!canDiscard}
            onClick={onDiscardChanges}
          >
            {__('Discard changes')}
          </AdminButton>
          <AdminButton
            variant="primary"
            size="sm"
            data-testid="single-edit-header-save-btn"
            loading={saving}
            disabled={!canSave}
            onClick={onSavePrimary}
          >
            {saving ? __('Saving...') : primaryActionLabel}
          </AdminButton>
        </div>
      </div>
    </header>
  );
};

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
