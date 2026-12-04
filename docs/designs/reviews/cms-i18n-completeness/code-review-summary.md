# CMS i18n implementation Goldfish review

Date: 2026-12-04. Scope: the five approved slices on `feat/cms-i18n-completeness`; no merge approval.

Independent reviewers inspected source in fresh contexts and wrote read-only reports. They did not execute builds or tests. Runtime evidence is recorded separately in the feature verification report.

| Review | Findings and closure |
|---|---|
| [Core/error/metadata boundaries](code-boundaries-review.md) | Host/guest origin, explicit Core JSON leaves, immutable references, raw DTOs and epoch retry. Final before-save adapter now preserves runtime origin through `from_run_failure`; true/false origin regression executed by coordinator. No remaining concrete scoped blocker. |
| [Admin/editor correctness](code-admin-review.md) | External value replacement wins over carried language draft; pending source needs explicit Apply; PUT/PATCH snapshots refresh through GET; lifetime anchor survives overlay withdrawal and A/B/A recovery. Findings closed in source; coordinator runs forced-GC and browser regressions. |
| [Package delivery follow-up](code-package-review.md) | Exact stock endpoint ownership, own-domain descriptions, read-only normalized theme aliases, new shipped theme catalog and package lifecycle test intent. No actionable blocker in the narrow source review. |

[Framework rejection closure](framework-rejection-review.md) additionally closes the native malformed-JSON regression: typed JSON, query, path and byte-body extractors mark only host-generated failures. Public/protocol signatures remain unchanged. Direct route/test constructor calls were corrected without changing payloads or assertions; final `cargo check --tests` passed on code1443fa3c7. Runtime regression execution is separate. Later read-only fixture receipts cover bounded Ops polling, plugin startup/process guards, fresh-install1.2.1 expectations with legacy1.2.0 preserved, and actual backup/restore catalog bytes plus loaded-registry assertions. These changes add coverage or readiness margin without weakening data/security assertions.

[Final performance disposition](performance-final-review.md) confirms the corrected isolated result resolves the scoped adapter measurement/investigation gap. It establishes no further performance code/measurement task; Owner acceptance of retained overhead and final test completion remain separate from source review.

Two full scoped code rounds were used, followed by targeted closure inspections rather than a third blanket review. Translation coverage advice from earlier inventory passes is not treated as whole-feature approval. These reports do not certify arbitrary third-party text, production performance, unexecuted release/platform checks or merge readiness by themselves.
