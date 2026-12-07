# `opendashcms.com` Production Cutover Runbook (`v0.2.1`)

Actionable operator checklist for upgrading production `https://opendashcms.com` to OpenDash CMS `v0.2.1` with zero-CLI Hub content management (`#/tools/hub-publisher`), client-side WebCrypto Ed25519 feed signing, private `hub-vault/`, and atomic `CURRENT`-pointed feeds.

Related contracts and runbooks:
- [Self-Hosting, Install, Upgrade & Rollback Runbook](self-hosting.md)
- [Official Updates Feed Publishing Runbook](updates-feed-publishing.md)
- [Cloud Template Library Publishing Runbook](cloud-library-publishing.md)
- [Hub CPT & Admin Publisher Design](../designs/opendash-hub-cpt-publisher.md)
- [Demo live theo main](live-main-demo.md) *(local macOS preview host only — distinct from production VPS)*

---

## 1. Preflight & Maintenance Window

- [ ] **Verify `v0.2.1` release artifacts & checksums** (on Linux VPS staging directory, e.g. `/tmp/opendash-v0.2.1`):
  ```bash
  TAG="v0.2.1"
  TARGET="x86_64-unknown-linux-musl"   # or aarch64-unknown-linux-musl
  BASE_URL="https://github.com/OpenDash-CMS/opendash-cms/releases/download/${TAG}"
  mkdir -p /tmp/opendash-v021-bundle && cd /tmp/opendash-v021
  curl -fsSLO "${BASE_URL}/SHA256SUMS.txt"
  curl -fsSLO "${BASE_URL}/opendash-${TAG}-${TARGET}.tar.gz"
  sha256sum -c SHA256SUMS.txt --ignore-missing
  tar -xzf "opendash-${TAG}-${TARGET}.tar.gz" --strip-components=1 -C /tmp/opendash-v021-bundle
  (cd /tmp/opendash-v021-bundle && sha256sum -c checksums.txt)
  ```
- [ ] **Verify `OFFICIAL_UPDATE_PUBKEYS` matches Owner offline key:** Confirm `ed25519.pub.hex` on the operator's offline machine matches [`crypto.rs`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L16-L26) for `key_id: "opendash-2026-primary"`:
  `5e96f36042c1fabde54fc651723c69db0e8a9aa1732c2fcd4cf832b8b90c444d`
- [ ] **Check VPS environment file** (`/etc/opendash/opendash.env` or `/etc/opendash/sites/<slug>.env`):
  - `OPENDASH_PUBLIC_ORIGIN=https://opendashcms.com` is set (required both for `UpdatesV1` `download_url` generation and `window.isSecureContext` WebCrypto Ed25519).
  - `OPENDASH_HUB_MODE` is **not** `0` or `false` (`is_hub_mode_enabled` enables Hub automatically when `opendashcms-theme` is active; `OPENDASH_HUB_MODE=0` forces `404` on `/api/admin/hub/*`, `/cloud-library/v1/*`, and `/updates/v1/*`).
  - `OPENDASH_UPDATES_ALLOW_LOOPBACK` and `OPENDASH_UPDATES_TEST_PUBKEY_HEX` are unset on production.
- [ ] **Verify reverse proxy upload & timeout limits** (see [`Caddyfile.example`](../../cms/deploy/Caddyfile.example) and [`install-linux.sh`](../../cms/deploy/install-linux.sh#L245-L328)):
  - **Caddy (`/etc/caddy/sites-enabled/*.caddy`):**
    ```caddy
    opendashcms.com {
        request_body {
            max_size 4100MiB
        }
        reverse_proxy 127.0.0.1:18766 {
            header_up Host {host}
            flush_interval -1
            transport http {
                response_header_timeout 300s
            }
        }
    }
    ```
    *Why `4100MiB` (`4100MB` minimum; `4100MiB` > 4 GiB): covers `68 MiB` `/api/admin/hub/packages/upload`, `52 MiB` `/api/admin/hub/templates/import-zip`, and `4 GiB + 2 MiB` `.odbackup.age` uploads.* Validate with `sudo caddy validate --config /etc/caddy/Caddyfile` and reload if changed.
  - **Nginx (if used instead of Caddy):** verify `client_max_body_size 4100m;`, `proxy_request_buffering off;`, and `proxy_read_timeout 300s;`.
- [ ] **Open maintenance window:** Announce cutover and pause concurrent Studio/Admin editorial edits so `begin_maintenance` and theme/content cutover have no competing writers.

---

## 2. Pre-Upgrade Encrypted Backup (`.odbackup.age`)

- [ ] **Create encrypted backup via Admin UI** (`https://opendashcms.com/admin/#/tools/backup` → **Backup** tab, backed by `POST /api/admin/operations/backups`):
  - If 10 existing artifacts are stored (`MAX_BACKUP_ARTIFACTS = 10`), delete an older expired archive first.
  - Enter a **16–128 character** encryption passphrase (not stored on the VPS) and optional reason (e.g., `pre-v0.2.1-cutover`), then start the backup job and wait for state `succeeded`.
- [ ] **Download and verify integrity off-VPS:**
  - Download the `.odbackup.age` file (`GET /api/admin/operations/backups/{id}/file`) to the operator's local secure machine.
  - Compare local file byte size and `sha256sum <file>.odbackup.age` / `shasum -a 256 <file>.odbackup.age` against the SHA-256 receipt displayed in `#/tools/backup`.
  - Store both the verified `.odbackup.age` archive and the passphrase off-VPS before modifying the binary or database.

---

## 3. Upgrade `opendash` Binary (`v0.2.1`) & Polished `opendashcms-theme`

### 3a. Production Linux VPS Binary Upgrade
- [ ] **Run copy-first upgrade via [`install-linux.sh`](../../cms/deploy/install-linux.sh):**
  ```bash
  sudo /tmp/opendash-v021-bundle/deploy/install-linux.sh \
    --bundle-dir /tmp/opendash-v021-bundle \
    --version v0.2.1 \
    --upgrade \
    --confirm-backup
  ```
  *What this executes atomically:* `--check-config` with the new binary across all `/etc/opendash/*.env` sites → stops systemd units → copies each SQLite DB (`+ -wal/-shm`) into an isolated temp dir outside `site_root` → runs `opendash check migration --db <copy>` → installs updated systemd unit files → flips `/usr/local/lib/opendash/current` symlink → restarts units → runs `opendash healthcheck --port <port> --timeout-ms 10000`.
- [ ] **Verify running binary and site diagnostics on VPS:**
  ```bash
  opendash --version   # Expect: opendash 0.2.1
  sudo -u opendash env OPENDASH_SITE_ROOT=/var/lib/opendash OPENDASH_PORT=18766 \
    OPENDASH_PUBLIC_ORIGIN=https://opendashcms.com \
    opendash doctor --json
  sudo -u opendash env OPENDASH_SITE_ROOT=/var/lib/opendash OPENDASH_PORT=18766 \
    opendash healthcheck --json
  ```
  *(If using a named site `--site <slug>`, source `/etc/opendash/sites/<slug>.env` and verify `opendash@<slug>.service`.)*
- [ ] **Note for local macOS / Cloudflare-tunnel preview host (NOT production VPS):** Per [`live-main-demo.md`](live-main-demo.md), after the `v0.2.1` release PRs merge to `main`, Owner updates the local port `18766` LaunchAgent separately via `bash ../ops/update-live-server.sh` (never run from a feature worktree or on production).

### 3b. Pre-Switch Legacy Check & Activate Polished `opendashcms-theme.zip`
- [ ] *(Recommended before activating the new theme)* Note that legacy `showcase_item` and `showcase_category` are declared by the **old** `opendashcms-theme`. Once the new `v0.2.1` `opendashcms-theme.zip` is activated, those schemas become `withdrawn` and disappear from the Admin Content sidebar (see Step 4 Path B if already activated). If active `showcase_item` entries exist right now, unpublish & trash them at `#/cpt/showcase_item` before switching themes (or clean up via Step 4).
- [ ] **Upload & activate polished `opendashcms-theme.zip`:**
  - Go to **Themes → Install theme** (`#/appearance/themes/install`), upload the `v0.2.1` `opendashcms-theme.zip`, and click **Activate** (or enable **Install and activate**; existing revisions can also be managed under `#/appearance/themes`).
- [ ] **Confirm Hub activation & 4 Hub CPTs:**
  - Reload Admin (hard refresh) and verify `/auth/me` returns `"hub_mode_enabled": true` and **Utilities → Hub publisher** (`#/tools/hub-publisher`) appears in the sidebar.
  - Confirm all 4 Hub CPTs are visible under **Content**:
    1. **Templates** (`cloud_template` → `/templates`, taxonomies `template_category`, `template_collection`)
    2. **Themes** (`theme_package` → `/theme-catalog`, taxonomy `theme_category`)
    3. **Plugins** (`plugin_package` → `/plugins`, taxonomy `plugin_category`)
    4. **Core Releases** (`core_release` → `/releases`)
- [ ] **Verify/update Header & Footer menus + Favicon (`#/studio/menus` & theme options):**
  - Open **Customize Studio → Menus** (`#/studio/menus`) and verify slots assigned to `opendashcms-theme`:
    - `primary`: `Features` (`/features`), `Docs` (`/docs/quickstart`), `Templates` (`/templates`), `Themes` (`/theme-catalog`), `Plugins` (`/plugins`), `Releases` (`/releases`), `Blog` (`/blog`).
    - `footer_product`, `footer_developers`, `footer_community`: include `/templates`, `/theme-catalog`, `/plugins`, `/releases`, and `/blog`.
  - Verify theme `assets/favicon.svg` is present (`GET /themes/opendashcms-theme/assets/favicon.svg` returns `200`, `image/svg+xml`).
  - Open **Customize Studio → Options** (`#/studio/options/theme/default`) and update `version_badge` to `v0.2.1` if displayed.

---

## 4. Clean Up Legacy `showcase_item` / `showcase_category` & Conflicting `page:templates`

- [ ] **Remove conflicting static Page `page:templates` (CRITICAL):**
  - Open **Pages → All pages** (`#/pages`) and locate any page with slug `templates` (if left published, it shadows the `cloud_template` archive `/templates`!).
  - Unpublish (**Move to draft**) → **Move to Trash** → open **Trash** (`#/pages?status=trash`) → click **Delete permanently** (or **Empty Trash**).
- [ ] **Purge legacy `showcase_item` entries & `showcase_category` terms:**
  - **If old theme is still active (or temporarily re-activated in `#/appearance/themes`):**
    1. Open `#/cpt/showcase_item`: select all → Bulk **Move to draft** → Bulk **Move to Trash** → switch to Trash (`#/cpt/showcase_item?status=trash`) → click **Empty Trash**.
    2. Open `#/cpt/showcase_item/taxonomy/showcase_category` and delete all terms.
  - **If `v0.2.1` `opendashcms-theme` is already active (`showcase_item` is `withdrawn`):**
    1. Any *trashed* entries appear at **Content Models → Content types → `showcase_item`** (`#/content-structure/content-types/showcase_item`) under **Retained Trash Maintenance** → click **Delete permanently** on each row (`DELETE /api/admin/content-types/showcase_item/entries/{id}?retained_trash=true` with `X-Confirm-Purge: true`).
    2. If any *non-trashed* `showcase_item` entries remain, either temporarily activate the prior theme revision in `#/appearance/themes` to trash & empty via UI, or unpublish (`POST .../publication` `{"status":"draft"}`), trash (`POST .../trash`), and purge (`POST /api/admin/content-types/showcase_item/trash/empty` with `{"retained_trash":true}` and `X-Confirm-Purge: true`) via authenticated Admin session + CSRF.
    3. Once 0 entries reference `showcase_category`, open **Content Models → Taxonomies** (`#/content-structure/taxonomies`) or `#/taxonomy/showcase_category/terms` and delete all `showcase_category` terms.
- [ ] **Configure 301 Redirects (`#/tools/redirects`):**
  - Add permanent `301` redirect rules for any legacy `/showcase` or `/showcase/*` URLs (e.g., `/showcase` → `/theme-catalog` or `/templates`, plus individual legacy showcase item slugs → their new `/theme-catalog/<slug>` or `/templates/<slug>` URLs).
- [ ] **Verify search index & `404` behavior:**
  - Optionally run **Rebuild search index** under **Utilities → Search index** (`#/tools/search`).
  - Confirm purged/draft slugs return HTTP `404` and `GET /api/public/search?s=<removed-slug>` returns `0` hits.

---

## 5. Offline `ed25519.pk8` Signing Key Preparation (`0` Secret Key on VPS)

> **Security Invariant:** NEVER upload, store, or mount `ed25519.pk8` on the production VPS, in SQLite, `database/secrets/`, `/etc/opendash/`, or Git. Signing executes locally in the operator's browser (WebCrypto `Ed25519`) or offline workstation.

- [ ] **Verify Owner's existing offline keypair:**
  ```sh
  chmod 600 ~/.opendash-signing-keys/ed25519.pk8
  head -n 1 ~/.opendash-signing-keys/ed25519.pub.hex
  ```
  Confirm output equals `5e96f36042c1fabde54fc651723c69db0e8a9aa1732c2fcd4cf832b8b90c444d` (`opendash-2026-primary` in [`crypto.rs`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L16-L26)).
- [ ] **When to run `opendash updates keygen`:**
  ```sh
  opendash updates keygen --out-dir ~/.opendash-signing-keys
  ```
  Run **only** when provisioning a brand-new keypair or preparing a key rotation (`--force` overwrites existing keys).
  > **Warning:** A newly generated keypair **will fail verification** on already-shipped client CMS binaries (`v0.2.0` / `v0.2.1`) unless its 32-byte public key is compiled into `OFFICIAL_UPDATE_PUBKEYS` in [`crypto.rs`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L16-L26).
- [ ] **Key Rotation Reference (if rotating keys in a future release):**
  1. Generate candidate keypair offline (`opendash updates keygen --out-dir ~/.opendash-signing-keys-next`).
  2. Populate `("opendash-2026-next", Some([...]))` in `OFFICIAL_UPDATE_PUBKEYS` and release Core first while continuing to sign with `opendash-2026-primary`.
  3. Switch `Signing Key ID` to `opendash-2026-next` after clients upgrade. If compromised, add the old `key_id` to `REVOKED_UPDATE_KEY_IDS` and ship an emergency Core patch.

---

## 6. Upload `.zip` Packages & Sign via WebCrypto Ed25519 on `#/tools/hub-publisher`

Open `https://opendashcms.com/admin/#/tools/hub-publisher` in a modern HTTPS browser (`window.isSecureContext === true`).

### 6a. Import 26 Cloud Templates & Sync Cloud Library Feed
- [ ] **Import all 26 Cloud Template `.zip`s** (`dist/zips/*.zip`, including fixed `agency-editorial-portfolio.zip` with visible contrast CTA):
  - Under **Cloud Library V1 Feed → Import Studio Cloud Template ZIP (saved as Draft)** (`POST /api/admin/hub/templates/import-zip`, `52 MiB` limit), choose each `.zip` and click **Import Draft** (media assets deduplicate by SHA-256; each template imports as a `draft` `cloud_template`).
  - *(Batch option: iterate over `dist/zips/*.zip` with an authenticated Admin session cookie + `X-CSRF-Token` + `Origin: https://opendashcms.com` to `POST /api/admin/hub/templates/import-zip`.)*
- [ ] **Review & Publish all 26 `cloud_template` entries** under **Templates** (`#/cpt/cloud_template`): confirm `template_category`, `template_collection`, `featured_image`, and `mobile_preview`, then **Publish** all 26 templates.
- [ ] **Sync Cloud Library Feed:** On `#/tools/hub-publisher`, click **Sync Cloud Feed** (`POST /api/admin/hub/templates/sync`).
  - Verify `0` template portability warnings and `Items: 26` (`published_count: 26`).
  - On VPS, verify `<site_root>/cloud-library/v1/CURRENT` (e.g. `/var/lib/opendash/cloud-library/v1/CURRENT`) exists and resolves to `releases/<gen_id>/`.

### 6b. Upload Official Theme & Plugin `.zip`s to Private `hub-vault/`
- [ ] **Upload Official Themes (`<= 64 MiB` each)** under **Upload Theme / Plugin Release ZIP to Hub Vault** (`POST /api/admin/hub/packages/upload`, `68 MiB` route limit, `Auto-detect` or `Theme (.zip)`):
  - `opendash-starter.zip` & `opendashcms-theme.zip`
  - All 10 showcase themes (`aura-dental.zip`, `ember-hearth.zip`, `kien-architects.zip`, `kuro-studio.zip`, `maison-living.zip`, `moc-da-objects.zip`, `shift-summit.zip`, `suong-mai-retreat.zip`, `the-meridian.zip`, `vanguard-legal.zip`)
- [ ] **Upload Official Plugins (`<= 5 MiB` each, strict `manifest_schema == 4`)** (`Auto-detect` or `Plugin (v4 .zip)`):
  - `seo-sitemap-helper.zip`
  - `announcement-bar.zip`
- [ ] **Complete metadata & Publish package entries** under **Themes** (`#/cpt/theme_package`) and **Plugins** (`#/cpt/plugin_package`):
  - Verify auto-populated `package_id`, `latest_version`, `zip_sha256`, `zip_size_bytes`, `content_digest`, and `runtime_kind` (`js` / `wasm` / `hybrid`).
  - Set `theme_category` / `plugin_category`, `excerpt`, `changelog_summary`, `min_cms_version`, `live_demo_url`, `source_repo_url`, and `permissions_summary`, then **Publish** every intended package (unpublished drafts are skipped during Updates feed preparation).

### 6c. Create & Publish `core_release` (`0.2.1`)
- [ ] Open **Core Releases → Add new** (`#/cpt/core_release/new`) and create the `0.2.1` entry:
  - Title: `OpenDash CMS 0.2.1` (slug: `opendash-v0-2-1`, `menu_order: 5` so it orders ahead of `0.2.0`)
  - `release_version`: `0.2.1` *(exact SemVer; `prepare_updates_feed` selects the highest published SemVer)*
  - `security_advisory`: `false` *(or `true` if advisory applies)*
  - `release_url`: `https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.2.1`
  - `changelog_highlights`: add key `0.2.1` release highlights (up to 16) + summary body/excerpt.
- [ ] Click **Publish** and confirm `https://opendashcms.com/download` reflects `v0.2.1`.

### 6d. Prepare & Sign `UpdatesV1` Feed
- [ ] On `#/tools/hub-publisher`, select **Feed validity window** = `14 days` (valid up to 30 days) and click **Prepare & Sign Updates** (`POST /api/admin/hub/updates/prepare`).
- [ ] **Inspect the Sign & Publish Updates Feed modal:**
  - Confirm `Sequence #<max + 1>` (strictly monotonic), `Core 0.2.1`, `Expires` date, **0 unexpected entries in `Skipped unpublished or missing vault packages`**, and verify every expected theme & plugin `package_id`, `version`, and `Size` (check `content_digest` & `zip_sha256` on the package CPT entries or via **Download index.json** in the Offline tab if auditing full hashes pre-publish).
- [ ] **Sign & Publish — Primary (Browser WebCrypto Ed25519):**
  1. Stay on the **Browser Ed25519 Key (.pk8)** tab.
  2. Confirm **Signing Key ID** is `opendash-2026-primary`.
  3. Click **Select ed25519.pk8** and select local `~/.opendash-signing-keys/ed25519.pk8` (supports both PKCS#8 v2 `85 B` from `ring` and PKCS#8 v1 `48 B`; signed locally over `"opendash-updates-v1\0" || raw_index_json`).
  4. Click **Sign Locally & Publish** (`POST /api/admin/hub/updates/publish`).
- [ ] **Sign & Publish — Offline Fallback (if browser rejects WebCrypto Ed25519):**
  1. Switch to **Offline Signature JSON (.sig)** tab and click **Download index.json**.
  2. Sign on the offline workstation:
     ```sh
     opendash updates sign-index \
       --index ~/Downloads/updates-index-seq-<N>.json \
       --key-file ~/.opendash-signing-keys/ed25519.pk8 \
       --key-id opendash-2026-primary \
       --base-url https://opendashcms.com/updates/v1/
     ```
  3. Paste the resulting `.sig` JSON into the modal textarea and click **Verify & Publish Feed**.
- [ ] Verify success notice `Published signed Updates Feed sequence #<N> (seq-<N>, <count> packages).` and confirm `<site_root>/updates/v1/CURRENT` resolves to `seq-<N>`.

### 6e. Vault GC & Post-Cutover Backup
- [ ] Click **Clean up unused ZIPs** on `#/tools/hub-publisher` (`POST /api/admin/hub/vault/gc`) if unreferenced vault ZIPs or stale generations exist (retains `CURRENT`, `PREV`, and DB-referenced ZIPs; ignores `.incoming-*`/`.staging-*` < 15 minutes).
- [ ] Open **Utilities → Backup & restore** (`#/tools/backup`) and export a **post-cutover `.odbackup.age` archive** (now captures `HubVaultFile` + `PublishedFeedFile` for `cloud-library/v1` and `updates/v1`), verify SHA-256, and store off-VPS.

---

## 7. Smoke-Check Verification & Safe Rollback Playbook

### 7a. Automated `curl` Surface, Feed & API Smoke Suite
- [ ] Run the full read-only production verification script against `https://opendashcms.com`:
  ```bash
  set -euo pipefail
  BASE="https://opendashcms.com"
  # Note: if probing loopback before DNS/Caddy cutover, use http://127.0.0.1:18766 with -H "Host: opendashcms.com"

  # 1. Public web surfaces (HTTP 200)
  for p in / /features /download /docs /docs/quickstart /blog \
           /templates /templates/agency-editorial-portfolio \
           /theme-catalog /plugins /releases; do
    code=$(curl -sS -o /dev/null -w '%{http_code}' "${BASE}${p}")
    echo "$code $p"
    [ "$code" = "200" ]
  done

  # 2. 404 handling & theme favicon.svg
  [ "$(curl -sS -o /dev/null -w '%{http_code}' "${BASE}/nonexistent-404")" = "404" ]
  curl -fsSI "${BASE}/themes/opendashcms-theme/assets/favicon.svg" | grep -iq 'content-type:.*image/svg+xml'

  # 3. Page content checks (/download v0.2.1 + <code>, no raw backticks, /blog hygiene)
  DL_HTML=$(curl -fsSL "${BASE}/download")
  printf '%s' "$DL_HTML" | grep -q 'v0\.2\.1'
  printf '%s' "$DL_HTML" | grep -q '<code>'
  if printf '%s' "$DL_HTML" | grep -q '`'; then echo "FAIL: raw backtick on /download" >&2; exit 1; fi
  BLOG_HTML=$(curl -fsSL "${BASE}/blog")
  if printf '%s' "$BLOG_HTML" | grep -q 'opendashcms_admin'; then echo "FAIL: opendashcms_admin leaked on /blog" >&2; exit 1; fi

  # 4. Cloud Library & Updates static feed headers (Cache-Control, nosniff, ETag, 304)
  for feed in /cloud-library/v1/index.json /updates/v1/index.json /updates/v1/index.json.sig; do
    HDRS=$(curl -fsSI "${BASE}${feed}")
    printf '%s\n' "$HDRS" | grep -iq 'cache-control:.*public, max-age=300'
    printf '%s\n' "$HDRS" | grep -iq 'x-content-type-options:.*nosniff'
    ETAG=$(printf '%s\n' "$HDRS" | awk -F': ' 'tolower($1)=="etag"{gsub(/\r/,"",$2); print $2}')
    [ -n "$ETAG" ]
    [ "$(curl -sS -o /dev/null -w '%{http_code}' -H "If-None-Match: ${ETAG}" "${BASE}${feed}")" = "304" ]
  done

  # 5. Path traversal / dotfile rejection (must be 404)
  [ "$(curl -sS -o /dev/null -w '%{http_code}' "${BASE}/cloud-library/v1/.secret.json")" = "404" ]
  [ "$(curl -sS --path-as-is -o /dev/null -w '%{http_code}' "${BASE}/updates/v1/../config/site.json")" = "404" ]

  # 6. Verify Cloud Library count, Updates index/sig & live package .zip downloads
  curl -fsSL "${BASE}/cloud-library/v1/index.json" | python3 -c '
  import json, sys
  cloud = json.load(sys.stdin)
  assert len(cloud["items"]) >= 26, len(cloud["items"])
  print("OK cloud-library/v1:", "items=" + str(len(cloud["items"])))
  '
  curl -fsSL "${BASE}/updates/v1/index.json.sig" | python3 -c '
  import json, sys
  sig = json.load(sys.stdin)
  assert sig["key_id"] == "opendash-2026-primary" and sig["algorithm"] == "ed25519" and sig["signature_base64"], sig
  print("OK updates/v1/index.json.sig:", sig["key_id"])
  '
  curl -fsSL "${BASE}/updates/v1/index.json" | python3 -c '
  import json, sys, urllib.request, hashlib
  idx = json.load(sys.stdin)
  assert idx["core"]["latest_version"] == "0.2.1", idx["core"]
  assert idx["packages"], "expected published packages"
  for pkg in idx["packages"]:
      req = urllib.request.urlopen(pkg["download_url"])
      assert req.status == 200, pkg["download_url"]
      data = req.read()
      assert len(data) == pkg["zip_size_bytes"], pkg["package_id"]
      assert hashlib.sha256(data).hexdigest() == pkg["zip_sha256"], pkg["package_id"]
  print("OK updates/v1:", "seq=" + str(idx["sequence"]), "packages=" + str(len(idx["packages"])))
  '

  # 7. SEO, Health & Public Search API (including 0 hits for purged legacy slugs)
  curl -fsSI "${BASE}/sitemap.xml" | grep -iq 'content-type:.*application/xml'
  curl -fsSI "${BASE}/robots.txt"  | grep -iq 'content-type:.*text/plain'
  curl -fsSL "${BASE}/api/health"  | grep -q '"status":"ok"'
  curl -fsSL "${BASE}/api/public/search?s=Quickstart&limit=5" | grep -q '"items":\['
  curl -fsSL "${BASE}/api/public/search?s=CANARY_OR_PURGED_LEGACY_SLUG&limit=5" | grep -q '"total_items":0'
  ```
- [ ] **Verify `/blog` deduplication, accessibility, and responsive UI in browser:**
  - `/blog`: Featured post renders once in `blog-header-featured`, not duplicated in the archive loop; author renders clean display name (never `opendashcms_admin`).
  - `/features` hero & `/nonexistent-404`: readable contrast on text, `Back Home` button, and search input.
  - `/templates/agency-editorial-portfolio`: Studio Partner pricing CTA button has visible contrast.
  - `/docs/quickstart`: sidebar section link (`<a>`) separated from toggle `<button>`; header/docs `Search ⌘K` uses `<button>`.
  - Mobile `390px` viewport: drawer toggle exposes `Download` and `GitHub` actions with zero horizontal overflow.
- [ ] **Verify real client CMS update-check end-to-end:**
  - On a separate test/client OpenDash CMS (`v0.2.0` or `v0.2.1`) pointed at `https://opendashcms.com/updates/v1/` (default `OFFICIAL_UPDATES_DEFAULT_URL`), open **Utilities → Official updates** (`#/tools/updates`) and trigger a refresh (`GET /api/admin/updates?refresh=true`).
  - Confirm `signature_verified: true`, `last_verified_key_id: "opendash-2026-primary"`, `core_notice.latest_version == "0.2.1"`, and package update/Cloud Library imports (`#/patterns/cloud`) succeed.

### 7b. Safe Rollback Playbook
- [ ] **Rollback `cloud-library/v1` only (`< 1s`, zero downtime):**
  - On `#/tools/hub-publisher`, click **Rollback** on the **Cloud Library V1 Feed** panel (`POST /api/admin/hub/updates/rollback`, `{"feed":"cloud_library"}`) to atomically swap `CURRENT` back to `PREV`. Never `mv` active directories manually while serving requests.
- [ ] **Rollback `updates/v1` feed (monotonic `sequence` preserved):**
  > **CRITICAL WARNING:** NEVER manually edit `updates/v1/CURRENT` or `mv` an older `releases/seq-<N-1>` directory back to active. Clients cache `last_verified_sequence` and reject any lower `sequence` with `RollbackDetected`!
  - On `#/tools/hub-publisher`, click **Prepare Rollback** on the **Official Updates V1 Feed** panel (`POST /api/admin/hub/updates/rollback`, `{"feed":"updates"}`).
  - Review the recovered `PREV` manifest (automatically assigned **`sequence = max_seen + 1`**) and sign locally with `ed25519.pk8` in the modal (or Offline Signature JSON fallback) → **Sign Locally & Publish**.
- [ ] **Rollback `opendash` binary (`v0.2.1` → `v0.2.0`) or full site restore:**
  - If schema compatibility holds, run [`install-linux.sh`](../../cms/deploy/install-linux.sh#L330-L394):
    ```bash
    sudo /usr/local/lib/opendash/current/deploy/install-linux.sh --rollback v0.2.0
    ```
    *(Executes read-only `opendash check db-compat --manifest /usr/local/lib/opendash/v0.2.0/release-manifest.json` before switching `/usr/local/lib/opendash/current` and restarting systemd.)*
  - If `--rollback v0.2.0` fails closed due to forward migrations (or if vault/DB recovery is required), restore the pre-upgrade `.odbackup.age` archive via **Utilities → Backup & restore** (`#/tools/backup` → **Restore & safe mode**) into a clean site root, unlock Safe Mode with the administrator password, repoint `/etc/opendash/opendash.env`, and restart `opendash.service`.
