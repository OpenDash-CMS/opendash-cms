# OpenDash CMS Test & Demo Fixtures (`cms/fixtures/`)

## Overview

Deterministic, synthetic, and baseline fixtures supporting migration upgrade tests, M7 media/SMTP verification, official website seeding, and isolated Starter Blog scenarios. The approved [Starter blog demo](../../docs/designs/opendash-starter-theme-and-blog-demo.md) is the reference demo. None of these fixtures contain production credentials, personal data, or third-party proprietary media.

Directory index:
- `baseline_0001.sqlite` (`24576` bytes): Pre-M1.1 baseline SQLite database (`git` origin `1fba9ac`) containing legacy `theme_blocks` and `home_page` tables; managed by [make_baseline_fixture.py](../scripts/make_baseline_fixture.py) and consumed by Rust upgrade integration tests ([field_groups.rs](../crates/opendash-server/tests/content/field_groups.rs) and [unified_field_content_cutover.rs](../crates/opendash-server/tests/content/unified_field_content_cutover.rs)).
- [m7](./m7/README.md): Synthetic MP4 (`video-avc-aac.mp4`) and localhost TLS test keypair (`smtp-test-cert.pem`, `smtp-test-key.pem`) for M7 media/SMTP E2E tests.
- [opendashcms-site](./opendashcms-site/): Checksum-pinned documentation, showcase, blog, and page corpus for seeding `opendashcms.com` via `opendashcms-site.py`.
- [starter-blog](./starter-blog/README.md): Reference isolated Starter Blog corpus, design baselines, and coverage matrix used by `dev.py --starter-blog`.

## Invariants

- **Read-Only Source Fixtures:** Tests and scripts copy `baseline_0001.sqlite` or read `m7/` / `starter-blog/` / `opendashcms-site/` assets into temporary/gitignored `OPENDASH_SITE_ROOT` directories—never mutating committed fixtures in place.
- **Zero Production Secrets:** Loopback TLS certs (`m7/`) are strictly synthetic test fixtures; `.odbackup.age` archives and passphrases are never committed.
- **Compiled Schema Budget:** M8 restore limits are validated directly against the live Rust test `storage::restore::budget_tests::compiled_schema_budget` (`420/1,024` objects across `0001`–`0080`).

## Verification

```powershell
python cms/scripts/make_baseline_fixture.py --destination cms/fixtures/baseline_0001.sqlite
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine storage::restore::budget_tests::compiled_schema_budget
```
