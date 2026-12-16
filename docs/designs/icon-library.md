# OpenDash icon library and theme registration

* **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
* **Approved By:** Owner
* **Approval Evidence:** Owner chat 2026-12-12 “Duyệt, áp dụng cả 8 đề xuất vào đặc tả rồi triển khai T13 đi.”
* **Goldfish Review:** design_critic and implementation_readiness, 2026-12-12, 6 Major and 2 Nit accepted
* **Date:** 2026-12-12
* **Branch:** `feat/icon-library`
* **Baseline:** `a7b19b2a`

## Overview

Editors should be able to search for a consistent icon by task in Vietnamese or English and see the same artwork in the picker, preview and published site. Theme authors should be able to add original artwork to that picker by installing a theme. Switching themes must preserve saved field values.

## Problem Statement

The current [Rust catalog](../../cms/crates/opendash-core/src/icons.rs) and [Admin catalog](../../cms/admin/src/fields/icons.ts) each define 50 icons. Commerce, shipping, payments and support have gaps. The [picker](../../cms/admin/src/fields/controls/VisualControls.tsx) searches names. The [Builder endpoint](../../cms/crates/opendash-server/src/routes/builder.rs) appends the active theme's sanitized SVGs. The renderer resolves custom artwork first. The picker looks up the selected core name first. A collision can show two choices under one name and inconsistent previews. There is no dedicated icon filter in the current theme scripting contract.

The [authoring guide](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md) shows a named class parameter. On a 0.3.0 runtime the validator accepted that spelling but preview and public rendering failed. The [helper](../../cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs) accepts the second argument positionally. Reproduce against the branch baseline for regression evidence. Cover both spellings and require consistent validation and rendering diagnostics.

## Goals and scope

- Provide a coherent 24-unit outline collection, including commerce, navigation, editorial, account, communication, delivery and service icons. Cover common tasks with an explicit checklist and review at 16, 20, 24 and 32 px.
- Keep existing names, the icon field format, offline operation and the existing theme icons directory. Offer Vietnamese and English keywords, categories and source filters. Ensure keyboard operation and accessible labels.
- Preserve geometry validation and limits. Display only one resolved entry per name. Test collisions, switching themes, missing icons and the same saved value across previews.
- Avoid remote assets at runtime. Keep Admin shell controls independent of theme artwork. Exclude a general SVG editor and third-party brand packs.

## Alternatives considered

Use declarative metadata only. Resolve collisions before expanding the library. Pin lucide-static 0.468.0 (ISC and Feather MIT) with artifact integrity in sources.json. Preserve existing names and geometry.

## Proposed contract for T13

See the [development roadmap](theme-development-master-plan.md). Keep this feature independent of the Commerce branches. No migration or plugin ABI change.

Start with at least 200 distinct Core icons including the 50 existing names. Aliases do not count. Target 30 navigation/actions, 25 catalog/cart, 20 inventory/delivery, 15 payments/promotions, 20 account/security, 20 contact/support, 20 editorial/media, 15 services, 20 status and 15 interface controls. Treat these as planning targets. Evaluate Lucide as an outline source. Before importing artwork, record upstream version, license, attribution and any exceptions. Exclude unverified brand marks. Keep old geometry unless reviewed explicitly.

Use existing icons/*.svg discovery with an optional top-level icons.json map keyed by validated filename stem. Example for icons/shop-gift.svg:

```json
{"shop-gift":{"label":{"vi":"Quà tặng","en":"Gift"},"category":"commerce","keywords":["quà","gift"]}}
```

File names remain the saved identifiers. No raw SVG, remote URL or executable fields in metadata. Missing metadata falls back to the stem. Bound metadata to 128 KiB, labels to 80 characters and keywords to 16 per icon with 48 characters each. Reject invalid new metadata with a path diagnostic during validation. On existing installations ignore malformed metadata and retain valid SVG discovery. Verify package and write-file allowlists before introducing this optional file. A JS filter adds execution, caching and preview differences without a demonstrated dynamic requirement. Defer it and do not advertise it in skills.

### Resolution

Use the theme being previewed, otherwise the active theme. Resolve valid theme SVG first, then Core, then an explicit unavailable state in Builder and no injected markup on public pages. Keep the saved name intact. Show one entry per name, attributed to the effective source, with an override indicator. Recommend prefixed names to avoid accidental collisions. Admin shell icons remain Core only. Invalidate derived catalogs on theme, metadata, SVG or version changes. Never serve a preview catalog from the active theme cache.

## Detailed Implementation Plan

### Slice S01 — Shared catalog

- **Dependencies:** Existing Core names and geometry policy, reviewed source licenses.
- **File Ownership:** cms/crates/opendash-core/src/icons.rs, cms/admin/src/fields/icons.ts, cms/scripts.
- **Acceptance Criteria:** One checked-in catalog generates deterministic Rust and TypeScript outputs. Compare all legacy names and paths against baseline. Fail on duplicates, missing translations, unsafe geometry or stale generated files. Public HTML contains only requested SVGs.
- **Rollback:** Restore the previous catalog and generated outputs together. Preserve unknown names.

### Slice S02 — Theme discovery and template helpers

- **Dependencies:** S01. Reproduce named class behavior against the feature baseline.
- **File Ownership:** Theme loader and package validation, cms/crates/opendash-template-sec/src/template_sec/policy/nonces.rs, Builder icon endpoint.
- **Acceptance Criteria:** Resolve collisions and missing values identically on active and preview themes. Accept positional and named class arguments with the same escaping. Reject duplicate arguments and invalid classes consistently. Metadata cannot bypass SVG sanitization or refer to files outside the theme.
- **Rollback:** Disable optional metadata parsing and retain the original file discovery contract.

### Slice S03 — Picker, discovery and authoring

- **Dependencies:** S02.
- **File Ownership:** cms/admin/src/fields/controls/VisualControls.tsx, Builder client, theme discovery routes and authoring/QA skills.
- **Acceptance Criteria:** Search by id, category, source and Vietnamese/English labels with accent folding including đ. Keyboard focus, selection, Escape and accessible names work. Expose compact resolved names and metadata through existing authenticated theme discovery where possible. Require equivalent read permissions over REST and MCP. Fetch geometry only when needed. Document working examples and errors.
- **Rollback:** Revert picker and discovery additions together. Retain saved string fields.

### Verification Plan

- Compare generated catalogs in CI and inspect contact sheets at 16/20/24/32 px. Include 50 old names, custom-only, collisions, missing files, invalid SVG, malformed metadata and script-free themes.
- Run picker → save → reload → preview → public HTML across two themes, switch back and check original value. Test unpublished previews, invalidation after file edits and both od_icon forms. Verify a reader cannot write metadata.
- Measure cold/warm picker time, search p95 with 1,000 synthetic entries, Admin bundle delta, binary delta and public page bytes against the baseline. Target search p95 below 100 ms on the same machine and no full catalog download on public pages. Record failures separately from visual results.

## Binding review decisions

- design_critic-1-1 — Bind preview reads to the authorized preview theme and revision. Match the existing preview route permission (site:read, plus mcp:access over MCP). Reject unauthorized reads. Discard late responses after switching A → B, including same-slug revision changes.
- design_critic-1-2 — Exercise the shared icon field in CPT, taxonomy, options and Studio with a content editor and an administrator. Preserve stored values during network and permission errors. Active-theme reads keep current session access.
- implementation_readiness-1-1 — Keep the legacy Builder response for unparameterized requests. Add GET /api/v1/themes/{slug}/icons and MCP list_theme_icons with revision, cursor, limit (1–50), optional name. Return revision, items (name, source, labels, keywords, category, override), next_cursor. Return sanitized SVG only for a named lookup. Apply the preview permission rule above. Test 403 cross-draft, 404 missing, 409 stale. Never substitute active artwork for expired preview.
- implementation_readiness-1-2 — Resolve and test collisions on the legacy 50 first. Before expansion require cms/icons/catalog.json with stable name, source id, geometry, labels, keywords and category plus a reviewed source manifest (exact Lucide release, checksum, license and attribution). Do not import unverified artwork. Run python3 cms/scripts/generate-icons.py and its --check mode.
- implementation_readiness-1-3 — Allow only optional label (locale to nonempty string), keywords (strings) and category (navigation, commerce, delivery, payments, account, contact, editorial, services, status, controls, other). Default category other. Reject unknown keys, duplicates, invalid values and missing sanitized stems atomically on install and write. For existing themes ignore the whole invalid metadata file with a warning, retaining valid SVGs.
- implementation_readiness-1-4 — Add a file matrix under cms/. S01 scripts/generate-icons.py, scripts/check-tier1-fast.py, icons/catalog.json, icons/sources.json. S02 opendash-engine src/dev_mode/types.rs, storage/theme/live_bundle_builder.rs, storage/theme/read/load_active_theme.rs, storage/overrides/preview_theme.rs, opendash-template-sec src/template_sec/policy/nonces.rs, opendash-server src/routes/builder.rs. S03 admin/src/api/builder.ts, server routes/api_v1/themes.rs, routes/mcp_http/{tool_catalog,dispatch}.rs, mcp/tools.rs, tests/ops/mcp_stdio.rs, scripts/icon_library_e2e.py. Include loader and package tests for all sources.
- design_critic-1-3 — Match metadata-only keywords, including “đóng gói” and “dong goi” for a parcel icon without these words in its label or id.
- implementation_readiness-1-5 — Reproduce on baseline for evidence. Support either positional or named class. Apply valid_icon_class_attr to both and reject duplicate class arguments and unknown keywords consistently in validation and rendering.
