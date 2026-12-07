import type React from 'react';
import { useEffect, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { listContentTypes, type OwnedContentTypeWithSettings } from '../../api/content.ts';
import { listTaxonomyDefinitions } from '../../api/taxonomy.ts';
import { __ } from '../../i18n/index.tsx';
import {
  getConfiguredTaxonomies,
  putTaxonomyEligibility,
  sameKeys,
  taxonomyDraftMemory,
  type LoadedTaxonomyState,
} from './contentTypeDraftHelpers.ts';

interface UseContentTypeTaxonomiesArgs {
  activeType: OwnedContentTypeWithSettings | null;
  activeKey: string;
  currentIdentity: string;
  selectedScope: string | null;
  unsupportedTaxonomies: boolean;
  canEditTaxonomies: boolean;
  csrfToken: string | null;
  revision: number;
  savingSettings: boolean;
  getSettingsState?: () => { saving: boolean; changed: boolean };
  settingsChanged: boolean;
  confirmActionMessage: (msg: string) => Promise<boolean>;
  onApiError: (error: unknown, fallback: string) => void;
  onUpdatedContentType: (updated: OwnedContentTypeWithSettings, allTypes?: OwnedContentTypeWithSettings[]) => void;
  onTriggerReload: () => void;
  onContentTypesChanged: () => void;
  mountedRef: React.RefObject<boolean>;
  latestScopeRef: React.RefObject<string | null>;
  latestTypeRef: React.RefObject<string>;
}

export function useContentTypeTaxonomies({
  activeType,
  activeKey,
  currentIdentity,
  selectedScope,
  unsupportedTaxonomies,
  canEditTaxonomies,
  csrfToken,
  revision,
  savingSettings,
  getSettingsState,
  settingsChanged,
  confirmActionMessage,
  onApiError,
  onUpdatedContentType,
  onTriggerReload,
  onContentTypesChanged,
  mountedRef,
  latestScopeRef,
  latestTypeRef,
}: UseContentTypeTaxonomiesArgs) {
  const [taxonomyState, setTaxonomyState] = useState<LoadedTaxonomyState | null>(null);
  const [taxonomyDraft, setTaxonomyDraft] = useState<string[]>([]);
  const [taxonomyBusy, setTaxonomyBusy] = useState(false);
  const [taxonomyError, setTaxonomyError] = useState('');
  const [taxonomyNotice, setTaxonomyNotice] = useState('');

  const taxonomyLoaded = taxonomyState?.identity === currentIdentity ? taxonomyState : null;
  const taxonomyChanged = Boolean(taxonomyLoaded && !sameKeys(taxonomyDraft, taxonomyLoaded.applied));

  const rememberTaxonomyDraft = (state: LoadedTaxonomyState, next: string[], scope = selectedScope) => {
    if (!scope) return;
    if (!sameKeys(next, state.applied) || state.stale) {
      taxonomyDraftMemory.set(scope, {
        baseVersion: state.baseVersion,
        baseline: [...state.applied],
        selected: [...next],
        stale: state.stale,
      });
    } else {
      taxonomyDraftMemory.delete(scope);
    }
  };

  useEffect(() => {
    if (taxonomyLoaded) rememberTaxonomyDraft(taxonomyLoaded, taxonomyDraft);
  }, [selectedScope, taxonomyLoaded, taxonomyDraft]);

  useEffect(() => {
    if (!currentIdentity || !activeKey || unsupportedTaxonomies) {
      setTaxonomyState(null);
      setTaxonomyError('');
      return;
    }
    let active = true;
    const controller = new AbortController();
    setTaxonomyState(null);
    setTaxonomyError('');
    setTaxonomyNotice('');
    void Promise.all([listTaxonomyDefinitions(controller.signal), getConfiguredTaxonomies(activeKey, controller.signal)])
      .then(([available, applied]) => {
        if (!active || controller.signal.aborted) return;
        const remembered = selectedScope ? taxonomyDraftMemory.get(selectedScope) : undefined;
        if (remembered) {
          const stale = remembered.stale || remembered.baseVersion !== applied.type_version
            || activeType!.version !== applied.type_version || !sameKeys(remembered.baseline, applied.taxonomies);
          setTaxonomyDraft([...remembered.selected]);
          setTaxonomyState({
            identity: currentIdentity,
            available,
            applied: [...remembered.baseline],
            baseVersion: remembered.baseVersion,
            stale,
          });
          setTaxonomyNotice(stale
            ? __("Your selection was recovered, but the CPT or taxonomy configuration has changed on the server. Review it before saving.")
            : __("Recovered this account's unsaved taxonomy selection."));
        } else {
          const stale = activeType!.version !== applied.type_version;
          setTaxonomyDraft([...applied.taxonomies]);
          setTaxonomyState({
            identity: currentIdentity,
            available,
            applied: [...applied.taxonomies],
            baseVersion: applied.type_version,
            stale,
          });
          if (stale) setTaxonomyNotice(__("The CPT changed while loading. Review the latest version before saving."));
        }
      })
      .catch(error => {
        if (!active || controller.signal.aborted) return;
        setTaxonomyError(error instanceof Error ? error.message : __("Could not load taxonomy associations."));
        onApiError(error, __("Could not load taxonomy associations."));
      });
    return () => { active = false; controller.abort(); };
  }, [activeKey, currentIdentity, revision, unsupportedTaxonomies, selectedScope]);

  const handleUpdateTaxonomies = async (event: React.FormEvent) => {
    event.preventDefault();
    const s = getSettingsState?.() ?? { saving: savingSettings, changed: settingsChanged };
    if (!activeType || !taxonomyLoaded || !canEditTaxonomies || unsupportedTaxonomies || taxonomyBusy
      || s.saving || !csrfToken || taxonomyLoaded.stale || !taxonomyChanged) return;
    if (s.changed && !(await confirmActionMessage(__("Saving taxonomies reloads the CPT version. Unsaved general configuration changes may be discarded. Continue?")))) return;
    const initialScope = selectedScope;
    const initialType = activeKey;
    const chosen = [...taxonomyDraft];
    rememberTaxonomyDraft(taxonomyLoaded, chosen);
    setTaxonomyBusy(true);
    setTaxonomyError('');
    try {
      const updated = await putTaxonomyEligibility(activeKey, taxonomyLoaded.baseVersion, chosen, csrfToken);
      if (!mountedRef.current) return;
      if (initialScope) taxonomyDraftMemory.delete(initialScope);
      if (latestScopeRef.current !== initialScope || latestTypeRef.current !== initialType) return;
      onUpdatedContentType(updated);
      setTaxonomyDraft(chosen);
      setTaxonomyState({
        identity: `${activeKey}:${updated.version}`,
        available: taxonomyLoaded.available,
        applied: chosen,
        baseVersion: updated.version,
        stale: false,
      });
      setTaxonomyNotice(__("Applicable taxonomies saved successfully."));
      onTriggerReload();
      onContentTypesChanged();
    } catch (error) {
      if (!mountedRef.current) return;
      if (error instanceof ApiClientError && error.status === 412 && initialScope) {
        taxonomyDraftMemory.set(initialScope, {
          baseVersion: taxonomyLoaded.baseVersion,
          baseline: [...taxonomyLoaded.applied],
          selected: chosen,
          stale: true,
        });
      }
      if (latestScopeRef.current !== initialScope || latestTypeRef.current !== initialType) return;
      if (error instanceof ApiClientError && error.status === 412) {
        setTaxonomyState(previous => previous && previous.identity === currentIdentity ? { ...previous, stale: true } : previous);
      }
      const suffix = error instanceof ApiClientError && error.status === 412
        ? __("412 — CPT schema changed. Your selection is retained; review the server version before saving again.")
        : error instanceof ApiClientError && error.status === 403
          ? __("403 — You do not have permission to update taxonomies.")
          : error instanceof Error ? error.message : __("Could not save taxonomies.");
      setTaxonomyError(suffix);
      if (error instanceof ApiClientError && error.status === 401) onApiError(error, suffix);
    } finally {
      setTaxonomyBusy(false);
    }
  };

  const rebaseTaxonomyDraft = async () => {
    const s = getSettingsState?.() ?? { saving: savingSettings, changed: settingsChanged };
    if (!taxonomyLoaded || !activeKey || taxonomyBusy || s.saving) return;
    if (s.changed && !(await confirmActionMessage(__("Reviewing taxonomies reloads the latest CPT version and discards unsaved general configuration. Continue?")))) return;
    const startingScope = selectedScope;
    const startingType = activeKey;
    const previousSelection = [...taxonomyDraft];
    const previousBaseline = [...taxonomyLoaded.applied];
    setTaxonomyBusy(true);
    setTaxonomyError('');
    try {
      const [freshTypes, configured] = await Promise.all([listContentTypes(), getConfiguredTaxonomies(activeKey)]);
      if (!mountedRef.current || latestScopeRef.current !== startingScope || latestTypeRef.current !== startingType) return;
      const fresh = freshTypes.find(item => item.descriptor.key === activeKey);
      if (!fresh) { setTaxonomyError(__("The content type was deleted. Your draft is retained but cannot be saved.")); return; }
      if (fresh.version !== configured.type_version) {
        setTaxonomyState(previous => previous ? { ...previous, stale: true } : previous);
        setTaxonomyError(__("The CPT changed during review. Your input is retained; try again to obtain a consistent version."));
        return;
      }
      const selectedBefore = new Set(previousSelection);
      const baselineBefore = new Set(previousBaseline);
      const merged = [...new Set([
        ...configured.taxonomies.filter(key => !baselineBefore.has(key) || selectedBefore.has(key)),
        ...previousSelection.filter(key => !baselineBefore.has(key)),
      ])].sort();
      const nextState: LoadedTaxonomyState = {
        identity: `${activeKey}:${configured.type_version}`,
        available: taxonomyLoaded.available,
        applied: [...configured.taxonomies],
        baseVersion: configured.type_version,
        stale: false,
      };
      rememberTaxonomyDraft(nextState, merged, startingScope);
      onUpdatedContentType(fresh, freshTypes);
      setTaxonomyState(nextState);
      setTaxonomyDraft(merged);
      setTaxonomyNotice(__("Loaded the latest CPT version and reapplied your changed selections. Review before saving."));
    } catch (cause) {
      if (!mountedRef.current || latestScopeRef.current !== startingScope || latestTypeRef.current !== startingType) return;
      setTaxonomyError(cause instanceof Error ? cause.message : __("Could not review the latest configuration."));
      if (cause instanceof ApiClientError && cause.status === 401) onApiError(cause, __("Your session expired while reviewing taxonomies."));
    } finally {
      setTaxonomyBusy(false);
    }
  };

  const discardTaxonomyDraft = async () => {
    if (!await confirmActionMessage(__("Discard unsaved changes?"))) return;
    if (!taxonomyLoaded || taxonomyBusy) return;
    if (selectedScope) taxonomyDraftMemory.delete(selectedScope);
    setTaxonomyState(null);
    setTaxonomyDraft([]);
    setTaxonomyError('');
    setTaxonomyNotice(__("Discarded unsaved taxonomy selections; loading the server configuration."));
    onTriggerReload();
  };

  const clearAllTaxonomies = () => {
    const s = getSettingsState?.() ?? { saving: savingSettings, changed: settingsChanged };
    if (!taxonomyLoaded || !canEditTaxonomies || taxonomyBusy || s.saving) return;
    setTaxonomyDraft([]);
    rememberTaxonomyDraft(taxonomyLoaded, []);
    setTaxonomyNotice('');
  };

  const changeTaxonomyDraft = (next: string[]) => {
    setTaxonomyDraft(next);
    if (taxonomyLoaded) rememberTaxonomyDraft(taxonomyLoaded, next);
    setTaxonomyNotice('');
  };

  return {
    taxonomyLoaded,
    taxonomyDraft,
    taxonomyChanged,
    taxonomyBusy,
    taxonomyError,
    taxonomyNotice,
    rememberTaxonomyDraft,
    handleUpdateTaxonomies,
    rebaseTaxonomyDraft,
    discardTaxonomyDraft,
    clearAllTaxonomies,
    changeTaxonomyDraft,
  };
}
