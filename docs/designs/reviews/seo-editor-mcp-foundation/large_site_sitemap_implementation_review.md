# Large-site sitemap — independent implementation Goldfish

Date:2026-12-03. Scope:approved large-site amendment on PR[#670](https://github.com/thientran2359/opendash-cms/pull/670), feature branch only. Separate from the earlier design review. Two independent reviewers; initial review plus targeted final round, no third broad review. Reviewers read implementation and regression assertions; they did not execute builds/tests or reproduce benchmark receipts. Runtime evidence belongs to [verification](../../../verification/large-site-sitemap-index.md).

## Security, admission and restore

| ID | Severity | Finding and correction | Final disposition |
|---|---|---|---|
| ISG-01 | Major | Error handling waited on ordinary pooled writes while retaining the old worker admission. Inner resources now drop before a separately admitted, deadline-bound receipt, guarded by exact claim/epoch/SafeMode/maintenance/shutdown checks. Outer pool writes removed. | Closed by independent static inspection. |
| ISG-02 | Major | Restore initially cleared poisoned derived counters after media/reconciliation writes could fire source triggers. Reset now runs immediately after compiled migrations, before source sanitization. Regression invokes the actual restore path with MAX counters, invalid derived format/queue and an existing media asset. | Closed by targeted correction inspection within final round. |

## Scale, bounded data and readiness

| ID | Severity | Finding and correction | Final disposition |
|---|---|---|---|
| LS-IR-01 | Major | SQLite progress interruption became generic500. Reader deadline normalization now includes actual interrupted SQL and returns503 sitemap_busy with Retry-After5. | Closed. |
| LS-IR-02 | Major | Entry-term/schema loaders allocated before later fanout guards. Added relation bytes/count, wildcard schema multiplicity, policy/projection and JSON-node preflight; dependencies are prepared before hydration. Added fanout and128-CPT allocation coverage. | Closed. |
| LS-IR-03 | Major | Deterministic renderer4xx could strand bootstrap/shared scope. Convert rejected route to persistent blocked result while healthy routes finish. | Closed. |
| LS-IR-04 | Nit | State-level error was invisible to Admin attention status. Return sanitized state/queue error codes and inspect codes in UI. | Closed. |

Final targeted review: no remaining actionable Major/Blocker within the findings and changed fixes. This closes the implementation findings, not outstanding performance/host/runtime qualification gates. At that review stage, no merge or deployment was requested or performed.

## Focused runtime correction confirmation

Final native qualification reproduced SQLite517 BUSY_SNAPSHOT three times in template override save. The existing save/reset writers read CAS/source state in deferred transactions; a derived-worker commit could invalidate their later write upgrade. `storage/overrides/template_document.rs` now uses BEGIN IMMEDIATE for those two writes only, before reading the snapshot. Read-only transactions, guards, token/version validation, atomic writes and cache invalidation remain unchanged.

The same security reviewer inspected these exact write boundaries and PUT/reset M8 admissions after the runtime finding: sound, no actionable issue. This was a focused integration-fix confirmation, not a third broad review. Scoped native i18n group passed5/5 after the fix; remaining writer regressions are recorded in verification. It does not expand the reviewer claim to reproducing performance measurements.

A stricter full-save qualification then exposed ordinary writer contention entering infrastructure backoff and delaying pending scopes. The worker now classifies SQLite BUSY/LOCKED extended codes only at writer reservation, and yields on those, pool pressure, explicit cancellation or the SQLite callback's deadline/cancellation signal. It retains markers and retries after1s; real DB/format failures retain receipts/backoff. Maintenance refusal also yields. The security reviewer found no new privacy/CAS/M8 issue; its minor omission of explicit `sitemap_cancelled` was corrected and independently confirmed closed. Worker units16/16 and native status/restart/contention3/3 passed. The native contention check holds a writer for8s and requires draining within5s after release, so it exercises the scheduler as well as storage classification. No further broad review was run.

## Owner-requested privacy/storage qualification follow-up

Owner authorized completing privacy, a second reference host and WAL/backup measurements, then re-review and merge; backup-volume expansion stays separate. Checkpoint `55ef7230b` adds test/measurement code only. The reviewer identified and confirmed fixes for three verification deficiencies: full href/OLD-NEW assertions; fresh ready baselines before independent INSERT; and backup size comparison before source mutations with source hash equality. Test/script review has no remaining Major/Blocker. The final log shows29 passing sitemap tests (including11 new privacy tests),0 failures and1 existing ignored manual-allocation test. This confirms recorded coverage, not every field permutation or an independent test rerun.

Settings use valid singleton replacement transactions; referenced parent deletions reject with FK protection and rollback, supplemented by valid unused-parent insert/delete cases. Restoring a published entry combines draft INSERT/publication as required by the domain; an isolated new-member INSERT separately proves NEW scope. WAL uses20ms observed file-size samples and backup is ZIP Stored+age (not compressed). Both final10k/100k storage receipts passed; indexed export sizes77,437,361/796,133,106 bytes, source-matched baseline exports68,895,105/675,476,450 bytes. Observed rebuild WAL peaks4,985,232/8,417,192 bytes. Final raw receipts are linked in the verification report. Required second-host evidence is unavailable; no merge eligibility claim or gate waiver is made.

Final targeted receipt confirmation: the reviewer inspected the checked-in final JSON and report; privacy and native WAL/backup measurements are complete for the current Mac, with no remaining Major/Blocker in this follow-up. At this review stage second-host testing was NOT RUN and merge was held; the later Owner decision is recorded below.

## Later Owner disposition

Owner subsequently reviewed the PR demo and instructed “oke rồi. merge rồi clear  demo pr 670 đi”. Prior Goldfish findings remain closed; this is an Owner merge disposition with single-host limitations retained, not additional Goldfish testing or a globally Verified verdict. See the qualification report for remaining NOT RUN items.
