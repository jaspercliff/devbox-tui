#!/usr/bin/env bash
# Build devbox-tui in release mode and install the binary.
#
# Usage:
#   ./install.sh                    # install to ~/.local/bin
#   ./install.sh /usr/local/bin     # install to a custom directory
#   INSTALL_DIR=/opt/bin ./install.sh
set -euo pipefail

cd "$(dirname "$0")"

DEST="${1:-${INSTALL_DIR:-$HOME/.local/bin}}"
# Short command name; set DEVBOX_ALIAS="" to skip creating it.
ALIAS="${DEVBOX_ALIAS-x}"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found. Install Rust (1.85+): https://rustup.rs" >&2
  exit 1
fi

echo "==> Building release binary (this may take a minute)..."
cargo build --release --locked

BIN="target/release/devbox-tui"
if [ ! -x "$BIN" ]; then
  echo "error: build finished but $BIN is missing" >&2
  exit 1
fi

mkdir -p "$DEST"
install -m 0755 "$BIN" "$DEST/devbox-tui"

echo "==> Installed to $DEST/devbox-tui"

if [ -n "$ALIAS" ]; then
  TARGET="$DEST/$ALIAS"
  if { [ -e "$TARGET" ] || [ -L "$TARGET" ]; } \
    && ! { [ -L "$TARGET" ] && [ "$(readlink "$TARGET")" = "devbox-tui" ]; }; then
    BACKUP="$TARGET.bak-$(date +%Y%m%d%H%M%S)"
    mv "$TARGET" "$BACKUP"
    echo "==> Existing $TARGET moved to $BACKUP"
  fi
  ln -sfn "devbox-tui" "$TARGET"
  echo "==> Short command: $TARGET -> devbox-tui"
fi

case ":$PATH:" in
  *":$DEST:"*) ;;
  *)
    echo
    echo "note: $DEST is not in your PATH. Add this to your shell profile:"
    echo "  export PATH=\"$DEST:\$PATH\""
    ;;
esac

if [ -n "$ALIAS" ]; then
  echo "Run '$ALIAS' (or 'devbox-tui') to start."
else
  echo "Run 'devbox-tui' to start."
fi
