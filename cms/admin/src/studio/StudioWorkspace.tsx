import { imageSelection } from '../api/performanceMedia.ts';
import { useDiscardToast } from '../features/revisions/useDiscardToast.tsx';
import { FieldUiSession, IncompleteFields } from '../fields/fieldUiState.ts';
import { prepareFields, saveAfterComposition } from '../fields/usePendingInput.ts';
import { useBuilderShortcuts } from './useBuilderShortcuts.ts';
import { allowsChange } from '../builder/document/nodePolicy.ts';
import { metadataLabel } from '../i18n/metadata.ts';
import { prepareBodyForStudio } from '../features/editor/mixedBodyHtml.ts';
import { useStudioEntryLink } from './useStudioEntryLink.ts';
import { StudioSharedUsage } from './StudioSharedUsage.tsx';
import { useStudioHistory } from './useStudioHistory.ts';
import { buildRecentScopeKey, clearRecentBlocks } from './recentBlocks.ts';
import { setOptionsSourceScope } from '../fields/optionsSource.ts';
import { StudioSidebarResize, useStudioSidebarWidth } from './StudioSidebarResize.tsx';
import { StudioMenuSaveContext, useStudioMenuSave } from './useStudioMenuSave.ts';
import { useStudioBrowseLinks } from './useStudioBrowseLinks.ts';
import { StudioThemeColorsProvider } from './StudioThemeColors.tsx';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import { createPortal } from 'react-dom';
import { ToastBanner } from '../components/ToastBanner.tsx';
import { useI18n } from '../i18n/index.tsx';
import React, { useEffect, useMemo, useRef, useState } from 'react';
import * as api from '../api/index.ts';
import type { TemplateDiagnostic } from '../api/client.ts';
import * as builderApi from '../api/builder.ts';
import { getContentEntry, type OwnedContentTypeWithSettings } from '../api/content.ts';
import { listMenus, type MenuRecord, type MenuSlotsSnapshot } from '../api/menus.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../api/locales.ts';
import { listPatterns, type PatternRecord } from '../api/patterns.ts';
import type {
  GeneralSettings, GeneralSettingsDraft, GlobalSiteOptionsSnapshot,
  ReadingSettings, ReadingSettingsDraft,
} from '../api/settings.ts';
import { type StudioTargetItem } from '../api/studio.ts';
import { BuilderEditorCore, type StudioBuilderView } from '../builder/BuilderEditorCore.tsx';
import { DiagnosticsBanner } from '../builder/DiagnosticsBanner.tsx';
import {
  EMPTY_DOCUMENT, locate, visibleNodesInTree,
  type BuilderDocument, type BuilderViewport, type StudioBuilderClipboard,
} from '../builder/document.ts';
import { StudioMode2RevisionsOverlay } from '../features/revisions/StudioMode2RevisionsOverlay.tsx';
import { useStudioMode2Revisions } from '../features/revisions/useStudioMode2Revisions.ts';
import { isActiveDeclaredOptionsPage, type OptionsPageMenuItem } from '../shell/AdminShellMenu.tsx';
import type { ParsedRoute, StudioOptionsScope, StudioPanelId } from '../shell/router.ts';
import type { AuthUser } from '../types.ts';
import { StudioCustomizerNav } from './StudioCustomizerNav.tsx';
import { StudioMobileViewTabs, StudioPreviewPane } from './StudioPreviewPane.tsx';
import { StudioSidebarHeader } from './StudioSidebarHeader.tsx';
import { StudioSidebarFooter } from './StudioSidebarFooter.tsx';
import type { StudioMenuRequest } from './StudioBlockTree.tsx';
import { buildStudioHeaderExtraMenuItems, resetStudioTemplateOverrideAction, saveStudioEditingPolicyAction } from './studioHeaderActions.ts';
import { buildStudioHash } from './studioOptionsSections.ts';
import { buildPreviewSwitcherOptions, resolveAutoPreviewTargetKey, studioHeaderSourceBadge, studioSaveStatusText } from './studioTemplateGroups.ts';
import { StudioTemplateReconcile } from './StudioTemplateReconcile.tsx';
import { useStudioTemplateStatus } from './useStudioTemplateStatus.ts';
import { validateStudioTemplate } from './studioTemplatePolicy.ts';
import { useStudioTemplateScope } from './useStudioTemplateScope.tsx';
import { useStudioTemplateDocument } from './useStudioTemplateDocument.ts';
import { useStudioDesignTokens } from './useStudioDesignTokens.ts';
import { useStudioMode1Controller } from './useStudioMode1Controller.ts';
import { executeStudioMode1Preview, loadStudioMode1Data } from './useStudioMode1DataLoader.ts';
import { useStudioOptionsState } from './useStudioOptionsState.ts';
interface Props {
  route: ParsedRoute;
  active: boolean;
  user: AuthUser | null;
  siteInstanceId: string;
  authGeneration: number;
  csrfToken: string | null;
  resetToken: number;
  themeRevision: number;
  localeState?: AdminLocaleState;
  optionsPages?: OptionsPageMenuItem[];
  cptTypes?: readonly OwnedContentTypeWithSettings[];
  cptTaxonomies?: Readonly<Record<string, ReadonlyArray<{ key: string; label: string }>>>;
  commerceEnabled?: boolean;
  onNavigateHash: (hash: string) => void;
  onNavigateTemplateScope?: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
  onTemplateDirtyChange?: (dirty: boolean) => void;
  onApiError: (error: unknown, fallback: string) => void;
  onSavedSettingsOrTheme?: () => void;
}
interface HistorySnapshot { document: BuilderDocument; selectedId: string | null; }
const MAX_UNDO_STEPS = 50;
function sameJson(a: unknown, b: unknown): boolean { return JSON.stringify(a) === JSON.stringify(b); }
function buildSlotAssignmentsMap(snapshot: MenuSlotsSnapshot): Record<string, number | null> {
  const map: Record<string, number | null> = {};
  for (const slot of snapshot.available_slots) {
    map[slot] = snapshot.assignments[slot] ?? null;
  }
  return map;
}
export const StudioWorkspace: React.FC<Props> = ({
  route,
  active,
  user,
  siteInstanceId,
  authGeneration,
  csrfToken,
  resetToken,
  themeRevision,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  optionsPages = [],
  cptTypes = [],
  cptTaxonomies = {},
  commerceEnabled = false,
  onNavigateHash,
  onNavigateTemplateScope,
  onDirtyChange,
  onTemplateDirtyChange,
  onApiError,
  onSavedSettingsOrTheme,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const { __ } = useI18n();
  const isMode2 = route.view === 'studio-entry';
  const entryTypeKey = isMode2 ? (route.typeKey ?? '') : '';
  const entryId = isMode2 ? (route.entryId ?? null) : null;
  const isPatternEntry = isMode2 && entryTypeKey === 'pattern';
  // Shared UI & preview state
  const [viewport, setViewport] = useState<BuilderViewport>(() => typeof window !== 'undefined' && window.innerWidth < 768 ? 'mobile' : 'desktop');
  const [mobilePane, setMobilePane] = useState<'controls' | 'preview'>('controls');
  const [loading, setLoading] = useState(false);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
  const [previewHtml, setPreviewHtml] = useState('');
  const [publicSource, setPublicSource] = useState<string | null>(null);
  const [sampleType, setSampleType] = useState<string | null>(null);
  const [publicSampleUrl, setPublicSampleUrl] = useState<string | null>(null);
  const [feedback, setFeedback] = useState({ notice: '', error: false });
  const { notice, error } = feedback;
  const setStatus = React.useCallback((text: string, failed = false) => {
    setFeedback({ notice: text, error: failed });
  }, []);
  const dismissStatus = React.useCallback(() => {
    // A timer from an earlier toast must never clear a newer status or a blocking error.
    setFeedback(current => current === feedback && !current.error ? { notice: '', error: false } : current);
  }, [feedback]);
  const [conflict, setConflict] = useState(false);
  const [patterns, setPatterns] = useState<PatternRecord[]>([]);
  const [patternsLoaded, setPatternsLoaded] = useState(false);
  const [resizingSidebar, setResizingSidebar] = useState(false);
  const [builderView, setBuilderView] = useState<StudioBuilderView>('tree');
  const [addTargetParentId, setAddTargetParentId] = useState<string | null>(null);
  const [clipboard, setClipboard] = useState<StudioBuilderClipboard | null>(null);
  const [menuRequest, setMenuRequest] = useState<StudioMenuRequest | null>(null);
  const menuRequestSeqRef = useRef(0);
  const [canvasPickSeq, setCanvasPickSeq] = useState(0);
  const [patternRequestSeq, setPatternRequestSeq] = useState(0);

  // Mode 1 state
  const [panel, setPanel] = useState<StudioPanelId>(route.studioPanel ?? 'root');
  const [optionsRoute, setOptionsRoute] = useState<StudioOptionsScope>(route.studioOptionsRoute ?? { kind: 'index' });
  const [previewLocale, setPreviewLocale] = useState<string>('');
  const previewLocaleInvalid = Boolean(previewLocale && localeState.allLocales.length > 0
    && previewLocale !== localeState.defaultLocale?.code
    && (!localeState.multilingualEnabled || !localeState.enabledLocales.some(loc => loc.code === previewLocale)));
  const effectivePreviewLocale = (previewLocaleInvalid ? '' : previewLocale) || localeState.defaultLocale?.code || '';
  const [localeDraftConflict, setLocaleDraftConflict] = useState<string | null>(null);
  const [localeReloadPending, setLocaleReloadPending] = useState(false);
  const [hydratedPreviewLocale, setHydratedPreviewLocale] = useState<string | null>(null);
  const localeBaselineMismatch = Boolean(hydratedPreviewLocale && effectivePreviewLocale
    && hydratedPreviewLocale !== effectivePreviewLocale);
  // A failed locale load must never leave the old draft eligible for a new locale's CAS.
  const localeDraftBlocked = !isMode2 && Boolean(localeDraftConflict || previewLocaleInvalid || localeReloadPending || localeBaselineMismatch);
  const [activeThemeId, setActiveThemeId] = useState<string | null>(null);
  const [activeThemeName, setActiveThemeName] = useState<string | null>(null);
  const [targets, setTargets] = useState<StudioTargetItem[]>([]);
  const [selectedTargetKey, setSelectedTargetKey] = useState<string | null>(route.studioTemplateKey ?? null);
  const [manualPreviewTargetKey, setManualPreviewTargetKey] = useState<string | null>(null);
  const [lastTemplateBrowseHash, setLastTemplateBrowseHash] = useState<string>('#/studio/templates');
  useEffect(() => { setBuilderView('tree'); setStatus(''); }, [selectedTargetKey, panel, setStatus]);
  useEffect(() => { setPublicSource(null); setPublicSampleUrl(null); setSampleType(null); }, [activeThemeId, selectedTargetKey, effectivePreviewLocale]);
  const [previewEntry, setPreviewEntry] = useState<builderApi.TemplatePreviewEntry | null>(null);
  const [previewTerm, setPreviewTerm] = useState<builderApi.TemplatePreviewTerm | null>(null);

  const [generalSaved, setGeneralSaved] = useState<GeneralSettings | null>(null);
  const [generalDraft, setGeneralDraft] = useState<GeneralSettingsDraft | null>(null);

  const [readingSaved, setReadingSaved] = useState<ReadingSettings | null>(null);
  const [readingDraft, setReadingDraft] = useState<ReadingSettingsDraft | null>(null);
  const [publishedPages, setPublishedPages] = useState<Array<{ id: number; title: string }>>([]);

  const [menuSlotsSaved, setMenuSlotsSaved] = useState<MenuSlotsSnapshot | null>(null);
  const [menuSlotsDraft, setMenuSlotsDraft] = useState<Record<string, number | null> | null>(null);
  const [menusList, setMenusList] = useState<MenuRecord[]>([]);

  const [globalOptionsSaved, setGlobalOptionsSaved] = useState<GlobalSiteOptionsSnapshot | null>(null);
  const [globalOptionsDraft, setGlobalOptionsDraft] = useState<Record<string, unknown> | null>(null);
  const [mode1ReloadSeq, setMode1ReloadSeq] = useState(0);
  const [menuPreviewSeq, setMenuPreviewSeq] = useState(0);

  const appearanceOptionsPages = useMemo(
    () =>
      optionsPages
        .filter(p => p.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(p))
        .slice()
        .sort((a, b) => a.menu_position - b.menu_position || a.menu_label.localeCompare(b.menu_label)),
    [optionsPages],
  );

  const optionsState = useStudioOptionsState({
    active,
    isMode2,
    user,
    csrfToken,
    activeThemeId,
    activeCustomPageRef: optionsRoute.kind === 'custom' ? `custom:${optionsRoute.pageKey}` : null,
    effectivePreviewLocale,
    defaultLocaleCode: localeState.defaultLocale?.code ?? '',
    hydratedPreviewLocale,
    localeDraftBlocked,
    mode1ReloadSeq,
    themeRevision,
    onApiError,
  });

  const [templateDiagnostics, setTemplateDiagnostics] = useState<builderApi.BuilderDiagnostic[]>([]);
  const [templatePreviewDiagnostic, setTemplatePreviewDiagnostic] = useState<TemplateDiagnostic | null>(null);

  // Mode 2 state
  const [entryTitle, setEntryTitle] = useState('');
  const [entryVersion, setEntryVersion] = useState<number | null>(null);
  const [entryPublicationStatus, setEntryPublicationStatus] = useState<'draft' | 'published' | string>('draft');
  const [entryPublicationPolicy, setEntryPublicationPolicy] = useState<'immediate' | 'draft_publish'>('draft_publish');
  const [entryDiagnostics, setEntryDiagnostics] = useState<builderApi.BlockDiagnostic[]>([]);
  const [entryHadFreeformWrap, setEntryHadFreeformWrap] = useState(false);
  const [entryHadRecovery, setEntryHadRecovery] = useState(false);
  const [entrySavedDoc, setEntrySavedDoc] = useState<BuilderDocument>(EMPTY_DOCUMENT);
  const [entryHadExistingDoc, setEntryHadExistingDoc] = useState(false);
  const [entryDoc, setEntryDoc] = useState<BuilderDocument>(EMPTY_DOCUMENT);
  const [entrySelectedNodeId, setEntrySelectedNodeId] = useState<string | null>(null);
  const [entryTrashedBlocked, setEntryTrashedBlocked] = useState(false);
  const [entryLocale, setEntryLocale] = useState<string | null>(null);
  const [entryDocRevision, setEntryDocRevision] = useState(0);
  const [entryHasRetainedDraft, setEntryHasRetainedDraft] = useState(false);

  const isTrashedConflict = (cause: unknown): boolean =>
    !isPatternEntry &&
    cause instanceof api.ApiClientError &&
    cause.status === 409 &&
    (cause.errorCode === 'entry.trashed' || cause.message.includes('entry_trashed'));

  const mode2TrashHash = entryTypeKey === 'page'
    ? '#/pages?status=trash'
    : entryTypeKey === 'post'
      ? '#/posts?status=trash'
      : `#/cpt/${encodeURIComponent(entryTypeKey)}?status=trash`;

  // Undo / Redo stack for active BuilderDocument
  const documentScope = JSON.stringify([siteInstanceId, user?.id, user?.role, resetToken, activeThemeId, selectedTargetKey, effectivePreviewLocale, isMode2 ? [entryTypeKey, entryId] : null]);
  const recentScopeKey = buildRecentScopeKey({
    siteInstanceId,
    userId: user?.id,
    userRole: user?.role,
    authGeneration,
    activeThemeId,
  });
  const prevRecentScopeRef = useRef<string | null>(null);
  useEffect(() => {
    const previous = prevRecentScopeRef.current;
    if (previous && previous !== recentScopeKey) {
      clearRecentBlocks(previous);
    }
    prevRecentScopeRef.current = recentScopeKey;
  }, [recentScopeKey]);
  const incomplete = useMemo(() => new Map(), [documentScope]);
  const fieldUi = useMemo(() => new Map(), [documentScope]);
  const { undoStackRef, redoStackRef, historyCounts, setHistoryCounts, resetHistory, clearHistory } = useStudioHistory<HistorySnapshot>(
    documentScope,
  );

  // Session & request guards
  const ownerRef = useRef<number | null>(null);
  const ownerRoleRef = useRef<AuthUser['role'] | null>(null);
  const resetRef = useRef(resetToken);
  const mode1LoadedRef = useRef(false);
  const mode1ForceReloadRef = useRef(false);
  const mode2LoadedKeyRef = useRef<string | null>(null);
  const loadSeqRef = useRef(0);
  const previewSeqRef = useRef(0);
  const previewAbortRef = useRef<AbortController | null>(null);
  const authority = JSON.stringify([route.view, entryTypeKey, entryId, user?.id, user?.role, csrfToken, resetToken, active, isMode2 ? null : effectivePreviewLocale]);
  const authorityRef = useRef(authority);
  authorityRef.current = authority;
  const { entryUrl, setEntryLink } = useStudioEntryLink({
    authority: JSON.stringify([authority, siteInstanceId, authGeneration]), loadSeqRef, entryTypeKey, entryId, entryLocale, entryVersion, entryPublicationStatus,
    enabled: active && isMode2 && !loading && !entryTrashedBlocked && !conflict && !isPatternEntry,
  });
  const clearAllDrafts = () => {
    setBuilderView('tree');
    setAddTargetParentId(null);
    setClipboard(null);
    setMenuRequest(null);
    loadSeqRef.current += 1;
    previewAbortRef.current?.abort();
    previewAbortRef.current = null;
    setPreviewHtml('');
    setConflict(false);
    setLocaleDraftConflict(null);
    setLocaleReloadPending(false);
    setHydratedPreviewLocale(null);
    clearHistory();
    clearRecentBlocks();
    mode1LoadedRef.current = false;
    mode2LoadedKeyRef.current = null;
    setGeneralSaved(null);
    setGeneralDraft(null);
    setReadingSaved(null);
    setReadingDraft(null);
    setMenuSlotsSaved(null);
    setMenuSlotsDraft(null);
    setGlobalOptionsSaved(null);
    setGlobalOptionsDraft(null);
    designTokens.discard();
    optionsState.resetAll();
    templateDocument.clear();
    setPreviewEntry(null);
    setPreviewTerm(null);
    setEntryDoc(EMPTY_DOCUMENT);
    setEntrySavedDoc(EMPTY_DOCUMENT);
    setEntryVersion(null);
    setEntryHadExistingDoc(false);
    setEntryTrashedBlocked(false);
    setEntryLocale(null);
    setEntryDocRevision(0);
    setEntryHasRetainedDraft(false);
  };

  // Dirty flags
  const generalDirty = Boolean(
    generalSaved && generalDraft && (
      generalDraft.site_title !== generalSaved.site_title ||
      generalDraft.tagline !== generalSaved.tagline ||
      generalDraft.timezone !== generalSaved.timezone
    ),
  );
  const readingDirty = Boolean(
    readingSaved && readingDraft && (
      readingDraft.homepage_page_id !== readingSaved.homepage_page_id ||
      readingDraft.posts_page_id !== readingSaved.posts_page_id
    ),
  );
  const menuSlotsDirty = Boolean(
    menuSlotsSaved && menuSlotsDraft &&
    !sameJson(buildSlotAssignmentsMap(menuSlotsSaved), menuSlotsDraft),
  );
  setOptionsSourceScope(JSON.stringify([siteInstanceId, user?.id, authGeneration, activeThemeId, themeRevision]));
  const selectedTarget = selectedTargetKey
    ? targets.find(item => item.canonical_target_key === selectedTargetKey) ?? null
    : null;
  const templateDocument = useStudioTemplateDocument({
    enabled: active && !isMode2 && !localeDraftBlocked,
    authenticated: Boolean(user && csrfToken),
    owner: { site: siteInstanceId, user: user?.id ?? null, role: user?.role ?? null, reset: resetToken },
    theme: activeThemeId, target: selectedTargetKey,
    region: selectedTarget?.target.kind === 'part' ? null : 'main',
    locale: effectivePreviewLocale, revision: themeRevision, reload: mode1ReloadSeq,
    onError: onApiError,
  });
  const { document: templateDoc, selected: templateSelectedNodeId, editing: templateEditingEnabled,
    dirty: templateDirty, setDocument: setTemplateDoc, setSelected: setTemplateSelectedNodeId } = templateDocument;
  const templateSavedVersion = templateDocument.snapshot?.version ?? null;
  const templateStatus = useStudioTemplateStatus(JSON.stringify([activeThemeId, selectedTargetKey, effectivePreviewLocale, templateDocument.snapshot?.source_token]), templateDoc, templateDocument.snapshot?.edit_policy ?? null);
  const canSaveTemplate = templateStatus.validated && !templateDocument.loading && !templateDocument.sourceChanged && !conflict;
  const saveCurrentTemplate = async (token: string) => {
    if (!canSaveTemplate) throw new Error(__("Wait for this layout to pass preview validation before saving."));
    try { return await templateDocument.save(token, templateStatus.candidateToken); }
    catch (error) {
      if (error instanceof api.ApiClientError && error.status === 412) { setConflict(true); await templateDocument.checkSource(); }
      if (error instanceof api.ApiClientError && error.validationIssues) templateStatus.accept(templateStatus.fingerprint, error.validationIssues);
      throw error;
    }
  };
  const templateScope = useStudioTemplateScope({
    identity: JSON.stringify([siteInstanceId, user?.id, activeThemeId, effectivePreviewLocale]),
    target: selectedTargetKey, locale: effectivePreviewLocale, dirty: templateDirty,
    snapshot: templateDocument.snapshot,
    canSave: canSaveTemplate,
    save: () => csrfToken ? saveCurrentTemplate(csrfToken) : Promise.reject(new Error(__("Wait for this layout to pass preview validation before saving."))),
    navigate: (target, preserveSample) => {
      if (!preserveSample) { setPreviewEntry(null); setPreviewTerm(null); }
      const nextHash = target ? buildStudioHash('templates', undefined, target) : lastTemplateBrowseHash;
      (onNavigateTemplateScope ?? onNavigateHash)(nextHash);
    }, onError: onApiError,
  });
  const globalOptionsDirty = Boolean(
    globalOptionsSaved && globalOptionsDraft &&
    !sameJson(globalOptionsSaved.values, globalOptionsDraft),
  );
  const designTokens = useStudioDesignTokens({
    csrfToken,
    themeRevision,
    onApiError,
    onSavedThemeFile: onSavedSettingsOrTheme,
  });
  const sidebar = useStudioSidebarWidth();
  const menuSave = useStudioMenuSave();
  const [menuDirty, setMenuDirty] = useState(false);
  const mode1Dirty =
    generalDirty || readingDirty || menuSlotsDirty || menuDirty || globalOptionsDirty
    || designTokens.dirty || optionsState.themeDirty || optionsState.anyOptionsPagesDirty || templateDirty;
  const entryDirty = Boolean(entryVersion !== null && !sameJson(entryDoc, entrySavedDoc));
  const totalDirty = isMode2 ? entryDirty : mode1Dirty;

  useEffect(() => {
    onDirtyChange(totalDirty);
  }, [totalDirty, onDirtyChange]);
  useEffect(() => {
    onTemplateDirtyChange?.(templateDirty);
  }, [templateDirty, onTemplateDirtyChange]);

  // A disabled/deleted preview locale or a changed default invalidates its loaded CAS baseline.
  useEffect(() => {
    if (isMode2 || savingRef.current || localeDraftConflict) return;
    if (!previewLocaleInvalid && (!localeBaselineMismatch || localeReloadPending)) return;
    loadSeqRef.current += 1;
    previewSeqRef.current += 1;
    previewAbortRef.current?.abort();
    if (previewLocaleInvalid) setPreviewLocale('');
    setPreviewHtml('');
    setLocaleReloadPending(true);
    setLoading(false);
    if (mode1Dirty && !localeReloadPending) {
      setLocaleDraftConflict(hydratedPreviewLocale || previewLocale);
      setStatus(__("The preview language changed or is no longer available. Drafts are retained; reload to switch languages."), true);
    } else {
      mode1ForceReloadRef.current = true;
      mode1LoadedRef.current = false;
      setLoading(true);
      setMode1ReloadSeq(v => v + 1);
    }
  }, [isMode2, previewLocaleInvalid, localeBaselineMismatch, localeReloadPending, localeDraftConflict, hydratedPreviewLocale, previewLocale, saving, mode1Dirty]);

  // Keep route-driven Mode 1 panel, options sub-route, and template target synchronized cleanly (including Back/Forward).
  useEffect(() => {
    if (!isMode2 && active) {
      const nextPanel = route.studioPanel ?? 'root';
      setPanel(nextPanel);
      setOptionsRoute(route.studioOptionsRoute ?? { kind: 'index' });
      setManualPreviewTargetKey(null);
      if (nextPanel === 'templates' && !route.studioTemplateKey) {
        setLastTemplateBrowseHash('#/studio/templates');
      } else if (nextPanel === 'templates-group' && route.studioSub?.templateGroupKey) {
        setLastTemplateBrowseHash(`#/studio/templates-group/${encodeURIComponent(route.studioSub.templateGroupKey)}`);
      } else if (nextPanel === 'commerce') {
        setLastTemplateBrowseHash('#/studio/commerce/templates');
      }
      const nextTarget = route.studioTemplateKey ?? null;
      if (nextTarget !== selectedTargetKey) {
        previewSeqRef.current += 1;
        previewAbortRef.current?.abort();
        setPreviewHtml('');
        setPreviewEntry(null);
        setPreviewTerm(null);
        setSelectedTargetKey(nextTarget);
        setTemplateDiagnostics([]);
      }
    }
  }, [isMode2, active, route.studioPanel, route.studioOptionsRoute, route.studioTemplateKey, route.studioSub?.templateGroupKey]);

  useEffect(() => { mode1LoadedRef.current = false; }, [themeRevision]);

  // Load Mode 1 or Mode 2 initial state
  useEffect(() => {
    if (resetRef.current !== resetToken) {
      resetRef.current = resetToken;
      clearAllDrafts();
      ownerRef.current = null;
      ownerRoleRef.current = null;
    }
    if (!user || !csrfToken) {
      // Quarantine drafts across 401: keep local drafts in state, revoke in-flight loads.
      loadSeqRef.current += 1;
      previewAbortRef.current?.abort();
      setLoading(false);
      return;
    }
    if ((ownerRef.current !== null && ownerRef.current !== user.id)
        || (ownerRoleRef.current !== null && ownerRoleRef.current !== user.role)) {
      clearAllDrafts();
    }
    ownerRef.current = user.id;
    ownerRoleRef.current = user.role;
    if (!active) return;

    const seq = ++loadSeqRef.current;
    const reqAuthority = authority;

    if (!isMode2) {
      if (!effectivePreviewLocale || previewLocaleInvalid || localeDraftConflict || (localeBaselineMismatch && !localeReloadPending)) return;
      if (mode1LoadedRef.current && !conflict) {
        return;
      }
      let alive = true;
      loadStudioMode1Data({
        seq, reqAuthority, effectivePreviewLocale, generalDirty, readingDirty, menuSlotsDirty, globalOptionsDirty,
        isAlive: () => alive, loadSeqRef, authorityRef, mode1ForceReloadRef, mode1LoadedRef, buildSlotAssignmentsMap,
        setLoading, setStatus, setActiveThemeId, setActiveThemeName, setTargets, setGeneralSaved, setGeneralDraft,
        setReadingSaved, setReadingDraft, setPublishedPages, setMenusList, setMenuSlotsSaved, setMenuSlotsDraft,
        setGlobalOptionsSaved, setGlobalOptionsDraft, resetOptionsState: () => optionsState.resetAll(),
        setPatterns, setPatternsLoaded, setHydratedPreviewLocale, setLocaleReloadPending, setConflict, onApiError,
      });
      return () => { alive = false; };
    }

    if (!entryTypeKey || entryId === null) return;
    const entryIdentity = `${entryTypeKey}:${entryId}`;
    const retainingEntryDraft = mode2LoadedKeyRef.current === entryIdentity && entryDirty;
    let alive = true;
    setLoading(true);
    setStatus(__("Loading the page builder..."));
    Promise.allSettled([
      builderApi.getEntryBuilder(entryTypeKey, entryId),
      getContentEntry(entryTypeKey, entryId),
      listPatterns(),
      builderApi.getBlockSchemas(),
    ])
      .then(async ([builderRes, entryRes, patSettled, schemasRes]) => {
        if (!alive || seq !== loadSeqRef.current || authorityRef.current !== reqAuthority) return;
        if (builderRes.status === 'rejected' && isTrashedConflict(builderRes.reason)) {
          setEntryTrashedBlocked(true);
          setStatus(__("This entry is in Trash (409). Restore it from Trash before editing or saving in Studio."), true);
          return;
        }
        if (builderRes.status === 'rejected') throw builderRes.reason;
        if (entryRes.status === 'rejected') throw entryRes.reason;
        if (patSettled.status === 'rejected') throw patSettled.reason;
        const opened = builderRes.value;
        const entryRec = entryRes.value;
        const patRes = patSettled.value;
        setPatterns(patRes.items);
        setPatternsLoaded(true);
        setEntryTrashedBlocked(false);
        setEntryTitle(entryRec.title);
        setEntryLocale(entryRec.locale ?? null);
        setEntryPublicationStatus(opened.publication_status);
        setEntryPublicationPolicy(opened.publication_policy);
        setEntryDiagnostics(opened.diagnostics ?? []);
        setEntryHadFreeformWrap(Boolean(opened.had_freeform_wrap));
        setEntryHadRecovery(Boolean(opened.had_recovery));
        if (entryRec.version !== opened.version) throw new Error('Entry changed while opening Studio. Reload to use one version.');
        if (schemasRes.status === 'rejected') throw schemasRes.reason;
        const serverDoc = entryTypeKey === 'pattern' ? opened.document ?? EMPTY_DOCUMENT
          : prepareBodyForStudio(typeof entryRec.values.body === 'string' ? entryRec.values.body : '', schemasRes.value);
        const requestedImage = await imageSelection(`#/studio/entry/${entryTypeKey}/${entryId}`, opened.version, csrfToken, retainingEntryDraft);
        if (!alive || seq !== loadSeqRef.current || authorityRef.current !== reqAuthority) return;
        const selectedImage = requestedImage && visibleNodesInTree(serverDoc).find(n => n.node.id === requestedImage && n.node.block_id === 'core/image');
        setEntrySavedDoc(serverDoc);
        setEntryHadExistingDoc(opened.document !== null);
        if (!retainingEntryDraft) {
          setEntryVersion(opened.version);
          setEntryDoc(serverDoc);
          setEntrySelectedNodeId((selectedImage && selectedImage.node.id) || visibleNodesInTree(serverDoc)[0]?.node.id || null);
          if (selectedImage) setBuilderView("properties");
          resetHistory();
          setConflict(false);
          setEntryHasRetainedDraft(false);
          if(requestedImage !== undefined && !selectedImage) setStatus(__('The image changed. Review the latest page before editing.'), true);
          else setStatus(__("Editing {{title}}.", { title: entryRec.title }));
        } else {
          setConflict(entryVersion !== opened.version);
          setEntryHasRetainedDraft(true);
          setStatus(__("Restored the unsaved page builder draft from the previous session."));
        }
        setEntryLink(opened, seq);
        mode2LoadedKeyRef.current = entryIdentity;
      })
      .catch(cause => {
        if (alive && seq === loadSeqRef.current && authorityRef.current === reqAuthority) {
          if (isTrashedConflict(cause)) {
            setEntryTrashedBlocked(true);
            setStatus(__("This entry is in Trash (409). Restore it from Trash before editing or saving in Studio."), true);
          } else {
            setStatus(__("Cannot open the page builder for this content."), true);
            onApiError(cause, __("Cannot open the page builder."));
          }
        }
      })
      .finally(() => {
        if (alive && seq === loadSeqRef.current) setLoading(false);
      });
    return () => { alive = false; };
  }, [active, isMode2, entryTypeKey, entryId, user?.id, user?.role, csrfToken, resetToken, themeRevision, mode1ReloadSeq, isMode2 ? null : effectivePreviewLocale, previewLocaleInvalid, localeDraftConflict]);
  const activeDoc = isMode2 ? entryDoc : templateDoc;
  const activeSelectedId = isMode2 ? entrySelectedNodeId : templateSelectedNodeId;

  useEffect(() => {
    if ((builderView === 'properties' && !locate(activeDoc, activeSelectedId))
        || (builderView === 'add' && addTargetParentId !== null && !locate(activeDoc, addTargetParentId))) {
      setBuilderView('tree');
      setAddTargetParentId(null);
    }
  }, [builderView, activeDoc, activeSelectedId, addTargetParentId]);

  const setActiveDocAndSelection = (nextDoc: BuilderDocument, nextSel?: string | null) => {
    if (isMode2) {
      setEntryDoc(nextDoc);
      setEntryDocRevision(v => v + 1);
      if (nextSel !== undefined) setEntrySelectedNodeId(nextSel);
    } else {
      setTemplateDoc(nextDoc);
      if (nextSel !== undefined) setTemplateSelectedNodeId(nextSel);
    }
  };

  const onSavePolicy = user?.role === 'admin' && csrfToken && !totalDirty && !saving && !loading && !conflict
    && (isMode2 ? entryHadExistingDoc && !entryHadRecovery : canSaveTemplate && templateEditingEnabled)
    ? (next: BuilderDocument) => saveStudioEditingPolicyAction({
      next, isMode2, entryTypeKey, entryId, entryVersion, csrfToken,
      templateCandidateToken: templateStatus.candidateToken, savingRef, loadSeqRef, setSaving,
      setEntryVersion, setEntryDoc, setEntrySavedDoc, setEntryLink,
      saveTemplatePolicy: templateDocument.save, resetHistory, setStatus, setConflict,
    }) : undefined;
  const handleBuilderChange = (
    nextDoc: BuilderDocument,
    nextSelected?: string | null,
    _removedId?: string,
  ): boolean => {
    if (savingRef.current || !allowsChange(activeDoc, nextDoc)) return false;
    if (!isMode2 && templateDocument.loading) return false;
    if (!isMode2 && templateDocument.snapshot) {
      const issues = validateStudioTemplate(nextDoc, templateDocument.snapshot.edit_policy);
      if (issues.length) { setStatus(issues[0].message_key, true); return false; }
    }
    undoStackRef.current = [
      ...undoStackRef.current.slice(-(MAX_UNDO_STEPS - 1)),
      { document: activeDoc, selectedId: activeSelectedId },
    ];
    redoStackRef.current = [];
    setHistoryCounts({ undo: undoStackRef.current.length, redo: 0 });
    setActiveDocAndSelection(nextDoc, nextSelected);
    setStatus('');
    return true;
  };

  const stepHistory = (direction: 'undo' | 'redo') => {
    const [from, to] = direction === 'undo' ? [undoStackRef, redoStackRef] : [redoStackRef, undoStackRef];
    if (savingRef.current || (!isMode2 && templateDocument.loading) || from.current.length === 0) return;
    const next = from.current[from.current.length - 1];
    if (!allowsChange(activeDoc, next.document)) return;
    from.current = from.current.slice(0, -1);
    to.current = [...to.current.slice(1 - MAX_UNDO_STEPS), { document: activeDoc, selectedId: activeSelectedId }];
    setHistoryCounts({ undo: undoStackRef.current.length, redo: redoStackRef.current.length });
    setActiveDocAndSelection(next.document, next.selectedId);
  };
  const handleUndo = () => stepHistory('undo');
  const handleRedo = () => stepHistory('redo');
  const canShowUndo = isMode2 || Boolean(panel === 'templates' && selectedTarget && templateEditingEnabled);
  useBuilderShortcuts(active && canShowUndo, handleUndo, handleRedo);

  // Debounced 250ms Live Preview (read-only)
  const previewSwitcherOptions = useMemo(
    () => buildPreviewSwitcherOptions(targets, commerceEnabled, __),
    [targets, commerceEnabled, __],
  );
  const autoPreviewHint: 'commerce' | 'blog' | null = panel === 'commerce'
    ? 'commerce'
    : (panel === 'templates-group' && route.studioSub?.templateGroupKey === 'blog')
      ? 'blog'
      : null;
  const activePreviewTargetKey = selectedTarget?.canonical_target_key
    ?? manualPreviewTargetKey
    ?? resolveAutoPreviewTargetKey(targets, autoPreviewHint)
    ?? previewSwitcherOptions[0]?.key
    ?? null;
  const previewTargetCandidate = isMode2
    ? null
    : (selectedTarget?.target
      ?? (activePreviewTargetKey ? targets.find(t => t.canonical_target_key === activePreviewTargetKey)?.target : null)
      ?? targets.find(t => t.canonical_target_key === 'index')?.target
      ?? targets[0]?.target
      ?? null);

  useEffect(() => {
    if (!active || !user || !csrfToken) return;
    if (!isMode2 && (!previewTargetCandidate || !effectivePreviewLocale || previewLocaleInvalid || ((localeReloadPending || localeBaselineMismatch) && !localeDraftConflict))) return;
    if (isMode2 && (!entryTypeKey || entryId === null || entryVersion === null || entryTrashedBlocked)) return;
    if (!isMode2 && panel === 'templates' && selectedTarget && !templateDocument.snapshot) return;

    const seq = ++previewSeqRef.current;
    const delay = previewHtml ? 250 : 0;
    setPreviewLoading(true);
    const timer = window.setTimeout(() => {
      previewAbortRef.current?.abort();
      const controller = new AbortController();
      previewAbortRef.current = controller;

      if (isMode2 && entryId !== null) {
        void builderApi.previewEntryBuilder(entryTypeKey, entryId, entryDoc, csrfToken, controller.signal)
          .then(res => {
            if (controller.signal.aborted || seq !== previewSeqRef.current) return;
            setPreviewHtml(res.html);
            setEntryDiagnostics(res.diagnostics.map(d => ({ ...d, message: d.code })));
          })
          .catch(cause => {
            if (controller.signal.aborted || seq !== previewSeqRef.current) return;
            if (isTrashedConflict(cause)) {
              setEntryTrashedBlocked(true);
              setStatus(__("This entry is in Trash (409). Restore it from Trash before editing or saving in Studio."), true);
              return;
            }
            if (cause instanceof api.ApiClientError && cause.status === 400) setStatus(cause.message, true);
            else onApiError(cause, __("Cannot create a page builder preview."));
          })
          .finally(() => {
            if (!controller.signal.aborted && seq === previewSeqRef.current) setPreviewLoading(false);
          });
        return;
      }

      if (!previewTargetCandidate) {
        setPreviewLoading(false);
        return;
      }
      executeStudioMode1Preview({
        seq, controller, previewSeqRef, previewTargetCandidate, templateContext: templateScope.context,
        editingSelectedTemplate: Boolean(panel === 'templates' && selectedTarget && templateEditingEnabled),
        templateDoc, previewEntry, previewTerm, partDataContext: templateDocument.snapshot?.part_editor?.data_context,
        effectivePreviewLocale, localeDraftConflict, generalDirty, generalDraft, globalOptionsDirty, globalOptionsDraft,
        designTokensDirty: designTokens.dirty, designTokensDraft: designTokens.effectiveDraft,
        themeDirty: optionsState.themeDirty, themeDraft: optionsState.themeDraft, menuSlotsDirty, menuSlotsDraft,
        transientOptionsPages: !localeDraftConflict ? optionsState.buildTransientOptionsPages() : undefined,
        csrfToken, templateFingerprint: templateStatus.fingerprint, acceptValidation: templateStatus.accept,
        setPublicSource, setPublicSampleUrl, setSampleType, setPreviewHtml, setTemplateDiagnostics, setTemplatePreviewDiagnostic,
        setStatus, setConflict, onApiError, setPreviewLoading,
      });
    }, delay);

    return () => {
      window.clearTimeout(timer);
      previewAbortRef.current?.abort();
    };
  }, [
    active,
    user?.id,
    csrfToken,
    isMode2,
    entryTypeKey,
    entryId,
    entryVersion,
    entryDoc,
    panel,
    previewTargetCandidate,
    templateEditingEnabled,
    templateDocument.snapshot,
    templateScope.context,
    templateDoc,
    generalDirty,
    generalDraft,
    globalOptionsDirty,
    globalOptionsDraft,
    optionsState.themeDirty,
    optionsState.themeDraft,
    optionsState.draftsByRef,
    optionsState.snapshotsByRef,
    menuSlotsDirty,
    menuSlotsDraft,
    menuPreviewSeq,
    effectivePreviewLocale,
    previewEntry,
    previewTerm,
    previewLocaleInvalid,
    localeDraftConflict,
    localeReloadPending,
    localeBaselineMismatch,
    designTokens.dirty,
    designTokens.effectiveDraft,
  ]);

  const handleSelectTarget = (nextKey: string | null) => {
    templateScope.navigate(nextKey);
  };

  const mode1Controller = useStudioMode1Controller({
    active,
    isMode2,
    user,
    csrfToken,
    loading,
    savingRef,
    setSaving,
    setConflict,
    setStatus,
    onApiError,
    onNavigateHash,
    onSavedSettingsOrTheme,
    panel,
    subRoute: route.studioSub,
    cptTypes,
    optionsRoute,
    selectedTarget,
    lastTemplateBrowseHash,
    activeThemeId,
    activeThemeName,
    appearanceOptionsPages,
    designTokens,
    mode1Dirty, menuDirty, saveMenu: menuSave.save,
    localeDraftBlocked,
    hydratedPreviewLocale,
    effectivePreviewLocale,
    generalDirty,
    generalSaved,
    generalDraft,
    setGeneralSaved,
    setGeneralDraft,
    readingDirty,
    readingSaved,
    readingDraft,
    setReadingSaved,
    setReadingDraft,
    menuSlotsDirty,
    menuSlotsSaved,
    menuSlotsDraft,
    setMenuSlotsSaved,
    setMenuSlotsDraft,
    globalOptionsDirty,
    globalOptionsSaved,
    globalOptionsDraft,
    setGlobalOptionsSaved,
    setGlobalOptionsDraft,
    optionsState,
    templateDirty,
    templateCanSave: templateStatus.validated && !templateDocument.loading && !templateDocument.sourceChanged,
    conflict,
    templateDoc,
    templateSavedVersion,
    saveTemplateDocument: saveCurrentTemplate,
    setTargets,
    entryTitle,
    entryTypeKey,
    entryId,
    resetBuilderPaneUi: () => {
      setBuilderView('tree');
      setAddTargetParentId(null);
      setMenuRequest(null);
    },
  });
  const {
    navigatePanel: handlePanelChange,
    navigateOptionsRoute: handleOptionsRouteChange,
    contextTitle,
    contextBadge,
    contextBack,
    handleContextBack,
    handleSaveMode1,
  } = mode1Controller;

  const handleResetTemplate = async () => {
    if (!active || !csrfToken || savingRef.current || localeDraftBlocked || !selectedTarget || !templateDocument.snapshot?.override_id || !templateSavedVersion) return;
    await resetStudioTemplateOverrideAction({
      selectedTarget,
      snapshot: templateDocument.snapshot,
      templateSavedVersion,
      csrfToken,
      confirmAction: confirmActionMessage,
      setSaving,
      savingRef,
      setTargets,
      setPreviewHtml,
      reloadTemplate: templateDocument.reload,
      clearClipboard: () => setClipboard(null),
      onSavedSettingsOrTheme,
      setStatus,
      setConflict,
      onApiError,
    });
  };

  const discard = useDiscardToast(documentScope);
  const mode2Revisions = useStudioMode2Revisions({
    onAutosaveDiscarded: discard.show,
    active,
    isMode2,
    isPatternEntry,
    entryTypeKey,
    entryId,
    user,
    csrfToken,
    siteInstanceId,
    authGeneration,
    entryDirty,
    entryDocRevision,
    entryHasRetainedDraft,
    entryVersion,
    entryPublicationStatus,
    entryPublicationPolicy,
    entryHadExistingDoc,
    entryTrashedBlocked,
    entryDoc,
    entrySavedDoc,
    entryDiagnostics,
    patterns,
    patternsLoaded,
    savingRef,
    loadSeqRef,
    mode2LoadedKeyRef,
    isTrashedConflict,
    resetHistory,
    setLoading,
    setSaving,
    setConflict,
    setStatus,
    setBuilderView,
    setAddTargetParentId,
    setClipboard,
    setMenuRequest,
    setEntryTitle,
    setEntryLink,
    setEntryVersion,
    setEntryPublicationStatus,
    setEntryPublicationPolicy,
    setEntryDiagnostics,
    setEntryHadFreeformWrap,
    setEntryHadRecovery,
    setEntrySavedDoc,
    setEntryHadExistingDoc,
    setEntryDoc,
    setEntrySelectedNodeId,
    setEntryTrashedBlocked,
    setEntryDocRevision,
    setEntryHasRetainedDraft,
    onDirtyChange,
    onNavigateHash,
    onApiError,
  });
  const { handleSaveMode2, handleReloadMode2, handleExit } = mode2Revisions;

  const handleMenusMutated = async () => {
    try {
      const res = await listMenus(100, 0);
      setMenusList(res.items);
      setMenuPreviewSeq(v => v + 1);
    } catch (cause) {
      onApiError(cause, __("Cannot reload the menu list."));
    }
  };

  const browseHref = useStudioBrowseLinks({ onNavigateHash, onMessage: message => setStatus(message), scope: `${entryTypeKey}:${entryId}:${selectedTargetKey}:${effectivePreviewLocale}` });
  const saveShortcutRef = useRef<() => void>(() => {});
  saveShortcutRef.current = () => { if (active && !saving && !loading && !localeDraftBlocked && csrfToken) { if (isMode2) void handleSaveMode2(); else void handleSaveMode1(); } };
  useEffect(() => {
    const listener = (event: KeyboardEvent) => { if (active && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') { event.preventDefault(); saveAfterComposition(event.target, () => saveShortcutRef.current()); } };
    window.addEventListener('keydown', listener); return () => window.removeEventListener('keydown', listener);
  }, [active]);

  const canSaveMode2 =
    !entryTrashedBlocked &&
    (entryDirty ||
      (entryPublicationPolicy === 'draft_publish' && entryPublicationStatus === 'draft'));

  const builderActive = isMode2 || Boolean(panel === 'templates' && selectedTarget && templateEditingEnabled);
  const handleCanvasMenu = (
    id: string,
    mode: StudioMenuRequest['mode'],
    anchor?: { x: number; y: number } | null,
  ) => {
    if (!prepareFields()) return;
    if (loading || saving || localeDraftBlocked || !csrfToken || !builderActive || !locate(activeDoc, id)) return;
    if (isMode2) setEntrySelectedNodeId(id);
    else setTemplateSelectedNodeId(id);
    setAddTargetParentId(null);
    setBuilderView('tree');
    setMenuRequest({ nodeId: id, mode, seq: ++menuRequestSeqRef.current, anchor });
  };
  const handleCanvasEdit = (id: string) => {
    if (!prepareFields()) return;
    if (loading || saving || localeDraftBlocked || !csrfToken || !builderActive || !locate(activeDoc, id)) return;
    if (isMode2) setEntrySelectedNodeId(id);
    else setTemplateSelectedNodeId(id);
    setAddTargetParentId(null);
    setMenuRequest(null);
    setBuilderView('properties');
  };
  const handleCanvasPick = (id: string) => {
    if (!prepareFields()) return;
    setCanvasPickSeq(seq => seq + 1);
    setMenuRequest(null);
    if (isMode2) setEntrySelectedNodeId(id);
    else if (panel === 'templates' && templateEditingEnabled) setTemplateSelectedNodeId(id);
  };
  const handleReloadConflict = async () => {
    if (isMode2) {
      handleReloadMode2();
      return;
    }
    if (loading || savingRef.current) return;
    if (mode1Dirty && !(await confirmActionMessage(__("Reloading from the server discards unsaved Studio changes. Continue?")))) {
      return;
    }
    setLocaleDraftConflict(null);
    setLocaleReloadPending(true);
    setLoading(true);
    optionsState.resetAll();
    templateDocument.reload();
    mode1ForceReloadRef.current = true;
    mode1LoadedRef.current = false;
    setConflict(false);
    setMode1ReloadSeq(v => v + 1);
  };
  const canResetStudio = isMode2
    ? false
    : Boolean(panel === 'templates' && templateDocument.snapshot?.override_id && (templateSavedVersion ?? 0) > 0);
  const templateCanShowPattern = Boolean(panel === 'templates' && selectedTarget && templateEditingEnabled);
  const headerExtraMenuItems = buildStudioHeaderExtraMenuItems({
    isMode2,
    panel,
    optionsRoute,
    designTokens: {
      hasAnyOverrides: designTokens.hasAnyOverrides,
      effectiveDraft: designTokens.effectiveDraft,
      themeFileWritable: Boolean(designTokens.saved?.theme_file_writable),
      resetAllOverrides: designTokens.resetAllOverrides,
      applyToThemeJson: designTokens.applyToThemeJson,
    },
    themeSnapshot: optionsState.themeSnapshot,
    themeDraft: optionsState.themeDraft,
    updateThemeDraft: optionsState.updateThemeDraft,
    confirmAction: confirmActionMessage,
    setStatus,
    onApiError,
  });

  return (
    <IncompleteFields.Provider value={incomplete}>
    <FieldUiSession.Provider value={fieldUi}>
      {active && user && csrfToken && (discard.toast ?? (
        notice && !loading && !error && !conflict && !localeDraftBlocked && !entryTrashedBlocked &&
        createPortal(
          <ToastBanner id="studio-status-toast" tone="success" floating autoHideMs={3500}
            message={notice} onDismiss={dismissStatus} />,
          document.body,
        )
      ))}
    <StudioMenuSaveContext.Provider value={menuSave}>
    <StudioThemeColorsProvider snapshot={optionsState.themeSnapshot} values={optionsState.themeDraft} designTokens={designTokens.effectiveDraft}>
    <div className="flex h-full min-h-0 w-full flex-col bg-zinc-100 text-zinc-900" data-testid="studio-workspace">
      <StudioMobileViewTabs mobilePane={mobilePane} onMobilePaneChange={setMobilePane} />
      <div className="flex min-h-0 flex-1 flex-col md:flex-row">
        <aside style={{ '--studio-sidebar-width': `${sidebar.width}px` } as React.CSSProperties}
          className={`min-h-0 w-full shrink-0 flex-col overflow-hidden border-b border-zinc-200 bg-white md:flex md:h-full md:w-[var(--studio-sidebar-width)] md:border-r md:border-b-0 ${mobilePane === 'controls' ? 'flex flex-1 md:flex-none' : 'hidden'}`}
          aria-label={isMode2 ? __("Page builder content panel") : __("Studio customization panel")}
        >
          {templateScope.dialog}
          <StudioSidebarHeader
            mode={isMode2 ? 'entry' : 'customizer'}
            title={contextTitle}
            badge={contextBadge}
            metaKey={!isMode2 && panel === 'templates' && selectedTarget ? selectedTarget.canonical_target_key : undefined}
            sourceBadge={!isMode2 && panel === 'templates' && selectedTarget ? studioHeaderSourceBadge(
              (templateDocument.snapshot?.effective_source ?? selectedTarget.effective_source).kind,
              selectedTarget.inherited_target_key,
              __,
            ) : null}
            dirty={totalDirty}
            saving={saving}
            onExit={handleExit}
            backLabel={contextBack}
            onBack={contextBack ? (!isMode2 && panel === 'templates' && selectedTarget ? () => templateScope.navigate(null) : handleContextBack) : undefined}
            canReset={canResetStudio}
            resetLabel={!selectedTarget || selectedTarget.has_theme_source || selectedTarget.target.kind !== 'page_layout' ? __("Restore theme defaults") : __("Restore core default")}
            onReset={() => void handleResetTemplate()}
            extraMenuItems={headerExtraMenuItems}
            conflict={conflict || localeDraftBlocked}
            onReloadConflict={handleReloadConflict}
            onOpenRevisions={
              isMode2 && entryId !== null
                ? () => mode2Revisions.handleOpenHistory()
                : undefined
            }
            revisionCount={isMode2 ? mode2Revisions.revisionCount : null}
          />
          {isMode2 && entryId !== null && (
            <StudioMode2RevisionsOverlay
              entryTypeKey={entryTypeKey}
              entryId={entryId}
              isPatternEntry={isPatternEntry}
              csrfToken={csrfToken}
              currentVersion={entryVersion ?? 0}
              serverAutosave={mode2Revisions.serverAutosave}
              hasNewerLocalDraft={mode2Revisions.hasNewerLocalDraft}
              discardFailed={mode2Revisions.discardFailed} discardingAutosave={mode2Revisions.discardingAutosave}
              historyOpen={mode2Revisions.historyOpen}
              initialCompare={mode2Revisions.initialCompare}
              restoredEditorModeNotice={mode2Revisions.restoredEditorModeNotice}
              singleEditHash={mode2Revisions.singleEditHash}
              onDismissEditorModeNotice={mode2Revisions.dismissEditorModeNotice}
              onNavigateHash={onNavigateHash}
              onApplyAutosave={mode2Revisions.handleApplyServerAutosave}
              onCompareAutosave={() =>
                mode2Revisions.handleOpenHistory({ from: 'current', to: 'autosave' })
              }
              onDiscardAutosave={() => {
                dismissStatus();
                return mode2Revisions.handleDiscardServerAutosave();
              }}
              onCloseHistory={mode2Revisions.handleCloseHistory}
              onBeforeRestore={mode2Revisions.abortAndClearInflight}
              onRestored={mode2Revisions.handleRevisionRestored}
              onApiError={onApiError}
            />
          )}
          {!isMode2 && localeState.hasMultiplePublicLocales && (
            <div className="flex items-center justify-between gap-2 border-b border-zinc-200 bg-zinc-50 px-3 py-2" data-testid="studio-preview-locale-bar">
              <label htmlFor="studio-preview-locale" className="text-[11px] font-semibold uppercase tracking-wide text-zinc-600">
                {__("Preview locale")}
              </label>
              <select
                id="studio-preview-locale"
                data-testid="studio-preview-locale-select"
                className="h-7 rounded border border-zinc-300 bg-white px-2 text-xs text-zinc-900"
                value={effectivePreviewLocale}
                disabled={saving || loading || localeDraftBlocked}
                onChange={async e => {
                  const next = e.target.value;
                  if (next === effectivePreviewLocale) return;
                  const hasTransient = mode1Dirty;
                  if (hasTransient) {
                    if (!(await confirmActionMessage(__("There are unsaved changes in the current language. Discard them to switch preview locale?")))) {
                      return;
                    }
                    setGeneralDraft(generalSaved ? { site_title: generalSaved.site_title, tagline: generalSaved.tagline, timezone: generalSaved.timezone } : null);
                    setReadingDraft(readingSaved ? { homepage_page_id: readingSaved.homepage_page_id, posts_page_id: readingSaved.posts_page_id } : null);
                    setMenuSlotsDraft(menuSlotsSaved ? buildSlotAssignmentsMap(menuSlotsSaved) : null);
                    setGlobalOptionsDraft(globalOptionsSaved ? globalOptionsSaved.values : null);
                    optionsState.resetAll();
                  }
                  setPreviewEntry(null);
                  setPreviewTerm(null);
                  setPreviewLocale(next);
                  setLocaleReloadPending(true);
                  setLoading(true);
                  mode1ForceReloadRef.current = true;
                  mode1LoadedRef.current = false;
                  setMode1ReloadSeq(v => v + 1);
                }}
              >
                {localeState.enabledLocales.map(loc => (
                  <option key={loc.code} value={loc.code}>
                    {metadataLabel(loc, 'label', loc.label)} ({loc.code}){loc.is_default ? ' ★' : ''}
                  </option>
                ))}
              </select>
            </div>
          )}
          {(error || conflict || localeDraftBlocked || entryTrashedBlocked) && (
            <div
              role="alert"
              data-testid="studio-sidebar-alert"
              className="flex items-center justify-between gap-2 border-b border-rose-200 bg-rose-50 px-3 py-1.5 text-xs text-rose-800"
            >
              <span className="min-w-0 flex-1 break-words leading-snug">
                {entryTrashedBlocked ? __("This entry is in Trash (409). Restore it from Trash before editing or saving in Studio.") : localeDraftConflict || previewLocaleInvalid ? __("The preview language changed or is no longer available. Drafts are retained; reload to switch languages.") : localeReloadPending ? __("Reload the preview language successfully before saving. Your draft is retained until then.") : error && notice ? notice : __("Data changed on the server (412).")}
              </span>
              {entryTrashedBlocked && !isPatternEntry ? (
                <button
                  type="button"
                  data-testid="studio-open-trash-link"
                  onClick={() => onNavigateHash(mode2TrashHash)}
                  className="shrink-0 rounded border border-rose-300 bg-white px-2 py-0.5 text-[11px] font-medium text-rose-800 hover:bg-rose-100"
                >
                  {__("Open Trash")}
                </button>
              ) : (conflict || localeDraftBlocked) && (
                <button
                  type="button"
                  onClick={handleReloadConflict}
                  disabled={loading || saving}
                  className="shrink-0 rounded border border-rose-300 bg-white px-2 py-0.5 text-[11px] font-medium text-rose-800 hover:bg-rose-100"
                >
                  {__("Reload")}
                </button>
              )}
            </div>
          )}
          {!isMode2 && panel === 'templates' && templateDocument.snapshot && (templateScope.parent || (selectedTarget?.target.kind === 'part' && builderView === 'tree')) && (
            <div className="shrink-0 relative z-20 space-y-1.5 border-b border-zinc-200 bg-zinc-50/70 px-3 py-2 text-xs" data-testid="studio-shared-scope">
              {templateScope.parent && <button type="button" className="font-medium text-od-accent hover:underline" onClick={templateScope.back}>← {__("Return to template")}: {templateScope.parent}</button>}
              {selectedTarget?.target.kind === 'part' && builderView === 'tree' && (
                <StudioSharedUsage key={selectedTarget.canonical_target_key} snapshot={templateDocument.snapshot} targets={targets} onOpen={templateScope.navigate} />
              )}
            </div>
          )}
          <div data-studio-field-scroll="" className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
          {!isMode2 && (templatePreviewDiagnostic || templateDiagnostics.length > 0) && (
            <div className="px-2 pt-2">
              <DiagnosticsBanner
                diagnostics={templateDiagnostics}
                templateDiagnostic={templatePreviewDiagnostic}
              />
            </div>
          )}
          {isMode2 ? (
            <div className={builderView === 'tree' ? 'px-1.5 py-2' : 'p-0'} data-testid="studio-mode2-sidebar">
              <BuilderEditorCore
                templateDiagnostic={templatePreviewDiagnostic}
                key={`${entryTypeKey}:${entryId}`}
                builderView={builderView}
                onBuilderViewChange={setBuilderView}
                addTargetParentId={addTargetParentId}
                onAddTargetParentIdChange={setAddTargetParentId}
                clipboard={clipboard}
                onClipboardChange={setClipboard}
                menuRequest={menuRequest}
                onMenuRequestHandled={() => setMenuRequest(null)}
                canvasPickSeq={canvasPickSeq}
                openPatternSeq={patternRequestSeq}
                document={entryDoc}
                selectedId={entrySelectedNodeId}
                onSelect={setEntrySelectedNodeId}
                onSavePolicy={onSavePolicy} onChangeDocument={handleBuilderChange}
                csrfToken={csrfToken}
                viewport={viewport}
                contextTarget={isPatternEntry ? { kind: 'pattern' } : { kind: 'entry_body', type_key: entryTypeKey }}
                contextTypeKey={isPatternEntry ? null : entryTypeKey}
                locale={entryLocale ?? effectivePreviewLocale ?? null}
                siteTimezone={generalDraft?.timezone ?? generalSaved?.timezone}
                themeRevision={themeRevision}
                recentScopeKey={recentScopeKey}
                requiresContentSlot={false}
                diagnostics={entryDiagnostics}
                hadFreeformWrap={entryHadFreeformWrap}
                hadRecovery={entryHadRecovery}
                disabled={loading || saving || !csrfToken}
                onMessage={(msg, failed) => setStatus(msg, Boolean(failed))}
                onApiError={onApiError}
              />
            </div>
          ) : (
            <StudioCustomizerNav onMenuDirtyChange={setMenuDirty}
              builderView={builderView}
              onBuilderViewChange={setBuilderView}
              addTargetParentId={addTargetParentId}
              onAddTargetParentIdChange={setAddTargetParentId}
              clipboard={clipboard}
              onClipboardChange={setClipboard}
              menuRequest={menuRequest}
              onMenuRequestHandled={() => setMenuRequest(null)}
              canvasPickSeq={canvasPickSeq}
              openPatternSeq={patternRequestSeq}
              previewEntryTypeKey={previewEntry?.type_key ?? sampleType}
              panel={panel}
              subRoute={route.studioSub}
              onPanelChange={handlePanelChange}
              optionsRoute={optionsRoute}
              onOptionsRouteChange={handleOptionsRouteChange}
              onNavigateHash={onNavigateHash}
              localeState={localeState}
              previewLocale={localeDraftConflict ?? (localeBaselineMismatch ? hydratedPreviewLocale! : previewLocaleInvalid ? previewLocale : effectivePreviewLocale)}
              activeThemeId={activeThemeId}
              recentScopeKey={recentScopeKey}
              commerceEnabled={commerceEnabled}
              cptTypes={cptTypes}
              cptTaxonomies={cptTaxonomies}
              designTokensState={designTokens}
              generalDraft={generalDraft}
              generalDirty={generalDirty}
              onGeneralChange={next => setGeneralDraft(next)}
              csrfToken={csrfToken}
              globalOptionsSnapshot={globalOptionsSaved}
              globalOptionsDraft={globalOptionsDraft}
              globalOptionsDirty={globalOptionsDirty}
              onGlobalOptionsChange={partial =>
                setGlobalOptionsDraft(prev => ({ ...(prev ?? globalOptionsSaved?.values ?? {}), ...partial }))
              }
              optionsState={optionsState}
              appearanceOptionsPages={appearanceOptionsPages}
              menuSlots={menuSlotsSaved}
              menuSlotsDraft={menuSlotsDraft}
              menuSlotsDirty={menuSlotsDirty}
              menusList={menusList}
              onMenuSlotChange={(slot, menuId) =>
                setMenuSlotsDraft(prev => ({ ...(prev ?? {}), [slot]: menuId }))
              }
              onMenusMutated={handleMenusMutated}
              readingDraft={readingDraft}
              readingDirty={readingDirty}
              readingSettings={readingSaved}
              publishedPages={publishedPages}
              onReadingChange={next => setReadingDraft(next)}
              targets={targets}
              selectedTargetKey={selectedTargetKey}
              onEditPart={id => {
                const key = locate(templateDoc, id)?.node.props?.part_key;
                const reference = templateDocument.snapshot?.references.find(reference => reference.node_id === id && reference.target_key === `part:${key}`);
                if (reference) templateScope.open(reference);
                else setStatus(__("Save the parent template before opening a new component reference."));
              }}
              onSelectTarget={handleSelectTarget}
              templateEditingEnabled={templateEditingEnabled}
              templateSnapshot={templateDocument.snapshot}
              templateLoading={templateDocument.loading}
              onInitializeTemplateOverride={async () => {
                if (await confirmActionMessage(__("Replace this HTML part with a new Builder layout? Saving replaces its theme markup for this site."))) {
                  templateDocument.replaceHtml();
                }
              }}
              templateDoc={templateDoc}
              templateSelectedNodeId={templateSelectedNodeId}
              onSelectTemplateNode={setTemplateSelectedNodeId}
              onSavePolicy={onSavePolicy} onChangeTemplateDoc={handleBuilderChange}
              templateDirty={templateDirty}
              viewport={viewport}
              themeRevision={themeRevision}
              templateDiagnostics={templateDiagnostics}
              onBuilderMessage={(msg, failed) => setStatus(msg, Boolean(failed))}
              onApiError={onApiError}
              disabled={loading || saving || !csrfToken || localeDraftBlocked}
            />
          )}
          </div>
          {!isMode2 && templateDocument.sourceChanged && <StudioTemplateReconcile canRefresh={templateDocument.canRefreshComponentBaseline} onRefresh={() => { templateDocument.refreshComponentBaseline(); setConflict(false); setStatus(''); }} />}
          {!isMode2 && panel === 'templates' && templateEditingEnabled && (() => {
            const showStatus = saving || (templateDirty && (!templateStatus.validated || templateStatus.issues.length > 0));
            return (
              <div className={showStatus ? 'border-t px-3 py-1.5 text-xs' : 'sr-only'} role="status" data-testid="studio-template-save-status">
                {studioSaveStatusText({
                  saving,
                  dirty: templateDirty,
                  effectiveSourceKind: templateDocument.snapshot?.effective_source.kind,
                  issueCount: templateStatus.issues.length,
                  validated: templateStatus.validated,
                }, __)}
                {templateStatus.issues.map((issue, index) => <button key={index} type="button" className="block text-left text-rose-700" onClick={() => { if (issue.node_id) { setTemplateSelectedNodeId(issue.node_id); setBuilderView('properties'); } }}>{issue.message_key}</button>)}
              </div>
            );
          })()}
          <StudioSidebarFooter
            saving={saving}
            busy={loading}
            viewport={viewport}
            onViewportChange={setViewport}
            canShowUndo={canShowUndo}
            canUndo={historyCounts.undo > 0}
            canRedo={historyCounts.redo > 0}
            onUndo={handleUndo}
            onRedo={handleRedo}
            savePolicy={isMode2
              ? {
                  mode: 'entry',
                  isPrivatePattern: isPatternEntry,
                  publicationPolicy: entryPublicationPolicy,
                  publicationStatus: entryPublicationStatus,
                }
              : { mode: 'customizer' }}
            canSave={isMode2 ? canSaveMode2 : mode1Dirty && !localeDraftBlocked && !conflict && (!templateDirty || (templateStatus.validated && !templateDocument.loading && !templateDocument.sourceChanged))}
            onSaveCustomizer={() => void handleSaveMode1()}
            onSaveEntry={intent => void handleSaveMode2(intent)}
            showPatternButton={isMode2 || templateCanShowPattern}
            onOpenPatternLibrary={() => setPatternRequestSeq(s => s + 1)}
            patternDisabled={!csrfToken}
            publicSampleUrl={isMode2 ? entryUrl : publicSampleUrl}
            autosaveState={isMode2 ? mode2Revisions.autosaveState : undefined}
          />
        </aside>
        <StudioSidebarResize width={sidebar.width} onChange={sidebar.setWidth} onResizingChange={setResizingSidebar} />

        <StudioPreviewPane
          resizing={resizingSidebar}
          key={isMode2 ? `entry:${entryTypeKey}:${entryId}` : JSON.stringify([activeThemeId, panel === 'templates' ? selectedTargetKey : null, effectivePreviewLocale])}
          onNavigateHref={href => void browseHref(href)}
          active={active}
          mobilePane={mobilePane}
          viewport={viewport}
          loading={loading}
          previewLoading={previewLoading}
          publicSource={publicSource}
          onOpenSource={handleSelectTarget}
          previewHtml={!isMode2 && panel === 'templates' && selectedTarget && !templateDocument.snapshot ? '' : previewHtml}
          isMode2={isMode2}
          panel={panel}
          selectedTarget={selectedTarget}
          templateEditingEnabled={templateEditingEnabled}
          activeSelectedId={activeSelectedId}
          activeDoc={activeDoc}
          onSelectNode={handleCanvasPick}
          onEditNode={handleCanvasEdit}
          onOpenNodeMenu={handleCanvasMenu}
          onApiError={onApiError}
          previewSwitcherOptions={previewSwitcherOptions}
          activePreviewTargetKey={activePreviewTargetKey}
          onChangePreviewTargetKey={key => setManualPreviewTargetKey(key)}
          publicSampleUrl={publicSampleUrl}
        />
      </div>
    </div>
    </StudioThemeColorsProvider>
    </StudioMenuSaveContext.Provider>
    </FieldUiSession.Provider>
    </IncompleteFields.Provider>
  );
};
