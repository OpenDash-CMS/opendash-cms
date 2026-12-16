# OpenDash V1 Database Migrator

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Approved By:** Owner
- **Approval Evidence:** 2026-12-15, Owner approved all nine amendments, implementation of S01–S04 and conversion of real databases into separate candidates. Activation and shared executable replacement remain separate decisions.
- **Goldfish Review:** Round 1 on 23b831c3, design_critic and implementation_readiness. All 15 findings resolved in nine amendments, three blocking and six major.
- **Date:** 2026-12-15
- **Author:** Codex
- **Baseline:** `0c36f79f172073755979fc5995b1e7378379c3b3` (CMS #792)
- **Historical reference:** `feaf27cc13b8c657739e1a19338c0d53474b075f` (CMS #791)
- **Scope:** Offline CLI, Engine storage, Core data contracts, operator documentation. No SQL migration number or change to the live database schema.
- **Contracts:** [Product](../product/PRODUCT_REQUIREMENTS.md) · [Core](../contracts/CORE_FOUNDATION.md) · [Writer inventory](../contracts/M8_WRITER_INVENTORY.md) · [Retirement](pre-v1-legacy-retirement.md) · [V1 baseline](../../cms/migrations/README.md)

## Overview

An operator needs to bring a pre-V1 site forward without losing orders, accounts, drafts, revisions, custom fields, template overrides, files or their relationships. Ship a single offline command family inside the existing OpenDash executable. Read an extracted, verified snapshot. Build a separate candidate site with the V1 schema, compare it to the source, then leave it offline for an operator to test. Changing the active site or the shared binary is a separate decision.

## The Problem

The pre-V1 ledger spans migrations 0001 through 0086 with historical gaps. The new baseline also uses version 1 with different SQL and checksum. Even a source using storage format 2 and nearly identical columns has a different history. [Compatibility checks](../../cms/crates/opendash-engine/src/storage/upgrade_checks.rs) and [restore validation](../../cms/crates/opendash-engine/src/storage/restore.rs) intentionally reject it. Ordinary startup can initialize a database and schedule work. It must never run against the source during conversion.

A theme package contains presentation files. Blueprint covers selected resources and may allocate new IDs. Neither proves that a transaction, a pending draft or encrypted settings survived. Table counts alone cannot detect a wrong owner, changed amount, reordered gallery or lost translation.

## Goals

1. Explain eligibility and every blocking difference before importing business data. Produce a repeatable, private plan bound to one exact source and target build.
2. Retain durable IDs, relations, history, publication state and money exactly. Quarantine unsupported features before the first target write. Explain intentional exclusions.
3. Require an independent verification step. Leave the original and its backups untouched on success, interruption and failure.

## Non-Goals

No web, REST or MCP migration endpoint. No startup conversion, live DB connection, binary installation, site switching, new server, remote upload, backup decryption, token minting or plugin execution. No automatic updates to public themes, release metadata or Panel. Keep the current restore, upgrade and SQLx checks strict. No editing migration ledgers, copying arbitrary tables, replaying historical SQL on user data, or reintroducing removed runtime compatibility code.

## Critical User Journeys (CUJs)

- **CUJ 1.** Given an extracted offline format-2 snapshot with a supported ledger, when the operator plans, then the report lists coverage, transformations, exclusions, byte estimates and blockers. The source hash remains identical.
- **CUJ 2.** Given a matching eligible plan, when the operator builds and verifies an unused target, then a new V1 root passes structural, row, file and application checks. Draft and published values remain distinct, including a Builder autosave persisted on the server before capture.
- **CUJ 3.** Given a modified plan, changed source, foreign database, old plugin permission, invalid package, unsupported field or missing secret dependency, when conversion is requested, then the operator receives a specific diagnostic and no usable target.
- **CUJ 4.** Given multiple sites on one executable, when any candidate fails, then each original remains usable with its matching build. No site is switched automatically. Operators can discard only the failed candidate and retry from the verified snapshot.

## Technical Plan (Architecture)

### Input and support policy

Require an independently prepared private snapshot manifest outside both trees, with absolute extraction directory, stopped-writer confirmation and per-file SHA-256 inventory. Verify it for every command. Operator attestation is necessary because an idle site may look like a copy. Reject active or unverifiable existing locks, journals and aliases on main and auxiliary stores. Never create source locks. Copy bytes to private scratch before opening SQLite. Save browser-only changes and confirm persistence before freezing writers.

Accept one absolute path to an offline snapshot per run. Restore external archives separately into a private directory, retaining the original encrypted copy and its independently stored key. The source root contains `database/opendash.sqlite` and its own runtime trees. Require an operator-confirmed consistent capture, without writers or pending journals. Reject a live site, repository checkout, ambiguous root, missing DB, WAL/SHM or recovery journal. The CLI operates on an explicitly prepared copy only. A raw copy taken mid-write is unsupported. Do not write lock files, sidecars or temporary files in the snapshot.

Recognize only reviewed format-2 profiles ending at **0072, 0080, 0084 and 0086** for this first version. Require all successful historical entries through the last version, skipping exactly the absent versions 0016, 0078 and 0079 where applicable. Validate SHA-384 SQLx checksums against pinned historical migration bytes and normalized live schema objects against a reviewed profile. Pin the actual historical schema variants, including triggers and indexes. Never trust a version number by itself. Profile generation is a maintainer operation on a pinned clean historical checkout, with synthetic databases. The released CLI reads compiled metadata and never needs Git or an older executable.

| Profile | Specific checks and transformations |
|---|---|
| 0072 | Verify legacy identity, SMTP and contact submission columns. Preserve existing values. Use explicit V1 defaults only for newly introduced fields. Classify missing account, session and Commerce features. |
| 0080 | Handle pre-excerpt entries, absent Commerce data and new relationship tables. Never create sample products or orders. |
| 0084 | Preserve orders, item snapshots, variants, carts, reviews and stock. Initialize missing attribute structures with reviewed defaults. Reconstruct the theme media graph. |
| 0086 | Preserve existing attributes and references. Rebuild derived indices from authoritative rows. Validate every template, effective override and package manifest. |
| Other or unrecognized | Return a diagnostic only. In particular, 0068 without a storage layout, format 1 and nonempty retired import history need a separate exporter or reviewed adapter. A current V1 ledger returns `already_v1` after validation, with no build. |

A missing optional capability is distinct from an empty table. Any unexpected schema object, unsupported extension or nonempty unclassified store blocks build. A reviewed profile includes an exhaustive disposition for each table, column, index, trigger, view, file class and auxiliary DB. Changes in the compiled baseline invalidate the profile until reviewed.

### Command and result contracts

Dispatch raw arguments from `cli_main.rs` before global flag removal, localization or help. Preserve unrelated commands. Reject `--site` before or after this command and a configured `OPENDASH_SITE_ROOT`. Standalone `migrate-v1 --help` returns 0. Bad syntax returns JSON and exit 3 without startup. All paths are explicit. Reject global site overrides, unknown flags and implicit current-directory defaults.

```text
opendash migrate-v1 plan   --snapshot-manifest FILE --source SOURCE --plan PLAN
opendash migrate-v1 build  --snapshot-manifest FILE --source SOURCE --plan PLAN --expect-plan-sha256 DIGEST --out NEW_ROOT
opendash migrate-v1 verify --snapshot-manifest FILE --source SOURCE --plan PLAN --expect-plan-sha256 DIGEST --candidate NEW_ROOT
```

- **Plan** opens SQLite read-only with creation disabled and trusted schema off. Validate metadata budgets before querying application data. Use the existing path rejection and bounded schema inspection patterns. Work on private scratch copies for anything that could produce sidecars. A plan creates only its requested private file outside both trees and temporary scratch. Write by exclusive create. Return its exact byte digest on stdout for independent retention.
- **Build** reads the plan as data, never as SQL or a list of executable instructions. Recompute the input inventory and intended mappings from trusted code. Require the independently recorded plan digest, current executable digest, profile, contract revision, target migration checksum and same source fingerprint. Require a new, non-nested output path, no links, aliases, reparse points, DB hard links or case-fold collisions. Reject simultaneous builds for one destination. Lock the destination parent through an exclusive per-name reservation and acquire `SiteCoordinator` for the private staging root. Use normal offline writer ownership. Never acquire a write-capable lock on the source.
- **Verify** reopens the closed candidate read-only and independently recomputes comparisons against the snapshot. Require the original plan digest, target ledger, exact schema fingerprint, captured source and matching receipt. Do not trust a prior pass flag. No route is exposed. A CLI pass still requires isolated human acceptance before rollout.
- **Output** is a single versioned JSON object on stdout with `operation`, `status`, `source_profile`, `source_digest`, `target_checksum`, `plan_sha256`, `counts`, `excluded`, `diagnostics`, `truncated` and elapsed time. Each diagnostic carries stable `code`, `severity`, `domain`, safe relative location or opaque row reference and remediation. Return 0 for a successful operation or a validated already-current plan, 2 for unsupported, blocked or stale input, 3 for invalid invocation or I/O failure and 4 for verification failure. Report at most 100 details per domain, include exact totals on completed scans, otherwise return `counts_complete=false`, `truncated=true` and null for unknown totals. Never infer success from a truncated list. Unknown fields or versions in a plan fail closed.
- **Fingerprints** cover sorted normalized relative paths, sizes and SHA-256 bytes of every in-scope file, including auxiliary DBs and configuration. Reject normalization collisions. Hash canonical typed row streams in primary-key order, preserving nulls, empty values, binary fields and numeric types. For tables without stable keys compare a sorted multiset with multiplicities. Only aggregate digests enter private reports. Compare hashes before copying and again before publication. If the source changes, invalidate the plan.

Plan and receipt are strict UTF-8 JSON v1. Reject duplicate keys. Bind the plan to the profile, mapping revision, baseline, binary, snapshot manifest and source digests, limits, counts, exclusions and outcome. Bind the receipt to the job, plan and candidate digests and comparison result. Use exact plan bytes. Use UTF-8 slash-separated relative paths and reject ambiguous names and destination collisions. Hash typed values with distinct tags, u64 big-endian lengths, i64 or IEEE 754 big-endian values and original text/blob bytes. Test fixed vectors including null and empty text/blob. Match restore schema tuples exactly except sqlite_sequence, whose high water marks are verified separately.

### Storage and transformation rules

The server parses arguments and returns exit codes. Core owns serializable types and pure policy checks. Engine owns filesystem operations, coordination and comparison. All SQLite queries stay under Engine storage. Use explicit, reviewed column mappings with bound parameters, never execute SQL from source schema text. Validate source integrity, foreign keys and storage layout before copying. Profile-specific transformations must account for every source and target column. Missing mappings block build.

1. Reserve a sibling staging directory on the output filesystem with private permissions. Check free space for the full source payload, candidate, journal, scratch and safety margin before building. Enforce byte and file budgets while streaming and fail on disk exhaustion. Place the job receipt outside the site. A partially written root stays hidden from normal launchers.
2. Use the compiled V1 migrator on a fresh database only. Do not use a fast-test template or site setup wizard. Verify baseline schema and SQLx checksums. Reconcile seeded singleton/default rows with one explicit rule per table. Preserve current Core registrations from the target. Unknown conflicts fail. The migration ledger is generated solely by SQLx.
3. Create a single destination transaction with foreign keys enabled and deferred where required. Order parent/child writes explicitly. For baseline triggers with side effects, capture the exact approved trigger set from the fresh V1 database, suspend only named derived-data triggers in that transaction and recreate them from the trusted baseline before validation. Never disable ownership, privacy or financial checks. If ordering cannot satisfy invariants, abort. Verify the exact full trigger set before commit. Insert posts and pages as drafts with original IDs and locales. Restore relationships and separate payloads, then restore status within the same transaction before rebuilding indices. Reject inconsistent source history during plan. Validate publication flags, dates, versions, trash, history and private Patterns before commit.
4. Copy authoritative data in bounded batches with an ordered, typed adapter per profile. Preserve IDs and safe sequence high-water marks so deleted identifiers cannot be reused. Compare relation keys, normalized values and transformation counts within the transaction. Reconcile generated rows and rebuild FTS, permalink claims, sitemap and theme media indices through existing storage services. Any operation requiring its own transaction runs only after the primary commit in hidden staging. Do not publish until every step succeeds.
5. Close pools, checkpoint the candidate and reopen with existing `validate_restored_db_read_only` and V1 compatibility checks. Verify schema, integrity, foreign keys, row and file comparisons, Next-ID safety and API-independent domain invariants. Recheck source and plan digests. Publish a verified candidate using same-filesystem, no-replace rename under the destination reservation, with durable file and directory sync. On platforms without a safe no-replace primitive, block publication. Before rename, durably write a prepared job outside the trees at `.migrate-v1/<destination-id>/` with job ID, destination and stage identities and source, plan, binary and candidate digests. Persist an exclusive receipt only after publication and mark complete after sync. A crash after rename but before receipt requires a fresh independent verification to regenerate the receipt without rebuilding. Only `verify --recover-receipt` may issue a missing receipt, under exclusive reservation with a matching prepared record and renamed directory identity, after full independent verification. A valid receipt permits idempotent verification and completion. Never replace a modified receipt or one lost after completion.

### Data coverage and hard stops

| Domain | Preservation contract | Block the candidate when |
|---|---|---|
| Content and Builder | Preserve IDs, owner, status, versions, published and draft payloads, markup markers, custom fields, term Repeater order, translation links, history, autosaves, overrides, templates, patterns, menus, locale and reading settings. Compare effective documents and resolved references separately. | A draft becomes public, serialized blocks fail validation, retired props, legacy product-grid IDs or unsupported document formats are present. Report the affected resource for a separate source-side correction. |
| Commerce | Preserve integer minor units and currency, original order numbers, customers, variant IDs, SKU, options, stock, discounts, taxes, shipping, payment state, line snapshots, events, reviews and ownership. Reconcile per row, order, currency and site. Historic prices remain snapshots. | An order, link, quantity, monetary value, status or event differs. Never replay payment, send a notification, decrement inventory, or manufacture customer data. |
| Authentication and secrets | Preserve user/customer IDs, roles, hashes, active MFA and recovery material only when the expected keys can be provisioned securely. Verify key availability and decryptability in isolation. Preserve application configuration and encrypted values without logging them. | An account or encrypted setting is unreadable, an administrator cannot be recovered, or an unreviewed privilege change occurs. Never reset credentials automatically. |
| Derived and transient data | Rebuild search and URL data. Expire sessions, pending login challenges, OAuth grants, reset links and bearer tokens with a per-class count in the reviewed plan. Remove OAuth client registrations as in restore. Report reauthorization steps. Keep historical logs and job records separately when replay would be unsafe. | A pending job, mail submission, payment or webhook may be executed twice. Require operator resolution of pending actions before a build. No automatic grant of scopes. |
| Theme, plugin and files | Transfer the site-owned source, locale variants, assets, uploaded originals, generated media, package identities, revisions, option values and plugin data with verified relative paths, byte hashes and access modes. Preserve versioned plugin DBs opaquely only with an approved compatibility check. Inspect activity and other sidecar DBs separately. | A required active file is missing, the manifest is incompatible, plugin schema differs from 4, a retired permission is present, an explicit network scope is invalid, a JSON transaction layout requires conversion, or immutable registered bytes differ from disk. Do not patch packages, execute plugins or expand permissions during migration. |
| Historical stores | Explicitly classify retired tables such as `import_runs`. Empty retired structures may be omitted with counts. Keep the original snapshot indefinitely until separately approved for disposal. | Any excluded store contains unclassified data. A separate reviewed export is required before omission. |

Historical-only missing media produce warnings. Preserve revision and autosave bytes without restoring files, granting access or removing references. Test restoration warnings independently of active-media failures.

Before sealing the candidate, enforce recovery Safe Mode, disable SMTP and Sheets, preserve encrypted configuration and validate auth, SMTP, plugin and theme secret stores offline. Test key availability and decryptability without outputting secret values. Block missing keys and unrecoverable administration. Count policy changes. Rehearse only on a disposable, egress-blocked clone. Confirm Safe Mode before authorized writes, MFA, rejection of prior tokens and absence of mail, Sheets, webhook and payment effects. Recheck sealed hashes afterwards.

| Package state | Disposition |
|---|---|
| removed | Preserve valid tombstones without directory or digest. Block unclassified remnants. |
| missing or invalid | Block. |
| ready plugin, immutable revision or builtin | Verify registered bytes or compiled builtin identity. Require supported schema 4, host version, HTTP and network permissions for plugins. |
| ready folder theme | Validate actual source and report differences. Sync destination metadata without changing install_generation. |
| activity or plugin DB | Admit only reviewed owner, version, schema, integrity and copy policy. Refuse unknown stores. |

### Non-Functional Requirements

- No new persistent schema, network transport, package dependency or server process. Encrypted snapshots are opened outside this command. The CLI accepts an isolated extracted copy, never a passphrase argument.
- Use private ACLs or owner-only modes for plans, temporary files and receipts. Do not output row contents, secrets, personal identifiers, SQL text supplied by the source, file bytes, tokens or absolute host paths. Treat reports as sensitive operational artifacts.
- Enumerate files before allocation. Bound metadata using the restore validator limits. Stream file bytes and batches of at most 500 records at a time with a byte ceiling per batch. Use disk-backed sorting for large comparisons. Limit values to 16 MiB, batches to 32 MiB, paths to 100,000 and 4 KiB each, ledger rows to the profile count and checksums to 48 bytes. Scratch is capped at twice input bytes plus 1 GiB. Check per-volume space for candidate, journal, scratch and max(10%, 1 GiB) margin. Check before allocation and stream failure scans before collecting results. Exercise low-space and oversized-input paths before accepting a profile.
- On cancellation or failure roll back active transactions, close handles and release reservations. Mark incomplete stages outside the runtime tree. A failed build can restart only with an absent output and a matching plan. Never delete an existing directory recursively based on a caller path. Preserve failure evidence without secrets.
- Do not reuse an ordinary SQLx migration as a compatibility shim. Profile checks are limited to this offline reader. Future changes to the compiled baseline or profile mappings require new fixtures and invalidate prior approvals.

### Alternatives considered

- **Blueprint alone** works for a curated demo where omitted records can be discarded. It cannot establish preservation of live business data and internal identities.
- **Rewriting the SQLx ledger** could appear to work on the newest historical schema. It conceals differences in triggers, seeded rows, derived graphs and older columns, weakening the startup and restore checks.
- **Running the historical executable against an intermediate copy** could normalize more profiles. It adds an older executable and runtime side effects. Defer this to separately supervised recovery for unsupported histories. The first release deliberately supports only the tested format-2 profiles.

## Detailed Implementation Plan

### Slice S01 — Read-only planning and recognition

- **Dependencies:** Review the historical checkout, the compiled V1 baseline, the storage contract and generate the four supported profile manifests with the profile checker first in S01. Record version, checksums, schema, keys, column rules, seed policy, conflicts and trigger list. Preserve source locales, taxonomy and reading settings. Replace seeded site defaults, keep new reviewed fields and regenerate routes. Block S02 on any unclassified object. No production sites or dumps in the repository.
- **File Ownership:** Core migration types, server CLI dispatcher and Engine input and profile modules listed below.
- **Acceptance Criteria:** Plan works without server bootstrap. Exact supported ledgers and schema fingerprints are recognized. Unknown checksums, 0068, format 1, live sites, nested paths, altered schema objects, nonempty retired tables and unclassified files yield actionable blockers. No source changes.
- **Rollback:** Remove CLI registration and the offline planner. No DB rollback.

### Slice S02 — Destination construction and mapping

- **Dependencies:** S01 and an exhaustive reviewed transfer matrix for every profile, including initialized rows and triggers.
- **File Ownership:** Engine staging, storage import, identity, content and Commerce adapters.
- **Acceptance Criteria:** Only a digest-bound eligible plan can build into an unused path. Destination creation uses the compiled V1 migrator. Historical SQL never executes. Keep build internal until S03 is complete. Negative fixtures demonstrate rollback for ID, payment, FK, unsupported configuration, concurrent mutation, disk full and interrupted writes.
- **Rollback:** Leave the source intact. Isolate failed staging directories and remove the build operation from CLI dispatch.

### Slice S03 — Files, packages and independent verification

- **Dependencies:** S02, existing package and media validators, restore checks and offline coordinator.
- **File Ownership:** Engine package capture, reconciliation, post-import rebuild and verification modules.
- **Acceptance Criteria:** Include plugin and activity stores. Detect corrupt files, stale plans, broken references and equal-count value corruption. A verified stage alone can be published as a candidate. The verify command detects tampering after publication. Never switch a running site.
- **Rollback:** Preserve the historical snapshot and receipts. Withdraw the candidate from consideration without modifying the source or active site.

### Slice S04 — Operator rehearsal and release gate

- **Dependencies:** S03 and representative synthetic fixtures, with no private customer data.
- **File Ownership:** CLI integration tests, operator instructions, writer inventory and design sitemap.
- **Acceptance Criteria:** Demonstrate a full rehearsal with a restored source copy, failure at every boundary and return to the old runtime. Produce a redacted comparison report and per-site go/no-go checklist. A real deployment requires separate authorization.
- **Rollback:** Stop the candidate. During an approved write freeze restore the matched source runtime, binary, assets and configuration together. If writes have resumed, capture both states and reconcile the delta before any rollback. Never overwrite new transactions.

### Target Files to Create/Modify

All paths below are relative to the repository root. Braces enumerate individual files. New Rust files stay below 600 lines. Keep the existing dependency pins.

| Path | Change and interface |
|---|---|
| `cms/crates/opendash-core/src/{lib.rs,v1_migration.rs}` | Export serializable `SourceProfile`, `Disposition`, `MigrationPlan`, `Diagnostic` and `VerifyReceipt`. Pure validation of versions, policy and allowed outcomes. |
| `cms/crates/opendash-server/src/{cli_main.rs,cli.rs,cli_dev.rs,cli/migrate_v1.rs}` | Dispatch before normal server startup, document flags and implement `run(args: &[OsString]) -> i32`. Delegate all storage operations. |
| `cms/crates/opendash-engine/src/{lib.rs,v1_migration/mod.rs,v1_migration/paths.rs,v1_migration/files.rs}` | Expose `plan`, `build` and `verify` operations. Own path guards, file manifests, staging, leases, durability and receipts. |
| `cms/crates/opendash-engine/src/storage/{mod.rs,v1_migration/mod.rs,v1_migration/profiles.rs,v1_migration/inspect.rs}` | Register storage module and implement `inspect_source`, `classify_schema` and profile comparison with explicit typed queries. Reuse safe metadata limits from `cms/crates/opendash-engine/src/storage/restore.rs` by extracting shared private helpers there if needed. |
| `cms/crates/opendash-engine/src/storage/v1_migration/{target.rs,content.rs,identity.rs,commerce.rs,packages.rs,reconcile.rs}` | Create clean target, transform authoritative rows, reconcile packages, rebuild derived state, verify typed streams and enforce terminal checks. |
| `cms/contracts/v1-migration/{0072,0080,0084,0086}.json` | Pin reviewed checksums, schema fingerprints and exhaustive mapping metadata, embedded in the offline reader. No executable historical SQL or copied data. |
| `cms/scripts/check-v1-migration-profiles.py` | Verify pinned historical migration digests, profile coverage and drift from current SQL. No live DB access. |
| `cms/crates/opendash-server/tests/{ops.rs,ops/v1_database_migrator.rs}` and `cms/crates/opendash-engine/src/storage/v1_migration/tests.rs` | Synthetic CLI fixtures, SQLite edge cases, failure injection and privacy assertions. |
| `docs/operations/v1-database-migrator.md`, `docs/contracts/M8_WRITER_INVENTORY.md`, `docs/designs/SITEMAP.md` | Document operator boundaries, destination-only writes and verification evidence. |

### Verification Plan

1. **Intermediate slices.** Run `python3 cms/scripts/run-tests.py --check` and commit checkpoints. No binary builds between slices.
2. **Final integration.** Sync the feature branch with origin/main once. Run `python3 cms/scripts/check-tier1-fast.py`, `python3 cms/scripts/run-tests.py --changed`, `git diff --check`, the profile checker against the pinned historical checkout and focused engine and CLI tests. Run `cargo test --locked --manifest-path cms/Cargo.toml -p opendash-server --test ops v1_database_migrator`. No Admin build is planned.
3. **Synthetic profiles.** Include each accepted profile, rejected 0068, mixed ledgers, mismatched checksums, malicious schema objects, V1 input, absent media, unsupported plugin permissions, missing encryption dependencies, stale plans and altered receipts. Confirm the source file tree and hashes are unchanged for every path. Test non-vi defaults, absent vi, custom routes, published posts/pages, returned drafts, trash, Patterns, idle live roots and missing manifests, global argument positions, conflicting help, every resource threshold, package branches and auxiliary journals. Use only synthetic accounts, secrets and orders.
4. **Failure and consistency.** Kill the job before commit, during rebuild and after rename. Test concurrent runs, linked paths, exhausted disk, active journals, filenames differing only by case, unexpected files and truncation. Verify the recovery procedure, preserved sequence limits and duplicate-free retry. Exercise every receipt boundary, substituted directory, lost and tampered receipts and repeated recovery. Compare row hashes, totals, order events, field values, menus, passwords through login, role boundaries and session invalidation.
5. **Browser acceptance after explicit isolation approval.** Use an isolated site root with no outbound effects. Exercise login, save/reopen, public versus draft, autosave recovery, locale and category FAQs, search, media, forms, pagination and existing orders. Test read-only REST and MCP discovery with separately authorized credentials. Compare desktop and mobile views. Do not start a second Studio server.
6. **Rollout gate.** Rehearse restore on the least complex site first, then assess Commerce and sites with plugins. Leave the active editing site until last. Freeze writes, refresh every snapshot, verify unchanged digests, prevent inactive sites from starting against old data and obtain owner approval before replacing one shared executable and its matching Admin assets. Keep a separate encrypted backup and recovery key. Run Tier 2 only in a scheduled release batch.
