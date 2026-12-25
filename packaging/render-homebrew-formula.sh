#!/usr/bin/env bash
# Render the Homebrew formula for a release to stdout.
#
# Usage: packaging/render-homebrew-formula.sh <version> <checksums.txt>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <version> <checksums.txt>" >&2
  exit 2
fi

VERSION="${1#v}"
SUMS="$2"

sha_for() {
  local file="$1" hash
  hash="$(awk -v f="$file" '($2 == f || $2 == "*" f) {print $1; exit}' "$SUMS")"
  if [ -z "$hash" ]; then
    echo "error: missing checksum for $file in $SUMS" >&2
    return 1
  fi
  printf '%s\n' "$hash"
}

sha_arm64_macos="$(sha_for devbox-tui-aarch64-apple-darwin.tar.gz)" || exit 1
sha_x86_64_macos="$(sha_for devbox-tui-x86_64-apple-darwin.tar.gz)" || exit 1
sha_arm64_linux="$(sha_for devbox-tui-aarch64-unknown-linux-musl.tar.gz)" || exit 1
sha_x86_64_linux="$(sha_for devbox-tui-x86_64-unknown-linux-musl.tar.gz)" || exit 1

BASE_URL="https://github.com/jaspercliff/devbox-tui/releases/download/v${VERSION}"

cat <<EOF
class DevboxTui < Formula
  desc "All-in-one developer TUI: Docker, HTTP, Git, and Utilities"
  homepage "https://github.com/jaspercliff/devbox-tui"
  version "$VERSION"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "$BASE_URL/devbox-tui-aarch64-apple-darwin.tar.gz"
      sha256 "$sha_arm64_macos"
    else
      url "$BASE_URL/devbox-tui-x86_64-apple-darwin.tar.gz"
      sha256 "$sha_x86_64_macos"
    end
  end

  on_linux do
    if Hardware::CPU.arm? && Hardware::CPU.is_64_bit?
      url "$BASE_URL/devbox-tui-aarch64-unknown-linux-musl.tar.gz"
      sha256 "$sha_arm64_linux"
    elsif Hardware::CPU.intel?
      url "$BASE_URL/devbox-tui-x86_64-unknown-linux-musl.tar.gz"
      sha256 "$sha_x86_64_linux"
    end
  end

  def install
    bin.install "devbox-tui"
    bin.install_symlink "devbox-tui" => "x"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/devbox-tui --version")
  end
end
EOF
