# Skills repository migration verification

2026-12-13 · [Approved scope](../designs/skills-migration.md) · [OpenDash Skills PR 1](https://github.com/OpenDash-CMS/opendash-skills/pull/1)

## Revisions and boundaries

- CMS baseline `c8d1b21440616cc28432a03db0f7373ccaebb087`, CMS integration `335d9541009765efcfc6460ccccc840a4778ee8d` and [Skills source](https://github.com/OpenDash-CMS/opendash-skills/tree/c99b80f5259e1d4baa779797340fe02999fec3cd). Evidence follows the tested code.
- Only the seven reusable roots and reviewed package inputs moved. The CMS development skills and artifact guard remain. The Rust exporter owns the canonical snapshot in cms/contracts. No site content, database, runtime behavior, release or tag changed.
- The previous source is preserved via immutable links in eight documents. Paths checked against the baseline commit.

| Artifact | SHA-256 |
| --- | --- |
| Core catalog before and after | d65209f0e0122cd9f54c0f861c64f362a494e0ea2beca5da474326c2ab73bd66 |
| Unreleased local kit ZIP | 01f784cae3f34fe42f76f05ef9b259a6ac1270d8e010d11551c1af1f08592499 |
| Local metadata from Skills c99b80f | 867ec05afa89837bec10ab66c6258fdc8b208ccd1dadac504a318db10d85c1d2 |
| Shared main debug executable | 5cfa534ea79d925a834bc8d0286a5096fada71544075cc0f99dd26b9e81a86be |

## Skills and integration

- PASS · Independent clean checkout and offline build at 1025008. Two identical builds on Intel macOS with CPython 3.11 at c99b80f. Standalone install and repeated install verified 39 skill files across seven roots. Managed 1.3.0 fixture upgraded to this candidate and rolled back without downloads.
- PASS · [Skills CI](https://github.com/OpenDash-CMS/opendash-skills/actions/runs/49071725517) offline packages and tests on Windows and Ubuntu, pinned source on Ubuntu. Manual stale Markdown fixture rejected with unchanged catalog. Wrong pins, concurrent edits, unsafe outputs, manual bot head and interrupted replacement covered by offline tests.
- PASS · Baseline and post-migration detached checkouts both gave unchanged comparisons. A synthetic heading label change in a disposable CMS checkout regenerated the catalog. Update in a separate Skills clone modified exactly cms-source.json and the snapshot. A second comparison reported no change. No remote updates in this exercise.
- PASS · CMS Tier 0 and 15 Tier 1 static checks. Two source-selection tests and four acceptance boundary tests. Detached CMS import and CLI argument checks covered missing, valid and conflicting source options. Both additional Chrome suites passed with --skills-repo (remote website builder and Core blocks with --fallback-fixture --visual-qa).
- PASS · Local consumer adapter with explicit checkout and read-only preflight. 34 unit tests passed. Eight additional fixture tests passed against the staged default switch. Existing operator edits were kept local.
- NOT RUN · Live scheduled comparison or bot PR creation, production deployments, release suite, independent human or agent trials. A successful comparison does not establish permission to open a PR on the target repository.

## Merge order and recovery

1. Skills merged first at [b8f296b](https://github.com/OpenDash-CMS/opendash-skills/commit/b8f296b6221b697e6cde933a27e6ad889ee6cebf). The merged tree matched the reviewed source. Package verification passed for 43 files. After the explicit preflight passed, the local consumer switched to Skills by default. All 34 tests passed again and the default preflight found no missing files or issues. Runtime capabilities still require discovery.
2. Review CMS separately and merge only after the first step succeeds. Verify pinned parity and compare the new CMS main. Retain the previous source pin if contracts match.
3. On failure preserve user edits and pause automation. Restore the previous compatible CMS source before reverting the consumer default. Restore the preceding verified pin and snapshot together in Skills if needed. Never reset a site to roll back this change.

## CMS execution record

- PASS · `python3 cms/scripts/run-tests.py --changed --base origin/main` selected the shared Core suite. Nextest ran 1,166 tests across 22 binaries, all passed, four skipped.
- PASS · Scripted service and Commerce shop via REST and HTTP MCP using the local ZIP above, the shared debug executable and disposable loopback sites. All four cases passed validation, inactive preview, Builder editing, clean Admin installation, independent seed and repeated edit/render. Four routes at four viewport sizes per case yielded 64 checks.
- Both transports produced the same theme ZIP per example. Service SHA-256 was `c90eb3a65e63ffc8b49a3fccb8be8587c251581880681c7eae51614f7f9745eb` and shop SHA-256 was `c2b07c660631899b20bd7d2ca69b83f92a4ead2b9a8839047a3fd18cb4e94868`.
