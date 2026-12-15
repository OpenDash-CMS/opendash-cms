import { useState, type Dispatch, type SetStateAction } from 'react';
import type { AdminLocaleState } from '../../api/locales.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import type {
  EffectiveTermEditorConfig,
  TaxonomyTerm,
  TermSeoInput,
} from '../../api/taxonomy.ts';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, _x } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { MediaPicker } from '../media/MediaPicker.tsx';
import { TermMetaFieldGroups } from './TermMetaFieldGroups.tsx';
import { TermSeoFields } from './TermSeoFields.tsx';
import { fieldClass, selectClass, slugFromName, type FormValues } from './termEditHelpers.ts';

interface TermEditFormFieldsProps {
  form: FormValues;
  setForm: Dispatch<SetStateAction<FormValues>>;
  manualSlug: boolean;
  setManualSlug: (value: boolean) => void;
  sortOrderText: string;
  setSortOrderText: (value: string) => void;
  advancedOpen: boolean;
  setAdvancedOpen: (open: boolean) => void;
  busy: boolean;
  canEditCore: boolean;
  isAdmin: boolean;
  hierarchical: boolean;
  mode: 'new' | 'edit';
  localeState: AdminLocaleState;
  activeTermLocale: string;
  setSelectedLocale: (code: string) => void;
  parentOptions: TaxonomyTerm[];
  editorConfig: EffectiveTermEditorConfig | null;
  values: Record<string, unknown>;
  fieldErrors: Record<string, string>;
  valuesBaseline: Record<string, unknown>;
  setValues: (values: Record<string, unknown>) => void;
  siteTimezone: string;
  csrfToken: string | null;
  seo: TermSeoInput;
  setSeo: (seo: TermSeoInput) => void;
  conflict: boolean;
  latest: TaxonomyTerm | null;
  onInspectConflict: () => Promise<void>;
  onContinueWithLatest: () => Promise<void>;
  onApiError: (error: unknown, fallback: string) => void;
}

/** Core term fields, featured image, custom field groups, disclosure-grouped order/SEO, and conflict alert. */
export function TermEditFormFields({
  form,
  setForm,
  manualSlug,
  setManualSlug,
  sortOrderText,
  setSortOrderText,
  advancedOpen,
  setAdvancedOpen,
  busy,
  canEditCore,
  isAdmin,
  hierarchical,
  mode,
  localeState,
  activeTermLocale,
  setSelectedLocale,
  parentOptions,
  editorConfig,
  values,
  fieldErrors,
  valuesBaseline,
  setValues,
  siteTimezone,
  csrfToken,
  seo,
  setSeo,
  conflict,
  latest,
  onInspectConflict,
  onContinueWithLatest,
  onApiError,
}: TermEditFormFieldsProps) {
  const [pickerOpen, setPickerOpen] = useState(false);
  return (
    <>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-name">
          <span>{__('Name *')}</span>
          <input
            id="term-name"
            className={fieldClass}
            maxLength={120}
            required
            disabled={busy || !canEditCore}
            value={form.name}
            onChange={e =>
              setForm(prev => ({
                ...prev,
                name: e.target.value,
                slug: manualSlug ? prev.slug : slugFromName(e.target.value),
              }))
            }
          />
        </label>
        <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-slug">
          <span>{__('Slug *')}</span>
          <input
            id="term-slug"
            className={fieldClass}
            maxLength={64}
            required
            pattern="[a-z](?:[a-z0-9]|-)*"
            disabled={busy || !canEditCore}
            value={form.slug}
            onChange={e => {
              setManualSlug(true);
              setForm(prev => ({ ...prev, slug: e.target.value }));
            }}
          />
        </label>
      </div>

      <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-description">
        <span>{__('Description')}</span>
        <textarea
          id="term-description"
          rows={2}
          maxLength={400}
          disabled={busy || !canEditCore}
          className={`${ADMIN_CONTROL_CLASS} !h-auto py-2`}
          value={form.description}
          onChange={e => setForm(prev => ({ ...prev, description: e.target.value }))}
        />
      </label>

      {localeState.hasMultipleLocales && (
        <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-locale">
          <span>{__('Language')}</span>
          <select
            id="term-locale"
            className={selectClass}
            value={activeTermLocale}
            disabled={mode !== 'new' || busy || !canEditCore}
            onChange={e => {
              setSelectedLocale(e.target.value);
              setForm(prev => ({ ...prev, parentId: '' }));
            }}
            data-testid="term-locale-select"
          >
            {localeState.allLocales.map(loc => (
              <option key={loc.code} value={loc.code}>
                {metadataLabel(loc, 'label', loc.label)} ({loc.code})
              </option>
            ))}
          </select>
        </label>
      )}

      {hierarchical && (
        <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-parent">
          <span>{__('Parent term')}</span>
          <select
            id="term-parent"
            className={selectClass}
            value={form.parentId}
            disabled={busy || !canEditCore}
            onChange={e => setForm(prev => ({ ...prev, parentId: e.target.value }))}
          >
            <option value="">{__('None (root term)')}</option>
            {parentOptions.map(term => (
              <option key={term.id} value={term.id}>
                {term.name} (#{term.id})
              </option>
            ))}
          </select>
          <span className="text-xs font-normal text-zinc-500">
            {__('Cannot select a descendant or move a branch beyond 8 levels.')}
          </span>
        </label>
      )}

      <div className="space-y-2" data-testid="term-featured-image-field">
        <div className="text-sm font-medium text-zinc-800">{__('Featured image')}</div>
        {form.featuredImageId ? (
          <div className="flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-zinc-50/50 p-3">
            <img
              src={mediaThumbnailUrl(form.featuredImageId)}
              alt={__('Featured image')}
              className="h-20 w-20 rounded-md border border-zinc-200 bg-white object-cover"
            />
            <div className="flex flex-wrap items-center gap-2">
              <AdminButton
                type="button"
                variant="secondary"
                size="sm"
                disabled={busy || !canEditCore}
                onClick={() => setPickerOpen(true)}
              >
                {__('Change image')}
              </AdminButton>
              <AdminButton
                type="button"
                variant="secondary"
                size="sm"
                disabled={busy || !canEditCore}
                onClick={() => setForm(prev => ({ ...prev, featuredImageId: '' }))}
              >
                {_x('Remove image', 'taxonomy.remove_featured_image')}
              </AdminButton>
            </div>
          </div>
        ) : (
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            disabled={busy || !canEditCore}
            onClick={() => setPickerOpen(true)}
          >
            {__('Choose or upload image')}
          </AdminButton>
        )}
      </div>

      {editorConfig && (
        <TermMetaFieldGroups
          config={editorConfig}
          values={values}
          fieldErrors={fieldErrors}
          savedValues={valuesBaseline}
          disabled={busy}
          csrfToken={csrfToken}
          locale={activeTermLocale || null}
          siteTimezone={siteTimezone}
          onChange={setValues}
          onApiError={onApiError}
        />
      )}

      <details
        data-testid="term-advanced-disclosure"
        open={advancedOpen}
        onToggle={e => setAdvancedOpen(e.currentTarget.open)}
        className="group rounded-lg border border-zinc-200 bg-white"
      >
        <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-2.5 text-xs font-semibold text-zinc-800 select-none focus-visible:outline-2 focus-visible:outline-od-accent [&::-webkit-details-marker]:hidden">
          <span>{__('Order & SEO options')}</span>
          <span className="text-[11px] font-normal text-zinc-500">
            {advancedOpen ? __('Hide') : __('Show')}
          </span>
        </summary>
        <div className="space-y-4 border-t border-zinc-200 p-3">
          <label className="flex flex-col gap-1 text-sm font-medium text-zinc-800" htmlFor="term-sort-order">
            <span>{__('Sort order')}</span>
            <input
              id="term-sort-order"
              type="text"
              inputMode="numeric"
              className={fieldClass}
              disabled={busy || !canEditCore}
              value={sortOrderText}
              onChange={e => {
                const raw = e.target.value;
                setSortOrderText(raw);
                if (raw.trim() !== '' && Number.isFinite(Number(raw))) {
                  setForm(prev => ({ ...prev, sortOrder: Math.trunc(Number(raw)) }));
                }
              }}
              onBlur={() => setSortOrderText(String(form.sortOrder))}
            />
          </label>
          <TermSeoFields
            value={seo}
            disabled={busy}
            csrfToken={csrfToken}
            editorRestricted={!isAdmin}
            onChange={setSeo}
            onApiError={onApiError}
          />
        </div>
      </details>

      {conflict && (
        <AdminAlert tone="warning" className="space-y-2">
          <p>{__('Server data changed (412/409). Your edits are retained.')}</p>
          {!latest ? (
            <AdminButton
              type="button"
              variant="secondary"
              size="sm"
              disabled={busy}
              onClick={() => void onInspectConflict()}
            >
              {__('Load latest version to compare')}
            </AdminButton>
          ) : (
            <>
              <p className="text-xs">
                {__('Server version: v{{version}} · {{name}} · /{{slug}}', {
                  version: latest.version,
                  name: latest.name,
                  slug: latest.slug,
                })}
              </p>
              <AdminButton
                type="button"
                variant="secondary"
                size="sm"
                disabled={busy}
                onClick={() => void onContinueWithLatest()}
              >
                {__('Continue with v{{version}} (retain edited fields)', { version: latest.version })}
              </AdminButton>
            </>
          )}
        </AdminAlert>
      )}
      {pickerOpen && (
        <MediaPicker
          mode="image"
          acceptKind="image"
          selectedIds={form.featuredImageId ? [form.featuredImageId] : []}
          csrfToken={csrfToken}
          maxItems={1}
          onApply={ids => {
            setForm(prev => ({ ...prev, featuredImageId: ids[0] ?? '' }));
            setPickerOpen(false);
          }}
          onClose={() => setPickerOpen(false)}
          onError={onApiError}
        />
      )}
    </>
  );
}
