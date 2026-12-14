import type { MutableRefObject } from 'react';
import * as api from '../api/index.ts';
import type { TemplateDiagnostic } from '../api/client.ts';
import type { BuilderDiagnostic, TemplatePreviewEntry, TemplatePreviewTerm } from '../api/builder.ts';
import type { ThemeDesignTokens } from '../api/designTokens.ts';
import type { BuilderDocument } from '../builder/document.ts';
import { queryContentEntryTable } from '../api/content.ts';
import { getMenuSlots, listMenus, type MenuRecord, type MenuSlotsSnapshot } from '../api/menus.ts';
import { listPatterns, type PatternRecord } from '../api/patterns.ts';
import {
  getGeneralSettings,
  getGlobalSiteOptions,
  getReadingSettings,
  type GeneralSettings,
  type GeneralSettingsDraft,
  type GlobalSiteOptionsSnapshot,
  type ReadingSettings,
  type ReadingSettingsDraft,
} from '../api/settings.ts';
import {
  getStudioTargets,
  postStudioPreview,
  type StudioTargetItem,
  type TemplateEditIssue,
  type TemplatePreviewContext,
  type TransientStudioOverrides,
} from '../api/studio.ts';
import { __ } from '../i18n/index.tsx';

export interface LoadStudioMode1DataParams {
  seq: number;
  reqAuthority: string;
  effectivePreviewLocale: string;
  generalDirty: boolean;
  readingDirty: boolean;
  menuSlotsDirty: boolean;
  globalOptionsDirty: boolean;
  isAlive: () => boolean;
  loadSeqRef: MutableRefObject<number>;
  authorityRef: MutableRefObject<string>;
  mode1ForceReloadRef: MutableRefObject<boolean>;
  mode1LoadedRef: MutableRefObject<boolean>;
  buildSlotAssignmentsMap: (snapshot: MenuSlotsSnapshot) => Record<string, number | null>;
  setLoading: (value: boolean) => void;
  setStatus: (text: string, failed?: boolean) => void;
  setActiveThemeId: (id: string | null) => void;
  setActiveThemeName: (name: string | null) => void;
  setTargets: (items: StudioTargetItem[]) => void;
  setGeneralSaved: (snap: GeneralSettings | null) => void;
  setGeneralDraft: (updater: (prev: GeneralSettingsDraft | null) => GeneralSettingsDraft | null) => void;
  setReadingSaved: (snap: ReadingSettings | null) => void;
  setReadingDraft: (updater: (prev: ReadingSettingsDraft | null) => ReadingSettingsDraft | null) => void;
  setPublishedPages: (items: Array<{ id: number; title: string }>) => void;
  setMenusList: (items: MenuRecord[]) => void;
  setMenuSlotsSaved: (snap: MenuSlotsSnapshot | null) => void;
  setMenuSlotsDraft: (
    updater: (prev: Record<string, number | null> | null) => Record<string, number | null> | null,
  ) => void;
  setGlobalOptionsSaved: (snap: GlobalSiteOptionsSnapshot | null) => void;
  setGlobalOptionsDraft: (
    updater: (prev: Record<string, unknown> | null) => Record<string, unknown> | null,
  ) => void;
  resetOptionsState: () => void;
  setPatterns: (items: PatternRecord[]) => void;
  setPatternsLoaded: (loaded: boolean) => void;
  setHydratedPreviewLocale: (locale: string | null) => void;
  setLocaleReloadPending: (pending: boolean) => void;
  setConflict: (conflict: boolean) => void;
  onApiError: (cause: unknown, fallback: string) => void;
}

export function loadStudioMode1Data(params: LoadStudioMode1DataParams): void {
  const {
    seq,
    reqAuthority,
    effectivePreviewLocale,
    generalDirty,
    readingDirty,
    menuSlotsDirty,
    globalOptionsDirty,
    isAlive,
    loadSeqRef,
    authorityRef,
    mode1ForceReloadRef,
    mode1LoadedRef,
    buildSlotAssignmentsMap,
    setLoading,
    setStatus,
    setActiveThemeId,
    setActiveThemeName,
    setTargets,
    setGeneralSaved,
    setGeneralDraft,
    setReadingSaved,
    setReadingDraft,
    setPublishedPages,
    setMenusList,
    setMenuSlotsSaved,
    setMenuSlotsDraft,
    setGlobalOptionsSaved,
    setGlobalOptionsDraft,
    resetOptionsState,
    setPatterns,
    setPatternsLoaded,
    setHydratedPreviewLocale,
    setLocaleReloadPending,
    setConflict,
    onApiError,
  } = params;

  setLoading(true);
  setStatus(__("Loading appearance customization..."));

  Promise.all([
    getStudioTargets(),
    getGeneralSettings(undefined, effectivePreviewLocale || undefined),
    getReadingSettings(undefined, effectivePreviewLocale || undefined),
    queryContentEntryTable('page', {
      status: 'published',
      sort: 'title',
      order: 'asc',
      limit: 100,
      offset: 0,
      locale: effectivePreviewLocale || undefined,
    }),
    listMenus(100, 0),
    listPatterns().catch(() => ({ items: [] as PatternRecord[], total: 0, limit: 50, offset: 0 })),
    getGlobalSiteOptions(),
  ])
    .then(async ([
      targetsRes,
      generalRes,
      readingRes,
      pagesRes,
      menusRes,
      patRes,
      globalOptsRes,
    ]) => {
      if (!isAlive() || seq !== loadSeqRef.current || authorityRef.current !== reqAuthority) return;
      if ((generalRes.locale && generalRes.locale !== effectivePreviewLocale)
          || (readingRes.locale && readingRes.locale !== effectivePreviewLocale)) {
        throw new Error(__("Reload the preview language successfully before saving. Your draft is retained until then."));
      }
      let slotsRes: MenuSlotsSnapshot | null = null;
      if (targetsRes.active_theme_id) {
        slotsRes = await getMenuSlots(targetsRes.active_theme_id, undefined, effectivePreviewLocale || undefined).catch(() => null);
        if (!isAlive() || seq !== loadSeqRef.current || authorityRef.current !== reqAuthority) return;
      }
      const forceReload = mode1ForceReloadRef.current;
      mode1ForceReloadRef.current = false;

      setActiveThemeId(targetsRes.active_theme_id);
      setActiveThemeName(targetsRes.active_theme_name);
      setTargets(targetsRes.items);

      setGeneralSaved(generalRes);
      setGeneralDraft(prev => (!forceReload && generalDirty && prev ? prev : {
        site_title: generalRes.site_title,
        tagline: generalRes.tagline,
        timezone: generalRes.timezone,
      }));

      setReadingSaved(readingRes);
      setReadingDraft(prev => (!forceReload && readingDirty && prev ? prev : {
        homepage_page_id: readingRes.homepage_page_id,
        posts_page_id: readingRes.posts_page_id,
      }));
      setPublishedPages(pagesRes.items.map(({ id, title }) => ({ id, title })));

      setMenusList(menusRes.items);
      setMenuSlotsSaved(slotsRes);
      setMenuSlotsDraft(prev => (!forceReload && menuSlotsDirty && prev ? prev : (slotsRes ? buildSlotAssignmentsMap(slotsRes) : null)));

      setGlobalOptionsSaved(globalOptsRes);
      setGlobalOptionsDraft(prev => (!forceReload && globalOptionsDirty && prev ? prev : globalOptsRes.values));

      if (forceReload) {
        resetOptionsState();
      }

      setPatterns(patRes.items);
      setPatternsLoaded(true);

      mode1LoadedRef.current = true;
      setHydratedPreviewLocale(effectivePreviewLocale);
      setLocaleReloadPending(false);
      setConflict(false);
      setStatus('');
    })
    .catch(cause => {
      if (isAlive() && seq === loadSeqRef.current && authorityRef.current === reqAuthority) {
        setStatus(__("Cannot load appearance customization data."), true);
        onApiError(cause, __("Cannot open appearance customization."));
      }
    })
    .finally(() => {
      if (isAlive() && seq === loadSeqRef.current) setLoading(false);
    });
}

export function executeStudioMode1Preview(input: {
  seq: number;
  controller: AbortController;
  previewSeqRef: MutableRefObject<number>;
  previewTargetCandidate: StudioTargetItem['target'];
  templateContext: TemplatePreviewContext | null;
  editingSelectedTemplate: boolean;
  templateDoc: BuilderDocument;
  previewEntry: TemplatePreviewEntry | null;
  previewTerm: TemplatePreviewTerm | null;
  partDataContext?: string | null;
  effectivePreviewLocale: string;
  localeDraftConflict: string | null;
  generalDirty: boolean;
  generalDraft: GeneralSettingsDraft | null;
  globalOptionsDirty: boolean;
  globalOptionsDraft: Record<string, unknown> | null;
  designTokensDirty: boolean;
  designTokensDraft: ThemeDesignTokens;
  themeDirty: boolean;
  themeDraft: Record<string, unknown> | null;
  menuSlotsDirty: boolean;
  menuSlotsDraft: Record<string, number | null> | null;
  transientOptionsPages?: Record<string, Record<string, unknown>>;
  csrfToken: string;
  templateFingerprint: string;
  acceptValidation: (fp: string, issues: TemplateEditIssue[], token?: string) => void;
  setPublicSource: (source: string | null) => void;
  setSampleType: (key: string | null) => void;
  setPublicSampleUrl: (url: string | null) => void;
  setPreviewHtml: (html: string) => void;
  setTemplateDiagnostics: (items: BuilderDiagnostic[]) => void;
  setTemplatePreviewDiagnostic: (diag: TemplateDiagnostic | null) => void;
  setStatus: (msg: string, failed?: boolean) => void;
  setConflict: (v: boolean) => void;
  onApiError: (err: unknown, fallback: string) => void;
  setPreviewLoading: (v: boolean) => void;
}): void {
  const {
    seq,
    controller,
    previewSeqRef,
    previewTargetCandidate,
    templateContext,
    editingSelectedTemplate,
    templateDoc,
    previewEntry,
    previewTerm,
    partDataContext,
    effectivePreviewLocale,
    localeDraftConflict,
    generalDirty,
    generalDraft,
    globalOptionsDirty,
    globalOptionsDraft,
    designTokensDirty,
    designTokensDraft,
    themeDirty,
    themeDraft,
    menuSlotsDirty,
    menuSlotsDraft,
    transientOptionsPages,
    csrfToken,
    templateFingerprint,
    acceptValidation,
    setPublicSource,
    setPublicSampleUrl,
    setSampleType,
    setPreviewHtml,
    setTemplateDiagnostics,
    setTemplatePreviewDiagnostic,
    setStatus,
    setConflict,
    onApiError,
    setPreviewLoading,
  } = input;

  const transient: TransientStudioOverrides = {};
  if (!localeDraftConflict && generalDirty && generalDraft) transient.general = generalDraft;
  if (!localeDraftConflict && globalOptionsDirty && globalOptionsDraft) transient.global_options = globalOptionsDraft;
  if (!localeDraftConflict && designTokensDirty) transient.design_tokens = designTokensDraft;
  if (!localeDraftConflict && themeDirty && themeDraft) transient.theme_options = themeDraft;
  if (!localeDraftConflict && menuSlotsDirty && menuSlotsDraft) transient.menu_slots = menuSlotsDraft;
  if (!localeDraftConflict && transientOptionsPages) transient.options_pages = transientOptionsPages;

  void postStudioPreview(
    {
      target: previewTargetCandidate,
      preview_context: templateContext,
      validation_generation: seq,
      document: editingSelectedTemplate ? templateDoc : null,
      preview_entry: (['single', 'single_custom', 'singular', 'page', 'page_layout'].includes(previewTargetCandidate.kind) || partDataContext === 'entry')
        ? previewEntry ?? undefined
        : undefined,
      preview_term: (previewTargetCandidate.kind === 'taxonomy' || partDataContext === 'taxonomy')
        ? previewTerm ?? undefined
        : undefined,
      preview_annotations: editingSelectedTemplate,
      preview_locale: effectivePreviewLocale || undefined,
      transient,
    },
    csrfToken,
    controller.signal,
  )
    .then(res => {
      if (controller.signal.aborted || seq !== previewSeqRef.current) return;
      if (res.validation_generation !== seq) return;
      acceptValidation(templateFingerprint, res.validation_issues ?? [], res.candidate_token);
      setPublicSource(res.resolution_details?.public_sample_source.target_key ?? null);
      setSampleType(res.resolved_sample?.mode === 'real' ? res.resolved_sample.type_key ?? null : null);
      setPublicSampleUrl(res.resolution_details?.public_sample_url ?? null);
      if (res.valid) setPreviewHtml(res.html);
      setTemplateDiagnostics(res.diagnostics ?? []);
      setTemplatePreviewDiagnostic(null);
    })
    .catch(cause => {
      if (controller.signal.aborted || seq !== previewSeqRef.current) return;
      setSampleType(null);
      setStatus(cause instanceof Error ? cause.message : __("Cannot preview appearance customization."), true);
      if (cause instanceof api.ApiClientError && (cause.status === 412 || cause.status === 409)) {
        setConflict(true);
      } else if (cause instanceof api.ApiClientError && cause.status === 422 && cause.diagnostic) {
        setTemplatePreviewDiagnostic(cause.diagnostic);
        onApiError(cause, __("Cannot preview appearance customization."));
      } else {
        onApiError(cause, __("Cannot preview appearance customization."));
      }
    })
    .finally(() => {
      if (!controller.signal.aborted && seq === previewSeqRef.current) setPreviewLoading(false);
    });
}
