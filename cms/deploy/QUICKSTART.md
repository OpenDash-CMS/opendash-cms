# OpenDash CMS Quick Start

Keep the site directory outside the extracted program folder. For source and licensing, check SOURCE.md and accompanying notices when present. Compare the archive SHA-256 with SHA256SUMS.txt from the [matching release](https://github.com/OpenDash-CMS/opendash-cms/releases) before installing.

OpenDash CMS is a single-binary Rust + SQLite CMS with zero external runtime dependencies.

## 1. Local Desktop Launch (macOS / Windows)

Initialize a new site directory and start OpenDash in your browser:

```sh
opendash init ./my-site
opendash serve --site ./my-site --open
```

Create your first admin account at `http://127.0.0.1:18766/admin/`.

### Useful CLI Commands

```sh
opendash --site ./my-site doctor
opendash --site ./my-site healthcheck --json
opendash serve --site ./my-site --port 8080 --open
```

---

## 2. Linux VPS (Single or Multi-Site with systemd + Caddy HTTPS)

Run as root or a user with `sudo` on Debian/Ubuntu/Linux:

```sh
curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | \
  sh -s -- --domain cms.example.com --enable-service
```

Add an isolated second site (`opendash@blog.service` on the next available port):

```sh
curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | \
  sh -s -- --site blog --domain blog.example.com --enable-service
```

---

## 3. Docker Compose

Production TLS stack (`compose.yml` + `Caddyfile` + `env.example`):

```sh
cp env.example .env
# Edit OPENDASH_DOMAIN in .env
docker compose up -d
```

Local evaluation (`compose.local.yml`, bound strictly to `127.0.0.1:18766`):

```sh
docker compose -f compose.local.yml up -d
```

---

## 4. Backups, Upgrades & Safe Rollbacks

Always export and verify an encrypted `.odbackup.age` backup from Admin before upgrading:

```sh
sudo /usr/local/lib/opendash/current/deploy/install-linux.sh \
  --bundle-dir /path/to/extracted-release \
  --version vX.Y.Z \
  --upgrade \
  --confirm-backup
```

Roll back binaries (automatically verifies read-only SQLite migration compatibility first):

```sh
sudo /usr/local/lib/opendash/current/deploy/install-linux.sh --rollback vPREVIOUS
```

If an upgrade applied newer SQL migrations absent from the older binary, OpenDash refuses in-place rollback to prevent corruption. Restore your pre-upgrade `.odbackup.age` archive into a clean site root instead.
