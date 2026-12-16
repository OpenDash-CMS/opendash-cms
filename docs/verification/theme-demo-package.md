# Theme Demo Package D01–D03

2026-12-14 · [Master Plan](../designs/theme-demo-package-master-plan.md) · [PR #780](https://github.com/OpenDash-CMS/opendash-cms/pull/780) · [Operator guide](../operations/theme-demo-package.md)

## Evidence

The reviewed head was `8d44271f` on `39581539`. The CMS tree at merge `f5a440d2` is identical to the reviewed tree. D03 preflight landed in `f1dfcdb8`, D02 media and offline planning in `cd0f7bd0`, and D01 layouts in `8d44271f`.

- Tier 0 passed between slices. A debug build and 1,204 selected Rust tests passed on Intel macOS, with four tests skipped. A first attempt exposed a folder fingerprint mismatch. The final run used the corrected runtime comparison.
- Tier 1 static checks passed after scoped formatting and strict i18n rechecks. [Governance](https://github.com/OpenDash-CMS/opendash-cms/actions/runs/49244757584) passed on Windows and Ubuntu. The separate cms-ci workflow was disabled.
- Verified distinct source and target IDs, ordered manual products, two image batches, stale receipts, repeat refusal, term errors via REST and MCP, and rollback on the second layout write. The rehearsal used a matching activated theme folder and selected public sample data. Private options and conflicting image descriptions required author action.

## Limits

The rehearsal compared stored data and normalized Builder trees. It did not certify visual equivalence, automatic order, a ZIP-based installation, crash recovery or a release. No Admin build, Tier 2 run or deployment was part of this feature.
