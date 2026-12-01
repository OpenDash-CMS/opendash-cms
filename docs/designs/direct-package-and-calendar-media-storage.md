# Direct Theme/Plugin Folders & Calendar Media Storage

- **Author:** Orion / Elephant
- **Date:** 2026-11-30
- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner in this chat, 2026-11-30: “ok, mình duyệt spec này, bạn triển khai giúp mình, nhớ kiểm thử kỹ phần chuyển dữ liệu cũ sang cấu trúc mới nhé”. Authorizes implementation and isolated verification, not live migration or merge.
- **Goldfish Review:** Two scoped rounds completed, design critic + implementation readiness, 2026-11-30 against baseline `cfde2e819`. Findings and repairs: [review record](../../.agents/research/2026-11-30-direct-storage-goldfish.md). Final raw-backup CLI repair was author-checked after Round 2; no third independent review. No implementation verification is implied.
- **Baseline:** `origin/main@cfde2e819`, schema through `0068`.
- **Migration reservation:** `0069_direct_package_and_calendar_media.sql`; reserved by this document and its SITEMAP entry. Do not create SQL while drafting. Recheck other feature reservations before implementation; do not renumber an already applied migration.
- **Feature branch:** `feat/direct-site-storage`; one implementation PR after all slices.

The subsequent [readable public URL design](readable-public-asset-urls.md) defines the canonical URLs for new public output. This document remains the storage and migration contract.

## Overview

Store each installed theme/plugin in one readable folder. Store uploaded images and their derivatives together under `uploads/YYYY/MM/`, with readable names and a collision-resistant suffix. SQLite owns activation state, package identity, media identity and physical path mappings. Normal operation no longer creates package revision directories or two-character media shards.

The change includes existing-site conversion, package install/update/delete, media upload/replace/delete/reconcile, backup/restore, dev mode and Admin. It preserves content and media access rules. This document describes future behavior; the baseline still uses revisions and sharded paths.

## The Problem

Package files currently live either in direct folders or immutable revision directories. Media originals, thumbnails and responsive derivatives are split among hash-based trees. These layouts are hard to inspect and move manually. Changing only upload/install code would break existing URLs, background jobs, restore validation and worker execution.

### Current implementation evidence

Paths below are relative to repository root; line ranges refer to the baseline, not future edits.

| Source | Current behavior / design consequence |
| --- | --- |
| `cms/crates/opendash-server/src/paths.rs:18–119` | `SitePaths` owns site root and database/themes/plugins/uploads paths. Retain it. |
| `cms/crates/opendash-server/src/media/service.rs:44–218` | Raster validation, canonical re-encoding, SHA identity, shard paths and versioned variant paths. Keep image processing, replace physical path construction. |
| `cms/crates/opendash-core/src/media/mod.rs:9–149` | Actual specs are `thumbnail`, `medium`, `large`, `full`; the earlier chat's `small` was illustrative. Keep current sizes/spec names. |
| `cms/crates/opendash-server/src/storage/media/types.rs:1–90` | Stable identity/version/generation and variant `relative_path`; originals lack an explicit path mapping. |
| `cms/crates/opendash-server/src/storage/theme/read/folder.rs`, `storage/plugin/read/folder.rs` | Existing direct-folder discovery/provenance can be reused; activation currently still writes revision metadata. |
| `cms/crates/opendash-server/src/plugin/manager/folder_exec.rs:1–24` | Folder execution reads files; packaged execution verifies a revision and uses DB executable bytes. Unify on files. |
| `cms/crates/opendash-server/src/storage/plugin/write.rs:440–458`, `storage/plugin/uninstall.rs:90–150` | Uninstall currently deletes KV and secrets. Change this explicitly to preserve user data. |
| `cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs:73–216` | Backup hardcodes old media/revision trees; folder plugin support cannot be assumed complete. |
| `cms/crates/opendash-server/src/storage/restore.rs:100–247,250–459` | Restore fingerprints schemas and validates old file paths; support both archive layouts. |
| `cms/crates/opendash-server/src/media_lifecycle/reconcile/tree_scan.rs`, `storage/media_lifecycle.rs` | Reconcile parses shard paths; delete jobs persist source paths. Both must migrate coherently. |

Baseline in-memory application of `0001`–`0068` on this machine yields 247 total `sqlite_schema` objects, below the restore limit 256. Implementation must verify the actual SQLx fingerprint and object count, including implicit indexes.

## Goals

1. One live directory per installed package, regardless of ZIP or folder origin; no retained package revision history on the live site after migration cleanup.
2. Images and variants in one year/month directory; thumbnail example exactly `phong-khach-a7f3c921-thumbnail.png`.
3. Preserve IDs, content, publication state, options, custom fields, taxonomy, layouts, media pins, secrets and enabled/active choices during conversion.
4. Preserve existing ID-based media URLs and authorization. Do not expose the uploads tree as static files.
5. Support resumable, audited conversion with backup and bounded disk/memory use; no deletion of unverified source files.
6. Preserve generation fencing, CAS, plugin isolation, safe restore and crash recovery without retaining revisions.

## Non-Goals

- A package version-history UI, package rollback catalog, CDN/object storage or media folders managed by users.
- New image codecs/sizes, altered compression quality, new media permissions or a new plugin ABI/dependency version.
- Removing content entry revisions/autosaves. Only theme/plugin package history is retired.
- A new destructive “purge all plugin data” feature. The separate-confirmation principle is retained, but a purge needs its own owner/data-reference design; this feature never purges user data.
- Automatically migrating the main demo or production site while implementing/testing this feature.

## Critical User Journeys (CUJs)

### CUJ 1: Install and switch themes

- **Given:** theme A active, theme B uploaded or copied into `themes/b/`.
- **When:** Admin activates B after manifest/template/permission checks.
- **Then:** B becomes the sole active theme in one DB commit; existing user data remains. Failed validation leaves A active. Deleting A is allowed only after the switch.

### CUJ 2: Plugin activation and removal

- **Given:** multiple installed plugins, some enabled.
- **When:** Admin enables, disables or deletes a plugin.
- **Then:** only enabled and valid plugins execute; delete requires disabled state, removes files/executable registration, retains a generation tombstone, and preserves options, KV, secrets and user content. Reinstall with the same package ID recovers retained data.

### CUJ 3: Image lifecycle

- **Given:** an upload named `phong-khach.jpg` during November 2026.
- **When:** it is uploaded, replaced, regenerated or deleted.
- **Then:** canonical and derived files share `uploads/2026/11/`; replacement preserves media ID/date/base name, cache version increases, stale jobs cannot overwrite the new version, and referenced media cannot be deleted.

### CUJ 4: Upgrade an existing site

- **Given:** a clone containing ZIP and folder packages, several stored theme versions, replaced images, videos and pending jobs.
- **When:** the operator runs plan, backup, migrate, verify and finalize.
- **Then:** the selected package/media mappings work with the same content IDs/URLs; restart resumes safely at every interruption; old trees disappear only after verification and backup receipt checks.

### CUJ 5: Restore either backup layout

- **Given:** a supported old-layout archive or a new-layout archive.
- **When:** restored to a new site root.
- **Then:** archive paths/schema are validated before writes, old layout is converted inside the staged restored root, plugins remain suppressed by recovery Safe Mode, and READY is published only after file/DB verification.

## Technical Plan (Architecture)

### 1. Live filesystem layout

```text
<site-root>/
  database/opendash.sqlite
  themes/<slug>/theme.json, templates/, assets/, ...
  plugins/<slug>/manifest.json, plugin.js|plugin.wasm, ...
  uploads/2026/11/
    phong-khach-a7f3c921.jpg
    phong-khach-a7f3c921-thumbnail.png
    phong-khach-a7f3c921-thumbnail.webp
    phong-khach-a7f3c921-medium.jpg
    phong-khach-a7f3c921-medium.webp
    phong-khach-a7f3c921-large.webp
    phong-khach-a7f3c921-full.webp
  themes/.staging/<transaction-id>/...
  plugins/.staging/<transaction-id>/...
  uploads/.staging/<transaction-id>/...
  uploads/.quarantine/<delete-job-id>/...
  runtime/storage-migration/<run-id>/manifest.json
```

Only variants that the existing generator would produce are present. The compatibility PNG thumbnail and responsive PNG thumbnail may share a physical file only when bytes and dimensions match; the manifest records that alias, and deletion removes each unique path once. A full WebP variant never overwrites a WebP canonical file. Video originals also move to calendar paths; no new video derivatives are introduced.

Package staging and temporary previous folders stay on the destination filesystem. Hidden transaction data is inaccessible over HTTP, excluded from package discovery and removed after its recovery obligation ends. It is not a version archive. Secrets stay in `database/secrets/` and never enter a package directory.

### 2. Package identity and current state

Package ID from the manifest is the stable identity; folder slug is a separate validated path component. A namespaced ID must not be interpreted as a nested filesystem path. Existing valid direct-folder slugs remain unchanged. New ZIP installs derive a lowercase safe slug from the ID, adding a stable short ID digest when normalization collides. The plan records every mapping; case-insensitive filesystem collisions block rather than overwrite.

Add `installed_packages`, a STRICT WITHOUT ROWID table keyed by `(kind, package_id)`, with `kind` theme/plugin, unique `(kind, folder_slug)`, display version, source origin, validated manifest JSON, file-digest JSON, current content digest, monotonic install generation, availability (`ready`, `missing`, `invalid`, `removed`), and timestamps. Keep only one current descriptor. `source_origin` is presentation/provenance, not a different execution path.

Retain existing `plugins` rows for enabled flag, CAS, execution error and monotonic `revision_generation`. Current manifest/version mirrors there must update in the same transaction as `installed_packages`; `wasm_blob` becomes empty after successful cutover. Execution always reads validated files. Add `theme_id` to `theme_active_selection`; retain its CAS `version`. After cutover its legacy `revision_id` is NULL. Package generation, not selection version alone, invalidates an updated active theme.

Retain legacy revision table DDL/columns for compiled migration history and old backup fingerprinting, but after finalization clear their rows and pointers. Normal runtime, Admin and new backups do not read/write them. No new package revision row is created. Historical import records and override base digests are provenance, not runtime file locations; preserve them without assuming a retained revision exists.

Theme owner fence becomes `(theme_id, install_generation, selection_version)`; plugin fence retains its strictly increasing generation. All actions, queued hooks, cron, custom routes, projections, render caches, locale caches and confirmation tokens must use/check the new generation before commit. Digest is an integrity/cache field, never a storage directory.

### 3. Activation, update, disable and delete

| Operation | Preconditions | Commit and failure behavior |
| --- | --- | --- |
| Discover copied folder | Safe regular files, readable manifest, unique ID/slug | Show installed/discovered status; never auto-enable a plugin or switch theme. Invalid/missing folders show a reason. |
| Activate theme | Admin + CSRF, expected selection version, valid full package/declarations | Validate and precompute registry changes, then commit selected ID + declaration/ACL/route updates together. Bump caches after commit. Failure keeps former theme. |
| Enable plugin | Admin + CSRF, expected CAS, validated package/permissions, no registry conflicts | Enable and register in one transaction; build subscriptions from the committed descriptor. No execution before commit. |
| Disable plugin | Admin + CSRF, expected CAS | Close admission for this owner, increment generation and disable atomically; drain/terminate bounded worker runs. Old workers cannot commit staged writes. Unregister hooks/routes/cron and clear caches. |
| Update package | Validated candidate, same package ID, expected generation/CAS | Stage a full replacement, then gate affected reads/workers and swap directories with a durable journal. Preserve active/enabled state. Commit manifest/registries/generation together; reject newly requested capabilities unless existing host permission confirmation completes. |
| Delete theme | Not selected; fallback package protected | Move folder to transaction holding area, mark provider inactive/remove installation metadata atomically, then delete held files. Retain content/options/overrides/media pins/secrets. |
| Delete plugin | Disabled and workers drained; expected CAS | Same journaled deletion. Preserve KV/options/secrets/content; remove executable registration, derived projections/subscriptions and scheduler state. |

A fresh ZIP install creates an inactive theme or disabled plugin; installation never switches/enables it implicitly. Updates preserve the existing active/enabled state. ZIP updates replace the whole package tree, so obsolete package files do not survive. Manual edits are supported for development but not a substitute for journaled production updates. In `--dev`, retain watcher behavior and revalidation; outside dev, a changed package is marked invalid until validated reload/update, never silently executed against stale metadata. Deletion retains a minimal `removed` descriptor with package ID, generation and last transaction ID; clear its folder/manifest/executable fields. This is a commit witness and generation high-water mark, not an installed card or package history. Reinstallation must increment that retained generation, synchronize the plugin fence, and recover any unfinished journal before admitting execution. Snapshot reads must not mix old template bytes with new assets/functions during a managed update.

Managed file transactions use durable manifest phases `prepared → old_held → new_installed → db_committed → cleaned`. Fsync files and containing directories where supported. At each restart, compare DB generation/transaction marker to the journal: before commit restore the old folder; after commit finish cleanup. Do not infer success from a rename alone. If restore/cleanup cannot finish, retain evidence and block that package. Windows sharing violations retry with a bound; no overwrite-by-copy fallback that exposes half a tree.

The built-in Starter is installed as a normal direct folder on a fresh site and is protected as fallback. Missing/corrupt active theme yields a logged/Admin-visible error and an in-memory built-in fallback without overwriting the owner's selected ID or applying Starter sample content/declarations. If the fallback cannot render, return a controlled unavailable page. Recreating a missing selected folder is an explicit repair; never silently restore arbitrary deleted packages. Missing enabled plugins are unavailable and cannot run; keep their enabled intent/error visible until repaired or disabled.

Delete removes package files by default. The previous folder `delete_files=false` behavior becomes a compatibility “unregister only” operation, explicitly named in UI/API and excluded from the ordinary Delete button; discovery may show its surviving folder again but must not auto-enable it.

### 4. Media naming and path resolution

- Calendar uses the site's configured timezone and upload creation instant; if absent use UTC. Capture the chosen month once. Migration uses `media_assets.created_at`; invalid/missing dates use a single recorded migration-start month and emit a warning. Later timezone changes do not move files.
- Derive a readable ASCII kebab stem from the original filename: normalize Vietnamese letters including đ, remove extension/separators/control/reserved characters, cap the stem at 80 ASCII bytes, fallback to `image` or `video`. Reuse an existing pinned transliteration facility if available; otherwise a small pure local mapping, no new dependency.
- Allocate a random lowercase hex token, initially 8 characters, unrelated to media ID/hash. Reserve the entire canonical/variant basename under the writer lock; retry on any exact or case-folded collision. Persist the chosen base once. Never truncate the media ID to obtain this token.
- Add nullable `original_relative_path` and `thumbnail_relative_path` to `media_assets`. `NULL` means old layout until cutover; no new upload in calendar mode can commit NULL. Add a unique partial index for non-NULL original paths. Store all responsive paths in existing `media_variants.relative_path`.
- Canonical `<stem>-<token>.<ext>`, thumbnail `<stem>-<token>-thumbnail.png`, variants `<stem>-<token>-<spec>.<ext>`. The directory and stem/token stay fixed on replace; if format changes only extension changes. Title, alt or display-filename edits never rename files.
- Keep current opaque 64-hex media IDs, deduplication semantics, generation/version CAS and content hashes. Reusing an existing deduplicated asset reuses its existing path/date. Hash is not a directory. Content references and plugins continue using media IDs.
- All read/write/delete/replace/regenerate/snapshot paths resolve from a validated DB snapshot through one `MediaLocation` helper. No consumer may reconstruct paths with `id[..2]` after cutover. Validate containment and reject traversal, symlink/reparse points, reserved names and unexpected nesting.
- Preserve current read-gate serialization and staged replace recovery. Same-name replacement needs a versioned transaction holding area, not a permanent `vN/` directory. Responses must hold a coherent read lease through body delivery. Old physical files and stale variants are cleaned only after commit and readers drain; failed generation stays retryable.

The filesystem is private. Public `/media/<id>/file`, `/thumbnail`, `/variant/<spec>.<ext>` and Admin equivalents retain their current forms, cache query version, range behavior and reference/publication authorization. No static `/uploads` mount is added; draft/private-only images remain private. Media deletion still checks pins and uses tombstone/quarantine/reconcile; this proposal does not allow deleting referenced files.

### 5. URL and API compatibility

Admin uses one theme/plugin card per package, no revision picker/delete-revision controls. Theme activation accepts package ID and expected selection version. Public theme assets use `/theme/package/<id_key>/<path>?v=<content-digest>` with the ID encoding defined in section 10. Keep the old digest asset endpoint as an allowlisted alias: migration persists a digest-to-current-package map in the storage manifest. Serve an old digest only if the requested file still has that digest's recorded bytes; otherwise return a controlled cache-expired response. Never map an old immutable URL to different bytes. Removed package versions are recovered from backup rather than retained online.

Audit database content/template/options strings for embedded legacy theme asset URLs and any direct old upload paths. Record exact rewrite candidates in the plan; do not global-replace strings or execute theme/plugin code. Rewrite only known local URL fields/trusted parsed markup that point to inventoried files, preserving query/fragment and taking a before/after record. Unknown embedded paths are blockers requiring a mapping; ID-based media URLs need no rewrite. Do not serve old paths through an unrestricted filesystem fallback.

Existing revision-specific Admin API requests after cutover return `410 package_revision_retired` with an action to refresh the package list. Existing clients see a machine-readable storage/availability status; UI labels are translated. Media IDs and public endpoints remain compatible. Dev CLI scaffolding/packing and MCP package inspection must resolve the same direct folder.

### 6. Schema and transaction journals

`0069` is additive: two new STRICT WITHOUT ROWID tables (`installed_packages`, `site_storage_layout`), added media path columns/index and selected theme ID column. `site_storage_layout` is a singleton storing format `1|2`, migration run ID, phase, durable manifest location/hash and last error. New layout is format 2. Existing databases start format 1; empty new sites initialize format 2 only after direct Starter/bootstrap setup succeeds.

The plan adds seven persistent schema objects: two WITHOUT ROWID tables, the package slug UNIQUE index, media path index, and three read-only compatibility views (`runtime_theme_revisions`, `runtime_plugin_revisions`, `runtime_theme_selection`). Actual legacy schema 0068 has 249 objects including SQLx ledger and sqlite_sequence; 0069 reaches the existing 256-object cap exactly. Media readers use existing SQLx defaulted optional path fields and `SELECT *` plus explicit normalized columns, so genuine pre-0069 recovery needs no extra persistent media view. The three package views project only current descriptors in format 2 and legacy rows only in format 1; they retain no history and accept no writes. All new-layout writers target current descriptors. Legacy schema shells remain empty after finalization; no destructive DROP migration is needed.

Runtime package journals live under each package root's `.staging/` with private durable JSON manifests, so ordinary install/delete needs no extra DB table. The current descriptor records its last transaction ID for commit/recovery discrimination. Migration uses `runtime/storage-migration/` with an append-only per-item progress log plus atomically replaced manifest/checkpoint; SQLite stores its run identity and phase. Manifests store relative paths, sizes, hashes and metadata, never secret values. A complete candidate manifest is flushed before any file mutation. Journal garbage collection may delete only committed/unreferenced entries after verification.

### 7. Existing-data migration and rollback

#### Operator commands (new CLI surface)

```text
opendash storage backup --site-root <root> --raw-pre-prepare --destination <private-safety-bundle-dir>
opendash storage prepare --site-root <root> --safety-receipt <receipt.json>
opendash storage plan --site-root <root> --output <plan.json>
opendash storage backup --site-root <root> --plan <plan.json> --destination <private-bundle-dir>
opendash storage migrate --site-root <root> --plan <plan.json> --backup-receipt <receipt.json>
opendash storage status --site-root <root>
opendash storage verify --site-root <root>
opendash storage finalize --site-root <root> --run <run-id>
opendash storage rollback --site-root <root> --run <run-id>
```

Raw `storage backup --raw-pre-prepare` is plan-independent and read-only on the source (no migrations/recovery/plugins); only the new private destination is written. It returns a raw receipt after verifying the full copy, including unfinished-job staging. `storage prepare --safety-receipt` must validate its completed raw mode, source inventory identity and actual bundle bytes before the first recovery mutation; missing/incomplete/stale receipt is fatal. After recovery, create a new reviewed plan and a prepared-mode backup receipt; a raw receipt cannot authorize cutover.

Commands acquire the same site process lock as the server; the server must be stopped for prepare/plan/backup/migrate/rollback/finalize. `plan` uses read-only DB access, does not apply pending SQLx migrations and never starts plugins. `migrate` checks a pre-upgrade backup receipt made against the exact locked source inventory, applies `0069`, then converts. No file migration runs silently on ordinary upgrade startup. Format-1 sites on the new binary expose a maintenance/instructions response until the operator converts; no partial server startup or new-layout writes into old layout. A truly new empty site bootstraps directly.

#### Phase A — inventory, dry run and backup

1. Stop server; lock root and any external DB path. Record binary/schema versions, site/database identities and config. Read-only plan inventories **all** packages/revisions/folders, active pointer, plugin enabled choices, executable bytes, secrets references, all media lifecycle states, variants and pending jobs. Reject symlinks/reparse points, unsupported manifests, unsafe roots or content integrity mismatch. Unknown files are reported and preserved, never inferred disposable.
2. Select exactly one version per package: active theme's exact revision; plugin's current `active_revision_id`, including disabled plugins; for each inactive theme select the highest valid SemVer, then latest creation time and revision ID as deterministic tie-breaks. Existing registered folder provenance selects that exact folder. A discovered folder/ZIP with the same package ID but different content is a conflict; require an explicit per-ID selection in the operator-reviewed plan. Never overwrite an unrelated destination folder. A retired unsupported theme format blocks conversion; it is not silently upgraded.
3. Record old versions that will leave the live site. Include their files/metadata in the backup inventory even when they are not selected. Retain user data and package IDs independently of the chosen current version. Lost/missing selected files block; a legacy executable BLOB may repair a missing entrypoint only when the manifest and recorded package hashes prove identical bytes and every other required file exists. Record the repair in the plan.
4. `plan` detects unfinished legacy jobs and exits with `recovery_required` without a mutation. `storage prepare` is the only pre-plan mutating command: under the offline lock, use the baseline resolver/recovery order (replace recovery before any staging cleanup, then delete/import recovery), without starting extension workers. It journals its own progress and invalidates earlier plan/backup receipts. If recovery cannot converge, stop. Then rerun read-only `plan`, review it, and run `storage backup` against the recovered inventory. Completed quarantine remains quarantined; never resurrect tombstoned media. An initial pre-prepare safety copy is required before recovery, using the same private recovery-bundle copier in raw mode; it records unfinished jobs verbatim and is restored with the old binary. No pending-job path is guessed.
5. Plan paths for every active media asset, including unreferenced/draft assets and MP4. Reserve stable filenames and variant aliases. Keep canonical bytes exactly: migration copies/renames, never recompresses. Missing required original/thumbnail or a variant promised ready is a blocker; optional variants explicitly absent remain pending, with later regeneration. Unknown orphan files remain in place and block clean-finalization until explicitly reconciled; do not expose them.
6. Compute disk requirement from the full inventory: verified pre-upgrade backup outside mutation roots, one copy of selected files/variants plus transaction reserve, journal overhead and a configurable minimum free-space margin. Test writability and same-volume rename support per root. For external DB, use SQLite's snapshot/backup API; copying a live `.sqlite` without WAL consistency is forbidden. Baseline backup's folder-plugin limitations must be fixed or covered by the new inventory copier before accepting a backup receipt.
7. Create and checksum a complete pre-upgrade backup of DB, package history, media/quarantine, secrets/config and unknown files listed for retention. Store it outside `themes/`, `plugins/`, `uploads/` and migration staging. Receipt binds schema, root/database identity, inventory hash and actual readable backup path/hash. A supplied stale/unrelated receipt is rejected. Backup is user-controlled recovery data, not a live revision store.

#### Phase B — prepare, copy, verify, cut over

1. Under exclusive offline lock, reject plan drift (DB/config/source/destination hashes and timestamps/size as appropriate), then create durable run journal and apply additive schema. Stop on any changed inventory; never silently re-plan a running migration.
2. Copy selected package trees to sibling staging folders; retain existing direct-folder paths after validation. Copy all canonical media, thumbnail and current ready variants to planned calendar paths. Bound file buffers and process per item; checkpoint hashes after fsync. Original paths stay intact. Existing destination is reused only if the journal owns it and expected bytes match.
3. Verify staged package integrity, content/reference row counts, all selected media hashes, URL rewrite plan, selection IDs and enabled state. Prepare candidate registry reconciliation without executing user code. Do not run import/sample content or reset options. Preserve all user-edited overrides even when their old base digest no longer exists.
4. Promote copied destinations using durable per-root phases. In one short DB transaction populate current package descriptors/media paths, perform exact approved URL rewrites, translate selected theme ID, keep enabled flags and increase affected generations, and switch `site_storage_layout.format = 2`. Write a commit identity that restart can compare with the journal. Do not hold the SQLite writer during bulk copy/hash operations.
5. Before commit, any failure leaves format 1 authoritative; resume verified copies or rollback journal-owned new destinations. After commit, format 2 is authoritative; resume verification/cleanup, never fall back to old executable BLOBs or shard paths. If startup sees an incomplete offline migration, it stays in maintenance and reports run/status.

#### Phase C — acceptance and final cleanup

1. Run `storage verify`: every DB mapping resolves to expected bytes; FK/integrity checks pass; active theme/enabled plugin identities match source; retained user data counts/digests match; retained quarantine remains non-public. Emit a receipt with source/target hashes, copied/skipped bytes, conflicts, selected/discarded versions and completed checks.
2. Start the new server for smoke verification on its normal root only after the migration transaction and verifier pass. Check public/Admin media, private/draft 404/403, theme assets, layouts, theme functions, JS/Wasm plugin hooks/routes/cron, replace/regenerate/delete and backup/restore. Run first on a clone with isolated port/site root. Freeze writes again before finalization; content changed since cutover makes automatic rollback unavailable.
3. `finalize` verifies backup receipt, successful run receipt and no unfinished jobs/readers. Remove only inventoried legacy revision directories, old media/variant files and transaction-owned holding folders that are no longer referenced. Never recursively delete arbitrary `uploads` or unknown paths. Clear obsolete legacy revision rows/pointers and executable BLOBs after ensuring current descriptors contain all required block/manifest data. Keep the compact URL alias and migration receipt metadata, not old package bytes. Retry failed deletions; mark `cleanup_pending` until complete. Normal new-layout serving remains possible once cutover verification succeeded.
4. Before finalization, offline rollback is allowed only when the conservative snapshot fence below proves there were no persistent changes after cutover. Restore the pre-upgrade DB snapshot/config and original file layout, remove only journal-owned new files and restore held folders. If writes occurred, do not overwrite them: block automatic rollback and require restore-to-new-root plus reconciliation. After finalization, recovery uses the full backup and previous binary into a **new** root; replacing only the binary is unsupported. Do not edit SQLx checksums or run down migrations.

### 8. Backup, restore and other consumers

New backup manifests explicitly identify storage format 2 and include actual relative calendar/package paths, current package metadata and secrets references. Update logical-key validation and restored-file checks together. Keep old layout parsers strict and version-dispatched; do not weaken generic archive traversal/size/schema defenses. New backups include canonical/compatibility thumbnail and may omit regenerable variants only if restore marks them pending, matching current restore policy. Completed backup must not include live transaction holding data.

Old archives restore to an isolated stage using old key rules, validate the old DB schema first, apply additive migration, then run conversion/verification in the stage before READY. No need for a second backup of the immutable source archive. Folder plugins require real folder inventory and no fake `revisions/folder-*` path. Safe Mode continues disabling plugin execution and outbound side effects on restored sites. External secrets, restore cancellation, range video delivery, blueprint/import and media reconcile use the shared location helpers.

### 9. Exact persistence contract

This section resolves the field/ownership details above. All JSON DTOs deny unknown fields, use `version: 1`, and validate safe relative paths before filesystem access. Timestamp fields use UTC RFC3339 text; the captured media calendar month may use the configured site timezone.

| Object | Exact columns and constraints |
| --- | --- |
| `installed_packages` | STRICT WITHOUT ROWID; PK `(kind, package_id)`; `kind TEXT NOT NULL CHECK IN ('theme','plugin')`; `package_id TEXT NOT NULL`; `folder_slug TEXT NULL`; `display_version TEXT NOT NULL DEFAULT ''`; `source_origin TEXT NOT NULL CHECK IN ('zip','folder','builtin')`; `manifest_json TEXT NOT NULL DEFAULT '{}' CHECK json_valid`; `file_digests_json TEXT NOT NULL DEFAULT '{}' CHECK json_valid`; `content_digest TEXT NULL`; `install_generation INTEGER NOT NULL CHECK >=1`; `availability TEXT NOT NULL CHECK IN ('ready','missing','invalid','removed')`; `last_transaction_id TEXT NOT NULL`; `error_code TEXT NULL`; `created_at TEXT NOT NULL`; `updated_at TEXT NOT NULL`; UNIQUE `(kind, folder_slug)`. Removed rows require NULL folder/digest and empty JSON objects; other rows require a validated slug, valid manifest and 64-hex digest. Application validation enforces manifest ID matches PK. No FK to installed plugin rows, so delete cannot erase the generation witness. |
| `site_storage_layout` | STRICT WITHOUT ROWID; PK `id INTEGER CHECK id=1`; `format INTEGER NOT NULL DEFAULT 1 CHECK IN (1,2)`; `run_id TEXT NULL`; `phase TEXT NOT NULL DEFAULT 'idle' CHECK IN ('idle','preparing','copying','cutover','verifying','cleanup_pending','complete','failed')`; `manifest_relative_path TEXT NULL`; `manifest_sha256 TEXT NULL`; `last_error TEXT NULL`. Manifest path is relative to site root. Run fields are all NULL in idle, otherwise all present. No per-file progress rows. |
| Existing media columns | `original_relative_path TEXT NULL`, `thumbnail_relative_path TEXT NULL`; relative to uploads root; partial UNIQUE index `idx_media_assets_original_path ON media_assets(original_relative_path) WHERE original_relative_path IS NOT NULL`. A shared PNG thumbnail alias exists only in the same asset's variant rows, never across assets. |
| Existing theme selection | Add `theme_id TEXT NULL REFERENCES theme_packages(theme_id) ON DELETE RESTRICT`; keep singleton `id=1` and monotonic `version`. Keep a minimal `theme_packages` identity row for retained owner data; clear selected theme before removing executable registration. Do not cascade to user content. |

`file_digests_json` maps validated relative package file paths to lowercase SHA-256 strings. `manifest_json` is the existing validated theme/plugin manifest shape, not a new guest ABI. `last_transaction_id` is an opaque 128-bit random hex token set in the same transaction as the current generation/state. Initial migrated generation is greater than all retained plugin/selection generations; reinstall reads even a `removed` row before allocating the next generation. Numeric overflow fails closed.

Migration manifest JSON contains `version`, `run_id`, `source_schema`, `source_inventory_sha256`, `source_db_identity`, `source_root_identity`, `backup_receipt_sha256`, `phase`, `packages[]`, `media[]`, `rewrites[]`, `legacy_theme_aliases[]`, `retained_unknown_files[]`, `copy_checkpoint`, and `cutover_fence`. Package entries have kind/ID/old revision IDs, source and destination relative paths, selected version, hashes and generation. Media entries have ID/lifecycle state, original date/base, each source/destination/hash/size and variant alias. Rewrite entries have owner/table/row/field locator plus before/after hashes and literal values; private values stay only in the mode-0600 local journal. Secret material is never included.

Aliases use `{digest, package_id, files: {relative_path: sha256}}`, only for the selected source version and known rewritten references, bounded by the archive manifest limit. After finalize, write a compact `runtime/storage-migration/<run-id>/aliases.json`, verify its checksum, then remove copy logs/obsolete manifests that contain row values. Keep a private receipt and alias file for as long as compatibility is offered. Backup format 2 includes those files as StorageMetadata; restore rebases only their root identities, never the allowlist. Alias lookup checks current bytes; removed/updated bytes are not recovered from online history.

Package transaction manifest DTO: `{version, transaction_id, kind, package_id, operation: install|update|delete|unregister, expected_generation, next_generation, previous_state, staged_relative_path, held_relative_path, target_relative_path, source_digest, target_digest, phase}`. At startup, a matching descriptor transaction ID and next generation (including a `removed` tombstone) proves commit. Otherwise an unchanged expected generation proves precommit rollback. Any third state or malformed journal blocks the package for repair; it does not delete files. Recovery precedes discovery/reinstall. Delete may clean a tombstone's manifest but must retain its ID/high-water generation/commit token indefinitely; it is not shown as installed.

### 10. Exact HTTP contract

All mutations require Admin+CSRF and strict JSON inputs. Existing errors keep ApiError text/plain behavior; new structured package errors use the established route-local JSON error-response pattern supported by the API client. Missing required If-Match returns 428; stale version returns 412; active/disabled-state or registry conflict returns 409. Existing body/ZIP size limits remain. Package IDs in route segments use lowercase hex of the UTF-8 manifest ID (`id_key`), avoiding slash/percent/router decoding ambiguity; DTOs always return the real ID and server-generated hrefs. Existing plugin routes retain their current `{id}` encoding for compatibility; the new theme asset route uses `/theme/package/<id_key>/<path>?v=<digest>` so it cannot collide with the old digest route.

| Method and endpoint | Request / successful result |
| --- | --- |
| `GET /api/admin/themes` | `{items: PackageView[], active: {theme_id, selection_version}, storage_format: 2}`. No revisions array. |
| `GET /api/admin/plugins` | Existing list container retained; each item extends the current plugin DTO with PackageView fields and existing enabled/CAS/error fields. |
| `POST /api/admin/themes`, `POST /api/admin/plugins` | Existing raw ZIP upload; new ID only, return 201 PackageView. Existing ID returns 409 `package_already_installed`; it is never silently updated. |
| `PUT /api/admin/themes/package/{id_key}`, `PUT /api/admin/plugins/{id}/package` | Raw replacement ZIP, `If-Match: "pkg-<install_generation>"`; 200 PackageView. Manifest ID must match target; no downgrade prohibition, because owner-supplied ZIP may deliberately downgrade after compatibility validation. |
| `PUT /api/admin/themes/active` | `{theme_id: string}` with `If-Match: "theme-selection-<version>"`; 200 `{theme_id, selection_version, package_generation}`. Old `{revision_id}` input returns 410. |
| `POST /api/admin/plugins/{id}/enable`, `/disable` | Existing body retained; `If-Match: "<cas_version>"` (quoted integer) retained; 200 updated plugin DTO, with package generation included. Enabling a discovered valid folder registers it transactionally first. |
| `DELETE /api/admin/themes/package/{id_key}` | `If-Match: "pkg-<generation>"`, plus `X-Theme-Selection-Version` current integer to prevent active-selection races; 200 `{deleted:true, package_id, data_preserved:true, cleanup_pending:boolean}`. |
| `DELETE /api/admin/plugins/{id}` | `If-Match: "<cas_version>"` (quoted integer); disabled state required; same deletion receipt. No query defaults may turn ordinary delete into unregister. |
| `POST /api/admin/themes/package/{id_key}/unregister`, `POST /api/admin/plugins/{id}/unregister` | Explicit unregister operation, same CAS/inactive preconditions as delete; retain folder and return `{unregistered:true, files_preserved:true, data_preserved:true}`. Legacy `DELETE ...?delete_files=false` redirects behavior to this handler with a deprecation response header; new Delete always sends `delete_files=true` on legacy plugin routes. |
| `DELETE /api/admin/themes/{theme_id}/revisions/{revision_id}` | 410 in format 2; no filesystem mutation. Any revision-based activation/import selector similarly rejects the revision selector; template/options/import operations use current package ID/generation and otherwise preserve their existing DTOs. |
| `GET /theme/package/{id_key}/{path}` | Only validated/declared asset file, content digest query must match current digest; mismatched query returns 410 with `Cache-Control: no-store`; unknown path/ID is 404. Ordinary current asset has ETag/cache policy equivalent to baseline. |
| `GET /theme/{old_digest}/{path}` | Serve bytes only if alias allowlist and current hash match; expired known alias returns 410/no-store, unknown digest/path 404. Never redirect an old immutable URL to modified bytes. |

PackageView fields: `{package_id, id_key, kind, folder_slug, version, source_origin, availability, error_code, install_generation, content_digest, hrefs}`. `availability` for listed packages is ready/missing/invalid; discovered valid folder appears with generation 0 and `registered:false`, receives generation >=1 on registration, and must be revalidated under the package lock. Invalid discoveries have no trusted actions. PackageView also has `registered: boolean`; removed tombstones are excluded. `error_code` is a stable code such as `files_missing`, `manifest_invalid`, `identity_conflict`, `integrity_changed` or `recovery_required`; localized presentation is separate.

Retired revision response is HTTP 410 JSON `{code:"package_revision_retired", message:<localized text>, refresh_url:"/api/admin/themes"}`. Existing `ApiError(StatusCode, Cow)` and its text/plain response remain unchanged. Route-local package handlers return this JSON error, following existing specialized JSON errors. Extend only the API client refresh metadata parsing where necessary, preserving current message/code parsing. Guest/plugin media HTTP/API shapes are unchanged. Read-only unavailable lists remain available while individual package execution fails closed.

### 11. Backup versions, private recovery bundle and rollback fence

Normal encrypted archives keep the existing age/flat ZIP transport. Preserve `BackupManifestV1` and its deny-unknown-field validation unchanged. Add `BackupManifestV2` with all V1 fields plus `storage_format: 2`, and require `format_version=2`, `restore_policy_version=2`, schema >=0069. Dispatch by parsing only the format number first, then deserialize the strict matching DTO; reject unknown versions. V1 supports only already-supported legacy schemas <=0068/layout 1, not a V2 database disguised with V1 keys. The staged restore upgrades V1 to format 2; V2 directly restores format 2. Neither relaxes current archive count/size/schema limits.

V2 has its own file-kind enum: existing kinds plus `storage_metadata`; do not broaden the V1 enum. Original/thumbnail keys are `uploads/YYYY/MM/<safe-filename>` (distinct record kinds may not duplicate the same physical key). Package keys are `themes/<slug>/<safe-relative-file>` or `plugins/<slug>/<safe-relative-file>`. StorageMetadata keys are `storage/aliases.json` and `storage/migration-receipt.json`, restored to a rebased runtime migration directory. DB/config/secrets/language/quarantine keys retain their existing grammar. Month is 01–12, year is four digits in 0001–9999, names follow section 4, and all generic path/symlink defenses apply. Resolve files via DTO kind and validated keys, never by joining unvalidated manifest text. New backups omit regenerable variants and mark them pending on restore, but include the compatibility thumbnail; no duplicate thumbnail payload. Update the V2 verification receipt accordingly.

The pre-upgrade backup is a **separate private recovery bundle**, not a V1 archive with unsupported file kinds. `storage backup` creates a mode-0700 directory containing `db/main.sqlite` (consistent SQLite snapshot), copied `themes/`, `plugins/`, `uploads/`, `database/secrets/`, `config/`, `languages/`, `recovery-manifest.json` and `receipt.json`. It includes all inventoried history/unknown regular files within these roots; excludes prior backups, caches and unrelated runtime logs; any necessary unfinished-job staging is explicitly inventoried in raw pre-prepare mode. No symlink following. All files have restrictive permissions. The copier is bounded/streaming and refuses inadequate disk or destination inside a mutation root. It does not claim age encryption; secrets retain their existing encrypted storage representation and the bundle is private local recovery data.

Recovery manifest contains version 1, source root/DB identity, schema and migration checksums, source binary version/SHA, raw/prepared mode, UTC creation time and `{relative_key,size,sha256,permissions}` per file. Receipt contains `{version:1, backup_id, bundle_absolute_path, manifest_sha256, inventory_sha256, schema_version, source_identity, completed_at}`; validate every required payload, not only receipt text. A recovery command `storage recover-bundle --bundle <private-bundle-dir> --destination <new-root>` verifies every recorded payload, rejects nonempty/overlapping destinations, copies the old DB/layout to a fresh root and rebases external DB location via SitePaths; verify inventory before starting the old binary. A raw pre-prepare bundle resumes old jobs; a prepared bundle matches the final reviewed plan. The operator runbook explains that it is a recovery bundle, not importable through the normal backup UI. Normal V2 archive limits remain separate from recovery-bundle size limits, which are calculated from the actual inventory and available disk.

For rollback, avoid adding a global write counter to every writer: after the cutover DB transaction, while still offline, seal a full logical DB digest and file/config/secret inventory in the private run manifest. Canonical DB digest covers schema definitions and typed values from **every** application and SQLx table (including FTS shadow tables and sqlite_sequence), with columns in schema order and rows sorted by encoded typed row values; length-prefix blobs/text, encode integers exactly and floats by bit pattern, include duplicates, and stream external-sort if needed. Exclude no runtime/application table. Journal progress after sealing is file-only; verifier/status use read-only DB connections. Receipt stores digest algorithm version 1 and includes snapshot hashes. At rollback, re-lock the stopped site, verify journal authenticity/identity and recompute the same logical digest plus all managed file/config/secret hashes. Any difference, missing/unknown file, malformed/incomplete inventory, background write, DB maintenance change or uncertainty rejects automatic rollback. The fence deliberately rejects some safe cases rather than risk losing writes. No maintenance epoch or SQLite `data_version` is treated as a durable fence. After restart/startup, worker writes, cron/logs, session refresh and user changes all count; test each one. Successful managed writes therefore normally require restore-to-new-root recovery instead of in-place rollback.

## Alternatives Considered

- **Keep immutable package directories:** preserves online rollback, but not selected because live storage should use direct readable folders. Replacement uses short-lived transaction recovery and backup instead.
- **Keep two-character media shards:** scales directories predictably, but not selected because month directories are easier to inspect. Month folders trade a larger per-directory file count for simpler inspection; listing remains DB-paginated.
- **One subdirectory per image:** not selected; canonical and variants must be sibling files with `-thumbnail`/`-medium` etc.
- **Use only original filenames:** collisions and replacement ambiguity; add a stable per-asset token.
- **Expose calendar paths as static URLs:** bypasses existing media reference/publication checks; retain ID-based guarded routes.

## Non-Functional Requirements

- Keep Rust + SQLite single executable, current Wasmi/Boa isolation, host policies, CSRF/roles and pinned dependencies. All SQL remains in `storage/`; core validators remain pure; Admin HTTP goes through `api/client.ts`.
- File operations reject symlink/reparse traversal at every boundary and operate within configured roots. Name allocation is safe on case-insensitive Windows/macOS filesystems as well as Linux.
- Bound memory/copy buffers, do not load the full media library into RAM, and publish progress by bytes/items. Offline migration duration depends on library size; report estimates rather than promise zero downtime.
- Keep source/target file hashes and receipts, excluding secret contents. Never claim filesystem+SQLite atomicity; explicit journals and recovery close the gap.
- Folder tampering cannot bypass manifest capabilities, content-generation checks or C-SEC. Missing/corrupt packages fail closed for execution.
- Keep new `.rs/.ts/.tsx` files at <=600 LOC and honor existing ratchets; split modules by responsibility. No runtime/demo data enters Git.

## Detailed Implementation Plan

### Target Files to Create/Modify

Paths below are repository-relative, not links to files that do not yet exist. The exact expanded caller appendix below forms the production allowlist for grouped rows; include wiring files explicitly. Add a discovered architectural consumer only by updating this spec and its review record before implementing it.

| Files | Change and reason |
| --- | --- |
| `cms/migrations/0069_direct_package_and_calendar_media.sql` (new), `cms/migrations/README.md` | Additive current descriptors, format state and path columns/index; reserve schema budget. |
| `cms/crates/opendash-core/src/package_storage.rs` (new), `cms/crates/opendash-core/src/lib.rs`, `cms/crates/opendash-core/src/media/mod.rs`, `cms/crates/opendash-core/src/backup.rs` | Pure slug/calendar/path validation, media location types and versioned backup logical-key rules. |
| `cms/crates/opendash-server/src/storage/package_installations.rs`, `storage/storage_layout.rs` (new), `storage/mod.rs` | SQL for descriptors, format state, CAS, commit identities and read-only preflight access. |
| `cms/crates/opendash-server/src/package_fs/{mod,journal,recovery,read_gate}.rs` (new), `main.rs`, `paths.rs`, `operations.rs` | Same-volume publish/delete journals, coherent package reads, startup recovery and offline barriers. |
| `cms/crates/opendash-server/src/storage_migration/{mod,inventory,planning,copying,cutover,verification,rollback}.rs` (new) | Bounded offline conversion state machine; no SQL outside storage module. |
| `cms/crates/opendash-server/src/cli_storage.rs` (new), `cli.rs`, `cli_dev.rs`, `main.rs` | Prepare/plan/backup/migrate/status/verify/finalize/rollback/recover-bundle; read-only plan before normal migrator/startup. |
| `cms/crates/opendash-server/src/storage/theme/{mod,write,types}.rs`, `storage/theme/read/{mod,folder,list,activate_revision,delete}.rs`, `theme/{resolver,types}.rs`, `builtin_themes/mod.rs` | One current theme, direct install/fallback, no live revision writes or revision UI. |
| `cms/crates/opendash-server/src/storage/plugin/{mod,types,write,uninstall,folder_provenance}.rs`, `storage/plugin/read/{mod,folder,install_plugin_revision}.rs`, `plugin/manager/{folder_exec,lifecycle,install_confirm,types_cache,staged_commit,runtime_exec}.rs` | File execution for every origin, preserve user data on delete, retained generation tombstones, current descriptors and generation fences. |
| `cms/crates/opendash-server/src/plugin/manager/{owner_action,subscriptions}/`, `plugin/cron.rs`, `plugin/lifecycle_confirmation.rs`, `hooks/`, `cache.rs`, `l10n/registry.rs`, `dev_mode/watcher.rs` | Every worker/action/cron/render/locale consumer uses new fences and validated snapshots. |
| `cms/crates/opendash-server/src/media/{types,service,replace,delivery,variants}.rs`, `storage/media/{types,queries,variants,replace_jobs}.rs` | Calendar allocation, explicit locations, stable IDs and replacement transaction paths. |
| `cms/crates/opendash-server/src/media_lifecycle/reconcile/{tree_scan,delete_jobs,reconcile_ops,purge_and_diagnostics}.rs`, `storage/media_lifecycle.rs`, `storage/import/`, `media_video/` | Delete/reconcile/import/video resolve locations, preserve quarantine and no stale jobs. |
| `cms/crates/opendash-server/src/routes/{themes,plugin,media,public_content}/`, `routes/public.rs`, `app.rs`, `mcp/tools.rs` | Package-ID activation/list/delete, legacy endpoint responses and guarded media/asset URL resolution. |
| `cms/crates/opendash-server/src/storage/overrides/`, `storage/settings/theme_options/`, `storage/backup.rs`, `storage/restore.rs`, `backup_worker/service/snapshot_exec.rs`, `restore.rs`, `backup_archive.rs` | Current-theme snapshots/options; versioned inventory/archive restore and stage conversion. |
| `cms/admin/src/api/{themes,plugins,media}.ts`, `features/themes/{ThemesPanel,ThemeRevisionActions}.tsx`, `features/plugins/{PluginsPanel,InstalledPluginCard}.tsx`, `features/plugins/useAdminPlugins.ts`, `features/media/MediaDetailsPanel.tsx` | One card per package, remove revision picker, unavailable reasons and explicit Delete/unregister semantics. |
| `cms/l10n/{opendash.pot,vi.po}` | Translate new package/storage states and actionable errors. |
| `cms/crates/opendash-server/tests/ops/{storage_layout_migration,package_file_transactions}.rs` (new), `tests/ops.rs`, `tests/ops/{backup_restore_e2e,restore_failpoints,restored_startup,media_replace_and_lifecycle,media_delete_quarantine,media_reconcile}.rs` | Old/new/mixed inventories, transaction crash matrix, backup interoperability and media lifecycle regressions. |
| `cms/crates/opendash-server/tests/plugin/`, `tests/theme/`, `tests/site_media_seo/{responsive_media_variants,video_delivery}.rs`, `tests/{plugin,theme,site_media_seo}.rs` | Worker fences, activation/C-SEC, private/public media and video compatibility; include suites through existing roots. |
| `cms/scripts/direct_storage_e2e.py` (new), `cms/scripts/run-tests.py`, Admin package scripts only if required for test registration | Isolated browser journeys and meaningful changed-suite mapping, no unregistered tests. |
| `docs/{architecture/CMS_ARCHITECTURE,contracts/CORE_FOUNDATION,contracts/PLUGIN_ABI,contracts/M5_THEME_TEMPLATES,contracts/M6_PLUGIN_EXTENSIONS,contracts/M8_OPERATIONS_RELEASE,contracts/M8_WRITER_INVENTORY,designs/SITEMAP}.md`, `README.md`, `cms/README.md`, `cms/sdk/README.md` | Supersede only affected path/revision contracts when implementation passes, document new lifecycle/storage. |
| `docs/operations/storage-layout-migration.md`, `docs/verification/direct-package-and-calendar-media-storage.md` (new during implementation) | Operator migration/rollback runbook and actual SHA/check/receipt evidence. |

### Exact Existing Caller Allowlist

This is the expanded existing production caller set for the grouped rows above, from the baseline symbol/path audit. Each listed caller must stop interpreting a digest/revision as a live path: package consumers use `CurrentPackageSnapshot {package_id, install_generation, content_digest, root, validated_manifest}` and `OwnerFence`; media consumers use `MediaLocation {original_relative_path, thumbnail_relative_path, variants}` captured from the DB under the existing read gate. Descriptor SQL and fence reads use `storage/package_installations.rs`; no caller issues its own route SQL. Cache-only digest users keep the digest as a cache key. Pure content entry revision consumers retain entry history and only replace embedded package/media lookups. Do not mechanically rename unrelated entry revision identifiers.

```text
cms/admin/src/api/client.ts
cms/crates/opendash-server/src/app.rs
cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs
cms/crates/opendash-server/src/cache.rs
cms/crates/opendash-server/src/dev_mode/service.rs
cms/crates/opendash-server/src/dev_mode/types.rs
cms/crates/opendash-server/src/dev_mode/watcher.rs
cms/crates/opendash-server/src/error.rs
cms/crates/opendash-server/src/hooks/types/dispatch_async.rs
cms/crates/opendash-server/src/i18n_revisions.rs
cms/crates/opendash-server/src/l10n/registry.rs
cms/crates/opendash-server/src/media/replace.rs
cms/crates/opendash-server/src/media/service.rs
cms/crates/opendash-server/src/media_lifecycle/reconcile/reconcile_ops.rs
cms/crates/opendash-server/src/media_lifecycle/types.rs
cms/crates/opendash-server/src/media_video/mod.rs
cms/crates/opendash-server/src/plugin/manager/folder_exec.rs
cms/crates/opendash-server/src/plugin/manager/install_confirm.rs
cms/crates/opendash-server/src/plugin/manager/lifecycle.rs
cms/crates/opendash-server/src/plugin/manager/owner_action/actions.rs
cms/crates/opendash-server/src/plugin/manager/runtime_exec.rs
cms/crates/opendash-server/src/plugin/manager/staged_commit.rs
cms/crates/opendash-server/src/plugin/manager/subscriptions/lifecycle.rs
cms/crates/opendash-server/src/plugin/manager/subscriptions/registration.rs
cms/crates/opendash-server/src/plugin/manager/types_cache.rs
cms/crates/opendash-server/src/plugin/runtime/store_limits/runtime_exec.rs
cms/crates/opendash-server/src/public_context.rs
cms/crates/opendash-server/src/routes/builder.rs
cms/crates/opendash-server/src/routes/extensions/theme_layout.rs
cms/crates/opendash-server/src/routes/media/regenerate.rs
cms/crates/opendash-server/src/routes/media/replace.rs
cms/crates/opendash-server/src/routes/media/upload_and_read.rs
cms/crates/opendash-server/src/routes/operations/diagnostics.rs
cms/crates/opendash-server/src/routes/plugin/packages_and_lifecycle.rs
cms/crates/opendash-server/src/routes/plugin/settings_and_actions.rs
cms/crates/opendash-server/src/routes/plugin/types.rs
cms/crates/opendash-server/src/routes/public.rs
cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs
cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs
cms/crates/opendash-server/src/routes/public_content/index_home_render.rs
cms/crates/opendash-server/src/routes/public_content/pages_and_render.rs
cms/crates/opendash-server/src/routes/public_content/search_render.rs
cms/crates/opendash-server/src/routes/public_content/taxonomy_render.rs
cms/crates/opendash-server/src/routes/public_content/types.rs
cms/crates/opendash-server/src/routes/seo.rs
cms/crates/opendash-server/src/routes/themes/delete.rs
cms/crates/opendash-server/src/routes/themes/mod.rs
cms/crates/opendash-server/src/routes/themes/options_and_import.rs
cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs
cms/crates/opendash-server/src/routes/themes/packages_and_overrides/theme_functions_get_settings.rs
cms/crates/opendash-server/src/routes/themes/types.rs
cms/crates/opendash-server/src/storage/admin_extensions.rs
cms/crates/opendash-server/src/storage/backup.rs
cms/crates/opendash-server/src/storage/content/builtins/contenttypeapiitem.rs
cms/crates/opendash-server/src/storage/entries/fences_and_terms.rs
cms/crates/opendash-server/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs
cms/crates/opendash-server/src/storage/entry_lifecycle/validation_and_fences.rs
cms/crates/opendash-server/src/storage/fields/read/list_dynamic_options.rs
cms/crates/opendash-server/src/storage/fields/read/load_term_ref_hydration_map_in_conn.rs
cms/crates/opendash-server/src/storage/fields/types.rs
cms/crates/opendash-server/src/storage/import/mod.rs
cms/crates/opendash-server/src/storage/import/read/execute_sample_import_with_cutpoint.rs
cms/crates/opendash-server/src/storage/import/read/plan_sample_import.rs
cms/crates/opendash-server/src/storage/import/read/recover_orphaned_import_runs.rs
cms/crates/opendash-server/src/storage/import/read/sample_media_persistence.rs
cms/crates/opendash-server/src/storage/import/types.rs
cms/crates/opendash-server/src/storage/media/variants.rs
cms/crates/opendash-server/src/storage/menu/items_and_slots.rs
cms/crates/opendash-server/src/storage/menu/resolve_and_write.rs
cms/crates/opendash-server/src/storage/options_pages/values.rs
cms/crates/opendash-server/src/storage/overrides/candidates/list_studio_targets.rs
cms/crates/opendash-server/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs
cms/crates/opendash-server/src/storage/overrides/candidates/render_preview_part.rs
cms/crates/opendash-server/src/storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs
cms/crates/opendash-server/src/storage/overrides/mod.rs
cms/crates/opendash-server/src/storage/overrides/preview_context.rs
cms/crates/opendash-server/src/storage/overrides/preview_theme.rs
cms/crates/opendash-server/src/storage/overrides/public_render.rs
cms/crates/opendash-server/src/storage/overrides/resolve_2axis/render_public_builder.rs
cms/crates/opendash-server/src/storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs
cms/crates/opendash-server/src/storage/overrides/studio_preview.rs
cms/crates/opendash-server/src/storage/overrides/template_preview_data.rs
cms/crates/opendash-server/src/storage/page/read.rs
cms/crates/opendash-server/src/storage/page/types.rs
cms/crates/opendash-server/src/storage/page/write.rs
cms/crates/opendash-server/src/storage/patterns.rs
cms/crates/opendash-server/src/storage/permalinks/live_claims.rs
cms/crates/opendash-server/src/storage/permalinks/path_builders.rs
cms/crates/opendash-server/src/storage/permalinks/types/max_claims.rs
cms/crates/opendash-server/src/storage/plugin/read/folder.rs
cms/crates/opendash-server/src/storage/plugin/read/hook_subscriptions.rs
cms/crates/opendash-server/src/storage/plugin/read/install_plugin_revision.rs
cms/crates/opendash-server/src/storage/plugin/types.rs
cms/crates/opendash-server/src/storage/plugin/uninstall.rs
cms/crates/opendash-server/src/storage/plugin/write.rs
cms/crates/opendash-server/src/storage/plugin_projections/read/spawn_recompute_owner_projections_batched.rs
cms/crates/opendash-server/src/storage/plugin_projections/read/verify_public_og_media.rs
cms/crates/opendash-server/src/storage/public_content/entry_lookup.rs
cms/crates/opendash-server/src/storage/public_content/entry_render_meta.rs
cms/crates/opendash-server/src/storage/public_content/taxonomy_queries/media_is_referenced.rs
cms/crates/opendash-server/src/storage/restore.rs
cms/crates/opendash-server/src/storage/revisions/ref_cache.rs
cms/crates/opendash-server/src/storage/seo/home_seo.rs
cms/crates/opendash-server/src/storage/seo/route_validation/is_reserved_route_root.rs
cms/crates/opendash-server/src/storage/seo/route_validation/resolve_custom_or_redirect_path.rs
cms/crates/opendash-server/src/storage/seo/view_context/resolve_public_entry_path_in_tx.rs
cms/crates/opendash-server/src/storage/settings/theme_options/public_resolve.rs
cms/crates/opendash-server/src/storage/settings/theme_options/schema.rs
cms/crates/opendash-server/src/storage/sitemap.rs
cms/crates/opendash-server/src/storage/theme/read/activate_revision.rs
cms/crates/opendash-server/src/storage/theme/read/delete.rs
cms/crates/opendash-server/src/storage/theme/read/find_revision_by_id.rs
cms/crates/opendash-server/src/storage/theme/read/folder.rs
cms/crates/opendash-server/src/storage/theme/read/list.rs
cms/crates/opendash-server/src/storage/theme/types.rs
cms/crates/opendash-server/src/storage/theme/write.rs
cms/crates/opendash-server/src/storage/theme_tests/studio_revision.rs
cms/crates/opendash-server/src/storage/theme_tests/suite_01.rs
cms/crates/opendash-server/src/storage/theme_tests/suite_02.rs
cms/crates/opendash-server/src/template_sec/cache.rs
cms/crates/opendash-server/src/template_sec/policy/composition_cache.rs
cms/crates/opendash-server/src/theme/resolver.rs
```

Exact regression files extending grouped test rows (in addition to individual ops/media files already listed):

```text
cms/crates/opendash-server/tests/plugin/folder_async_cron_widgets.rs
cms/crates/opendash-server/tests/plugin/unified_js_runtime.rs
cms/crates/opendash-server/tests/plugin/pipelines_and_projections.rs
cms/crates/opendash-server/tests/plugin/render_hooks_cache.rs
cms/crates/opendash-server/tests/plugin/custom_routes.rs
cms/crates/opendash-server/tests/theme/responsive_media_helpers.rs
cms/crates/opendash-server/tests/theme/starter_typed_urls.rs
cms/crates/opendash-server/tests/theme/sample_import_dry_run.rs
cms/crates/opendash-server/src/storage/theme_tests/suite_01.rs
cms/crates/opendash-server/src/storage/theme_tests/suite_02.rs
cms/crates/opendash-server/src/storage/theme_tests/studio_revision.rs
cms/crates/opendash-server/src/storage/plugin/tests/s03_revision_tests.rs
cms/crates/opendash-server/src/storage/plugin/uninstall_tests.rs
cms/crates/opendash-server/src/routes/themes/tests/tests.rs
cms/crates/opendash-server/src/media/tests/tests.rs
```

New wiring/support files, explicitly additional to the first table: `cms/crates/opendash-core/src/backup_manifest_v2.rs`, `cms/crates/opendash-server/src/storage_migration/recovery_bundle.rs`, `cms/crates/opendash-server/src/storage_migration/snapshot_fence.rs`, `cms/crates/opendash-server/src/routes/themes/package_lifecycle.rs`, `cms/crates/opendash-server/src/routes/themes/package_assets.rs`. Split the already long backup/route modules into these named responsibilities while honoring ratchets; their public registrations are in the existing module roots listed above. `package_lifecycle.rs` owns the new current-package endpoints, `package_assets.rs` owns both asset URL resolvers, and `backup_manifest_v2.rs` owns only pure version-2 DTO/validation. No new SQL is placed in migration filesystem modules.

### Slice S01: Location contracts, inventory and schema

**Dependencies:** Owner approval of the detailed spec; reservation `0069` still free.

**File Ownership:** New core/storage location modules, additive migration, expanded caller manifest, CLI read-only plan, source/fixture inventory.

**Acceptance Criteria:** Old schema can be inspected without writes; schema budget verified; every path builder/fence consumer in the reviewed allowlist assigned to its new location/snapshot API; plan reports duplicate/case-fold collisions, missing sources, space and pending jobs; current content is unchanged.

**Rollback:** Revert code on feature; no production migration is run. Disposable fixtures may be recreated.

### Slice S02: Journaled direct package lifecycle

**Dependencies:** S01.

**File Ownership:** Package FS/recovery, theme/plugin storage/read/manager, generation/caches/locale/dev consumers.

**Acceptance Criteria:** ZIP/folder share direct execution; update/delete crash phases deterministic; only one active theme; multiple enabled plugins; no new revision rows; retained KV/options/secrets survive delete/reinstall; stopped worker cannot commit.

**Rollback:** Revert feature checkpoint; keep legacy sources untouched until migration acceptance.

### Slice S03: Calendar media lifecycle

**Dependencies:** S01.

**File Ownership:** Media service/storage, upload/read/replace/variants, video/import and delete/reconcile helpers.

**Acceptance Criteria:** Canonical and suffix variants share a month directory; stable IDs/URLs; no new shard/vN directories; coherent replace/regenerate races; pins/private media enforced; thumbnails do not collide; title/alt edits do not rename.

**Rollback:** Revert feature checkpoint; discard isolated test root only.

### Slice S04: Offline migration and rollback

**Dependencies:** S02, S03.

**File Ownership:** Migration modules, CLI/startup routing, storage layout SQL helpers and journals.

**Acceptance Criteria:** Plan/backup/convert/verify/finalize commands implement phases A–C; explicit conflicts; no unfinished legacy jobs; source bytes untouched until verified cleanup; resume/rollback idempotent at each journal boundary; no live demo writes.

**Rollback:** Exercise command rollback on fixtures with no post-cutover writes; otherwise restore a verified snapshot to another root.

### Slice S05: Backup/restore and compatibility consumers

**Dependencies:** S04.

**File Ownership:** Core backup rules, snapshot inventory, archive/restore/storage restore, theme/media URL adapters, blueprint and MCP/CLI consumers.

**Acceptance Criteria:** Pre-upgrade backups include folder plugins/history/secrets; old/new archives restore to new layout before READY; strict schema/path limits maintained; media URLs work without old files; asset aliases never serve changed bytes; recovery Safe Mode remains.

**Rollback:** Keep original archive immutable; delete only failed isolated staged restore roots through existing cleanup tooling.

### Slice S06: Admin and documentation

**Dependencies:** S02–S05.

**File Ownership:** Admin APIs/cards, i18n, contracts, operator runbook and test harness registration.

**Acceptance Criteria:** Revision controls gone; Delete requires inactive/disabled; unavailable package repair instructions; unregister distinguished from delete; migration instructions explain downtime, backup and finalization; contracts describe current install generations.

**Rollback:** Revert UI/docs checkpoint with matching API branch; do not expose mixed old/new clients.

### Slice S07: Verification, drift and feature delivery

**Dependencies:** S01–S06.

**File Ownership:** Integration/browser/failpoint coverage, verification record, SITEMAP closure and feature PR.

**Acceptance Criteria:** One final Tầng 1 pass, migration/failure matrix and scoped E2E evidence at the final feature SHA; focused drift review; one reviewable feature PR. No merge or live migration without the corresponding Owner instruction.

**Rollback:** Keep main unchanged; repair failures on feature. Do not label implemented/verified from design checks alone.

### Verification Plan

During intermediate S01–S06 only run Tầng 0 (`python3 cms/scripts/run-tests.py --check`; Admin `npm --prefix cms/admin run typecheck` when touched), then checkpoint commit. No intermediate test/build batch.

After all implementation slices, run one Tầng 1 batch:

```bash
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/direct_storage_e2e.py --help
git diff --check
```

The E2E driver must accept explicit isolated site root, binary and dynamic port; record its actual invocation and results, not only `--help`. Include real native/Chrome journeys for install/switch/update/delete/reinstall, JS+Wasm hooks/functions/cron, missing theme fallback, URL cache/private access and image/video lifecycle. Update changed-suite registration so the following matrix is actually executed in the final batch; narrow reruns only after relevant changes:

| Matrix | Required evidence |
| --- | --- |
| New site, old ZIP-only, folder-only and mixed site | Selected IDs, enabled intent, content/options/KV/secrets hashes and canonical bytes preserved. Multiple inactive versions and discovered-folder collisions reported. |
| Paths and names | Unicode/đ, empty/long/reserved filenames, random-token and case-fold collisions, same stem across formats, month/timezone boundaries, changed timezone, invalid old dates and external DB path. |
| Media | Small/transparent/WebP input, thumbnail alias, replaced format, deduplicated upload, MP4 range, stale regenerate, pinned delete, quarantine/resume, drafts/private URLs never public. |
| Crash/fault injection | Before/after each rename, fsync, DB commit and cleanup; disk full, permission loss, Windows locked file, truncated journal, source drift. Repeated resume/finalize/rollback cannot lose source or overwrite unknown files. |
| Package concurrency | Requests during switch/update, in-flight Wasm/JS writes, cron/action confirmations and locale/render caches; only matching generation commits. |
| Compatibility | Old media URLs unchanged; known embedded paths handled; old immutable theme asset URL never returns new bytes; retired Admin revision API returns 410. |
| Backups/restores | Real supported old and new archives, disabled plugins/folder plugins, missing files, malicious paths/schema, cancelled restore, partial variants; READY only after migration validation. |
| Cleanup and rollback | No live package revision/shard/vN trees after clean finalize; no BLOB executable use; empty legacy rows; compact receipts retained; post-cutover writes block automatic rollback. |

Run one focused EGM drift pass before the feature PR; update docs indexing after documentation changes. Tầng 2 remains a release-batch activity, not a mandatory extra pass here. Tests and live conversion are **NOT RUN** during spec drafting.

*Drafted with EGM; approved product direction captured separately from detailed specification approval.*

## Implementation evidence

Feature code is committed on `feat/direct-site-storage`. The [verification record](../verification/2026-11-30-direct-storage.md) lists actual checks, migration/archive receipts, retained data and platform limits. The [focused drift report](../../.agents/research/2026-11-30_DRIFT_REPORT.md) records private-format choices, compatibility aliases and conservative embedded-path handling. These are as-built author notes for Owner review, not additional approval or a claim that the live site was migrated. The spec remains Approved pending the feature's review/merge gate.
