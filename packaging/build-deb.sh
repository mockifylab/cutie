#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 zickrian
# Builds dist/cutie_<version>_amd64.deb for Debian 13 (Trixie) / Cutefish OS, from this tree.
#
# What goes in: cutied and cutie-ui always; cutie-shelf when the GTK 4 development files are
# installed, cutie-whisper when cmake, clang, libclang and glslc are. Both are optional at run time —
# the notch works without the file shelf window and without offline speech — so a build machine that
# lacks them still produces a useful package rather than failing.
#
# What does not go in: the notch itself. It is drawn by a panel built into cutefish-compositor, so it
# ships with the desktop, not here (shell-panel/ holds its sources and where they go). Nothing breaks
# when a session lacks that build: cutie-ui then reports "the Cutie panel is not running".
#
# Usage: packaging/build-deb.sh [--no-shelf] [--no-whisper] [--arch amd64]
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
# Debian's names, not the kernel's: a package built here is amd64, arm64, not x86_64 or aarch64.
ARCH="$(dpkg --print-architecture)"
SHELF=1
WHISPER=1

while [ $# -gt 0 ]; do
    case "$1" in
        --no-shelf) SHELF=0 ;;
        --no-whisper) WHISPER=0 ;;
        --arch) shift; ARCH="${1:?--arch wants an architecture}" ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
done

for tool in cargo dpkg-deb dpkg-shlibdeps install strip; do
    command -v "$tool" >/dev/null || { echo "needs $tool (apt install dpkg-dev cargo)" >&2; exit 1; }
done

# Built here rather than fetched, so the .deb matches the tree it came from.
PROGRAMS=(cutied cutie-ui)
cargo build --release -p cutie-daemon -p cutie-ui
if [ "$SHELF" = 1 ] && pkg-config --exists gtk4; then
    cargo build --release -p cutie-shelf && PROGRAMS+=(cutie-shelf)
else
    echo "skip cutie-shelf: libgtk-4-dev not installed" >&2
fi
if [ "$WHISPER" = 1 ] && command -v cmake >/dev/null && command -v glslc >/dev/null; then
    cargo build --release -p cutie-whisper && PROGRAMS+=(cutie-whisper)
else
    echo "skip cutie-whisper: cmake / glslc not installed" >&2
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ROOT="$WORK/root"
umask 022

bin() { install -Dm755 "target/release/$1" "$ROOT/usr/bin/$1"; strip -s "$ROOT/usr/bin/$1"; }
for program in "${PROGRAMS[@]}"; do bin "$program"; done

# A user unit and a D-Bus activation file, both pointing at /usr/bin and the system's README.
# The service file keeps its own name: dbus-daemon looks the file up by the name it activates.
unit() {
    sed -e 's|@BINDIR@|/usr/bin|' -e 's|file://%h/.local/share/doc/cutie|file:///usr/share/doc/cutie|' \
        "data/$1" > "$WORK/$1"
    install -Dm644 "$WORK/$1" "$2/$1"
}
unit cutied.service "$ROOT/usr/lib/systemd/user"
unit org.cutefish.Cutie.service "$ROOT/usr/share/dbus-1/services"
unit org.cutefish.Cutie.ShelfWindow.service "$ROOT/usr/share/dbus-1/services"

install -Dm644 data/cutie-settings.desktop "$ROOT/usr/share/applications/cutie-settings.desktop"
install -Dm644 data/cutie.desktop "$ROOT/etc/xdg/autostart/cutie.desktop"
[ -f packaging/windows/cutie.svg ] &&
    install -Dm644 packaging/windows/cutie.svg "$ROOT/usr/share/icons/hicolor/scalable/apps/cutie.svg"
install -Dm644 -t "$ROOT/usr/share/fonts/truetype/cutie" data/fonts/InterVariable.ttf data/fonts/Inter-LICENSE.txt
install -Dm644 -t "$ROOT/usr/share/doc/cutie" README.md docs/dbus-api.md docs/product-spec.md
install -Dm644 LICENSE "$ROOT/usr/share/doc/cutie/LICENSE"

cat > "$ROOT/usr/share/doc/cutie/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Cutie
Source: https://github.com/mockifylab/cutie

Files: *
Copyright: 2026 zickrian and Cutie contributors
License: GPL-3.0-or-later
 Cutie is a fork of Isle, by zickrian (https://github.com/zickrian/isle), rebranded
 and ported to Cutefish OS. Isle's author remains the copyright holder of the code
 he wrote, which this package carries with his headers intact; the fork adds the
 Cutefish port, its shell panel and its packaging.
 On Debian systems, the full text of GPL-3.0-or-later is in /usr/share/common-licenses/GPL-3.

Files: usr/share/fonts/truetype/cutie/*
Copyright: The Inter Project Authors
License: OFL-1.1
 The full text is in /usr/share/fonts/truetype/cutie/Inter-LICENSE.txt.
EOF

# The libraries the programs link, as package names with versions.
mkdir -p "$WORK/shlibs/debian"
printf 'Source: cutie\n\nPackage: cutie\nArchitecture: %s\n' "$ARCH" > "$WORK/shlibs/debian/control"
mapfile -t LINKED < <(printf '%s\n' "${PROGRAMS[@]/#/$ROOT/usr/bin/}")
DEPENDS="$(cd "$WORK/shlibs" && dpkg-shlibdeps -O --warnings=0 "${LINKED[@]}" |
    sed -n 's/^shlibs:Depends=//p')"

mkdir -p "$ROOT/DEBIAN"
cat > "$ROOT/DEBIAN/control" <<EOF
Package: cutie
Version: $VERSION
Architecture: $ARCH
Maintainer: Cutie contributors <mockifylab@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$ROOT" | cut -f1)
Depends: $DEPENDS, dbus-user-session | default-dbus-session-bus, cutefish-compositor
Section: utils
Priority: optional
Homepage: https://github.com/mockifylab/cutie
Description: A notch-style island for the Cutefish desktop
 Cutie turns the middle of the Cutefish top bar into a notch: music with synced
 lyrics, notifications and calls, a focus timer, reminders and a calendar, clipboard
 history, a file shelf with phone sharing, app usage, device batteries, system
 monitor cards, charging and system alerts, and an optional voice assistant.
 .
 cutied is the background service, reached over D-Bus as org.cutefish.Cutie; cutie-ui
 asks the notch to show, open or switch tab. The notch itself is drawn by a panel
 built into cutefish-compositor, so that part comes with the desktop.
 .
 No daemon start is needed: D-Bus and the session's autostart entry bring it up.
EOF

mkdir -p dist
rm -f "dist/cutie_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group -Zxz --build "$ROOT" "dist/cutie_${VERSION}_${ARCH}.deb" >/dev/null
echo "dist/cutie_${VERSION}_${ARCH}.deb"
