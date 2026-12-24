# M7 Deterministic Test Fixtures (`m7`)

## Overview

Deterministic, synthetic, test-only media fixture used by the M7 E2E and video streaming suites ([site_features_e2e.rs](../../crates/opendash-server/tests/site_media_seo/site_features_e2e.rs) and `studio_interactive_blocks_e2e.py`). None of these files contain real credentials, personal data, or third-party proprietary media.

## Interface

| File | Size (bytes) | SHA256 | Specification & Consumers |
| --- | ---: | --- | --- |
| `video-avc-aac.mp4` | 1027 | `82130ff87ab339520f0fcf2ad42183fbcd68d2419f882e134ff036e44de8c534` | Synthesized ISO BMFF MP4 (`isom`, `avc1`/`avcC` 320x180 1.5s + `mp4a`/`esds` 44.1kHz + `mdat`); consumed by `site_features_e2e.rs` and `studio_interactive_blocks_e2e.py` |

## Invariants

- **Deterministic Checksums:** Byte contents and SHA256 digests are frozen so media upload and `Range 206` streaming tests remain reproducible.

## Side Effects

- None; static read-only fixture files copied or read into temporary test `site_root` directories at test runtime.

## Verification

Run the M7 E2E and media/SMTP integration tests:

```sh
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test site_media_seo site_features_e2e
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test site_media_seo video_upload
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test site_media_seo video_delivery
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test site_media_seo smtp_notifications
```
