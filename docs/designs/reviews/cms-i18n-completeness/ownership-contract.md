# Exact ownership and provenance contract

Companion to [CMS i18n spec](../../cms-i18n-completeness.md). All paths below are repository-relative. Raw schemas remain unchanged. New optional display members are view-only; they do not enter drafts or mutation payloads.

## Wire producer and consumer matrix

| Resource / existing route or handler | Raw shape and additive placement | Trusted source | Exact producer / consumer ownership |
|---|---|---|---|
| `/api/admin/content-types`, create/update responses | Array of ContentTypeApiItem → sidecar per item; mutation response item owns its own map | Core raw descriptor reference or validated provider descriptor; User literal | `cms/crates/opendash-server/src/routes/content.rs`; `cms/crates/opendash-server/src/storage/content/type_catalog.rs`, `cms/crates/opendash-server/src/storage/content/builtins/contenttypeapiitem.rs`; `cms/admin/src/api/content.ts`, `cms/admin/src/features/content/ContentTypeForm.tsx`, `cms/admin/src/features/content/ContentTypeGeneralPanel.tsx`, `cms/admin/src/shell/AdminShellMenu.tsx` |
| `/api/admin/content-types/{type_key}/effective-editor-config` | EffectiveEditorConfig object gains sidecar; pointers relative to this object | PanelDefinition owner + synthesized Core identity; attached group owner and loaded manifest | `cms/crates/opendash-server/src/routes/content.rs`; `cms/crates/opendash-server/src/storage/content/taxonomy_and_editor.rs`; `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`, `cms/admin/src/fields/UnifiedFieldForm.tsx`, `cms/admin/src/fields/controls/BasicControls.tsx`, `cms/admin/src/fields/controls/ChoiceControls.tsx`, `cms/admin/src/fields/controls/StructureControls.tsx`, `cms/admin/src/fields/controls/LayoutPrimitives.tsx` |
| `/api/admin/content-field-groups` and group mutation responses | Array → sidecar per FieldGroupRecord; object → sidecar on object; raw editing fields preserved | FieldGroupRecord owner; User never translated | `cms/crates/opendash-server/src/routes/content.rs`; `cms/crates/opendash-server/src/storage/content/field_groups.rs`; `cms/admin/src/features/field-groups/FieldGroupsListPage.tsx`, `cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx`, `cms/admin/src/features/field-groups/FieldGroupsWorkspace.tsx`, `cms/admin/src/api/content.ts` |
| Taxonomy definitions and definition/term effective-editor-config routes | Existing array/object envelope preserved; sidecars per definition or effective config | Owned taxonomy + field-group references, role-filtered | `cms/crates/opendash-server/src/routes/taxonomy/definitions.rs`, `cms/crates/opendash-server/src/routes/taxonomy/terms.rs`; `cms/crates/opendash-server/src/storage/content/taxonomy_and_editor.rs`; `cms/admin/src/api/taxonomy.ts`, `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx`, `cms/admin/src/features/taxonomy/TermMetaFieldGroups.tsx` |
| `/api/admin/options-pages`, values/schema view | Existing list/object/values keys preserved; sidecar at object containing fields | Options-page/group owner; values excluded | `cms/crates/opendash-server/src/routes/options_pages.rs`; `cms/crates/opendash-server/src/storage/options_pages/mod.rs`; `cms/admin/src/api/optionsPages.ts`, `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx`, `cms/admin/src/features/options-pages/CustomOptionsPageView.tsx`, `cms/admin/src/features/options-pages/OptionsPageFormCard.tsx` |
| `/api/admin/builder/blocks` | `{items:[BlockCatalogItemDto]}` stays; sidecar per item, e.g. `/schema/title` | RegisteredBlockDef from read loader; owner + validated installed manifest; baseline reference for six old blocks | `cms/crates/opendash-server/src/routes/builder.rs`; `cms/crates/opendash-server/src/storage/page/read.rs`, `cms/crates/opendash-server/src/storage/page/types.rs`; `cms/admin/src/api/builder.ts`, `cms/admin/src/studio/StudioBlockCatalog.tsx`, `cms/admin/src/studio/StudioBlockTree.tsx`, `cms/admin/src/builder/BuilderInspector.tsx`, `cms/admin/src/builder/StudioFieldControls/shared.tsx`, `cms/admin/src/fields/UnifiedFieldForm.tsx` |
| Theme options and active Theme Functions settings GET/PUT | Existing settings snapshot object gains sidecar; values untouched | Installed theme manifest/options schema; active functions manifest | `cms/crates/opendash-server/src/routes/settings.rs`, `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs`, `cms/crates/opendash-server/src/routes/themes/types.rs`; `cms/crates/opendash-server/src/storage/settings/theme_options/schema.rs`, `cms/crates/opendash-server/src/storage/settings/extension_settings/read.rs`; `cms/admin/src/api/settings.ts`, `cms/admin/src/features/themes/ThemeOptionsForm.tsx`, `cms/admin/src/features/themes/ThemesPanel.tsx` |
| Plugin settings and `/api/admin/plugins/{id}/ui-schema` | Existing snapshot/DeclarativeUiSchema object gains sidecar; screen array unchanged | PluginManager validated manifest; package owner/domain; plugin-produced dynamic data opaque | `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs`, `cms/crates/opendash-server/src/routes/plugin/types.rs`; `cms/crates/opendash-server/src/storage/settings/extension_settings/read.rs`; `cms/admin/src/api/plugins.ts`, `cms/admin/src/features/plugins/PluginsPanel.tsx`, `cms/admin/src/features/plugins/DeclarativePluginUi.tsx`, `cms/admin/src/features/plugins/PluginUiControls.tsx`, `cms/admin/src/features/plugins/declarativeSchema.ts` |
| Effective list config, provider entry actions, dashboard widgets | Keep existing config/list wrapper; sidecar on each metadata-bearing item/config | Loaded admin_extensions descriptor owner and current manifest; user/widget data opaque | `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/is_builtin.rs`, `cms/crates/opendash-server/src/routes/entries/provider_action.rs`, `cms/crates/opendash-server/src/routes/dashboard.rs`; `cms/crates/opendash-server/src/storage/admin_extensions.rs`; `cms/admin/src/api/content.ts`, `cms/admin/src/api/dashboard.ts`, `cms/admin/src/features/extensions/AdminContributionRenderer.tsx`, `cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx`, `cms/admin/src/features/dashboard/DashboardWidgets.tsx` |
| Operation job detail/create/cancel; backup listing; search status | Each OperationJob view gains error_message_display/display_locale; backup `{jobs:[...]}` and search `{last_job:...}` retain shape, null last_job stays null | Core-created OperationKind + known error_code; raw messages unchanged | `cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs`, `cms/crates/opendash-server/src/routes/operations/restore_create.rs`, `cms/crates/opendash-server/src/routes/operations/backup.rs`, `cms/crates/opendash-server/src/routes/operations/types.rs`, `cms/crates/opendash-server/src/routes/operations/mod.rs`; `cms/crates/opendash-server/src/routes/search.rs`; `cms/crates/opendash-server/src/storage/operations.rs`; new `cms/crates/opendash-server/src/routes/operations/job_i18n.rs`; `cms/admin/src/api/operations.ts`, `cms/admin/src/api/operations.ts`, `cms/admin/src/features/operations/RestoreJobResult.tsx`, `cms/admin/src/features/operations/SearchIndexToolsPanel.tsx`, `cms/admin/src/features/operations/BackupToolsPanel.tsx` |

Prefix abbreviations in a row resolve from the nearest explicitly named owning directory, not the shell cwd. The machine-readable coverage-source manifest expands each existing file to a complete path. Implement `ViewWithI18n<T>` as a server-only serde-flatten wrapper for object DTOs, and map array elements to wrappers without modifying the Core domain struct. Admin interface additions remain optional. Typed mutation payload builders continue selecting raw schema fields explicitly.

## Reference sources and matching

- New immutable reference fixture paths: `cms/crates/opendash-server/src/l10n/references/core-descriptors-baseline.json` and `cms/crates/opendash-server/src/l10n/references/starter-1.2.0-blocks.json`. A new reference index `cms/crates/opendash-server/src/l10n/references/reference-index.json` contains `{id, scope, owner_kind, owner_id, package_version, resource_kind, resource_id, raw_reference, english_metadata}` entries (JSON values, no executable templates). These paths are owned by S01/S04 and embedded in the binary; they are not runtime files or a DB registry.
- Core fixture: derive post/page references at baseline b956d3ac8 by replaying the complete ordered migration chain through0072 on an isolated empty test database using the existing migration/bootstrap path, then loading each Core descriptor through the current storage loader and serializing the resulting ContentTypeDefinition. Historical source0008 is input evidence only, never copied as the final fixture:0061 removes legacy fields and backfills settings; subsequent baseline migrations/bootstrap must also apply. Add current builtin_definition(key) variants from `cms/crates/opendash-server/src/storage/content/builtins/contenttypeapiitem.rs` serialized through that same type. No migration/bootstrap code is changed. Version each fixture by source commit + migration head0072 + serialized type + resource ID; baseline fixtures do not silently regenerate from candidate source. An unrecognized historical path stays ambiguous until its positive reference is separately reviewed. Required fixture test: untouched migrated Vietnamese post/page matches the embedded reference; changing one label or setting fails. Match owner=Core and complete `ContentTypeDefinition` JSON equality. Status, entry_count, version and schema_token are wrappers outside this comparison. All descriptor keys, settings, labels and descriptions participate; no whitespace/Unicode trimming or per-label equality shortcuts.
- Starter fixture: full `BlockSchema` JSON for precisely feature-list, icon-box, logo-strip, quote-box, stats-bar and testimonial from embedded opendash-starter1.2.0 at b956d3ac8. Require Theme owner `opendash-starter`, installed manifest version1.2.0 and matching block ID. Compare complete parsed schema including defaults, presets, fields and child constraints. Structural equality ignores only object member order. A label, default, field order or setting edit fails the reference match. Reference English replacements list explicit metadata JSON Pointers only; no regex replacement and no default/props/template translation.
- Do not infer complete package equality from a block digest: the validated current installed manifest binds domain/version; full schema equality binds this resource. `revision_digest` can detect refresh but is not proof of an unmodified whole package. Cache key includes owner/resource reference ID, current full-schema digest, UI locale and catalog epoch; equality confirms eligibility before a new cache entry.
- No runtime migration/provenance writes. Unknown Core variants, modified old schemas and missing/removed manifests stay literal with a recorded ambiguity. An owner may deliberately have re-entered a default-looking label; exact reference matching does not prove intent, and that residual display-only ambiguity is accepted in this proposed design. No raw value is lost.
- Inactive provider domains are not promised from a retained catalog that does not exist. Use a valid still-installed manifest via `storage/package_installations` metadata/current plugin manager snapshot. Existing CatalogRegistry precedence/availability determines translation; if unavailable, use trusted English reference or literal fallback. Provider lifecycle changes must invalidate both reference bindings and rendered sidecars through current epoch/reload paths. No catalog file is parsed once per metadata leaf.

## Error provenance construction boundaries

New `cms/crates/opendash-server/src/l10n/error_policy.rs` owns internal policy types and `core_json_error`/`opaque_error_response` helpers; `cms/crates/opendash-server/src/l10n/mod.rs` exports them crate-internally. `cms/crates/opendash-server/src/error.rs` stamps CoreText only for normal host ApiError conversion. `cms/crates/opendash-server/src/i18n.rs` reads extensions and never trusts a wire field as provenance. `cms/crates/opendash-server/src/app.rs` marks host-origin/framework generated errors where no ApiError exists. Core JSON builders use explicit host pointers, never recursive discovery.

Required adapter ownership: `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs`, `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs`, `cms/crates/opendash-server/src/routes/entries/provider_action.rs`, `cms/crates/opendash-server/src/routes/extensions/handlers.rs`, `cms/crates/opendash-server/src/routes/entries/crud.rs`, `cms/crates/opendash-server/src/routes/revisions/mod.rs`, `cms/crates/opendash-server/src/hooks/types/dispatch_core.rs`, `cms/crates/opendash-server/src/hooks/types/definitions.rs`, `cms/crates/opendash-server/src/plugin/manager/mod.rs`, `cms/crates/opendash-server/src/plugin/manager/runtime_exec.rs`, `cms/crates/opendash-server/src/plugin/manager/owner_action/actions.rs`, `cms/crates/opendash-server/src/routes/operations/blueprint.rs`. HookVeto conversion distinguishes host-generated validators from guest verdicts with an internal origin enum; this is server-only, not serialized to worker/guest ABI or DB. Guest verdicts, action-return payloads, arbitrary route text/JSON and dynamic field errors are opaque. Host wrappers add CoreJson only for their own wrapper fields. Catch guest errors before ordinary ApiError conversion and return an opaque Response with the same existing status/body/code; do not forward guest strings through `?` as a trusted ApiError.

Default policy is opaque when absent; a registered code or catalog string never upgrades it. Host-generated ApiError still keeps status and body; localization may add its existing error-code header. Existing mixed-envelope error-code selection is preserved separately from text translation, so an opaque guest body cannot acquire a Core identity because its text happens to match. Host-generated confirmation/veto envelope codes retain their existing headers. Update tests for plugin.validation known-phrase collisions at top-level and nested field errors; add plaintext collision and genuine CoreText/CoreJson control cases. Exhausted-pool/prelocalized/HEAD/encoded/oversize/stream-replay behavior is unchanged.

## Additional exact source ownership

S01/S04 adapters may modify `cms/crates/opendash-server/src/l10n/metadata_sources.rs` (new), `cms/crates/opendash-server/src/storage/package_installations/mod.rs`, `cms/crates/opendash-server/src/plugin/manager/mod.rs`, `cms/crates/opendash-server/src/plugin/manager/runtime_exec.rs`, `cms/crates/opendash-server/src/plugin/manager/owner_action/actions.rs`, `cms/crates/opendash-server/src/l10n/registry.rs`, `cms/crates/opendash-server/src/l10n/mod.rs`, and `cms/admin/src/i18n/index.tsx` for snapshot/binding/refresh logic. Actual module declarations stay in existing `cms/crates/opendash-server/src/routes/operations/mod.rs`, server test domain root and `cms/crates/opendash-server/src/l10n/mod.rs`. No code changes outside these files, the spec's main table and the coverage manifest are authorized. New fixture/test files are listed in the main spec or this contract, with no unrestricted source directory globs.

## Transport adapter implementation ownership

The repeated route view adaptation is shared by `cms/crates/opendash-server/src/l10n/metadata_response.rs` (new) and its existing `app.rs` layer registration, after route authentication/role filtering. It preserves each producer row and array/item wire placement above. `i18n.rs::read_bounded_body` is reused with explicit limits and body replay on adaptation failure. This does not authorize localization of other success payloads.

S04 display-only consumers additionally include `cms/admin/src/builder/document/types_and_tree.ts` (system fallback titles, authored node titles stay raw), and new `cms/admin/src/i18n/metadataRefresh.ts` (weakly tracked read projections refreshed through api/client.ts after locale changes). JSX metadata sinks enumerated in the coverage manifest may call metadataLabel; this helper only uses trusted server sidecars and is identity for author text. No label-editing inputs are translated.

S04 finite enums are owned by new `cms/admin/src/i18n/enumLabels.ts`. Example package metadata/catalog repairs include `cms/examples/plugins/rust-seo-plugin/manifest.json`, `languages/rust-seo-plugin.pot`, `languages/rust-seo-plugin-vi.po`, and `cms/examples/themes/sample-theme/languages/sample-theme.pot`, `sample-theme-vi.po`. Bundled PO loading uses the existing package registry path; no guest ABI change.

Integration with newly merged PR672 also owns `cms/admin/src/fields/controls/TinyMceEditor.tsx`, `tinyMceBundle.ts`, new `cms/admin/src/i18n/tinyMceLocale.ts`, `tinyMceMessages.json`, `TINYMCE_TRANSLATIONS.md`, and `cms/admin/public/assets/licenses/tinymce.txt`, `tinymce-notices.txt`. The pinned existing TinyMCE version stays unchanged. A bundled finite message table feeds Core gettext and the supported addI18n/language API; no CDN or language_url. Locale reinitialization must retain pending raw editor HTML and selection in RAM under the existing authority, without Save/Publish. The standard TinyMCE UI recreation does not retain its internal undo history; this is tested/documented separately from draft preservation. Additional Core-generated metadata paths are carried only in internal TrustedMetadataLeaves from `routes/fields.rs` and plugin UI schema generation; `storage/fields/read/list_dynamic_options.rs`, `cms/admin/src/fields/optionsSource.ts`, `smtp.rs` are owned for the corresponding system labels/test-email localization, with no SMTP send during development.

Implementation coverage follow-up: the first-party Starter package audit found four additional header/footer block schemas with Vietnamese metadata plus three repeater button labels omitted by the original six-block census. The same full-schema 1.2.0 reference rule applies to all ten frozen schemas; no label-only match or stored-data rewrite is added. All shipped example package manifests/block metadata and their owning `languages/*.pot`/`*-vi.po` files are literal/catalog coverage owners, preserving authored `sample` branches. Plugin error provenance additionally owns `plugin/manager/types_cache.rs`, `subscriptions/registration.rs`, `owner_action/actions.rs`, `staged_commit.rs`, `subscriptions/lifecycle.rs` and `install_confirm.rs`: a serde-skipped host-origin member is established only by host constructors/runtime variants, never guest codes or text. It does not change Plugin ABI or serialized response shape.

S05 verification ownership additionally includes `cms/crates/opendash-server/src/l10n/completeness_tests.rs`, `cms/admin/scripts/build-i18n-completeness-fixture.mjs`, and existing `cms/admin/scripts/test-mixed-body-editor.mjs` when asserting protected-caption refresh. These are test-only helpers, not product entry points. The fixture mounts the actual production I18nProvider/TinyMCE/MixedBody components to test refresh while dirty without adding a shipped debug hook. Core JSON errors in media, revisions, patterns, blueprint, Builder veto and existing plugin/theme action routes receive explicit host-only JSON Pointer policies; no recursive guest matching is restored. Dev diagnostic HTML uses the resolved public locale and leaves parser snippets/parameters intact.

Core taxonomy defaults use complete typed signatures for migration0039's Category/Tag plus the baseline Core post eligibility bootstrap (through0072): owner, labels, hierarchical/public/settings, rewrite, content_types, version and provider/declaration state all participate. Any customization fails closed. This adds `core_taxonomy_label` and its focused positive/near-match tests; no taxonomy DB update is performed. The pure Admin extraction marker lives in `cms/admin/src/i18n/markers.ts`, re-exported by the existing i18n interface, so static field tables do not load React/HTTP at module initialization. `cms/admin/scripts/test-field-engine.mjs` owns the matching pure-module transpilation. Projection capacity evidence is owned by new `cms/crates/opendash-server/src/l10n/metadata_benchmark_tests.rs`: shipped73 resources plus maximum allowed depth/leaf/choice counts; report in-process timings distinctly from HTTP observations.

Final main synchronization includes PR673 (`02006786a`), which adds first-party `cms/examples/themes/opendashcms-theme/`. Its exact block/manifest metadata and existing gettext calls join the same literal/catalog coverage contract. Only the owning `languages/opendashcms-theme.pot`, `opendashcms-theme-vi.po` and regenerated matching `opendashcms-theme-vi.mo` may change for this coverage follow-up; authored marketing copy, fixtures, defaults and templates stay unchanged. No installation/deployment of the example theme is performed.

The final native acceptance runner additionally owns `cms/scripts/cms_i18n_package_checks.py`: package A/B/A, same-msgid domain isolation, override upload/delete, exact/customized Starter1.2.0 resources and explicit1.2.1 update, all in the runner's disposable root. Existing installed old packs are never augmented implicitly: absent legacy metadata translations use the existing English fallback until an explicit package/language-pack update. Frozen references only correct trusted legacy metadata for display; they do not install1.2.1 or borrow Core translations at runtime.

Package list descriptions complete the stock producer matrix: authenticated `GET /api/admin/themes` and `GET /api/admin/plugins` bind registered ready package DTOs by their server-generated kind/package_id, then use only the loaded validated manifest domain. Unregistered/missing packages stay literal. Package brand names stay literal. The existing `api/themes.ts` read-only CurrentPackage→ThemeRevisionSummary adapter uses `inheritMetadataDisplay` to retain raw values and the source label authority; aliases apply only while the displayed raw leaf still equals its source. This does not admit arbitrary plugin success payloads or any new write endpoint.

Final verification exposed a pre-existing asynchronous sitemap fixture race in `cms/crates/opendash-server/tests/content/publication_create.rs`: the positive-publication assertion read the part before background preparation. Reuse the existing bounded `tests/support/sitemap_ready.rs::ready_part` helper before the unchanged published-URL and private-draft assertions. No sitemap production behavior is modified.

Verification amendment: the isolated i18n runner may insert terminal operation-ledger fixtures into its disposable SQLite database to exercise native job/search display endpoints. These fixtures do not claim execution of a failed restore/search worker and must prove receipt rows remain identical across locale reads.

Performance verification amendment: add test-only `src/l10n/metadata_middleware_benchmark_tests.rs`, registered as a child of metadata_response, with real catalog/state/serialization and warmed/cold source-cache measurements. A cfg(test) thread-local counter in metadata_sources observes successful package-list query calls (each storage list executes exactly one query). No runtime diagnostic endpoint, schema or dependency is added.

Framework provenance closure amendment: native i18n regression found unmarked Axum JSON rejection losing request.invalid_json. Add `src/l10n/host_extractors.rs` and its module registration. Typed HostJson/HostQuery/HostPath delegate to pinned Axum extractors and mark only their host-generated rejections CoreText, retaining status/body/limits and existing named JSON identity. Successful DTOs, route guards and API envelopes remain unchanged. Admin/auth direct extractor adaptations are authorized in these exact files (protocol-specific api_v1/MCP handlers stay unchanged):

- `cms/crates/opendash-server/src/routes/activity.rs`
- `cms/crates/opendash-server/src/routes/sitemap.rs`
- `cms/crates/opendash-server/src/routes/seo_authoring.rs`
- `cms/crates/opendash-server/src/routes/patterns.rs`
- `cms/crates/opendash-server/src/routes/users.rs`
- `cms/crates/opendash-server/src/routes/seo.rs`
- `cms/crates/opendash-server/src/routes/fields.rs`
- `cms/crates/opendash-server/src/routes/auth_tokens.rs`
- `cms/crates/opendash-server/src/routes/auth.rs`
- `cms/crates/opendash-server/src/routes/import.rs`
- `cms/crates/opendash-server/src/routes/l10n.rs`
- `cms/crates/opendash-server/src/routes/contact_triage.rs`
- `cms/crates/opendash-server/src/routes/seo_proposals.rs`
- `cms/crates/opendash-server/src/routes/contact_export.rs`
- `cms/crates/opendash-server/src/routes/contact.rs`
- `cms/crates/opendash-server/src/routes/smtp.rs`
- `cms/crates/opendash-server/src/routes/settings.rs`
- `cms/crates/opendash-server/src/routes/menu.rs`
- `cms/crates/opendash-server/src/routes/options_pages.rs`
- `cms/crates/opendash-server/src/routes/builder.rs`
- `cms/crates/opendash-server/src/routes/content.rs`
- `cms/crates/opendash-server/src/routes/entries/crud.rs`
- `cms/crates/opendash-server/src/routes/entries/provider_action.rs`
- `cms/crates/opendash-server/src/routes/plugin/cron.rs`
- `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs`
- `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
- `cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs`
- `cms/crates/opendash-server/src/routes/operations/backup.rs`
- `cms/crates/opendash-server/src/routes/operations/restore_create.rs`
- `cms/crates/opendash-server/src/routes/operations/ai_docs.rs`
- `cms/crates/opendash-server/src/routes/extensions/handlers.rs`
- `cms/crates/opendash-server/src/routes/extensions/mod.rs`
- `cms/crates/opendash-server/src/routes/public_content/media_delivery.rs`
- `cms/crates/opendash-server/src/routes/public_content/html_sitemap.rs`
- `cms/crates/opendash-server/src/routes/redirects/rules.rs`
- `cms/crates/opendash-server/src/routes/redirects/not_found_logs.rs`
- `cms/crates/opendash-server/src/routes/taxonomy/definitions.rs`
- `cms/crates/opendash-server/src/routes/taxonomy/terms.rs`
- `cms/crates/opendash-server/src/routes/revisions/revisions_handlers.rs`
- `cms/crates/opendash-server/src/routes/revisions/autosave_handlers.rs`
- `cms/crates/opendash-server/src/routes/themes/package_assets.rs`
- `cms/crates/opendash-server/src/routes/themes/package_lifecycle.rs`
- `cms/crates/opendash-server/src/routes/themes/template_document.rs`
- `cms/crates/opendash-server/src/routes/themes/delete.rs`
- `cms/crates/opendash-server/src/routes/media/metadata.rs`
- `cms/crates/opendash-server/src/routes/media/upload_and_read.rs`
- `cms/crates/opendash-server/src/routes/media/replace.rs`
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs`
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs`
- `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/duplicate_and_empty_trash.rs`
- `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/entry_metadata_patch.rs`
- `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/is_builtin.rs`

The current bundled Starter assertion in `tests/i18n/theme_l10n.rs` advances to the approved1.2.1; historical1.2.0 compatibility remains tested by frozen/native fixtures.

Targeted closure: restore ordinary Axum extractor signatures for public asset handlers (including theme_asset direct-test compatibility), public_content handlers and api_* protocol-specific SEO functions. Only the authorized Admin/auth adapters retain host rejection provenance.

Public extension route dispatchers retain ordinary Axum extractors as well; they are outside Admin localization.

Qualification fixture correction: init_db alone leaves the legacy storage-layout path; initialize_new_layout must run exactly as production fresh startup before ensure_default_starter_theme. Assert an installed26-block Starter descriptor and a nonempty sidecar for every theme schema, so a Core-only projection cannot masquerade as current74 qualification.

The middleware qualification test is explicitly isolated (`--include-ignored` with its exact filter and RUST_TEST_THREADS=1), because concurrent unit tests mutate process-wide epochs. The ordinary workspace sweep skips this benchmark; its separate mandatory execution is recorded as executed evidence, not waived.

The same typed-host rejection boundary includes HostBytes for Admin byte-body endpoints, and fully qualified Axum Path/Query/Json parameter spellings. Raw bytes still delegate to Axum with the same body limits. Public submit/extension/protocol endpoints retain their existing extractors. Exact additional adapted files:
- `cms/crates/opendash-server/src/routes/contact.rs`
- `cms/crates/opendash-server/src/routes/smtp.rs`
- `cms/crates/opendash-server/src/routes/options_pages.rs`
- `cms/crates/opendash-server/src/routes/builder.rs`
- `cms/crates/opendash-server/src/routes/content.rs`
- `cms/crates/opendash-server/src/routes/entries/provider_action.rs`
- `cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs`
- `cms/crates/opendash-server/src/routes/plugin/packages_and_lifecycle.rs`
- `cms/crates/opendash-server/src/routes/operations/types.rs`
- `cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs`
- `cms/crates/opendash-server/src/routes/operations/backup.rs`
- `cms/crates/opendash-server/src/routes/revisions/revisions_handlers.rs`
- `cms/crates/opendash-server/src/routes/revisions/autosave_handlers.rs`
- `cms/crates/opendash-server/src/routes/themes/package_lifecycle.rs`
- `cms/crates/opendash-server/src/routes/themes/options_and_import.rs`
- `cms/crates/opendash-server/src/routes/media/upload_and_read.rs`
- `cms/crates/opendash-server/src/routes/media/regenerate.rs`
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/studio_preview.rs`
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs`
- `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs`

Final scoped verification repair: `tests/ops/restore_admin_safe_mode.rs` used a15-second iteration-count job wait and timed out in the full sweep, while the isolated full case passed in27.60 seconds. Use a bounded120-second monotonic deadline, return every terminal state (including interrupted), and print last state/code on timeout. Success, safe-mode, ACL, activation and data-preservation assertions are unchanged. This changes only fixture waiting, not backup/restore limits or runtime deadlines.

Plugin readiness fixture repair: fresh debug startup measured16.445/18.228/15.912 seconds on this host, exceeding the10/15-second readiness budgets in six plugin fixtures. Raise only spawn_server readiness to120 seconds, fail fast if the owned child exits, and establish its existing Drop guard before polling (preventing leaked children when polling fails). Test bodies and security/data assertions remain unchanged. Exact files:
- `cms/crates/opendash-server/tests/plugin/declarative_ui.rs`
- `cms/crates/opendash-server/tests/plugin/host_actions.rs`
- `cms/crates/opendash-server/tests/plugin/isolation_security.rs`
- `cms/crates/opendash-server/tests/plugin/pipelines_and_projections.rs`
- `cms/crates/opendash-server/tests/plugin/taxonomy_bridge.rs`
- `cms/crates/opendash-server/tests/plugin/unified_js_runtime.rs`
