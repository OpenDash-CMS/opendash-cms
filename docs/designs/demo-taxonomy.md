# Portable taxonomy data for theme demos
**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** On 2026-12-16 the Owner approved all six amendments A–F and requested an Antigravity implementation handoff.
**Goldfish Review:** One round at 4a1ec9c2 with design_critic (Feature Spec) and implementation_readiness (Implementation Readiness). All five Major and three Nit findings are addressed in six amendments. Implementation and merge remain separate steps.
**Date:** 2026-12-16
**Author:** Codex
**Baseline:** 4a1ec9c2 · [Offline demo](theme-demo-package-master-plan.md) · [Binding](dynamic-data-binding-master-plan.md) · [Reading](blueprint-posts-page.md)

## Overview

An author selects public term descriptions and user field groups to carry alongside demo content. A clean install must recreate editable fields, retain Repeater order and show each category's own data without manual Admin patches.

## The Problem

Offline demo V1 carries taxonomy, locale, name and slug. A theme ZIP and its Studio overrides cannot restore the schema or the answers for a category FAQ. The ordinary Blueprint group writer uses upsert, so routing arbitrary schemas through that writer would risk replacing definitions on the destination.

## Goals

- Export only selected public data. Resolve terms by the tuple of taxonomy, locale and slug. Use one confirmed, create-only demo transaction for content, media, Studio layouts and taxonomy data.
- Keep existing V1 demos usable. Keep theme and sample content separate. Make the offline process reproducible in Skills and private Studio, with evidence of a clean install and subsequent editing.

## Non-Goals

No database migration, extension of ordinary Blueprint or Starter, remote write API, unrestricted schema import, automatic extraction of the entire site, new ZIP importer, Panel deployment, publishing or D04–D06 work. The optional Reading assignment remains a separate create-only Blueprint step.

## Proposed Architecture

### Discovery and selection (C)

Expose `opendash theme demo capabilities --json` without requiring a site, directory, credentials, server or database. Return exit zero and this object when the full feature is available.

```json
{"ok":true,"demo_versions":[1,2],"term_descriptions":true,"term_groups":true}
```

Before any V2 packaging or installation, probe the actual binary on each side. Require success, well-formed JSON, `ok == true`, integer version 2 in `demo_versions` and both capability booleans true. Reject help text even with exit zero, missing or partial support and malformed responses before creating output or changing the destination. Never silently drop data or downgrade. Preserve explicit V1 workflows on V1 hosts.

Extend `theme demo export DIR` with repeatable `--term-description TAXONOMY` and `--term-group TAXONOMY:LOCAL_KEY`. Each accepts up to 32 selectors. Keep `--target` independent. Reject export-only flags on preview and apply. For each selected taxonomy require an active, declared, public definition and at least one explicit Blueprint term in the demo default locale. Resolve every selected explicit tuple to exactly one source term. Reject duplicate selectors, duplicate tuples, missing or ambiguous targets, wrong locales and selections matching only implicit terms. Terms created implicitly never acquire exported rows by accident.

### Package contract and example (E, F)

Without term selectors keep `demo_version: 1` and existing behavior. With selectors emit `demo_version: 2` and exactly one `terms.json` in the demo root. Reject an absent file on V2, a present file on V1 and unknown manifest versions. Older readers must reject V2 before any durable write. The sidecar's own format version is 1. Keep the existing `blueprint.json` and `layouts.json` contracts.

Example `blueprint.json` for an English site with Commerce and the two public taxonomies active.

```json
{
  "blueprint_version": 1,
  "terms": [
    {"taxonomy":"category","locale":"en","slug":"news","name":"News"},
    {"taxonomy":"product_cat","locale":"en","slug":"cups","name":"Cups"}
  ]
}
```

For `--term-description category --term-group product_cat:faqs`, the matching `terms.json` has one group and two terms.

```json
{
  "version": 1,
  "descriptions": ["category"],
  "groups": [
    {
      "taxonomy": "product_cat",
      "local_key": "faqs",
      "title": "FAQ",
      "fields": [
        {"type":"text","key":"intro","label":"Introduction","acl":{"min_view_role":"editor","min_edit_role":"editor","public_exposure":"public"}}
      ]
    }
  ],
  "terms": [
    {"taxonomy":"category","locale":"en","slug":"news","description":"News"},
    {"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"intro":"Choosing a cup"}}
  ]
}
```

Each selected explicit tuple appears exactly once. Include `description` exactly when its taxonomy was selected for descriptions and `values` exactly when its taxonomy has selected groups, including an empty object if no selected key was stored. Combine both on one row when both apply. Sort descriptions, groups by taxonomy and local key, and terms by taxonomy, locale and slug. Preserve field, gallery and Repeater order.

Detect duplicate keys recursively in raw manifest and V2 sidecar bytes before conversion to `serde_json::Value` can discard them. Reject unknown properties at every sidecar level including nested field specs, ACLs and values. Limit sidecar terms to 512 and sidecar size to 2 MiB within the existing aggregate 8 MiB JSON budget on both export and import. Retain existing media limits. Reject symlinks and pre-existing outputs. Create files exclusively, write the manifest last and remove only files created by this attempt on failure. Retain author inputs.

### Public projection and references (E)

- Select active user-owned term groups with exactly one `taxonomy_term eq TAXONOMY` rule and the corresponding declared target. Derive the canonical user group ID, domain and target from validated local keys. Never serialize database IDs, user identifiers, schema tokens, SEO or unrelated data.
- Allow only native Term-valid `Text`, `Textarea`, `Number`, `Range`, `Boolean`, `Url`, `Link`, static `Select`, `Checkbox`, `RadioButtons`, `Group`, `Repeater`, `Media` and `Gallery`. Enforce native keys, labels, limits and schema validation recursively. Require `effective_acl() == (Editor, Editor, Public)` on each field including descendants. Native omitted ACL defaults are accepted. Reject the whole selected group if a descendant is restricted or unsupported.
- Reject unknown ACLs, conditions, dynamic sources, secret or relational controls, structured or identity-bearing defaults. Permit only validated primitive defaults. Apply strict URL checks to URL defaults and every nested Url and Link, including CTA. Require human review of literal content, URLs and redistribution rights before handoff.
- Export only explicitly stored keys declared by selected groups. Ignore unrelated source values. Reject withdrawn, unknown or unselected keys supplied by a package. Revalidate these rules on import.
- Map media recursively to `$media:<key>`. For aliases of one resolved image identity choose the lexicographically smallest matching key. Reject missing or ambiguous identities and duplicate gallery identities after resolution, even if their keys differ. Verify mapped media and maintain reverse references through the native writer.

### Validation, editability and transaction (A, D)

Share the native description normalizer. Trim first, permit up to 500 characters and allow LF as the only control character. Reject explicit null anywhere in a selected values tree, including nested rows. Preserve missing keys, false, zero, empty strings, arrays and objects when valid. Do not materialize an unstored default during export.

On export, preview and real apply, measure compact UTF-8 JSON for the equivalent Admin requests after media resolution. Include the term's changed values together, including entire changed top-level Repeaters, selected description, schema token when applicable and normal request envelope. Measure the full editable group request including normalized fields, location and presentation. Enforce **15 KiB per term** and **511 KiB per group**, inclusive, leaving 1 KiB headroom below the existing 16 KiB PATCH and 512 KiB group PUT limits. Return bounded field paths before commit on overflow. Keep HTTP limits unchanged.

1. Validate the exported projection and incoming package symmetrically. Reject existing terms, occupied selected group IDs, shadowing field keys, inactive targets and incompatible schemas. New groups require zero pre-existing terms in their taxonomy across locales. Description-only selection permits unrelated terms. Never upsert, widen permissions or patch other groups.
2. Bind sidecar bytes, normalized selection, relevant destination schema and taxonomy eligibility to the existing receipt. Recheck under the writer transaction. Use the same code for the rollback trial and actual write. Preview leaves no durable changes.
3. Create validated user groups and materialized targets with create-only helpers in the existing transaction before term creation. Resolve media and create the terms before applying descriptions and typed values. Use the effective schema after group insertion, `FieldRole::Admin`, its freshly computed schema token and `PatchField::Omitted` for SEO. Pass `Some(patch)` to the native term writer, including `Some(empty)` for every affected new term without selected values, including implicitly created terms in selected taxonomies. Enforce required fields across existing and simultaneous groups, even on a description-only row.
4. Keep term creation versions, media indexes, layouts, search and permalinks consistent. Roll back SQL and compensate staged media on failure. No second HTTP writer. Export leaves the author database unchanged.

### Reports and Studio workflow (C)

Preserve V1 counts and reports. Add the following to V2 export, preview and apply reports. Never echo raw values.

| Field | Meaning |
| --- | --- |
| `counts.term_groups` | Number of selected group definitions |
| `counts.term_descriptions` | Number of rows carrying a description, including empty strings |
| `counts.term_values` | Number of terms with a nonempty values map. An empty object counts as zero |
| `term_selection.descriptions` | Sorted taxonomy keys |
| `term_selection.groups` | Sorted `TAXONOMY:LOCAL_KEY` selectors |

Report bounded errors under `terms.json`, `demo_conflict` for collisions and the existing stale-preview response for changed receipts.

```sh
python studio.py demo-package export ID --author COPY --out NEW_DIR --term-description category --term-group product_cat:faqs --target archive
python studio.py demo-package verify ID --package DIR --site NEW_DIR
```

The export command accepts repeated CMS selectors and layout targets. Verify the matching active private project, shared main binary, trusted offline author copy and registered theme digest. Reject live author or destination paths, stale files, existing output directories and project mismatches. Keep a separate theme ZIP, demo directory and SHA-256 checksums. Keep per-site metadata and QA outside tracked files. The verification command checks capabilities and hashes, initializes only a new isolated offline site, activates the matching theme and required Commerce configuration, runs a fresh demo preview and uses its destination-specific digest for create-only apply. Run Reading dry-run and apply separately when requested. Record the failing stage on error and preserve evidence. Never retry with upsert or modify the live Studio site.

## Alternatives Considered

Post-install Admin requests require operator credentials and can leave half a catalog after failure. General Blueprint upserts could overwrite destination definitions. A versioned offline sidecar lets older hosts reject unsupported data and keeps the theme ZIP independent of sample content.

## Risks and Mitigations

A group can change existing editors. Restrict target scope and enforce create-only checks. Public ACLs cannot determine whether prose or links are appropriate to publish. Require author review, synthetic public fixtures and private site evidence. A clean theme install alone must leave content and Reading untouched.

## Detailed Implementation Plan

### Slice S01: Offline export and portable schema
**Dependencies:** V1 reader, active term schema, layout export and media key map.
**File Ownership:** Relative to `cms/crates/` in opendash-cms.
- `opendash-core/src/blueprint/demo.rs` and new `opendash-core/src/blueprint/demo/terms.rs` define the strict contract and example fixtures.
- Under `opendash-engine/src/storage/blueprint/` register modules in `mod.rs`, handle the manifest and files in `demo.rs`, reuse traversal and alias resolution in `demo_fields.rs` and `demo_media.rs`, and implement projection in new `demo_terms.rs`.
- `opendash-server/src/cli_theme.rs` and `opendash-server/src/cli_theme/demo.rs` own usage, discovery and selector parsing. Advertise V2 support only once the complete reader and writer are available.

**Acceptance Criteria:** Deterministic selective export and V2 fixtures. Invalid selectors, private values, nested unsafe URLs and oversize inputs fail before publishing files. V1 fixtures stay unchanged.
**Rollback:** Revert new reader and writer together. Keep V1 input archives intact.

### Slice S02: Preview, installation and verification
**Dependencies:** S01 and the existing admitted demo transaction, taxonomy and group validation.
**File Ownership:** In opendash-cms.
- Under `cms/crates/opendash-engine/src/storage/` use `blueprint/demo.rs`, `blueprint/demo_content.rs`, `blueprint/demo_terms.rs` and new `blueprint/demo_term_write.rs` for digest checks, trial and create-only writes. Share native validation and transaction helpers through `taxonomy/meta.rs`, `taxonomy/types/create_term_with_locale.rs` and `content/builtins/update_user_field_group.rs`.
- Under `cms/crates/opendash-server/` register new `tests/ops/theme_demo_terms.rs` in `tests/ops.rs` and retain V1 regression coverage in `tests/ops/theme_demo_package.rs`.
- Update `docs/contracts/M8_WRITER_INVENTORY.md`, `docs/operations/theme-demo-package.md`, `docs/designs/demo-taxonomy.md`, `docs/designs/SITEMAP.md` and `docs/verification/demo-taxonomy.md`.

**Acceptance Criteria:** A clean install creates editable public fields and values in one demo transaction. Conflicts preserve prior state. Preview has no durable side effects. Media references survive restart.
**Rollback:** Revert S01 and S02 together. Installed data uses existing tables. Restore a destination backup for complete site rollback.

### Slice S03: Authoring and handoff
**Dependencies:** S02 CLI interfaces and synthetic fixtures. Run the full test pass after feature completion.
**File Ownership:** Separate companion repositories.
- In opendash-skills update `skills/opendash-theme-authoring/references/blueprint-and-seed.md`, `skills/opendash-theme-qa/references/verification-matrix.md`, `skills/opendash-theme-release/references/handoff.md` and `README.md`. Add `tests/test_demo_taxonomy.py` for the documented workflow.
- In opendash-theme-studio update `.agents/skills/opendash-theme-studio/SKILL.md`, `docs/theme-portability.md` and `docs/workflow.md`. Route both commands through `studio.py` to new `demo_package.py` with isolated tests in `tests/test_demo_package.py`. Keep site inputs and outputs ignored.

**Acceptance Criteria:** Skills and Studio use the same discovery, selection, dry-run, digest, create-only, Reading, integrity and handoff rules. Preserve existing Panel workflow and the shared main binary. No private fixtures in shared repositories.
**Rollback:** Revert companion changes independently, keep previous packages and report unsupported capabilities explicitly.

### Verification Plan

- Test the two JSON examples as one fixture plus a nested Repeater and CTA fixture. Verify V1 unchanged, selector combinations, empty maps and descriptions, old exit-zero help, partial flags, missing versions, malformed probes, duplicate raw keys, missing or extra files, selection coverage, wrong locales and identical slugs in different taxonomies.
- Test nested ACLs, conditions, unknown and withdrawn keys, primitive and unsafe defaults, nested URLs, media aliases, duplicate galleries, reference order, nulls versus falsy values and implicit terms. Reject a description-only term missing a field required by an existing group. Assert zero durable changes.
- Test exact size limits and one byte over after resolution with multibyte data and normal envelopes. Include a near-limit Repeater row edit, save and reopen via Admin on an isolated fixture. Exercise the 500-character description boundary, stale preview, repeated apply, group conflicts, rollback, late media cleanup, foreign keys and author immutability.
- Use Tier 0 between slices. After syncing the feature branch, run Tier 1, changed tests and targeted ops tests. Run Skills contract checks and unit tests plus Studio fixture tests. Record implementation drift, SHA, scope and any untested surfaces separately.
- Rehearse on fresh offline copies with shifted IDs. Compare three descriptions, six category FAQs with 24 ordered questions and 10 CTA links, 90 distinct assets from 91 keys, seven Studio layouts and both Reading roles against the private source. Use synthetic examples in public repositories. Verify editor readback and public rendering when a matching main binary is available. No release or merge without approval.
