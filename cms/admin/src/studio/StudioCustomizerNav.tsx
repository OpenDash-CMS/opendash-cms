import { metadataLabel } from '../i18n/metadata.ts';
import { __, useI18n } from '../i18n/index.tsx';
import React, { useMemo } from 'react';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';
import type { AdminLocaleState } from '../api/locales.ts';
import type { MenuRecord, MenuSlotsSnapshot } from '../api/menus.ts';
import type { StudioTargetItem, StudioTemplateDocument } from '../api/studio.ts';
import type {
  GeneralSettingsDraft,
  GlobalSiteOptionsSnapshot,
  ReadingSettings,
  ReadingSettingsDraft,
} from '../api/settings.ts';
import type { TemplateTargetInput } from '../api/builder.ts';
import { BuilderEditorCore, type StudioBuilderView } from '../builder/BuilderEditorCore.tsx';
import type { StudioMenuRequest } from './StudioBlockTree.tsx';
import type { BuilderContextTarget, BuilderDocument, BuilderViewport, StudioBuilderClipboard } from '../builder/document.ts';
import { AdminAlert, AdminButton } from '../components/AdminPrimitives.tsx';
import { isUiOnlyFieldType } from '../fields/helpers.ts';
import type { OptionsPageMenuItem } from '../shell/AdminShellMenu.tsx';
import type { StudioOptionsScope, StudioPanelId, StudioSubRoute } from '../shell/router.ts';
import { StudioDesignTokensPanel } from './StudioDesignTokensPanel.tsx';
import { StudioContactSocialPanel, StudioIdentityPanel } from './StudioIdentityAndContactPanel.tsx';
import { StudioMenuManager } from './StudioMenuManager.tsx';
import { localizeGlobalOptionFields, StudioOptionsPanel } from './StudioOptionsPanel.tsx';
import { StudioRootMenu } from './StudioRootMenu.tsx';
import { StudioTemplateGroupList } from './StudioTemplateGroupList.tsx';
import { filterThemeOptionFieldsForTokens } from './studioOptionsSections.ts';
import { classifyStudioTargets } from './studioTemplateGroups.ts';
import type { useCommerceLayout } from './useCommerceLayout.ts';
import type { useStudioDesignTokens } from './useStudioDesignTokens.ts';
import type { StudioOptionsState } from './useStudioOptionsState.ts';
import { StudioTargetList } from './StudioTargetList.tsx';
interface Props {
  panel: StudioPanelId;
  subRoute?: StudioSubRoute;
  onPanelChange: (panel: StudioPanelId) => void;
  optionsRoute: StudioOptionsScope;
  onOptionsRouteChange: (next: StudioOptionsScope) => void;
  onNavigateHash: (hash: string) => void;
  localeState?: AdminLocaleState;
  previewLocale?: string;
  activeThemeId: string | null;
  commerceEnabled?: boolean;
  cptTypes?: readonly OwnedContentTypeWithSettings[];
  cptTaxonomies?: Readonly<Record<string, ReadonlyArray<{ key: string; label: string }>>>;
  designTokensState: ReturnType<typeof useStudioDesignTokens>;
  commerceLayouts?: ReturnType<typeof useCommerceLayout> | null;
  onOpenCommerce?: () => void;
  generalDraft: GeneralSettingsDraft | null;
  generalDirty: boolean;
  timezones?: string[];
  onGeneralChange: (draft: GeneralSettingsDraft) => void;
  csrfToken: string | null;
  globalOptionsSnapshot: GlobalSiteOptionsSnapshot | null;
  globalOptionsDraft: Record<string, unknown> | null;
  globalOptionsDirty: boolean;
  onGlobalOptionsChange: (partial: Record<string, unknown>) => void;
  optionsState: StudioOptionsState;
  appearanceOptionsPages: OptionsPageMenuItem[];
  menuSlots: MenuSlotsSnapshot | null;
  menuSlotsDraft: Record<string, number | null> | null;
  menuSlotsDirty: boolean;
  menusList: MenuRecord[];
  onMenuSlotChange: (slot: string, menuId: number | null) => void;
  onMenuDirtyChange?: (dirty: boolean) => void;
  onMenusMutated: () => Promise<void> | void;
  readingDraft: ReadingSettingsDraft | null;
  readingDirty: boolean;
  readingSettings: ReadingSettings | null;
  publishedPages: Array<{ id: number; title: string }>;
  onReadingChange: (draft: ReadingSettingsDraft) => void;
  targets: StudioTargetItem[];
  selectedTargetKey: string | null;
  onSelectTarget: (targetKey: string | null) => void;
  onEditPart: (nodeId: string) => void;
  templateEditingEnabled: boolean;
  templateSnapshot: StudioTemplateDocument | null;
  templateLoading: boolean;
  onInitializeTemplateOverride: () => void;
  templateDoc: BuilderDocument;
  templateSelectedNodeId: string | null;
  onSelectTemplateNode: (id: string | null) => void;
  onSavePolicy?: import('../builder/document/nodePolicy.ts').PolicySave;
  onChangeTemplateDoc: (next: BuilderDocument, nextSelected?: string | null, removedId?: string) => boolean;
  templateDirty: boolean;
  viewport: BuilderViewport;
  themeRevision: number;
  templateDiagnostics?: Array<{ node_id: string; code: string }>;
  onBuilderMessage: (msg: string, failed?: boolean) => void;
  onApiError: (error: unknown, fallback: string) => void;
  disabled?: boolean;
  builderView: StudioBuilderView;
  onBuilderViewChange: (view: StudioBuilderView) => void;
  addTargetParentId: string | null;
  onAddTargetParentIdChange: (id: string | null) => void;
  clipboard: StudioBuilderClipboard | null;
  onClipboardChange: (value: StudioBuilderClipboard | null) => void;
  menuRequest?: StudioMenuRequest | null;
  onMenuRequestHandled?: () => void;
  canvasPickSeq?: number;
  openPatternSeq?: number;
  previewEntryTypeKey?: string | null;
}

function contextTargetForTemplate(target: TemplateTargetInput): BuilderContextTarget {
  switch (target.kind) {
    case 'part': return { kind: 'part', part_key: target.part_key ?? null };
    case 'single': return { kind: 'single', type_key: target.content_type ?? null };
    case 'single_custom': return { kind: 'single_custom', type_key: target.content_type ?? null };
    case 'archive': return { kind: 'archive', type_key: target.content_type ?? null };
    case 'taxonomy': return { kind: 'taxonomy', taxonomy_key: target.taxonomy ?? null };
    case 'singular': return { kind: 'singular' };
    case 'page': return { kind: 'page' };
    case 'page_layout': return { kind: 'page_layout' };
    case 'index': return { kind: 'index' };
    case 'not_found': return { kind: 'not_found' };
    case 'search': return { kind: 'search' };
  }
}

const INPUT_CLASS =
  'h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 ' +
  'focus-visible:outline-2 focus-visible:outline-od-accent';

function pageChoiceValue(id: string): number | null {
  if (!id) return null;
  const num = Number(id);
  return Number.isSafeInteger(num) && num > 0 ? num : null;
}

export const StudioCustomizerNav: React.FC<Props> = ({
  panel,
  subRoute,
  optionsRoute,
  onOptionsRouteChange,
  onNavigateHash,
  localeState,
  previewLocale,
  activeThemeId,
  commerceEnabled = false,
  cptTypes = [],
  cptTaxonomies = {},
  designTokensState,
  commerceLayouts = null,
  onOpenCommerce,
  generalDraft,
  generalDirty,
  onGeneralChange,
  csrfToken,
  globalOptionsSnapshot,
  globalOptionsDraft,
  globalOptionsDirty,
  onGlobalOptionsChange,
  optionsState,
  appearanceOptionsPages,
  menuSlots,
  menuSlotsDraft,
  menuSlotsDirty,
  menusList,
  onMenuSlotChange,
  onMenusMutated,
  onMenuDirtyChange,
  readingDraft,
  readingDirty,
  readingSettings,
  publishedPages,
  onReadingChange,
  targets,
  selectedTargetKey,
  onSelectTarget,
  onEditPart,
  templateEditingEnabled,
  templateSnapshot,
  templateLoading,
  onInitializeTemplateOverride,
  templateDoc,
  templateSelectedNodeId,
  onSelectTemplateNode,
  onSavePolicy,
  onChangeTemplateDoc,
  templateDirty,
  viewport,
  themeRevision,
  templateDiagnostics = [],
  onBuilderMessage,
  onApiError,
  disabled = false,
  builderView,
  onBuilderViewChange,
  addTargetParentId,
  onAddTargetParentIdChange,
  clipboard,
  onClipboardChange,
  menuRequest,
  onMenuRequestHandled,
  canvasPickSeq,
  openPatternSeq,
  previewEntryTypeKey = null,
}) => {
  const { __, _x } = useI18n();
  const selectedTarget = selectedTargetKey
    ? targets.find(item => item.canonical_target_key === selectedTargetKey) ?? null
    : null;

  const templateBuckets = useMemo(
    () => classifyStudioTargets(targets, cptTypes, commerceEnabled, cptTaxonomies),
    [targets, cptTypes, commerceEnabled, cptTaxonomies],
  );
  const localizedGlobalFields = useMemo(
    () => (globalOptionsSnapshot ? localizeGlobalOptionFields(globalOptionsSnapshot.fields) : []),
    [globalOptionsSnapshot],
  );
  const siteLogoFields = useMemo(
    () => localizedGlobalFields.filter(spec => spec.key === 'site_logo'),
    [localizedGlobalFields],
  );
  const contactSocialFields = useMemo(
    () => localizedGlobalFields.filter(spec => spec.key !== 'site_logo' && spec.key !== 'brand_primary_color'),
    [localizedGlobalFields],
  );
  const hasDesignTokenColors = useMemo(
    () =>
      Object.keys(designTokensState.saved?.base_tokens.colors ?? {}).length > 0
      || Object.keys(designTokensState.overrideDraft.colors ?? {}).length > 0,
    [designTokensState.overrideDraft.colors, designTokensState.saved?.base_tokens.colors],
  );
  const hasThemeOptions = useMemo(() => {
    if (!activeThemeId || optionsState.themeLoading) return false;
    const filtered = filterThemeOptionFieldsForTokens(
      optionsState.themeSnapshot?.fields ?? [],
      hasDesignTokenColors,
    );
    const hasFields = filtered.some(spec => !isUiOnlyFieldType(spec.type));
    const extraGroups = optionsState.snapshotsByRef[`theme:${activeThemeId}`]?.groups ?? [];
    return hasFields || extraGroups.length > 0;
  }, [activeThemeId, hasDesignTokenColors, optionsState.snapshotsByRef, optionsState.themeLoading, optionsState.themeSnapshot]);

  const effectiveColors = designTokensState.effectiveDraft.colors ?? {};
  const hexColorRe = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;
  const pickSwatches = (keys: readonly string[]) =>
    keys
      .map(key => effectiveColors[key]?.trim())
      .filter((val): val is string => Boolean(val && hexColorRe.test(val)))
      .filter((val, idx, arr) => arr.indexOf(val) === idx)
      .slice(0, 4);
  const styleSwatches = pickSwatches(['primary', 'accent', 'surface', 'text', 'ink']);
  const commerceSwatches = pickSwatches(['primary', 'primary-text', 'surface', 'text']);

  if (panel === 'root') {
    const customPageKeys = new Set<string>();
    for (const page of appearanceOptionsPages) {
      const ref = `custom:${page.page_key}`;
      if (optionsState.isOptionsPageDirty(ref)) customPageKeys.add(page.page_key);
    }
    const contactDirty = globalOptionsDirty && globalOptionsSnapshot
      ? contactSocialFields.some(
          f => !isUiOnlyFieldType(f.type) && JSON.stringify(globalOptionsDraft?.[f.key]) !== JSON.stringify(globalOptionsSnapshot.values[f.key]),
        )
      : Boolean(optionsState.isOptionsPageDirty('site_global'));
    const identityLogoDirty = Boolean(
      globalOptionsSnapshot
      && globalOptionsDraft
      && JSON.stringify(globalOptionsDraft['site_logo']) !== JSON.stringify(globalOptionsSnapshot.values['site_logo']),
    );
    return (
      <nav className="flex h-full flex-col overflow-y-auto bg-zinc-50" aria-label={__("Appearance customization navigation")} data-testid="studio-nav-root">
        <StudioRootMenu
          commerceEnabled={commerceEnabled}
          dirtyFlags={{
            identity: generalDirty || identityLogoDirty,
            contactSocial: contactDirty,
            styles: designTokensState.dirty,
            themeOptions: optionsState.themeDirty || Boolean(activeThemeId && optionsState.isOptionsPageDirty(`theme:${activeThemeId}`)),
            menus: menuSlotsDirty,
            reading: readingDirty,
            templates: templateDirty,
            commerceStyles: designTokensState.dirty,
            customPageKeys,
          }}
          styleSwatches={styleSwatches}
          commerceSwatches={commerceSwatches}
          hasThemeOptions={hasThemeOptions}
          customAppearancePages={appearanceOptionsPages}
          templateBuckets={templateBuckets}
          onNavigateHash={onNavigateHash}
        />
      </nav>
    );
  }

  if (panel === 'identity') {
    return (
      <StudioIdentityPanel
        generalDraft={generalDraft}
        siteLogoFields={siteLogoFields}
        globalOptionsSnapshot={globalOptionsSnapshot}
        globalOptionsDraft={globalOptionsDraft}
        viewport={viewport}
        csrfToken={csrfToken}
        disabled={disabled}
        onGeneralChange={onGeneralChange}
        onGlobalOptionsChange={onGlobalOptionsChange}
        onApiError={onApiError}
      />
    );
  }

  if (panel === 'contact-social') {
    return (
      <StudioContactSocialPanel
        contactSection={subRoute?.contactSection}
        contactSocialFields={contactSocialFields}
        globalOptionsSnapshot={globalOptionsSnapshot}
        globalOptionsDraft={globalOptionsDraft}
        optionsState={optionsState}
        onOptionsRouteChange={onOptionsRouteChange}
        onNavigateHash={onNavigateHash}
        localeState={localeState}
        previewLocale={previewLocale}
        activeThemeId={activeThemeId}
        siteTimezone={generalDraft?.timezone}
        csrfToken={csrfToken}
        viewport={viewport}
        disabled={disabled}
        appearanceOptionsPages={appearanceOptionsPages}
        hasDesignTokenColors={hasDesignTokenColors}
        onGlobalOptionsChange={onGlobalOptionsChange}
        onApiError={onApiError}
      />
    );
  }

  if (panel === 'styles') {
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50">
        <StudioDesignTokensPanel
          mode="global"
          section={subRoute?.stylesSection}
          saved={designTokensState.saved}
          overrideDraft={designTokensState.overrideDraft}
          effectiveDraft={designTokensState.effectiveDraft}
          loading={designTokensState.loading}
          error={designTokensState.error}
          onSetToken={designTokensState.setToken}
          onPatchTokens={designTokensState.patchTokens}
          onNavigateHash={onNavigateHash}
        />
      </div>
    );
  }

  if (panel === 'templates-group') {
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50">
        <StudioTemplateGroupList
          groupKey={subRoute?.templateGroupKey ?? 'pages'}
          buckets={templateBuckets}
          previewLocale={previewLocale ?? localeState?.defaultLocale?.code ?? 'en'}
          commerceLayouts={commerceLayouts}
          onSelectTarget={key => onSelectTarget(key)}
        />
      </div>
    );
  }

  if (panel === 'commerce') {
    const commerceSection = subRoute?.commerceSection ?? 'styles';
    if (commerceSection === 'styles') {
      return (
        <div className="flex h-full flex-col overflow-y-auto bg-white">
          <StudioDesignTokensPanel
            mode="commerce"
            saved={designTokensState.saved}
            overrideDraft={designTokensState.overrideDraft}
            effectiveDraft={designTokensState.effectiveDraft}
            loading={designTokensState.loading}
            error={designTokensState.error}
            onSetToken={designTokensState.setToken}
            onPatchTokens={designTokensState.patchTokens}
            onNavigateHash={onNavigateHash}
          />
        </div>
      );
    }
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50">
        <StudioTemplateGroupList
          groupKey={commerceSection === 'transactions' ? 'commerce-transactions' : 'commerce-templates'}
          buckets={templateBuckets}
          previewLocale={previewLocale ?? localeState?.defaultLocale?.code ?? 'en'}
          commerceLayouts={commerceLayouts}
          onSelectTarget={key => onSelectTarget(key)}
        />
      </div>
    );
  }

  if (panel === 'options') {
    return (
      <StudioOptionsPanel
        optionsRoute={optionsRoute}
        onOptionsRouteChange={onOptionsRouteChange}
        onNavigateHash={onNavigateHash}
        localeState={localeState}
        previewLocale={previewLocale}
        activeThemeId={activeThemeId}
        siteTimezone={generalDraft?.timezone}
        csrfToken={csrfToken}
        viewport={viewport}
        disabled={disabled}
        globalOptionsSnapshot={globalOptionsSnapshot}
        globalOptionsDraft={globalOptionsDraft}
        onGlobalOptionsChange={onGlobalOptionsChange}
        optionsState={optionsState}
        appearanceOptionsPages={appearanceOptionsPages}
        hasDesignTokenColors={hasDesignTokenColors}
        onApiError={onApiError}
      />
    );
  }

  if (panel === 'menus') {
    return (
      <StudioMenuManager onMenuDirtyChange={onMenuDirtyChange}
        activeThemeId={activeThemeId}
        menuSlots={menuSlots}
        menuSlotsDraft={menuSlotsDraft}
        menusList={menusList}
        onMenuSlotChange={onMenuSlotChange}
        csrfToken={csrfToken}
        disabled={disabled}
        onMenusMutated={onMenusMutated}
        onApiError={onApiError}
        onMessage={onBuilderMessage}
      />
    );
  }

  if (panel === 'reading') {
    const samePageSelected = Boolean(
      readingDraft && readingDraft.homepage_page_id !== null &&
      readingDraft.homepage_page_id === readingDraft.posts_page_id,
    );
    return (
      <div className="flex flex-col" data-testid="studio-panel-reading">
        <div className="space-y-4 p-4">
          {!readingDraft ? (
            <p className="text-xs text-zinc-500">{__("Loading reading settings…")}</p>
          ) : (
            <>
              <label className="block space-y-1 text-xs font-medium text-zinc-700" htmlFor="studio-reading-homepage">
                <span>{__("Homepage (static homepage)")}</span>
                <select
                  id="studio-reading-homepage"
                  disabled={disabled}
                  className={INPUT_CLASS}
                  value={readingDraft.homepage_page_id ?? ''}
                  onChange={e => onReadingChange({ ...readingDraft, homepage_page_id: pageChoiceValue(e.target.value) })}
                >
                  <option value="">{__("— Default homepage (latest posts) —")}</option>
                  {readingDraft.homepage_page_id !== null &&
                    !publishedPages.some(p => p.id === readingDraft.homepage_page_id) && (
                      <option value={readingDraft.homepage_page_id}>
                        {__("Page #")}{readingDraft.homepage_page_id} ({readingSettings?.homepage_status ?? __("current")})
                      </option>
                    )}
                  {publishedPages.map(page => (
                    <option key={page.id} value={page.id}>{metadataLabel(page, 'title', page.title)} (#{page.id})</option>
                  ))}
                </select>
              </label>

              <label className="block space-y-1 text-xs font-medium text-zinc-700" htmlFor="studio-reading-posts-page">
                <span>{_x("Posts page", "studio.posts_page")}</span>
                <select
                  id="studio-reading-posts-page"
                  disabled={disabled}
                  className={INPUT_CLASS}
                  value={readingDraft.posts_page_id ?? ''}
                  onChange={e => onReadingChange({ ...readingDraft, posts_page_id: pageChoiceValue(e.target.value) })}
                >
                  <option value="">{__("— No posts page selected —")}</option>
                  {readingDraft.posts_page_id !== null &&
                    !publishedPages.some(p => p.id === readingDraft.posts_page_id) && (
                      <option value={readingDraft.posts_page_id}>
                        {__("Page #")}{readingDraft.posts_page_id} ({readingSettings?.posts_page_status ?? __("current")})
                      </option>
                    )}
                  {publishedPages.map(page => (
                    <option key={page.id} value={page.id}>{metadataLabel(page, 'title', page.title)} (#{page.id})</option>
                  ))}
                </select>
              </label>

              {samePageSelected && (
                <AdminAlert tone="warning">
                  {__("The homepage and posts page must be different. Select two different pages before saving.")}
                </AdminAlert>
              )}

              <p className="text-xs text-zinc-500">
                {__("Homepage and reading settings affect homepage routing; select Save changes to apply.")}
              </p>
            </>
          )}
        </div>
      </div>
    );
  }

  // panel === 'templates'
  if (selectedTarget) {
    const showCreateWarning = !templateEditingEnabled;
    const canReplaceHtml = templateSnapshot?.effective_source.kind === 'active_theme'
      && templateSnapshot.region_key === null && templateSnapshot.document === null;
    const contextTypeKey = selectedTarget.target.content_type
      ?? (selectedTarget.target.kind === 'index'
        ? 'post'
        : selectedTarget.target.kind === 'page' || selectedTarget.target.kind === 'page_layout'
          ? 'page'
          : previewEntryTypeKey ?? null);
    return (
      <div className="flex min-w-0 flex-col overflow-x-hidden" data-testid="studio-panel-template-editor">
        <div className="space-y-2 px-1.5 py-2">
          {templateSnapshot?.inherited_target_key && <AdminButton size="sm" onClick={() => onSelectTarget(templateSnapshot.inherited_target_key)}>{__("Open inherited layout")}: {templateSnapshot.inherited_target_key}</AdminButton>}
          {templateSnapshot?.diagnostics.map((message, index) => (
            <AdminAlert key={index} tone="warning">{message}</AdminAlert>
          ))}
          {templateLoading ? (
            <p className="p-3 text-xs text-zinc-500">{__("Loading template document…")}</p>
          ) : showCreateWarning ? (
            <div className="space-y-3 rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-xs text-amber-950" data-testid="studio-template-override-warning">
              <p className="font-semibold">{__("This source has no editable Builder document.")}</p>
              <p>{__("Edit this theme's source files or use its theme options to change this layout.")}</p>
              {canReplaceHtml && <AdminButton variant="primary" size="sm" className="w-full"
                disabled={disabled} onClick={onInitializeTemplateOverride} data-testid="studio-replace-html-part">
                {__("Replace with a new Builder layout")}
              </AdminButton>}
            </div>
          ) : (
            <BuilderEditorCore
              key={selectedTarget.canonical_target_key}
              builderView={builderView}
              onBuilderViewChange={onBuilderViewChange}
              addTargetParentId={addTargetParentId}
              onAddTargetParentIdChange={onAddTargetParentIdChange}
              clipboard={clipboard}
              onClipboardChange={onClipboardChange}
              menuRequest={menuRequest}
              onMenuRequestHandled={onMenuRequestHandled}
              canvasPickSeq={canvasPickSeq}
              openPatternSeq={openPatternSeq}
              document={templateDoc}
              selectedId={templateSelectedNodeId}
              onSelect={onSelectTemplateNode}
              onSavePolicy={onSavePolicy}
              onChangeDocument={onChangeTemplateDoc}
              csrfToken={csrfToken}
              viewport={viewport}
              themeRevision={themeRevision}
              contextTarget={selectedTarget.target.kind === 'part' ? { kind: 'part', part_key: selectedTarget.target.part_key, data_context: templateSnapshot?.edit_policy.data_context } : contextTargetForTemplate(selectedTarget.target)}
              contextTypeKey={contextTypeKey}
              locale={previewLocale ?? localeState?.defaultLocale?.code ?? null}
              siteTimezone={generalDraft?.timezone}
              onEditPart={onEditPart}
              effectiveSources={{ ...optionsState.themeDraft, title: generalDraft?.site_title, tagline: generalDraft?.tagline, site_title: generalDraft?.site_title, site_tagline: generalDraft?.tagline }}
              editPolicy={templateSnapshot?.edit_policy}
              requiresContentSlot={selectedTarget.entry_content_rule === 'required_or_entry_block'}
              diagnostics={templateDiagnostics}
              disabled={disabled}
              onMessage={onBuilderMessage}
              onApiError={onApiError}
            />
          )}
        </div>
      </div>
    );
  }

  return <div className="flex h-full min-h-0 flex-col">
    <AdminButton className="mx-3 mt-3 shrink-0" data-testid="studio-commerce-layouts" disabled={!onOpenCommerce}
      onClick={onOpenCommerce}>{__("Commerce layouts")}</AdminButton>
    <StudioTargetList targets={targets} onSelectTarget={onSelectTarget} />
  </div>;
};
