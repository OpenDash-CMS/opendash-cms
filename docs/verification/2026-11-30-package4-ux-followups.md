# Gói 4 S06 — Inherited CPT preview & folder uninstall

- Date: 2026-11-30; agent: Aster; macOS Intel.
- Source: `9d669e9f` on `feat/package4-ux-followups`, baseline `fc4ac133`.
- Spec/Owner authorization: [S06 follow-up](../designs/admin-ops-contact-settings-plugins-ux.md#follow-up-hai-điểm-ux-còn-lại-2026-11-30), explicit request to fix the two remaining UX points while retaining the build/test budget.
- Status: **Verified** — Owner chốt trong chat ngày 2026-11-30; [PR #644](https://github.com/thientran2359/opendash-cms/pull/644) merged at `9a6e2d9f3d95c1687e9af654866a4d9ca72b2988`. Gói 4 và follow-up S06 đã nghiệm thu.

## Behavior and drift

The CPT API exposes read-only `provider_rewrite_base`, separately from the explicit site `rewrite_base`, with active/declared filtering. Its lookup shares the existing metadata query round trip; no new migration, write route, plugin manifest or ABI. Inherit uses that provider value (null means system); explicit System and Custom retain precedence. Older DTOs without the new field keep the unresolved-provider fallback.

Uninstall is shown only for a positive safe-integer CAS version, in addition to the existing disabled/non-DEV conditions. The existing before-DELETE guard remains. Ordinary folder uninstall preserves source files and user content; rediscovery no longer offers the invalid uninstall action.

Scoped drift against the two historical Minor findings: both resolved in this feature source. The server remains authoritative for public URLs, saved settings and redirect history. SMTP/schema-producer limitations of the original Gói 4 acceptance remain unchanged.

## Actual verification

- Standards + self-test, plans + self-test (13 fixtures), agent artifacts, Rust format and whitespace: PASS. New/modified source stays within its LOC cap (CPT metadata module: 598 lines).
- Admin build: PASS, 281 modules; i18n strict: PASS. Existing large-chunk warning remains.
- Node regression: 5/5 PASS. An in-memory import of the baseline helper failed the two provider-default regressions as intended; production files were not reverted. The first negative-control wrapper expected TAP output, while Node selected its spec reporter; raw assertion failures were inspected and confirmed before recording this conclusion.
- `run-tests.py --changed --base fc4ac133`: selected Content, Core and related server units. Core 181 PASS; related units 43 PASS / 1 FAIL. The new fixture used an underscore inside a URL base, correctly rejected by existing validation. Corrected the fixture to kebab-case, with no production change.
- Targeted native regression `cpt_api_separates_provider_rewrite_default_from_site_override`: 1/1 PASS after fixture correction; checks Theme/Plugin defaults independently of site overrides, and inactive/withdrawn filtering.
- Remaining `--test content` integration target: 54/54 PASS with canonical `TMPDIR=/private/tmp` and 4 test threads. Combined coverage: 279 distinct Rust tests PASS across the recorded runs; the initial runner invocation is not relabeled PASS. Core/43 passing units were not repeated for a test-fixture-only correction.
- Explicit native `cargo build --locked -p opendash-server`: PASS. Existing compiler/future-compatibility warnings remain. One Admin build and one explicit native build were used; test-fixture recompilation is recorded above.
- `/private/tmp/aster-admin-ux-venv/bin/python cms/scripts/package4_ux_followups_e2e.py --binary cms/target/debug/opendash --artifact-dir /private/tmp/package4-ux-followups-e2e`: final PASS 7/7, zero JavaScript page errors. Initial run incorrectly expected 404 for the former provider URL; its saved redirect history legitimately returned a redirect. Corrected the assertion to compare the unchanged native 301/location while editing and the canonical 200 after saving Inherit; reran only Chrome against the same binary.
- Chrome uses a disposable site and real native APIs: discovered-folder CAS 0; provider metadata under a saved site override; Inherit/System/Custom preview; no unsaved public mutation; save resolves the canonical provider URL; installed-folder uninstall preserves entry/source; reload rediscovers the source without Uninstall. Both generated screenshots were visually inspected. Theme projection is covered by the native regression and Node model, not by a Theme-install browser journey.
- Independent read-only review `package4_followups_review`: one E2E selector issue (`confirm-delete-plugin`) corrected before the first Chrome run; no further actionable findings in the implementation. This is not a GitHub approval.
- CodeGraph: full canonical indexing completed 65/66 documents; `docs/README.md` initially timed out during compilation. Targeted retry of that document plus the final SITEMAP/spec succeeded (exit 0), completing coverage of all 66 canonical documents; no second full indexing pass.
- Tier 2/full release workspace and unrelated Chrome suites: NOT RUN. No application source changed after the successful runs.

Local temporary receipts: `/private/tmp/package4-ux-{rust,cpt-regression,content-integration,native-build,e2e,negative-control}.log`, `/private/tmp/package4-ux-followups-e2e/`, `/private/tmp/package4-ux-docs-index.log`. Durable conclusions are retained here; raw artifacts are temporary.

## Verified merge closure

Owner explicitly authorized merge and cleanup on 2026-11-30. Reviewed PR head `fa163ee3f25e97ca4723b1ecb8804b2af00fdf8e`; main remained `fc4ac133`, so no code sync or conflict entered the tested source. Merge used the expected-head SHA precondition. The merged `cms/` tree matches tested implementation `9d669e9f`; build/test were not repeated.

Live gate check before merge: main `protected=false`, branch rules returned an empty list, head checks empty; no active required CI applied. No rules/workflows changed, no bypass used, and local results are not labeled CI PASS. Tier 2 remains NOT RUN.

The primary checkout has unrelated uncommitted Starter design work; it is preserved without stash/reset. Closure is performed from this feature worktree, which is removed with its branch/build target after the docs update.
