# Studio editable theme parts and full HTML roots — feature acceptance

- Date: 2026-12-01; implementer: Aster.
- State: Verified; Owner-approved [PR #651](https://github.com/thientran2359/opendash-cms/pull/651) merged at `f2f3309e88488f8f7bf687fc4f4b193c0c128901`.
- Base: `54469b669ad607fe03362651cba618180eca31c2`.
- Verified source commit: `0fa6b47e0d429f7deb494205550b3183dd6f08d4`; subsequent receipt/contract documentation changes do not change executable source.
- Design: [approved S01–S04](../designs/studio-editable-theme-parts-and-full-documents.md).
- Scope: actual editable Header/Footer; main-region route/Page Layout layouts; full HTML documents; exact-theme isolation. No migration or new dependency.
- Environment: macOS 15.8.2 Intel, Rust 1.99.1, Node 24.22.3, Python 3.13, real Chrome 158.0.8127.37 through Playwright.
- All runtime tests used disposable sites/dynamic ports. No demo database, theme selection, runtime directory or port 18766 was changed.

## Result and ownership

The theme file owns doctype/html/head/body, literal `od_head()`/`od_footer()` integrations and explicit Header/Footer calls. Studio loads the actual native block source: a block part, or the sole `od:layout` main region. Saving replaces only that AST in a version-2 DB envelope, preserving the theme shell and entry content. First open is read-only.

Logical identity is `theme:<theme_id>:<canonical_target>#main|part`; physical storage reuses the existing composite identity (`base_theme_scope = theme_id`, canonical target), not per-theme tables. Theme versions keep the namespace. Empty/global scopes never render. Source tokens fence theme/source/region/row identity, including equal-version rows and first-save/reset races.

Fragment roots are rejected. Old raw AST rows remain available for diagnostics/retention, never silently converted into layouts. Missing/damaged roots use explicit core full-document fallbacks, read-only in Studio. No compatibility mode was added.

## Direct Studio checks

**PASS: 11/11 checks.** Real Studio UI automation selected an actual layout node in Header, Footer, Single, Index and Archive, changed non-preset top padding to 37/39/41/43/45px, checked iframe computed style, saved, checked public computed style, reopened and reset through the UI. It also verified actual trees without Initialize/durable writes; visible preview errors; missing/malformed/stale source tokens and missing If-Match; and unchanged entry values/versions.

CRUD/isolation fixtures clone the shipped built-in source under two independent IDs and omit its more-specific content-type roots so the generic Single/Archive being edited also win the public routes. Block source/layouts are not replaced with synthetic starter documents. The separate visual matrix uses both unmodified starter packages, including specific roots. A generic override intentionally cannot leapfrog a more-specific declared root.

[Results](assets/studio-full-documents/studio-results.json) · [runtime provenance](assets/studio-full-documents/studio-runtime.json).

Screenshots: [Header](assets/studio-full-documents/studio-header.png), [Footer](assets/studio-full-documents/studio-footer.png), [Single](assets/studio-full-documents/studio-single.png), [Index](assets/studio-full-documents/studio-index.png), [Archive](assets/studio-full-documents/studio-archive.png).

## Theme A/B/A isolation

**PASS**, included in the 11 checks. Two independent theme IDs were installed/activated through normal Theme APIs. Sources deliberately used identical canonical targets and node IDs. Header and Single received distinct 61px/79px values; switching A → B → A restored each Studio/public result. Equal row versions did not permit cross-theme save/reset; resetting A left B intact. Activation used normal APIs, not direct SQL; the Theme activation screen itself was not clicked.

## Full-document contract

**PASS: 24 checks.** A valid package installs; eight malformed document/region/integration variants reject with diagnostics. Public output has one envelope and correct title/status. Single/Index/Archive previews work. An Index-only theme cannot supply entry/Page/Search/404 roots: native family fallbacks preserve HTTP 200/404 and remain read-only in Studio. [Results](assets/studio-full-documents/full-documents.json).

Offline `--check-theme`: **4/4 PASS**, version 1.1.0: built-in `opendash-starter`, independent `opendash-starter-theme`, `sample-theme`, `theme-js-starter`. [Receipts](assets/studio-full-documents/offline-themes.json).

The final sample-theme metadata restoration also passed a disposable-site ZIP install and published render: publication date/reading time retained, absent plugin badge guarded, body exactly once, main region editable. [Six-check receipt](assets/studio-full-documents/sample-theme.json). The populated plugin-projection branch was not separately exercised in this smoke.

## Visual acceptance

**PASS: 144 cases, zero failures** across both starter packages at 1440×1000 / 768×1024 / 390×844, nineteen route/layout cases and five state variants per theme. Outcomes are distinguished, not counted indiscriminately as pixel matches:

| Evidence | Result |
|---|---:|
| Pixel plus geometry comparisons | 360 passed |
| Expected Canvas Header/Footer absences | 24 passed |
| Classic main exact-once correctness checks | 30 passed |
| Old editorial baseline unavailable | 6 cases |

Fixed thresholds: channel tolerance 3, changed-pixel ratio ≤0.005, geometry tolerance 0.5 CSS px. Fonts loaded/animations disabled. Scroll-zero full-page captures avoid sticky-Header capture interference; footer integral-origin captures retain raw images/original geometry. No baseline rewriting, masking or tolerance increase.

Affected pre-change classic mains duplicated chrome/title/body. Their correction is recorded as an intentional exact-once delta, not pixel parity. Matched Builder-image fixtures separately prove main pixel/geometry parity. Six unavailable editorial baselines are empty menus and English Search at three viewports: old HTTP 500, new HTTP 200; no valid old screenshot exists to compare.

Public/Studio comparisons use matched server-rendered data, locale, options and viewport. Public JS-enhanced raw captures are retained separately. Studio excludes enqueued theme JavaScript under its existing preview policy; browser-only enhancements such as generated TOC are outside SSR pixel parity. Progressive server-rendered controls preserve shared Header/article layout.

Related-post checks prove six expected items in public/preview at all three viewports. A bounded dataset with one category-eligible classic post and an unrelated Builder fixture produces zero on both surfaces; it does not contain only one total published entry.

[Visual summary](assets/studio-full-documents/visual-summary.json). Runtime SHA-256: `d518fb2706dc7a82160e4cc09d6dc13fd2e686999c35f58bef2cf616797fe74d`.

After the final source-inspection repair, a frozen `73071aff6fe63cfc55bb083fce92f9fbb225513da254d160a17140dfcad8cd11` binary passed four desktop Index/Archive baseline cases (12 strict comparisons) and a separate twelve-case desktop Single/SSR/state run (28 strict comparisons, two intentional classic deltas and two unavailable old editorial baselines). Fresh public/Studio Header/Footer/main comparisons passed for both starters; related counts remain 6/6/6. Offline checks also passed 4/4. [Post-fix receipt](assets/studio-full-documents/post-fix-visual.json). These overlap the 144-case matrix and are not counted as new unique cases. The editorial directory digest changed only because README was updated; runtime assets/templates stayed unchanged. Full Studio CRUD/A/B/A was also repeated 11/11 on this final frozen binary, with the linked PNGs/hash receipt refreshed.

## Native, Admin and governance checks

The initial changed-suite invocation passed Core 192, SDK 6, server unit 423, Builder 24 and Content 54. It exposed an omitted-target bug: declared slug roots were absent from the Studio list before first save. Enumerating all declared candidates repaired it; the complete i18n group then passed 19/19. The continuation also passed 350 related units and Operations 34/34, then exposed missing plugin projections for authored HTML archive loops. Root source inspection now retains the same conservative batch field/projection hydration as ordinary HTML parts, under unchanged public/role/location filters. The original projection/SEO/no-Wasm regression passed after repair (1/1, 7.87s). Three startup-timeout cases passed unchanged under two threads (3/3, 9.62s). Independent bounded reviews found no actionable issues in either correction. A complete changed-workspace rerun uses two threads; timeout limits and production guards were not changed.

**Final complete changed-workspace invocation: PASS — 905 passed, 0 failed, 1 ignored**, exit 0, 1038.8 seconds, two test threads. Core 192, SDK 6, server unit 423; integration groups Builder 24, Content 54, i18n 19, Operations 34, Plugin 30, SSRF 1, Media/SEO 22, Theme 100 plus one ignored. This is a complete green workspace invocation after both repairs, not an aggregate of partial runs. [Native machine receipt](assets/studio-full-documents/rust-results.json). Its runtime hash matches the final Studio/visual frozen binary.

The suite's opt-in old/new/old legacy-binary roundtrip remains ignored, requiring `OPENDASH_STARTER_V100_BIN`. It is not counted as passed; this feature deliberately removes old-template rendering compatibility.

Other completed checks:

- Admin production build and strict gettext/i18n passed (`index-CiIwBvIH.js`).
- Draft/preflight helper tests 3/3, Studio UX tests 16/16, starter browser helper tests 6/6 passed.
- Consolidated units cover malformed sources, dev-stack limits, tokens, fallback, public/private media policy, scoped visibility and semantic stylesheet dedup.
- Final standards plus self-tests, plan/link checks plus 13 self-test fixtures, agent-artifact checks, rustfmt, strict i18n and diff whitespace checks passed.
- Canonical CodeGraph docs indexing passed with the existing Darwin engine through a per-command `CODEGRAPH_ENGINE_PATH`. No installation, new source index or persistent configuration change. Source lookup reported no usable source index; direct current files were inspected.
- Two final independent source-review findings were fixed/rechecked: stylesheet dedup preserves media/alternate/disabled semantics; scoped visibility prevents Header/main/Footer node-ID collisions.
- [Focused drift report](2026-12-01_STUDIO_FULL_DOCUMENTS_DRIFT_REPORT.md): no remaining feature drift. This is not a new audit of all historical designs.

Reproduction commands, relative to repository root:

```sh
python3.13 cms/scripts/check-standards.py
python3.13 cms/scripts/check-standards.py --self-test
python3.13 cms/scripts/check-plans.py
python3.13 cms/scripts/check-plans.py --self-test
python3.13 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
npm --prefix cms/admin run test:studio-ux
node cms/admin/scripts/test-studio-template-document.mjs
node cms/scripts/test_starter_theme_browser.mjs
RUST_TEST_THREADS=2 python3.13 cms/scripts/run-tests.py --changed
git diff --check
```

Browser runners require Playwright/Pillow. Run `studio_template_regions_e2e.py --binary <candidate> --artifacts <out>`; `theme_full_documents_e2e.py --binary <candidate> --artifacts <out>`; `studio_editable_parts_e2e.py --binary <candidate> --baseline-binary <old-binary> --baseline-repo <read-only-old-checkout> --artifact-dir <out>`. Each creates temporary roots/ports. The official Rust runner canonicalizes macOS TMPDIR; do likewise for manual invocations instead of relaxing production symlink protection.

## Snapshot provenance and limits

Final Studio and bounded visual reruns use frozen runtime SHA `73071aff6fe63cfc55bb083fce92f9fbb225513da254d160a17140dfcad8cd11`, Admin `index-CiIwBvIH.js`. Its hash stayed unchanged throughout acceptance. The full 144-case matrix retains its original `d518…74d` receipt. Earlier cargo relinking/test-only fixture repairs produced different binary hashes; their older diagnostic receipts are not substituted for the final run.

Selected final raw logs and the complete final visual/UI evidence were archived outside Git under `backups/pr651-acceptance-20261201-185009/acceptance-evidence.tar.gz` before feature-worktree cleanup. Durable JSON receipts/screenshots remain attached above. Historical failed/partial runs are not presented as green invocations. Release Tier2 was not run. At original feature acceptance, merge/deployment were not run; Owner subsequently approved merge/cleanup/demo update, and PR #651 is now merged. Deployment uses a separate operational receipt and does not change the feature-test evidence.
