# Goldfish package delivery review

Result: **No actionable blocker found in this narrow source review.** This confirms the reviewed source paths and test intent; it does not certify execution or approve the complete feature/merge.

Reviewed current uncommitted changes on worktree HEAD `96b7e67c8260073710f8b66cf8603a06b138344c` in `aster-cms-i18n-completeness`. No source edits, tests or builds were performed.

## Stock package list metadata

Confirmed source-correctness:

- `metadata_response.rs:16-18,164-179,191-195`: package-list ownership inference is selected by the two exact stock endpoint paths. A package item must have the expected server kind, a string package_id and registered=true before that inheritance is established. Stock theme listing requires Admin authentication (`routes/themes/packages_and_overrides/override_if_match.rs:283-285`); plugin listing likewise requires Admin (`routes/plugin/packages_and_lifecycle.rs:86-106`). Failed responses are not projected.
- `routes/themes/package_lifecycle.rs:40-108,343-385`: registered list descriptions are derived from the installed manifest through the server PackageView adapter, including when merged into PluginSummary. This is not arbitrary plugin action/data JSON. Unregistered folder candidates remain registered=false.
- `metadata_sources.rs:192-258`: package lookup uses server installed identity, ready availability, validated extension text domain and site/epoch cache binding. Projection resolves `(scope, domain, locale)` in that package catalog; it never borrows Core or another theme catalog. Its metadata walker includes description and excludes name, values, props, defaults, rows and data. Names therefore stay literal.
- `metadata_response.rs:43-72,112-116,205-207`: site epoch is checked around authorized response and package projection. Only a safe read can retry; mutation requests are not replayed.

## Theme adapter and refresh

Confirmed source-correctness:

- `api/themes.ts:77-83` retains raw description while explicitly aliasing each normalized ThemeRevisionSummary to its original CurrentPackage object. Direct plugin list objects do not undergo this adapter.
- `i18n/metadata.ts:7-22`: aliases use a WeakMap. An alias grants no translation by itself; display authority remains in the registered source object's displayLeaves map. The source leaf must equal the supplied raw leaf, so a changed view description falls back to its literal value. Neither helper edits a raw leaf or serializes translated display text.
- `i18n/metadataRefresh.ts:5-16` includes the exact list paths. Registration/tracking preserves the original item while the adapter is live. Refresh requires complete raw equality and safely matches reordered array items; disappearance or changed raw DTO clears prior display bindings (`metadata.ts:94-119`). The alias reads the current source display map, so catalog refresh and withdrawal propagate without rebuilding raw values. Existing metadata display events trigger I18nProvider updates.
- `admin/scripts/test-i18n-completeness.mjs:41-50` now expresses the relevant alias assertions: translation, refresh, raw serialization and edited-view literal fallback. I inspected this test; I did not run it.

## Native package check script

`cms/scripts/cms_i18n_package_checks.py` correctly expresses these scoped native API checks:

- Saves an authored option value, installs an independent first-party theme B, activates B, uploads an override for a msgid shared with Core, checks B-only translation, deletes the override, returns to A and compares A options with the saved snapshot.
- Builds a real immutable 1.2.0 archive from the fixed baseline commit and checks historical raw schema versus English compatibility display. A one-title near-match mutation must stay literal with no display overlay.
- Performs an explicit package update from current bundled 1.2.1 files, checks the English source schema and Vietnamese display, and confirms options remain identical. The current source manifest is version 1.2.1.

The runner invokes these checks on an empty disposable site outside source using a dedicated port (`cms_i18n_completeness_e2e.py:36-50,213-214`). It also compares a previously saved authored entry after package lifecycle operations. Source checkout, fixed baseline Git object, Chrome/native runtime, and all required package files/catalogs must exist when the coordinator runs it. This function uses native API requests; browser presentation of list descriptions is covered by the source path and separate alias test, not asserted by these package API assertions.

## Verification boundary

No execution results are claimed here. Full required checks and the isolated native/browser run remain the coordinator's verification responsibility. No new blocker or requested source change arose from this review.
