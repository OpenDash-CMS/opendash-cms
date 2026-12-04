# Goldfish scoped email integration review

Read-only review of PR675 multi-provider-email integration into PR676. Source is in active merge resolution; inspected HEAD was e044b237c plus staged/dirty merge content. No code edits, builds, tests, or email sends performed. This is not a review of upstream mail security or final verification approval.

## Preservation and translation findings

- ContactMessageDetails applies enumLabel only at notification_state/attempt state display interpolation. Sending/Sent/Unknown/Disabled are finite N__ keys; existing failed/pending/etc. keys remain available, and unknown future tokens fall back raw. DTO/state/attempt identifiers are not rewritten. Provider brand display remains upstream behavior.
- storage/smtp/settings.rs changes only two fixed host error phrases. The inspected error catalog explicitly maps the original Vietnamese phrases to the new English references. SQL, provider config serialization, credential fields and CAS behavior are unchanged in that diff.
- routes/smtp.rs retains upstream Result<Json<T>, JsonRejection> parsing for settings/manual notify. parse_json returns ApiError, preserving the trusted host error path. HostPath changes only path extraction localization. Existing manual duplicate-risk payload/If-Match/lease flow is untouched.
- Hostname examples are exact technical inventory exceptions for smtp.example.com and mg.example.com. Finite provider protocol/brand strings are correctly preserved as literal product/protocol names, rather than translating values or endpoints.

## Temporary integration blocker observed

The current routes/smtp.rs imports HostPath but test_smtp_settings still declares HostBytes(bytes): HostBytes without importing/defining HostBytes. This is a compile-time integration error (line264 at inspection), already reported to coordinator. Coordinator stated HostBytes removal was intended; re-read committed resolution before closing. This report does not approve the in-progress merge state.

## Limits

No independent execution of catalog union/counts, strict guard, build or email-provider tests. No transport/security review of PR675. No live SMTP/HTTP-provider traffic. Need the final integrated commit receipt after conflict resolution, with coordinator checks tied to that SHA.

## Targeted source resolution

Coordinator restored the used HostBytes import alongside HostPath. Scoped re-read confirms test_smtp_settings now has the proper extractor import, while upstream settings/manual-notify JSON parsing remains intact. The temporary compile-time source issue is closed by inspection. No remaining P1/P2 found in this scoped preservation/translation diff. Final commit receipt remains pending.

## Final frozen-source commit receipt

Confirmed HEAD `6a4cff94bf37cb3915db5402b413666995a3eb43`. Scoped working-tree status is clean for ContactMessageDetails.tsx, i18n/enumLabels.ts, routes/smtp.rs, storage/smtp/settings.rs, check-i18n-inventory.json and the three Core error/POT/VI catalogs. HostBytes/HostPath import resolution is present in this committed checkpoint. The inspected email integration source matches the frozen commit; no remaining P1/P2 from this scoped review.

Coordinator reports strict 15249/158/9/0 passed at this checkpoint. Final full Rust/Admin/native acceptance is still to execute; the interrupted pre-email Rust run is NOT PASS and supplies no completion evidence. This reviewer executed no build/test or external email send. External SMTP/HTTP-provider delivery and upstream mail security remain outside this scoped integration review.

## PO normalization/parser closure — 779dcbeacb0fdc030d7e501510c8e894a0855699

Reviewed the committed parser fix, its adjacent-entry/context/fuzzy regression case, `/tmp/opendash-i18n-normalize-catalogs.mjs`, and `/tmp/opendash-i18n-catalog-normalization.json`. The parser now closes an existing entry on the next msgid/msgctxt or the next entry's comments after msgstr. Fuzzy flags preceding a contextual adjacent entry attach to that entry, not the preceding translation. Duplicate identities are detected even without blank separators. Normalization serializes one blank-separated entry per identity. No remaining P1/P2 found in this narrow closure.

Performed a read-only independent Python catalog-data audit (not a build/test run), parsing identity/context/plural/translation/fuzzy fields from feature e044b237c, upstream db9bde351, and the normalized files. Results:

| Catalog | Feature identities | Upstream identities | Final identities | Missing union identities | Changed feature entries | Changed newly introduced upstream entries | Bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| opendash.pot | 8927 | 6150 | 8971 | 0 | 0 | 0 | 833020 |
| vi.po | 8942 | 6183 | 8986 | 0 | 0 | 0 | 1248706 |

Comparisons use the declared last-declaration policy for pre-existing duplicate identities and compare message/context/plural strings, translated forms and fuzzy state. The audit independently confirms complete union identity preservation plus feature translation precedence and upstream additions. The Vietnamese file is below the 2 MiB boundary. Normalizer retains merged source references within duplicate normalization and fuzzy flags; it intentionally canonicalizes comments/other PO formatting rather than preserving byte-for-byte source prose.

Coordinator reports 15 Node cases and strict 15249/158/9/0 passed; this reviewer did not execute them. The earlier actual build failure due to oversized VI is not treated as a pass. The fixed-commit Rust/build acceptance remains coordinator work in progress. Existing native-draft/hint and external-email limitations above remain unchanged.
