import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { listContentTypes, type OwnedContentTypeWithSettings } from '../../api/content.ts';
import {
  createTaxonomyDefinition,
  deleteTaxonomyDefinition,
  getTaxonomyDefinition,
  listAllTaxonomyTerms,
  listTaxonomyDefinitions,
  updateTaxonomyDefinition,
  type TaxonomyDefinition,
  type TaxonomyTerm,
} from '../../api/taxonomy.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_TOOLBAR_INPUT_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { getEffectiveBcp47, __, useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { buildAttachFieldGroupHash } from '../field-groups/fieldGroupPrefill.ts';
import { TaxonomyEditorPanel } from './TaxonomyEditorPanel.tsx';
import {
  blank,
  buildTaxonomyChanges,
  definitionDrafts,
  draftScope,
  failure,
  fromDefinition,
  settingsFromForm,
  termsHash,
  type DefinitionsDraft,
  type FormValues,
  type Props,
} from './taxonomyDefinitionsHelpers.ts';

type OwnerFilter = 'all' | 'custom' | 'builtin_provider';

export function TaxonomyDefinitionsPage({
  user,
  siteInstanceId,
  csrfToken,
  onApiError,
  onDirtyChange,
  onNavigateHash,
  onDefinitionsChanged,
}: Props) {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const scope = draftScope(siteInstanceId, user);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => { mountedRef.current = false; };
  }, []);
  const recoveredRef = useRef<DefinitionsDraft | null>(scope ? definitionDrafts.get(scope) ?? null : null);
  const recovered = recoveredRef.current;
  const [definitions, setDefinitions] = useState<TaxonomyDefinition[]>([]);
  const [types, setTypes] = useState<OwnedContentTypeWithSettings[]>([]);
  const [activeKey, setActiveKey] = useState<string>(recovered?.activeKey ?? '');
  const [form, setForm] = useState<FormValues>(recovered?.form ?? blank);
  const [baseline, setBaseline] = useState<FormValues>(recovered?.baseline ?? blank);
  const [searchQuery, setSearchQuery] = useState('');
  const [ownerFilter, setOwnerFilter] = useState<OwnerFilter>('all');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [conflict, setConflict] = useState(recovered?.conflict ?? false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [savedAttachKey, setSavedAttachKey] = useState('');
  const [activeTerms, setActiveTerms] = useState<TaxonomyTerm[]>([]);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const reportDirtyRef = useRef(onDirtyChange);
  reportDirtyRef.current = onDirtyChange;

  const active = definitions.find(definition => definition.key === activeKey) ?? null;
  const isNew = activeKey === '__new__';
  const missingDefinition = activeKey !== '' && !isNew && !active && !loading;
  const coreCategoryOrTag = active?.owner.kind === 'core' && (active.key === 'category' || active.key === 'tag');
  const canEdit = user?.role === 'admin' && (isNew || active?.owner.kind === 'user' || coreCategoryOrTag);
  const canDelete = user?.role === 'admin' && active?.owner.kind === 'user';
  const dirty = (isNew && JSON.stringify(form) !== JSON.stringify(blank()))
    || (activeKey !== '' && !isNew && JSON.stringify(form) !== JSON.stringify(baseline));

  const ordered = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return [...definitions]
      .filter(item => {
        if (ownerFilter === 'custom' && item.owner.kind !== 'user') return false;
        if (ownerFilter === 'builtin_provider' && item.owner.kind === 'user') return false;
        if (!q) return true;
        const label = metadataLabel(item, 'label', item.label).toLowerCase();
        return label.includes(q) || item.key.toLowerCase().includes(q);
      })
      .sort((a, b) => a.label.localeCompare(b.label, getEffectiveBcp47()) || a.key.localeCompare(b.key));
  }, [definitions, ownerFilter, searchQuery]);

  useEffect(() => { reportDirtyRef.current?.(dirty); }, [dirty]);
  useEffect(() => () => reportDirtyRef.current?.(false), []);

  useEffect(() => {
    if (!scope || loading) return;
    if (dirty) {
      definitionDrafts.set(scope, {
        activeKey,
        form: { ...form },
        baseline: { ...baseline },
        definitionVersion: conflict
          ? recoveredRef.current?.definitionVersion ?? active?.version ?? null
          : active?.version ?? recoveredRef.current?.definitionVersion ?? null,
        conflict,
      });
    } else {
      definitionDrafts.delete(scope);
    }
  }, [scope, dirty, loading, activeKey, form, baseline, active?.version, conflict]);

  useEffect(() => {
    if (!user || !activeKey || activeKey === '__new__') { setActiveTerms([]); return; }
    const c = new AbortController();
    void listAllTaxonomyTerms(activeKey, c.signal)
      .then(items => { if (!c.signal.aborted && mountedRef.current) setActiveTerms(items); })
      .catch(() => { if (!c.signal.aborted && mountedRef.current) setActiveTerms([]); });
    return () => c.abort();
  }, [activeKey, user?.id]);

  useEffect(() => () => {
    const currentPath = window.location.hash.split('?')[0];
    if (scope && currentPath !== '#/content-structure/taxonomies' && currentPath !== '#/taxonomy/definitions') {
      definitionDrafts.delete(scope);
    }
  }, [scope]);

  const reload = async (signal?: AbortSignal) => {
    setLoading(true);
    try {
      const [nextDefinitions, nextTypes] = await Promise.all([listTaxonomyDefinitions(signal), listContentTypes()]);
      if (signal?.aborted) return;
      setDefinitions(nextDefinitions);
      setTypes(nextTypes);
      setError('');
      const remembered = recoveredRef.current;
      if (remembered?.activeKey && remembered.activeKey !== '__new__') {
        const latest = nextDefinitions.find(item => item.key === remembered.activeKey);
        if (!latest || latest.version !== remembered.definitionVersion) setConflict(true);
      }
    } catch (cause) {
      if (signal?.aborted) return;
      setError(failure(cause, __("Could not load the taxonomy list.")));
      onErrorRef.current(cause, __("Could not load the taxonomy list."));
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  };

  useEffect(() => {
    const controller = new AbortController();
    void reload(controller.signal);
    return () => controller.abort();
  }, [user?.id, user?.role]);

  const choose = async (next: string) => {
    if (next === activeKey) return;
    if (dirty && !(await confirmActionMessage(__("Discard changes to the current definition and switch to another item?")))) return;
    recoveredRef.current = null;
    const definition = definitions.find(item => item.key === next);
    setActiveKey(next);
    setForm(definition ? fromDefinition(definition) : blank());
    setBaseline(definition ? fromDefinition(definition) : blank());
    setError('');
    setNotice('');
    setSavedAttachKey('');
    setConflict(false);
  };

  const handleDiscard = async () => {
    if (dirty && !(await confirmActionMessage(__("Discard unsaved changes?")))) return;
    recoveredRef.current = null;
    if (scope) definitionDrafts.delete(scope);
    if (isNew) {
      setActiveKey('');
      setForm(blank());
      setBaseline(blank());
    } else {
      setForm({ ...baseline, content_types: [...baseline.content_types] });
    }
    setError('');
  };

  const rebaseDefinition = async () => {
    if (!activeKey || isNew || busy) return;
    setBusy(true);
    setError('');
    try {
      const latest = await getTaxonomyDefinition(activeKey);
      if (!mountedRef.current) return;
      const server = fromDefinition(latest);
      const changed = (Object.keys(form) as Array<keyof FormValues>).filter(
        field => field !== 'key' && !(latest.owner.kind === 'core' && field === 'hierarchical')
          && JSON.stringify(form[field]) !== JSON.stringify(baseline[field]),
      );
      const overlaps = changed.filter(field => JSON.stringify(server[field]) !== JSON.stringify(baseline[field]));
      if (overlaps.length && !(await confirmActionMessage(__("The server also changed {{value1}}. Keep current values and try saving against the latest version?", { value1: overlaps.join(', ') })))) return;
      const next = { ...server };
      for (const field of changed) Object.assign(next, { [field]: form[field] });
      setDefinitions(previous => [...previous.filter(item => item.key !== activeKey), latest]);
      setBaseline(server);
      setForm(next);
      setConflict(false);
      setNotice(__("Reviewed v{{value1}}. Edited fields are retained; review before saving.", { value1: latest.version }));
      setSavedAttachKey('');
      recoveredRef.current = null;
    } catch (cause) {
      if (!mountedRef.current) return;
      setError(failure(cause, __("Could not load latest taxonomy version.")));
      onErrorRef.current(cause, __("Could not load latest taxonomy version."));
    } finally {
      setBusy(false);
    }
  };

  const saveDefinition = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!csrfToken || !canEdit || busy || loading || conflict) return;
    const label = form.label.trim();
    if (!label || [...label].length > 100 || /[\u0000-\u001f\u007f]/.test(label)) {
      setError(__("Taxonomy name must be 1 to 100 characters without control characters."));
      return;
    }
    if (isNew && (form.key.length > 64 || !/^[a-z][a-z0-9_]*$/.test(form.key))) {
      setError(__("Taxonomy key must be a valid lowercase identifier."));
      return;
    }
    const normRewrite = form.rewrite_base.trim() || null;
    const changes = buildTaxonomyChanges(form, baseline, active?.owner.kind === 'core');
    if (!isNew && Object.keys(changes).length === 0) {
      setForm(baseline);
      setNotice(__("No changes to save."));
      setSavedAttachKey('');
      return;
    }
    setBusy(true); setError(''); setNotice(''); setSavedAttachKey('');
    try {
      const updated = isNew
        ? await createTaxonomyDefinition({
            key: form.key, label, hierarchical: form.hierarchical, public: form.public,
            settings: settingsFromForm(form),
            ...(form.content_types.length ? { content_types: form.content_types } : {}),
            ...(normRewrite ? { rewrite_base: normRewrite } : {}),
          }, csrfToken)
        : await updateTaxonomyDefinition(active!.key, active!.version, changes, csrfToken);
      onDefinitionsChanged?.();
      if (!mountedRef.current) return;
      setActiveKey(updated.key);
      setBaseline(fromDefinition(updated));
      setForm(fromDefinition(updated));
      setDefinitions(previous => [...previous.filter(item => item.key !== updated.key), updated]);
      setNotice(__("Saved taxonomy {{value1}} (v{{value2}}).", { value1: updated.key, value2: updated.version }));
      setSavedAttachKey(updated.key);
      setConflict(false);
      recoveredRef.current = null;
      if (scope) definitionDrafts.delete(scope);
    } catch (cause) {
      if (!mountedRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 412) setConflict(true);
      setError(failure(cause, __("Could not save taxonomies.")));
      onErrorRef.current(cause, __("Could not save taxonomies."));
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!active || !canDelete || !csrfToken || busy) return;
    if (!(await confirmActionMessage(__("Delete taxonomy {{value1}} ({{value2}})? Existing terms, associations and active providers will block deletion.", { value1: active.label, value2: active.key })))) return;
    setBusy(true); setError(''); setNotice(''); setSavedAttachKey('');
    try {
      await deleteTaxonomyDefinition(active.key, active.version, csrfToken);
      if (!mountedRef.current) return;
      setDefinitions(previous => previous.filter(item => item.key !== active.key));
      setActiveKey(''); setForm(blank()); setBaseline(blank());
      setNotice(__("Deleted taxonomy {{value1}}.", { value1: active.key }));
      recoveredRef.current = null;
      if (scope) definitionDrafts.delete(scope);
    } catch (cause) {
      if (!mountedRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 412) setConflict(true);
      setError(failure(cause, __("Could not delete the taxonomy.")));
      onErrorRef.current(cause, __("Could not delete the taxonomy."));
    } finally {
      setBusy(false);
    }
  };

  if (!user) return null;

  return (
    <section className="w-full min-w-0 space-y-5" data-testid="taxonomy-definitions-page">
      <AdminPageHeader
        eyebrow={__("Content Models / Taxonomies")}
        title={__("Taxonomies")}
        description={__("Create grouping types, manage terms and configure applicable content types.")}
        actions={
          <>
            <AdminButton
              variant="secondary"
              size="sm"
              loading={loading}
              disabled={busy}
              onClick={async () => {
                if (dirty && !(await confirmActionMessage(__("Discard unsaved changes and reload?")))) return;
                if (scope) definitionDrafts.delete(scope);
                recoveredRef.current = null;
                setConflict(false); setActiveKey(''); setForm(blank()); setBaseline(blank());
                void reload();
              }}
            >
              {__("Reload")}
            </AdminButton>
            {user.role === 'admin' && (
              <AdminButton variant="primary" size="sm" disabled={busy || definitions.length >= 64} onClick={() => void choose('__new__')}>
                {__("+ Add taxonomy")}
              </AdminButton>
            )}
          </>
        }
      />

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && (
        <AdminAlert tone="success">
          <span>{notice}</span>
          {savedAttachKey && (
            <a href={buildAttachFieldGroupHash('taxonomy_term', savedAttachKey)} className="ml-2 font-medium text-od-accent hover:underline">
              {__("Attach field group")}
            </a>
          )}
        </AdminAlert>
      )}
      {missingDefinition && (
        <AdminAlert tone="warning" role="alert">
          {__("Taxonomy {{key}} was deleted or is no longer accessible. Your input remains visible below for copying; it cannot be saved to the missing definition.", { key: activeKey })}
        </AdminAlert>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="search"
            className={ADMIN_TOOLBAR_INPUT_CLASS}
            aria-label={__("Search taxonomies")}
            placeholder={__("Search taxonomies…")}
            value={searchQuery}
            onChange={e => setSearchQuery(e.target.value)}
          />
          <div className="flex flex-wrap items-center gap-1.5">
            {([
              ['all', __("All")],
              ['custom', __("Custom")],
              ['builtin_provider', __("Built-in & Provider")],
            ] as const).map(([key, label]) => (
              <AdminButton key={key} type="button" size="sm" variant={ownerFilter === key ? 'primary' : 'secondary'} onClick={() => setOwnerFilter(key)}>
                {label}
              </AdminButton>
            ))}
          </div>
        </div>
        <span className="text-xs text-zinc-500">{__("Definitions ({{count}}/64)", { count: definitions.length })}</span>
      </div>

      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading taxonomies…")}</p>}

      <div className={isNew || active || missingDefinition ? 'grid min-w-0 gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)]' : 'min-w-0 space-y-2.5'}>
        <div className="min-w-0 space-y-2.5">
          {!loading && ordered.length === 0 ? (
            <AdminEmptyState>{__("No taxonomies match the current filter.")}</AdminEmptyState>
          ) : (
            ordered.map(item => (
              <div
                key={item.key}
                className={`rounded-xl border p-3.5 transition-colors ${activeKey === item.key ? 'border-od-accent bg-blue-50/50' : 'border-zinc-200 bg-white'}`}
              >
                <div className="flex flex-col gap-2.5">
                  <div className="min-w-0">
                    <p className="break-words text-sm font-semibold text-zinc-950">
                      {metadataLabel(item, 'label', item.label)} <span className="font-normal text-zinc-500">({item.key})</span>
                    </p>
                    <p className="mt-0.5 text-xs text-zinc-500">
                      {item.hierarchical ? __("Hierarchical") : __("Flat")} · {item.public ? __("Public") : __("Private")} · {enumLabel(item.owner.kind)} · v{item.version}
                    </p>
                    {(item.provider_status !== 'active' || item.declaration_state !== 'declared') && (
                      <p className="mt-0.5 text-xs text-amber-800">
                        {__("Provider {{status}}, declaration {{state}}; data is retained.", {
                          status: enumLabel(item.provider_status),
                          state: enumLabel(item.declaration_state ?? 'declared'),
                        })}
                      </p>
                    )}
                  </div>
                  <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-zinc-100 pt-2.5">
                    <AdminButton variant="secondary" size="sm" disabled={busy} onClick={() => void choose(item.key)}>
                      {__("Configuration")}
                    </AdminButton>
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                      onClick={async () => {
                        if (dirty && !(await confirmActionMessage(__("There are unsaved changes. Leave this page?")))) return;
                        onNavigateHash(termsHash(item.key));
                      }}
                    >
                      {__("Manage terms")}
                    </AdminButton>
                  </div>
                </div>
              </div>
            ))
          )}
        </div>

        {(isNew || active || missingDefinition) && (
          <TaxonomyEditorPanel
            activeKey={activeKey} active={active} isNew={isNew} missingDefinition={missingDefinition}
            form={form} types={types} activeTerms={activeTerms} busy={busy} loading={loading}
            canEdit={canEdit} canDelete={canDelete} dirty={dirty} conflict={conflict} csrfToken={csrfToken}
            onPatch={patch => setForm(prev => ({ ...prev, ...patch }))}
            onClose={() => void choose('')}
            onSave={event => void saveDefinition(event)}
            onRebase={() => void rebaseDefinition()}
            onDiscard={() => void handleDiscard()}
            onDelete={() => void remove()}
          />
        )}
      </div>
    </section>
  );
}
