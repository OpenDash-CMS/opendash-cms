# SQLite Migrations (`cms/migrations/`)

## Overview

`cms/migrations/` holds the squashed V1 baseline SQLite schema for OpenDash CMS ([`0001_v1_baseline.sql`](0001_v1_baseline.sql)), consolidated cleanly from the pre-V1 schema history (`0001`–`0086`, omitting historical `import_runs` and locking fresh sites to Format 2 `direct` package / calendar media storage). All migrations are embedded in leaf crate [`opendash-migrations`](../crates/opendash-migrations/src/lib.rs) via `sqlx::migrate!("../../migrations")` and applied in [`opendash_engine::storage::init_db`](../crates/opendash-engine/src/storage/mod.rs).

| Migration | Primary Tables & Schema Objects |
| --- | --- |
| [`0001_v1_baseline.sql`](0001_v1_baseline.sql) | Complete V1 schema: core auth (`users`, `sessions`, `password_reset_tokens`, `auth_login_challenges`, `admin_api_tokens`, `oauth_*`), content/builder/taxonomies (`content_types`, `content_entries`, `content_field_groups*`, `taxonomy_*`, `entry_*`, `entry_search_fts` FTS5), themes/plugins (`installed_packages`, `site_storage_layout` defaulted to `format = 2`, `runtime_*` views over `installed_packages`, `theme_*`, `plugin_*`, `template_overrides`, `site_menus*`), SEO/permalinks/sitemaps (`site_permalink_settings`, `permalink_route_*`, `seo_*`, `sitemap_*`, `manual_redirects`, `not_found_logs`), media/ops (`media_assets` calendar paths + `media_variants`, `operation_jobs`, `maintenance_generation`), i18n/options/contact (`site_locales*`, `site_*_settings`, `site_global_option_*`, `contact_*`), and commerce (`customers*`, `commerce_*`), plus all integrity/sitemap triggers and default seed rows. |

## Interface

- **Embedded migrator:** [`storage/mod.rs:init_db`](../crates/opendash-engine/src/storage/mod.rs) configures `SqliteConnectOptions` (`create_if_missing(true)`, `foreign_keys(true)`, `SqliteJournalMode::Wal`, `busy_timeout(5s)`), runs preflight checks, executes `opendash_migrations::migrator().run(&db)`, and seeds core blocks.
- **Pre-migration hook:** [`storage/content.rs:preflight_builtin_key_collisions`](../crates/opendash-engine/src/storage/content/mod.rs) validates built-in `post`/`page` descriptor keys before SQLx applies [`0001_v1_baseline.sql`](0001_v1_baseline.sql).
- **Post-migration seed:** [`storage/page.rs:ensure_embedded_core_blocks`](../crates/opendash-engine/src/storage/page/mod.rs) upserts `core`-owned rows in `builder_block_definitions`.
- **Release manifest tracking:** [`build-release-linux.sh`](../scripts/build-release-linux.sh) hashes every `cms/migrations/*.sql` file into `release-manifest.json` (`migration_checksums`), and [`storage/upgrade_checks.rs`](../crates/opendash-engine/src/storage/upgrade_checks.rs) rejects pre-squash databases cleanly.

## Invariants

- **Immutable applied migrations:** Never edit SQL content or change line endings (LF) of committed migration files; SQLx verifies SHA-384 checksums in `_sqlx_migrations` against embedded bytes.
- **Monotonic numbering:** Every new schema change after [`0001_v1_baseline.sql`](0001_v1_baseline.sql) must be added as the next sequential `NNNN_<snake_case>.sql` file (`0002_*` onward).
- **Pre-existing ownership safety:** `preflight_builtin_key_collisions` must run before [`0001_v1_baseline.sql`](0001_v1_baseline.sql) so user/theme/plugin-owned `post`/`page` descriptors are never overwritten during bootstrap.
- **Database integrity enforcement:** Triggers (`content_entries_core_insert_draft`, `taxonomy_terms_parent_*`, `content_entries_pattern_private_*`, `content_entries_mark_has_been_published_*`, `*_locale_*`, and `sitemap_*`) enforce domain invariants at the SQLite layer alongside `PRAGMA foreign_keys = ON`.
- **Storage layering:** All runtime SQL queries (`sqlx::query*`) against these tables belong in `cms/crates/opendash-engine/src/storage/`, per [CORE_FOUNDATION.md](../../docs/contracts/CORE_FOUNDATION.md).

## Side Effects

- Running `init_db` creates the parent database directory if absent, initializes or upgrades the SQLite file (`opendash.sqlite`) with WAL/SHM journal files, creates/updates `_sqlx_migrations`, and inserts/updates `core` rows in `builder_block_definitions`.

## Verification

Run from the repository root:

```powershell
python3 cms/scripts/make_baseline_fixture.py --verify
python3 cms/scripts/e2e/commerce/commerce_upgrade_check.py
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture
```
