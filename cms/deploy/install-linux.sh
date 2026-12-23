#!/usr/bin/env bash
set -euo pipefail

# Explicit operator installer, multi-site provisioner, upgrader & rollback tool for OpenDash on Linux.
# Usage:
#   sudo ./install-linux.sh --bundle-dir <extracted_bundle> --version <semver_or_sha> [OPTIONS]
#   sudo ./install-linux.sh --rollback <version> [--site <slug>]

BUNDLE_DIR=""
VERSION=""
SITE_SLUG=""
DOMAIN=""
PORT_OVERRIDE=""
EXTERNAL_DB_DIR=""
PROXY_MODE=""
ENABLE_SERVICE="false"
INSTALL_PROXY="false"
ALLOW_UPGRADE="false"
CONFIRM_BACKUP="false"
ROLLBACK_VERSION=""
ASSUME_YES="false"

usage() {
  cat >&2 <<'EOF'
Usage:
  install-linux.sh --bundle-dir <dir> --version <ver> [options]
  install-linux.sh --rollback <ver> [options]

Options:
  --site <slug>            Provision isolated site (<slug>: ^[a-z0-9][a-z0-9-]*$)
  --domain <host>          Public domain (sets OPENDASH_PUBLIC_ORIGIN=https://<host>)
  --port <u16>             Override internal loopback port
  --external-db-dir <dir>  Store SQLite DB in <dir> and add systemd ReadWritePaths drop-in
  --proxy <caddy|nginx|none> Reverse proxy mode (default: caddy when --domain set, else none)
  --enable-service         Install/enable/start systemd service and run opendash healthcheck
  --install-proxy          Allow non-interactive apt install of caddy/nginx on Debian/Ubuntu
  --upgrade                Upgrade installed binary across active sites (copy-first preflight)
  --confirm-backup         Acknowledge verified .odbackup.age backup before --upgrade
  --rollback <ver>         Roll back active binary symlink after read-only DB compat check
  --yes                    Non-interactive confirmation for proxy setup (does NOT skip --confirm-backup)
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bundle-dir) [[ $# -ge 2 ]] || { echo "Missing value for --bundle-dir" >&2; exit 2; }; BUNDLE_DIR="$2"; shift 2 ;;
    --version) [[ $# -ge 2 ]] || { echo "Missing value for --version" >&2; exit 2; }; VERSION="$2"; shift 2 ;;
    --site) [[ $# -ge 2 ]] || { echo "Missing value for --site" >&2; exit 2; }; SITE_SLUG="$2"; shift 2 ;;
    --domain) [[ $# -ge 2 ]] || { echo "Missing value for --domain" >&2; exit 2; }; DOMAIN="$2"; shift 2 ;;
    --port) [[ $# -ge 2 ]] || { echo "Missing value for --port" >&2; exit 2; }; PORT_OVERRIDE="$2"; shift 2 ;;
    --external-db-dir) [[ $# -ge 2 ]] || { echo "Missing value for --external-db-dir" >&2; exit 2; }; EXTERNAL_DB_DIR="$2"; shift 2 ;;
    --proxy) [[ $# -ge 2 ]] || { echo "Missing value for --proxy" >&2; exit 2; }; PROXY_MODE="$2"; shift 2 ;;
    --enable-service) ENABLE_SERVICE="true"; shift ;;
    --install-proxy) INSTALL_PROXY="true"; shift ;;
    --upgrade) ALLOW_UPGRADE="true"; shift ;;
    --confirm-backup) CONFIRM_BACKUP="true"; shift ;;
    --rollback) [[ $# -ge 2 ]] || { echo "Missing value for --rollback" >&2; exit 2; }; ROLLBACK_VERSION="$2"; shift 2 ;;
    --yes) ASSUME_YES="true"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage; exit 2 ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

if [[ -n "$SITE_SLUG" ]]; then
  if [[ ! "$SITE_SLUG" =~ ^[a-z0-9][a-z0-9-]*$ || "$SITE_SLUG" == "current" ]]; then
    echo "Invalid --site '$SITE_SLUG' (must match ^[a-z0-9][a-z0-9-]*$ and not be 'current')." >&2
    exit 2
  fi
fi

if [[ -n "$DOMAIN" ]]; then
  if [[ "$DOMAIN" == *"://"* || "$DOMAIN" == *"/"* || "$DOMAIN" =~ [[:space:]] || ! "$DOMAIN" =~ ^[A-Za-z0-9.-]+$ ]]; then
    echo "Invalid --domain '$DOMAIN' (provide bare hostname like cms.example.com without scheme or path)." >&2
    exit 2
  fi
fi

if [[ -n "$PORT_OVERRIDE" ]]; then
  if [[ ! "$PORT_OVERRIDE" =~ ^[0-9]+$ || "$PORT_OVERRIDE" -lt 1 || "$PORT_OVERRIDE" -gt 65535 ]]; then
    echo "Invalid --port '$PORT_OVERRIDE' (must be 1..65535)." >&2
    exit 2
  fi
fi

if [[ -n "$EXTERNAL_DB_DIR" ]]; then
  if [[ "$EXTERNAL_DB_DIR" != /* || "$EXTERNAL_DB_DIR" == *$'\n'* ]]; then
    echo "Invalid --external-db-dir '$EXTERNAL_DB_DIR' (must be an absolute path)." >&2
    exit 2
  fi
fi

if [[ -n "$PROXY_MODE" && "$PROXY_MODE" != "caddy" && "$PROXY_MODE" != "nginx" && "$PROXY_MODE" != "none" ]]; then
  echo "Invalid --proxy '$PROXY_MODE' (expected caddy, nginx, or none)." >&2
  exit 2
fi

if [[ $EUID -ne 0 ]]; then
  echo "Run as root (sudo) to manage system directories, services, and /usr/local/lib/opendash." >&2
  exit 1
fi

load_site_env() {
  local env_file="$1"
  ENV_SITE_ROOT=""
  ENV_PORT="18766"
  ENV_PUBLIC_ORIGIN=""
  ENV_DB_PATH=""
  ENV_BIND_ADDR=""
  ENV_LOG_LEVEL="info"
  [[ -f "$env_file" ]] || return 0
  local line key val
  while IFS= read -r line || [[ -n "$line" ]]; do
    line="${line%$'\r'}"
    [[ -z "$line" || "$line" == \#* || "$line" != *=* ]] && continue
    key="${line%%=*}"
    val="${line#*=}"
    val="${val#\"}"; val="${val%\"}"
    val="${val#\'}"; val="${val%\'}"
    case "$key" in
      OPENDASH_SITE_ROOT) ENV_SITE_ROOT="$val" ;;
      OPENDASH_PORT) ENV_PORT="$val" ;;
      OPENDASH_PUBLIC_ORIGIN) ENV_PUBLIC_ORIGIN="$val" ;;
      OPENDASH_DB_PATH) ENV_DB_PATH="$val" ;;
      OPENDASH_BIND_ADDR) ENV_BIND_ADDR="$val" ;;
      OPENDASH_LOG_LEVEL) ENV_LOG_LEVEL="$val" ;;
    esac
  done < "$env_file"
}

upsert_env_key() {
  local env_file="$1"
  local key="$2"
  local val="$3"
  local tmp
  tmp="$(mktemp)"
  if [[ -f "$env_file" ]]; then
    grep -v "^${key}=" "$env_file" > "$tmp" || true
  fi
  printf '%s=%s\n' "$key" "$val" >> "$tmp"
  mv "$tmp" "$env_file"
  chown root:opendash "$env_file"
  chmod 0640 "$env_file"
}

run_as_opendash_with_env() {
  local env_file="$1"
  local bin="$2"
  shift 2
  load_site_env "$env_file"
  su -s /bin/sh opendash -c '
    export OPENDASH_SITE_ROOT="$1"
    export OPENDASH_PORT="$2"
    export OPENDASH_LOG_LEVEL="$3"
    if [ -n "$4" ]; then export OPENDASH_PUBLIC_ORIGIN="$4"; else unset OPENDASH_PUBLIC_ORIGIN; fi
    if [ -n "$5" ]; then export OPENDASH_DB_PATH="$5"; else unset OPENDASH_DB_PATH; fi
    if [ -n "$6" ]; then export OPENDASH_BIND_ADDR="$6"; else unset OPENDASH_BIND_ADDR; fi
    shift 6
    exec "$@"
  ' _ "$ENV_SITE_ROOT" "$ENV_PORT" "$ENV_LOG_LEVEL" "$ENV_PUBLIC_ORIGIN" "$ENV_DB_PATH" "$ENV_BIND_ADDR" "$bin" "$@"
}

discover_site_envs() {
  local envs=()
  [[ -f /etc/opendash/opendash.env ]] && envs+=("/etc/opendash/opendash.env")
  if [[ -d /etc/opendash/sites ]]; then
    local f
    for f in /etc/opendash/sites/*.env; do
      [[ -f "$f" ]] && envs+=("$f")
    done
  fi
  printf '%s\n' "${envs[@]:-}"
}

unit_for_env_file() {
  local env_file="$1"
  if [[ "$env_file" == "/etc/opendash/opendash.env" ]]; then
    echo "opendash.service"
  else
    local base="${env_file##*/}"
    echo "opendash@${base%.env}.service"
  fi
}

pick_next_site_port() {
  local candidate=18768
  local used="" f p
  for f in /etc/opendash/*.env /etc/opendash/sites/*.env; do
    [[ -f "$f" ]] || continue
    load_site_env "$f"
    [[ -n "$ENV_PORT" ]] && used="$used $ENV_PORT "
  done
  while [[ "$used" == *" $candidate "* ]]; do
    candidate=$((candidate + 1))
  done
  echo "$candidate"
}

find_deploy_file() {
  local name="$1"
  if [[ -n "$BUNDLE_DIR" && -f "$BUNDLE_DIR/deploy/$name" ]]; then
    echo "$BUNDLE_DIR/deploy/$name"
  elif [[ -f "$SCRIPT_DIR/$name" ]]; then
    echo "$SCRIPT_DIR/$name"
  else
    return 1
  fi
}

install_systemd_units() {
  command -v systemctl >/dev/null 2>&1 || return 0
  local u1 u2
  if u1="$(find_deploy_file opendash.service)"; then
    install -m 0644 "$u1" /etc/systemd/system/opendash.service
  fi
  if u2="$(find_deploy_file opendash@.service)"; then
    install -m 0644 "$u2" /etc/systemd/system/opendash@.service
  fi
  systemctl daemon-reload
}

ensure_proxy_binary() {
  local tool="$1"
  command -v "$tool" >/dev/null 2>&1 && return 0
  if [[ "$INSTALL_PROXY" == "true" ]] && command -v apt-get >/dev/null 2>&1; then
    DEBIAN_FRONTEND=noninteractive apt-get update -y
    DEBIAN_FRONTEND=noninteractive apt-get install -y "$tool"
    return 0
  fi
  if [[ -t 0 && -r /dev/tty && "$ASSUME_YES" != "true" ]]; then
    printf "Reverse proxy '%s' is not installed. Install via apt-get now? [y/N] " "$tool" > /dev/tty
    local ans=""
    read -r ans < /dev/tty || ans=""
    if [[ "$ans" =~ ^[Yy]$ ]] && command -v apt-get >/dev/null 2>&1; then
      DEBIAN_FRONTEND=noninteractive apt-get update -y
      DEBIAN_FRONTEND=noninteractive apt-get install -y "$tool"
      return 0
    fi
  fi
  echo "Reverse proxy '$tool' not found. Install '$tool' manually or pass --install-proxy (Debian/Ubuntu) or --proxy none." >&2
  exit 1
}

configure_caddy() {
  local key="$1" domain="$2" port="$3"
  ensure_proxy_binary caddy
  install -d -m 0755 /etc/caddy /etc/caddy/sites-enabled
  local site_cfg="/etc/caddy/sites-enabled/${key}.caddy"
  cat > "$site_cfg" <<EOF
${domain} {
	request_body {
		max_size 4100MiB
	}

	reverse_proxy 127.0.0.1:${port} {
		header_up Host {host}
		flush_interval -1
		transport http {
			response_header_timeout 300s
		}
	}
}
EOF
  chmod 0644 "$site_cfg"

  local main_caddy="/etc/caddy/Caddyfile"
  if [[ ! -f "$main_caddy" ]]; then
    printf 'import /etc/caddy/sites-enabled/*.caddy\n' > "$main_caddy"
    chmod 0644 "$main_caddy"
  elif ! grep -Fq '/etc/caddy/sites-enabled/*.caddy' "$main_caddy"; then
    printf '\nimport /etc/caddy/sites-enabled/*.caddy\n' >> "$main_caddy"
  fi

  if ! caddy validate --config "$main_caddy" >/dev/null 2>&1; then
    echo "Caddy validation failed on $main_caddy. Ensure 'import /etc/caddy/sites-enabled/*.caddy' sits at top level outside nested blocks, then run: sudo systemctl reload caddy" >&2
    exit 1
  fi
  if command -v systemctl >/dev/null 2>&1 && systemctl list-unit-files caddy.service >/dev/null 2>&1; then
    systemctl enable --now caddy >/dev/null 2>&1 || true
    systemctl reload caddy
  fi
}

configure_nginx() {
  local key="$1" domain="$2" port="$3"
  ensure_proxy_binary nginx
  install -d -m 0755 /etc/nginx/sites-available /etc/nginx/sites-enabled
  local avail="/etc/nginx/sites-available/${key}.conf"
  local enabled="/etc/nginx/sites-enabled/${key}.conf"
  cat > "$avail" <<EOF
server {
    listen 80;
    listen [::]:80;
    server_name ${domain};
    return 301 https://\$host\$request_uri;
}

server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name ${domain};

    ssl_certificate     /etc/letsencrypt/live/${domain}/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/${domain}/privkey.pem;

    client_max_body_size 4100m;

    location / {
        proxy_pass http://127.0.0.1:${port};
        proxy_http_version 1.1;
        proxy_set_header Host \$host;
        proxy_request_buffering off;
        proxy_read_timeout 300s;
        proxy_send_timeout 300s;
    }
}
EOF
  chmod 0644 "$avail"
  if [[ -f "/etc/letsencrypt/live/${domain}/fullchain.pem" && -f "/etc/letsencrypt/live/${domain}/privkey.pem" ]]; then
    ln -sfn "$avail" "$enabled"
    nginx -t
    systemctl reload nginx >/dev/null 2>&1 || true
  else
    echo "Nginx config written to $avail (not symlinked to sites-enabled until TLS certs exist)."
    echo "Run: sudo certbot --nginx -d ${domain}"
  fi
}

# --- Rollback flow (exempt from --bundle-dir / --version) ---
if [[ -n "$ROLLBACK_VERSION" ]]; then
  if [[ -n "$BUNDLE_DIR" || -n "$VERSION" || "$ALLOW_UPGRADE" == "true" ]]; then
    echo "--rollback cannot be combined with --bundle-dir, --version, or --upgrade." >&2
    exit 2
  fi
  if [[ ! "$ROLLBACK_VERSION" =~ ^[A-Za-z0-9._-]+$ || "$ROLLBACK_VERSION" == "current" ]]; then
    echo "Invalid --rollback version '$ROLLBACK_VERSION'." >&2
    exit 2
  fi
  RB_DIR="/usr/local/lib/opendash/${ROLLBACK_VERSION}"
  if [[ ! -x "$RB_DIR/opendash" || ! -f "$RB_DIR/release-manifest.json" ]]; then
    echo "Rollback target missing '$RB_DIR/opendash' or '$RB_DIR/release-manifest.json'." >&2
    exit 1
  fi
  CURR_BIN="/usr/local/lib/opendash/current/opendash"
  [[ -x "$CURR_BIN" ]] || CURR_BIN="$RB_DIR/opendash"

  mapfile -t SITE_ENVS < <(discover_site_envs)
  for envf in "${SITE_ENVS[@]}"; do
    [[ -n "$envf" ]] || continue
    load_site_env "$envf"
    db_file="${ENV_DB_PATH:-${ENV_SITE_ROOT}/database/opendash.sqlite}"
    if [[ -f "$db_file" ]]; then
      if ! run_as_opendash_with_env "$envf" "$CURR_BIN" check db-compat --manifest "$RB_DIR/release-manifest.json"; then
        echo "Rollback blocked for ${envf}: database contains forward migrations absent from ${ROLLBACK_VERSION}." >&2
        echo "To downgrade safely, restore your pre-upgrade .odbackup.age archive into a clean site root." >&2
        exit 1
      fi
    fi
    run_as_opendash_with_env "$envf" "$RB_DIR/opendash" check config >/dev/null
  done

  ACTIVE_UNITS=()
  if command -v systemctl >/dev/null 2>&1; then
    for envf in "${SITE_ENVS[@]}"; do
      [[ -n "$envf" ]] || continue
      unit="$(unit_for_env_file "$envf")"
      if systemctl is-active --quiet "$unit" 2>/dev/null; then
        ACTIVE_UNITS+=("$unit")
        systemctl stop "$unit"
      fi
    done
  fi

  ln -sfn "$RB_DIR" /usr/local/lib/opendash/current
  install -d -m 0755 /usr/local/bin
  ln -sfn /usr/local/lib/opendash/current/opendash /usr/local/bin/opendash

  if [[ ${#ACTIVE_UNITS[@]} -gt 0 ]]; then
    for unit in "${ACTIVE_UNITS[@]}"; do
      systemctl start "$unit"
    done
    for envf in "${SITE_ENVS[@]}"; do
      [[ -n "$envf" ]] || continue
      unit="$(unit_for_env_file "$envf")"
      if printf '%s\n' "${ACTIVE_UNITS[@]}" | grep -Fxq "$unit"; then
        load_site_env "$envf"
        /usr/local/lib/opendash/current/opendash healthcheck --port "${ENV_PORT:-18766}" --timeout-ms 10000
      fi
    done
  fi
  echo "Rolled back OpenDash -> $RB_DIR"
  exit 0
fi

# --- Standard install / upgrade requires --bundle-dir and --version ---
if [[ -z "$BUNDLE_DIR" || -z "$VERSION" ]]; then
  usage
  exit 2
fi
if [[ ! "$VERSION" =~ ^[A-Za-z0-9._-]+$ || "$VERSION" == "current" ]]; then
  echo "Invalid --version '$VERSION'." >&2
  exit 2
fi
if [[ ! -x "$BUNDLE_DIR/opendash" ]]; then
  echo "Missing executable $BUNDLE_DIR/opendash" >&2
  exit 1
fi

TARGET_DIR="/usr/local/lib/opendash/$VERSION"
if [[ -e "$TARGET_DIR" && -n "$(ls -A "$TARGET_DIR" 2>/dev/null || true)" && "$ALLOW_UPGRADE" != "true" ]]; then
  echo "Refusing to overwrite non-empty $TARGET_DIR without --upgrade." >&2
  exit 1
fi

if ! id -u opendash >/dev/null 2>&1; then
  useradd --system --home-dir /var/lib/opendash --shell /usr/sbin/nologin opendash
fi

# Upgrade backup acknowledgment gate (M8 D08: --yes alone must never skip --confirm-backup)
if [[ "$ALLOW_UPGRADE" == "true" && "$CONFIRM_BACKUP" != "true" ]]; then
  if [[ -t 0 && -r /dev/tty ]]; then
    printf "Confirm you have an exported verified .odbackup.age backup before upgrading to %s [y/N] " "$VERSION" > /dev/tty
    ans=""
    read -r ans < /dev/tty || ans=""
    [[ "$ans" =~ ^[Yy]$ ]] || { echo "Upgrade cancelled. Re-run with --confirm-backup after backing up." >&2; exit 1; }
  else
    echo "Non-interactive --upgrade requires explicit --confirm-backup." >&2
    exit 1
  fi
fi

install -d -m 0755 /usr/local/lib/opendash "$TARGET_DIR"
if [[ -f "$BUNDLE_DIR/SOURCE.md" ]]; then
  for doc in LICENSE NOTICE THIRD_PARTY_NOTICES.txt SOURCE.md; do
    install -m 0644 "$BUNDLE_DIR/$doc" "$TARGET_DIR/$doc"
  done
  echo "Source and licenses: $TARGET_DIR/SOURCE.md"
fi
install -m 0755 "$BUNDLE_DIR/opendash" "$TARGET_DIR/opendash"
[[ -f "$BUNDLE_DIR/release-manifest.json" ]] && install -m 0644 "$BUNDLE_DIR/release-manifest.json" "$TARGET_DIR/release-manifest.json"
if [[ -d "$BUNDLE_DIR/deploy" ]]; then
  install -d -m 0755 "$TARGET_DIR/deploy"
  cp -R "$BUNDLE_DIR/deploy/." "$TARGET_DIR/deploy/"
fi

# Upgrade mode across existing site(s) when --upgrade is passed (unless adding a brand-new site slug)
if [[ -n "$SITE_SLUG" ]]; then
  SITE_ROOT="/var/lib/opendash/sites/$SITE_SLUG"
  ENV_FILE="/etc/opendash/sites/$SITE_SLUG.env"
  UNIT_NAME="opendash@${SITE_SLUG}.service"
  SITE_KEY="$SITE_SLUG"
else
  SITE_ROOT="/var/lib/opendash"
  ENV_FILE="/etc/opendash/opendash.env"
  UNIT_NAME="opendash.service"
  SITE_KEY="opendash"
fi

install -d -m 0700 -o opendash -g opendash /var/lib/opendash "$SITE_ROOT" "$SITE_ROOT/config" "$SITE_ROOT/database"
install -d -m 0750 -o root -g opendash /etc/opendash /etc/opendash/sites
if [[ -n "$EXTERNAL_DB_DIR" ]]; then
  install -d -m 0700 -o opendash -g opendash "$EXTERNAL_DB_DIR"
fi

if [[ ! -f "$ENV_FILE" ]]; then
  DEFAULT_PORT="18766"
  if [[ -n "$SITE_SLUG" ]]; then
    DEFAULT_PORT="$(pick_next_site_port)"
  fi
  SITE_PORT="${PORT_OVERRIDE:-$DEFAULT_PORT}"
  cat > "$ENV_FILE" <<EOF
OPENDASH_SITE_ROOT=${SITE_ROOT}
OPENDASH_PORT=${SITE_PORT}
OPENDASH_LOG_LEVEL=info
EOF
  chown root:opendash "$ENV_FILE"
  chmod 0640 "$ENV_FILE"
elif [[ -n "$PORT_OVERRIDE" ]]; then
  upsert_env_key "$ENV_FILE" "OPENDASH_PORT" "$PORT_OVERRIDE"
fi

[[ -n "$DOMAIN" ]] && upsert_env_key "$ENV_FILE" "OPENDASH_PUBLIC_ORIGIN" "https://${DOMAIN}"
[[ -n "$EXTERNAL_DB_DIR" ]] && upsert_env_key "$ENV_FILE" "OPENDASH_DB_PATH" "${EXTERNAL_DB_DIR}/opendash.sqlite"

if [[ -n "$EXTERNAL_DB_DIR" ]] && command -v systemctl >/dev/null 2>&1; then
  install -d -m 0755 "/etc/systemd/system/${UNIT_NAME}.d"
  cat > "/etc/systemd/system/${UNIT_NAME}.d/external-db.conf" <<EOF
[Service]
ReadWritePaths=${EXTERNAL_DB_DIR}
EOF
  chmod 0644 "/etc/systemd/system/${UNIT_NAME}.d/external-db.conf"
fi

load_site_env "$ENV_FILE"
ACTIVE_PORT="${ENV_PORT:-18766}"

if [[ "$ALLOW_UPGRADE" == "true" ]]; then
  mapfile -t SITE_ENVS < <(discover_site_envs)
  for envf in "${SITE_ENVS[@]}"; do
    [[ -n "$envf" ]] || continue
    run_as_opendash_with_env "$envf" "$TARGET_DIR/opendash" check config >/dev/null
  done

  ACTIVE_UNITS=()
  if command -v systemctl >/dev/null 2>&1; then
    for envf in "${SITE_ENVS[@]}"; do
      [[ -n "$envf" ]] || continue
      unit="$(unit_for_env_file "$envf")"
      if systemctl is-active --quiet "$unit" 2>/dev/null; then
        ACTIVE_UNITS+=("$unit")
        systemctl stop "$unit"
      fi
    done
  fi

  MIG_TMP="$(mktemp -d /tmp/opendash-mig.XXXXXX)"
  chown opendash:opendash "$MIG_TMP"
  chmod 0700 "$MIG_TMP"
  MIG_OK="true"
  idx=0
  for envf in "${SITE_ENVS[@]}"; do
    [[ -n "$envf" ]] || continue
    load_site_env "$envf"
    db_file="${ENV_DB_PATH:-${ENV_SITE_ROOT}/database/opendash.sqlite}"
    if [[ -f "$db_file" ]]; then
      idx=$((idx + 1))
      copy_db="${MIG_TMP}/copy-${idx}.sqlite"
      cp -p "$db_file" "$copy_db"
      [[ -f "${db_file}-wal" ]] && cp -p "${db_file}-wal" "${copy_db}-wal"
      [[ -f "${db_file}-shm" ]] && cp -p "${db_file}-shm" "${copy_db}-shm"
      chown opendash:opendash "${copy_db}"*
      if ! run_as_opendash_with_env "$envf" "$TARGET_DIR/opendash" check migration --db "$copy_db"; then
        MIG_OK="false"
        break
      fi
    fi
  done
  rm -rf "$MIG_TMP"

  if [[ "$MIG_OK" != "true" ]]; then
    echo "Copy-first migration preflight failed; restarting previous services without modifying live database." >&2
    for unit in "${ACTIVE_UNITS[@]}"; do
      systemctl start "$unit" || true
    done
    exit 1
  fi

  install_systemd_units
  ln -sfn "$TARGET_DIR" /usr/local/lib/opendash/current
  install -d -m 0755 /usr/local/bin
  ln -sfn /usr/local/lib/opendash/current/opendash /usr/local/bin/opendash

  if [[ ${#ACTIVE_UNITS[@]} -gt 0 ]]; then
    for unit in "${ACTIVE_UNITS[@]}"; do
      systemctl start "$unit"
    done
    for envf in "${SITE_ENVS[@]}"; do
      [[ -n "$envf" ]] || continue
      unit="$(unit_for_env_file "$envf")"
      if printf '%s\n' "${ACTIVE_UNITS[@]}" | grep -Fxq "$unit"; then
        load_site_env "$envf"
        /usr/local/lib/opendash/current/opendash healthcheck --port "${ENV_PORT:-18766}" --timeout-ms 10000
      fi
    done
  fi
else
  run_as_opendash_with_env "$ENV_FILE" "$TARGET_DIR/opendash" check config >/dev/null
  ln -sfn "$TARGET_DIR" /usr/local/lib/opendash/current
  install -d -m 0755 /usr/local/bin
  ln -sfn /usr/local/lib/opendash/current/opendash /usr/local/bin/opendash
  if [[ "$ENABLE_SERVICE" == "true" ]]; then
    install_systemd_units
    systemctl enable --now "$UNIT_NAME"
    systemctl restart "$UNIT_NAME"
    /usr/local/lib/opendash/current/opendash healthcheck --port "$ACTIVE_PORT" --timeout-ms 10000
  fi
fi

EFFECTIVE_PROXY="${PROXY_MODE}"
if [[ -z "$EFFECTIVE_PROXY" ]]; then
  if [[ -n "$DOMAIN" ]]; then
    EFFECTIVE_PROXY="caddy"
  else
    EFFECTIVE_PROXY="none"
  fi
fi

if [[ "$EFFECTIVE_PROXY" != "none" ]]; then
  [[ -n "$DOMAIN" ]] || { echo "--proxy ${EFFECTIVE_PROXY} requires --domain <host>." >&2; exit 2; }
  if [[ "$EFFECTIVE_PROXY" == "caddy" ]]; then
    configure_caddy "$SITE_KEY" "$DOMAIN" "$ACTIVE_PORT"
  else
    configure_nginx "$SITE_KEY" "$DOMAIN" "$ACTIVE_PORT"
  fi
fi

echo "Installed OpenDash $VERSION -> /usr/local/lib/opendash/current (site: $SITE_ROOT, port: $ACTIVE_PORT)"
