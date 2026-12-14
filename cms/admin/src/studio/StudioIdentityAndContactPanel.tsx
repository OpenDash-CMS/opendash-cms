import type { AdminLocaleState } from '../api/locales.ts';
import type { GeneralSettingsDraft, GlobalSiteOptionsSnapshot } from '../api/settings.ts';
import type { BuilderViewport } from '../builder/document.ts';
import { AdminAlert } from '../components/AdminPrimitives.tsx';
import { isUiOnlyFieldType } from '../fields/helpers.ts';
import type { FieldSpec } from '../fields/types.ts';
import { UnifiedFieldForm } from '../fields/UnifiedFieldForm.tsx';
import { useI18n } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import type { OptionsPageMenuItem } from '../shell/AdminShellMenu.tsx';
import type { StudioOptionsScope } from '../shell/router.ts';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import { StudioOptionsPanel } from './StudioOptionsPanel.tsx';
import { partitionFieldSections } from './studioOptionsSections.ts';
import type { StudioOptionsState } from './useStudioOptionsState.ts';

const INPUT_CLASS =
  'h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 ' +
  'focus-visible:outline-2 focus-visible:outline-od-accent';

export function StudioIdentityPanel({
  generalDraft,
  siteLogoFields,
  globalOptionsSnapshot,
  globalOptionsDraft,
  viewport,
  csrfToken,
  disabled,
  onGeneralChange,
  onGlobalOptionsChange,
  onApiError,
}: {
  generalDraft: GeneralSettingsDraft | null;
  siteLogoFields: FieldSpec[];
  globalOptionsSnapshot: GlobalSiteOptionsSnapshot | null;
  globalOptionsDraft: Record<string, unknown> | null;
  viewport: BuilderViewport;
  csrfToken: string | null;
  disabled: boolean;
  onGeneralChange: (draft: GeneralSettingsDraft) => void;
  onGlobalOptionsChange: (partial: Record<string, unknown>) => void;
  onApiError: (error: unknown, fallback: string) => void;
}) {
  const { __ } = useI18n();
  return (
    <div className="flex flex-col" data-testid="studio-panel-identity">
      <div className="space-y-4 p-4">
        {!generalDraft ? (
          <p className="text-xs text-zinc-500">{__("Loading website settings…")}</p>
        ) : (
          <>
            {siteLogoFields.length > 0 && globalOptionsSnapshot && (
              <div className="border-b border-zinc-200 pb-4">
                <UnifiedFieldForm
                  fields={siteLogoFields}
                  context="options"
                  layoutMode="sidebar"
                  values={globalOptionsDraft ?? globalOptionsSnapshot.values ?? {}}
                  savedValues={globalOptionsSnapshot.values}
                  onChange={partial => onGlobalOptionsChange(partial)}
                  viewport={viewport}
                  siteTimezone={generalDraft.timezone}
                  csrfToken={csrfToken}
                  onApiError={onApiError}
                  disabled={disabled}
                />
              </div>
            )}

            <label className="block space-y-1 text-xs font-medium text-zinc-700" htmlFor="studio-site-title">
              <span>{__("Website title")}</span>
              <input
                id="studio-site-title"
                type="text"
                maxLength={120}
                disabled={disabled}
                className={INPUT_CLASS}
                value={generalDraft.site_title}
                onChange={e => onGeneralChange({ ...generalDraft, site_title: e.target.value })}
              />
            </label>

            <label className="block space-y-1 text-xs font-medium text-zinc-700" htmlFor="studio-site-tagline">
              <span>{__("Tagline (short description)")}</span>
              <textarea
                id="studio-site-tagline"
                rows={3}
                maxLength={300}
                disabled={disabled}
                className="w-full rounded-md border border-zinc-300 bg-white px-2.5 py-2 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                value={generalDraft.tagline}
                onChange={e => onGeneralChange({ ...generalDraft, tagline: e.target.value })}
              />
            </label>

            <p className="text-xs text-zinc-500">
              {__("Changes appear in the live preview on the right and are saved only when you select Save changes.")}
            </p>
          </>
        )}
      </div>
    </div>
  );
}

export function StudioContactSocialPanel({
  contactSection,
  contactSocialFields,
  globalOptionsSnapshot,
  globalOptionsDraft,
  optionsState,
  onOptionsRouteChange,
  onNavigateHash,
  localeState,
  previewLocale,
  activeThemeId,
  siteTimezone,
  csrfToken,
  viewport,
  disabled,
  appearanceOptionsPages,
  hasDesignTokenColors,
  onGlobalOptionsChange,
  onApiError,
}: {
  contactSection?: string;
  contactSocialFields: FieldSpec[];
  globalOptionsSnapshot: GlobalSiteOptionsSnapshot | null;
  globalOptionsDraft: Record<string, unknown> | null;
  optionsState: StudioOptionsState;
  onOptionsRouteChange: (next: StudioOptionsScope) => void;
  onNavigateHash: (hash: string) => void;
  localeState?: AdminLocaleState;
  previewLocale?: string;
  activeThemeId: string | null;
  siteTimezone?: string;
  csrfToken: string | null;
  viewport: BuilderViewport;
  disabled: boolean;
  appearanceOptionsPages: OptionsPageMenuItem[];
  hasDesignTokenColors: boolean;
  onGlobalOptionsChange: (partial: Record<string, unknown>) => void;
  onApiError: (error: unknown, fallback: string) => void;
}) {
  const { __ } = useI18n();
  const contactSections = partitionFieldSections(contactSocialFields, __("Contact & social"));
  const contactExtraGroups = optionsState.snapshotsByRef['site_global']?.groups ?? [];

  if (!contactSection) {
    return (
      <div className="flex h-full flex-col overflow-y-auto bg-zinc-50 pb-6" data-testid="studio-panel-contact-social">
        {!globalOptionsSnapshot ? (
          <p className="px-4 py-4 text-xs text-zinc-500">{__("Loading global site options…")}</p>
        ) : (
          <StudioGroupSection>
            {contactSections.map(sec => {
              const isDirty = sec.fields.some(
                f => !isUiOnlyFieldType(f.type) && JSON.stringify(globalOptionsDraft?.[f.key]) !== JSON.stringify(globalOptionsSnapshot.values[f.key]),
              );
              return (
                <StudioFlatMenuRow
                  key={sec.key}
                  title={metadataLabel(sec, 'label', sec.label)}
                  dirty={isDirty}
                  testId={`studio-contact-section-${sec.key}`}
                  onClick={() => onNavigateHash(`#/studio/contact-social/${encodeURIComponent(sec.key)}`)}
                />
              );
            })}
            {contactExtraGroups.map(grp => (
              <StudioFlatMenuRow
                key={grp.group_id}
                title={metadataLabel(grp, 'title', grp.title)}
                dirty={optionsState.isOptionsGroupDirty('site_global', grp.group_id)}
                testId={`studio-contact-group-${grp.group_id}`}
                onClick={() => onNavigateHash(`#/studio/contact-social/${encodeURIComponent(`group:${grp.group_id}`)}`)}
              />
            ))}
          </StudioGroupSection>
        )}
      </div>
    );
  }

  if (contactSection.startsWith('group:')) {
    return (
      <StudioOptionsPanel
        optionsRoute={{ kind: 'global', section: contactSection }}
        onOptionsRouteChange={onOptionsRouteChange}
        onNavigateHash={onNavigateHash}
        localeState={localeState}
        previewLocale={previewLocale}
        activeThemeId={activeThemeId}
        siteTimezone={siteTimezone}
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

  const activeSection = contactSections.find(s => s.key === contactSection);
  if (!globalOptionsSnapshot) {
    return <div className="p-4 text-xs text-zinc-500">{__("Loading global site options…")}</div>;
  }
  if (!activeSection) {
    return <div className="p-4"><AdminAlert tone="warning">{__("Options section was not found.")}</AdminAlert></div>;
  }

  return (
    <div className="flex h-full flex-col overflow-y-auto p-4" data-testid={`studio-panel-contact-${activeSection.key}`}>
      <UnifiedFieldForm
        fields={activeSection.fields}
        context="options"
        layoutMode="sidebar"
        values={globalOptionsDraft ?? globalOptionsSnapshot.values ?? {}}
        savedValues={globalOptionsSnapshot.values}
        onChange={partial => onGlobalOptionsChange(partial)}
        viewport={viewport}
        siteTimezone={siteTimezone}
        csrfToken={csrfToken}
        onApiError={onApiError}
        disabled={disabled}
      />
    </div>
  );
}
