# Gói 4 — Contact, Settings, Operations, Users & Plugins

- Date: 2026-11-30; agent: Aster; platform: macOS Intel.
- Spec: [admin-ops-contact-settings-plugins-ux.md](../designs/admin-ops-contact-settings-plugins-ux.md), Owner Approved.
- Branch: `feat/admin-ops-contact-settings-plugins-ux`; baseline `91a0aa97`.
- Implementation checkpoint: `946c33cb`; **Verified** — Tier1 and feature acceptance PASS; Owner chốt and [PR#642](https://github.com/thientran2359/opendash-cms/pull/642) merged at `cf952dc403032f4d951947d88ad6a63d04b172be`.

## Implemented scope

S01–S05 cover Contact triage/search/count/bulk/CSV and unread Dashboard; SMTP save-before-test and optional recipient; Users filtering and creation dates; server-artifact Restore with download leases; plugin uninstall preserving entries/options; Settings/Permalinks/Multilingual/Field Groups/CPT/Options/Taxonomy controls; operation diagnostics; native user dialogs; separate Plugin Workspace and Developer Console; translated Admin UI.

Migration `0068_contact_submission_triage.sql` adds a checked column, not schema objects. Public taxonomy paths reuse the canonical server resolver; Admin-only CPT blocker counts include Trash/orphan locales. User `created_at` values are normalized from SQLite Unix seconds to ISO UTC for the Admin API.

## Verification receipts

- Intermediate Tier 0 only: S01 `cargo check` 33.3s; S02 14.4s; S03 0.4s; S04 15.5s, each with Admin typecheck PASS. No intermediate test or binary/Admin build.
- A pre-existing ignored Admin dist was copied into the fresh worktree solely as the rust-embed input for cargo check. Final Admin build replaced it; it is not the tested application artifact.
- Final Admin build PASS; i18n strict PASS after replacing literal crossed-d in a key regex with equivalent Unicode escapes.
- Standards PASS (127 registered/resolved mutation handlers), standards self-test PASS; plans and 13-fixture self-test PASS; agent artifacts, Rust format and whitespace checks PASS.
- Node: 41 distinct tests PASS (navigation6, fields13, media4; feature regressions18 including field controls, keys, plugin widgets/data/numeric drafts and settings rebase).
- Initial full Rust compilation failed at a new test-only `super::smtp` reference; fixed qualified path. No runtime test pass was claimed for that invocation.
- Full Rust at `a2884ab3`: core181 and SDK6 PASS; server units342 PASS /3 FAIL. Failures identified a real Users timestamp decode error, an invalid published-Post fixture, and stale migration67 expectations. Users/fixture targeted regression3/3 now PASS; current migration68 fresh/upgrade/read-only/restore rebase regression PASS. A new migration68 test checks preserved rows, default unread, CHECK and zero schema-object delta. Final full Rust rerun PASS: 808 passed, 1 ignored, 0 failed in 516.6s (181 Core, 6 SDK, 346 Server units, 275 integration tests).
- Initial Chrome run stopped at Users POST500 from the same timestamp error, before UI journeys. Final Chrome acceptance PASS: 19/19 checks against the rebuilt native artifact; zero JavaScript page errors. The test now explicitly discards its language-pack upload draft through the existing leave guard; select controls use their actual accessible names.

## Final feature acceptance

The final Chrome run checks: schema budget (177 objects at migration68); Contact API count/triage/whole CSV and formula safety; canonical term archive; Users filters/date projection; Editor authorization; whole404 CSV; inbox search/read PATCH/reply; custom locale/pack tags; SMTP save-before-test/recipient/ports/409 conflict rebase; permalink preview; user dialogs; plugin412 rebase; typed number/tabs/list/table/action pagination; uninstall content/options preservation; server-artifact restore with original still downloadable; recovery version; actual missing-file table; System Health failure/Retry/version; zero page errors.

SMTP delivery alone uses a controlled successful test response: this proves save ordering and recipient override, not external delivery. The existing native SMTP integration suite passed in the full Rust run. Plugin renderer acceptance supplies extended schema through a controlled producer, with actions executed by the real native worker. Screenshots of Inbox, Users, Plugin Workspace, Restore and Reconcile were generated; Workspace/Restore/Reconcile were visually inspected.

CodeGraph canonical docs indexing PASS for66 sources with the compatible0.21.0 Darwin engine; no new source-code index was initialized. Final targeted spec/SITEMAP refresh PASS after the verification update. Scoped drift has no open Blocker/Major and the two documented Minor limits below. Main remained at baseline on the final sync; no conflict occurred; merge provenance is recorded below.

## Independent review and remediation

Fresh-context reviewer `package4_review` read `91a0aa97..b80afca0` without modifying code or running tests. No Critical; six Important were addressed: lifecycle race during reinstall/uninstall, destructive SMTP Retry, stale plugin settings412 recovery, closed language tag lists, inaccurate inherited CPT preview, and large Contact CSV allocation. This is not a GitHub approval.

- Package publication, folder activation and uninstall commit/cleanup now share an async lifecycle mutex. Optional folder deletion occurs inside the same protected operation. A deliberate negative control temporarily removed the publisher lock and failed at `install published while the lifecycle guard was held`; source was restored in `finally`. The first lock fixture omitted required `min_host_version`; corrected before the valid negative control. The observation bound was raised from20ms to1s because the shorter bound could pass an unprotected slow install.
- Reconcile regression changed referenced/aged orphan fixtures to the actual `.json` SMTP secret format, retaining a legacy `.bin` fixture. It failed before the narrow filename-parser fix (409 instead of200); all34 Ops integration tests then PASS, including referenced-secret protection, purge grace/redaction, unknown-file rejection and identity checks.
- Native System Health exposed a missing RecoveryState extension on DX routes, which are mounted after that layer. Diagnostics now reads `state.recovery`; the native login/diagnostics regression verifies200 and the shared safe-mode value. Final affected Ops rerun PASS:34/34 in39.26s; final Chrome PASS.
- Chrome subsequently found that the existing SMTP API returns409 for stale If-Match, while the new recovery button only recognized412. The UI now recognizes both; the native409 browser regression verifies retained host/password and concurrent untouched username.
- Settings conflict recovery accepts concurrent changes to untouched fields and retains edited values and replacement secrets; no automatic resubmit.
- Language suggestions also accept custom BCP47 tags, validated by existing APIs.
- Unknown inherited provider permalink prefixes are identified as unresolved rather than showing a removed site override. Known user/Core/System/Custom examples remain deterministic.
- Contact CSV uses a dedicated projection,64-row batches, one read snapshot, one queued chunk, a10,000-row cap and disconnect cancellation. Regression covers snapshot consistency, cap, formula escaping and releasing the database reader.
- Auto-read Chrome coverage now opens a still-unread message and asserts the PATCH plus persisted state.

## Limits and decisions

- Tier2 release tests have not been run.
- Native plugin UI-schema generation retains its existing automatic action forms. Renderer table/list/tabs/number acceptance uses a controlled schema producer; its actions still execute in the real native plugin worker. No new plugin manifest format was introduced.
- Existing folder source removal remains opt-in through `delete_files=true`; ordinary uninstall preserves that compatibility behavior. Minor deferred: a filesystem-discovered folder without an installed DB record (`cas_version=0`) still offers Uninstall, then asks to reload. No data mutation occurs.
- Owner chốt in chat on2026-11-30. Merge used expected head `45d78ccd3ae021ee49f11bfd38085e40be2a5579`; main remained `91a0aa97`, so no new code or conflict entered the verified snapshot. Merge tree matches that tested head.
- At merge, ruleset26833341 was already disabled and legacy protection returned404; CMS/Governance workflows were `disabled_manually`, with no checks on the head. No active required CI applied. No workflow/ruleset was changed and no admin bypass was used; local results are not reported as CI PASS.
- Feature branch/worktree and its build target are removed after confirmed merge; other worktrees are preserved.

Local logs/artifacts: `/private/tmp/package4-rust-tests.log`, `/private/tmp/package4-ops-final.log`, `/private/tmp/package4-final-admin.log`, `/private/tmp/package4-e2e-verified.log`, `/private/tmp/package4-e2e-verified/`. Raw logs are temporary; this document retains the durable conclusions.
