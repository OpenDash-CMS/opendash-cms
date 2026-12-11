# OpenDash Starter Theme — feature acceptance

- Date: 2026-11-30; implementer: Aster.
- Status: Implemented; Owner approved merge on 2026-11-30. [PR #645](https://github.com/thientran2359/opendash-cms/pull/645) merged into `main` at `8d076ac04e5d3c5a1ff8c5752f55eff4555ed27b`.
- Implementation baseline: `origin/main@a8b1119b7581ffa5321436d00a22f5f35c0fe870`. Final fetch found main unchanged; no merge/sync change was needed.
- Checkpoints: S01 `ad1e6b0b`, S02 `f7de2710`, S03 `f0fc9d37`, S04 `24f4a999`; final S05 code and evidence are part of this Feature PR.
- Execution identity: acceptance JSON records `24f4a999` plus `source_dirty: true` because S05 was tested before its commit. This is feature-worktree evidence, not an exact-main or release certification.
- Native binary: `opendash 0.1.1`, SHA-256 `54de0f54daa63d23d12f1e99f049001add6887de0c6d0c3a160888a20c3c040f`.
- Environment: macOS 15.8.2, x86_64, Chrome `158.0.8127.37`; Python 3.13 for repository checks/runner, existing Python 3.9 Playwright environment for native browser acceptance.
- Scope: [design](../designs/opendash-starter-theme-and-blog-demo.md), coverage/commands *(lịch sử trong Git)*, `cms/examples/themes/opendash-starter-theme/README.md` *(lịch sử trong Git; đã hợp nhất vào built-in `cms/crates/opendash-server/src/builtin_themes/opendash-starter/`)*.

## Delivered behavior

A separate `opendash-starter-theme@1.0.0` package provides the four reference surfaces, supporting native archives/search/404, local fonts/assets, real menus/options, reading tools and light/dark layouts. The embedded fallback Starter is unchanged. There are no new production Rust handlers, SQL migrations, plugin functions or CMS runtime dependencies.

The versioned Vietnamese fixture contains 24 published posts, two drafts, three published pages, five categories plus one child, ten tags, twelve unique local images and a real contact form with SMTP disabled. It exercises a category with 21 posts, an empty child category, uncategorized/missing-cover content and isolated draft-only media.

The stdlib runner stages writes through existing APIs, refuses existing/symlink roots, retains failed stages and writes random credentials only to a private 0600 receipt. `dev.py` uses `runtime/starter-blog/dev-local`, mounts the source theme, keeps edited content, defaults to 18767 and rejects reserved live port 18766 before build/takeover. Legacy runner/package/build inputs were removed; historical evidence and runtime data were preserved.

## Executed checks

| Gate | Result and precise scope |
| --- | --- |
| S01–S04 Tier 0 | PASS: `run-tests.py --check` after each slice; no intermediate binary build or test execution. |
| Admin build | PASS: `npm --prefix cms/admin ci`, then `npm --prefix cms/admin run build` before the native build; Vite completed. Existing chunk-size warnings remain. |
| Public Tailwind | PASS: existing generator, 89,332 bytes; no generated core CSS diff. |
| Native build | PASS: `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash`. Existing compiler warnings remain. |
| Standards | PASS: `check-standards.py` and `--self-test`; CSRF inventory 127 registrations/127 resolved. |
| Documentation | PASS: `check-plans.py` and `--self-test` (13 fixtures), agent artifacts and `git diff --check`. |
| Formatting/i18n | PASS: workspace `cargo fmt --all --check`; `check-i18n.mjs --strict`; theme PO→MO compile (45 strings) with its POT. |
| Rust changed gate | Initial `run-tests.py --changed` ran the workspace: 811 passed, one package-parity failure, one ignored. The parity test exposed the existing generic CLI pack/README discrepancy. After correcting this feature's packer/test, affected `--files .../theme/starter_blog.rs` rerun passed: core181, selected theme units139, theme96, one ignored. Combined corrected workspace cases: 812 passed, one ignored. The initial full command was not rerun; this is the documented scoped-fix policy, not a claim of a second full-workspace green invocation. |
| Native package | PASS: actual directory and supported ZIP checks, directory/ZIP parity and unsafe asset rejection. Documented helper command was executed and its output validated. |
| Python/Node | PASS: runner8, launcher14, browser helpers5, test-runner mapping21. Foreign database symlink and wrong Builder form-reference rejection each have observed failing-then-passing regression checks. |
| Two fresh seeds | PASS: `acceptance-d` and `acceptance-e` seed roots; actual API inspection agrees on counts and normalized full resource hash below. Earlier failed development roots were kept, not retried or deleted. |
| CLI lifecycle | PASS: `seed`, `inspect`, `capture` (four public captures) and `serve` on a free isolated port, health check and Ctrl+C shutdown. No command used 18766. |
| Reader browser | PASS: four surfaces/contact/local assets/CSP, all 24 posts exactly once through pagination, category21/empty taxonomy, Vietnamese search/empty result, exact code/canonical-permalink clipboard, duplicate headings/TOC position, bounded bookmarks/quota failure, initialization cleanup, Back/cache lifecycle, 320/390/768/1440 reflow, keyboard/no-JS reading/navigation, actual 404 and draft-only media exclusion. |
| Admin browser/API | PASS: draft save vs explicit publication; CAS/RBAC/private field ACL; menu reorder; null/draft references; permalink updates; replacement media version; second revision/theme switch/restart; saved introduction/template override via native APIs; real Studio preview and Theme Options/tag/entry picker interactions; actual 401/412 unsaved-draft retention in Admin. |
| Contact | PASS: aborting the real public request retains the message and reports failure, invalid input is rejected, valid native submission is stored once and replayed nonce is deduplicated. No SMTP enabled or external email sent. |
| Recovery | PASS: encrypted backup, restore into a generated different root inside the isolated site, data retained in Safe Mode, explicit password/generation activation, SMTP remains disabled. |
| Visual | PASS: eight reviewed light baselines (1440×1000 / 390×844 viewports), two dark captures; all eight final comparisons have differing-pixel ratio 0. Environment and per-image hash guards apply; ordinary runs never write baselines. |
| Assets | PASS: fonts211,532 B, JS9,402 B (below 20 KiB), CSS below16 KiB (limit60 KiB), twelve images76,128 B total/max6,466 B. Local font subsets were checked for Vietnamese horn bases and tone marks with fontTools; no system-font substitution was used to hide missing subset glyphs. |
| Scoped review/drift | A whole-branch review and a separate fresh-context bounded review were completed. The latter read AGENTS/spec/PRD/Core and corresponding code; its BFCache Major was fixed and the browser lifecycle regression added. No open static Blocker/Major remains after the bounded recheck. Drift report *(lịch sử trong Git)*. |
| CodeGraph docs | PASS: canonical documentation indexing with the existing compatible Darwin engine. Default engine path was unavailable; no new dependency install was needed. Source-graph CLI reported no usable source index, so source verification used actual files after that attempt. |

## Reproducibility

The two original fresh roots were created under `runtime/starter-blog/acceptance-d` and `acceptance-e` and retained through acceptance; feature-worktree cleanup removes those disposable roots. Their recorded inspections read actual entries/values/status/taxonomy relationships, saved Builder documents, menus/slots, typed theme options, contact schema and downloaded media bytes. Site-local entry/term/media IDs are normalized; timestamps/passwords are excluded. Unknown contact-form references fail rather than normalizing into the expected form.

- Counts: 24 published posts, two draft posts, three published pages, six categories, ten tags, twelve media.
- Fixture hash: `5004b7173486cf3368259fc356436daea64dccb92b8f089742e1c57324d56030`.
- Full inspected resource hash: `b91abde7774c3445443f9f89a91b94eee9ed04f58290fb119c5d35f3abb9e2cc`.

Acceptance JSONs retain source SHA/dirty state, binary hash/version, platform/machine, actual browser version, fixture/theme versions, package hashes before/after, elapsed time and PASS/FAIL. Local logs/screenshots are in `/private/tmp/opendash-starter-implementation/`; credentials, databases, private receipts and logs are excluded from Git. The reviewed visual baseline images and environment manifest are versioned with the fixture.

## Implementation adjustments and limits

- Strict `od_part` validation on the implementation baseline accepts a literal key only. Context-only parts use that contract; loop cards and summary-feature markup use typed inline fragments. No loader workaround, new helper or weaker C-SEC was introduced.
- Theme V1 permits README in a source directory but not ASSETS/DESIGN root documentation. Provenance/design notes were consolidated into README. The generic CLI packer includes README, so its archive is rejected by current ZIP ingestion; the documented helper excludes it and passes the same native validator. That existing core CLI defect is not fixed by this theme-only feature.
- `entry_ref` is a summary. Independent feature selection omits full-entry metadata and never removes separately selected content from ordinary pagination. Null/draft references fall back safely.
- Native classic `od_content()` supplies a fallback wrapper. Theme CSS suppresses its repeated presentation inside editorial posts/classic pages while preserving sanitized body output. A classic-page test checks one visible heading.
- Original local illustrations replace Stitch remote imagery with unclear redistribution provenance; missing capture text was restored from its export. Prototype counters/forms/claims were replaced by actual CMS behavior or omitted as specified.
- Introduction/template saves are tested through real APIs. The browser opens the actual Studio document and exercises options/pickers, but this suite does not claim end-to-end clicking of every Studio Save control.
- NOT RUN: Tier 2 release-profile workspace batch, external legacy-binary compatibility scenario (ignored by existing test), Windows/Linux browser runs, and a second full-workspace run after the scoped parity correction. Browser baselines are macOS/Chrome-specific.
- Merge review confirmed head `f0153ecfb420c11a55b84bbac1c8ee2ed3694588`, unchanged base, no conflict and no remaining P0/P1 findings. All three GitHub workflows were disabled manually; main had no branch rules or required checks. CI is not claimed green; local acceptance evidence above remains the verification scope.
- No deployment, live-main update/restart, updater/tunnel change or live-data cutover was performed. [Live-main](../operations/live-main-demo.md) remains Owner-managed. Merge closure removes the completed feature worktree/branch and its build output; the prepared replacement site outside that worktree is preserved.
