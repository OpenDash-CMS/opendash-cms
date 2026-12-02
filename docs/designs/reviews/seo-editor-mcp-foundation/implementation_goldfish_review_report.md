# SEO foundation implementation Goldfish review

Date: 2026-12-03. Scope: approved [SEO foundation spec](../../seo-editor-mcp-foundation.md), five groups; implementation only. Merge is not authorized.

Fresh-context reviewers were launched with `fork_turns: none`, using the EGM Codebase Details persona and Re-implementation Standard. Both were strictly read-only and did not build, test, edit, or inspect conversation history. They read the approved spec and scoped PRD/Core/ACL/writer/projection contracts plus current owning code.

## Round 1 — `c1a3fa0b6`

| ID | Severity | Finding | Resolution |
| --- | --- | --- | --- |
| B1 | Major | Static-home proposal digest omitted homepage metadata dependencies. | Fingerprint home SEO versions and applicable values in the same transaction. |
| B2 | Major | Required shared analysis limit of 30 requests/session or token/minute was missing. | One bounded limiter guards session, REST and HTTP MCP analysis; stdio forwards to REST. |
| U1 | Major | Browser snapshot resolver lost masked plugin values/restrictions and homepage policy. | Supplied entry metadata now uses the same public/home-aware policy functions. |
| U2 | Major | Empty library alt incorrectly converted an absent informative alt into decorative. | Hydrate absent alt only from nonempty library text; preserve explicit decorative empty alt. |
| U3 | Major | Metadata-default save could overwrite edits made while the request was in flight. | Disable all profile controls during the mutation. |
| U4 | Major | Public schema Link fields were omitted while coverage claimed complete. | Extract validated LinkValue destinations/labels through recursive ACL traversal and budgets. |

Result: **0 Blocker, 6 Major** before fixes. No runtime verification was claimed by reviewers.

## Round 2 — targeted fixes

Backend reviewer independently closed B1 and B2 at `bddffde1a`, verifying same-writer digest checks and every analysis transport call path. UI/sitemap reviewer closed U2, U3 and U4 at that SHA; U1 remained open for static-home canonical precedence.

U1 closure was completed against `78c0d9bec`: raw entry manual canonical → explicit homepage canonical → active extension fallback is shared by public/supplied home rendering, the effective-home CTE, sitemap candidates and home alternates. This preserves the pre-feature homepage combination required by the approved spec.

Final finding status in the reviewed scope: **0 open Blocker, 0 open Major**. Two review rounds were used; the last check completed the still-open U1 item within the targeted second round, without another broad review.

## Verification ownership

Regression coverage includes masked plugin snapshot defaults/restrictions, static-home canonical agreement, homepage dependency changes causing stale acceptance rollback, shared analysis quotas, LinkValue ACL behavior, image-alt behavior, and draft acceptance reconciliation. Test execution/results belong to the [verification report](../../../verification/seo-editor-mcp-foundation.md); static review closure does not imply those tests passed.
