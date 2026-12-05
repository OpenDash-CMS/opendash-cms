# Goldfish Review Report — `stitch-to-theme-skills`

- **Spec:** [`../../stitch-to-theme-skills.md`](../../stitch-to-theme-skills.md)
- **Reviewed Baseline:** `origin/main@e905b658b4920213b1d8fbdb4b7ae2789cab2410`
- **Date:** 2026-12-05
- **Reviewers (Round 1 — Concise Pre-Scoped Goldfish):**
  - `egm-implementation-readiness` (`Model: "flash"`, `51fa124c`)
  - `egm-codebase-details` (`Model: "flash"`, `e6ea32f9`)
- **Final Verdict:** **PASS (`0` Blocker, `0` Major remaining after Round 1 resolution)**

---

## Findings & Resolutions

| ID | Reviewer | Severity | Finding | Resolution in Spec & Implementation |
| --- | --- | --- | --- | --- |
| `GF-01` | `egm-codebase-details` | Major → **Resolved** | `BuilderContextTarget::allows_contexts` (`builder/validation/types.rs:206-227`) rejects **23** of the 48 `core/*` blocks inside `patterns/*.json` (2 negated `!theme_pattern` blocks `core/list`, `core/contact-form` plus 21 context-specific blocks lacking `*`/`theme_pattern`), not just 2. | Expanded spec, `ia-mapping-matrix.md`, `studio-blocks-catalog.md`, and `check_theme_quality.py` to enforce all 23 pattern-disallowed `core/*` blocks recursively. |
| `GF-02` | `egm-codebase-details` | Major → **Resolved** | `cms/crates/opendash-core/src/schemas.rs:38-53` currently has legacy `block_id`/`template` keys and omits 16 `ThemeManifest` fields; Runtime Contract Probe must not blindly prefer `schemas.rs` over `BlockSchema`/`ThemeManifest` until Phase B fixes `schemas.rs`. | Documented explicit precedence in `opendash-theme-authoring/SKILL.md` (`BlockSchema` V1 `schema_version`/`id`/`render` wins over legacy `schemas.rs` output) and verified `sync_contract_check.py --report-core-drift` reports the exact drift. |
| `GF-03` | `egm-implementation-readiness` | Major → **Resolved** | Specify exact Antigravity `plugin.json` fields, `pack-plugin.py` `--out <dir-or-zip>` layout, deterministic `<!-- contract:... -->` extraction markers for `sync_contract_check.py`, and intra-skill-only Markdown links so exported plugins have zero broken links. | Added exact `plugin.json` schema, `pack-plugin.py` CLI/tree contract, `<!-- contract:... -->` markers, and self-contained Markdown link policy to Technical Plan & S02–S04. |
| `GF-04` | `egm-codebase-details` | Minor → **Resolved** | Example themes (`opendash-starter-theme`, `opendashcms-theme`) use hyphenated `patterns/*.json` filenames explicitly declared in `theme.json`, `package.rs:228-234` caps `theme_id` at `<= 32` kebab-case chars when `blocks/` is non-empty, `types.rs:180-187` requires bidirectional `manifest.functions.is_some() == functions.js exists`, and external URL checks must inspect asset loads (`<script src>`, `<link href>`, `<img src>`, CSS `@import`/`url()`) rather than `<a href>` or `.txt` files. | Encoded all 4 exact rules in `theme-contract.md` and `check_theme_quality.py`. |
| `GF-05` | `egm-implementation-readiness` | Minor → **Resolved** | Enforce single-line `name:` and `description:` (`>= 21` chars) frontmatter across all 3 skills and avoid banned directory names (`secrets`, `credentials`, `tokens`, `runtime`, `cache`, `logs`) per `check-agent-artifacts.py:54-65`. | Applied across S01–S04 and verified by `check-agent-artifacts.py`. |
