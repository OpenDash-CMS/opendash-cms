import React, { useRef, type FormEvent } from 'react';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { TaxonomyDefinition, TaxonomyTerm } from '../../api/taxonomy.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { TaxonomyIdentityFields } from './TaxonomyIdentityFields.tsx';
import { TaxonomySettingsPanel } from './TaxonomySettingsPanel.tsx';
import type { FormValues } from './taxonomyDefinitionsHelpers.ts';

interface TaxonomyEditorPanelProps {
  activeKey: string;
  active: TaxonomyDefinition | null;
  isNew: boolean;
  missingDefinition: boolean;
  form: FormValues;
  types: OwnedContentTypeWithSettings[];
  activeTerms: TaxonomyTerm[];
  busy: boolean;
  loading: boolean;
  canEdit: boolean;
  canDelete: boolean;
  dirty: boolean;
  conflict: boolean;
  csrfToken: string | null;
  onPatch: (patch: Partial<FormValues>) => void;
  onClose: () => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
  onRebase: () => void;
  onDiscard: () => void;
  onDelete: () => void;
}

export const TaxonomyEditorPanel: React.FC<TaxonomyEditorPanelProps> = ({
  activeKey,
  active,
  isNew,
  missingDefinition,
  form,
  types,
  activeTerms,
  busy,
  loading,
  canEdit,
  canDelete,
  dirty,
  conflict,
  csrfToken,
  onPatch,
  onClose,
  onSave,
  onRebase,
  onDiscard,
  onDelete,
}) => {
  useI18n();
  const formRef = useRef<HTMLFormElement>(null);

  useAdminSaveShortcut(
    Boolean(canEdit && !busy && !loading && !conflict && csrfToken && (isNew || dirty)),
    () => formRef.current?.requestSubmit(),
  );

  return (
    <AdminSubPanel as="div" divider={false} className="min-w-0 border-t border-zinc-200 pt-5 lg:border-t-0 lg:pt-0">
      <form ref={formRef} onSubmit={onSave} className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold text-zinc-950">
            {isNew ? __("Create definition") : __("Edit {{value1}}", { value1: active?.key ?? activeKey })}
          </h3>
          <AdminButton type="button" variant="ghost" size="sm" disabled={busy} onClick={onClose}>
            {__("Close")}
          </AdminButton>
        </div>

        <TaxonomyIdentityFields
          key={activeKey}
          form={form}
          isNew={isNew}
          disabled={busy || !canEdit}
          onChange={onPatch}
        />

        <label className="flex items-center gap-2 text-sm text-zinc-800">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={form.hierarchical}
            disabled={busy || !canEdit || active?.owner.kind === 'core'}
            onChange={event => onPatch({ hierarchical: event.target.checked })}
          />
          {__("Allow parent/child hierarchy (up to 8 levels)")}
        </label>

        <label className="flex items-center gap-2 text-sm text-zinc-800">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={form.public}
            disabled={busy || !canEdit}
            onChange={event => onPatch({ public: event.target.checked })}
          />
          {__("Allow public visibility")}
        </label>

        <TaxonomySettingsPanel
          isNew={isNew}
          form={form}
          allContentTypes={types}
          termsForDefaultSelect={activeTerms}
          disabled={busy || !canEdit}
          onPatch={onPatch}
        />

        {active && active.owner.kind !== 'user' && (
          <p className="text-xs text-zinc-500">
            {active.owner.kind === 'core'
              ? __("Core taxonomies retain their key and hierarchy mode.")
              : __("The definition is provider-managed. Only the provider can edit or delete it.")}
          </p>
        )}

        {conflict && (
          <AdminAlert tone="warning" role="alert" className="space-y-2">
            <p>{__("Version is stale. Your input is retained; review the latest version before saving.")}</p>
            <AdminButton variant="secondary" size="sm" disabled={busy || !active} onClick={onRebase}>
              {__("Review latest version and retain edited fields")}
            </AdminButton>
          </AdminAlert>
        )}

        <div className="flex flex-wrap gap-2">
          <AdminButton
            type="submit"
            variant="primary"
            size="md"
            loading={busy}
            disabled={!csrfToken || !canEdit || conflict || (!isNew && !dirty)}
          >
            {busy ? __("Saving…") : __("Save definition")}
          </AdminButton>
          {(dirty || missingDefinition) && (
            <AdminButton type="button" variant="secondary" size="md" disabled={busy} onClick={onDiscard}>
              {__("Discard changes")}
            </AdminButton>
          )}
          {canDelete && (
            <AdminButton variant="danger" disabled={busy || !csrfToken || conflict} onClick={onDelete}>
              {__("Delete")}
            </AdminButton>
          )}
        </div>
      </form>
    </AdminSubPanel>
  );
};
