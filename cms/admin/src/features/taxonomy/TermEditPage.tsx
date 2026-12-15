import { useFieldValidation } from '../../fields/useFieldValidation.ts';
import { prepareFields } from '../../fields/usePendingInput.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  getEffectiveTermConfig,
  getNewTermEffectiveConfig,
  getTaxonomyDefinition,
  getTaxonomyTerm,
  listAllTaxonomyTerms,
  type EffectiveTermEditorConfig,
  type TaxonomyDefinition,
  type TaxonomyTerm,
  type TermSeoInput,
} from '../../api/taxonomy.ts';
import { EMPTY_ADMIN_LOCALE_STATE } from '../../api/locales.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { useSiteTimezone } from '../../fields/useSiteTimezone.ts';
import { TermEditFormFields } from './TermEditFormFields.tsx';
import { TermEditActions, TermEditHeader, TermEditNotFoundView } from './TermEditHeaderSection.tsx';
import {
  diffAndMergeTermConflict,
  hasAnyTermSeoValue,
  loadLatestTermAndConfig,
  saveTaxonomyTermMutation,
} from './termEditSubmit.ts';
import {
  type TermEditProps,
  type FormValues,
  type TermDraft,
  termDrafts,
  termScope,
  cloneValues,
  defaultTermSeo,
  blank,
  fromTerm,
  rebaseTermValues,
  allowedParents,
} from './termEditHelpers.ts';

export function TermEditPage({
  kind,
  mode,
  cptTypeKey,
  termId,
  user,
  siteInstanceId,
  csrfToken,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  embedded = false,
  onApiError,
  onDirtyChange,
  onNavigateHash,
  onSaved,
  onCancelEdit,
}: TermEditProps) {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const scope = termScope(siteInstanceId, user, kind, mode, termId);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const recoveredRef = useRef<TermDraft | null>(scope ? termDrafts.get(scope) ?? null : null);
  const recovered = recoveredRef.current;
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [notFound, setNotFound] = useState(false);
  const [current, setCurrent] = useState<TaxonomyTerm | null>(null);
  const [definition, setDefinition] = useState<TaxonomyDefinition | null>(null);
  const [allTerms, setAllTerms] = useState<TaxonomyTerm[]>([]);
  const [form, setForm] = useState<FormValues>(recovered?.form ?? blank);
  const [sortOrderText, setSortOrderText] = useState<string>(() => String(form.sortOrder));
  const [baseline, setBaseline] = useState<FormValues>(recovered?.baseline ?? blank);
  const [version, setVersion] = useState<number | null>(recovered?.version ?? null);
  const [manualSlug, setManualSlug] = useState(recovered?.manualSlug ?? false);
  const [conflict, setConflict] = useState(recovered?.conflict ?? false);
  const [latest, setLatest] = useState<TaxonomyTerm | null>(null);
  const [editorConfig, setEditorConfig] = useState<EffectiveTermEditorConfig | null>(null);
  const [values, setValues] = useState<Record<string, unknown>>(recovered?.values ?? {});
  const [valuesBaseline, setValuesBaseline] = useState<Record<string, unknown>>(recovered?.valuesBaseline ?? {});
  const [seo, setSeo] = useState<TermSeoInput>(recovered?.seo ?? defaultTermSeo);
  const [seoBaseline, setSeoBaseline] = useState<TermSeoInput>(recovered?.seoBaseline ?? defaultTermSeo);
  const [advancedOpen, setAdvancedOpen] = useState<boolean>(
    () => Boolean((recovered?.form?.sortOrder ?? 0) !== 0 || (recovered?.seo && hasAnyTermSeoValue(recovered.seo))),
  );
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');

  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const reportDirtyRef = useRef(onDirtyChange);
  reportDirtyRef.current = onDirtyChange;
  const onSavedRef = useRef(onSaved);
  onSavedRef.current = onSaved;
  const onCancelRef = useRef(onCancelEdit);
  onCancelRef.current = onCancelEdit;
  const savingRef = useRef(false);

  const listHash = cptTypeKey
    ? `#/cpt/${encodeURIComponent(cptTypeKey)}/taxonomy/${encodeURIComponent(kind)}`
    : kind === 'category'
      ? '#/posts/categories'
      : kind === 'tag'
        ? '#/posts/tags'
        : `#/taxonomy/${encodeURIComponent(kind)}/terms`;
  const routeHash = mode === 'new' ? `${listHash}/new` : `${listHash}/${termId}/edit`;
  const hierarchical = Boolean(definition?.hierarchical);
  const providerUnavailable = Boolean(
    definition && (definition.provider_status !== 'active' || definition.declaration_state !== 'declared'),
  );
  const canCreate = Boolean(
    user && (user.role === 'admin' || Boolean(definition?.settings?.editor_can_create_terms)),
  );
  const canEditCore = mode === 'new' ? canCreate : user?.role === 'admin';
  const defaultLocaleCode = localeState.defaultLocale?.code ?? '';
  const [selectedLocale, setSelectedLocale] = useState<string>(defaultLocaleCode);
  useEffect(() => {
    if (!selectedLocale && defaultLocaleCode) setSelectedLocale(defaultLocaleCode);
  }, [selectedLocale, defaultLocaleCode]);

  const activeTermLocale = mode === 'edit' ? (current?.locale ?? defaultLocaleCode) : selectedLocale;
  const validation = useFieldValidation(JSON.stringify([scope, activeTermLocale, editorConfig?.schema_token]), values);
  const siteTimezone = useSiteTimezone();
  const dirty =
    JSON.stringify(form) !== JSON.stringify(baseline) ||
    JSON.stringify(values) !== JSON.stringify(valuesBaseline) ||
    JSON.stringify(seo) !== JSON.stringify(seoBaseline);

  const parentOptions = useMemo(() => {
    const scoped = activeTermLocale ? allTerms.filter(t => t.locale === activeTermLocale) : allTerms;
    return hierarchical ? allowedParents(scoped, current?.id ?? null) : [];
  }, [hierarchical, allTerms, current?.id, activeTermLocale]);

  useEffect(() => {
    reportDirtyRef.current(dirty);
  }, [dirty]);
  useEffect(() => () => reportDirtyRef.current(false), []);

  useEffect(() => {
    if (!scope || loading) return;
    if (dirty) {
      termDrafts.set(scope, {
        form: { ...form },
        baseline: { ...baseline },
        version,
        manualSlug,
        values: cloneValues(values),
        valuesBaseline: cloneValues(valuesBaseline),
        seo: { ...seo },
        seoBaseline: { ...seoBaseline },
        schemaToken: editorConfig?.schema_token ?? recoveredRef.current?.schemaToken ?? null,
        conflict,
      });
    } else termDrafts.delete(scope);
  }, [scope, loading, dirty, conflict, form, baseline, version, manualSlug, values, valuesBaseline, seo, seoBaseline, editorConfig?.schema_token]);

  useEffect(
    () => () => {
      const currentHash = window.location.hash.split('?')[0];
      const matchesEmbeddedCreate =
        embedded && mode === 'new' && (currentHash === listHash || currentHash === `${listHash}/new`);
      if (scope && !matchesEmbeddedCreate && currentHash !== routeHash) termDrafts.delete(scope);
    },
    [scope, routeHash, embedded, mode, listHash],
  );

  useEffect(() => {
    if (embedded && mode === 'edit' && !loading && !notFound && current && typeof window !== 'undefined' && window.innerWidth < 1024) {
      document.getElementById('taxonomy-term-form')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      document.getElementById('term-name')?.focus();
    }
  }, [embedded, mode, loading, notFound, current?.id]);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    setLoading(true);
    setNotFound(false);
    setError('');
    setNotice('');
    setConflict(recoveredRef.current?.conflict ?? false);
    const remembered = recoveredRef.current;
    setCurrent(null);
    setLatest(null);
    setForm(remembered?.form ?? blank());
    setSortOrderText(String((remembered?.form ?? blank()).sortOrder));
    setBaseline(remembered?.baseline ?? blank());
    setVersion(remembered?.version ?? null);
    setDefinition(null);
    setAllTerms([]);
    setEditorConfig(null);
    setValues(remembered?.values ?? {});
    setValuesBaseline(remembered?.valuesBaseline ?? {});
    setSeo(remembered?.seo ?? defaultTermSeo());
    setSeoBaseline(remembered?.seoBaseline ?? defaultTermSeo());
    setManualSlug(remembered?.manualSlug ?? false);

    if (!user) {
      setLoading(false);
      return () => controller.abort();
    }
    (async () => {
      try {
        if (mode === 'edit' && (!Number.isSafeInteger(termId) || (termId ?? 0) <= 0)) {
          if (!signal.aborted) setNotFound(true);
          return;
        }
        const [saved, descriptor, config] = await Promise.all([
          mode === 'edit' ? getTaxonomyTerm(termId!, signal) : Promise.resolve(null),
          getTaxonomyDefinition(kind, signal),
          mode === 'edit' ? getEffectiveTermConfig(termId!, signal) : getNewTermEffectiveConfig(kind, signal),
        ]);
        if (signal.aborted) return;
        if (saved && saved.kind !== kind) {
          setNotFound(true);
          return;
        }
        setDefinition(descriptor);
        if (descriptor.hierarchical) setAllTerms(await listAllTaxonomyTerms(kind, signal));
        if (signal.aborted) return;

        setEditorConfig(config);
        setValues(remembered?.values ?? cloneValues(config.values));
        setValuesBaseline(remembered?.valuesBaseline ?? cloneValues(config.values));
        const initSeo = config.seo ?? defaultTermSeo();
        const effectiveSeo = remembered?.seo ?? { ...initSeo };
        setSeo(effectiveSeo);
        setSeoBaseline(remembered?.seoBaseline ?? { ...initSeo });

        let effectiveSortOrder = (remembered?.form ?? blank()).sortOrder;
        if (saved) {
          const next = fromTerm(saved);
          effectiveSortOrder = (remembered?.form ?? next).sortOrder;
          setCurrent(saved);
          setVersion(remembered?.version ?? saved.version);
          setBaseline(remembered?.baseline ?? next);
          setForm(remembered?.form ?? next);
          setSortOrderText(String(effectiveSortOrder));
          setManualSlug(remembered?.manualSlug ?? true);
          if (remembered && (saved.version !== remembered.version || config.schema_token !== remembered.schemaToken)) {
            setConflict(true);
            setLatest(null);
            setError(__('The term or schema changed while signed out. Your draft is retained; review the latest version.'));
          }
        }
        setAdvancedOpen(
          Boolean(descriptor.hierarchical || effectiveSortOrder !== 0 || hasAnyTermSeoValue(effectiveSeo)),
        );
      } catch (cause) {
        if (signal.aborted) return;
        if (cause instanceof ApiClientError && cause.status === 404) setNotFound(true);
        else {
          setError(cause instanceof Error ? cause.message : __('Could not load term.'));
          onErrorRef.current(cause, __('Could not load term.'));
        }
      } finally {
        if (!signal.aborted) setLoading(false);
      }
    })();
    return () => controller.abort();
  }, [kind, mode, termId, user?.id, user?.role]);

  const inspectConflict = async () => {
    if (!termId || busy) return;
    setBusy(true);
    try {
      const [fresh, config] = await loadLatestTermAndConfig(termId);
      if (!mountedRef.current) return;
      setLatest(fresh.kind === kind ? fresh : null);
      if (fresh.kind === kind) {
        setEditorConfig(config);
        setValues(rebaseTermValues(config, values, valuesBaseline));
        setValuesBaseline(cloneValues(config.values));
        const freshSeo = config.seo ?? defaultTermSeo();
        if (JSON.stringify(seo) === JSON.stringify(seoBaseline)) setSeo({ ...freshSeo });
        setSeoBaseline({ ...freshSeo });
      }
      if (fresh.kind !== kind) setNotFound(true);
    } catch (cause) {
      if (!mountedRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 404) setNotFound(true);
      else {
        setError(cause instanceof Error ? cause.message : __('Could not read latest version.'));
        onErrorRef.current(cause, __('Could not read latest version.'));
      }
    } finally {
      if (mountedRef.current) setBusy(false);
    }
  };

  const continueWithLatest = async () => {
    if (!latest || latest.kind !== kind) return;
    const { currentServer, merged, overlaps } = diffAndMergeTermConflict(latest, form, baseline);
    if (
      overlaps.length &&
      !(await confirmActionMessage(
        __('Server version changed {{value1}}. Keep edited input and continue with v{{value2}}?', {
          value1: overlaps.join(', '),
          value2: latest.version,
        }),
      ))
    ) {
      return;
    }
    setCurrent(latest);
    setVersion(latest.version);
    setBaseline(currentServer);
    setForm(merged);
    setConflict(false);
    setLatest(null);
    setNotice(__('Updated baseline version v{{value1}}; edited input is retained.', { value1: latest.version }));
    recoveredRef.current = null;
  };

  const resetEmbeddedNewForm = () => {
    const reset = blank();
    setCurrent(null);
    setVersion(null);
    setBaseline(reset);
    setForm(reset);
    setSortOrderText(String(reset.sortOrder));
    setManualSlug(false);
    const freshDefaults = cloneValues(editorConfig?.values ?? {});
    setValues(cloneValues(freshDefaults));
    setValuesBaseline(cloneValues(freshDefaults));
    const freshSeo = editorConfig?.seo ? { ...editorConfig.seo } : defaultTermSeo();
    setSeo(freshSeo);
    setSeoBaseline({ ...freshSeo });
    setConflict(false);
    setLatest(null);
    setError('');
    setNotice('');
    setAdvancedOpen(Boolean(definition?.hierarchical || hasAnyTermSeoValue(freshSeo)));
  };

  const discardAndBack = async () => {
    if (dirty && !(await confirmActionMessage(__('Discard unsaved taxonomy input and return to list?')))) {
      return;
    }
    if (scope) termDrafts.delete(scope);
    recoveredRef.current = null;
    if (embedded && mode === 'new') {
      resetEmbeddedNewForm();
      reportDirtyRef.current(false);
      onCancelRef.current?.();
      return;
    }
    if (embedded && onCancelRef.current) {
      onCancelRef.current();
      return;
    }
    onNavigateHash(listHash);
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!prepareFields()) return;
    if (
      !user ||
      !csrfToken ||
      savingRef.current ||
      busy ||
      loading ||
      notFound ||
      conflict ||
      (mode === 'new' && (providerUnavailable || !canCreate))
    ) {
      return;
    }
    const name = form.name.trim();
    const slug = form.slug.trim();
    if (!name || [...name].length > 120 || /[\u0000-\u001f\u007f]/.test(name) || !/^[a-z][a-z0-9-]{0,63}$/.test(slug)) {
      setError(__('Invalid name or slug (name 1–120 characters, kebab-case slug up to 64).'));
      return;
    }
    const parentId = hierarchical && form.parentId ? Number(form.parentId) : null;
    if (canEditCore && parentId !== null && (!Number.isSafeInteger(parentId) || !parentOptions.some(t => t.id === parentId))) {
      setError(__('Invalid parent term or hierarchy exceeds 8 levels.'));
      return;
    }
    const report = validation.begin(editorConfig?.groups.flatMap(group => group.fields) ?? []);
    savingRef.current = true;
    setBusy(true);
    setError('');
    setNotice('');
    (async () => {
      try {
        const result = await saveTaxonomyTermMutation({
          mode,
          kind,
          name,
          slug,
          hierarchical,
          parentId,
          form,
          baseline,
          current,
          version,
          isAdmin: user.role === 'admin',
          hasMultipleLocales: localeState.hasMultipleLocales,
          selectedLocale,
          editorConfig,
          values,
          valuesBaseline,
          seo,
          seoBaseline,
          csrfToken,
        });
        if (result.kind === 'noop') {
          if (mountedRef.current && mode === 'edit') setNotice(__('No changes to save.'));
          return;
        }
        const saved = result.term;
        if (!mountedRef.current) return;
        if (embedded && mode === 'new') {
          resetEmbeddedNewForm();
          if (definition?.hierarchical) {
            void listAllTaxonomyTerms(kind)
              .then(t => {
                if (mountedRef.current) setAllTerms(t);
              })
              .catch(() => {});
          }
        } else {
          const next = fromTerm(saved);
          setCurrent(saved);
          setVersion(saved.version);
          setBaseline(next);
          setForm(next);
          const nextValues = saved.values ? cloneValues(saved.values) : cloneValues(values);
          setValues(cloneValues(nextValues));
          setValuesBaseline(cloneValues(nextValues));
          const nextSeo = saved.seo ? { ...saved.seo } : { ...seo };
          setSeo({ ...nextSeo });
          setSeoBaseline({ ...nextSeo });
          if (saved.schema_token && editorConfig) {
            setEditorConfig({ ...editorConfig, schema_token: saved.schema_token });
          }
        }
        setConflict(false);
        setLatest(null);
        if (scope) termDrafts.delete(scope);
        recoveredRef.current = null;
        reportDirtyRef.current(false);
        setNotice(
          __('Saved term {{value1}} #{{value2}}.', {
            value1: definition?.label ?? kind,
            value2: saved.id,
          }),
        );
        onSavedRef.current?.(saved);
        if (!embedded && mode === 'new') onNavigateHash(`${listHash}/${saved.id}/edit`);
      } catch (cause) {
        if (!mountedRef.current) return;
        if (cause instanceof ApiClientError && (cause.status === 412 || cause.status === 409)) {
          setConflict(true);
          setError(
            cause.status === 412
              ? __('Version changed (412). Unsaved input is retained.')
              : __('Provider configuration changed (409). Unsaved input is retained.'),
          );
        } else setError(cause instanceof Error ? cause.message : __('Could not save term.'));
        if (cause instanceof ApiClientError) report(cause.fieldErrors);
        onErrorRef.current(cause, __('Could not save term.'));
      } finally {
        savingRef.current = false;
        if (mountedRef.current) setBusy(false);
      }
    })();
  };

  if (!user) return null;
  if (notFound) {
    return (
      <TermEditNotFoundView
        kind={kind}
        retainedDraft={Boolean(recoveredRef.current)}
        form={form}
        values={values}
        seo={seo}
        onDiscard={() => void discardAndBack()}
      />
    );
  }
  if (loading) {
    return (
      <p role="status" className="text-sm text-zinc-600">
        {__('Loading taxonomy editor...')}
      </p>
    );
  }

  return (
    <section
      className={embedded ? 'w-full min-w-0 space-y-4' : 'mx-auto w-full min-w-0 max-w-4xl space-y-5'}
      data-testid="term-edit-page"
      data-term-kind={kind}
      data-term-id={current?.id ?? ''}
    >
      <TermEditHeader
        kind={kind}
        label={definition?.label ?? kind}
        mode={mode}
        current={current}
        version={version}
        dirty={dirty}
        embedded={embedded}
        busy={busy}
        onDiscard={() => void discardAndBack()}
      />

      {validation.form.map(msg => <AdminAlert key={msg} tone="error">{msg}</AdminAlert>)}
      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {providerUnavailable && (
        <AdminAlert tone="warning">
          {__(
            'This taxonomy is inactive or its declaration was withdrawn. Existing terms can be retained/edited; new terms cannot be created.',
          )}
        </AdminAlert>
      )}

      <div data-extension-slot="term-before-core" aria-hidden="true" />
      <form
        onSubmit={submit}
        className="min-w-0 space-y-4 border-t border-zinc-200 pt-5 lg:border-t-0 lg:pt-0"
        aria-label={__('Taxonomy edit form')}
      >
        <TermEditFormFields
          fieldErrors={validation.messages}
          form={form}
          setForm={setForm}
          manualSlug={manualSlug}
          setManualSlug={setManualSlug}
          sortOrderText={sortOrderText}
          setSortOrderText={setSortOrderText}
          advancedOpen={advancedOpen}
          setAdvancedOpen={setAdvancedOpen}
          busy={busy}
          canEditCore={canEditCore}
          isAdmin={user.role === 'admin'}
          hierarchical={hierarchical}
          mode={mode}
          localeState={localeState}
          activeTermLocale={activeTermLocale}
          setSelectedLocale={setSelectedLocale}
          parentOptions={parentOptions}
          editorConfig={editorConfig}
          values={values}
          valuesBaseline={valuesBaseline}
          setValues={setValues}
          siteTimezone={siteTimezone}
          csrfToken={csrfToken}
          seo={seo}
          setSeo={setSeo}
          conflict={conflict}
          latest={latest}
          onInspectConflict={inspectConflict}
          onContinueWithLatest={continueWithLatest}
          onApiError={onApiError}
        />

        <TermEditActions
          busy={busy}
          conflict={conflict}
          csrfToken={csrfToken}
          dirty={dirty}
          canEditCore={canEditCore}
          hasWritableCustomFields={Boolean(
            editorConfig?.groups.some(group =>
              group.fields.some(field => !group.read_only_keys.includes(field.key)),
            ),
          )}
          mode={mode}
          canCreate={canCreate}
          providerUnavailable={providerUnavailable}
          embedded={embedded}
          hasCancelHandler={Boolean(onCancelEdit)}
          onDiscard={() => void discardAndBack()}
        />
      </form>
    </section>
  );
}
