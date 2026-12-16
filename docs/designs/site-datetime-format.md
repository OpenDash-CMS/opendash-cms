# Site-Wide Date & Time Format Settings (Settings → General, Public SSR & Admin)

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Approved By:** Owner
- **Approval Evidence:** Chat approval 2026-12-03
- **Goldfish Review:** Lightweight (scoped settings + formatting)
- **Date:** 2026-12-03
- **Migrations:** `0070_site_datetime_format.sql`

## 1. Overview

Add global `date_format` and `time_format` configuration to `site_general_settings` (Settings → General) and use it consistently across both **Public SSR** (Rust) and **Admin UI** (React) without modifying any stored UTC timestamps.

### Supported Presets

- **Date format (`date_format`):**
  - `dmy_slash` (default): `DD/MM/YYYY` (e.g. `03/12/2026`)
  - `dmy_dot`: `DD.MM.YYYY` (e.g. `03.12.2026`)
  - `mdy_slash`: `MM/DD/YYYY` (e.g. `12/03/2026`)
  - `iso_date`: `YYYY-MM-DD` (e.g. `2026-12-03`)
  - `mdy_long`: Full date (`3 tháng 12, 2026` / `December 3, 2026`)
  - `short_month`: Short month (`3 Thg 12, 2026` / `Dec 3, 2026`)
- **Time format (`time_format`):**
  - `h24` (default): `HH:MM` (e.g. `14:30`)
  - `h12`: `h:MM AM/PM` (e.g. `2:30 PM`)
  - `h24_seconds`: `HH:MM:SS` (e.g. `14:30:05`)

## Detailed Implementation Plan

### Slice S01 — Design Spec, Migration `0070` & Backend Settings API
- **Dependencies:** None
- **File Ownership:** `cms/migrations/0070_site_datetime_format.sql`, `cms/crates/opendash-server/src/storage/settings/general.rs`, `cms/crates/opendash-server/src/routes/settings.rs`, `cms/crates/opendash-server/src/routes/dashboard.rs`
- **Acceptance Criteria:** `date_format` and `time_format` columns added, validated, persisted, and exposed via General Settings, `AdminI18nBootstrap`, and `site-context`.
- **Rollback:** Revert migration `0070` and backend struct/route changes.
- Add `cms/migrations/0070_site_datetime_format.sql` adding `date_format` (`'dmy_slash'`) and `time_format` (`'h24'`) to `site_general_settings`.
- Extend `GeneralSettings`, `GeneralSettingsInput` (optional fields for backwards compatibility), `SaveOutcome`, and `AdminI18nBootstrap` in `cms/crates/opendash-server/src/storage/settings/general.rs`.
- Expose `date_format` and `time_format` in `routes/settings.rs` (`general_put` error mapping) and `routes/dashboard.rs` (`site_context_get`).

### Slice S02 — Unified Public SSR Date & Time Formatting (Rust)
- **Dependencies:** S01
- **File Ownership:** `cms/crates/opendash-server/src/content_render/date_format.rs`, `cms/crates/opendash-server/src/template_sec/`, `cms/crates/opendash-server/src/page/blocks_entry*.rs`, `cms/crates/opendash-server/src/builtin_blocks/entry-meta/block.json`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/post-card-layout/block.json`
- **Acceptance Criteria:** Public SSR blocks and `| date_format` filter format dates and times using the site's `date_format` and `time_format` presets.
- **Rollback:** Revert SSR formatter and block default changes.
- Extend `DateFormatPreset` (`DmyDot`, `MdySlash`, `parse_opt`) and add `TimeFormatPreset` + `format_time_with_preset` + `format_temporal_field_with_time` in `content_render/date_format.rs`.
- Add `date_format` and `time_format` to `RenderFormattingConfig` (`template_sec/policy/types.rs`) and `BuilderRenderContext`.
- Update `filter_date_format` (`scalar_filters.rs` + `environment.rs`) to use site `date_format` / `time_format` when no explicit strftime format is passed.
- Update `core/entry-meta` (`blocks_entry.rs` + `block.json`), `core/entry-field` (`blocks_entry_field.rs`), and `opendash-starter` `post-card-layout/block.json` to default to `site_default`.

### Slice S03 — Admin Settings UI & Unified Admin Date/Time Helpers
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/api/{settings,dashboard}.ts`, `cms/admin/src/types.ts`, `cms/admin/src/i18n/{index.tsx,format.ts}`, `cms/admin/src/features/system/{GeneralDateTimeFields.tsx,GeneralSettingsPanel.tsx}`, `cms/admin/src/features/`
- **Acceptance Criteria:** Settings → General exposes Date format and Time format selects with live preview, and Admin timestamp displays use `formatSiteDateTime`.
- **Rollback:** Revert Admin UI and `i18n/format.ts` changes.
- Update `settings.ts`, `types.ts`, `dashboard.ts`, and `i18n/index.tsx` with `timezone`, `date_format`, `time_format`.
- Implement `parseSiteTimestamp`, `formatSiteDate`, `formatSiteTime`, and `formatSiteDateTime` in `cms/admin/src/i18n/format.ts` matching Rust's presets.
- Extract `GeneralDateTimeFields.tsx` for Settings → General with live preview.
- Update Admin display call sites (`EntrySiteDate.tsx`, `ActivityHistoryPage.tsx`, `ActivityBellButton.tsx`, `media/library/format.ts`, `userAccountHelpers.ts`, `revisions/types.ts`).

### Slice S04 — Tests, Tier 1 Verification & Feature PR
- **Dependencies:** S01, S02, S03
- **File Ownership:** `cms/crates/opendash-server/src/content_render/date_format.rs`
- **Acceptance Criteria:** All Tier 1 checks and `run-tests.py --changed` pass; 1 Feature PR opened.
- **Rollback:** Close PR and remove worktree.
- Add Rust unit tests for `date_format` and `time_format` formatting.
- Run full Tier 1 verification and open 1 Feature PR.

### Verification Plan
- `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
- `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
- `python3 .agents/scripts/check-agent-artifacts.py`
- `cargo fmt --manifest-path cms/Cargo.toml --all --check`
- `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
- `npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:media-preview`
- `python3 cms/scripts/run-tests.py --changed`
- `git diff --check`
