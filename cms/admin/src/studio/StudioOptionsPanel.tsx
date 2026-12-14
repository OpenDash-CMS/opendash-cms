import { metadataLabel } from '../i18n/metadata.ts';
import React, { useMemo } from 'react';
import type { AdminLocaleState } from '../api/locales.ts';
import type { GlobalSiteOptionsSnapshot } from '../api/settings.ts';
import type { BuilderViewport } from '../builder/document.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../components/AdminPrimitives.tsx';
import { isUiOnlyFieldType } from '../fields/helpers.ts';
import type { FieldSpec } from '../fields/types.ts';
import { UnifiedFieldForm } from '../fields/UnifiedFieldForm.tsx';
import { __, useI18n } from '../i18n/index.tsx';
import type { OptionsPageMenuItem } from '../shell/AdminShellMenu.tsx';
import type { StudioOptionsScope } from '../shell/studioRouter.ts';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import { localizeGlobalOptionFields } from './studioGlobalOptionLabels.ts';
import {
  filterThemeOptionFieldsForTokens,
  partitionFieldSections,
} from './studioOptionsSections.ts';
import type { StudioOptionsState } from './useStudioOptionsState.ts';

export { localizeGlobalOptionFields };
function formatReadOnlyValue(val: unknown): string {
  if (val === null || val === undefined) return '';
  if (typeof val === 'string' || typeof val === 'number' || typeof val === 'boolean') return String(val);
  try {
    return JSON.stringify(val);
  } catch {
    return String(val);
  }
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

interface Props {
  optionsRoute: StudioOptionsScope;
  onOptionsRouteChange: (next: StudioOptionsScope) => void;
  onNavigateHash: (hash: string) => void;
  localeState?: AdminLocaleState;
  previewLocale?: string;
  activeThemeId: string | null;
  siteTimezone?: string;
  csrfToken: string | null;
  viewport: BuilderViewport;
  disabled?: boolean;
  globalOptionsSnapshot: GlobalSiteOptionsSnapshot | null;
  globalOptionsDraft: Record<string, unknown> | null;
  onGlobalOptionsChange: (partial: Record<string, unknown>) => void;
  optionsState: StudioOptionsState;
  appearanceOptionsPages: OptionsPageMenuItem[];
  hasDesignTokenColors?: boolean;
  onApiError: (error: unknown, fallback: string) => void;
}

export const StudioOptionsPanel: React.FC<Props> = ({
  optionsRoute,
  onOptionsRouteChange,
  onNavigateHash,
  localeState,
  previewLocale,
  activeThemeId,
  siteTimezone,
  csrfToken,
  viewport,
  disabled = false,
  globalOptionsSnapshot,
  globalOptionsDraft,
  onGlobalOptionsChange,
  optionsState,
  appearanceOptionsPages,
  hasDesignTokenColors = false,
  onApiError,
}) => {
  const { __ } = useI18n();
  const defaultLocaleCode = localeState?.defaultLocale?.code ?? '';
  const isSecondaryLocale = Boolean(previewLocale && defaultLocaleCode && previewLocale !== defaultLocaleCode);

  const visibleGlobalFields = useMemo(
    () =>
      globalOptionsSnapshot
        ? localizeGlobalOptionFields(globalOptionsSnapshot.fields).filter(
            spec => spec.key !== 'site_logo' && spec.key !== 'brand_primary_color',
          )
        : [],
    [globalOptionsSnapshot],
  );
  const globalSections = useMemo(
    () => partitionFieldSections(visibleGlobalFields, __("Contact & social")),
    [visibleGlobalFields, __],
  );
  const globalExtraGroups = optionsState.snapshotsByRef['site_global']?.groups ?? [];

  const themeSnap = optionsState.themeSnapshot;
  const filteredThemeFields = useMemo<FieldSpec[]>(
    () => filterThemeOptionFieldsForTokens(themeSnap?.fields ?? [], hasDesignTokenColors),
    [themeSnap, hasDesignTokenColors],
  );
  const visibleThemeFields = useMemo<FieldSpec[]>(() => {
    if (!themeSnap) return [];
    return isSecondaryLocale
      ? filteredThemeFields.filter(f => !isUiOnlyFieldType(f.type) && Boolean(f.translatable))
      : filteredThemeFields;
  }, [themeSnap, filteredThemeFields, isSecondaryLocale]);
  const readOnlyThemeFields = useMemo<FieldSpec[]>(() => {
    if (!themeSnap || !isSecondaryLocale) return [];
    return filteredThemeFields.filter(f => !isUiOnlyFieldType(f.type) && !f.translatable && f.type !== 'secret');
  }, [themeSnap, filteredThemeFields, isSecondaryLocale]);
  const themeSections = useMemo(
    () => partitionFieldSections(visibleThemeFields, __("Theme options")),
    [visibleThemeFields, __],
  );
  const themePageRef = activeThemeId ? `theme:${activeThemeId}` : null;
  const themeExtraGroups = themePageRef ? (optionsState.snapshotsByRef[themePageRef]?.groups ?? []) : [];

  const isGlobalSectionDirty = (secFields: FieldSpec[]): boolean => {
    if (!globalOptionsSnapshot || !globalOptionsDraft) return false;
    return secFields.some(f => !isUiOnlyFieldType(f.type) && !sameJson(globalOptionsDraft[f.key], globalOptionsSnapshot.values[f.key]));
  };

  const isThemeSectionDirty = (secFields: FieldSpec[]): boolean => {
    if (!themeSnap || !optionsState.themeDraft) return false;
    return secFields.some(f => !isUiOnlyFieldType(f.type) && !sameJson(optionsState.themeDraft?.[f.key], themeSnap.values[f.key]));
  };

  const renderAttachedGroupForm = (pageRef: string, groupId: string, testId: string) => {
    const snap = optionsState.snapshotsByRef[pageRef];
    const grp = snap?.groups.find(g => g.group_id === groupId);
    if (!snap || !grp) {
      return <div className="p-4"><AdminAlert tone="warning">{__("Options group was not found.")}</AdminAlert></div>;
    }
    const readOnly = new Set(grp.read_only_keys);
    for (const spec of grp.fields) {
      if (!snap.is_default_locale && !spec.translatable) readOnly.add(spec.key);
    }
    return (
      <div className="flex h-full flex-col overflow-y-auto p-4" data-testid={testId}>
        <UnifiedFieldForm
          fields={grp.fields}
          context="options"
          layoutMode="sidebar"
          values={optionsState.draftsByRef[pageRef] ?? snap.values}
          savedValues={snap.values}
          readOnlyKeys={readOnly}
          onChange={next => optionsState.updateOptionsPageDraft(pageRef, next)}
          viewport={viewport}
          locale={snap.locale}
          siteTimezone={siteTimezone}
          csrfToken={csrfToken}
          onApiError={onApiError}
          disabled={disabled}
        />
      </div>
    );
  };

  if (optionsRoute.kind === 'index') {
    const themeTotalCount = themeSections.length + themeExtraGroups.length;
    const themeAnyDirty = optionsState.themeDirty || Boolean(themePageRef && optionsState.isOptionsPageDirty(themePageRef));
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50 pb-6" data-testid="studio-panel-options">
        <StudioGroupSection label={__("Contact & social")}>
          {!globalOptionsSnapshot ? (
            <p className="px-4 py-3 text-xs text-zinc-500">{__("Loading global site options…")}</p>
          ) : (
            <>
              {globalSections.map(sec => (
                <StudioFlatMenuRow
                  key={sec.key}
                  title={metadataLabel(sec, 'label', sec.label)}
                  dirty={isGlobalSectionDirty(sec.fields)}
                  testId={`studio-opt-global-${sec.key}`}
                  onClick={() => onOptionsRouteChange({ kind: 'global', section: sec.key })}
                />
              ))}
              {globalExtraGroups.map(grp => (
                <StudioFlatMenuRow
                  key={grp.group_id}
                  title={metadataLabel(grp, 'title', grp.title)}
                  dirty={optionsState.isOptionsGroupDirty('site_global', grp.group_id)}
                  testId={`studio-opt-global-group-${grp.group_id}`}
                  onClick={() => onOptionsRouteChange({ kind: 'global', section: `group:${grp.group_id}` })}
                />
              ))}
            </>
          )}
        </StudioGroupSection>

        {activeThemeId && (optionsState.themeLoading || themeTotalCount > 0 || readOnlyThemeFields.length > 0) ? (
          <StudioGroupSection label={__("Theme options")}>
            {optionsState.themeLoading ? (
              <p className="px-4 py-3 text-xs text-zinc-500">{__("Loading theme options…")}</p>
            ) : optionsState.themeError ? (
              <div className="p-3"><AdminAlert tone="error">{optionsState.themeError}</AdminAlert></div>
            ) : (
              <StudioFlatMenuRow
                title={__("Theme options")}
                dirty={themeAnyDirty}
                testId="studio-opt-theme"
                onClick={() => onOptionsRouteChange({ kind: 'theme' })}
              />
            )}
          </StudioGroupSection>
        ) : null}

        {appearanceOptionsPages.length > 0 && (
          <StudioGroupSection label={__("Custom options pages")}>
            {appearanceOptionsPages.map(page => {
              const ref = `custom:${page.page_key}`;
              return (
                <StudioFlatMenuRow
                  key={page.page_key}
                  title={page.menu_label}
                  dirty={optionsState.isOptionsPageDirty(ref)}
                  testId={`studio-opt-custom-${page.page_key}`}
                  onClick={() => onOptionsRouteChange({ kind: 'custom', pageKey: page.page_key })}
                />
              );
            })}
          </StudioGroupSection>
        )}
      </div>
    );
  }

  if (optionsRoute.kind === 'global') {
    if (optionsRoute.section.startsWith('group:')) {
      return renderAttachedGroupForm('site_global', optionsRoute.section.slice('group:'.length), 'studio-panel-options-global-group');
    }

    const section = globalSections.find(s => s.key === optionsRoute.section);
    if (!globalOptionsSnapshot) {
      return <div className="p-4 text-xs text-zinc-500">{__("Loading global site options…")}</div>;
    }
    if (!section) {
      return <div className="p-4"><AdminAlert tone="warning">{__("Options section was not found.")}</AdminAlert></div>;
    }
    return (
      <div className="flex h-full flex-col overflow-y-auto p-4" data-testid={`studio-panel-options-global-${section.key}`}>
        <UnifiedFieldForm
          fields={section.fields}
          context="options"
          layoutMode="sidebar"
          values={globalOptionsDraft ?? globalOptionsSnapshot.values ?? {}}
          savedValues={globalOptionsSnapshot.values}
          onChange={next => onGlobalOptionsChange(next)}
          viewport={viewport}
          siteTimezone={siteTimezone}
          csrfToken={csrfToken}
          onApiError={onApiError}
          disabled={disabled}
        />
      </div>
    );
  }

  if (optionsRoute.kind === 'theme') {
    if (!activeThemeId) {
      return <div className="p-4"><AdminAlert tone="info">{__("No active v1 theme with configurable options.")}</AdminAlert></div>;
    }
    if (optionsState.themeLoading) {
      return <div className="p-4 text-xs text-zinc-500">{__("Loading theme options…")}</div>;
    }
    if (optionsState.themeError) {
      return <div className="p-4"><AdminAlert tone="error">{optionsState.themeError}</AdminAlert></div>;
    }

    const totalThemeSub = themeSections.length + themeExtraGroups.length;
    if (!optionsRoute.section && totalThemeSub > 1) {
      return (
        <div className="flex h-full flex-col overflow-y-auto bg-zinc-50 pb-6" data-testid="studio-panel-options-theme-list">
          <StudioGroupSection>
            {themeSections.map(sec => (
              <StudioFlatMenuRow
                key={sec.key}
                title={metadataLabel(sec, 'label', sec.label)}
                dirty={isThemeSectionDirty(sec.fields)}
                testId={`studio-opt-theme-${sec.key}`}
                onClick={() => onOptionsRouteChange({ kind: 'theme', section: sec.key })}
              />
            ))}
            {themeExtraGroups.map(grp => (
              <StudioFlatMenuRow
                key={grp.group_id}
                title={metadataLabel(grp, 'title', grp.title)}
                dirty={Boolean(themePageRef && optionsState.isOptionsGroupDirty(themePageRef, grp.group_id))}
                testId={`studio-opt-theme-group-${grp.group_id}`}
                onClick={() => onOptionsRouteChange({ kind: 'theme', section: `group:${grp.group_id}` })}
              />
            ))}
          </StudioGroupSection>
        </div>
      );
    }

    if (optionsRoute.section?.startsWith('group:') && themePageRef) {
      return renderAttachedGroupForm(themePageRef, optionsRoute.section.slice('group:'.length), 'studio-panel-options-theme-group');
    }

    const activeSection = optionsRoute.section
      ? themeSections.find(s => s.key === optionsRoute.section)
      : themeSections[0];
    if (!themeSnap || (!activeSection && readOnlyThemeFields.length === 0)) {
      if (themeExtraGroups.length === 1 && themePageRef) {
        return renderAttachedGroupForm(themePageRef, themeExtraGroups[0].group_id, 'studio-panel-options-theme-group');
      }
      return <div className="p-4"><AdminAlert tone="info">{__("The current theme does not declare custom options (theme_options).")}</AdminAlert></div>;
    }

    return (
      <div className="flex h-full flex-col overflow-y-auto space-y-4 p-4" data-testid="studio-panel-options-theme">
        {activeSection && (
          <UnifiedFieldForm
            fields={activeSection.fields}
            context="options"
            layoutMode="sidebar"
            values={optionsState.themeDraft ?? themeSnap.values}
            savedValues={themeSnap.values}
            onChange={next => optionsState.updateThemeDraft(next)}
            viewport={viewport}
            locale={previewLocale ?? undefined}
            siteTimezone={siteTimezone}
            csrfToken={csrfToken}
            onApiError={onApiError}
            disabled={disabled}
          />
        )}
        {isSecondaryLocale && readOnlyThemeFields.length > 0 && (
          <div className="space-y-1.5 rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-xs text-zinc-600">
            <p className="font-semibold text-zinc-800">{__("Global values (default language only)")}</p>
            {readOnlyThemeFields.map(spec => (
              <div key={spec.key} className="flex justify-between gap-2">
                <span className="truncate">{metadataLabel(spec, 'label', spec.label)}</span>
                <span className="truncate font-mono text-zinc-800">{formatReadOnlyValue(themeSnap.values[spec.key]) || '—'}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    );
  }

  // optionsRoute.kind === 'custom'
  const pageRef = `custom:${optionsRoute.pageKey}`;
  const snap = optionsState.snapshotsByRef[pageRef];
  const loading = Boolean(optionsState.loadingRefs[pageRef]);
  const loadErr = optionsState.errorsByRef[pageRef];
  const isNotFound = Boolean(optionsState.notFoundRefs[pageRef]);

  if (loading && !snap) {
    return <div className="p-4 text-xs text-zinc-500">{__("Loading options…")}</div>;
  }
  if (isNotFound) {
    return <div className="p-4"><AdminAlert tone="warning">{__("Options page {{value1}} was not found.", { value1: optionsRoute.pageKey })}</AdminAlert></div>;
  }
  if (loadErr) {
    return <div className="p-4"><AdminAlert tone="error">{loadErr}</AdminAlert></div>;
  }
  if (!snap) {
    return <div className="p-4 text-xs text-zinc-500">{__("Loading options…")}</div>;
  }

  const isInactivePage = Boolean(
    snap.page && (snap.page.provider_status !== 'active' || snap.page.declaration_state !== 'declared'),
  );
  const sortedGroups = [...snap.groups].sort(
    (a, b) => a.presentation.order - b.presentation.order || a.group_id.localeCompare(b.group_id),
  );

  if (sortedGroups.length === 0) {
    return (
      <div className="space-y-3 p-4" data-testid="studio-panel-options-custom-empty">
        <AdminAlert tone="info">
          {__("No active field groups are attached to options_page = custom:{{value1}} yet.", { value1: optionsRoute.pageKey })}
        </AdminAlert>
        <AdminButton
          type="button"
          variant="secondary"
          size="sm"
          className="w-full"
          onClick={() => onNavigateHash('#/content-structure/field-groups')}
        >
          {__("Manage field groups")}
        </AdminButton>
      </div>
    );
  }

  if (!optionsRoute.groupId && sortedGroups.length > 1) {
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50 pb-6" data-testid="studio-panel-options-custom-groups">
        {isInactivePage && (
          <div className="p-3">
            <AdminAlert tone="warning">
              {__("This options page is currently inactive and cannot be edited or live-previewed.")}
            </AdminAlert>
          </div>
        )}
        <StudioGroupSection>
          {sortedGroups.map(grp => (
            <StudioFlatMenuRow
              key={grp.group_id}
              title={metadataLabel(grp, 'title', grp.title)}
              subtitle={grp.description ? metadataLabel(grp, 'description', grp.description) : undefined}
              dirty={optionsState.isOptionsGroupDirty(pageRef, grp.group_id)}
              testId={`studio-opt-custom-group-${grp.group_id}`}
              onClick={() => onOptionsRouteChange({ kind: 'custom', pageKey: optionsRoute.pageKey, groupId: grp.group_id })}
            />
          ))}
        </StudioGroupSection>
        <div className="px-4 pt-3">
          <button
            type="button"
            onClick={() => onNavigateHash(`#/options/${encodeURIComponent(optionsRoute.pageKey)}`)}
            className="text-left text-xs font-medium text-od-accent hover:underline"
          >
            {__("Open full-width form")}
          </button>
        </div>
      </div>
    );
  }

  const activeGroup = optionsRoute.groupId
    ? sortedGroups.find(g => g.group_id === optionsRoute.groupId)
    : sortedGroups[0];
  if (!activeGroup) {
    return <div className="p-4"><AdminAlert tone="warning">{__("Options group was not found.")}</AdminAlert></div>;
  }

  const readOnly = new Set<string>(activeGroup.read_only_keys);
  for (const spec of activeGroup.fields) {
    if (!snap.is_default_locale && !spec.translatable) readOnly.add(spec.key);
  }
  const fallbackSpecs = activeGroup.fields.filter(spec => Boolean(snap.fallback_locales[spec.key]));

  return (
    <div className="flex h-full flex-col overflow-y-auto space-y-4 p-4" data-testid={`studio-panel-options-custom-${optionsRoute.pageKey}`}>
      {isInactivePage && (
        <AdminAlert tone="warning">
          {__("This options page is currently inactive and cannot be edited or live-previewed.")}
        </AdminAlert>
      )}
      {fallbackSpecs.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {fallbackSpecs.map(spec => (
            <AdminBadge key={spec.key} tone="warning">
              {metadataLabel(spec, 'label', spec.label)}: {__("Fallback ({{value1}})", { value1: snap.fallback_locales[spec.key] })}
            </AdminBadge>
          ))}
        </div>
      )}
      <UnifiedFieldForm
        fields={activeGroup.fields}
        context="options"
        layoutMode="sidebar"
        values={optionsState.draftsByRef[pageRef] ?? snap.values}
        savedValues={snap.values}
        readOnlyKeys={readOnly}
        onChange={next => optionsState.updateOptionsPageDraft(pageRef, next)}
        viewport={viewport}
        locale={snap.locale}
        siteTimezone={siteTimezone}
        csrfToken={csrfToken}
        onApiError={onApiError}
        disabled={disabled || isInactivePage}
      />
      <div className="border-t border-zinc-200 pt-3">
        <button
          type="button"
          onClick={() => onNavigateHash(`#/options/${encodeURIComponent(optionsRoute.pageKey)}`)}
          className="text-xs font-medium text-sky-700 hover:underline"
        >
          {__("Open full-width form")}
        </button>
      </div>
    </div>
  );
};
