# OpenDash English Default Localization (`en`)

- **Status:** Approved
- **Owner:** Orion
- **Approved By:** Owner
- **Approval Evidence:** Owner chat directive 2026-12-02 ("làm trọn đi")
- **Goldfish Review:** N/A (Owner fast-track localization standardization)
- **Reserved Migration:** `0070_english_default_locale_and_labels.sql`

## Goal

Standardize English (`en`) as the default source language across all built-in CMS defaults, core blocks (`builtin_blocks/*/block.json`), built-in starter theme (`builtin_themes/opendash-starter`), example themes/plugins, and fresh database installations, while preserving Vietnamese (`vi`) translations in `.po` catalogs and existing user-customized databases.

## Detailed Implementation Plan

### S01 — Spec, Migration `0070`, Built-in Content Labels & Locale Defaults
- Reserve and add `cms/migrations/0070_english_default_locale_and_labels.sql` to switch fresh untouched installs (`users`, `content_entries`, `taxonomy_terms` all empty) from `vi` to `en` and update untouched `post`/`page` labels to `Posts`/`Pages`, `Content`, `Featured Image`.
- Update Rust built-in labels (`contenttypeapiitem.rs`, `entry_view.rs`, `search_view.rs`, `search_blocks.rs`, `document_compose.rs`) to default to English.

### S02 — Translate All Built-in Core Blocks (`builtin_blocks/*/block.json`)
- Translate all Vietnamese `label`, `description`, `help`, `placeholder`, `options[].label`, and `default` string values in `cms/crates/opendash-server/src/builtin_blocks/*/block.json` to English without altering schema keys.

### S03 — Built-in Starter Theme & Example Themes/Plugins
- Set `"default_locale": "en"` and translate Vietnamese UI/seed/pattern strings to English in `cms/crates/opendash-server/src/builtin_themes/opendash-starter/` and `cms/examples/themes/opendash-starter-theme/` (keeping `*-vi.po` catalogs intact).
- Translate Vietnamese strings in `cms/examples/plugins/rust-seo-plugin` and `cms/examples/plugins/sample-plugin` to English.

### S04 — Rust Error Strings Audit & Guard in `check-i18n.mjs`
- Audit `routes/public_content/*.rs` for any remaining user-facing Vietnamese strings.
- Extend `cms/scripts/check-i18n.mjs` to scan `builtin_blocks/*/block.json`, `builtin_themes/opendash-starter/theme.json`, and `builtin_themes/opendash-starter/patterns/*.json` for hardcoded Vietnamese diacritics.

### S05 — Tier 1 Verification & Feature PR
- Run `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --check`, `check-i18n.mjs --strict`, `run-tests.py --changed`, and `git diff --check`.
- Open 1 Feature PR (`feat/english-default-l10n`).

### Verification Plan
- `python3 cms/scripts/run-tests.py --check` (Tier 0 between slices).
- Full Tier 1 checks + `node cms/scripts/check-i18n.mjs --strict` + `python3 cms/scripts/run-tests.py --changed` at S05.
