# Scoped Starter drift — 2026-11-30

Scope: the amended `docs/designs/opendash-starter-theme-and-blog-demo.md`, theme/fixture READMEs and their current feature implementation on baseline `a8b1119b` plus S01–S05. This is not a repository-wide design audit. Actual source was checked after CodeGraph reported no usable source index. A separate fresh-context reviewer read AGENTS, the full feature spec, PRD/Core and corresponding code; its bounded finding recheck completed without a remaining Blocker/Major.

## opendash-starter-theme-and-blog-demo.md

No drift detected against the amended implementation contracts. Initial discrepancies (part arguments, source-document/ZIP allowlist, incomplete fixture surfaces, palette, media uniqueness/CAS, dev mount, lifecycle cleanup and reproducibility evidence) were corrected or explicitly reconciled in the spec. The verification report preserves API-versus-UI test limits and the existing generic CLI packer discrepancy.

## cms/examples/themes/opendash-starter-theme/README.md

No drift detected. Its supported helper ZIP command was executed and validated natively; it does not promise that the current generic packer accepts README as a ZIP member.

## cms/fixtures/starter-blog/README.md and coverage.md

No drift detected. Counts, isolated paths, stage receipts, command interfaces and test entry points match current source. Acceptance scope and NOT RUN items are recorded in the feature verification report; a passing test file's existence was not treated as evidence.
