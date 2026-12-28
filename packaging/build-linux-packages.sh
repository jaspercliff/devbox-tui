#!/usr/bin/env bash
# Build .deb (amd64/arm64) and .rpm (x86_64/aarch64) packages from the
# prebuilt Linux glibc binaries in <dist-dir>.
#
# Usage: packaging/build-linux-packages.sh <version> <dist-dir>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <version> <dist-dir>" >&2
  exit 2
fi

VERSION="${1#v}"
# Debian/RPM versions cannot contain a hyphen in this position; use `~` for
# pre-release tags such as v1.0.0-rc1 -> 1.0.0~rc1.
VERSION="${VERSION//-/\~}"
DIST="$2"
MAINTAINER="jaspercliff <jaspercliff@users.noreply.github.com>"
HOMEPAGE="https://github.com/jaspercliff/xdeck"

for cmd in dpkg-deb rpmbuild; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "error: required tool '$cmd' not found" >&2
    exit 1
  fi
done

X86_BIN="$DIST/xdeck-x86_64-unknown-linux-gnu"
ARM_BIN="$DIST/xdeck-aarch64-unknown-linux-gnu"
for bin in "$X86_BIN" "$ARM_BIN"; do
  if [ ! -f "$bin" ]; then
    echo "error: missing prebuilt binary $bin" >&2
    exit 1
  fi
done

build_deb() {
  local deb_arch="$1" bin="$2"
  local work
  work="$(mktemp -d)"
  mkdir -p "$work/pkg/DEBIAN" "$work/pkg/usr/bin"
  install -m 0755 "$bin" "$work/pkg/usr/bin/xdeck"
  ln -s xdeck "$work/pkg/usr/bin/x"

  local installed_size
  installed_size="$(du -sk "$work/pkg/usr/bin/xdeck" | cut -f1)"

  cat >"$work/pkg/DEBIAN/control" <<EOF
Package: xdeck
Version: $VERSION
Section: utils
Priority: optional
Architecture: $deb_arch
Installed-Size: $installed_size
Depends: libc6 (>= 2.35)
Recommends: git
Maintainer: $MAINTAINER
Homepage: $HOMEPAGE
Description: All-in-one developer TUI (Docker, HTTP, Git, Todo, Utils)
 xdeck is a terminal workspace with Todo, Docker, HTTP, Git and
 utility modules in a single Neovim-style interface.
EOF

  local out="$DIST/xdeck_${VERSION}_${deb_arch}.deb"
  dpkg-deb --build --root-owner-group "$work/pkg" "$out" >/dev/null
  rm -rf "$work"
  echo "built $out"
}

build_rpm() {
  local rpm_arch="$1" bin="$2"
  local work stamp rpm_file
  work="$(mktemp -d)"
  mkdir -p "$work"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
  cp "$bin" "$work/SOURCES/xdeck"
  stamp="$(LC_ALL=C date '+%a %b %d %Y')"

  cat >"$work/SPECS/xdeck.spec" <<EOF
Name: xdeck
Version: $VERSION
Release: 1
Summary: All-in-one developer TUI (Docker, HTTP, Git, Todo, Utils)
License: MIT
URL: $HOMEPAGE
Source0: xdeck

%description
xdeck is a terminal workspace with Todo, Docker, HTTP, Git and
utility modules in a single Neovim-style interface.

%install
mkdir -p %{buildroot}/usr/bin
install -m 0755 %{SOURCE0} %{buildroot}/usr/bin/xdeck
ln -sf xdeck %{buildroot}/usr/bin/x

%files
/usr/bin/xdeck
/usr/bin/x

%changelog
* $stamp $MAINTAINER - $VERSION-1
- Release $VERSION
EOF

  rpmbuild --define "_topdir $work" --target "$rpm_arch" -bb \
    "$work/SPECS/xdeck.spec" >/dev/null
  rpm_file="$(find "$work/RPMS" -type f -name '*.rpm' | head -n1)"
  if [ -z "$rpm_file" ]; then
    echo "error: rpmbuild produced no .rpm for $rpm_arch" >&2
    exit 1
  fi
  local out="$DIST/xdeck-${VERSION}-1.${rpm_arch}.rpm"
  cp "$rpm_file" "$out"
  rm -rf "$work"
  echo "built $out"
}

build_deb amd64 "$X86_BIN"
build_deb arm64 "$ARM_BIN"
build_rpm x86_64 "$X86_BIN"
build_rpm aarch64 "$ARM_BIN"
