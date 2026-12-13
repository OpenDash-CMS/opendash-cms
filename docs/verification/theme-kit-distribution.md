# Theme Kit 1.4.0 candidate verification

2026-12-13 · [Design](../designs/theme-kit-distribution.md) · [Installation and recovery](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/README.md)

## Identity

Candidate source commit `decae2c1de20f604356768aca8653b2bad13e5ae` includes main `98f30247`. The evidence commit follows the build. No publication, tag or CMS Latest change. Verify pins independently before executing the helper.

| Input | SHA-256 |
| --- | --- |
| distribution.py | f770925a42b24b2cf0e76b216fce13aa072cdb17616b846b0614178fb134c443 |
| opendash-theme-kit-1.4.0.json | 982f3921b1b9ab007352f8fede787bfeafb9fe9b93b7627f41018ef88ed9388c |
| opendash-theme-kit-1.4.0.zip | a21766f33c139b4d570137b4b4f8da322e5bd22724d4e013cbc1d93d002c791a |
| SHA256SUMS | f81c1c0cad23db8d4795fd497c4fd252fca29607294c06ed341cbba64d7dddaa |
| Existing main debug executable | 5cfa534ea79d925a834bc8d0286a5096fada71544075cc0f99dd26b9e81a86be |

## Local verification on Intel macOS

- PASS · Tier 0 cargo check. Tier 1 passed 13 static checks on 0778919b. Changed-target selection found no affected Rust tests. After adding tag validation, reran the affected distribution suite and K10 checks on decae2c1.
- PASS · Two CPython 3.11.18 builds from decae2c1 with the expected tag theme-kit-v1.4.0 produced identical bytes for all three assets. Verified the metadata pin, archive, file hashes and seven skill entrypoints. ZIP contains 43 files.
- PASS · 10 offline tests including 35 interrupted move positions, forced process exit before and after receipt replacement, locking, modified trees, forged paths, limits, invalid tag and archive rejection.
- PASS · Standalone helper copied outside the repository with the three files, isolated Python and empty PATH. Verified, installed twice and checked status in a clean project. All 39 installed files matched metadata. Project AGENTS.md stayed intact.
- PASS · Created a managed 1.3.0 fixture from the real 218e9d22 kit sources. Upgraded to the candidate, removed downloads and restored the exact earlier managed record offline. An unrelated skill survived. Unmanaged 1.3.0 folders require manual backup and migration.
- NOT RUN · Production deployment, hosted network trials, automatic host discovery, new independent agent trials, tagged CMS v0.4.0, Tier 2 and public release. The existing [K11 author trials](theme-kit-acceptance.md) cover earlier artifacts.

## Scripted acceptance

The initial run was interrupted. Only complete results from the new run with the final pinned ZIP count. The operator used Chrome, loopback and separate disposable sites for original and clean checks.

| Theme | REST | HTTP MCP | Candidate theme ZIP SHA-256 on both transports |
| --- | --- | --- | --- |
| Service | PASS | PASS | c90eb3a65e63ffc8b49a3fccb8be8587c251581880681c7eae51614f7f9745eb |
| Commerce shop | PASS | PASS | c2b07c660631899b20bd7d2ca69b83f92a4ead2b9a8839047a3fd18cb4e94868 |

All four cases passed inactive preview across four routes and four viewport sizes each (64 checks), original Builder edits, clean Admin installation, independent seed and repeated edit and render. The REST service case also checked scope and registry/schema parity.
