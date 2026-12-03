# CMS i18n audit baseline

**Source SHA:** b956d3ac822b53a3fc6a8ecdef52253802649124
**Audit date:** 2026-12-03
**Scope:** 292 Admin TS/TSX files, 765 Rust files, 113 package JSON files and 131 HTML/JS/SDK files; source classification plus selected read-only demo probes. No full all-screen/role/state/locale E2E was performed.

Observed: 10 Vietnamese Editor metadata positions with English Admin; 58 positions in six Starter blocks; native extract 3069 Admin keys, 103 absent from committed POT; 85 missing static VI keys and nine dynamic date/time option labels. VI native compile succeeded for6076 entries. Strict guard passed despite confirmed defects. The broader lexical candidate lists are not confirmed-defect counts.

## Source evidence

- [Generated panel titles](../../../../cms/crates/opendash-core/src/content/roles/editor_panels.rs):154–267; [generated fields](../../../../cms/crates/opendash-core/src/content/roles/effective_schema.rs):93–136.
- [Panel render](../../../../cms/admin/src/features/editor/PanelRegionRenderer.tsx):544; [field clear label](../../../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx):121; [field labels](../../../../cms/admin/src/fields/controls/BasicControls.tsx):40–63.
- [Block API](../../../../cms/crates/opendash-server/src/routes/builder.rs):158–220; [Core-only Admin catalog serialization](../../../../cms/crates/opendash-server/src/l10n/registry.rs):193–213; [Studio title](../../../../cms/admin/src/studio/StudioBlockCatalog.tsx):276.
- [Unknown-error preservation and locale fallback](../../../../cms/crates/opendash-server/src/i18n.rs):26–75,243–270; [job responses](../../../../cms/crates/opendash-server/src/routes/operations/restore_and_maintenance.rs):104–118; [job raw model](../../../../cms/crates/opendash-server/src/storage/operations.rs):99–114.
- [Conditional labels](../../../../cms/admin/src/features/field-groups/FieldConditionalLogicEditor.tsx):8–16,154–156; [28 field-type labels](../../../../cms/admin/src/features/field-groups/fieldBuilderHelpers.ts):8–36; [SEO proposals](../../../../cms/admin/src/features/editor/SeoProposalInbox.tsx):42–43.
- [Guard](../../../../cms/scripts/check-i18n.mjs):1–70; [date format helper](../../../../cms/admin/src/i18n/format.ts); [theme date](../../../../cms/admin/src/features/themes/ThemesPanel.tsx):349.

Runtime confirmed the invalid-token401 is rejected correctly but contains Vietnamese text under English Admin. No security bypass was observed. No failure/cancellation job was induced on the shared demo. Full audit JSON and reproducibility tools are local operational artifacts, not portable repository dependencies.
