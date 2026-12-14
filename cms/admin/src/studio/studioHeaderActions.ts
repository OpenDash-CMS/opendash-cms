import * as api from '../api/index.ts';
import * as builderApi from '../api/builder.ts';
import type { ThemeDesignTokens } from '../api/designTokens.ts';
import { getStudioTargets, type StudioTargetItem, type StudioTemplateDocument } from '../api/studio.ts';
import type { ThemeOptionsSnapshot } from '../api/themes.ts';
import type { BuilderDocument } from '../builder/document.ts';
import { __ } from '../i18n/index.tsx';
import type { StudioOptionsScope, StudioPanelId, StudioSubRoute } from '../shell/studioRouter.ts';
import type { StudioHeaderMenuItem } from './StudioSidebarHeader.tsx';

export function buildStudioHeaderExtraMenuItems(input: {
  isMode2: boolean;
  panel: StudioPanelId;
  subRoute?: StudioSubRoute;
  optionsRoute: StudioOptionsScope;
  designTokens: {
    hasAnyOverrides: boolean;
    effectiveDraft: ThemeDesignTokens;
    themeFileWritable: boolean;
    resetAllOverrides: () => void;
    resetCommerceOverrides: () => void;
    applyToThemeJson: () => Promise<void>;
  };
  themeSnapshot: ThemeOptionsSnapshot | null;
  themeDraft: Record<string, unknown> | null;
  updateThemeDraft: (next: Record<string, unknown>) => void;
  confirmAction: (message: string) => Promise<boolean>;
  setStatus: (msg: string, failed?: boolean) => void;
  onApiError: (err: unknown, fallback: string) => void;
}): StudioHeaderMenuItem[] {
  const {
    isMode2,
    panel,
    subRoute,
    optionsRoute,
    designTokens,
    themeSnapshot,
    themeDraft,
    updateThemeDraft,
    confirmAction,
    setStatus,
    onApiError,
  } = input;
  const items: StudioHeaderMenuItem[] = [];
  if (isMode2) return items;

  if (panel === 'styles' || (panel === 'commerce' && subRoute?.commerceSection === 'styles')) {
    items.push({
      key: 'copy-tokens',
      label: __('Copy tokens JSON'),
      testId: 'studio-copy-tokens-btn',
      onSelect: () => {
        void navigator.clipboard?.writeText(JSON.stringify({ design_tokens: designTokens.effectiveDraft }, null, 2))
          .then(() => setStatus(__('Copied design tokens JSON.')));
      },
    });
    if (designTokens.themeFileWritable) {
      items.push({
        key: 'apply-theme-json',
        label: __('Apply to theme.json'),
        testId: 'studio-apply-theme-json-btn',
        onSelect: () => {
          void (async () => {
            if (!(await confirmAction(__('Write current Customize Studio design tokens to theme.json on disk and clear separate overrides?')))) {
              return;
            }
            try {
              await designTokens.applyToThemeJson();
              setStatus(__('Applied design tokens to active theme.json.'));
            } catch (err) {
              onApiError(err, __('Could not apply design tokens to theme.json.'));
            }
          })();
        },
      });
    }
    items.push({
      key: 'reset-design-tokens',
      label: __('Restore theme defaults'),
      disabled: !designTokens.hasAnyOverrides,
      danger: true,
      testId: 'studio-design-tokens-reset-btn',
      onSelect: () => {
        if (panel === 'commerce') designTokens.resetCommerceOverrides();
        else designTokens.resetAllOverrides();
      },
    });
  } else if (panel === 'options' && optionsRoute.kind === 'theme' && themeSnapshot) {
    items.push({
      key: 'reset-theme-options',
      label: __('Restore theme defaults'),
      danger: true,
      testId: 'studio-theme-options-reset-btn',
      onSelect: () => {
        const defaults: Record<string, unknown> = { ...(themeDraft ?? themeSnapshot.values) };
        for (const spec of themeSnapshot.fields) {
          defaults[spec.key] = spec.default ?? null;
        }
        updateThemeDraft(defaults);
      },
    });
  }

  return items;
}

export async function resetStudioTemplateOverrideAction(input: {
  selectedTarget: StudioTargetItem;
  snapshot: StudioTemplateDocument;
  templateSavedVersion: number;
  csrfToken: string;
  confirmAction: (message: string) => Promise<boolean>;
  setSaving: (v: boolean) => void;
  savingRef: { current: boolean };
  setTargets: (items: StudioTargetItem[]) => void;
  setPreviewHtml: (html: string) => void;
  reloadTemplate: () => void;
  clearClipboard: () => void;
  onSavedSettingsOrTheme?: () => void;
  setStatus: (msg: string, failed?: boolean) => void;
  setConflict: (v: boolean) => void;
  onApiError: (err: unknown, fallback: string) => void;
}): Promise<void> {
  const {
    selectedTarget,
    snapshot,
    templateSavedVersion,
    csrfToken,
    confirmAction,
    setSaving,
    savingRef,
    setTargets,
    setPreviewHtml,
    reloadTemplate,
    clearClipboard,
    onSavedSettingsOrTheme,
    setStatus,
    setConflict,
    onApiError,
  } = input;
  if (!snapshot.override_id || !templateSavedVersion) return;
  if (!(await confirmAction(__("Reset template \"{{label}}\" to the theme/core default?", { label: selectedTarget.label })))) {
    return;
  }
  savingRef.current = true;
  setSaving(true);
  try {
    const res = await builderApi.resetTemplateOverride(
      snapshot.override_id,
      templateSavedVersion,
      csrfToken,
      snapshot.source_token,
    );
    const freshTargets = await getStudioTargets();
    setTargets(freshTargets.items);
    setPreviewHtml('');
    reloadTemplate();
    clearClipboard();
    onSavedSettingsOrTheme?.();
    setStatus(__("Template reset. Current source: {{label}}", { label: res.next_effective_source.label }));
  } catch (cause) {
    if (cause instanceof api.ApiClientError && cause.status === 412) setConflict(true);
    onApiError(cause, __("Cannot reset template override."));
  } finally {
    savingRef.current = false;
    setSaving(false);
  }
}

export async function saveStudioEditingPolicyAction(input: {
  next: BuilderDocument;
  isMode2: boolean;
  entryTypeKey: string;
  entryId: number | null;
  entryVersion: number | null;
  csrfToken: string;
  templateCandidateToken: string | undefined;
  savingRef: { current: boolean };
  loadSeqRef: { current: number };
  setSaving: (v: boolean) => void;
  setEntryVersion: (v: number) => void;
  setEntryDoc: (doc: BuilderDocument) => void;
  setEntrySavedDoc: (doc: BuilderDocument) => void;
  setEntryLink: (saved: builderApi.EntryBuilderOpen, seq: number) => void;
  saveTemplatePolicy: (csrf: string, token: string | undefined, next: BuilderDocument) => Promise<unknown>;
  resetHistory: () => void;
  setStatus: (msg: string, failed?: boolean) => void;
  setConflict: (v: boolean) => void;
}): Promise<void> {
  if (input.savingRef.current) return;
  const seq = input.loadSeqRef.current;
  input.savingRef.current = true;
  input.setSaving(true);
  try {
    if (input.isMode2) {
      if (!input.entryTypeKey || !input.entryId || input.entryVersion === null) return;
      const saved = await builderApi.saveEntryBuilder(
        input.entryTypeKey,
        input.entryId,
        input.next,
        input.entryVersion,
        input.csrfToken,
        true,
      );
      if (seq !== input.loadSeqRef.current) return;
      input.setEntryVersion(saved.version);
      input.setEntryDoc(saved.document ?? input.next);
      input.setEntrySavedDoc(saved.document ?? input.next);
      input.setEntryLink(saved, seq);
    } else {
      await input.saveTemplatePolicy(input.csrfToken, input.templateCandidateToken, input.next);
    }
    if (seq === input.loadSeqRef.current) {
      input.resetHistory();
      input.setStatus(__("Editing policy saved."));
    }
  } catch (error) {
    if (seq !== input.loadSeqRef.current) return;
    if (error instanceof api.ApiClientError && error.status === 412) input.setConflict(true);
    input.setStatus(__("Could not save the editing policy. Check the current version and permissions."), true);
  } finally {
    input.savingRef.current = false;
    input.setSaving(false);
  }
}
