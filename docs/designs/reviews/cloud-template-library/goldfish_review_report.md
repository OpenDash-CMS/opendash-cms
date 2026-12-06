# Goldfish Review Report — Cloud Template Library (`cloud-template-library.md`)

- **Date:** 2026-12-06
- **Baseline:** `c00ab2c82`
- **Reviewers (Round 1):**
  - `egm-design` (Hostile Design Critic)
  - `egm-codebase-details` (Codebase Details Auditor)
  - `egm-structural` (Structural Layout Validator)
- **Outcome:** Round 1 complete; **0 unresolved Blocker / 0 unresolved Major** after folding all findings into [cloud-template-library.md](../../cloud-template-library.md).

---

## Findings & Resolution Summary (Round 1)

| ID | Reviewer(s) | Severity | Summary of Finding | Resolution Applied in Spec |
| :--- | :--- | :--- | :--- | :--- |
| R1-01 | `egm-design`, `egm-codebase-details` | Blocker | `create_draft_page` targeted `entry_builder_documents` (which is Pattern-only; `page` reads/writes serialized comment-blocks in `values_json["body"]`) and split 1 import into `N+2` transactions with unsafe rollback. | Separated Pattern storage (`entry_builder_documents`) vs Page storage (`values_json["body"]`, `content_mode = 'builder'`, `page_layout_key = None`), and moved to 1 atomic `BEGIN IMMEDIATE` write transaction reusing shared `allocate_or_save_with_variants_in_tx` with best-effort file cleanup on rollback. |
| R1-02 | `egm-design`, `egm-codebase-details` | Blocker | Stage 1 buffered all assets in RAM without hard bounds; `MutationLease` was held across `DECODE_SLOTS` / `decode_image` / staging; `PinnedDnsResolver` & `allow_loopback` TLS rules needed explicit per-request client construction. | Added bounds (`index/item <= 2 MiB`, `total_assets <= 48 MiB`, timeouts `5s`/`15s`/`45s`, `Semaphore(2)`, `15s` refresh cooldown), sequential decode/staging outside `MutationLease`, per-request `Client` via `resolve_and_pin_addrs_async`, and strict loopback-only `http://` relaxation. |
| R1-03 | `egm-design` | Blocker | `asset_sha_cache` (`raw_sha256 -> media_id`) could reuse user-replaced images after `media_replace`. | Stored `{ media_id, decoded_sha256 }` (capped `1,024`) and verified both `id` and `content_sha256` (`lifecycle_state = 'active'`) before & inside write tx. |
| R1-04 | `egm-design`, `egm-codebase-details` | Blocker | Admin Web `#/patterns/cloud` contradicted OpenDash IA/tests (`editor` blocked on `view === 'patterns'`); backend `page` ACL helpers (`check_entry_body_edit_acl`, `check_entry_role_gate_before_lookup`) were omitted. | Kept Admin `#/patterns/cloud` `adminOnly: true` (matching `test-admin-navigation.mjs#L440-L450`); `editor` accesses Cloud Library inside Studio and backend `create_draft_page` checks full `page` Builder & ACL helpers. |
| R1-05 | `egm-design`, `egm-codebase-details` | Blocker | Bare `opendash` has no `/cloud-library/v1/*` static route for `/templates` E2E, and adding `/templates` page requires updating `manifest.json` `counts.published_pages`. | Configurable `catalog_url` prop + same-origin reverse proxy in `cloud_template_library_e2e.py` + synchronous `counts.published_pages` (`4 -> 5`) & SHA-256 update in `manifest.json`. |
| R1-06 | `egm-design`, `egm-codebase-details` | Blocker / Major | Style A strict mode (`features/cloud-library/`, `PatternLibraryModal.tsx` legacy classes), `BuilderEditorCore.tsx` 600-LOC headroom (`572` LOC), and `check-standards.py` direct-CSRF scan on route handler. | Enforced flat `bg-white` cards (`0` `shadow-*`), `AdminButton`/`ModalDialogHeader`, Style A cleanup in `PatternLibraryModal.tsx`, direct `require_session_with_csrf` call inside import handler, and minimal 1-prop pass in `BuilderEditorCore.tsx`. |
| R1-07 | `egm-structural` | Major | Spec omitted standard EGM sections `## Alternatives Considered`, `## Non-Functional Requirements`, `### Target Files to Create/Modify`, and grouped new vs existing files in `File Ownership`. | Added all 3 standard sections, split `Modify:` vs `Create:` paths cleanly, and removed non-repo `/var/`/`sites/opendashcms/` paths from `S05`. |
| R1-08 | `egm-design`, `egm-codebase-details` | Major | Forward compat with `BuilderDocument` `deny_unknown_fields`, strict portable `core/*` block allowlist, schema-driven 64-hex `media_id` check, `resolve_auto_unique_slug_for_locale_in_tx`, `Extension` + `merged_extension_routers()` avoiding `state.rs`/`app.rs`, and `.mjs` excluded from `check-i18n.mjs`. | Specified `Value -> BuilderDocument` parsing (`requires_newer_cms`), `FORBIDDEN_CLOUD_BLOCKS`, `FieldSpec`-guided media check, `resolve_auto_unique_slug_for_locale_in_tx` + 64-char prefix truncation, wiring via `app_setup.rs` + `routes/mod.rs`, `error_codes.json` registration, and localizing `/templates` JS strings in `render.html` (`0` `innerHTML`). |

## Final Disposition
All Blocker, Major, and actionable Minor items are resolved in [cloud-template-library.md](../../cloud-template-library.md) (`0` remaining Blocker/Major). Ready for Slice `S01`–`S04` implementation.
