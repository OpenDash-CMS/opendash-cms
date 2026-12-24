# OpenDash Public Admin Bar — Complete Route Coverage & Dynamic Parts (`public-admin-bar-complete`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "có. bạn làm đi" in chat on 2026-12-02
**Goldfish Review:** Exempt (Owner-requested completion of PR #659 Public Admin Bar)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Completes the 0-JS, cache-safe WordPress-style Public Admin Bar introduced in PR #659 across **all** public HTML routes (`/`, Single, Page, CPT, Archive, Taxonomy, Search, 404, and localized `/{locale}/...`), dynamically listing the active template + all rendered `part:*` components on the page and providing `Edit` + `Edit in Studio` links for entries.

## Goals & Non-Goals

- **Goals:** Dynamic `rendered_parts` tracking in `PublicCompositionBudget`; `PublicAdminBarContext` attached via `Response::extensions_mut()` on all public HTML renderers; `maybe_inject_admin_bar` wired on both `/` and the catch-all/fallback public handler; `Edit in Studio` link for `admin` on entries.
- **Non-Goals:** 0 SQL migrations, 0 new dependencies, 0 inline `<script>`, 0 Page Cache pollution.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/crates/opendash-server/src/storage/overrides/public_render.rs`
- `cms/crates/opendash-server/src/storage/overrides/resolve_2axis/render_public_builder.rs`
- `cms/crates/opendash-server/src/routes/public_content/{admin_bar.rs,index_home_render.rs,taxonomy_render.rs,search_render.rs,pages_and_render.rs,assets_and_sitemap/render_entry_response_with_cache.rs}`
- `cms/crates/opendash-server/src/routes/public.rs`

### Slice S01: Track Rendered Parts & Attach `PublicAdminBarContext`
- **Dependencies:** None
- **File Ownership:** `public_render.rs`, `render_public_builder.rs`, `render_entry_response_with_cache.rs`, `index_home_render.rs`, `taxonomy_render.rs`, `search_render.rs`, `pages_and_render.rs`
- **Acceptance Criteria:** `PublicCompositionBudget::record_rendered_part` records deduplicated `part_key`s; every public HTML renderer attaches `PublicAdminBarContext` to `Response::extensions_mut()`.
- **Rollback:** Revert S01 commit.

### Slice S02: Wire All Public Entry Points & Enhance Bar Links
- **Dependencies:** S01
- **File Ownership:** `admin_bar.rs`, `public.rs`
- **Acceptance Criteria:** `maybe_inject_admin_bar` reads `Response::extensions()` and runs on both `/` and catch-all/fallback public routes; `admin` sees `Edit`, `Edit in Studio`, and `Edit Templates` with dynamic `used_parts`; `editor` sees `Dashboard` and `Edit`.
- **Rollback:** Revert S02 commit.

### Verification Plan
- **Tier 1:** `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --check`, `cargo test ... routes::public_content::admin_bar`, `git diff --check`.
