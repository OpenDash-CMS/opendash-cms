# OpenDash Self-Hosting, Upgrade & Recovery Runbook

This runbook documents production and local self-hosting workflows across all three official OpenDash distribution channels. See [`../designs/easy-packaging-and-release.md`](../designs/easy-packaging-and-release.md) for architectural rationale and [`../archive/contracts/M8_OPERATIONS_RELEASE.md`](../archive/contracts/M8_OPERATIONS_RELEASE.md) for security invariants.

---

## Quick Comparison of Channels

| Channel | Best For | HTTPS & Reverse Proxy | Binary Updates |
| --- | --- | --- | --- |
| **Linux VPS 1-Command Installer** (`install.sh` + `systemd`) | Single or multi-site production VPS (Ubuntu/Debian) | Caddy v2 automatic HTTPS (default) or Nginx (`4100MiB` limit) | Explicit copy-first `--upgrade --confirm-backup` |
| **Docker Distroless + Compose** (`ghcr.io/.../opendash-cms`) | Containerized hosts, PaaS, isolated stacks | Caddy Compose container (`compose.yml`) or loopback (`compose.local.yml`) | Pull pinned image tag + recreate container |
| **Desktop / CLI Single Binary** (`install.ps1`, `install.sh --cli-only`) | Local authoring on macOS / Windows, theme/plugin dev | Loopback `127.0.0.1` (`opendash init`, `opendash serve --open`) | Re-run installer or swap executable |

---

## 1. Linux VPS Production (`systemd` + Caddy/Nginx TLS)

### Single-Site Install (Automatic Caddy HTTPS)

Run on Linux with root/`sudo` access and a DNS `A`/`AAAA` record pointing your domain to the server:

```sh
curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | \
  sh -s -- --domain cms.example.com --enable-service
```

What this configures cleanly:
- Verifies release archive SHA-256 against `SHA256SUMS.txt` before extracting.
- Installs static musl `opendash` into `/usr/local/lib/opendash/<version>/`, symlinks `/usr/local/lib/opendash/current`, and adds `/usr/local/bin/opendash`.
- Creates dedicated unprivileged system user `opendash` and `0700` state folders under `/var/lib/opendash/`.
- Writes `/etc/opendash/opendash.env` (`0640`, non-secret settings including `OPENDASH_PUBLIC_ORIGIN=https://cms.example.com`).
- Installs hardened `opendash.service` (`UMask=0077`, `ProtectSystem=strict`), validates `opendash check config`, enables & starts the unit, probes `opendash healthcheck`, and reloads Caddy with `4100MiB` upload limit (required for `.odbackup.age` restores up to 4 GiB).

### Multi-Site Hosting (`--site <slug>`) & Custom DB Volume

Provision additional isolated sites on the same VPS using `--site <slug>` (`^[a-z0-9][a-z0-9-]*$`):

```sh
curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | \
  sh -s -- --site blog --domain blog.example.com --enable-service
```

Each named site uses its own state directory (`/var/lib/opendash/sites/<slug>`), environment file (`/etc/opendash/sites/<slug>.env`), auto-assigned unused loopback port (`>= 18768`), and templated systemd unit `opendash@<slug>.service`. To place SQLite on an external volume, pass `--external-db-dir /mnt/data/blog-db`; `install-linux.sh` sets `OPENDASH_DB_PATH` and installs a `ReadWritePaths` systemd drop-in automatically.

To use Nginx instead of Caddy, pass `--proxy nginx` (remember to run `certbot --nginx -d <domain>` before symlinking into `sites-enabled/`). For offline or custom hosts, download [`QUICKSTART.md`](../../cms/deploy/QUICKSTART.md) and run `sudo ./deploy/install-linux.sh` directly — see [`../../cms/deploy/README.md`](../../cms/deploy/README.md).

---

## 2. Docker Distroless Container & Compose

OpenDash publishes multi-arch non-root images (`gcr.io/distroless/static-debian12:nonroot`, UID `65532`) for `linux/amd64` and `linux/arm64` on GHCR.

### Guarded Bind Rules (`OPENDASH_BIND_ADDR`)

OpenDash refuses to listen on `0.0.0.0` or `::` unless the container host explicitly provides a validated `OPENDASH_PUBLIC_ORIGIN` (`https://...` or loopback `http://localhost|127.0.0.1|[::1]`):

- **Production TLS stack (`compose.yml` + `Caddyfile` + `env.example`):** Download these release assets into a folder, copy `env.example` to `.env`, set `OPENDASH_DOMAIN=cms.example.com`, and run `docker compose up -d`. Only Caddy exposes ports `80`/`443`.
- **Local evaluation (`compose.local.yml`):** Run `docker compose -f compose.local.yml up -d` to expose OpenDash strictly on `127.0.0.1:18766` with `OPENDASH_PUBLIC_ORIGIN=http://localhost:18766`.

---

## 3. macOS & Windows Quick Start

### Install CLI Binary

- **Windows (PowerShell 5.1 / 7+):**
  ```powershell
  irm https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.ps1 | iex
  ```
- **macOS (Apple Silicon / Intel) or Linux user-local CLI:**
  ```sh
  curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | sh -s -- --cli-only
  ```

### Initialize, Launch & Diagnose Sites

```sh
opendash init ./my-site
opendash serve --site ./my-site --open
```

- First-run admin setup opens at `/admin/` (the startup banner displays `Setup : Create first admin at ...` until completed).
- Run `opendash --site ./my-site doctor` for read-only diagnostics across paths, config, site lock, database, and HTTP health.
- Run `opendash --site ./my-site healthcheck --json` for scriptable readiness probes.

*(Contributor live-main preview workflow remains documented in [`live-main-demo.md`](live-main-demo.md).)*

---

## 4. Backups, Copy-First Upgrades & Safe Rollbacks

1. **Before every upgrade**, export and verify a `.odbackup.age` encrypted archive in Admin (`#/operations/backup`) and store its passphrase securely outside the server.
2. **Linux VPS upgrade (copy-first preflight across all active sites):**
   ```sh
   sudo /usr/local/lib/opendash/current/deploy/install-linux.sh \
     --bundle-dir /path/to/extracted-release \
     --version vX.Y.Z \
     --upgrade \
     --confirm-backup
   ```
   `install-linux.sh` checks `opendash check config` with the new binary, stops active systemd units cleanly, copies each site SQLite DB to an isolated temp path outside `/var/lib/opendash/`, runs `opendash check migration --db <copy>`, switches `/usr/local/lib/opendash/current` atomically, restarts units, and verifies `opendash healthcheck`.
3. **Rollback (`--rollback <version>`):**
   ```sh
   sudo /usr/local/lib/opendash/current/deploy/install-linux.sh --rollback vPREVIOUS
   ```
   `install-linux.sh` runs read-only `opendash check db-compat --manifest /usr/local/lib/opendash/<version>/release-manifest.json` per site. If newer forward migrations have already been applied, rollback fails closed and instructs you to restore your pre-upgrade `.odbackup.age` backup into a clean site root instead.

---

## 5. Maintainer Release Cut Workflow

```sh
python cms/scripts/bump-version.py --check
python cms/scripts/bump-version.py 0.1.2
# Review git diff, commit Cargo.toml + Cargo.lock, tag v0.1.2 and push tag to trigger release.yml
```
