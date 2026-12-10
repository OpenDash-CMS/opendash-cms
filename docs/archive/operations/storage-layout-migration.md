# Direct package and calendar media migration

This runbook applies to storage format 2. See the [design](../../designs/direct-package-and-calendar-media-storage.md) for compatibility and data-preservation rules. An application upgrade does not silently migrate website files. The new binary refuses normal format-1 startup and explains the required offline commands.

## Before starting

Use a verified clone first. Stop the website process; every storage command acquires the same site/database locks as the server. Keep the old binary and enough disk space for the full recovery bundle and all selected files again. Recovery bundles are private local directories, not encrypted downloadable backup archives. Preserve their restrictive permissions and keep them outside website mutation roots. Do not discard the original backup after conversion.

Use an absolute site root. If SQLite is outside it, pass `--db-path /absolute/path/database.sqlite` to every command. The DB override must identify the same source for plan, backup, migration and verification.

## Prepare and review

Create a raw safety bundle before recovering unfinished jobs:

```bash
opendash storage backup --site-root /sites/example --raw-pre-prepare --destination /recovery/example-raw
opendash storage prepare --site-root /sites/example --safety-receipt /recovery/example-raw/receipt.json
opendash storage plan --site-root /sites/example --output /recovery/example-plan.json
```

`plan` reads the DB without applying migrations. Review its selected theme/plugin versions, original-to-new file paths, warnings and conflicts. The active theme's exact version and each plugin's current version are preserved. For inactive themes, the plan selects the highest semantic version. A duplicate identity, unknown destination or incomplete selected package blocks conversion. Resolve source conflicts and create a new plan; never hand-edit generated hashes to suppress an integrity failure. `--selections /recovery/choices.json` can select an existing theme revision ID per package ID.

If preparation is interrupted and its original receipt no longer matches the recovered source, keep that bundle, create another raw safety bundle of the interrupted state, then resume prepare and re-plan. Never start recovery without a complete verified safety copy.

## Back up, convert and verify

```bash
opendash storage backup --site-root /sites/example --plan /recovery/example-plan.json --destination /recovery/example-prepared
opendash storage migrate --site-root /sites/example --plan /recovery/example-plan.json --backup-receipt /recovery/example-prepared/receipt.json
opendash storage status --site-root /sites/example
opendash storage verify --site-root /sites/example --run RUN_ID
```

Use the emitted `run_id`. A stale plan or a damaged/unrelated backup is rejected. The migration copies and verifies files before switching the DB. Media IDs and guarded `/media/<id>/...` URLs remain unchanged; files use calendar directories and suffix names. Theme/plugin files use direct package folders. Original selected canonical bytes are copied without recompression. KV, options, custom fields, content, layouts and secrets are retained.

After an interruption, repeat the same `migrate` command with the same plan/receipt. Completed copies are checked and reused. Do not remove migration journals or rename directories manually. A server does not start on an unverified partial conversion.

## Accept and clean up

Check the clone's public pages, theme assets, Admin, JS/Wasm plugins, media privacy and backup restoration. Then convert the intended site during an offline window. Before new writes, verify and finalize:

```bash
opendash storage finalize --site-root /sites/example --run RUN_ID
```

This removes inventoried obsolete revision/shard files and empties their legacy DB history, preserving current package descriptors and generation tombstones. Unknown legacy media must be reconciled explicitly. Interrupted cleanup can be repeated. Keep the backup; finalization does not provide an online version-history catalog.

After starting the new server, copied files should not be renamed by hand. Display-name/title/alt edits do not move media. Theme/plugin updates use the package's update action and optimistic generation checks. Delete requires an inactive theme/disabled plugin and preserves user data. The protected Starter is the fallback theme.

## Rollback and independent recovery

Before finalization, automatic offline rollback is permitted only if the sealed DB and managed file inventory prove there were no persistent changes since cutover:

```bash
opendash storage rollback --site-root /sites/example --run RUN_ID
```

Sessions, background writes, plugin actions and content edits may invalidate rollback. The command refuses uncertainty rather than overwrite changed data. After finalization or later writes, recover the complete snapshot into a new root:

```bash
opendash storage recover-bundle --bundle /recovery/example-prepared --destination /sites/example-recovered
```

Verify the recovered root before using the matching old binary. Replacing only the executable is not a rollback. A raw bundle may contain unfinished jobs; the old binary's normal recovery must complete those. Never run an old binary against the migrated DB or point a recovery process at the live source site's root.

## Archive compatibility and limits

Downloadable backups use strict version-1 or version-2 manifests with the same bounded encrypted transport. Version 2 records direct folders and calendar originals/thumbnails; regenerable variants may be rebuilt. Supported old archives are converted inside an isolated restore root before READY and remain in recovery Safe Mode. A missing required payload is an error, not a reason to drop data.

Offline inventory is bounded to 10,000 media assets / 100,000 files, and journals retain the existing 8 MiB JSON read limit. Regular encrypted archives retain the existing count/size/schema caps. The CLI checks destination free space before backup/copy (including a 64 MiB reserve), and rejects journals larger than 8 MiB before publishing them. Check reported limits and disk space before proceeding; a larger library needs a separately designed streaming-plan extension rather than bypassing limits.

## Embedded paths and unknown files

The plan audits database text and selected theme text files for legacy local paths. Existing ID-based `/media/<id>/...` URLs stay unchanged. Recorded old theme digests, including folder runtime digests, remain guarded byte-checked aliases. Unsupported theme digests and direct `/uploads/...` paths are reported with the exact URL and source location and block conversion. Correct those references on the legacy site, then create a fresh plan and prepared backup. The converter does not rewrite opaque HTML/JSON/SQL strings automatically.

Finalization distinguishes DB-owned legacy files from merely inventoried files. Unknown files under old revision, shard or variant trees remain untouched and block cleanup until explicitly reconciled. A file added or changed while a run is interrupted blocks resume/rollback unless it is a temporary copy durably owned by that run.

## Package cleanup and unregister

If a mutation reports `cleanup_pending`, release file locks and restart to retry journal recovery. A pending package journal blocks another update/delete/enable transition of that package; do not remove the journal to bypass that guard. Unexpected entries in its transaction directory are preserved and require explicit reconciliation with a full backup available.

Unregister is distinct from deleting files. Advanced clients use `POST /api/admin/themes/package/<id_key>/unregister` with package If-Match and `X-Theme-Selection-Version`, or `POST /api/admin/plugins/<id>/unregister` with plugin CAS If-Match. The package must be inactive/disabled. Its folder and owner data remain; selecting/enabling that discovered folder registers a new monotonic generation. Legacy `DELETE ...?delete_files=false` reports a deprecation header. Normal Delete removes the package folder while retaining owner data.
