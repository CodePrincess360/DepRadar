#!/usr/bin/env bash
# install.sh — download a prebuilt depradar release archive, verify its
# SHA-256 checksum, and install the binary.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/DepRadarOrg/DepRadar/main/scripts/install.sh | bash
#
# Environment overrides:
#   DEPRADAR_VERSION   release tag to install (default: latest)
#   DEPRADAR_INSTALL_DIR  where to place the binary (default: $HOME/.local/bin)
#   DEPRADAR_BASE_URL  base URL for release assets (default: GitHub releases)
set -euo pipefail

REPO="DepRadarOrg/DepRadar"
VERSION="${DEPRADAR_VERSION:-latest}"
INSTALL_DIR="${DEPRADAR_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
  echo "install.sh: $*" >&2
  exit 1
}

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
    Linux)
      case "$arch" in
        x86_64 | amd64) echo "x86_64-unknown-linux-gnu" ;;
        *) fail "unsupported Linux architecture: $arch" ;;
      esac
      ;;
    Darwin)
      case "$arch" in
        arm64 | aarch64) echo "aarch64-apple-darwin" ;;
        *) fail "unsupported macOS architecture: $arch" ;;
      esac
      ;;
    *) fail "unsupported operating system: $os" ;;
  esac
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    fail "neither sha256sum nor shasum is available"
  fi
}

TARGET="$(detect_target)"
ARCHIVE="depradar-${TARGET}.tar.gz"

if [ -n "${DEPRADAR_BASE_URL:-}" ]; then
  BASE_URL="${DEPRADAR_BASE_URL%/}"
elif [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading ${ARCHIVE} from ${BASE_URL} ..."
curl -fsSL -o "${TMP_DIR}/${ARCHIVE}" "${BASE_URL}/${ARCHIVE}"
curl -fsSL -o "${TMP_DIR}/${ARCHIVE}.sha256" "${BASE_URL}/${ARCHIVE}.sha256"

EXPECTED="$(awk '{print $1}' "${TMP_DIR}/${ARCHIVE}.sha256")"
ACTUAL="$(sha256_of "${TMP_DIR}/${ARCHIVE}")"

if [ -z "$EXPECTED" ] || [ "$EXPECTED" != "$ACTUAL" ]; then
  fail "SHA-256 mismatch for ${ARCHIVE} (expected ${EXPECTED:-<empty>}, got ${ACTUAL})"
fi
echo "SHA-256 verified."

tar -C "$TMP_DIR" -xzf "${TMP_DIR}/${ARCHIVE}"

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP_DIR}/depradar" "${INSTALL_DIR}/depradar"

echo "Installed depradar to ${INSTALL_DIR}/depradar"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Add ${INSTALL_DIR} to your PATH to run depradar." ;;
esac
