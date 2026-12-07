import { useEffect, useMemo, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  effectiveContentTypeSettings,
  getEffectiveEditorConfig,
  listContentEntries,
  patchEntryMetadata,
  type ContentTypeSettings,
} from '../../api/content.ts';
import type { TaxonomyDefinition, TaxonomyTerm } from '../../api/taxonomy.ts';
import { getSiteContext as getGeneralSettings } from '../../api/dashboard.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { ADMIN_CONTROL_CLASS, AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import {
  editorDraftStore,
  isQuickEditPatchDirty,
  type QuickEditDraftPatch,
  type QuickEditOriginalMetadata,
} from '../editor/EditorDraftStore.ts';
import { EntrySiteDate } from './EntrySiteDate.tsx';
import { QuickEditTrashedNotice } from './QuickEditModal.tsx';
import {
  computeQuickEditTaxonomyPatch,
  QuickEditTaxonomyChecklist,
} from './QuickEditTaxonomyChecklist.tsx';
import { QuickEditConflictAlert } from './QuickEditConflictAlert.tsx';
import {
  buildQuickEditConflictDiffs,
  buildQuickEditRecoverableSummary,
  filterQuickEditParentCandidates,
  isQuickEditHookScopeError,
  isQuickEditTrashedError,
  type ConflictDiff,
} from './quickEditConflictHelpers.ts';
import { formatUtcToSiteLocal } from './quickEditDates.ts';
import type {
  ContentEntryRecord,
  EntryTableRow,
  MetadataPatch,
  MetadataPatchResponse,
} from './types.ts';

export { formatUtcToSiteLocal } from './quickEditDates.ts';
export { filterQuickEditParentCandidates } from './quickEditConflictHelpers.ts';

export interface QuickEditFormProps {
  typeKey: string;
  row: EntryTableRow;
  schemaToken: string;
  taxonomies: TaxonomyDefinition[];
  typeSettings?: ContentTypeSettings | null;
  user: AuthUser;
  siteInstanceId: string;
  authGeneration: number;
  csrfToken: string | null;
  editHref: string;
  trashHref: string;
  onSaved: (updated: MetadataPatchResponse) => void;
  onCancel: () => void;
  onRefreshServerRow: () => Promise<{ row: EntryTableRow | null; schemaToken: string }>;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
  onDirtyChange: (dirty: boolean) => void;
  onBusyChange?: (busy: boolean) => void;
}

export function QuickEditForm({
  typeKey,
  row,
  schemaToken,
  taxonomies,
  typeSettings,
  user,
  siteInstanceId,
  authGeneration,
  csrfToken,
  editHref,
  trashHref,
  onSaved,
  onCancel,
  onRefreshServerRow,
  onNavigateHash,
  onApiError,
  onDirtyChange,
  onBusyChange,
}: QuickEditFormProps) {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const titleInputRef = useRef<HTMLInputElement | null>(null);
  const supportsDraftPublish = Boolean(row.capabilities?.publish || row.capabilities?.unpublish);

  const [fallbackSettings, setFallbackSettings] = useState<ContentTypeSettings | null>(null);
  useEffect(() => {
    if (typeSettings) return;
    let alive = true;
    void getEffectiveEditorConfig(typeKey)
      .then(cfg => {
        if (alive && cfg.settings) setFallbackSettings(cfg.settings);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [typeKey, typeSettings]);

  const resolvedSettings = useMemo(
    () => effectiveContentTypeSettings(typeKey, typeSettings ?? fallbackSettings ?? undefined),
    [typeKey, typeSettings, fallbackSettings],
  );
  const isHierarchical = Boolean(resolvedSettings.hierarchical);
  const supportsMenuOrder = Boolean(
    resolvedSettings.hierarchical || resolvedSettings.supports.includes('menu_order'),
  );

  const initialDraft = useMemo(() => {
    const existing = editorDraftStore.getQuickEdit(typeKey, row.id);
    const wasQuarantined = existing?.status === 'quarantined';
    const restored = editorDraftStore.restoreAuthorizedQuickEditDraft(
      siteInstanceId,
      user.id,
      authGeneration,
      typeKey,
      row,
    );
    return { restored, wasQuarantined };
  }, [typeKey, row.id, siteInstanceId, user.id, authGeneration]);

  const [baseVersion, setBaseVersion] = useState<number>(
    () => initialDraft.restored?.base_version ?? row.version,
  );
  const [activeSchemaToken, setActiveSchemaToken] = useState<string>(
    () => initialDraft.restored?.schema_token ?? schemaToken,
  );
  const [originalMeta, setOriginalMeta] = useState<QuickEditOriginalMetadata>(() => {
    if (initialDraft.restored) return initialDraft.restored.original;
    return {
      title: row.title,
      slug: row.slug,
      publication_status: row.publication_status,
      published_at: row.published_at ?? null,
      published_at_local: '',
      timezone: '',
      term_ids: [...row.term_ids],
      locale: row.locale ?? '',
      parent_id: row.parent_id ?? null,
      menu_order: row.menu_order ?? 0,
    };
  });

  const [title, setTitle] = useState<string>(
    () => initialDraft.restored?.patch.title ?? initialDraft.restored?.original.title ?? row.title,
  );
  const [slug, setSlug] = useState<string>(
    () => initialDraft.restored?.patch.slug ?? initialDraft.restored?.original.slug ?? row.slug,
  );
  const [status, setStatus] = useState<'draft' | 'published'>(
    () =>
      initialDraft.restored?.patch.publication_status ??
      initialDraft.restored?.original.publication_status ??
      row.publication_status,
  );
  const [siteTimezone, setSiteTimezone] = useState<string>(
    () => initialDraft.restored?.patch.timezone ?? initialDraft.restored?.original.timezone ?? '',
  );
  const [timezoneLoading, setTimezoneLoading] = useState<boolean>(!siteTimezone);
  const [timezoneError, setTimezoneError] = useState<string>('');
  const [publishedAtLocal, setPublishedAtLocal] = useState<string>(
    () =>
      initialDraft.restored?.patch.published_at_local ??
      initialDraft.restored?.original.published_at_local ??
      '',
  );
  const [parentId, setParentId] = useState<number | null>(
    initialDraft.restored?.patch.parent_id !== undefined
      ? initialDraft.restored.patch.parent_id
      : originalMeta.parent_id !== undefined
        ? originalMeta.parent_id
        : (row.parent_id ?? null),
  );
  const [menuOrder, setMenuOrder] = useState(
    initialDraft.restored?.patch.menu_order ?? originalMeta.menu_order ?? row.menu_order ?? 0,
  );
  const [parentCandidates, setParentCandidates] = useState<ContentEntryRecord[]>([]);
  const [termsByKind, setTermsByKind] = useState<Record<string, TaxonomyTerm[]>>({});
  const [initialTermsByKind, setInitialTermsByKind] = useState<Record<string, number[]>>({});
  const [checkedTermsByKind, setCheckedTermsByKind] = useState<Record<string, number[]>>({});

  const [saving, setSaving] = useState<boolean>(false);
  useEffect(() => {
    onBusyChange?.(saving);
  }, [saving, onBusyChange]);
  const [errorMessage, setErrorMessage] = useState<string>('');
  const [hookScopeConflict, setHookScopeConflict] = useState<boolean>(false);
  const [restoredNotice, setRestoredNotice] = useState<boolean>(
    () => Boolean(initialDraft.restored && initialDraft.wasQuarantined),
  );
  const [conflictState, setConflictState] = useState<{
    serverRow: EntryTableRow;
    serverSchemaToken: string;
    diffs: ConflictDiff[];
  } | null>(null);
  const [trashedBlocked, setTrashedBlocked] = useState<boolean>(false);

  useEffect(() => {
    titleInputRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!isHierarchical) {
      setParentCandidates([]);
      return;
    }
    let alive = true;
    void listContentEntries(typeKey, 100, 0, {}, row.locale || undefined)
      .then(entries => {
        if (alive) setParentCandidates(entries);
      })
      .catch(() => {
        if (alive) setParentCandidates([]);
      });
    return () => {
      alive = false;
    };
  }, [typeKey, row.locale, isHierarchical, authGeneration]);

  useEffect(() => {
    const controller = new AbortController();
    setTimezoneLoading(true);
    setTimezoneError('');
    void getGeneralSettings(controller.signal)
      .then(general => {
        if (controller.signal.aborted) return;
        const tz = general.timezone;
        const computedLocal = formatUtcToSiteLocal(originalMeta.published_at, tz);
        setSiteTimezone(prev => prev || tz);
        setOriginalMeta(prev => {
          if (prev.timezone) return prev;
          return { ...prev, timezone: tz, published_at_local: computedLocal };
        });
        setPublishedAtLocal(prev => {
          if (initialDraft.restored?.patch.published_at_local !== undefined) return prev;
          return prev || computedLocal;
        });
        setTimezoneLoading(false);
      })
      .catch(cause => {
        if (controller.signal.aborted) return;
        setTimezoneLoading(false);
        setTimezoneError(
          __('Could not load site timezone; publication date editing is temporarily unavailable.'),
        );
        if (cause instanceof ApiClientError && cause.status === 401) {
          onApiError(
            cause,
            __('Could not load site timezone; publication date editing is temporarily unavailable.'),
          );
        }
      });
    return () => controller.abort();
  }, [row.id, authGeneration]);

  const handleTermsLoaded = (loaded: Record<string, TaxonomyTerm[]>) => {
    setTermsByKind(loaded);
    const nextInitial: Record<string, number[]> = {};
    const nextChecked: Record<string, number[]> = {};
    const restoredDeltas = [
      ...(initialDraft.restored?.patch.taxonomies ?? []),
      ...(initialDraft.restored?.patch.taxonomy ? [initialDraft.restored.patch.taxonomy] : []),
    ];
    for (const [kind, list] of Object.entries(loaded)) {
      const validIds = new Set(list.map(t => t.id));
      const baseIds = originalMeta.term_ids.filter(id => validIds.has(id)).sort((a, b) => a - b);
      nextInitial[kind] = baseIds;
      const restored = restoredDeltas.find(delta => delta.key === kind);
      if (restored) {
        if (restored.operation === 'replace') nextChecked[kind] = [...restored.term_ids];
        else if (restored.operation === 'add') {
          nextChecked[kind] = [...new Set([...baseIds, ...restored.term_ids])].sort((a, b) => a - b);
        } else {
          const rm = new Set(restored.term_ids);
          nextChecked[kind] = baseIds.filter(id => !rm.has(id));
        }
      } else {
        nextChecked[kind] = baseIds;
      }
    }
    setInitialTermsByKind(nextInitial);
    setCheckedTermsByKind(prev => (Object.keys(prev).length > 0 ? prev : nextChecked));
  };

  const handleToggleTerm = (kind: string, termId: number, checked: boolean, singleSelect: boolean) => {
    setCheckedTermsByKind(prev => {
      const current = prev[kind] ?? initialTermsByKind[kind] ?? [];
      const next = singleSelect
        ? (checked ? [termId] : [])
        : checked
          ? [...new Set([...current, termId])].sort((a, b) => a - b)
          : current.filter(id => id !== termId);
      return { ...prev, [kind]: next };
    });
  };

  const taxonomyPatch = useMemo(
    () => computeQuickEditTaxonomyPatch(initialTermsByKind, checkedTermsByKind),
    [initialTermsByKind, checkedTermsByKind],
  );

  const currentDraftPatch = useMemo<QuickEditDraftPatch>(() => {
    const patch: QuickEditDraftPatch = {};
    if (isHierarchical && parentId !== (originalMeta.parent_id ?? null)) patch.parent_id = parentId;
    if (supportsMenuOrder && menuOrder !== (originalMeta.menu_order ?? 0)) patch.menu_order = menuOrder;
    if (taxonomyPatch.taxonomy) patch.taxonomy = taxonomyPatch.taxonomy;
    if (taxonomyPatch.taxonomies) patch.taxonomies = taxonomyPatch.taxonomies;
    if (title.trim() !== originalMeta.title) patch.title = title;
    if (slug.trim() !== originalMeta.slug) patch.slug = slug;
    if (supportsDraftPublish && status !== originalMeta.publication_status) {
      patch.publication_status = status;
    }
    if (originalMeta.timezone && publishedAtLocal.trim() !== originalMeta.published_at_local) {
      patch.published_at_local = publishedAtLocal;
      patch.timezone = siteTimezone || originalMeta.timezone;
    }
    return patch;
  }, [
    isHierarchical,
    supportsMenuOrder,
    parentId,
    menuOrder,
    taxonomyPatch,
    title,
    slug,
    status,
    supportsDraftPublish,
    publishedAtLocal,
    siteTimezone,
    originalMeta,
  ]);

  const isDirty = isQuickEditPatchDirty(currentDraftPatch);

  useEffect(() => {
    onDirtyChange(isDirty);
    if (isDirty) {
      editorDraftStore.setQuickEdit({
        kind: 'quick_edit',
        draft_key: editorDraftStore.makeQuickEditKey(typeKey, row.id),
        site_instance_id: siteInstanceId,
        user_id: user.id,
        auth_generation: authGeneration,
        type_key: typeKey,
        entry_id: row.id,
        status: 'active',
        base_version: baseVersion,
        schema_token: activeSchemaToken,
        original: originalMeta,
        patch: currentDraftPatch,
      });
    } else {
      editorDraftStore.deleteQuickEdit(typeKey, row.id);
    }
  }, [
    isDirty,
    currentDraftPatch,
    typeKey,
    row.id,
    siteInstanceId,
    user.id,
    authGeneration,
    baseVersion,
    activeSchemaToken,
    originalMeta,
    onDirtyChange,
  ]);

  const canEditPublishedAt =
    Boolean(siteTimezone) &&
    !timezoneError &&
    (status === 'published' || Boolean(originalMeta.published_at));

  const buildPayload = (): MetadataPatch | null => {
    const payload: MetadataPatch = { expected_schema_token: activeSchemaToken };
    let hasField = false;
    if (currentDraftPatch.parent_id !== undefined) {
      payload.parent_id = parentId;
      hasField = true;
    }
    if (currentDraftPatch.menu_order !== undefined) {
      payload.menu_order = menuOrder;
      hasField = true;
    }
    if (taxonomyPatch.taxonomy) {
      payload.taxonomy = taxonomyPatch.taxonomy;
      hasField = true;
    }
    if (taxonomyPatch.taxonomies) {
      payload.taxonomies = taxonomyPatch.taxonomies;
      hasField = true;
    }
    if (title.trim() !== originalMeta.title) {
      payload.title = title.trim();
      hasField = true;
    }
    if (slug.trim() !== originalMeta.slug) {
      payload.slug = slug.trim();
      hasField = true;
    }
    if (supportsDraftPublish && status !== originalMeta.publication_status) {
      payload.publication_status = status;
      hasField = true;
    }
    if (
      originalMeta.timezone &&
      publishedAtLocal.trim() !== '' &&
      publishedAtLocal.trim() !== originalMeta.published_at_local
    ) {
      payload.published_at = {
        local_datetime:
          publishedAtLocal.trim().length === 16 ? `${publishedAtLocal.trim()}:00` : publishedAtLocal.trim(),
        timezone: siteTimezone || originalMeta.timezone,
      };
      hasField = true;
    }
    return hasField ? payload : null;
  };

  const filteredParentOptions = useMemo(
    () => filterQuickEditParentCandidates(parentCandidates, row.id),
    [parentCandidates, row.id],
  );
  const parentLabelById = useMemo(
    () => new Map(parentCandidates.map(item => [item.id, item.title || `#${item.id}`])),
    [parentCandidates],
  );
  const termNameById = useMemo(() => {
    const map = new Map<number, string>();
    for (const list of Object.values(termsByKind)) {
      for (const t of list) map.set(t.id, t.name);
    }
    return map;
  }, [termsByKind]);

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (saving || !csrfToken || trashedBlocked) return;
    setErrorMessage('');
    setHookScopeConflict(false);
    setRestoredNotice(false);

    const payload = buildPayload();
    if (!payload) {
      setErrorMessage(__('No metadata fields changed.'));
      return;
    }
    if (payload.taxonomy && payload.taxonomy.term_ids.length === 0) {
      const defLabel = taxonomies.find(t => t.key === payload.taxonomy?.key)?.label ?? payload.taxonomy.key;
      const prompt = __('Clear all {{value1}} terms on "{{value2}}"? Other taxonomies remain untouched.', {
        value1: defLabel,
        value2: originalMeta.title,
      });
      if (!(await confirmActionMessage(prompt))) return;
    } else if (
      payload.taxonomies?.some(delta => delta.term_ids.length === 0) &&
      !(await confirmActionMessage(
        __('Clear all terms in the emptied taxonomy selections? Other taxonomies remain untouched.'),
      ))
    ) {
      return;
    }

    setSaving(true);
    try {
      const updated = await patchEntryMetadata(typeKey, row.id, baseVersion, payload, csrfToken);
      editorDraftStore.deleteQuickEdit(typeKey, row.id);
      onDirtyChange(false);
      onSaved(updated);
    } catch (cause) {
      if (cause instanceof ApiClientError && cause.status === 401) {
        onApiError(cause, __('Could not save quick metadata changes.'));
        return;
      }
      if (cause instanceof ApiClientError && cause.status === 412) {
        setErrorMessage(cause.message);
        const refreshed = await onRefreshServerRow();
        if (!refreshed.row) {
          setTrashedBlocked(true);
          return;
        }
        const diffs = buildQuickEditConflictDiffs({
          sr: refreshed.row,
          originalMeta,
          title,
          slug,
          status,
          publishedAtLocal,
          siteTimezone,
          parentId,
          menuOrder,
          checkedTermsByKind,
          parentLabelById,
          termNameById,
        });
        setConflictState({
          serverRow: refreshed.row,
          serverSchemaToken: refreshed.schemaToken || activeSchemaToken,
          diffs,
        });
        return;
      }
      if (isQuickEditTrashedError(cause)) {
        setTrashedBlocked(true);
        setErrorMessage(cause instanceof Error ? cause.message : '');
        return;
      }
      if (isQuickEditHookScopeError(cause)) setHookScopeConflict(true);
      setErrorMessage(
        cause instanceof Error ? cause.message : __('Could not save quick metadata changes.'),
      );
    } finally {
      setSaving(false);
    }
  };

  const handleExplicitRebase = () => {
    if (!conflictState) return;
    const sr = conflictState.serverRow;
    const tz = siteTimezone || originalMeta.timezone;
    const serverLocal = tz ? formatUtcToSiteLocal(sr.published_at, tz) : '';
    const nextOriginal: QuickEditOriginalMetadata = {
      title: sr.title,
      slug: sr.slug,
      publication_status: sr.publication_status,
      published_at: sr.published_at ?? null,
      published_at_local: serverLocal,
      timezone: tz,
      term_ids: [...sr.term_ids],
      locale: sr.locale ?? originalMeta.locale,
      parent_id: sr.parent_id ?? null,
      menu_order: sr.menu_order ?? 0,
    };
    if (title.trim() === originalMeta.title) setTitle(sr.title);
    if (slug.trim() === originalMeta.slug) setSlug(sr.slug);
    if (status === originalMeta.publication_status) setStatus(sr.publication_status);
    if (publishedAtLocal.trim() === originalMeta.published_at_local) setPublishedAtLocal(serverLocal);
    if (parentId === (originalMeta.parent_id ?? null)) setParentId(sr.parent_id ?? null);
    if (menuOrder === (originalMeta.menu_order ?? 0)) setMenuOrder(sr.menu_order ?? 0);
    setOriginalMeta(nextOriginal);
    setBaseVersion(sr.version);
    setActiveSchemaToken(conflictState.serverSchemaToken);
    setConflictState(null);
    setErrorMessage('');
  };

  const handleCancelClick = async () => {
    if (isDirty && !(await confirmActionMessage(__('Discard unsaved Quick Edit changes?')))) return;
    editorDraftStore.deleteQuickEdit(typeKey, row.id);
    onDirtyChange(false);
    onCancel();
  };

  const recoverableSummary = buildQuickEditRecoverableSummary({
    title,
    slug,
    isHierarchical,
    parentId,
    supportsMenuOrder,
    menuOrder,
    taxonomyPatch,
    supportsDraftPublish,
    status,
    publishedAtLocal,
    siteTimezone,
  });

  return (
    <form
      onSubmit={handleSubmit}
      data-testid={`quick-edit-form-${row.id}`}
      aria-label={__('Quick Edit: {{value1}} (#{{value2}})', { value1: row.title, value2: row.id })}
      className="space-y-4 text-sm"
    >
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 pb-2 text-xs text-zinc-500">
        <span>#{row.id} · v{baseVersion}</span>
        <span>
          {__('Last updated:')}{' '}
          <EntrySiteDate value={row.updated_at} />
        </span>
      </div>

      {restoredNotice && (
        <AdminAlert tone="info" data-testid="quick-edit-restored-alert">
          {__('Restored your unsaved Quick Edit changes after signing back in.')}
        </AdminAlert>
      )}

      {trashedBlocked && (
        <QuickEditTrashedNotice
          recoverable={recoverableSummary}
          onOpenTrash={() => onNavigateHash(trashHref)}
          onCancel={() => void handleCancelClick()}
        />
      )}

      {conflictState && !trashedBlocked && (
        <QuickEditConflictAlert diffs={conflictState.diffs} onRebase={handleExplicitRebase} />
      )}

      {errorMessage && !conflictState && !trashedBlocked && (
        <AdminAlert tone="error" role="alert" data-testid="quick-edit-error">
          <div className="space-y-1.5">
            <p>{errorMessage}</p>
            {hookScopeConflict && (
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-xs">
                  {__('A plugin filter needs full-editor access to modify this entry. Open Single Edit to complete your changes.')}
                </span>
                <AdminButton type="button" size="sm" variant="secondary" onClick={() => onNavigateHash(editHref)}>
                  {__('Open Single Edit')}
                </AdminButton>
              </div>
            )}
          </div>
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Title')}</span>
          <input
            ref={titleInputRef}
            type="text"
            data-testid="quick-edit-title"
            className={ADMIN_CONTROL_CLASS}
            value={title}
            maxLength={200}
            disabled={saving || trashedBlocked}
            onChange={e => setTitle(e.target.value)}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Slug')}</span>
          <input
            type="text"
            data-testid="quick-edit-slug"
            className={`${ADMIN_CONTROL_CLASS} font-mono`}
            value={slug}
            maxLength={64}
            disabled={saving || trashedBlocked}
            onChange={e => setSlug(e.target.value)}
          />
        </label>
        {supportsDraftPublish && (
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Publication status')}</span>
            <select
              data-testid="quick-edit-status"
              className={ADMIN_CONTROL_CLASS}
              value={status}
              disabled={saving || trashedBlocked}
              onChange={e => setStatus(e.target.value as 'draft' | 'published')}
            >
              <option value="draft">{__('Draft')}</option>
              <option value="published">{__('Published')}</option>
            </select>
          </label>
        )}
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__('Publication date ({{value1}})', { value1: siteTimezone || 'UTC' })}</span>
          <input
            type="datetime-local"
            step="1"
            data-testid="quick-edit-published-at"
            className={`${ADMIN_CONTROL_CLASS} font-mono`}
            placeholder="YYYY-MM-DDTHH:mm:ss"
            value={publishedAtLocal}
            disabled={saving || trashedBlocked || timezoneLoading || !canEditPublishedAt}
            onChange={e => setPublishedAtLocal(e.target.value)}
          />
          {timezoneLoading ? (
            <span className="text-[11px] font-normal text-zinc-500">{__('Loading site timezone...')}</span>
          ) : timezoneError ? (
            <span className="text-[11px] font-normal text-rose-600">{timezoneError}</span>
          ) : !canEditPublishedAt ? (
            <span className="text-[11px] font-normal text-zinc-500">
              {__('Never-published drafts must be explicitly set to Published to assign a publication date.')}
            </span>
          ) : (
            <span className="text-[11px] font-normal text-zinc-500">
              {__('Exact format YYYY-MM-DDTHH:mm:ss in site timezone {{value1}}. Historical dates on migrated entries may be estimates. Future dates are not supported.', { value1: siteTimezone })}
            </span>
          )}
        </label>
        {isHierarchical && (
          <label htmlFor="quick-edit-parent" className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Parent')}</span>
            <select
              id="quick-edit-parent"
              data-testid="quick-edit-parent"
              className={ADMIN_CONTROL_CLASS}
              value={parentId ?? ''}
              disabled={saving || trashedBlocked}
              onChange={e => setParentId(e.target.value ? Number(e.target.value) : null)}
            >
              <option value="">{__('(No parent)')}</option>
              {parentId !== null && !filteredParentOptions.some(item => item.id === parentId) && (
                <option value={String(parentId)}>#{parentId}</option>
              )}
              {filteredParentOptions.map(item => (
                <option key={item.id} value={String(item.id)}>
                  {item.title || `#${item.id}`}
                </option>
              ))}
            </select>
          </label>
        )}
        {supportsMenuOrder && (
          <label htmlFor="quick-edit-menu-order" className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__('Menu order')}</span>
            <input
              id="quick-edit-menu-order"
              type="number"
              step="1"
              data-testid="quick-edit-menu-order"
              className={ADMIN_CONTROL_CLASS}
              value={menuOrder}
              disabled={saving || trashedBlocked}
              onChange={e => setMenuOrder(Number(e.target.value))}
            />
          </label>
        )}
      </div>

      <QuickEditTaxonomyChecklist
        taxonomies={taxonomies}
        locale={row.locale}
        authGeneration={authGeneration}
        disabled={saving || trashedBlocked}
        checkedByKind={checkedTermsByKind}
        termsByKind={termsByKind}
        onTermsLoaded={handleTermsLoaded}
        onToggleTerm={handleToggleTerm}
        onApiError={onApiError}
      />

      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton
            type="submit"
            variant="primary"
            size="sm"
            loading={saving}
            data-testid="quick-edit-save-btn"
            disabled={saving || !csrfToken || trashedBlocked || Boolean(conflictState)}
          >
            {saving ? __('Saving...') : __('Save Quick Edit')}
          </AdminButton>
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            data-testid="quick-edit-cancel-btn"
            disabled={saving}
            onClick={() => void handleCancelClick()}
          >
            {_x('Cancel', 'quick_edit.cancel')}
          </AdminButton>
        </div>
        <AdminButton
          type="button"
          variant="ghost"
          size="sm"
          className="text-od-accent hover:bg-od-accent-soft/40 hover:text-od-accent"
          onClick={() => onNavigateHash(editHref)}
        >
          {__('Open Single Edit')}
        </AdminButton>
      </div>
    </form>
  );
}
