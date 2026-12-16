# Theme editability and installation evidence — R13, R14

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-14 — Owner approved all seven amendments and R13–R14 implementation on the existing R12 branch. Keep #778 open and Skills 1.4.0 unreleased.
**Goldfish Review:** One round on 4abd6592, design_critic and implementation_readiness completed. A–G address one Blocker and ten Major findings.
**Date:** 2026-12-14
**Author:** Codex
**Baseline:** 4abd6592 · [R13–R14 roadmap](theme-production-readiness-master-plan.md) · [R06 audit](theme-portability.md) · [R08 policies](theme-builder-queries.md) · [R12](commerce-style-tokens.md)

## Overview
An author needs to see what a customer can edit, which IDs tie the theme to one site, and whether an update preserves customer edits. Extend the existing static report and provide a separate repeatable installation exercise with verifiable evidence.
## The Problem
R06 checks validity and resolution. A valid ID can point at different records on two sites. The private Studio source scan cannot see a stored override. Existing installation tests cover separate pieces without one record linking the tested bytes to a complete upgrade and rollback.
## Goals
Return comparable, bounded facts over CLI, REST and both MCP transports. Demonstrate clean install on two independent sites, update, conflict protection and rollback with preserved site-owned data. Keep the R12 checkout, cache and draft PR for one combined delivery.
## Non-Goals
No live installation from audit, visual scoring, customer project data, automatic repair, new editing rights, new API routes, migrations, dependencies, package history, public release or Skills 1.4.0. Do not modify private Studio, Skills or the shared main binary. Provide a consumer example for R16 in CMS documentation.
## Critical User Journeys (CUJs)
- Given a named, structurally protected section with a manual product list and custom HTML, when the author audits it, then they can identify its named flag and locate the section by path, its policy, the fixed relation and the opaque block without exposing field values.
- Given a template with an override, when the author audits it, then the source and saved override remain separate. Removing an editable region surfaces the existing stale diagnostic. Neither copy is mutated.
- Given two locally generated releases of one theme, when a tester runs the lifecycle command, then its artifact states which bytes ran, which owner edits survived, which conflicting writes were rejected and which checks were skipped.
## Technical Plan (Architecture)
1. Extend the existing Engine Report with additive top-level editability, version 1. Keep schema_version 1, current CLI exit codes, Admin and scope checks, diagnostics, revision selection and the existing static checks. install, reinstall and browser stay not_run in every static response. No extra transport inputs. Clients treat a missing section as unsupported.
2. Reuse Checks::source and Checks::document, parsed layout regions and typed block-part documents. Inspect templates, page layouts and parts available in the selected bundle, scoped overrides and active non-trashed Builder documents. Admit each active entry once. Use stored ASTs for patterns and pending imports. When the startup migration clears the auxiliary row for a non-pattern entry, inspect its marked body with the selected catalog and reject recovered or malformed Builder markup. Ignore plain unmarked editor text. Keep inactive site documents not_run. Blueprint validation stays separate. Do not infer coverage of inactive locale files, unregistered templates, transaction JSON or theme JS.
### A. Label privacy
For source, override and entry nodes, emit only named. It is true for an explicit nonblank name of at most 80 Unicode scalar values with no control characters. Missing or invalid names yield false. Do not return the name, excerpt, hash or any derived string. Use target and block path to locate the node. An authorized editor can inspect the label in Builder or the original source separately. The audit does not fetch label text from another endpoint.

S02 checks named and unnamed nodes, a Vietnamese label and distinct synthetic canaries representing HTML, a URL, an absolute path and a password in source, override and entry names. Assert the expected booleans and absence of all canaries from CLI, REST and both MCP results. Test invalid labels locally even where decoding rejects the whole document.
### B. Inventory v1
editability v1 is an object with version (integer 1), targets, blocks and references (arrays), scanned and omitted (each an object with nonnegative integer targets, blocks and references), and truncated (boolean). Missing editability means unsupported. Keep the outer schema_version at 1. Return the empty shape even on early R06 report exits. Existing execution errors remain errors.

Each target has check (source, overrides or documents), target (same R06 diagnostic handle), canonical_target_key (validated source or override key, otherwise null), kind (layout, block_part, html, override, entry or invalid), region_key (main only for known scoped layout regions and their overrides, otherwise null), outside_region (boolean for parsed layouts, otherwise null), opaque (boolean) and block_count (integer before display cuts). Join on (check,target). Only existing entry:<idand override:<idhandles may expose database IDs in inventory. Never include structural node IDs or fixed values. Pair source and override by canonical_target_key, irrespective of render precedence. No source row in an incomplete scan means unknown.

Follow R06 order of templates, page layouts and parts in their ordered maps, then scoped overrides by key and ID, then active documents by entry ID. Start one row per admitted target before parsing. Mark unsupported targets and failed decodes invalid, with no blocks, opaque true and no unvalidated key. Preserve diagnostics. Retain decoded documents even when validation reports issues. Use original source_range to detect non-whitespace on either side of a layout. A plain source with no region is html and opaque. A typed part is block_part. Entry and override rows describe stored copies only.

Each block has check, target, path (e.g. blocks[0].children[1]), block_type (canonical registered type or null), named, opaque, local_policy, inherited_policy, effective_policy and protected_descendant. Policies are none, structure or locked. Inherited is the parent effective policy or none. Effective is the stronger of local and inherited, with locked strongest. protected_descendant is true if a strict descendant declares a policy, even if the ancestor has none. This flag indicates position constraints, never permission to edit. Use core/html or missing or unavailable schema for opaque blocks. Each reference has check, target, block_path (joining path), path (full field path with indices) and kind as defined below.

S02 tests exact keys, types, invalid rows, stale pairings, inherited locks, protected ancestors, nullable fields, inactive documents and successful consumption of the R06 fields when editability is absent or ignored.
### C. Typed references
Walk the decoded AST in source preorder separately from the R06 validation stack. Visit active declared schema fields in declaration order and arrays by increasing index. Recurse into Group objects and Repeater rows. Skip unavailable, unknown or undeclared schemas but retain their node, R06 diagnostics and traversal of children. Never introduce a query. For canonical core/list use entry_ids only if include_ids is absent. Record the key actually present in the decoded props. Never reconstruct a spelling lost during normalization. Prefix field paths with the block path and .props.

Count each literal occurrence, including repeated values, without deduplication. EntryRef (including products) and TermRef take positive JSON i64 values (entry, term). Media and Gallery items take a valid lowercase SHA-256 media ID (media). Select Menus takes a direct string passing valid_menu_key (menu_key). Select Patterns and ContactForms take strings parsing to positive i64 (pattern, contact_form). Respect scalar and multiple field shapes. Ignore $menu:, other logical references, MenuSlots, slugs, free text, CSS and undeclared props. A fixed reference is an observation, independent of resolution or other validation errors.

S01 tests exact preorder, nested fields, repeated values, both alias keys together and separately, inactive or missing providers with known descendants, malformed values and direct primary_nav versus $menu:primary_nav and a slot. S02 verifies exposed paths and kinds without their values.
### D. Limits and compatibility
Limit the full compact UTF-8 report (serde_json::to_vec on the shared report value, including diagnostics, counters, flags and editability) to 524288 bytes. This is not a network frame limit. CLI presentation, pretty printing, HTTP and JSON-RPC wrapping or escaping may add bytes. Keep existing transport limits. Measure the compact report reconstructed from each transport in S02.

Keep the existing scan transaction, 32 MiB and 2000-document limits and R06 diagnostic ordering and cap. Continue counting every scanned row and error after display limits. Retain stable prefixes of up to 200 targets, 500 blocks and 500 references globally, requiring retained parents. Trim tails in order of references, blocks, targets, then diagnostics only as necessary. Use bounded buffers and prefix size accounting with a final exact serialization check including updated counters. Omitted counts are scanned minus retained, excluding unscanned input. Set editability.truncated for inventory cuts or a scan budget interruption. Propagate it to top-level truncated, preserving other R06 cuts. Any error wins over review. Incomplete applicable coverage, warnings or truncation otherwise yield review. Preserve existing not_run exclusions.

Test below, at and above each cap and the byte boundary, simultaneous overflows, escaped strings and Unicode in synthetic serializer inputs, deterministic prefixes, zero orphan rows and an error after 200 findings. Verify totals, CLI exit codes and equivalent decoded results through all four channels.
### E. Write preconditions
R14 adds a Python Playwright runner with required --binary and --artifacts, no supplied server or site. Use only fresh temporary roots and private dynamic loopback ports. Generate deterministic ZIP fixtures A and B, same ID and distinct versions, assets and visible source markers, plus a conflicting variant with a removed editable region. Record the binary SHA-256, ZIP SHA-256 values and the runtime digest and generation at each step separately. These results describe only the tested fixture.

Install identical A bytes through the Admin API on two freshly initialized databases. Seed independently via supported APIs with different ID offsets and identical logical content. Verify activation, local resolution and public output. On one site save a Builder override, content and a theme option. Capture the owner values, versions and source token. Use the other site as an unchanged control.

On A save a single/main override twice to obtain distinct valid row versions. Read the final A source token after the last save. Capture the current package generation separately. PUT B through the returned package href with the current pkg generation. Require a new digest, generation increment by one, new source token, unchanged override version and preserved owner snapshot.

Test three independent rejections. PUT valid A with A’s obsolete package generation. PUT an edited override with the current row If-Match and matching fresh B preview candidate_token, substituting only the final A source_token. PUT the same valid edit with the current B source and fresh candidate tokens, substituting only the older override version. Require HTTP 412 for each. Compare the current B snapshot immediately before and after each request, including the public markers. Do not persist tokens in evidence.
### F. Conflicting packages and rollback
Generate deterministic ZIPs using the existing starter fixture with sorted paths, fixed timestamps, file modes and ZIP_STORED. A and B share a theme ID. Use distinct versions, asset bytes and visible text markers outside single/main in single.html. C is a valid same-ID variant replacing that region with the required ordinary `od_content()` call outside Builder. D is a valid package with a different ID. Hash all four. On the B test site PUT D to B’s package href with the current generation and require HTTP 409 for the ID mismatch and no snapshot change.

On an additional fresh disposable site install and activate C without overrides. Require readable source, its marker and no stale override. On a separate fresh site recreate A with the saved single/main edit through APIs, then PUT those same C bytes with the current generation. Require success, generation +1, C digest matching the clean installation and audit fail with override.stale for the exact saved override handle. Verify its scoped key, stored AST and version remain unchanged. An arbitrary conflict, invalid ZIP or unrelated audit failure cannot pass. Never copy a running database. Keep the original B site and A control independent of both probes.

Roll back B via the exact A bytes with B’s current generation. Require generation +1, original A runtime digest and assets, unchanged selected theme and owner snapshot and the A public marker both before and after restarting the same site. Do not compare the old revision identifier to a new generation.
### G. Evidence and reproducibility
Seed a published post and a Blueprint product referenced by a manual list via $product:bowl on both primary sites. Preseed an extra unrelated record on the control via API. Verify different product IDs, local list resolution to the same slug and matching logical public content. Use an owner-specific section marker, published post edit and color_primary option on the test site. Compare selected theme, digest, generation, relevant asset, override key/version/AST, content/version, option and rendered markers in memory. Recheck the original A control snapshot after every transition. Do not include volatile data such as session cookies or timestamps in comparisons.

Write lifecycle-evidence.json atomically under --artifacts. Use only schema_version (1), status (pass or fail), binary_sha256, zip_sha256 (A, B, C, D) and checks. Use null for unavailable hashes. Ordered mandatory check names are fixtures, install_pair, local_resolution, owner_edits, upgrade, stale_package, stale_source, stale_version, wrong_package, clean_c, lost_region, rollback, restart and control. Each check has name, status, reason, http_status, generation, runtime_digest, owner_unchanged and control_unchanged. Use null where inapplicable. Use only fixed reason codes ok, setup_failed, unexpected_status, snapshot_changed, assertion_failed, forced_failure, execution_error or blocked_by:<check>. Keep raw values, exception strings, secrets, tokens, logs and paths out of the file. Always finalize evidence and cleanup when the output directory is writable. An unwritable destination exits nonzero.

Stop at the first failed check, mark remaining checks not_run with the blocking name and exit nonzero. Only an all-pass run exits zero. Add a test-only --fail-after-upgrade switch that fails upgrade with forced_failure after the B assertions and exercises the same cleanup and artifact path. Verify that run separately from expected HTTP rejections. Run twice normally with the same binary in separate directories. Compare hashes, ordered results, reason codes, HTTP codes, generations, runtime digests and invariant booleans. Test redaction on success and failure. Report only fixture coverage.

Write a versioned JSON evidence file on success and failure. Use named checks with pass, fail or not_run plus reasons, fixture hashes, scoped observations and stable error codes. Exit nonzero for failures and skipped required checks. Redact all secrets, raw responses, site paths and customer content. Stop servers and close browsers in finally. No external network dependency or requests to a running demo.
## Alternatives Considered
Source-only heuristics miss live overrides. Running installs inside theme_audit would turn read access into write access. The existing package generation precondition and local fixtures provide the required separation.
## Non-Functional Requirements
Preserve all R06 permission and size boundaries. Only use the existing read transaction and package gate. No SQL in routes. Do not expose label text. Keep raw evidence outside Git. The update exercise protects database edits, while package-file changes require prior export. Limit edits to this feature branch. No merge until Owner approval.
## Detailed Implementation Plan
### Target Files to Create/Modify
Paths below are relative to the CMS checkout. Existing API, CLI and MCP adapters already return the shared report. No new writer or database schema is planned.
### Slice S01 — R13 static inventory
- **Dependencies:** R06, R08, selected bundle and catalog.
- **File Ownership:** cms/crates/opendash-engine/src/storage/theme/mod.rs registers audit_editability.rs. cms/crates/opendash-engine/src/storage/theme/audit_editability.rs owns Inventory, record_source, record_document and bounded serialization. cms/crates/opendash-engine/src/storage/theme/audit.rs owns report assembly. cms/crates/opendash-engine/src/storage/theme/audit_checks.rs supplies parsed targets. Add tests in the owning modules.
- **Acceptance Criteria:** Stable data and ordering, correct policy and alias handling, no structural IDs, fixed values or content in inventory rows, no extra I/O, final response within budget, omitted errors preserved.
- **Rollback:** Remove the optional report member and collector. Keep validation and existing storage intact.
### Slice S02 — R13 contract checks
- **Dependencies:** S01 and the portability fixture.
- **File Ownership:** cms/scripts/theme_portability_e2e.py extends check_audit and check_override. docs/designs/theme-readiness-evidence.md documents safe discovery and example consumption.
- **Acceptance Criteria:** Compare JSON through CLI, REST, HTTP MCP and stdio MCP, active and inactive targets, named and unnamed nodes, group and repeater relations, opaque HTML, invalid override and unchanged content. Prove old clients can ignore the new field.
- **Rollback:** Remove only the additional assertions and examples.
### Slice S03 — R14 lifecycle evidence
- **Dependencies:** S01–S02 and existing package, Studio and Blueprint APIs.
- **File Ownership:** cms/scripts/theme_lifecycle_e2e.py owns fixture generation, isolated hosts, transitions and evidence. docs/designs/SITEMAP.md, docs/verification/README.md and docs/verification/theme-readiness-evidence.md record coverage and limits.
- **Acceptance Criteria:** All required transitions pass for independent sites. Verify stale writes do not change owner data. Verify evidence on a forced failure, including reasons for remaining not_run checks. Report hashes without credentials or runtime files.
- **Rollback:** Remove the runner. Cleanup touches only its own temporary directories.
### Verification Plan
Between slices run python3 cms/scripts/run-tests.py --check. Sync origin/main once at final verification. Reuse cms/target and the existing feature binary path. Run python3 cms/scripts/check-tier1-fast.py, cargo build --locked --manifest-path cms/Cargo.toml --bin opendash, python3 cms/scripts/run-tests.py --changed and git diff --check. Reuse unaffected R12 Admin results.
Run cms/scripts/theme_portability_e2e.py and cms/scripts/theme_lifecycle_e2e.py with --binary and separate private --artifacts directories. Exercise lost region, stale generation, failed update, rollback and restart. Compare independent evidence records, check redaction and review drift. Update the existing draft PR only after verification. No merge or release.

## Consumer example for R16
Discover `theme_audit` using MCP tools/list or POST `/api/v1/themes/{slug}/audit` with an empty JSON object. Use an authorized Admin with both `site:read` and `content:read`. Decode MCP content text as JSON before applying the same checks as REST or CLI. Keep old reports readable. Do not infer that a missing row is editable.

```python
def summarize(report):
    edit = report.get("editability") or {}
    if edit.get("version") != 1:
        return {"status": report["status"], "inventory": "unsupported"}
    return {
        "status": report["status"],
        "partial": report["truncated"] or edit["truncated"],
        "site_documents": report["checks"]["documents"]["status"],
        "fixed_references": edit["scanned"]["references"],
        "named_locations": [(b["check"], b["target"], b["path"])
                            for b in edit["blocks"] if b["named"]],
    }
```

A fixed occurrence can be expected in a locally resolved document. Review its origin before treating it as a portability issue. Inspect labels only in authorized source or Builder views. Static results never certify installation, browser rendering or a particular customer theme.
