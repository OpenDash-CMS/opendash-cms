# Direct package/calendar storage — feature verification

**State:** Tầng 1 completed locally. The Owner approved [PR #648](https://github.com/thientran2359/opendash-cms/pull/648), merged at `5a69fa23965c82fac37a4bddb5265e46a56b7467` with an identical tree to the reviewed head.

**Code:** `feat/direct-site-storage@f2f46e3d51124cce43144fdd38e821d1dd60fe5f`, based on `cfde2e81967839e213636d1d83526a790e6510cb`. Production code is unchanged after that SHA; final test-fixture corrections are committed as `42d3dce25e1d9187e1d3ae1ebbf2baf322cfaab2`. All verification uses isolated roots and dynamic ports on macOS Intel (`Darwin x86_64`), Rust `1.99.1` and Node `v24.22.3`. No live migration, deployment or merge is included.

Design: [approved spec](../designs/direct-package-and-calendar-media-storage.md). Operations: [offline migration runbook](../operations/storage-layout-migration.md). Reviews: [implementation findings and dispositions](../../.agents/research/2026-11-30-direct-storage-implementation-review.md), [focused as-built drift](../../.agents/research/2026-11-30_DRIFT_REPORT.md).

## Current behavior and data preservation

Themes/plugins use one current direct folder and monotonic installation/tombstone generations. New plugin installs stay disabled. Updates preserve enabled intent and require reviewed reinstall for permission changes. Deletion requires an inactive theme/disabled plugin and preserves content, options, KV and secrets; unregister additionally preserves files. A missing/corrupt selected theme uses the embedded fallback without replacing the selected identity or rewriting the damaged directory.

Media files use `uploads/YYYY/MM/<stem>-<token>.<ext>` and sibling `-thumbnail`, responsive variants. ID-based guarded URLs remain stable. Replacement keeps the asset ID/month/base and has recoverable same-name promotion. Legacy package-history and shard files are removed only by verified finalization, with unknown files retained and reported.

## Executed checks

| Scope | Result |
| --- | --- |
| Rust `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --changed` | 849 PASS, 0 remaining failures, 1 ignored across the changed batch and scoped theme rerun; details below. |
| Workspace doc-tests | PASS (core and SDK each have zero doctests). |
| Current lifecycle/commit-witness regression | 1/1 PASS, 17.94 s: concurrent install has one winner; stale selection/plugin CAS cannot substitute current package generation; cleanup retains its journal/unknown file and blocks a new mutation; unregister/re-register advances generation and retains KV/secrets. |
| Package filesystem/retry regressions | 6/6 PASS, 0.82 s; rollback ownership, tombstones, unknown files, idempotence and bounded Windows retry policy. |
| Native current theme wire/asset protocol | 1/1 PASS, 10.11 s; raw current metadata, required/stale CAS, duplicate install, retired history/immutable URL, private files and integrity tampering. |
| Real schema-0068 encrypted V1 archive | PASS, 22.13 s in its targeted run; also included in the complete server-unit batch. |
| CLI migration/recovery matrix | 4/4 PASS on the final code tree. |
| Chrome package lifecycle and migrated/private/calendar media | PASS, including explicit theme/plugin unregister, folder re-registration, correct response CAS, missing-theme fallback, JS execution and Admin pages. |
| Admin production build | PASS, 6.50 s after the final Admin change; standard chunk-size advice remains. |
| Strict i18n | PASS. |
| Standards / negative self-tests | PASS: 132 mutation registrations resolved/guarded; standards negative corpus passed. |
| Plans / self-tests | PASS; 13 plan fixtures. |
| Agent artifacts / Rust formatting / whitespace | PASS, repeated after final fixture/document changes. |

The CLI/Chrome run used the native debug binary compiled from the code tree committed as `f2f46e3d5` and a separately exported private schema-0068 fixture. The complete changed batch ran after that commit: all targets except theme passed. Theme had three obsolete fixture assumptions (shard path, hardcoded startup selection version, duplicate install for an update). After correcting only those tests, the entire theme target passed: 96 PASS, 1 ignored, 81.06 s. Other green groups were retained because production code did not change. Earlier diagnostic failures are not counted as final passing evidence. [Machine-readable target counts and log digests](assets/direct-storage/results.json).

### Migration matrix

The fixture is created by applying the actual SQLx migration ledger through 0068, not by relabelling a current DB. It has 249 schema objects, a selected theme, an enabled plugin at an older generation, original PNG/thumbnail/responsive bytes, stable IDs, Vietnamese draft content, content revision history, title/alt metadata, retained theme options, plugin KV and a secret-file sentinel. Migration reaches exactly 256 schema objects without raising the restore cap.

The CLI driver performs:

1. Interrupt after copying, resume using the original plan/receipt, verify and finalize.
2. Interrupt after DB commit, resume, verify and finalize.
3. Interrupt during old-file cleanup, resume finalization without losing current files.
4. Roll back an interrupted pre-cutover copy and confirm the original schema-0068 ledger.

The unit matrix additionally covers raw safety backup before real pre-0069 pending-delete recovery, read-only planning, stale source/backup rejection, interrupted streaming-copy ownership, post-cutover write fences, independent recovery bundles, invalid explicit choices, custom folder slugs/runtime aliases, unknown legacy files, insufficient capacity and package-state serialization.

The encrypted V1 archive test builds a strict legacy archive around a real schema-0068 snapshot and its original package/media payloads, encrypts/decrypts and validates it, then restores into a new root. It asserts calendar storage and byte identity, retained draft/KV, READY only after conversion, and unchanged source logical DB digest/object count. The normal encrypted V2 round trip and negative/missing-payload corpus run in the Ops suite.

### Reproduction

Use a fresh, nonexistent export destination; the fixture contains test data only:

```bash
TMPDIR=/private/tmp OPENDASH_STORAGE_E2E_FIXTURE=/private/tmp/direct-storage-check/legacy-site \
  cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash \
  actual_schema_0068_converts_and_preserves_content_ids_files_and_plugin_state
python3 cms/scripts/direct_storage_e2e.py --binary cms/target/debug/opendash \
  --legacy-fixture /private/tmp/direct-storage-check/legacy-site --artifacts /private/tmp/direct-storage-check/evidence
```

The Python environment needs Playwright and an installed Chrome channel. The recorded run used Playwright 1.60 in a private virtual environment. The driver verifies CLI failures by expected failpoint, not by treating arbitrary nonzero exits as success.

## Review decisions and limits

- Three read-only runtime views project current descriptors; legacy schema shells are retained empty after finalization. Content entry revisions remain preserved. Schema count is 249 → 256.
- The active legacy version and plugin enabled intent are preserved; inactive theme selection uses the highest semantic version unless explicitly selected. Ambiguous folders/identities block conversion.
- Raw backup precedes recovery/prepare; prepared backup precedes cutover. Copies are hash-checked, rollback requires an unchanged sealed source, and later writes require recovery into a new root.
- Unsupported embedded physical paths block rather than trigger broad SQL/HTML string rewriting. Correct them on the old site and re-plan. Known immutable theme aliases serve only the recorded bytes.
- Unknown legacy files and unexpected transaction files remain intact. Pending cleanup blocks another mutation of that package, preserving its commit witness. Private journal format/path choices and bounded checkpoint I/O are detailed in the drift record.
- The independent review reported 11 Important findings, all dispositioned in its record, plus one deferred environment-root minor. Later fixes and test receipts are author verification, not a fabricated second review.

### Execution rulings (chronological)

| Decision | Cost / tradeoff |
| --- | --- |
| Follow Owner's Tầng-0-only intermediate slices; author tests first and execute them in the final batch. | Regression feedback arrives later; no unobserved RED result is claimed. |
| Use read-only runtime views to preserve existing Rust snapshots while retiring live package history. | Extra reader indirection must remain format-aware. |
| Use connection-local pre-0069 recovery adapters; reduce the initially considered four persistent adapters to three after measuring the actual schema budget. | The 256-object cap has no spare object; media readers rely on the tested SQLx optional-column projection. |
| Support explicit inactive-version choices and block duplicate discovered identities. | Ambiguous legacy sites require operator reconciliation. |
| Integrate S02–S06 as one coherent checkpoint across filesystem, registry and readers. | A larger cross-module diff needs feature-level review and regression coverage. |
| Audit/block unsupported embedded paths instead of rewriting opaque strings. | Operators must fix those references and re-plan. |
| Use bounded atomic checkpoints/nested private DTOs, one compact alias file, and retain current-generation transport aliases for existing Admin adapters. | Higher metadata I/O for large inventories; consumers must follow the as-built private format rather than a hypothetical flat journal. |

Deferred minor: environment-derived plugin-list root, described in the review/drift records. It affects custom embedded router availability reporting; normal executable roots agree.

**NOT RUN:** native Windows filesystem/ACL behavior, real OS power loss, physical disk-full/permission-loss fault injection, large-library throughput, `--group all --release` (Tầng 2), and the ignored external old-binary round trip. No actual demo DB was available at the documented local root; no claim is made that the live site's data was rehearsed or migrated. The supported old-data evidence is the real schema-0068 fixture and archive above.

CodeGraph documentation indexing completed for 70 sources with the compatible native engine; targeted readback and final documentation validation passed. The source-code index remains uninitialized; documentation indexing is a separate capability.

## Browser receipts

[Installed themes](assets/direct-storage/themes.png) · [Migrated and calendar media](assets/direct-storage/media.png)
