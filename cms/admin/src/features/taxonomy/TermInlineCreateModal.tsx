import React, { useEffect, useRef, useState } from 'react';
import { createTaxonomyTerm, type TaxonomyDefinition, type TaxonomyTerm } from '../../api/taxonomy.ts';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { __ } from '../../i18n/index.tsx';
import { allowedParents, slugFromName } from './termEditHelpers.ts';

export interface TermInlineCreateModalProps {
  open: boolean;
  definition: TaxonomyDefinition | null;
  existingTerms: TaxonomyTerm[];
  locale?: string | null;
  csrfToken: string | null;
  onCreated: (term: TaxonomyTerm) => void;
  onClose: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const TermInlineCreateModal: React.FC<TermInlineCreateModalProps> = ({
  open,
  definition,
  existingTerms,
  locale,
  csrfToken,
  onCreated,
  onClose,
  onApiError,
}) => {
  const [name, setName] = useState('');
  const [slug, setSlug] = useState('');
  const [manualSlug, setManualSlug] = useState(false);
  const [parentId, setParentId] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const nameInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setName('');
      setSlug('');
      setManualSlug(false);
      setParentId('');
      setError('');
      window.setTimeout(() => nameInputRef.current?.focus(), 0);
    }
  }, [open, definition?.key]);

  if (!open || !definition) return null;

  const parents = definition.hierarchical ? allowedParents(existingTerms, null) : [];

  const handleSubmit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    e.stopPropagation();
    if (!csrfToken || busy) return;
    const trimmedName = name.trim();
    const resolvedSlug = (slug.trim() || slugFromName(trimmedName) || 'term').slice(0, 64);
    if (!trimmedName) {
      setError(__('Name cannot be empty.'));
      return;
    }
    if (!/^[a-z][a-z0-9-]{0,63}$/.test(resolvedSlug)) {
      setError(__('Slug must start with a-z and contain only lowercase letters, numbers, and hyphens.'));
      return;
    }
    setBusy(true);
    setError('');
    try {
      const created = await createTaxonomyTerm(
        {
          kind: definition.key,
          name: trimmedName,
          slug: resolvedSlug,
          parent_id: definition.hierarchical && parentId ? Number(parentId) : null,
          ...(locale ? { locale } : {}),
        },
        csrfToken,
      );
      onCreated(created);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : __('Could not create term.'));
      onApiError(cause, __('Could not create term.'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <ModalDialog
      testId={`inline-create-term-dialog-${definition.key}`}
      ariaLabelledBy="inline-term-create-title"
      onClose={onClose}
      busy={busy}
      maxWidthClass="max-w-md w-full"
    >
      <form onSubmit={e => void handleSubmit(e)} className="space-y-4">
        <ModalDialogHeader
          title={__('Add new {{value1}}', { value1: definition.label })}
          titleId="inline-term-create-title"
          onClose={onClose}
          busy={busy}
        />
        {error && <AdminAlert tone="error">{error}</AdminAlert>}

        <label htmlFor="inline-term-name" className="block text-xs font-medium text-zinc-700">
          <span>{__('Name *')}</span>
          <input
            ref={nameInputRef}
            id="inline-term-name"
            type="text"
            required
            maxLength={120}
            disabled={busy}
            className={`${ADMIN_CONTROL_CLASS} mt-1`}
            value={name}
            onChange={e => {
              const v = e.target.value;
              setName(v);
              if (!manualSlug) setSlug(slugFromName(v));
            }}
          />
        </label>

        <label htmlFor="inline-term-slug" className="block text-xs font-medium text-zinc-700">
          <span>{__('Slug *')}</span>
          <input
            id="inline-term-slug"
            type="text"
            required
            maxLength={64}
            pattern="[a-z](?:[a-z0-9]|-)*"
            disabled={busy}
            className={`${ADMIN_CONTROL_CLASS} mt-1 font-mono text-xs`}
            value={slug}
            onChange={e => {
              setManualSlug(true);
              setSlug(e.target.value);
            }}
          />
        </label>

        {definition.hierarchical && (
          <label htmlFor="inline-term-parent" className="block text-xs font-medium text-zinc-700">
            <span>{__('Parent term')}</span>
            <select
              id="inline-term-parent"
              disabled={busy}
              className={`${ADMIN_CONTROL_CLASS} mt-1`}
              value={parentId}
              onChange={e => setParentId(e.target.value)}
            >
              <option value="">{__('None (root term)')}</option>
              {parents.map(p => (
                <option key={p.id} value={String(p.id)}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
        )}

        <div className="flex justify-end gap-2 pt-1">
          <AdminButton type="button" variant="secondary" disabled={busy} onClick={onClose}>
            {__('Cancel')}
          </AdminButton>
          <AdminButton type="submit" variant="primary" loading={busy} disabled={!csrfToken}>
            {busy ? __('Creating…') : __('Create term')}
          </AdminButton>
        </div>
      </form>
    </ModalDialog>
  );
};
