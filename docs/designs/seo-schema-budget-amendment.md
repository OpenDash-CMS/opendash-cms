# Backup/restore capacity policy and SEO schema-budget amendment

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Status:** Draft
**Related feature:** [SEO Editor/MCP foundation](seo-editor-mcp-foundation.md)
**Implementation authorization:** NOT APPROVED. Research and independent review only; runtime remains unchanged.

## Decision requested and scope

Replace the previous exact-required264 proposal with a durable **1,024-object schema ceiling** while preserving the existing SQL byte limits and exact compiled-schema authentication. This is the bounded change recommended for the SEO feature after Owner approval.

Separately adopt a **large-site backup capacity target**: a final encrypted artifact strictly below20 GB (20,000,000,000 bytes),100MB maximum per ordinary payload and100,000 payload files. The database ceiling is pending Owner clarification: whether the100MB limit also applies to the SQLite snapshot. These are engineering targets for a subsequent backup-format/snapshot project, not current capabilities or permission to raise constants in the SEO PR. That project needs its own detailed design, Goldfish review, Owner approval and measured release evidence. Approving the schema change alone does not authorize that project or change M8's existing volume/maintenance limits.

Neither decision authorizes implementation in this research turn, merge, deployment or a claim that large backups have been tested.

## Evidence and diagnosis

Read-only queries against a newly booted disposable native feature site on 2026-12-03 found migration71, **264 sqlite_schema objects**, maximum single SQL definition **2,761 bytes**, and total SQL definitions **68,394 bytes**. These are measured schema facts, not large-site performance results. Probe binary SHA256: `8c2803a889d7390f1451878ee9d86ecaffe07b39b1b5cb0c4098144a33d93672` (the previously built feature binary, not a rebuild of all source at the current checkpoint). The query was `COUNT(*), MAX(length(CAST(sql AS BLOB))), SUM(length(CAST(sql AS BLOB))) FROM sqlite_schema`; SQLite NULL SQL definitions contribute to the count but not the byte sums. Migration0071 adds four tables, three explicit indexes and one text-PK autoindex; the pre-SEO count256 is inferred by subtracting eight. The prior probe and independent review remain recorded in the [historical review report](reviews/seo-editor-mcp-foundation/schema_budget_amendment_review.md).

Code owners inspected at checkpoint `a47b45fe8`:

| Concern | Owning source and behavior |
|---|---|
| Schema guards | `cms/crates/opendash-server/src/storage/restore.rs`: count256, SQL/object256KiB, totalSQL2MiB; then ledger/fingerprint verification. Integrity and FK checks currently precede metadata bounds. The count query is before application materialization of DDL strings, not before SQLite parses a schema on opening/using a database. |
| Declared volume policy | `cms/crates/opendash-core/src/backup.rs`: DB1GiB, other file512MiB, payloads20,000, manifest8MiB, total4GiB. Both format1 and current format2 use these manifest bounds. Effective restore has the narrower DB issue below. |
| Archive profile | `cms/crates/opendash-server/src/package.rs#L258-L434`: ZIP32 Store only, <=20,001 entries including manifest, CD<=16MiB, explicit ZIP64 rejection. `backup_archive.rs` writes `.large_file(false)` and stages both ZIP and encrypted output. |
| Snapshot | `storage/backup.rs#L45-L111`: VACUUM INTO then integrity/FK checks. `backup.rs#L20-L119`: frozen source snapshot/copy under a 120-second maximum. |
| Working memory | `operations_worker_process.rs#L1-L25`: operations worker512MiB; payload streams use64KiB buffers. Manifest parsing currently builds a JSON Value and typed structures, plus lookup sets; increasing the manifest constant alone is unsafe. |
| Deadlines | `backup.rs#L158-L159`: archive300s; restore route `routes/operations/restore_create.rs#L119-L131`:300s. Large-site work must account for verify and restore, not only archive creation. |

**Existing restore discrepancy found during review (static source evidence, not a new runtime test):** `backup_archive.rs#L543-L546` applies512MiB to every extracted payload, including the DB, despite the manifest policy allowing a1GiB DB. Therefore a backup within the declared1GiB DB policy can still fail extraction above512MiB. This pre-existing inconsistency is not fixed in this research turn and must have a dedicated regression/fix before claiming1GiB DB round-trip support. Do not advertise the larger policy value as verified capability. The same file imports `validate_runtime_manifest as validate_manifest_v1` at lines2-4; despite its local name, that validator supports formats1/2. Format2 rejection is not inferred from the alias name.

Content rows and site-defined CPT/taxonomy/field declarations do not mean a new physical SQL table per entry or declaration. Volume and schema complexity are distinct budgets. Plugin installation does not grant arbitrary DDL or bypass compiled fingerprints.

SQLite documents that schema size affects startup parsing/memory, and that tested limits are useful against resource exhaustion. Its Backup API can copy incrementally; VACUUM INTO produces a compact consistent copy but uses more CPU than the Backup API. Neither alone provides atomicity between database and mutable media/package/secret files. Sources: [SQLite limits](https://www.sqlite.org/limits.html), [Backup API](https://www.sqlite.org/backup.html), [VACUUM INTO](https://www.sqlite.org/lang_vacuum.html). The repository pins `zip=9.3.0`; its writer supports ZIP64, but OpenDash's own preflight deliberately excludes it. No dependency upgrade is proposed.

## A. Schema budget for future CMS features

| Budget | Current | Proposed |
|---|---:|---:|
| Objects, including SQLite-generated indexes | 256 | **1,024** |
| SQL bytes per object | 256 KiB | **256 KiB, unchanged** |
| Total schema SQL bytes | 2 MiB | **2 MiB, unchanged** |
| Authentication | Exact compiled schema and migration ledger | **Unchanged; unknown/modified objects reject** |
| Operations worker | 512 MiB enforced cap | **Unchanged** |

1,024 gives **760 additional objects**, approximately3.88x the current264 total. This is a capacity-planning choice, not a SQLite optimum or a promised number of future features. It avoids per-feature count amendments while still bounding object/collection overhead. The unchanged2MiB total SQL ceiling remains an independent limiter, so 1,024 objects cannot each consume256KiB simultaneously. Current SQL use is about3.26% of that total; raw definitions are not a peak-memory estimate, because SQLite parsing, strings, fingerprints and collections add overhead.

Alternatives:512 offers only248 extra objects (~1.94x current);2,048 offers1,784 but doubles the chosen count allowance without a concrete near-term requirement.264 solves only the present migration and was rejected by Owner's request for headroom. Unlimited count or accepting any schema under the ceiling is rejected.1,024 is the recommended middle ground, conditional on native stress verification under the existing worker cap, not a measured capacity claim.

Add a migration-budget check against the actual compiled schema: fail if any count/byte ceiling is exceeded; emit a non-blocking engineering warning at **75% of any ceiling** (768 objects,192KiB/object,1.5MiB total). No warning/backup failure based on row count or a fabricated maximum number of posts. Crossing a warning starts a scoped capacity review; it does not require Owner approval for each ordinary migration below all ceilings. No user-facing knob may bypass schema authentication or lift safety caps.

Restore validation should perform bounded count/length rejection as soon as the defensive read-only connection allows it, before full integrity/FK scans and application DDL materialization; retain integrity/FK checks and all ledger/fingerprint checks before any sanitization/migration/write. SQLite may parse schema while opening/querying it, so the existing OS worker limits, lifeline and cancellation remain necessary. Trusted compiled fingerprints and actual untrusted schema must both stay within the declared budgets.

## B. Large-site backup target, separate from SEO implementation

| Budget | Declared format1/2 policy (not verified capability) | Proposed new format3 target |
|---|---:|---:|
| Complete decrypted ZIP, including metadata/headers | 4 GiB | **19,900,000,000 bytes** |
| Final encrypted artifact, including all encryption overhead | 4GiB+2MiB | **<20,000,000,000 bytes (20 GB)** |
| SQLite snapshot file | 1 GiB declared; extraction currently caps512MiB | **Pending: does Owner’s100MB file ceiling include the DB?** |
| One other file | 512 MiB | **100,000,000 bytes (100 MB), inclusive** |
| Payload files, excluding manifest | 20,000 | **100,000** |
| Manifest UTF-8 bytes | 8 MiB | **128 MiB**, streamed/indexed |
| ZIP central directory | 16 MiB | **16 MiB**, bounded strict ZIP64 parser |
| Worker memory ceiling | 512 MiB | **512 MiB**, unchanged |
| Writer freeze | <=120s | **<=120s**, unchanged |

All new volume values use decimal GB/MB:1GB=1,000,000,000 bytes;1MB=1,000,000 bytes. Schema/memory KiB/MiB remain binary. All bounds apply simultaneously. The final encrypted artifact, including ZIP metadata and age encryption overhead, must remain strictly below20,000,000,000 bytes; exactly20,000,000,000 bytes rejects. The decrypted ZIP is independently capped at19,900,000,000 bytes to reserve99,999,999 bytes for encryption overhead under the final ceiling. Do not count only source payload sizes. For example,100,000 maximum-sized payloads can exceed the archive ceiling and must reject. File count includes retained required files and packages, not only media originals; this is not a guarantee of100,000 uploaded photos. Derived responsive variants continue following the existing exclusion/regeneration policy. The former8GiB database and2GiB ordinary-file recommendations are no longer final targets. No limit on post count is inferred from a byte ceiling: record sizes, revisions, fields, indexes and free pages vary. Exactly100,000,000 bytes is allowed for an ordinary payload;100,000,001 rejects. An oversized included payload fails the whole backup with an explanation; do not omit it or silently split it to evade the file ceiling. Whether the same ceiling includes the DB must be settled before the revised per-file policy can be marked reviewed/ready. This is a backup proposal, not authorization to change site upload limits or reject formerly supported format1/2 backups.

Why these targets:the final artifact stays below Owner’s20GB ceiling; the decrypted ZIP allowance is approximately4.63x the existing4GiB allowance.100,000 files is5x the current count. They address text-heavy and media-heavy sites without claiming unbounded hosting.128MiB manifest accommodates100,000 records with512-byte logical keys and JSON field overhead, including current pretty serialization; final implementation must calculate an exact worst-case serializer bound. The manifest must not be loaded as a128MiB buffer plus duplicate JSON/DTO/sets. Store normalized records and uniqueness indexes in a bounded private staging SQLite database and iterate records; bounded batches and cache budgets are required. No whole payload allocation.16MiB central-directory budget covers100,001 flat entries with the allowed ZIP64 fields (approximately8.6MiB at86 bytes/entry); reject variable extra fields/comments instead of inheriting arbitrary archive features.

These capacity choices are proposed product targets, **NOT BENCHMARKED**. At50MiB/s, one sequential19.9GB pass alone takes about380s, exceeding the current300s archive deadline. Copying19.9GB during a120s write freeze would require more than158MiB/s before database work. Therefore these values must not be enabled by constant-only changes.

### Required architecture and compatibility gates

1. **New archive version:** use format3/storage_format2 with ZIP64 Store (still required above4GiB even when each ordinary payload is small),64-bit checked arithmetic, exact allowed local/CD/EOCD ZIP64 records, no multi-disk, encryption-inside-ZIP, unknown extras, overlap, traversal, duplicates or unbounded offsets. Retain old format1/2 parsers and limits. Old binaries reject format3 explicitly; new binaries restore old supported archives with the existing migration/fingerprint rules. Do not label a larger ZIP64 archive format2. Outer age encryption remains; derive encrypted-file overhead from the pinned implementation and test it rather than assuming the old4GiB+2MiB constant scales.
2. **Bounded enumeration/verification:** stream archive bytes and manifest entries; stage manifest/uniqueness indexes privately on disk. Include ZipArchive/ZipWriter per-entry allocations in512MiB native peak tests at100,001 entries. Hash actual read bytes; preflight lengths/counts before allocations; never trust archive metadata as actual bytes. Apply limits consistently during creation, upload/import, decryption, verification and restore. Existing source inclusion, secrets handling, Safe Mode and no guest/mail/network execution rules remain mandatory.
3. **Consistent snapshot with short freeze:** do not simply release the current barrier early. A separate snapshot design must establish a durable inventory and protect the exact DB-referenced versions of media, packages, configuration and secrets against replacement/deletion/GC before writers resume. Immutable copies/reflinks or durable version pins with copy-on-write interception of every affected writer are candidate mechanisms, not an implemented guarantee. Mutable direct package folders and external edits must be explicitly handled. No new schema numbers are reserved by this research target. Large-format implementation is blocked until a reviewed writer/inventory/pin/recovery design closes this gate. SQLite online backup alone is insufficient for cross-file consistency.
4. **Time, disk and cancellation:** use bounded background jobs; provisional total processing deadline60min per creation/verify/restore job (excluding transfer) with progress at most every5s and stall cancellation after120s without progress. Active-I/O progress alone cannot extend the total deadline. Transfer gets a separate bounded policy in the detailed design. Keep the existing120s freeze. Do not derive a production SLA from throughput arithmetic. Preflight conservative free space for all concurrently held snapshot, staging ZIP, encrypted artifact, extraction/restore copies and SQLite temporary files, plus10% reserve; use phase-specific accounting and recheck, since free-space estimates are not reservations. Never prune a good backup to make room before its replacement is verified. ENOSPC/cancel/worker death leaves no published partial backup and preserves the source site.
5. **Release claims:** capacities describe an upper acceptance envelope, not completion on every disk/host. Native end-to-end backup→decrypt→verify→restore→open under enforced512MiB,120s freeze and declared job deadline is required on supported Windows/Linux/macOS. Unsupported enforcement or absent platform measurements is NOT_RUN/release-blocking for a universal support claim. If targets fail, revise the design or lower the advertised envelope; never silently lift memory/freeze limits.

### Alternatives for volume growth

Keeping4GiB retains the current bounded small-site envelope. The earlier64GiB target is superseded by Owner’s explicit request for less than20GB; it is not an active option. A16GiB target fits the ceiling but still requires ZIP64, streaming metadata and snapshot work, so it does not avoid the architectural cost. The proposed19.9GB decrypted limit plus a strict final-artifact ceiling makes the requested units and boundary explicit. No automatic external/cloud backup, incremental backup, scheduling or multi-volume archives are included in this proposal.

## Detailed Implementation Plan

### Slice S01: Approve and implement schema guard separately

**Dependencies:** Explicit Owner approval after the new Goldfish review. This research request is not implementation approval.

**File Ownership:** Exact S01 allowlist (repository-relative):

- Modify `cms/crates/opendash-server/src/storage/restore.rs`: count1,024 and bound-aware error text; extract one private `validate_schema_metadata_budget(count, max_sql_bytes, total_sql_bytes)` predicate used by production and tests, preserving the two byte constants. Move the production metadata query/check before integrity/FK scans. Keep full authentication before writes. Wire the test module below; do not expose a validation-bypass API.
- Create `cms/crates/opendash-server/src/storage/restore/budget_tests.rs`: compiled-budget test, shared-predicate boundary tests and defensive read-only synthetic schema tests. `compiled_schema_budget` runs actual compiled migrations on a disposable in-memory SQLite connection (including internal objects in the count) and queries the same count/max/sum metrics as production. It fails at any exceeded cap and emits stable stderr `SCHEMA_BUDGET_WARNING metric=<objects|single_sql_bytes|total_sql_bytes> actual=<n> threshold=<n> limit=<n>` at75%, plus a concise usage receipt. Test the warning formatter at threshold-1/threshold/threshold+1. No source scanning or Python SQLite substitutes for the compiled engine.
- Modify `cms/crates/opendash-server/tests/ops/restore_failpoints.rs`: extend the existing forged-schema security regression and valid current/historical schema coverage. Modify `cms/crates/opendash-server/tests/ops/macos_jetsam_stress.rs` only to add schema-resource worker stress cases using the existing native limit harness, retaining supported-platform NOT_RUN reporting.
- Update only schema count assertions/messages to use `MAX_SCHEMA_OBJECTS` in `cms/crates/opendash-server/src/storage/revisions/capture_tests.rs`, `cms/crates/opendash-server/src/storage/page/tests/s02_block_registry_tests.rs`, `cms/crates/opendash-server/src/storage/settings/tests/extension_settings_tests.rs`, `cms/crates/opendash-server/src/storage/theme_tests/suite_02.rs`, `cms/crates/opendash-server/tests/i18n/admin_locale_settings.rs`, `cms/crates/opendash-server/tests/i18n/locale_registry.rs` and `cms/crates/opendash-server/tests/seo_authoring_foundation.rs`. Do not replace byte256KiB constants or exact expected schema-count fixtures with the resource ceiling.
- Update `docs/contracts/M8_OPERATIONS_RELEASE.md` schema count/order only, the backup-budget paragraph in `docs/designs/seo-editor-mcp-foundation.md`, `docs/designs/SITEMAP.md`, `docs/verification/seo-editor-mcp-foundation.md` and `.agents/research/2026-12-03-seo-editor-mcp-foundation-drift-report.md` for actual approval/check evidence. Update `AGENTS.md` Tier1 instructions to run the compiled-budget command below whenever migrations/schema are changed. No new migration, dependency, format change or current volume-limit/runtime extraction fix is authorized by S01.

**Budget-check execution owner:** `storage::restore::budget_tests::compiled_schema_budget` is the single compiled-schema budget gate. At final Tier1 for every schema/migration change, run `cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`; stderr warning is visible in the CI/terminal log, while cap breaches fail the command. It is a final feature check, not an intermediate Slice build. Other schema tests share the production cap/predicate; production fingerprint validation remains mandatory. Future CI setup must preserve this invocation/output. No Admin warning or runtime startup side effect is added.

**Acceptance Criteria:** Current264-object schema restores; synthetic counts1,024 pass only the resource-count predicate and1,025 fail it; unknown schemas at/below1,024 still fail authentication. Existing historical schema fixtures restore; extra/modified object, SQL/object256KiB+1 and totalSQL2MiB+1 reject. Construct the count stress fixture with short inert definitions so2MiB is not the first failed predicate. Do not claim an arbitrary1,024-object fixture is a legitimate CMS schema. Verify count/byte guards are before full scans/DDL materialization, all authentication before writes. Stress boundary counts/SQL lengths under the unchanged native worker cap on supported platforms; record actual peak memory/time. Check the compiled current schema and75% warning thresholds, independent of website row count.

**Rollback:** Do not lower the count cap while the deployed schema exceeds it; use a compatible prior binary plus pre-migration snapshot. Never rewrite an applied migration or remove valid tables to fit a lower ceiling.

### Slice S02: Detailed large-site backup design, not runtime implementation

**Dependencies:** Owner agreement with the capacity target; complete S01 independently. New feature worktree/PR and separate implementation approval are required for the format/snapshot project.

**File Ownership:** A subsequent design covering `opendash-core::{backup,backup_manifest_v2}`, server `package.rs`, `backup_archive.rs`, `backup_worker/`, `backup.rs`, `restore.rs`, `storage/{backup,restore}`, operations routes, the M8 contract/writer inventory, Admin operations progress and runbooks.

**Acceptance Criteria:** Close the five architecture gates above with exact versioned DTOs, strict ZIP64 field grammar and parser bounds, consistent source snapshot/pin lifecycle for every affected writer, crash/restart cleanup, phase disk formula, transfer/deadline policy, memory allocations budget and test fixtures. Reserve migration numbers only if the chosen snapshot design needs them. Until approved and verified, published policy remains format1/2 limits and current deadlines, with the512MiB extraction discrepancy explicitly documented; no format1/2 maximum is called verified without its real round trip. Schema headroom alone does not enlarge backup volume.

**Rollback:** Documentation target may be revised without runtime changes; later format3 rollback must keep old-format recovery and never make the only good backup unreadable.

### Verification Plan

For this research: inspect owning code and contracts, measure current schema read-only on a disposable native site, consult primary SQLite documentation, and run independent Goldfish design/readiness review. No runtime source changes or large backup benchmark is authorized by this turn.

For S01 after approval: run targeted restore/security/migration/operations tests plus affected Tier1; record actual SHA/platform/memory enforcement. Check the compiled schema budget in migrations going forward. Resume the SEO feature's pending API/Chrome tests without asserting large-site support.

For the later large-site project: test each boundary and boundary+1 independently; real near-limit19.9GB ZIP round trip with final encrypted artifact<20GB, the clarified DB boundary,100MB ordinary-file boundary and100MB+1 rejection,100,000 payloads and largest allowed manifest/CD; malformed ZIP64 offset/size/duplicate/overlap fixtures; wrong password/truncation/tampered schema; disk full; cancellation and worker death; source concurrent saves/replaces/deletes/GC/package edits; restart during pins; older formats restored and old readers rejecting3; RSS and actual native worker caps, source freeze and total deadlines. Sparse size-only fixtures cannot substitute for real read/hash/encrypt/restore throughput tests. Report exact environment and NOT_RUN sections.

## Goldfish review and Owner decision

The previous264-only review is historical and does not approve this revision. Owner subsequently reduced the volume target to<20GB total and100MB/file. The new targeted Goldfish review closed with0 findings for the total-volume/unit/arithmetic/compatibility edits only; the per-file/DB scope awaits Owner clarification and is not covered by that result. Two independent fresh-context Goldfish reviewers completed the new review: Design Critic had0 findings; Implementation Readiness raised2 Major findings, both closed by a targeted second round. Remaining reviewed findings:0 Blocker /0 Major /0 Nit. [Review evidence and withdrawn false-positive detail](reviews/seo-editor-mcp-foundation/backup_capacity_policy_review.md). Reviewers ran no builds/tests/benchmarks. Runtime object ceiling256 and existing volume limits remain unchanged. Owner approval of final reviewed scope is required before S01 code; S02 first produces a separate detailed design, not large-backup runtime changes in the SEO PR.
