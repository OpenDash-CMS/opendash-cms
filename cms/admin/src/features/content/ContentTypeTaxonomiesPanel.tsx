import React from 'react';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { LoadedTaxonomyState } from './contentTypeDraftHelpers.ts';

interface ContentTypeTaxonomiesPanelProps {
  activeType: OwnedContentTypeWithSettings;
  unsupportedTaxonomies: boolean;
  canEditTaxonomies: boolean;
  taxonomyLoaded: LoadedTaxonomyState | null;
  taxonomyDraft: string[];
  taxonomyChanged: boolean;
  taxonomyBusy: boolean;
  savingSettings: boolean;
  csrfToken: string | null;
  selectedScope: string | null;
  taxonomyNotice: string;
  taxonomyError: string;
  onChangeDraft: (next: string[]) => void;
  onClearAll: () => void;
  onSubmit: (event: React.FormEvent) => void;
  onRebase: () => void;
  onDiscard: () => void;
}

export const ContentTypeTaxonomiesPanel: React.FC<ContentTypeTaxonomiesPanelProps> = ({
  activeType,
  unsupportedTaxonomies,
  canEditTaxonomies,
  taxonomyLoaded,
  taxonomyDraft,
  taxonomyChanged,
  taxonomyBusy,
  savingSettings,
  csrfToken,
  selectedScope,
  taxonomyNotice,
  taxonomyError,
  onChangeDraft,
  onClearAll,
  onSubmit,
  onRebase,
  onDiscard,
}) => {
  useI18n();
  const typeLabel = metadataLabel(activeType.descriptor, 'label', activeType.descriptor.label);

  return (
    <AdminSubPanel as="section" className="space-y-4" aria-label={__("Taxonomies applicable to the content type")}>
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__("Applicable taxonomies")}</h3>
          <p className="mt-1 text-sm text-zinc-600">
            {__("Select taxonomies that may be associated with")}{' '}{typeLabel}
            {__(". Clearing a selection does not delete saved associations.")}
          </p>
        </div>
        {!unsupportedTaxonomies && canEditTaxonomies && taxonomyLoaded && taxonomyDraft.length > 0 && (
          <AdminButton
            variant="ghost"
            size="sm"
            disabled={taxonomyBusy || savingSettings}
            onClick={onClearAll}
          >
            {__("Clear all")}
          </AdminButton>
        )}
      </div>

      {unsupportedTaxonomies ? (
        <p className="text-sm text-zinc-600">{__("Patterns and internal sections do not support taxonomies.")}</p>
      ) : !taxonomyLoaded ? (
        <p role="status" className="text-sm text-zinc-600">{_x("Loading applicable taxonomies…", "feature.content")}</p>
      ) : (
        <form className="space-y-3.5" onSubmit={onSubmit}>
          <div className="grid gap-2.5 sm:grid-cols-2">
            {taxonomyLoaded.available
              .filter(def => (def.provider_status === 'active' && def.declaration_state === 'declared') || taxonomyDraft.includes(def.key))
              .map(def => (
                <label
                  key={def.key}
                  className="flex items-start gap-2.5 rounded-lg border border-zinc-200 bg-white p-3 text-sm text-zinc-700 hover:border-zinc-300"
                >
                  <input
                    type="checkbox"
                    checked={taxonomyDraft.includes(def.key)}
                    disabled={
                      !canEditTaxonomies ||
                      !csrfToken ||
                      taxonomyBusy ||
                      savingSettings ||
                      (!taxonomyDraft.includes(def.key) && (def.provider_status !== 'active' || def.declaration_state !== 'declared'))
                    }
                    className={`mt-0.5 ${ADMIN_CHECKBOX_CLASS}`}
                    onChange={event => {
                      const next = event.target.checked
                        ? Array.from(new Set([...taxonomyDraft, def.key]))
                        : taxonomyDraft.filter(value => value !== def.key);
                      onChangeDraft(next);
                    }}
                  />
                  <span>
                    <strong className="block font-medium text-zinc-900">{metadataLabel(def, 'label', def.label)}</strong>
                    <code className="rounded bg-zinc-100 px-1 py-0.5 font-mono text-xs text-zinc-700">{def.key}</code> ·{' '}
                    <span className="text-xs text-zinc-500">{def.hierarchical ? __("Hierarchical") : __("Non-hierarchical")}</span>
                    {(def.provider_status !== 'active' || def.declaration_state !== 'declared') && (
                      <span className="mt-0.5 block text-xs text-amber-700">
                        {__("The provider is inactive or its declaration was withdrawn; saved selections are retained.")}
                      </span>
                    )}
                  </span>
                </label>
              ))}
            {taxonomyDraft
              .filter(key => !taxonomyLoaded.available.some(def => def.key === key))
              .map(key => (
                <label key={key} className="flex items-start gap-2.5 rounded-lg border border-amber-300 bg-amber-50/50 p-3 text-sm text-amber-950">
                  <input
                    type="checkbox"
                    checked
                    disabled={!canEditTaxonomies || taxonomyBusy || savingSettings}
                    className={`mt-0.5 ${ADMIN_CHECKBOX_CLASS}`}
                    onChange={() => onChangeDraft(taxonomyDraft.filter(value => value !== key))}
                  />
                  <span>{key} {__("— Taxonomy no longer exists in the current list. Clear the selection to remove the saved key.")}</span>
                </label>
              ))}
          </div>

          {!canEditTaxonomies && (
            <p className="text-xs text-zinc-500">{__("Only administrators can change taxonomies; patterns do not support them.")}</p>
          )}
          {taxonomyChanged && (
            <p className="text-xs text-zinc-500" role="status">
              {selectedScope
                ? __("Unsaved taxonomy selections are kept in this session's memory by account, site and content type when you navigate or sign in again. Reloading the page clears the draft.")
                : __("Unsaved selections will be lost when leaving the screen or when your session expires; drafts can only be retained when the site and account are identified.")}
            </p>
          )}
          {taxonomyNotice && <AdminAlert tone="info">{taxonomyNotice}</AdminAlert>}
          {taxonomyLoaded.stale && (
            <AdminAlert tone="warning" className="space-y-2">
              <p role="alert">{__("The CPT version/schema or taxonomy configuration changed. Your selection is retained; do not save with the old CAS token.")}</p>
              <AdminButton
                variant="secondary"
                size="sm"
                disabled={taxonomyBusy || savingSettings || !csrfToken}
                onClick={onRebase}
              >
                {__("Review server version and keep current selections")}
              </AdminButton>
            </AdminAlert>
          )}
          {taxonomyError && <AdminAlert tone="error">{taxonomyError}</AdminAlert>}
          <div className="flex flex-wrap gap-2">
            <AdminButton
              type="submit"
              variant="primary"
              size="md"
              disabled={!canEditTaxonomies || !taxonomyChanged || taxonomyBusy || savingSettings || !csrfToken || taxonomyLoaded.stale}
            >
              {taxonomyBusy ? __("Saving…") : __("Save applicable taxonomies")}
            </AdminButton>
            <AdminButton
              variant="secondary"
              size="md"
              disabled={!taxonomyChanged || taxonomyBusy || savingSettings}
              onClick={onDiscard}
            >
              {__("Discard unsaved selections")}
            </AdminButton>
          </div>
        </form>
      )}
      {!taxonomyLoaded && taxonomyError && <AdminAlert tone="error">{taxonomyError}</AdminAlert>}
    </AdminSubPanel>
  );
};
