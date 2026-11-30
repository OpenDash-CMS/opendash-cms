# Gói 4 — Contact, Settings, Operations, Users & Plugins

- Date: 2026-11-30; agent: Aster; platform: macOS Intel.
- Spec: [admin-ops-contact-settings-plugins-ux.md](../designs/admin-ops-contact-settings-plugins-ux.md), Owner Approved.
- Branch: `feat/admin-ops-contact-settings-plugins-ux`; baseline `91a0aa97`.
- Implementation checkpoint: `db5e59e5`; **Implemented, final verification in progress**. Not merged or promoted to Verified.

## Implemented scope

S01–S05 cover Contact triage/search/count/bulk/CSV and unread Dashboard; SMTP save-before-test and optional recipient; Users filtering and creation dates; server-artifact Restore with download leases; plugin uninstall preserving entries/options; Settings/Permalinks/Multilingual/Field Groups/CPT/Options/Taxonomy controls; operation diagnostics; native user dialogs; separate Plugin Workspace and Developer Console; translated Admin UI.

Migration `0068_contact_submission_triage.sql` adds a checked column, not schema objects. Public taxonomy paths reuse the canonical server resolver; Admin-only CPT blocker counts include Trash/orphan locales. User `created_at` values are normalized from SQLite Unix seconds to ISO UTC for the Admin API.

## Verification receipts so far

- Intermediate Tier 0 only: S01 `cargo check` 33.3s; S02 14.4s; S03 0.4s; S04 15.5s, each with Admin typecheck PASS. No intermediate test or binary/Admin build.
- A pre-existing ignored Admin dist was copied into the fresh worktree solely as the rust-embed input for cargo check. Final Admin build replaced it; it is not the tested application artifact.
- Final Admin build PASS; i18n strict PASS after replacing literal crossed-d in a key regex with equivalent Unicode escapes.
- Standards PASS (127 registered/resolved mutation handlers), standards self-test PASS; plans and 13-fixture self-test PASS; agent artifacts, Rust format and whitespace checks PASS.
- Node: 41 distinct tests PASS (navigation6, fields13, media4; feature regressions18 including field controls, keys, plugin widgets/data/numeric drafts and settings rebase).
- Initial full Rust compilation failed at a new test-only `super::smtp` reference; fixed qualified path. No runtime test pass was claimed for that invocation.
- Full Rust at `a2884ab3`: core181 and SDK6 PASS; server units342 PASS /3 FAIL. Failures identified a real Users timestamp decode error, an invalid published-Post fixture, and stale migration67 expectations. Users/fixture targeted regression3/3 now PASS; current migration68 fresh/upgrade/read-only/restore rebase regression PASS. A new migration68 test checks preserved rows, default unread, CHECK and zero schema-object delta. Final full Rust rerun remains required.
- Initial Chrome run stopped at Users POST500 from the same timestamp error, before UI journeys. Final Chrome rerun remains required after the native artifact is rebuilt.

## Independent review and remediation

Fresh-context reviewer `package4_review` read `91a0aa97..b80afca0` without modifying code or running tests. No Critical; six Important were addressed: lifecycle race during reinstall/uninstall, destructive SMTP Retry, stale plugin settings412 recovery, closed language tag lists, inaccurate inherited CPT preview, and large Contact CSV allocation. This is not a GitHub approval.

- Package publication, folder activation and uninstall commit/cleanup now share an async lifecycle mutex. Optional folder deletion occurs inside the same protected operation. A deliberate negative control temporarily removed the publisher lock and failed at `install published while the lifecycle guard was held`; source was restored in `finally`. The first lock fixture omitted required `min_host_version`; corrected before the valid negative control. The observation bound was raised from20ms to1s because the shorter bound could pass an unprotected slow install.
- Settings conflict recovery accepts concurrent changes to untouched fields and retains edited values and replacement secrets; no automatic resubmit.
- Language suggestions also accept custom BCP47 tags, validated by existing APIs.
- Unknown inherited provider permalink prefixes are identified as unresolved rather than showing a removed site override. Known user/Core/System/Custom examples remain deterministic.
- Contact CSV uses a dedicated projection,64-row batches, one read snapshot, one queued chunk, a10,000-row cap and disconnect cancellation. Regression covers snapshot consistency, cap, formula escaping and releasing the database reader.
- Auto-read Chrome coverage now opens a still-unread message and asserts the PATCH plus persisted state.

## Limits and decisions

- Tier2 release tests have not been run.
- Native plugin UI-schema generation retains its existing automatic action forms. Renderer table/list/tabs/number acceptance uses a controlled schema producer; its actions still execute in the real native plugin worker. No new plugin manifest format was introduced.
- Existing folder source removal remains opt-in through `delete_files=true`; ordinary uninstall preserves that compatibility behavior. Minor deferred: a filesystem-discovered folder without an installed DB record (`cas_version=0`) still offers Uninstall, then asks to reload. No data mutation occurs.
- No main merge is authorized for Gói4 until Owner chốt at Step7; feature branch/worktree remain for review.

Local logs/artifacts: `/private/tmp/package4-*.log`, `/private/tmp/package4-e2e/`. Raw logs are temporary; this document retains the durable conclusions.
