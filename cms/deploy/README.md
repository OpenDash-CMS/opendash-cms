# OpenDash Packaging & Deployment (`cms/deploy/`)

## Overview

`cms/deploy/` ships the end-user installers, multi-site systemd units, reverse-proxy templates, Docker image/Compose manifests, and release bundle [`QUICKSTART.md`](QUICKSTART.md) built in [packaging & release architecture](../../docs/designs/easy-packaging-and-release.md) and [`M8_OPERATIONS_RELEASE.md` (Archived)](../../docs/archive/contracts/M8_OPERATIONS_RELEASE.md).

## Artifacts

- [`QUICKSTART.md`](QUICKSTART.md) — End-user quick start bundled into all `.tar.gz` / `.zip` releases.
- [`get-opendash.sh`](get-opendash.sh) (published as `install.sh`) — Portable POSIX `sh` 1-command installer supporting fail-closed SHA-256 verification, `--cli-only`, `--dry-run`, and Linux VPS provisioning.
- [`install.ps1`](install.ps1) — Windows PowerShell 5.1 / 7+ installer (`irm .../install.ps1 | iex`) verifying SHA-256, installing `opendash.exe`, and adding to User `PATH`.
- [`install-linux.sh`](install-linux.sh) — Operator Linux VPS installer/upgrader supporting legacy `--bundle-dir --version`, multi-site `--site <slug>`, `--domain`, `--port`, `--external-db-dir` drop-ins, `--proxy caddy|nginx|none`, `--enable-service` + `opendash healthcheck`, copy-first `--upgrade --confirm-backup`, and fail-closed `--rollback <version>`.
- [`opendash.service`](opendash.service) & [`opendash@.service`](opendash@.service) — Hardened single-site and multi-site systemd templates (`UMask=0077`, `ProtectSystem=strict`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`).
- [`Caddyfile.example`](Caddyfile.example) & [`nginx.conf.example`](nginx.conf.example) — Reverse proxy templates allowing `4100MiB` restore uploads (`> 4 GiB` encrypted `.odbackup.age` ceiling).
- [`docker/`](docker/compose.yml) — Multi-arch `gcr.io/distroless/static-debian12:nonroot` Dockerfile (`OPENDASH_BIND_ADDR=0.0.0.0`), production Caddy Compose stack (`compose.yml`), and loopback-bound `compose.local.yml`.

## Verification

```bash
python3 cms/scripts/test-deploy-scripts.py --self-test
python3 cms/scripts/package-release.py --self-test
python3 cms/scripts/verify-release-artifact.py --self-test
```
