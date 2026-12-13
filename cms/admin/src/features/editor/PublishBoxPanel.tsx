import { useSiteTimezone } from '../../fields/useSiteTimezone.ts';
import { formatDateTimeForSiteTz, parseSiteTzToUtcIso } from '../../fields/helpers.ts';
import React, { useEffect, useState } from 'react';
import { __, _x } from '../../i18n/index.tsx';
import { formatDateTime } from '../../i18n/format.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';

export interface PublishBoxActionState {
  showSaveDraft: boolean;
  saveDraftLabel: string;
  primaryLabel: string;
  primaryIntent: 'draft' | 'published' | undefined;
}

export function resolvePublishBoxActionState({
  entryId,
  isDraftPublish,
  persistedStatus,
  pendingStatus,
}: {
  entryId: number | null;
  isDraftPublish: boolean;
  persistedStatus: 'draft' | 'published';
  pendingStatus: 'draft' | 'published';
}): PublishBoxActionState {
  const saveDraftLabel = _x('Save draft', 'feature.editor');
  if (!isDraftPublish) {
    return {
      showSaveDraft: false,
      saveDraftLabel,
      primaryLabel: entryId === null ? __('Publish now') : __('Save changes'),
      primaryIntent: undefined,
    };
  }
  if (persistedStatus === 'draft' && pendingStatus === 'draft') {
    return {
      showSaveDraft: true,
      saveDraftLabel,
      primaryLabel: __('Publish'),
      primaryIntent: 'published',
    };
  }
  if (persistedStatus === 'published' && pendingStatus === 'draft') {
    return {
      showSaveDraft: false,
      saveDraftLabel,
      primaryLabel: saveDraftLabel,
      primaryIntent: 'draft',
    };
  }
  if (persistedStatus === 'published' && pendingStatus === 'published') {
    return {
      showSaveDraft: false,
      saveDraftLabel,
      primaryLabel: __('Update'),
      primaryIntent: 'published',
    };
  }
  return {
    showSaveDraft: false,
    saveDraftLabel,
    primaryLabel: __('Publish'),
    primaryIntent: 'published',
  };
}

export interface PublishBoxPanelProps {
  entryId: number | null;
  publicationStatus: 'draft' | 'published';
  persistedStatus?: 'draft' | 'published';
  isDraftPublish: boolean;
  isPublic: boolean;
  publicUrl?: string | null;
  draftPreviewPath?: string | null;
  createdAt?: string | null;
  updatedAt?: string | null;
  onCreatedAtChange?: (isoUtc: string | null) => void;
  onUpdatedAtChange?: (isoUtc: string | null) => void;
  revisionsControlNode?: React.ReactNode;
  onPublicationStatusChange: (status: 'draft' | 'published') => void;
  onSave: (intent?: 'draft' | 'published') => void;
  onDelete?: () => void;
  onDiscard?: () => void;
  canDiscard?: boolean;
  hasStaleConflict?: boolean;
  saving: boolean;
  dirty: boolean;
}

function parseUtcTimestamp(raw?: string | null): Date | null {
  if (!raw) return null;
  const iso = raw.includes('T') ? raw : `${raw.replace(' ', 'T')}Z`;
  const parsed = new Date(iso);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

function formatTimestamp(raw: string | null | undefined, timeZone: string): string {
  const parsed = parseUtcTimestamp(raw);
  if (!parsed) return raw || __('On save');
  return formatDateTime(parsed, {
    timeZone: timeZone || 'UTC',
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export const PublishBoxPanel: React.FC<PublishBoxPanelProps> = ({
  entryId,
  publicationStatus,
  persistedStatus = 'draft',
  isDraftPublish,
  isPublic,
  publicUrl,
  draftPreviewPath,
  createdAt,
  updatedAt,
  onCreatedAtChange,
  onUpdatedAtChange,
  revisionsControlNode,
  onPublicationStatusChange,
  onSave,
  onDelete,
  onDiscard,
  canDiscard = false,
  hasStaleConflict = false,
  saving,
  dirty,
}) => {
  const siteTimezone = useSiteTimezone();
  const [editingStatus, setEditingStatus] = useState(false);
  const [draftStatus, setDraftStatus] = useState<'draft' | 'published'>(publicationStatus);
  const [statusBeforeEdit, setStatusBeforeEdit] = useState<'draft' | 'published'>(publicationStatus);
  const [editingCreatedAt, setEditingCreatedAt] = useState(false);
  const [createdBeforeEdit, setCreatedBeforeEdit] = useState<string | null>(createdAt ?? null);
  const [editingUpdatedAt, setEditingUpdatedAt] = useState(false);
  const [updatedBeforeEdit, setUpdatedBeforeEdit] = useState<string | null>(updatedAt ?? null);

  useEffect(() => {
    if (!editingStatus) {
      setDraftStatus(publicationStatus);
    }
  }, [publicationStatus, editingStatus]);

  useEffect(() => {
    if (!dirty) {
      setEditingStatus(false);
      setEditingCreatedAt(false);
      setEditingUpdatedAt(false);
    }
  }, [dirty, entryId]);

  const toDatetimeLocalValue = (raw?: string | null) =>
    formatDateTimeForSiteTz(parseUtcTimestamp(raw)?.toISOString() ?? new Date().toISOString(), siteTimezone);
  const fromDatetimeLocalValue = (raw: string) => parseSiteTzToUtcIso(raw, siteTimezone) || null;

  const pendingStatus = editingStatus ? draftStatus : publicationStatus;
  const actionState = resolvePublishBoxActionState({
    entryId,
    isDraftPublish,
    persistedStatus,
    pendingStatus,
  });

  const linkClass =
    'inline-flex h-8 items-center justify-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50';
  const selectClass =
    'h-8 min-w-0 flex-1 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus:border-od-accent focus:outline-none focus-visible:outline-2 focus-visible:outline-od-accent';

  return (
    <div className="space-y-3.5">
      {(dirty || hasStaleConflict) && (
        <div className="flex flex-wrap items-center gap-1.5">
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
      )}
      {(actionState.showSaveDraft || draftPreviewPath || publicUrl) && (
        <div className="flex min-w-0 flex-wrap items-center justify-between gap-2">
          {actionState.showSaveDraft ? (
            <AdminButton
              variant="secondary"
              size="sm"
              data-testid="publish-box-save-draft"
              onClick={() => onSave('draft')}
              disabled={saving}
            >
              {saving ? __('Saving...') : actionState.saveDraftLabel}
            </AdminButton>
          ) : (
            <span />
          )}
          <div className="flex flex-wrap items-center gap-2">
            {draftPreviewPath && (
              <a
                href={draftPreviewPath}
                target="_blank"
                rel="noopener noreferrer"
                data-testid="publish-box-preview-draft"
                className={linkClass}
              >
                {__('Preview draft')}
              </a>
            )}
            {publicUrl && (
              <a
                href={publicUrl}
                target="_blank"
                rel="noopener noreferrer"
                data-testid="publish-box-view-live"
                className={linkClass}
              >
                {__('View live')}
              </a>
            )}
          </div>
        </div>
      )}

      <div className="space-y-2 border-y border-zinc-100 py-2.5 text-xs text-zinc-600">
        {isDraftPublish ? (
          <>
            <div className="flex flex-wrap items-center justify-between gap-1.5">
              <span>
                {__('Status:')}{' '}
                <strong className="font-semibold text-zinc-900">
                  {pendingStatus === 'published' ? __('Published') : __('Draft')}
                </strong>
              </span>
              {!editingStatus && (
                <AdminButton
                  variant="ghost"
                  size="sm"
                  data-testid="publish-box-status-edit"
                  disabled={saving}
                  onClick={() => {
                    setStatusBeforeEdit(publicationStatus);
                    setDraftStatus(publicationStatus);
                    setEditingStatus(true);
                  }}
                  className="h-6 px-1.5 text-xs text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
                >
                  {_x('Edit', 'shell.edit')}
                </AdminButton>
              )}
            </div>
            {editingStatus && (
              <div className="flex flex-wrap items-center gap-1.5 pt-1">
                <select
                  aria-label={__('Publication status')}
                  data-testid="publish-box-status-select"
                  className={selectClass}
                  value={draftStatus}
                  disabled={saving}
                  onChange={e => {
                    const next = e.target.value as 'draft' | 'published';
                    setDraftStatus(next);
                    onPublicationStatusChange(next);
                  }}
                >
                  <option value="draft">{__('Draft')}</option>
                  <option value="published">{__('Published')}</option>
                </select>
                <AdminButton
                  variant="secondary"
                  size="sm"
                  data-testid="publish-box-status-ok"
                  disabled={saving}
                  onClick={() => setEditingStatus(false)}
                >
                  {__('OK')}
                </AdminButton>
                <AdminButton
                  variant="ghost"
                  size="sm"
                  data-testid="publish-box-status-cancel"
                  disabled={saving}
                  onClick={() => {
                    setDraftStatus(statusBeforeEdit);
                    onPublicationStatusChange(statusBeforeEdit);
                    setEditingStatus(false);
                  }}
                >
                  {__('Cancel')}
                </AdminButton>
              </div>
            )}
          </>
        ) : (
          <div className="space-y-1">
            <div className="flex flex-wrap items-center justify-between gap-1.5">
              <span>{__('Status:')}</span>
              <AdminBadge tone="success" data-testid="publish-box-immediate-badge">
                {__('Live (saves immediately)')}
              </AdminBadge>
            </div>
            <p className="text-[11px] leading-4 text-zinc-500">
              {__('Saves go live immediately without a separate draft step.')}
            </p>
          </div>
        )}

        <div className="flex min-w-0 flex-wrap items-center justify-between gap-1.5">
          <span>
            {__('Visibility:')}{' '}
            <strong className="font-semibold text-zinc-900">
              {isPublic ? __('Public') : __('Private')}
            </strong>
          </span>
        </div>

        <div className="space-y-1.5">
          <div className="flex min-w-0 flex-wrap items-center justify-between gap-1.5">
            <span className="min-w-0">
              {__('Created:')}{' '}
              <strong className="font-medium tabular-nums text-zinc-800">
                {formatTimestamp(createdAt, siteTimezone)}
              </strong>
            </span>
            {onCreatedAtChange && !editingCreatedAt && (
              <AdminButton
                variant="ghost"
                size="sm"
                data-testid="publish-box-date-edit"
                disabled={saving}
                onClick={() => {
                  setCreatedBeforeEdit(createdAt ?? null);
                  setEditingCreatedAt(true);
                }}
                className="h-6 shrink-0 px-1.5 text-xs text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
              >
                {_x('Edit', 'shell.edit')}
              </AdminButton>
            )}
          </div>
          {editingCreatedAt && onCreatedAtChange && (
            <div className="flex min-w-0 flex-wrap items-center gap-1.5">
              <input
                type="datetime-local"
                aria-label={__('Created date')}
                className={selectClass}
                value={toDatetimeLocalValue(createdAt)}
                disabled={saving}
                onChange={e => onCreatedAtChange(fromDatetimeLocalValue(e.target.value))}
              />
              <AdminButton
                variant="secondary"
                size="sm"
                data-testid="publish-box-date-ok"
                disabled={saving}
                onClick={() => setEditingCreatedAt(false)}
              >
                {__('OK')}
              </AdminButton>
              <AdminButton
                variant="ghost"
                size="sm"
                data-testid="publish-box-date-cancel"
                disabled={saving}
                onClick={() => {
                  onCreatedAtChange(createdBeforeEdit);
                  setEditingCreatedAt(false);
                }}
              >
                {__('Cancel')}
              </AdminButton>
            </div>
          )}
        </div>

        {entryId !== null && (
          <div className="space-y-1.5">
            <div className="flex min-w-0 flex-wrap items-center justify-between gap-1.5">
              <span className="min-w-0">
                {__('Updated:')}{' '}
                <strong className="font-medium tabular-nums text-zinc-800">
                  {formatTimestamp(updatedAt, siteTimezone)}
                </strong>
              </span>
              {onUpdatedAtChange && !editingUpdatedAt && (
                <AdminButton
                  variant="ghost"
                  size="sm"
                  data-testid="publish-box-updated-edit"
                  disabled={saving}
                  onClick={() => {
                    setUpdatedBeforeEdit(updatedAt ?? null);
                    setEditingUpdatedAt(true);
                  }}
                  className="h-6 shrink-0 px-1.5 text-xs text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
                >
                  {_x('Edit', 'shell.edit')}
                </AdminButton>
              )}
            </div>
            {editingUpdatedAt && onUpdatedAtChange && (
              <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                <input
                  type="datetime-local"
                  aria-label={__('Updated date')}
                  className={selectClass}
                  value={toDatetimeLocalValue(updatedAt)}
                  disabled={saving}
                  onChange={e => onUpdatedAtChange(fromDatetimeLocalValue(e.target.value))}
                />
                <AdminButton
                  variant="secondary"
                  size="sm"
                  data-testid="publish-box-updated-ok"
                  disabled={saving}
                  onClick={() => setEditingUpdatedAt(false)}
                >
                  {__('OK')}
                </AdminButton>
                <AdminButton
                  variant="ghost"
                  size="sm"
                  data-testid="publish-box-updated-cancel"
                  disabled={saving}
                  onClick={() => {
                    onUpdatedAtChange(updatedBeforeEdit);
                    setEditingUpdatedAt(false);
                  }}
                >
                  {__('Cancel')}
                </AdminButton>
              </div>
            )}
          </div>
        )}

        {revisionsControlNode}
      </div>

      <div className="flex min-w-0 flex-wrap items-center justify-between gap-2 pt-0.5">
        <div className="flex flex-wrap items-center gap-1.5">
          {onDelete && (
            <AdminButton
              variant="ghost"
              size="sm"
              disabled={saving}
              onClick={onDelete}
              data-testid="single-edit-move-to-trash"
              className="px-1.5 text-rose-600 hover:bg-rose-50 hover:text-rose-700"
            >
              {__('Move to Trash')}
            </AdminButton>
          )}
          {onDiscard && (
            <AdminButton
              variant="ghost"
              size="sm"
              disabled={!canDiscard}
              onClick={onDiscard}
              data-testid="single-edit-discard-btn"
              className="px-1.5 text-zinc-600 hover:text-zinc-900"
            >
              {__('Discard changes')}
            </AdminButton>
          )}
        </div>
        <AdminButton
          variant="primary"
          size="md"
          data-testid="publish-box-primary-action"
          loading={saving}
          onClick={() => onSave(actionState.primaryIntent)}
        >
          {saving ? __('Saving...') : actionState.primaryLabel}
        </AdminButton>
      </div>
    </div>
  );
};
