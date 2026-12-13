# Theme Development Kit K10–K11 verification

2026-12-13 · [Approved design](../designs/theme-kit-acceptance.md) · [Runbook](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/README.md)

## Environment and scope

- CMS checkout 8e37e990. Existing main debug executable SHA-256 `d780621b259181891fcdea45fca4f5f654fc924c1e1313f01918831aa4322c16`. No rebuild. Implementation 30bfd40c.
- Operator on macOS with Chrome, Playwright and disposable loopback sites, one running at a time. Each candidate was packed before merchant edits, rechecked by digest and installed through Admin on a second empty site. Independent data provisioning, no copied database or overrides.
- Two fresh author sessions used the installed skills and a scoped REST or HTTP MCP connection helper. The operator handled credentials, setup, packaging, activation and browser checks. Separate instructions and temporary working directories on the same account provide no OS sandbox.
- Agent kit SHA-256 `318b3d10308282b61225a6c7b04c66a57ee6130b3ebe3ba0fd52186a326604e5`. Script kit SHA-256 `38eafd5e2cc47f281ef66eb50537dc5f6984f646bee32a7ec3b7ce19ad0f6717`. Both had seven skills and 43 files. Only the QA skill and its visual checklist differed. The service author found that /search?s=test returned 404. The corrected /?s=test and installed asset byte comparisons were checked separately in the scripted runs.

## Checks

- PASS · Two Rust catalog generations matched the tracked file, SHA-256 `d65209f0e0122cd9f54c0f861c64f362a494e0ea2beca5da474326c2ab73bd66`. Local Tier 1 passed 13 checks including catalog, examples, icon and packaging checks. Four contract tests, four acceptance boundary tests and four visual runner self-tests passed.
- PASS · REST service additionally exercised restricted and read-only scopes, registry and schema parity. Each row below covers four routes (home, inquiry, detail, missing) at 1440, 1024, 390 and 320 px before activation. The operator checked active selection, the initial heading, Builder API save and reopen, Studio frame and public rendering. Edits used different values before and after installation.
- NOT RUN · Changed-target selection found no affected Rust tests. Full release suite, manual drag and drop, hosted networking, real customer sites and production rollout were outside scope.

## Candidate ZIP digests

| Author | Transport | Theme | Edited node | Result | SHA-256 |
| --- | --- | --- | --- | --- | --- |
| Agent | REST | service | appointment-steps | PASS | `719dbe27df8abe0f776ad0fda223955d23f8ea1784c070210cf4969ccea246ba` |
| Agent | MCP | shop | selection-guide | PASS | `d5924f27b222d7ec27aa6254bfad5e00b7dae6626d5e885aecbf66e9f52b4ca7` |
| Script | REST | service | highlights | PASS | `c90eb3a65e63ffc8b49a3fccb8be8587c251581880681c7eae51614f7f9745eb` |
| Script | MCP | service | highlights | PASS | `c90eb3a65e63ffc8b49a3fccb8be8587c251581880681c7eae51614f7f9745eb` |
| Script | REST | shop | highlights | PASS | `c2b07c660631899b20bd7d2ca69b83f92a4ead2b9a8839047a3fd18cb4e94868` |
| Script | MCP | shop | highlights | PASS | `c2b07c660631899b20bd7d2ca69b83f92a4ead2b9a8839047a3fd18cb4e94868` |

All six runs completed (96 preview checks). The two scripted transports produced byte-identical ZIPs for each recipe. Each owned server exited. Temporary agent directories were removed. Studio preflight reported no missing skills or issues. No persistent site was used.
