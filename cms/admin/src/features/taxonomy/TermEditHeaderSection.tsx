import type { FormEvent } from 'react';
import type { TaxonomyKind, TaxonomyTerm, TermSeoInput } from '../../api/taxonomy.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import type { FormValues } from './termEditHelpers.ts';

interface TermEditNotFoundViewProps {
  kind: TaxonomyKind;
  retainedDraft: boolean;
  form: FormValues;
  values: Record<string, unknown>;
  seo: TermSeoInput;
  onDiscard: () => void;
}

export function TermEditNotFoundView({
  kind,
  retainedDraft,
  form,
  values,
  seo,
  onDiscard,
}: TermEditNotFoundViewProps) {
  return (
    <section data-testid="term-not-found" className="space-y-3">
      <h2 className="text-xl font-bold text-zinc-950">
        {__('404 Term not found')} {kind}
      </h2>
      <p className="text-sm text-zinc-600">{__('ID does not exist or belongs to another taxonomy.')}</p>
      {retainedDraft && (
        <AdminAlert tone="warning" className="space-y-2">
          <p role="status">
            {__('Your previous draft is retained for copying, but the save target is no longer available.')}
          </p>
          <pre className="max-w-full overflow-auto whitespace-pre-wrap break-words rounded bg-white/80 p-2 font-mono text-xs">
            {JSON.stringify({ form, values, seo }, null, 2)}
          </pre>
        </AdminAlert>
      )}
      <AdminButton variant="secondary" size="md" onClick={onDiscard}>
        {__('Discard input / Return to list')}
      </AdminButton>
    </section>
  );
}

interface TermEditHeaderProps {
  kind: TaxonomyKind;
  label: string;
  mode: 'new' | 'edit';
  current: TaxonomyTerm | null;
  version: number | null;
  dirty: boolean;
  embedded: boolean;
  busy: boolean;
  onDiscard: () => void;
}

export function TermEditHeader({
  kind,
  label,
  mode,
  current,
  version,
  dirty,
  embedded,
  busy,
  onDiscard,
}: TermEditHeaderProps) {
  return (
    <header className="flex flex-wrap items-start justify-between gap-3">
      <div>
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">
          {__('Content /')} {label || kind}
        </p>
        <h2 className="mt-1 text-lg font-bold tracking-tight text-zinc-950">
          {mode === 'new'
            ? __('Add {{value1}} term', { value1: label || kind })
            : __('Edit {{value1}} term #{{value2}}', {
                value1: label || kind,
                value2: String(current?.id),
              })}
        </h2>
        {current && (
          <p className="mt-0.5 text-xs text-zinc-500">
            ID #{current.id} {__('· Version v')}
            {version} · {dirty ? __('Unsaved') : __('Synced')}
          </p>
        )}
      </div>
      {(!embedded || mode === 'edit') && (
        <AdminButton variant="secondary" size="sm" disabled={busy} onClick={onDiscard}>
          {embedded ? __('Back to create new') : __('Cancel / Return to list')}
        </AdminButton>
      )}
    </header>
  );
}

interface TermEditActionsProps {
  busy: boolean;
  conflict: boolean;
  csrfToken: string | null;
  dirty: boolean;
  canEditCore: boolean;
  hasWritableCustomFields: boolean;
  mode: 'new' | 'edit';
  canCreate: boolean;
  providerUnavailable: boolean;
  embedded: boolean;
  hasCancelHandler: boolean;
  onDiscard: () => void;
}

export function TermEditActions({
  busy,
  conflict,
  csrfToken,
  dirty,
  canEditCore,
  hasWritableCustomFields,
  mode,
  canCreate,
  providerUnavailable,
  embedded,
  hasCancelHandler,
  onDiscard,
}: TermEditActionsProps) {
  return (
    <div className="flex flex-wrap gap-2.5 pt-1">
      <AdminButton
        type="submit"
        variant="primary"
        size="md"
        loading={busy}
        disabled={
          busy ||
          conflict ||
          !csrfToken ||
          !dirty ||
          (!canEditCore && !hasWritableCustomFields) ||
          (mode === 'new' && (!canCreate || providerUnavailable))
        }
      >
        {busy ? __('Saving...') : mode === 'new' ? __('Create new') : __('Save changes')}
      </AdminButton>
      {(!embedded || mode === 'edit' || dirty || hasCancelHandler) && (
        <AdminButton
          type="button"
          variant="secondary"
          size="md"
          data-testid="term-cancel-edits-btn"
          disabled={busy}
          onClick={onDiscard}
        >
          {__('Cancel edits')}
        </AdminButton>
      )}
    </div>
  );
}

export type TermFormSubmitEvent = FormEvent<HTMLFormElement>;
