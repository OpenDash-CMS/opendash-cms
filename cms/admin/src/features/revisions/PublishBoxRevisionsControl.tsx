import React from 'react';
import { __ } from '../../i18n/index.tsx';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { formatRevisionTimestamp, type AutosaveState } from './types.ts';

export interface PublishBoxRevisionsControlProps {
  revisionCount: number | null;
  hasAutosave: boolean;
  autosaveState: AutosaveState;
  disabled?: boolean;
  onOpenHistory: () => void;
}

export const PublishBoxRevisionsControl: React.FC<PublishBoxRevisionsControlProps> = ({
  revisionCount,
  hasAutosave,
  autosaveState,
  disabled = false,
  onOpenHistory,
}) => {
  const statusText =
    autosaveState.status === 'saving'
      ? __('Autosaving…')
      : autosaveState.status === 'saved' && autosaveState.savedAt
        ? __('Autosaved at {{value1}}', {
            value1: formatRevisionTimestamp(autosaveState.savedAt),
          }) + (autosaveState.isStaleBase ? ` · ${__('Stale base version')}` : '')
        : '';

  return (
    <div className="space-y-1">
      <div className="flex flex-wrap items-center justify-between gap-1.5">
        <span className="flex items-center gap-1.5">
          <span>
            {__('Revisions:')}{' '}
            <strong
              className="font-semibold text-zinc-900"
              data-testid="publish-box-revision-count"
            >
              {revisionCount === null ? '—' : revisionCount}
            </strong>
          </span>
          {hasAutosave && <AdminBadge tone="warning">{__('Autosave')}</AdminBadge>}
        </span>
        <AdminButton
          variant="ghost"
          size="sm"
          disabled={disabled}
          onClick={onOpenHistory}
          data-testid="publish-box-open-revisions"
          className="h-6 px-1.5 text-xs text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
        >
          {__('Browse')}
        </AdminButton>
      </div>
      <div
        role="status"
        aria-live="polite"
        data-testid="editor-autosave-status"
        className={
          statusText
            ? autosaveState.status === 'saved'
              ? 'text-[11px] font-medium text-emerald-700'
              : 'text-[11px] text-zinc-600'
            : 'sr-only'
        }
      >
        {statusText}
      </div>
      {autosaveState.status === 'error' && (
        <div
          role="alert"
          data-testid="editor-autosave-error"
          className="text-[11px] font-medium text-rose-700"
        >
          {autosaveState.errorMessage || __('Autosave failed.')}
        </div>
      )}
    </div>
  );
};
