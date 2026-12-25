#!/usr/bin/env bash
# Install devbox-tui (short command `x`).
#
# By default downloads the latest prebuilt release binary from GitHub and
# verifies it against the release checksums.txt.
#
# Usage:
#   ./install.sh                         # latest release -> ~/.local/bin
#   ./install.sh /usr/local/bin          # custom directory
#   ./install.sh --version v0.2.0        # pin a release tag
#   ./install.sh --from-source           # build from the local checkout
#   INSTALL_DIR=/opt/bin ./install.sh
#   DEVBOX_ALIAS="" ./install.sh         # do not create the `x` symlink
#
# Remote install:
#   curl -fsSL https://raw.githubusercontent.com/jaspercliff/devbox-tui/main/install.sh | sh
set -euo pipefail

REPO="jaspercliff/devbox-tui"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" 2>/dev/null && pwd || true)"

FROM_SOURCE=0
VERSION="${VERSION:-}"
DEST_ARG=""

usage() {
  cat <<'EOF'
Install devbox-tui (short command `x`).

By default downloads the latest prebuilt release binary from GitHub and
verifies it against the release checksums.txt.

Usage:
  ./install.sh                         # latest release -> ~/.local/bin
  ./install.sh /usr/local/bin          # custom directory
  ./install.sh --version v0.2.0        # pin a release tag
  ./install.sh --from-source           # build from the local checkout
  INSTALL_DIR=/opt/bin ./install.sh
  DEVBOX_ALIAS="" ./install.sh         # do not create the `x` symlink

Remote install:
  curl -fsSL https://raw.githubusercontent.com/jaspercliff/devbox-tui/main/install.sh | sh
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
  --from-source)
    FROM_SOURCE=1
    shift
    ;;
  --version)
    [ "$#" -ge 2 ] || {
      echo "error: --version requires a value" >&2
      exit 2
    }
    VERSION="$2"
    shift 2
    ;;
  --version=*)
    VERSION="${1#*=}"
    shift
    ;;
  -h | --help)
    usage
    exit 0
    ;;
  --)
    shift
    while [ "$#" -gt 0 ]; do
      DEST_ARG="$1"
      shift
    done
    ;;
  -*)
    echo "error: unknown option: $1" >&2
    exit 2
    ;;
  *)
    if [ -z "$DEST_ARG" ]; then
      DEST_ARG="$1"
      shift
    else
      echo "error: unexpected argument: $1" >&2
      exit 2
    fi
    ;;
  esac
done

DEST="${DEST_ARG:-${INSTALL_DIR:-$HOME/.local/bin}}"
# Short command name; set DEVBOX_ALIAS="" to skip creating it.
ALIAS="${DEVBOX_ALIAS-x}"

install_alias() {
  local dest="$1" alias="$2"
  if [ -z "$alias" ]; then
    return
  fi
  local target="$dest/$alias"
  if { [ -e "$target" ] || [ -L "$target" ]; } &&
    ! { [ -L "$target" ] && [ "$(readlink "$target")" = "devbox-tui" ]; }; then
    local backup="$target.bak-$(date +%Y%m%d%H%M%S)"
    mv "$target" "$backup"
    echo "==> Existing $target moved to $backup"
  fi
  ln -sfn "devbox-tui" "$target"
  echo "==> Short command: $target -> devbox-tui"
}

print_path_note() {
  case ":$PATH:" in
  *":$1:"*) ;;
  *)
    echo
    echo "note: $1 is not in your PATH. Add this to your shell profile:"
    echo "  export PATH=\"$1:\$PATH\""
    ;;
  esac
}

install_from_source() {
  cd "$SCRIPT_DIR"
  if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found. Install Rust (1.85+): https://rustup.rs" >&2
    exit 1
  fi

  echo "==> Building release binary (this may take a minute)..."
  cargo build --release --locked

  local bin="target/release/devbox-tui"
  if [ ! -x "$bin" ]; then
    echo "error: build finished but $bin is missing" >&2
    exit 1
  fi

  mkdir -p "$DEST"
  install -m 0755 "$bin" "$DEST/devbox-tui"
  echo "==> Installed to $DEST/devbox-tui"
  install_alias "$DEST" "$ALIAS"
}

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os:$arch" in
  Darwin:arm64 | Darwin:aarch64)
    printf '%s\n' "aarch64-apple-darwin"
    ;;
  Darwin:x86_64 | Darwin:amd64)
    printf '%s\n' "x86_64-apple-darwin"
    ;;
  Linux:aarch64 | Linux:arm64)
    printf '%s\n' "aarch64-unknown-linux-musl"
    ;;
  Linux:x86_64 | Linux:amd64)
    printf '%s\n' "x86_64-unknown-linux-musl"
    ;;
  *)
    echo "error: unsupported platform $os/$arch; build from source with --from-source" >&2
    exit 1
    ;;
  esac
}

fetch() {
  local url="$1" out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 --connect-timeout 15 -o "$out" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$out" "$url"
  else
    echo "error: curl or wget is required to download the prebuilt binary" >&2
    exit 1
  fi
}

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 "$file" | awk '{print $NF}'
  else
    echo "error: no SHA-256 tool found (need sha256sum, shasum or openssl)" >&2
    exit 1
  fi
}

install_prebuilt() {
  local target base tmp asset expected actual
  target="$(detect_target)"
  asset="devbox-tui-${target}"
  if [ -n "$VERSION" ]; then
    local tag="$VERSION"
    case "$tag" in
    v*) ;;
    *) tag="v$tag" ;;
    esac
    base="https://github.com/${REPO}/releases/download/${tag}"
  else
    base="https://github.com/${REPO}/releases/latest/download"
  fi

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT

  echo "==> Downloading $asset..."
  if ! fetch "$base/$asset" "$tmp/devbox-tui"; then
    echo "error: failed to download $base/$asset" >&2
    echo "       Check that the release exists, or build locally with --from-source." >&2
    exit 1
  fi
  if ! fetch "$base/checksums.txt" "$tmp/checksums.txt"; then
    echo "error: failed to download checksums.txt from $base" >&2
    exit 1
  fi

  expected="$(awk -v f="$asset" '($2 == f || $2 == "*" f) {print $1; exit}' "$tmp/checksums.txt")"
  if [ -z "$expected" ]; then
    echo "error: no checksum entry for $asset" >&2
    exit 1
  fi
  actual="$(sha256_file "$tmp/devbox-tui")"
  expected="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
  actual="$(printf '%s' "$actual" | tr 'A-F' 'a-f')"
  if [ "$expected" != "$actual" ]; then
    echo "error: checksum mismatch for $asset (expected $expected, got $actual)" >&2
    exit 1
  fi
  chmod 0755 "$tmp/devbox-tui"

  mkdir -p "$DEST"
  install -m 0755 "$tmp/devbox-tui" "$DEST/devbox-tui"
  echo "==> Installed to $DEST/devbox-tui"
  install_alias "$DEST" "$ALIAS"
}

if [ "$FROM_SOURCE" -eq 1 ]; then
  install_from_source
else
  install_prebuilt
fi

print_path_note "$DEST"

if [ -n "$ALIAS" ]; then
  echo "Run '$ALIAS' (or 'devbox-tui --version') to get started."
else
  echo "Run 'devbox-tui --version' to get started."
fi
