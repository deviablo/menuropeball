#!/bin/bash
# Builds dist/*.deb and dist/*.rpm. Needs cargo, libgtk-4-dev, libadwaita-1-dev, dpkg-deb and rpmbuild.
# Build on the oldest system the packages should run on: they need at least its C library.
set -euo pipefail
cd "$(dirname "$0")/.."
ID=io.github.deviablo.mymenuropeball
NAME=my-menuropeball
URL=https://github.com/deviablo/mymenuropeball
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
MACHINE=$(uname -m); case $MACHINE in x86_64) ARCH=amd64;; aarch64) ARCH=arm64;; *) echo "unknown machine $MACHINE"; exit 1;; esac
umask 022
cargo build --release --locked
OUT=$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')/release
rm -rf dist; mkdir dist
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
ROOT=$WORK/root

install -Dm755 -t "$ROOT/usr/bin" "$OUT/$NAME" "$OUT/$NAME-settings"
install -Dm644 -t "$ROOT/usr/share/applications" data/$ID.desktop data/$ID-settings.desktop
install -Dm644 -t "$ROOT/usr/share/metainfo" data/$ID.metainfo.xml
install -Dm644 -t "$ROOT/usr/share/icons/hicolor/scalable/apps" data/$ID.svg
install -Dm644 -t "$ROOT/usr/share/man/man1" data/$NAME.1 data/$NAME-settings.1
gzip -9n "$ROOT"/usr/share/man/man1/*.1

# ---- .rpm
mkdir -p "$WORK/rpm"
cat > "$WORK/$NAME.spec" <<SPEC
Name: $NAME
Version: $VERSION
Release: 1
Summary: A ball on a rope for your desktop
License: MIT
URL: $URL
Requires: (gtk4 >= 4.14 or libgtk-4-1 >= 4.14)
Requires: (libadwaita >= 1.5 or libadwaita-1-0 >= 1.5)
%description
A ball on a rope hangs over your desktop. Drag it, swing it, throw it or cut
it off. Nine toys from table tennis ball to car tyre, each with its own size
and physics. Needs a Wayland desktop with layer shell, so not GNOME.
%install
cp -a $ROOT/. %{buildroot}
install -Dm644 $PWD/LICENSE %{buildroot}/usr/share/licenses/$NAME/LICENSE
%files
/usr/bin/$NAME
/usr/bin/$NAME-settings
/usr/share/applications/$ID.desktop
/usr/share/applications/$ID-settings.desktop
/usr/share/metainfo/$ID.metainfo.xml
/usr/share/icons/hicolor/scalable/apps/$ID.svg
/usr/share/man/man1/*.1.gz
%license /usr/share/licenses/$NAME/LICENSE
SPEC
rpmbuild -bb --quiet --target "$MACHINE" --define "_topdir $WORK/rpm" --define "_rpmdir $PWD/dist" --define "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" --define "_build_id_links none" --define "debug_package %{nil}" "$WORK/$NAME.spec"

# ---- .deb
DOC=$ROOT/usr/share/doc/$NAME
mkdir -p "$DOC" "$ROOT/DEBIAN"
{ printf 'Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: My Menuropeball\nSource: %s\n\nFiles: *\nCopyright: 2026 Deviablo\nLicense: Expat\n' "$URL"; tail -n +5 LICENSE | sed 's/^$/./; s/^/ /'; } > "$DOC/copyright"
printf '%s (%s) stable; urgency=medium\n\n  * See %s/releases\n\n -- Deviablo <noreply@github.com>  %s\n' "$NAME" "$VERSION" "$URL" "$(date -R -d 2026-12-29)" | gzip -9n > "$DOC/changelog.gz"
GLIBC=$(objdump -T "$OUT/$NAME" "$OUT/$NAME-settings" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -1)
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: $NAME
Version: $VERSION
Architecture: $ARCH
Maintainer: Deviablo <noreply@github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$ROOT" | cut -f1)
Depends: libc6 (>= $GLIBC), libgcc-s1, libgtk-4-1 (>= 4.14), libadwaita-1-0 (>= 1.5)
Section: games
Priority: optional
Homepage: $URL
Description: Ball on a rope for your desktop
 A ball on a rope hangs over your desktop. Drag it, swing it, throw it or cut
 it off. Nine toys from table tennis ball to car tyre, each with its own size
 and physics. Needs a Wayland desktop with layer shell, so not GNOME.
CONTROL
(cd "$ROOT" && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
dpkg-deb --root-owner-group -Zxz --build "$ROOT" "dist/${NAME}_${VERSION}_$ARCH.deb" >/dev/null
ls -l dist
