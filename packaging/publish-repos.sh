#!/usr/bin/env bash
# Merge the freshly built .deb/.rpm packages into static APT and DNF
# repositories under <pages-dir>.
#
# APT layout:  apt/pool/... + apt/dists/stable/main/binary-{amd64,arm64}/
# DNF layout:  rpm/{x86_64,aarch64}/
#
# Set GPG_PRIVATE_KEY to an ASCII-armored private key to sign APT metadata,
# RPM packages and DNF repomd.xml. The public key is exported to
# apt/key.gpg and apt/key.asc. Without a key the repositories are unsigned.
#
# Usage: packaging/publish-repos.sh <dist-dir> <pages-dir>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <dist-dir> <pages-dir>" >&2
  exit 2
fi

DIST="$1"
PAGES="$2"
APT="$PAGES/apt"
RPM="$PAGES/rpm"
POOL_REL="pool/main/d/devbox-tui"

for cmd in dpkg-scanpackages createrepo_c gpg; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "error: required tool '$cmd' not found" >&2
    exit 1
  fi
done

shopt -s nullglob
debs=("$DIST"/devbox-tui_*.deb)
rpms=("$DIST"/devbox-tui-*.rpm)
if [ "${#debs[@]}" -eq 0 ]; then
  echo "error: no .deb files found in $DIST" >&2
  exit 1
fi
if [ "${#rpms[@]}" -eq 0 ]; then
  echo "error: no .rpm files found in $DIST" >&2
  exit 1
fi

mkdir -p "$APT/$POOL_REL" \
  "$APT/dists/stable/main/binary-amd64" \
  "$APT/dists/stable/main/binary-arm64" \
  "$RPM/x86_64" "$RPM/aarch64"

cp "${debs[@]}" "$APT/$POOL_REL/"
for arch in x86_64 aarch64; do
  arch_rpms=()
  for file in "${rpms[@]}"; do
    case "$file" in
    *".${arch}.rpm") arch_rpms+=("$file") ;;
    esac
  done
  if [ "${#arch_rpms[@]}" -eq 0 ]; then
    echo "error: no .${arch}.rpm found in $DIST" >&2
    exit 1
  fi
  cp "${arch_rpms[@]}" "$RPM/$arch/"
done

GPG_DIR=""
cleanup() {
  if [ -n "$GPG_DIR" ]; then
    rm -rf "$GPG_DIR"
  fi
}
trap cleanup EXIT

KEY_ID=""
if [ -n "${GPG_PRIVATE_KEY:-}" ]; then
  GPG_DIR="$(mktemp -d)"
  chmod 700 "$GPG_DIR"
  export GNUPGHOME="$GPG_DIR"
  printf '%s' "$GPG_PRIVATE_KEY" | gpg --batch --import >/dev/null 2>&1
  KEY_ID="$(gpg --batch --with-colons --list-secret-keys |
    awk -F: '/^sec:/ {print $5; exit}')"
  if [ -z "$KEY_ID" ]; then
    echo "error: could not import GPG_PRIVATE_KEY" >&2
    exit 1
  fi
  echo "using GPG key $KEY_ID"
else
  echo "::warning::GPG_PRIVATE_KEY is not set; publishing unsigned repositories"
fi

# Sign RPM packages if a key is available.
if [ -n "$KEY_ID" ]; then
  if command -v rpmsign >/dev/null 2>&1; then
    for arch in x86_64 aarch64; do
      for file in "$RPM/$arch"/*.rpm; do
        rpmsign --addsign \
          --define "_gpg_name $KEY_ID" \
          --define "_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback" \
          "$file" >/dev/null
      done
    done
  else
    echo "::warning::rpmsign not found; RPM packages remain unsigned" >&2
  fi
fi

# APT Packages indexes (keep all published versions in the pool).
for arch in amd64 arm64; do
  (
    cd "$APT"
    dpkg-scanpackages --multiversion --arch "$arch" "$POOL_REL" /dev/null \
      >"dists/stable/main/binary-$arch/Packages"
  )
  gzip -9 -n -c "$APT/dists/stable/main/binary-$arch/Packages" \
    >"$APT/dists/stable/main/binary-$arch/Packages.gz"
done

# APT Release file listing checksums for all generated indexes.
(
  cd "$APT"
  {
    echo "Origin: devbox-tui"
    echo "Label: devbox-tui"
    echo "Suite: stable"
    echo "Codename: stable"
    echo "Architectures: amd64 arm64"
    echo "Components: main"
    echo "Description: devbox-tui APT repository"
    echo "Date: $(LC_ALL=C date -Ru)"
    echo "SHA256:"
    find dists/stable/main -type f \( -name Packages -o -name Packages.gz \) |
      LC_ALL=C sort |
      while IFS= read -r file; do
        printf ' %s %s %s\n' \
          "$(sha256sum "$file" | cut -d' ' -f1)" \
          "$(stat -c%s "$file")" \
          "$file"
      done
  } >dists/stable/Release

  if [ -n "$KEY_ID" ]; then
    gpg --batch --yes --pinentry-mode loopback --digest-algo SHA256 \
      --local-user "$KEY_ID" --clearsign \
      --output dists/stable/InRelease dists/stable/Release
    gpg --batch --yes --pinentry-mode loopback --digest-algo SHA256 \
      --local-user "$KEY_ID" --armor --detach-sign \
      --output dists/stable/Release.gpg dists/stable/Release
    gpg --batch --yes --export "$KEY_ID" >key.gpg
    gpg --batch --yes --armor --export "$KEY_ID" >key.asc
  fi
)

# DNF repository metadata.
for arch in x86_64 aarch64; do
  dir="$RPM/$arch"
  createrepo_c --quiet "$dir"
  if [ -n "$KEY_ID" ]; then
    gpg --batch --yes --pinentry-mode loopback --digest-algo SHA256 \
      --local-user "$KEY_ID" --armor --detach-sign \
      --output "$dir/repodata/repomd.xml.asc" "$dir/repodata/repomd.xml"
  fi
done

echo "published packages to $PAGES"
