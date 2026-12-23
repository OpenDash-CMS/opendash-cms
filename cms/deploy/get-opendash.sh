#!/bin/sh
set -eu

# Portable 1-command installer for OpenDash CMS (published as `install.sh` on GitHub Releases).
# Verifies release-index.json + SHA256SUMS.txt fail-closed and dispatches either CLI or Linux VPS install.

REPO="OpenDash-CMS/opendash-cms"
VERSION=""
DRY_RUN="false"
CLI_ONLY="false"
BASE_URL="${OPENDASH_DOWNLOAD_BASE_URL:-}"
VPS_FLAGS=""
HAS_VPS_FLAG="false"

fail() {
  echo "Error: $*" >&2
  exit 1
}

quote_sh() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

append_vps_flag() {
  HAS_VPS_FLAG="true"
  VPS_FLAGS="${VPS_FLAGS} $(quote_sh "$1")"
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --repo) [ "$#" -ge 2 ] || fail "Missing value for --repo"; REPO="$2"; shift 2 ;;
    --version) [ "$#" -ge 2 ] || fail "Missing value for --version"; VERSION="$2"; shift 2 ;;
    --dry-run) DRY_RUN="true"; shift ;;
    --cli-only) CLI_ONLY="true"; shift ;;
    --site|--domain|--port|--external-db-dir|--proxy|--rollback)
      [ "$#" -ge 2 ] || fail "Missing value for $1"
      append_vps_flag "$1"
      append_vps_flag "$2"
      shift 2
      ;;
    --enable-service|--install-proxy|--upgrade|--confirm-backup|--yes)
      append_vps_flag "$1"
      shift
      ;;
    -h|--help)
      cat <<'EOF'
Usage: install.sh [OPTIONS]

General options:
  --repo <owner/repo>     GitHub repository (default: OpenDash-CMS/opendash-cms)
  --version <ver>         Release tag or semver (e.g. 0.1.2 or v0.1.2; default: latest)
  --cli-only              Install opendash binary to ~/.local/bin without system setup
  --dry-run               Print resolved download URL and commands without modifying system

Linux VPS options (forwarded to install-linux.sh):
  --site <slug>           Multi-site slug (^[a-z0-9][a-z0-9-]*$)
  --domain <host>         Domain name (auto-configures Caddy HTTPS by default)
  --port <u16>            Port override
  --external-db-dir <dir> Custom SQLite directory + systemd drop-in
  --proxy <caddy|nginx|none>
  --enable-service        Install, enable, start systemd unit & check health
  --install-proxy         Allow automatic Caddy/Nginx apt installation
  --upgrade               Upgrade existing installation (requires --confirm-backup when non-interactive)
  --confirm-backup        Acknowledge verified .odbackup.age backup before upgrade
  --rollback <ver>        Roll back binary version after DB compatibility check
  --yes                   Non-interactive proxy installation confirmation
EOF
      exit 0
      ;;
    *)
      fail "Unknown argument '$1'. Run with --help for usage."
      ;;
  esac
done

printf '%s\n' "$REPO" | grep -Eq '^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$' || \
  fail "Invalid --repo '$REPO' (expected owner/repo)."

if [ -n "$BASE_URL" ]; then
  case "$BASE_URL" in
    https://*|http://127.0.0.1*|http://localhost*|http://\[::1\]*) ;;
    *) fail "OPENDASH_DOWNLOAD_BASE_URL must use https:// (or loopback http://)." ;;
  esac
else
  BASE_URL="https://github.com/${REPO}/releases"
fi
BASE_URL="${BASE_URL%/}"

OS="$(uname -s)"
ARCH="$(uname -m)"
TARGET=""
case "${OS}:${ARCH}" in
  Linux:x86_64|Linux:amd64) TARGET="x86_64-unknown-linux-musl" ;;
  Linux:aarch64|Linux:arm64) TARGET="aarch64-unknown-linux-musl" ;;
  Darwin:x86_64) TARGET="x86_64-apple-darwin" ;;
  Darwin:arm64|Darwin:aarch64) TARGET="aarch64-apple-darwin" ;;
  MINGW*|MSYS*|CYGWIN*)
    fail "Windows detected. Run PowerShell installer instead: irm https://github.com/${REPO}/releases/latest/download/install.ps1 | iex"
    ;;
  *)
    fail "Unsupported platform: ${OS} ${ARCH}"
    ;;
esac

if [ "$OS" = "Darwin" ]; then
  if [ "$HAS_VPS_FLAG" = "true" ]; then
    fail "Linux VPS flags (--site/--domain/--enable-service/--proxy/--upgrade/--rollback) are only supported on Linux. Use --cli-only on macOS."
  fi
  CLI_ONLY="true"
fi

if [ -n "$VERSION" ]; then
  case "$VERSION" in
    v*) TAG="$VERSION" ;;
    *) TAG="v${VERSION}" ;;
  esac
  printf '%s\n' "$TAG" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || \
    fail "Invalid --version '$VERSION' (expected X.Y.Z or vX.Y.Z)."
fi

fetch() {
  url="$1"
  out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL -o "$out" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$out" "$url"
  else
    fail "Neither curl nor wget is available."
  fi
}

compute_sha256() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{ print tolower($1) }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{ print tolower($1) }'
  else
    fail "Neither sha256sum nor shasum is available to verify download integrity."
  fi
}

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

if [ -z "$VERSION" ]; then
  INDEX_URL="${BASE_URL}/latest/download/release-index.json"
  if [ "$DRY_RUN" = "true" ] && [ -z "${OPENDASH_DOWNLOAD_BASE_URL:-}" ]; then
    echo "[dry-run] Would resolve latest tag from ${INDEX_URL}"
    echo "[dry-run] Platform target: ${TARGET} (cli_only=${CLI_ONLY})"
    exit 0
  fi
  fetch "$INDEX_URL" "$TMP_DIR/release-index.json"
  TAG=$(tr -d '\r\n' < "$TMP_DIR/release-index.json" | sed -n 's/.*"tag"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')
  printf '%s\n' "$TAG" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || \
    fail "Failed to parse valid release tag from release-index.json."
fi

ARCHIVE="opendash-${TAG}-${TARGET}.tar.gz"
case "$ARCHIVE" in
  */*|*..*) fail "Unsafe archive name: $ARCHIVE" ;;
esac
ARCHIVE_URL="${BASE_URL}/download/${TAG}/${ARCHIVE}"
SUMS_URL="${BASE_URL}/download/${TAG}/SHA256SUMS.txt"

if [ "$DRY_RUN" = "true" ]; then
  echo "[dry-run] Tag     : ${TAG}"
  echo "[dry-run] Target  : ${TARGET}"
  echo "[dry-run] Archive : ${ARCHIVE_URL}"
  echo "[dry-run] Checksum: ${SUMS_URL}"
  if [ "$CLI_ONLY" = "true" ]; then
    echo "[dry-run] Would install binary to ${HOME}/.local/bin/opendash"
  else
    echo "[dry-run] Would run install-linux.sh --bundle-dir <extracted> --version ${TAG}${VPS_FLAGS}"
  fi
  exit 0
fi

fetch "$SUMS_URL" "$TMP_DIR/SHA256SUMS.txt"
fetch "$ARCHIVE_URL" "$TMP_DIR/$ARCHIVE"

EXPECTED_SHA=$(tr -d '\r' < "$TMP_DIR/SHA256SUMS.txt" | awk -v f="$ARCHIVE" '($2 == f || $2 == ("*" f)) && $1 ~ /^[0-9a-fA-F]{64}$/ { print tolower($1); exit }')
[ -n "$EXPECTED_SHA" ] || fail "Checksum entry for '${ARCHIVE}' not found in SHA256SUMS.txt."
ACTUAL_SHA=$(compute_sha256 "$TMP_DIR/$ARCHIVE")
[ "$ACTUAL_SHA" = "$EXPECTED_SHA" ] || fail "SHA-256 mismatch for '${ARCHIVE}' (expected ${EXPECTED_SHA}, got ${ACTUAL_SHA})."

EXTRACT_DIR="$TMP_DIR/extract"
mkdir -p "$EXTRACT_DIR"
tar -xzf "$TMP_DIR/$ARCHIVE" -C "$EXTRACT_DIR"

STEM="opendash-${TAG}-${TARGET}"
BUNDLE_DIR="$EXTRACT_DIR/$STEM"
[ -x "$BUNDLE_DIR/opendash" ] || fail "Extracted bundle missing executable '$STEM/opendash'."

if [ "$CLI_ONLY" = "true" ] || { [ "$OS" = "Linux" ] && [ "$HAS_VPS_FLAG" != "true" ] && [ "$(id -u)" -ne 0 ] && ! command -v sudo >/dev/null 2>&1; }; then
  BIN_DIR="${HOME}/.local/bin"
  mkdir -p "$BIN_DIR"
  if [ -f "$BUNDLE_DIR/SOURCE.md" ]; then
    docdir="$HOME/.local/share/doc/opendash/$TAG"
    mkdir -p "$docdir"
    for doc in LICENSE NOTICE THIRD_PARTY_NOTICES.txt SOURCE.md; do cp "$BUNDLE_DIR/$doc" "$docdir/$doc"; done
    echo "Source and licenses: $docdir/SOURCE.md"
  fi
  cp "$BUNDLE_DIR/opendash" "$BIN_DIR/opendash.tmp.$$"
  chmod 0755 "$BIN_DIR/opendash.tmp.$$"
  mv -f "$BIN_DIR/opendash.tmp.$$" "$BIN_DIR/opendash"
  echo "Installed OpenDash ${TAG} CLI to ${BIN_DIR}/opendash"
  case ":${PATH}:" in
    *":${BIN_DIR}:"*) ;;
    *) echo "Add '${BIN_DIR}' to your PATH to run 'opendash' from anywhere." ;;
  esac
  echo "Next: opendash init ./my-site && opendash serve --site ./my-site --open"
  exit 0
fi

INSTALLER="$BUNDLE_DIR/deploy/install-linux.sh"
[ -f "$INSTALLER" ] || fail "Linux bundle missing deploy/install-linux.sh."

# shellcheck disable=SC2086
set -- "$INSTALLER" --bundle-dir "$BUNDLE_DIR" --version "$TAG"
if [ -n "$VPS_FLAGS" ]; then
  eval "set -- \"\$@\" $VPS_FLAGS"
fi

if [ "$(id -u)" -eq 0 ]; then
  exec bash "$@"
else
  command -v sudo >/dev/null 2>&1 || fail "Root privileges or sudo required for Linux VPS installation (or pass --cli-only)."
  exec sudo bash "$@"
fi
