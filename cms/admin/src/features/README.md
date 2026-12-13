# Admin Feature Modules (`cms/admin/src/features/`)

## Overview

Domain feature panels and workspaces of the OpenDash React Admin (`cms/admin/`), mounted inside [AdminShell](../shell/README.md) and backed by [the HTTP API client](../api/README.md), [shared UI components](../components/README.md), and [i18n](../i18n/README.md). Designed per [Admin Navigation & Edit Screen](../../../../docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) and [Core Foundation](../../../../docs/contracts/CORE_FOUNDATION.md).

## TinyMCE entry editing

The shared [TinyMCE control](../fields/controls/TinyMceEditor.tsx) loads its code,
skins and plugins from the embedded Admin. Studio richtext uses an HTML textarea
and an Apply/Cancel modal. [MixedBodyEditor](editor/MixedBodyEditor.tsx) keeps
Builder comment data in a canonical sidecar: [codec](editor/mixedBodyCodec.ts),
[projection/extraction](editor/mixedBodyProjection.ts), and
[HTML preparation](editor/mixedBodyHtml.ts). TinyMCE edits text slots; protected
layout, IDs and references are reconstructed from the original source, never from
rendered HTML. Readable media paths are resolved through authenticated metadata
before canonical image serialization. Save/navigation synchronously flushes edits;
external source replacements and unresolved media fence stale work. Pending slot
recovery stays in the RAM-only EditorDraftStore and follows discard/quarantine
and session reset; no browser storage is used.

Common Studio Mode 2 hydration prepares Text nodes from matching-version raw entry
body, including direct links and reloads. Existing Builder default-prop elision is
allowed semantic normalization; structural preservation is otherwise strict.
[Design and acceptance plan](../../../../docs/designs/tinymce-editor.md).

## Interface

Active `features/*` subdirectories (`24` directories on disk; no per-subdirectory `README.md` files):

- `contact/`: `[ContactPanel.tsx:ContactPanel]` (form builder with `useAdminConfirm` dirty-switch guard, `useShellDirtyScope` discard, `409`/`412` rebase, and decoupled unread `Inbox` badge), `[ContactFormSheetPanel.tsx:ContactFormSheetPanel]` (Google Sheets sync subpanel), `[ContactFieldRowEditor.tsx:ContactFieldRowEditor]` (label-first field rows + collapsible advanced options), `[ContactInboxPanel.tsx:ContactInboxPanel]` (filterable inbox with in-place auto-read and `AdminEmptyState`), `[ContactMessageDrawer.tsx:ContactMessageDrawer]` (sticky `>= lg` split pane vs `< lg` `ModalDialog`), `[ContactMessageDetails.tsx:ContactMessageDetails]`, and `[SmtpSettingsPanel.tsx:SmtpSettingsPanel]` (SMTP host, TLS, credentials, test email).
- `content/`: `[EntryListPage.tsx:EntryListPage]` (`parseEntryTableHash`, `entryTableHash`, `safePublicPath`), `[EntryListColumns.tsx:EntryListColumnCell]`, `[bulkEntryActions.ts:runSequentialBulk]` (`MAX_BULK_ITEMS`, `captureBulkRows`, `validateBulkSelection`, `buildBulkConfirmationPrompt`, `reconcileBulkResults`), `[QuickEditForm.tsx:QuickEditForm]` (`formatUtcToSiteLocal`), `[ContentTypeSchemaSettings.tsx:ContentTypeSchemaSettings]`, `[ContentTypeForm.tsx:ContentTypeForm]` (`ContentTypeCreationDraft`, `blankContentTypeCreationDraft`, `isContentTypeCreationDraftDirty`), `[EditorLayoutConfigurator.tsx:EditorLayoutConfigurator]`, `[UnifiedFieldForm.tsx:UnifiedFieldForm]`, and wire types in `types.ts` (`[types.ts:ContentEntryRecord]`, `[types.ts:EntryTableResult]`, `[types.ts:MetadataPatch]`, `[types.ts:EffectiveEditorConfigProjection]`).
- `field-groups/`: `[FieldGroupsWorkspace.tsx:FieldGroupsWorkspace]`, `[FieldGroupsListPage.tsx:FieldGroupsListPage]`, `[FieldGroupEditorPage.tsx:FieldGroupEditorPage]`, `[FieldSpecEditorCard.tsx:FieldSpecEditorCard]`, `[FieldConditionalLogicEditor.tsx:FieldConditionalLogicEditor]`, `[LocationRulesBuilder.tsx:LocationRulesBuilder]`, `[fieldBuilderHelpers.ts:createBlankFieldSpec]`, and `[locationRulesEvaluator.ts:evaluateLocationRules]`.
- `dashboard/`: `[DashboardPage.tsx:DashboardPage]` (Style A header, non-flicker `aria-busy` refresh, promoted admin counters), `[DashboardWidgets.tsx:DashboardWidgets]` (role-gated `Open Studio` & consolidated CPT overview), `[DashboardRecentEntriesCard.tsx:DashboardRecentEntriesCard]` (`recent_entries`), `[DashboardQuickDraftCard.tsx:DashboardQuickDraftCard]` (inline `createEntryComposite` drafts), `[DashboardActivityCard.tsx:DashboardActivityCard]`, and `[DashboardWidgetsSection.tsx:DashboardWidgetsSection]`.
- `editor/`: `[SingleEditWorkspace.tsx:SingleEditWorkspace]` (unified list/new/edit workspace for `post`, `page`, and custom content types), `[EditorDraftStore.ts:EditorDraftStore]` / `[EditorDraftStore.ts:editorDraftStore]` (`DraftStatus`, `EditorDraftPayload`, `EditorDraftEntry`, `QuickEditDraftEntry`, `diffEditorPayload`, `isQuickEditPatchDirty`), and `[PanelRegionRenderer.tsx:PanelRegionRenderer]` (`header_bar`, `main_top`, `main_primary`, `main_bottom`, `sidebar`).
- `extensions/`: `[AdminContributionRenderer.tsx:AdminColumnCell]` and `[AdminContributionRenderer.tsx:safeAdminProviderLink]` for theme/plugin entry columns and row actions.
- `media/`: `[MediaLibraryPage.tsx:MediaLibraryPage]` coordinates server search/pagination (`aria-busy` non-clearing queries), direct file uploads, `dragDepthRef` dropzone highlights, and Admin-only page-scoped bulk deletion. `[MediaLibraryToolbar.tsx:MediaLibraryToolbar]` combines filters/search/sort and Select all/Delete selected; `[MediaLibraryGrid.tsx:MediaLibraryGrid]` separates bulk-checked tinting from inspected card rings. `[MediaDetailsDrawer.tsx:MediaDetailsDrawer]` opens native modal details (`ModalDialogHeader`) on demand and guards unsaved metadata/operations before close or navigation. `[MediaDetailsPanel.tsx:MediaDetailsPanel]` owns metadata (`dirty`-gated Save, `Discard changes`, `Ctrl/Cmd+S`), localized pin/phase diagnostics, per-file variants and Admin-only Replace/Delete. `[library/bulkSelection.ts]` captures concurrency snapshots and reconciles partial/uncertain deletion results independently of the visible grid. `[MediaVariantsRegenerateCard.tsx:MediaVariantsRegenerateCard]` remains in Tools → Media reconciliation. `[MediaPicker.tsx:MediaPicker]` (`ModalDialog` + light video tiles, double-click apply, gallery order badges, inspectable browse mode), `[library/fileValidation.ts]`, `[library/format.ts]` and `media-library.css` supply shared picking, validation, formatting and layout.
- `operations/`: `[BackupToolsPanel.tsx:BackupToolsPanel]`, `[BackupsPanel.tsx:BackupsPanel]`, `[RestorePanel.tsx:RestorePanel]`, `[ReconcilePanel.tsx:ReconcilePanel]` (encrypted backup creation/download, restore + safe-mode activation, canonical/variant orphan media reconciliation, and responsive variant regeneration controls), `[RedirectsToolsPanel.tsx:RedirectsToolsPanel]`, `[ManualRedirectsPanel.tsx:ManualRedirectsPanel]`, `[RedirectFormModal.tsx:RedirectFormModal]`, `[CsvImportModal.tsx:CsvImportModal]`, `[NotFoundLogPanel.tsx:NotFoundLogPanel]`, and `[redirectsDraftStore.ts:getRedirectsDraft]` / `setRedirectsDraft` / `discardRedirectsDraft` / `clearRedirectsDrafts` (manual 301/302 redirect rules, CSV import/export, and aggregated 404 log).
- `options-pages/`: `[OptionsPagesListPage.tsx:OptionsPagesListPage]` and `[CustomOptionsPageView.tsx:CustomOptionsPageView]` (Custom Options Pages schema CRUD and locale-aware field group values).
- `patterns/`: `[PatternsPage.tsx:PatternsPage]`, `[PatternListTab.tsx:PatternListTab]`, `[ThemePatternsTab.tsx:ThemePatternsTab]`, `[PatternEditorWorkspace.tsx:PatternEditorWorkspace]`, `[PatternContentSection.tsx:PatternContentSection]`, `[PatternEditorSidebar.tsx:PatternEditorSidebar]`, `[PatternPreviewPane.tsx:PatternPreviewPane]`, and `[patternDocumentHelpers.ts:validatePatternBuilderJson]` (unified 3-tab Patterns Hub for My/Theme/Cloud patterns and 2-column Style A inline Pattern editor with live preview, duplicate, Cloud ZIP export, and conflict-aware delete).
- `plugins/`: `[PluginsPanel.tsx:PluginsPanel]`, `[useAdminPlugins.ts:useAdminPlugins]`, `[DeclarativePluginUi.tsx:DeclarativePluginUi]`, `[PluginLifecycleConfirmation.tsx:PluginLifecycleConfirmation]` (core-owned host confirmation UI for plugin purge/public-restore), and `[declarativeSchema.ts:validateDeclarativeSchemaV1]` (`UI_SCHEMA_VERSION`, `MAX_UI_SCREENS`, `MAX_UI_DEPTH`, `MAX_UI_NODES`, `MAX_UI_PAGE_SIZE`, `buildDraftKey`, `InMemoryDraftStore`) for plugin ZIP install, enable/disable, settings, WASM run, and declarative UI.
- `seo/`: `[SeoPanel.tsx:SeoPanel]` (locale-aware homepage SEO controls; per-entry route & SEO fields are edited atomically inside `SingleEditWorkspace.tsx`).
- `settings/`: `[ApiMcpSettingsPage.tsx:ApiMcpSettingsPage]`, `[ApiTokensPanel.tsx:ApiTokensPanel]`, `[ApiTokenConnectBox.tsx:ApiTokenConnectBox]`, `[OAuthAppsPanel.tsx:OAuthAppsPanel]`, `[ApiAuditLogPanel.tsx:ApiAuditLogPanel]`, `[MultilingualSettingsPage.tsx:MultilingualSettingsPage]`, `[PermalinkSettingsPage.tsx:PermalinkSettingsPage]` (`discardPermalinkDraft`, `clearPermalinkDrafts`), and `[ReadingSettingsPanel.tsx:ReadingSettingsPanel]` (`discardReadingDraft`, `clearReadingDrafts`).
- `shared/`: `[OwnerOptionsForm.tsx:OwnerOptionsForm]`, `[OwnerOptionsForm.tsx:OwnerKind]`, `[OwnerOptionsForm.tsx:OwnerOptionsFormProps]`, `[OwnerOptionsForm.tsx:sameOwnerOptionValues]`, `[OwnerOptionsForm.tsx:isSecretConfiguredValue]`, `[OwnerOptionsForm.tsx:isClearSecretMarker]`, `[OwnerOptionsForm.tsx:normalizeOwnerValuesForFields]`, and `[OwnerOptionsForm.tsx:buildOwnerOptionsSubmitPayload]` shared between theme and plugin option screens.
- `system/`: `[GeneralSettingsPanel.tsx:GeneralSettingsPanel]` (`site_title`, `tagline`, `timezone`, `cms_locale`, public origin/indexing) and `[SystemStatus.tsx:SystemStatus]`.
- `taxonomy/`: `[TaxonomyDefinitionsPage.tsx:TaxonomyDefinitionsPage]`, `[TaxonomyPage.tsx:TaxonomyPage]`, `[TermEditPage.tsx:TermEditPage]`, `[TermPicker.tsx:TermPicker]`, and `[TermPicker.tsx:TermFilters]`.
- `themes/`: `[ThemesPanel.tsx:ThemesPanel]` and `[ThemeTemplateOverridesTab.tsx:ThemeTemplateOverridesTab]` (Theme v1 ZIP install, revision activation, template override inspection/reset, selective sample-data dry-run/execute; theme options editing lives in [OpenDash Studio](../studio/README.md)).
- `users/`: `[UsersPanel.tsx:UsersPanel]` and `[UserProfilePanel.tsx:UserProfilePanel]`.

## Invariants

- **API & Component Discipline:** Feature modules never issue raw `fetch` calls; every network operation goes through `../api/` and reuses `../components/` and `../i18n/`.
- **In-Memory Draft Quarantine:** Unsaved drafts live exclusively in JavaScript memory (`Map`) across `[EditorDraftStore.ts:EditorDraftStore]`, `[PermalinkSettingsPage.tsx:PermalinkSettingsPage]`, `[ReadingSettingsPanel.tsx:ReadingSettingsPanel]`, `[TaxonomyDefinitionsPage.tsx:TaxonomyDefinitionsPage]`, `[ContentTypeSchemaSettings.tsx:ContentTypeSchemaSettings]` (`taxonomyDraftMemory`, `settingsDraftMemory`, `createCptDraftMemory`), `[TermEditPage.tsx:TermEditPage]` (`termDrafts`), `[redirectsDraftStore.ts:getRedirectsDraft]` (`setRedirectsDraft` / `discardRedirectsDraft` / `clearRedirectsDrafts`, all scoped by site/actor context), and `[DeclarativePluginUi.tsx:DeclarativePluginUi]` (keyed by `(plugin_id, screen_id, form_id, objectId ?? 'new', schema_version)` via `[declarativeSchema.ts:buildDraftKey]`), surviving transient `401` re-authentication and `412` CAS conflicts without touching `localStorage` or `sessionStorage`.
- **Safe Extension Rendering:** `[AdminContributionRenderer.tsx:safeAdminProviderLink]` restricts extension links to same-origin root-relative paths; `[declarativeSchema.ts:validateDeclarativeSchemaV1]` enforces `UI_SCHEMA_VERSION = 1`, depth `<= 8`, nodes `<= 200`, screens `<= 20`, and rejects `<`, `>`, or `javascript:` strings.
- **Publication & Media Preflight:** `[SingleEditWorkspace.tsx:SingleEditWorkspace]` respects `immediate` vs `draft_publish` publication policies via `[../api/content.ts:effectiveContentTypeSettings]`; `[library/fileValidation.ts:validateImageUpload]` (`8 MiB`, `6000 px`, `20M` pixels) and `[library/fileValidation.ts:validateVideoUpload]` (`100 MiB` MP4) pre-validate before upload while Rust remains authoritative.
- **Style A v1.1 Flat-First Inside `.od-admin-card`:** Routes wrapped in `.od-admin-card` lay out forms, KPI strips, and lists flat using spacing, `divide-y`, and hairline `border-t` (`[../components/AdminPrimitives.tsx:AdminSubPanel]`), avoiding nested `rounded-xl border` boxes outside the explicit `ALLOWED_FLAT_UI_BOX_FILES` allowlist enforced by `check_admin_style_a.py`.

## Side Effects

- Invokes authenticated Admin HTTP endpoints via `../api/` to mutate entries, schemas, field groups, taxonomies, media, themes, plugins, settings, users, contact forms, and backup/reconcile jobs.
- Registers `AbortController` cleanup, `URL` hash navigation callbacks (`onNavigateHash`), dirty-leave flags (`onDirtyChange`), and modal UI overlays (`MediaPicker` ARIA dialog, inline native `<dialog>` in `SingleEditWorkspace.tsx`, and local `ConfirmDialog` in `MultilingualSettingsPage.tsx`).

## Verification

- TypeScript check & Vite build (`cms/admin/package.json`):
  ```powershell
  npm --prefix cms/admin run typecheck
  npm --prefix cms/admin run build
  ```
- Standards & i18n checks (`cms/scripts/`):
  ```powershell
  python cms/scripts/check-standards.py
  node cms/scripts/check-i18n.mjs
  ```
