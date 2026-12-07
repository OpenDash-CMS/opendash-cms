import React, { useCallback, useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  createContentType,
  listContentTypes,
  type ContentTypeDefinitionWithSettings,
  type OwnedContentTypeWithSettings,
} from '../../api/content.ts';
import { listTaxonomyDefinitions, type TaxonomyDefinition } from '../../api/taxonomy.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
  AdminTabPanel,
  AdminTabs,
  type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { AuthUser } from '../../types.ts';
import { buildAttachFieldGroupHash } from '../field-groups/fieldGroupPrefill.ts';
import { ContentTypeDeleteModal } from './ContentTypeDeleteModal.tsx';
import { createCptDraftMemory, scopeKey } from './contentTypeDraftHelpers.ts';
import {
  ContentTypeForm,
  isContentTypeCreationDraftDirty,
  type ContentTypeCreationDraft,
} from './ContentTypeForm.tsx';
import { ContentTypeGeneralPanel } from './ContentTypeGeneralPanel.tsx';
import { ContentTypeRetainedTrashPanel } from './ContentTypeRetainedTrashPanel.tsx';
import { ContentTypeTaxonomiesPanel } from './ContentTypeTaxonomiesPanel.tsx';
import { EditorLayoutConfigurator } from './EditorLayoutConfigurator.tsx';
import { useContentTypeRetainedTrash } from './useContentTypeRetainedTrash.ts';
import { useContentTypeSettings } from './useContentTypeSettings.ts';
import { useContentTypeTaxonomies } from './useContentTypeTaxonomies.ts';

type ContentTypeTabId = 'overview' | 'taxonomies' | 'layout';

interface ContentTypeSchemaSettingsProps {
  /** Passed by App from its authenticated server session; RAM recovery is off without these. */
  user?: AuthUser | null;
  siteInstanceId?: string;
  selectedTypeKey: string | null;
  onSelectTypeKey: (typeKey: string | null) => void;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  onContentTypesChanged: () => void;
  onDirtyChange?: (dirty: boolean) => void;
}

export const ContentTypeSchemaSettings: React.FC<ContentTypeSchemaSettingsProps> = ({
  user,
  siteInstanceId,
  selectedTypeKey,
  onSelectTypeKey,
  csrfToken,
  onApiError,
  onContentTypesChanged,
  onDirtyChange,
}) => {
  const confirmActionMessage = useAdminConfirm();
  useI18n();
  const createScope = scopeKey(siteInstanceId, user, '__new_cpt__');
  const latestCreateScopeRef = useRef(createScope);
  latestCreateScopeRef.current = createScope;
  const [contentTypes, setContentTypes] = useState<OwnedContentTypeWithSettings[]>([]);
  const [createOpenState, setCreateOpenState] = useState(() => ({
    scope: createScope, open: Boolean(createScope && createCptDraftMemory.has(createScope)),
  }));
  const showCreateForm = createOpenState.scope === createScope ? createOpenState.open
    : Boolean(createScope && createCptDraftMemory.has(createScope));
  const [createDirtyState, setCreateDirtyState] = useState(() => ({
    scope: createScope, dirty: Boolean(createScope && createCptDraftMemory.has(createScope)),
  }));
  const createDirty = createDirtyState.scope === createScope ? createDirtyState.dirty
    : Boolean(createScope && createCptDraftMemory.has(createScope));
  const [availableTaxonomies, setAvailableTaxonomies] = useState<TaxonomyDefinition[]>([]);
  const [createNoticeState, setCreateNoticeState] = useState<{
    scope: string | null; message: string; attachTypeKey?: string;
  } | null>(null);
  const createNotice = createNoticeState?.scope === createScope ? createNoticeState.message : '';
  const createAttachKey = createNoticeState?.scope === createScope ? createNoticeState.attachTypeKey : undefined;
  const [revision, setRevision] = useState(0);
  const [activeTab, setActiveTab] = useState<ContentTypeTabId>('overview');
  const [layoutVersion, setLayoutVersion] = useState<number | null>(null);
  const [layoutDirty, setLayoutDirty] = useState(false);
  const latestScopeRef = useRef<string | null>(null);
  const latestTypeRef = useRef<string>('');
  const mountedRef = useRef(true);
  const createFormEpochRef = useRef(0);
  const settingsStateRef = useRef({ saving: false, changed: false });

  useEffect(() => {
    mountedRef.current = true;
    return () => { mountedRef.current = false; };
  }, []);

  const onCreateDraftChange = useCallback((snapshot: ContentTypeCreationDraft) => {
    if (!mountedRef.current || latestCreateScopeRef.current !== createScope) return;
    const dirty = isContentTypeCreationDraftDirty(snapshot);
    if (createScope) {
      if (dirty) createCptDraftMemory.set(createScope, snapshot);
      else createCptDraftMemory.delete(createScope);
    }
    setCreateDirtyState({ scope: createScope, dirty });
  }, [createScope]);

  const onCreateFormDirty = useCallback((dirty: boolean) => {
    if (!mountedRef.current || latestCreateScopeRef.current !== createScope) return;
    setCreateDirtyState(previous => previous.scope === createScope && previous.dirty === dirty
      ? previous : { scope: createScope, dirty });
  }, [createScope]);

  const toggleCreateForm = async () => {
    if (!showCreateForm) {
      setCreateNoticeState(null);
      createFormEpochRef.current += 1;
      setCreateOpenState({ scope: createScope, open: true });
      return;
    }
    if (createDirty && !(await confirmActionMessage(__("Discard the unsaved new content type form?")))) return;
    createFormEpochRef.current += 1;
    if (createScope) createCptDraftMemory.delete(createScope);
    setCreateDirtyState({ scope: createScope, dirty: false });
    setCreateOpenState({ scope: createScope, open: false });
  };

  useEffect(() => {
    let cancelled = false;
    void listContentTypes()
      .then(list => {
        if (cancelled) return;
        setContentTypes(list);
        if (!selectedTypeKey && list.length > 0) onSelectTypeKey(list[0].descriptor.key);
      })
      .catch(err => { if (!cancelled) onApiError(err, __("Could not load the content type list.")); });
    return () => { cancelled = true; };
  }, [revision]);

  const activeType = contentTypes.find(ct => ct.descriptor.key === selectedTypeKey) ?? null;
  const activeKey = activeType?.descriptor.key ?? '';
  const currentIdentity = activeType ? `${activeKey}:${activeType.version}` : '';
  const selectedScope = scopeKey(siteInstanceId, user, activeKey);
  latestScopeRef.current = selectedScope;
  latestTypeRef.current = activeKey;
  const isBuiltin = activeKey === 'post' || activeKey === 'page';
  const isPattern = activeKey === 'pattern';
  const unsupportedTaxonomies = isPattern || activeKey === 'section';
  const isDormantOrdinaryCpt = Boolean(
    activeType && user?.role === 'admin' && activeKey !== 'pattern' && activeKey !== 'section'
    && (activeType.status !== 'active' || activeType.declaration_state === 'withdrawn'),
  );
  const canEditSettings = Boolean(activeType && (activeType.owner.kind === 'user' || (activeType.owner.kind === 'core' && isBuiltin)));
  const canEditAnyOverview = Boolean(activeType && !isPattern && (canEditSettings || activeType.owner.kind === 'theme' || activeType.owner.kind === 'plugin'));
  const canEditTaxonomies = Boolean(activeType && !unsupportedTaxonomies && user?.role === 'admin');

  const tax = useContentTypeTaxonomies({
    activeType, activeKey, currentIdentity, selectedScope, unsupportedTaxonomies, canEditTaxonomies,
    csrfToken, revision, savingSettings: settingsStateRef.current.saving, settingsChanged: settingsStateRef.current.changed,
    getSettingsState: () => settingsStateRef.current, confirmActionMessage, onApiError,
    onUpdatedContentType: (updated, allTypes) => {
      setContentTypes(previous => allTypes ?? previous.map(item => item.descriptor.key === activeKey ? updated : item));
    },
    onTriggerReload: () => setRevision(r => r + 1),
    onContentTypesChanged, mountedRef, latestScopeRef, latestTypeRef,
  });

  const settings = useContentTypeSettings({
    activeType, activeKey, currentIdentity, selectedScope, isBuiltin, canEditSettings, canEditAnyOverview,
    csrfToken, taxonomyBusy: tax.taxonomyBusy, taxonomyChanged: tax.taxonomyChanged,
    taxonomyLoaded: tax.taxonomyLoaded, taxonomyDraft: tax.taxonomyDraft, rememberTaxonomyDraft: tax.rememberTaxonomyDraft,
    createScope, confirmActionMessage, onApiError, onContentTypesChanged,
    onTriggerReload: () => setRevision(r => r + 1), onSetContentTypes: setContentTypes,
    onSelectTypeKey, onCreateNotice: setCreateNoticeState, mountedRef, latestScopeRef,
  });
  settingsStateRef.current = { saving: settings.savingSettings, changed: settings.settingsChanged };

  const trash = useContentTypeRetainedTrash({
    activeKey, enabled: isDormantOrdinaryCpt, csrfToken, confirmActionMessage,
    onApiError, onTriggerReload: () => setRevision(r => r + 1), onContentTypesChanged, mountedRef,
  });

  const settingsDirtyRef = useRef(false);
  settingsDirtyRef.current = Boolean(settings.settingsChanged || tax.taxonomyChanged || layoutDirty);

  useEffect(() => {
    setLayoutDirty(false);
  }, [activeType?.descriptor.key, activeType?.version, selectedScope]);

  useEffect(() => {
    onDirtyChange?.(createDirty || settings.settingsChanged || tax.taxonomyChanged || layoutDirty);
    return () => onDirtyChange?.(false);
  }, [createDirty, settings.settingsChanged, tax.taxonomyChanged, layoutDirty, onDirtyChange]);

  useEffect(() => {
    let active = true;
    void listTaxonomyDefinitions().then(defs => { if (active) setAvailableTaxonomies(defs); }).catch(() => {});
    return () => { active = false; };
  }, [revision]);

  const handleCreate = async (def: ContentTypeDefinitionWithSettings): Promise<boolean> => {
    if (!csrfToken) return false;
    if (settings.settingsChanged || tax.taxonomyChanged) {
      settings.setSettingsError(__("Save or discard the current CPT/taxonomy changes before creating a new content type."));
      return false;
    }
    const requestScope = createScope;
    const requestFormEpoch = createFormEpochRef.current;
    const submittedSnapshot = requestScope ? createCptDraftMemory.get(requestScope) : undefined;
    try {
      const created = await createContentType(def, csrfToken);
      const sameSubmittedDraft = !requestScope || createCptDraftMemory.get(requestScope) === submittedSnapshot;
      if (requestScope && sameSubmittedDraft) createCptDraftMemory.delete(requestScope);
      if (!mountedRef.current || latestCreateScopeRef.current !== requestScope || createFormEpochRef.current !== requestFormEpoch) return false;
      setRevision(r => r + 1);
      onContentTypesChanged();
      const attachTypeKey = created.descriptor.key !== 'pattern' && created.descriptor.key !== 'section' ? created.descriptor.key : undefined;
      if (!sameSubmittedDraft || settingsDirtyRef.current) {
        if (sameSubmittedDraft) {
          setCreateDirtyState({ scope: requestScope, dirty: false });
          setCreateOpenState({ scope: requestScope, open: false });
        }
        const message = __("Created CPT {{value1}}, but other changes remain unsaved. Your input is retained; save or discard changes before switching screens.", { value1: created.descriptor.key });
        settings.setSettingsError(message);
        setCreateNoticeState({ scope: requestScope, message, attachTypeKey });
        return sameSubmittedDraft;
      }
      setCreateDirtyState({ scope: requestScope, dirty: false });
      setCreateOpenState({ scope: requestScope, open: false });
      onDirtyChange?.(false);
      setCreateNoticeState({ scope: requestScope, message: __("Created CPT {{value1}}.", { value1: created.descriptor.key }), attachTypeKey });
      onSelectTypeKey(created.descriptor.key);
      return true;
    } catch (cause) {
      if (mountedRef.current && latestCreateScopeRef.current === requestScope && cause instanceof ApiClientError && cause.status === 401) {
        onApiError(cause, __("Your session expired while creating the CPT; unsaved input is retained."));
      }
      throw cause;
    }
  };

  return (
    <section className="space-y-6" data-testid="content-type-schema-settings">
      <AdminPageHeader
        eyebrow={__("Content Models / Content types")}
        title={__("Content types")}
        description={__("Configure schema, extension field groups and Single Edit layout for each content type.")}
        actions={
          <AdminButton variant={showCreateForm ? 'secondary' : 'primary'} size="md" onClick={toggleCreateForm}>
            {showCreateForm ? __("Close CPT creation form") : __("+ Create content type")}
          </AdminButton>
        }
      />

      {createNotice && (
        <AdminAlert tone="info">
          <span>{createNotice}</span>
          {createAttachKey && (
            <a href={buildAttachFieldGroupHash('content_type', createAttachKey)} className="ml-2 font-medium text-od-accent hover:underline">
              {__("Attach field group")}
            </a>
          )}
        </AdminAlert>
      )}

      {showCreateForm && (
        <AdminSubPanel className="space-y-3">
          <ContentTypeForm
            key={createScope ?? 'unverified-identity'}
            disabled={!csrfToken}
            availableTaxonomies={availableTaxonomies}
            onCreate={handleCreate}
            initialDraft={createScope ? createCptDraftMemory.get(createScope) ?? null : null}
            onDraftChange={onCreateDraftChange}
            onDirtyChange={onCreateFormDirty}
          />
          {createDirty && (
            <p role="status" className="text-xs text-zinc-600">
              {createScope
                ? __("Unsaved CPT input is retained in memory by site and account when your session expires. Reloading the browser clears the draft.")
                : __("The site/account could not be verified for draft recovery; save before leaving this screen.")}
            </p>
          )}
          <div>
            <AdminButton variant="secondary" size="sm" onClick={toggleCreateForm}>
              {__("Close form / discard unsaved input")}
            </AdminButton>
          </div>
        </AdminSubPanel>
      )}

      <div className="flex flex-wrap gap-2 border-b border-zinc-200 pb-3">
        {contentTypes.map(ct => {
          const active = selectedTypeKey === ct.descriptor.key;
          return (
            <AdminButton
              key={ct.descriptor.key} type="button" size="sm" variant={active ? 'primary' : 'secondary'}
              aria-pressed={active} disabled={tax.taxonomyBusy || settings.savingSettings}
              onClick={() => { if (ct.descriptor.key !== selectedTypeKey) onSelectTypeKey(ct.descriptor.key); }}
            >
              {metadataLabel(ct.descriptor, 'label', ct.descriptor.label)} ({ct.descriptor.key})
            </AdminButton>
          );
        })}
      </div>

      {activeType && (() => {
        const cptTabs: AdminTabItem<ContentTypeTabId>[] = [
          { id: 'overview', label: __("Overview & settings"), dirty: settings.settingsChanged || settings.settingsStale },
          {
            id: 'taxonomies', label: _x("Taxonomies", "content_types.tab_taxonomies"),
            badge: unsupportedTaxonomies ? undefined : tax.taxonomyLoaded ? tax.taxonomyDraft.length : undefined,
            dirty: Boolean(tax.taxonomyChanged || tax.taxonomyLoaded?.stale),
          },
          { id: 'layout', label: __("Editor layout"), badge: layoutVersion !== null ? `v${layoutVersion}` : undefined, dirty: layoutDirty },
        ];

        return (
          <div className="space-y-4">
            <AdminSubPanel className="px-4 pt-4 pb-0 sm:px-5">
              <div className="flex flex-wrap items-start justify-between gap-3 pb-4">
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="text-lg font-semibold text-zinc-950">{metadataLabel(activeType.descriptor, 'label', activeType.descriptor.label)}</h3>
                    <AdminBadge tone="neutral">v{activeType.version}</AdminBadge>
                    {settings.canonicalSettings && (
                      <AdminBadge tone={settings.canonicalSettings.public ? 'success' : 'neutral'}>
                        {settings.canonicalSettings.public ? __("Public") : __("Private")}
                      </AdminBadge>
                    )}
                    {settings.canonicalSettings?.has_archive && <AdminBadge tone="neutral">{__("Archive")}</AdminBadge>}
                    {settings.canonicalSettings?.hierarchical && <AdminBadge tone="neutral">{__("Hierarchical")}</AdminBadge>}
                  </div>
                  <p className="mt-1 text-xs text-zinc-500">
                    {__("Key")}: <code className="rounded bg-zinc-100 px-1 py-0.5 font-mono text-zinc-700">{activeType.descriptor.key}</code> ·{' '}
                    {__("Owner")}: {enumLabel(activeType.owner.kind)}
                    {activeType.rewrite_base ? <> · <code className="rounded bg-zinc-100 px-1 py-0.5 font-mono text-zinc-700">/{activeType.rewrite_base}/</code></> : null}
                  </p>
                </div>
                <div className="text-xs text-zinc-600">
                  {__("Supports")} ({settings.canonicalSettings?.supports.length ?? 0}):{' '}
                  <span className="font-mono text-zinc-700">{settings.canonicalSettings?.supports.join(', ') || _x("None", "feature.content")}</span>
                </div>
              </div>
              <AdminTabs tabs={cptTabs} activeId={activeTab} onChange={setActiveTab} ariaLabel={__("Content type configuration sections")} testId="content-type-tabs" idPrefix="content-type" wrap className="border-b-0" />
            </AdminSubPanel>

            <AdminTabPanel active={activeTab === 'overview'} id="content-type-panel-overview" labelledBy="content-type-tab-overview">
              <ContentTypeGeneralPanel
                activeType={activeType} isBuiltin={isBuiltin} isPattern={isPattern}
                canEditSettings={canEditSettings} canEditMetadata={activeType.owner.kind === 'user'}
                csrfToken={csrfToken} savingSettings={settings.savingSettings} taxonomyBusy={tax.taxonomyBusy}
                settingsChanged={settings.settingsChanged} settingsStale={settings.settingsStale} settingsError={settings.settingsError}
                settingsNotice={settings.settingsNotice} resetTick={settings.settingsResetTick}
                editLabel={settings.editLabel} editSingularLabel={settings.editSingularLabel} editDescription={settings.editDescription}
                editRewriteBase={settings.editRewriteBase} editSettings={settings.editSettings} availableTaxonomies={availableTaxonomies}
                onChangeLabel={label => settings.updateMetaField({ label })}
                onChangeSingularLabel={singularLabel => settings.updateMetaField({ singularLabel })}
                onChangeDescription={description => settings.updateMetaField({ description })}
                onChangeRewriteBase={rewriteBase => settings.updateMetaField({ rewriteBase })}
                onChangeSettings={patch => settings.updateMetaField({ settings: { ...settings.editSettings, ...patch } })}
                onToggleSupport={settings.toggleSupport} onSubmit={settings.handleUpdateSettings}
                onRebase={() => void settings.rebaseSettingsDraft()}
                onDiscardChanges={() => void settings.handleDiscardSettings()}
                onReloadFromServer={() => void settings.handleReloadSettings()}
                onRequestDelete={activeType.owner.kind === 'user' ? () => { settings.setDeleteCptError(''); settings.setDeleteDialogOpen(true); } : undefined}
              />
              <ContentTypeDeleteModal
                open={settings.deleteDialogOpen} typeKey={activeType.descriptor.key}
                label={metadataLabel(activeType.descriptor, 'label', activeType.descriptor.label)}
                busy={settings.deletingCpt} error={settings.deleteCptError}
                onConfirm={() => void settings.handleDeleteCpt()} onCancel={() => settings.setDeleteDialogOpen(false)}
              />
              {isDormantOrdinaryCpt && (
                <ContentTypeRetainedTrashPanel
                  activeKey={activeKey} csrfToken={csrfToken} retainedTrash={trash.retainedTrash}
                  retainedTrashOffset={trash.retainedTrashOffset} retainedTrashLoading={trash.retainedTrashLoading}
                  retainedTrashError={trash.retainedTrashError} retainedTrashProviderActive={trash.retainedTrashProviderActive}
                  retainedTrashBusyId={trash.retainedTrashBusyId} onReload={trash.reloadRetainedTrash}
                  onChangeOffset={trash.setRetainedTrashOffset} onPurgeRow={row => void trash.handlePurgeRetainedRow(row)}
                />
              )}
            </AdminTabPanel>

            <AdminTabPanel active={activeTab === 'taxonomies'} id="content-type-panel-taxonomies" labelledBy="content-type-tab-taxonomies">
              <ContentTypeTaxonomiesPanel
                activeType={activeType} unsupportedTaxonomies={unsupportedTaxonomies}
                canEditTaxonomies={canEditTaxonomies} taxonomyLoaded={tax.taxonomyLoaded}
                taxonomyDraft={tax.taxonomyDraft} taxonomyChanged={tax.taxonomyChanged}
                taxonomyBusy={tax.taxonomyBusy} savingSettings={settings.savingSettings} csrfToken={csrfToken}
                selectedScope={selectedScope} taxonomyNotice={tax.taxonomyNotice} taxonomyError={tax.taxonomyError}
                onChangeDraft={tax.changeTaxonomyDraft} onClearAll={tax.clearAllTaxonomies}
                onSubmit={tax.handleUpdateTaxonomies} onRebase={() => void tax.rebaseTaxonomyDraft()}
                onDiscard={() => void tax.discardTaxonomyDraft()}
              />
            </AdminTabPanel>

            <AdminTabPanel active={activeTab === 'layout'} id="content-type-panel-layout" labelledBy="content-type-tab-layout">
              <EditorLayoutConfigurator
                typeKey={activeType.descriptor.key} csrfToken={csrfToken} onApiError={onApiError}
                onVersionChange={setLayoutVersion} onDirtyChange={setLayoutDirty}
              />
            </AdminTabPanel>
          </div>
        );
      })()}
    </section>
  );
};
