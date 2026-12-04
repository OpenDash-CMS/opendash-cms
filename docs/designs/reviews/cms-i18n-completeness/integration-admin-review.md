# Goldfish targeted integration review — Admin Theme Code Editor

Reviewed active PR676 integration against origin/main PR674 (`1761884e4`), read-only. Inspected ThemeCodeEditorPage, CodeEditorPane, themeEditor API types, shared API diagnostic parser, precise validation error policy, warning display-copy producer, theme-list metadata alias, and the new native check plus its per-locale caller. No builds, tests, browser actions, or repository edits performed.

## Result

No actionable P1/P2 correctness regression found in the scoped integration diff. This is source-review approval of this integration scope only; no final runtime/feature verification approval or merge authorization.

- Theme names use metadataLabel on the adapted revision. getThemes preserves the original package-item display authority through inheritMetadataDisplay; theme_id remains literal.
- Save/create/reload prefer optional display_warnings and support older responses via raw warnings fallback. Server returns a separate translated copy and preserves warnings.
- CodeEditorPane consumes localized diagnostic message/hint directly, avoiding a second translation pass. CoreJson marks only /error and each diagnostic message/hint; file, code, snippet, line/column and raw source remain outside that policy. Explicit HostErrorCode retains theme_validation_error.
- The shared client retains main's diagnostics array, singular-diagnostic fallback, warnings and status/code parsing. Metadata registration is confined to its endpoint allowlist; file editor source GET/PUT results are not rewritten as metadata.
- The integration changes do not add draftContent initialization, locale-dependent fetching, or locale-dependent component keys. Code text and ETag handling remain under the existing editor authority.

## Native-check interpretation and remaining coverage limits

The helper genuinely checks both locales through its caller, 422 status/body/header code, exact immutable-theme-ID diagnostic text, unchanged rejected-save source+ETag, authored HTML round trip, warning display-copy presence/path retention, and route mounting. It deletes its added fixture file before the next locale iteration.

These are narrower than full native editor acceptance:

1. `cms/scripts/cms_i18n_theme_editor_checks.py:31-33` checks translated warnings by array equality/inequality and filename preservation. It does not assert the exact expected warning translation or exact raw warning string. A wrong translated phrase retaining the filename could pass. Treat this as a display-copy/locale-change check, not complete dynamic-fragment translation verification.
2. The immutable-ID diagnostic has no hint/snippet, so the native check does not exercise localized hints, embedded parser details, or unchanged diagnostic snippets. The inspected Rust policy test asserts excluded file/code/snippet values and exact pointer selection, but is not an end-to-end localized-hint assertion.
3. The browser portion only waits for the editor and Save control. It does not type a dirty native code-editor draft, switch locale/catalog while mounted, or assert retained draft/ETag after 401/412. The pre-existing general editor/TinyMCE fixture does not establish native Theme Code Editor coverage for those cases. No draft-loss change was found in this integration; report these native cases as not run unless separately exercised.
4. Already displayed diagnostic/warning text is stored as resolved state strings. This patch translates newly received responses; it does not introduce retroactive translation of an existing receipt when the catalog changes. Do not claim such live receipt refresh from this native helper.

Catalog/guard scope: inspected the four added precise dispositions (two B unit leaves, trusted diagnostic-message boundary, authored preset Heading). They preserve machine units, authored block source and exact trusted display ownership. The review did not independently execute extraction or verify all reported 54 upstream/94 host-message union counts; coordinator guard/typecheck/catalog validation remains the evidence for those totals.

## Exact commit receipt and tightened helper follow-up

Inspected committed HEAD `31eba5ed73bbdce0c02c664edb4f7fb253630de0`. Scoped git status is clean for ThemeCodeEditorPage.tsx, CodeEditorPane.tsx, api/themeEditor.ts, api/client.ts, server routes/themes/file_editor_fs.rs, and cms_i18n_theme_editor_checks.py. The reviewed Admin/server display-boundary behavior remains as described above; no new P1/P2 found in this targeted follow-up.

The helper now uses the actual immutable-ID validator branch text ("The theme_id in theme.json cannot be changed." and its exact Vietnamese translation). It correctly expects PUT warnings/display_warnings to both be empty, then explicitly reloads the theme and asserts the exact English raw unknown-root-file warning plus the exact locale-specific display warning, including unchanged filename. It still asserts unchanged manifest source/ETag after rejected save and exact authored HTML content after reload. This supersedes coverage limitation 1 above: the helper now verifies that specific dynamic-warning translation, rather than merely inequality.

Inspected the strict collector additions for static third-argument messages in diag_err, bad_request_err and TemplateDiagnostic::new, plus first-argument summaries in ThemeValidationError::from_diag/from_summary. Matching negative source fixtures are present. These are finite syntax checks, not a proof of arbitrary runtime-generated diagnostic coverage.

Unchanged limits: native dirty code drafts through locale changes/401/412 and end-to-end hint/snippet localization were not executed by this reviewer. No broad re-review, build, or test was performed. Coordinator-reported check --tests/Admin build/strict/Node results remain coordinator evidence; the integrated Rust run was still underway at dispatch. This receipt does not imply runtime approval or merge authorization.
