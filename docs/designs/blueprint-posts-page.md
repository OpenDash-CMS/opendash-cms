# Blueprint Homepage and Posts Page
**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-16 — Owner approved all four amendments, implementation and a clean site installation.
**Goldfish Review:** One round at 535cb710 by design_critic and implementation_readiness. The two Major and two Nit amendments A–D are incorporated.
**Date:** 2026-12-16
**Author:** Codex
**Baseline:** 535cb710 · [Reading](theme-format-and-template-resolver.md) · [Blueprint](blueprint-offline-seeding-v2.md) · [Starter](theme-admin-readiness.md)

## Overview
A site owner importing demo content can use `"reading": {"home_page_slug": "welcome", "posts_page_slug": "news"}` to open the editable homepage at / and the post archive at the URL of the News Page. IDs come from the destination site.
## The Problem
The importer currently ignores the second slug in ordinary Blueprints and rejects it in Starter data. A successful install can leave the news URL serving an empty Page. Manual assignment after import can fail separately or overwrite a later change.
## Goals
Apply one or both selections in the existing Blueprint transaction. Report invalid targets during dry run. Preserve unrequested assignments, content and languages. Advertise the field in discovery so authors can detect older hosts.
## Non-Goals
No SQL migration, release, new endpoint, URL rule, template editor, automatic Page creation or implicit sample import on theme activation. Keep consent, scopes, upload limits, locale policy and the separate Reading API unchanged.
## Critical User Journeys (CUJs)
- Given two published Pages in a new site's Blueprint, when the owner previews then imports it, then preview leaves storage unchanged and apply assigns both Pages once. Reading, public pages, REST and MCP agree. CMS routing handles the old paths.
- Given an existing selection, when only the other slug is supplied, then the existing ID survives. Both roles must resolve to distinct Pages. Swapping both in an authorized ordinary update is valid.
- Given a missing, unavailable, ambiguous or duplicate target, when preview or apply runs, then the caller sees the affected Reading path and neither selection changes. An occupied Starter role produces the existing conflict response.
## Technical Plan (Architecture)
1. Add optional string `reading.posts_page_slug` to SiteBlueprintV1 alongside `home_page_slug`. Accept either, both or neither. Expose both optional properties with JSON Schema type `["string","null"]`. Missing and JSON null mean preserve, never clear. Reject blank strings and match exact stored slugs. Keep V1 and the existing report format. Older hosts may ignore unknown keys, so check the published schema and read both selections back.
2. Preflight uses the effective default locale and the current database locale during an allowed single-locale switch. Resolve each requested Page from the final planned entries, otherwise from storage. Planned status defaults to published and supersedes stored status on upsert. Project the final page type definition in declaration order using public default true and retaining provider status on update. Use the stored definition if absent and validate again after writes. Reject duplicate matching Page declarations, inactive or private types, unpublished or trashed targets, wrong types and wrong locales. Avoid matching a post or term sharing a slug. Check supplied targets against each other and any preserved ID, including an existing Page being updated. Preserve untouched tombstones.
3. Return Blueprint validation paths `reading.posts_page_slug` or `reading.home_page_slug`. For a clash of both inputs report the posts field. For a clash with a preserved role point at the supplied field. Retain existing entry conflict precedence and scope checks. No media ingestion or theme activation before Reading preflight succeeds.
4. After entry writes, resolve and validate destination IDs again in the same transaction. Read the current pair and merge only supplied values. Write both in one statement, treating an absent row as version 1. The first write stores version 2. Increment an existing row once per Blueprint Reading write. Skip writes for no supplied values. Preserve the existing ordinary create-only and upsert policies for entries. Follow existing permalink claims, search rebuild, commit and compensation paths. No separate settings request.
5. Starter accepts both keys, reports each requested assignment, checks occupied requested roles at preview and again under the transaction guard. Return `starter_conflict` if any requested role is occupied, including a tombstone or late change. The write must also guard each requested column. An unrelated occupied role is allowed. A Starter with only nulls and no other creations still fails with `Empty starter plan`. Do not change theme-only install behavior.
## Alternatives Considered
A second Reading request leaves a partial installation if it fails. Shipping IDs binds the package to one database. Choosing a Page by a fixed title breaks localized sites.
## Non-Functional Requirements
Use bounded lookups for two roles, existing writer admission and SQL only in Engine storage. A failed transaction must leave prior Reading, version, routes and search intact. For rollback revert the feature commit, remove the new key from future packages and restore previous assignments explicitly if desired. Existing stored pairs remain readable.
## Detailed Implementation Plan
### Slice S01: Assign and verify both Reading roles
**Dependencies:** Existing V1 table, Blueprint locale planner, entry writes, Starter guard and Reading routes.
**File Ownership:** Core Blueprint contract, Engine Blueprint storage, server integration tests and documentation listed below.
**Acceptance Criteria:** Fresh install configures both URLs without operator edits. Partial input preserves the other role. Invalid and conflicting inputs fail safely across supported import paths.
**Rollback:** Revert this slice together with its schema documentation. Keep existing Pages and Reading IDs.
### Target Files to Create/Modify
- `cms/crates/opendash-core/src/blueprint/mod.rs` and `src/schemas.rs` in that crate extend BlueprintReadingSpec and schema plus agent guidance.
- `cms/crates/opendash-engine/src/storage/blueprint/` owns the shared validation in `reading.rs`, wiring in `mod.rs`, `preflight.rs` and `site_and_menus.rs`, and Starter policy in `starter.rs`. Keep the existing preflight and apply function signatures.
- `cms/crates/opendash-server/tests/ops/` covers apply, offline setup, ZIP and Starter in `blueprint_apply.rs`, `cli_setup_test.rs`, `blueprint_zip_import.rs` and new `blueprint_reading.rs` registered in `cms/crates/opendash-server/tests/ops.rs`. Update this design, SITEMAP and `docs/verification/blueprint-posts-page.md`. Coordinate Skills and Studio guidance after host verification.
### Verification Plan
- Run Tier 1 once on the synced feature branch with `python3 cms/scripts/check-tier1-fast.py`, `python3 cms/scripts/run-tests.py --changed` and `git diff --check`. Run `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops blueprint_reading` and check the test count. Check schema discovery and existing authorization for CLI, ZIP, REST and MCP.
- Test both, Home only, Posts only, empty/null, legacy Home, swapped roles, same target, preserved target conflict, draft, deleted, private, missing, wrong type and locale, locale switch, Starter preview and late conflict. Assert zero writes on preview and atomic rollback after a late failure, including version and existing assignments.
- Verify an absent Reading row and the seeded row both advance from 1 to 2. A stale REST PUT with If-Match `"v1"` must return 412 without changing imported IDs. Compare preview and apply for changes to Page visibility in both directions and for inactive providers. Check discovery and nulls in both ordinary and Starter inputs.
- Install synthetic content on a fresh isolated site with shifted IDs. Verify both published selections in Reading, REST and MCP, the editable homepage, archive with real articles, category and article routes, redirects with query parameters and preserved Page bodies. Keep all local site data private. Record outcomes and drift before a single draft PR.
