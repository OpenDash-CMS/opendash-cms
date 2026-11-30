# Demo retirement and live-main audit — 2026-11-30

- **Author:** Aster
- **Owner direction:** Approve the Starter direction, remove the previous demo from current documentation, replace it with Starter, and inspect the persistent demo on port 18766 and its tunnel before implementation.
- **Working checkout:** `agent/aster@fc4ac133`, documentation-only changes; freshly fetched `origin/main@a8b1119b`.
- **Scope:** Read-only process/service/Git/HTTP inspection and documentation changes. No binary build, runtime mutation, deployment, restart, tunnel change or source-code retirement is performed in this audit.

## Findings

1. Supported setup documents still promoted the old demo: root README (default command and embedded example credentials), CMS/fixtures/scripts indexes, old fixture README and screenshot checklist, plus references from M7/sample-plugin documents. Those operating instructions are now retired. Starter commands remain labeled planned until implementation.
2. Legacy source still exists in `dev.py`, `demo-website-runner.py`, fixture theme files, launcher tests, test-group mapping, Tailwind scanner and an ID unit-test example. The approved spec now enumerates their coordinated removal/replacement; it no longer keeps an optional old demo. Runtime data is excluded from deletion.
3. Dated designs and verification reports refer to the old fixture as historical evidence. They are not rewritten as if Starter had passed those tests. Relevant design/report pages have retirement/historical-evidence notes; unaffected ADR history is retained.
4. The live listener is PID `48616`, cwd `opendash-live-main`, executable `ops/bin/opendash`, persistent DB/site root `opendash-cms-mac-ag`. The detached source worktree belongs to the separate mac-ag Git repository. It is not this chat's branch/worktree and is not the disposable old demo fixture.
5. LaunchAgents show KeepAlive for the server and a 3600-second updater interval. The tunnel is a separate long-running cloudflared process; no matching LaunchAgent was found. Local health and public `/api/health`, `/`, `/admin/` all returned HTTP 200.
6. At capture, live source/state was `fc4ac133`, last successful runtime deployment receipt was `5893972`, while fetched main was `a8b1119b` (four newer commits including runtime PR #644). Docs-only skip advanced the state SHA without rebuilding the binary. The site is available but cannot be called the latest main at that moment.
7. The updater's change filter misses standalone example themes and fixtures. This is an audit observation only. The earlier proposal for updater/receipt changes and a controlled live cutover was withdrawn after the Owner clarified that they will update the server themselves; those operations are not Starter implementation work.

Detailed runtime paths, captured binary hash, public URL, limitations and operating rules are in the [live-main runbook](../operations/live-main-demo.md). The [approved Starter spec](../designs/opendash-starter-theme-and-blog-demo.md) includes exact retirement files, reserved-port protection and an explicit documentation-only live-main boundary.

## Documentation verification

`check-plans.py` PASS, `--self-test` PASS (13 fixtures), `check-agent-artifacts.py` PASS, approval/slice-shape check PASS and `git diff --check` PASS. Canonical documentation indexing PASS (exit 0, 67 sources). The final Starter spec was refreshed separately (41 chunks), and the new live-main runbook was added explicitly (6 chunks), using the existing compatible local engine. No engine installation or new source index was created. Final live-state recheck still showed `fc4ac133`; no deploy was triggered by this audit. Implementation tests are NOT RUN because no implementation files were changed.

## Goldfish addendum review

Completed scoped fresh-context read-only review by `demo_retirement_review`, applying the implementation-readiness persona/standard. No Blocker, Major or Nit found. Reviewer checked the spec addendum, runbook/audit, requested active documentation diffs, scoped PRD/Core Foundation, CodeGraph/rg references and external updater/startup source; no credential files, live API calls, edits, builds or tests. The reviewer confirmed retirement coverage, separate version receipts, root/cutover safety, truthful snapshot provenance and pending operations scope. The initial theme review remains separate and is not claimed to cover this addendum.

## Owner scope clarification after review

On 2026-11-30 the Owner explicitly stated that live-main only needs to be mentioned in the documentation and that they will update the demo server themselves. The spec/runbook now remove the proposed operations scripts, updater tests, automatic update work, Agent-managed live cutover and live freshness acceptance gate. Earlier reviewer statements about those broader contracts describe the prior draft, not a requirement retained in the final scope. Source retirement, local Starter implementation and site isolation remain approved. No external server/tunnel configuration was changed.
