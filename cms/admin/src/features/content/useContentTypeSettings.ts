import type React from 'react';
import { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  deleteContentType,
  effectiveContentTypeSettings,
  listContentTypes,
  updateContentType,
  type ContentSupport,
  type ContentTypeSettings,
  type OwnedContentTypeWithSettings,
} from '../../api/content.ts';
import { __ } from '../../i18n/index.tsx';
import {
  buildRebasedCptDraft,
  copySettings,
  settingsDiffer,
  settingsDraftMemory,
  taxonomyDraftMemory,
  type LoadedTaxonomyState,
} from './contentTypeDraftHelpers.ts';

interface UseContentTypeSettingsArgs {
  activeType: OwnedContentTypeWithSettings | null;
  activeKey: string;
  currentIdentity: string;
  selectedScope: string | null;
  isBuiltin: boolean;
  canEditSettings: boolean;
  canEditAnyOverview: boolean;
  csrfToken: string | null;
  taxonomyBusy: boolean;
  taxonomyChanged: boolean;
  taxonomyLoaded: LoadedTaxonomyState | null;
  taxonomyDraft: string[];
  rememberTaxonomyDraft: (state: LoadedTaxonomyState, next: string[], scope?: string | null) => void;
  createScope: string | null;
  confirmActionMessage: (msg: string) => Promise<boolean>;
  onApiError: (error: unknown, fallback: string) => void;
  onContentTypesChanged: () => void;
  onTriggerReload: () => void;
  onSetContentTypes: (types: OwnedContentTypeWithSettings[]) => void;
  onSelectTypeKey: (key: string | null) => void;
  onCreateNotice: (state: { scope: string | null; message: string; attachTypeKey?: string } | null) => void;
  mountedRef: React.RefObject<boolean>;
  latestScopeRef: React.RefObject<string | null>;
}

export function useContentTypeSettings({
  activeType,
  activeKey,
  currentIdentity,
  selectedScope,
  isBuiltin,
  canEditSettings,
  canEditAnyOverview,
  csrfToken,
  taxonomyBusy,
  taxonomyChanged,
  taxonomyLoaded,
  taxonomyDraft,
  rememberTaxonomyDraft,
  createScope,
  confirmActionMessage,
  onApiError,
  onContentTypesChanged,
  onTriggerReload,
  onSetContentTypes,
  onSelectTypeKey,
  onCreateNotice,
  mountedRef,
  latestScopeRef,
}: UseContentTypeSettingsArgs) {
  const [editLabel, setEditLabel] = useState('');
  const [editSingularLabel, setEditSingularLabel] = useState('');
  const [editDescription, setEditDescription] = useState('');
  const [editRewriteBase, setEditRewriteBase] = useState('');
  const [editSettings, setEditSettings] = useState<ContentTypeSettings>(effectiveContentTypeSettings('post'));
  const [draftIdentity, setDraftIdentity] = useState('');
  const [savingSettings, setSavingSettings] = useState(false);
  const [settingsStale, setSettingsStale] = useState(false);
  const [settingsError, setSettingsError] = useState('');
  const [settingsNotice, setSettingsNotice] = useState('');
  const [settingsResetTick, setSettingsResetTick] = useState(0);
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false);
  const [deletingCpt, setDeletingCpt] = useState(false);
  const [deleteCptError, setDeleteCptError] = useState('');

  const canonicalSettings = activeType ? effectiveContentTypeSettings(activeKey, activeType.descriptor.settings) : null;
  const baselineMeta = activeType && canonicalSettings ? {
    label: activeType.descriptor.label,
    singularLabel: activeType.descriptor.singular_label ?? '',
    description: activeType.descriptor.description ?? '',
    rewriteBase: activeType.rewrite_base ?? '',
    settings: canonicalSettings,
  } : null;
  const currentMeta = {
    label: editLabel, singularLabel: editSingularLabel, description: editDescription,
    rewriteBase: editRewriteBase, settings: editSettings,
  };
  const settingsChanged = draftIdentity.startsWith(`${activeKey}:`) && baselineMeta !== null && settingsDiffer(currentMeta, baselineMeta);

  const persistSettingsInput = (nextMeta: typeof currentMeta) => {
    if (!selectedScope || !activeType || !baselineMeta) return;
    const previous = settingsDraftMemory.get(selectedScope);
    const changed = settingsDiffer(nextMeta, baselineMeta);
    if (!changed && !settingsStale) {
      settingsDraftMemory.delete(selectedScope);
      return;
    }
    settingsDraftMemory.set(selectedScope, {
      baseVersion: previous?.baseVersion ?? activeType.version,
      baselineLabel: previous?.baselineLabel ?? baselineMeta.label,
      baselineSingularLabel: previous?.baselineSingularLabel ?? baselineMeta.singularLabel,
      baselineDescription: previous?.baselineDescription ?? baselineMeta.description,
      baselineRewriteBase: previous?.baselineRewriteBase ?? baselineMeta.rewriteBase,
      baselineSettings: copySettings(previous?.baselineSettings ?? baselineMeta.settings),
      label: nextMeta.label, singularLabel: nextMeta.singularLabel, description: nextMeta.description,
      rewriteBase: nextMeta.rewriteBase, settings: copySettings(nextMeta.settings),
      stale: previous?.stale ?? settingsStale,
    });
  };

  const updateMetaField = (patch: Partial<typeof currentMeta>) => {
    const next = { ...currentMeta, ...patch };
    persistSettingsInput(next);
    if (patch.label !== undefined) setEditLabel(patch.label);
    if (patch.singularLabel !== undefined) setEditSingularLabel(patch.singularLabel);
    if (patch.description !== undefined) setEditDescription(patch.description);
    if (patch.rewriteBase !== undefined) setEditRewriteBase(patch.rewriteBase);
    if (patch.settings !== undefined) setEditSettings(patch.settings);
    setSettingsError('');
    setSettingsNotice('');
  };

  const toggleSupport = (support: ContentSupport, enabled: boolean) => {
    updateMetaField({
      settings: {
        ...editSettings,
        supports: enabled ? Array.from(new Set([...editSettings.supports, support])) : editSettings.supports.filter(item => item !== support),
      },
    });
  };

  useEffect(() => {
    setDeleteDialogOpen(false); setDeleteCptError(''); setSettingsNotice('');
    if (activeType) {
      const saved = selectedScope ? settingsDraftMemory.get(selectedScope) : null;
      if (saved) {
        setDraftIdentity(`${activeType.descriptor.key}:${saved.baseVersion}`);
        setEditLabel(saved.label); setEditSingularLabel(saved.singularLabel);
        setEditDescription(saved.description); setEditRewriteBase(saved.rewriteBase);
        setEditSettings(copySettings(saved.settings));
        const stale = saved.stale || saved.baseVersion !== activeType.version;
        setSettingsStale(stale);
        if (stale) setSettingsError(__("The CPT version changed. Your input is retained; review the latest version before saving."));
      } else {
        setDraftIdentity(`${activeType.descriptor.key}:${activeType.version}`);
        setEditLabel(activeType.descriptor.label); setEditSingularLabel(activeType.descriptor.singular_label ?? '');
        setEditDescription(activeType.descriptor.description ?? ''); setEditRewriteBase(activeType.rewrite_base ?? '');
        setEditSettings(effectiveContentTypeSettings(activeType.descriptor.key, activeType.descriptor.settings));
        setSettingsStale(false); setSettingsError('');
      }
      setSettingsResetTick(t => t + 1);
    }
  }, [activeType?.descriptor.key, activeType?.version, selectedScope]);

  const handleUpdateSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeType || !canEditAnyOverview || draftIdentity !== currentIdentity || settingsStale || !csrfToken || savingSettings || taxonomyBusy) return;
    const requestScope = selectedScope;
    const savedAtSubmit = requestScope ? settingsDraftMemory.get(requestScope) : undefined;
    setSavingSettings(true); setSettingsError(''); setSettingsNotice('');
    try {
      if (taxonomyLoaded && taxonomyChanged) rememberTaxonomyDraft(taxonomyLoaded, taxonomyDraft);
      const isUserOwned = activeType.owner.kind === 'user';
      await updateContentType(
        activeType.descriptor.key,
        activeType.version,
        {
          key: activeType.descriptor.key,
          label: isUserOwned ? editLabel.trim() : activeType.descriptor.label,
          ...(isUserOwned ? { singular_label: editSingularLabel.trim() || null, description: editDescription.trim() || null } : {}),
          ...(!isBuiltin ? { rewrite_base: editRewriteBase.trim() || null } : {}),
          ...(canEditSettings ? { settings: { ...editSettings, publication: isBuiltin ? 'draft_publish' : editSettings.publication } } : {}),
        },
        csrfToken,
      );
      if (requestScope && settingsDraftMemory.get(requestScope) === savedAtSubmit) settingsDraftMemory.delete(requestScope);
      if (!mountedRef.current || latestScopeRef.current !== requestScope) return;
      setSettingsStale(false);
      setSettingsNotice(__("Saved {{value1}} configuration.", { value1: activeType.descriptor.label }));
      setSettingsResetTick(t => t + 1);
      onTriggerReload();
      onContentTypesChanged();
    } catch (err) {
      if (!mountedRef.current || latestScopeRef.current !== requestScope) return;
      if (err instanceof ApiClientError && err.status === 412) {
        setSettingsStale(true);
        if (requestScope) {
          const saved = settingsDraftMemory.get(requestScope);
          if (saved) settingsDraftMemory.set(requestScope, { ...saved, stale: true });
        }
        setSettingsError(__("The configuration changed elsewhere (412). Your input is retained; load the latest version before saving again."));
      } else if (err instanceof ApiClientError && err.status === 409) {
        setSettingsError(__("Configuration conflict (409): {{value1}}. Your current input is retained.", { value1: err.message }));
      } else if (err instanceof ApiClientError && err.status === 400) {
        setSettingsError(err.message);
      } else {
        onApiError(err, __("Could not update the content type."));
      }
    } finally {
      if (mountedRef.current && latestScopeRef.current === requestScope) setSavingSettings(false);
    }
  };

  const resetLocalSettingsToBaseline = () => {
    if (selectedScope) settingsDraftMemory.delete(selectedScope);
    setSettingsStale(false);
    if (activeType && canonicalSettings) {
      setEditLabel(activeType.descriptor.label); setEditSingularLabel(activeType.descriptor.singular_label ?? '');
      setEditDescription(activeType.descriptor.description ?? ''); setEditRewriteBase(activeType.rewrite_base ?? '');
      setEditSettings(copySettings(canonicalSettings)); setDraftIdentity(currentIdentity);
    }
    setSettingsResetTick(t => t + 1); setSettingsError(''); setSettingsNotice('');
  };

  const handleDiscardSettings = async () => {
    if (settingsChanged && !(await confirmActionMessage(__("Discard unsaved changes?")))) return;
    resetLocalSettingsToBaseline();
  };

  const handleReloadSettings = async () => {
    if (settingsChanged && !(await confirmActionMessage(__("Discard unsaved changes and reload from server?")))) return;
    resetLocalSettingsToBaseline();
    onTriggerReload();
  };

  const handleDeleteCpt = async () => {
    if (!activeType || activeType.owner.kind !== 'user' || !csrfToken || deletingCpt) return;
    setDeletingCpt(true); setDeleteCptError('');
    try {
      await deleteContentType(activeType.descriptor.key, activeType.version, csrfToken);
      if (!mountedRef.current) return;
      if (selectedScope) { settingsDraftMemory.delete(selectedScope); taxonomyDraftMemory.delete(selectedScope); }
      setDeleteDialogOpen(false);
      onCreateNotice({ scope: createScope, message: __("Deleted CPT {{value1}}.", { value1: activeType.descriptor.key }) });
      onSelectTypeKey(null);
      onTriggerReload();
      onContentTypesChanged();
    } catch (err) {
      if (!mountedRef.current) return;
      if (err instanceof ApiClientError && (err.status === 409 || err.status === 412 || err.status === 400)) setDeleteCptError(err.message);
      else {
        setDeleteCptError(err instanceof Error ? err.message : __("Could not delete the content type."));
        onApiError(err, __("Could not delete the content type."));
      }
    } finally {
      if (mountedRef.current) setDeletingCpt(false);
    }
  };

  const rebaseSettingsDraft = async () => {
    if (!activeType || !settingsStale || savingSettings || !selectedScope) return;
    const requestScope = selectedScope;
    setSavingSettings(true);
    try {
      const types = await listContentTypes();
      if (!mountedRef.current || latestScopeRef.current !== requestScope) return;
      const fresh = types.find(item => item.descriptor.key === activeKey);
      if (!fresh) { setSettingsError(__("The CPT was deleted; your input is retained for copying.")); return; }
      const saved = settingsDraftMemory.get(requestScope);
      if (!saved) { setSettingsError(__("There is no CPT draft to review; use Reload from server.")); return; }
      const rebased = buildRebasedCptDraft(activeKey, fresh, saved);
      if (rebased.conflicts.length && !(await confirmActionMessage(__("The server also changed {{value1}}. Keep your current values when reviewing the latest CPT?", { value1: rebased.conflicts.join(', ') })))) return;
      settingsDraftMemory.set(requestScope, rebased.nextDraft);
      onSetContentTypes(types);
      setEditLabel(rebased.mergedLabel); setEditSingularLabel(rebased.mergedSingular);
      setEditDescription(rebased.mergedDesc); setEditRewriteBase(rebased.mergedRewrite);
      setEditSettings(rebased.mergedSettings); setDraftIdentity(`${activeKey}:${fresh.version}`);
      setSettingsStale(false); setSettingsResetTick(t => t + 1);
      setSettingsError(__("Reviewed the latest CPT version; your changes are retained. Review before saving."));
    } catch (cause) {
      if (!mountedRef.current || latestScopeRef.current !== requestScope) return;
      setSettingsError(cause instanceof Error ? cause.message : __("Could not review the CPT version."));
      if (cause instanceof ApiClientError && cause.status === 401) onApiError(cause, __("Your session expired while reviewing the CPT configuration."));
    } finally {
      if (mountedRef.current && latestScopeRef.current === requestScope) setSavingSettings(false);
    }
  };

  return {
    canonicalSettings, editLabel, editSingularLabel, editDescription, editRewriteBase, editSettings,
    savingSettings, settingsStale, settingsError, setSettingsError, settingsNotice, settingsResetTick,
    settingsChanged,
    deleteDialogOpen, setDeleteDialogOpen, deletingCpt, deleteCptError, setDeleteCptError,
    updateMetaField, toggleSupport, handleUpdateSettings, handleDiscardSettings, handleReloadSettings,
    handleDeleteCpt, rebaseSettingsDraft,
  };
}
