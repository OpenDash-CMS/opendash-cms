# OpenDash CMS Test & Demo Fixtures (`cms/fixtures/`)

## Overview

Deterministic, synthetic, and baseline fixtures supporting SQLite migration upgrade tests and M7 media verification. None of these fixtures contain production credentials, personal data, or third-party proprietary media.

Directory index:
- `baseline_0001.sqlite` (`1,724,416` bytes): Squashed V1 baseline SQLite database matching [`0001_v1_baseline.sql`](../migrations/0001_v1_baseline.sql) (`_sqlx_migrations` version `1` with matching SHA-384 checksum + Format-2 `site_storage_layout` and core schema tables); managed by [make_baseline_fixture.py](../scripts/make_baseline_fixture.py) and consumed by Rust upgrade/restore integration tests ([storage/search/tests/migration_and_restore.rs](../crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs) and [tests/content/field_groups.rs](../crates/opendash-server/tests/content/field_groups.rs)).
- [storefront-demo](./storefront-demo/README.md): Deterministic `SiteBlueprintV1` fixture (`blueprint.json`) pairing built-in `opendash-storefront` with English USD commerce demo products and shipping/promo defaults.
- [m7](./m7/README.md): Synthetic MP4 (`video-avc-aac.mp4`) for M7 media upload and `Range 206` delivery tests.
- `opendashcms-site` *(moved to `OpenDash-CMS/opendashcms-website` `site-content/`)* and `starter-blog` *(retired to Git history in `v0.3.0`; built-in `opendash-starter` (`v3.0.0`) is pre-installed and active on cold boot without demo content seeding)*.

## Invariants

- **Read-Only Source Fixtures:** Tests and scripts copy `baseline_0001.sqlite` or read `m7/video-avc-aac.mp4` into temporary/gitignored `OPENDASH_SITE_ROOT` directories—never mutating committed fixtures in place.
- **Zero Production Secrets:** No TLS keys, `.odbackup.age` archives, or passphrases are committed.
- **Compiled Schema Budget:** M8 restore limits are validated directly against the live Rust test `storage::restore::budget_tests::compiled_schema_budget` (`505` `sqlite_master` rows / `402` non-internal objects within the `1,024` budget across `0001_v1_baseline.sql` + `0002_commerce_wave3_wishlist_flash_sales.sql`).

## Verification

```sh
python3 cms/scripts/make_baseline_fixture.py --verify
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture
```
