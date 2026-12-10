#!/usr/bin/env bash
# Builds the Linux packages from a release binary:
#   tstrio_<v>_amd64.deb        Debian / Ubuntu
#   tstrio-<v>-1.x86_64.rpm     Fedora (signed when RPM_SIGN_KEYID is set)
#   tstrio-<v>-linux-x86_64.tar.gz
#   tstrio-<v>-x86_64.AppImage  any Linux, nothing to install
# The Arch package is built by packaging/arch/build.sh inside an Arch container.
#
# Usage: packaging/build-linux.sh [path/to/tstrio] [out-dir]
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
native="$(cd "$here/.." && pwd)"
bin="${1:-$native/target/release/tstrio}"
out="${2:-$native/release}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$native/Cargo.toml" | head -1)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
stage="$work/stage"

# ---- staged install tree (shared by every package) ----
install -Dm755 "$bin" "$stage/usr/bin/tstrio"
install -Dm644 "$here/linux/tstrio.desktop" "$stage/usr/share/applications/tstrio.desktop"
install -Dm644 "$here/linux/io.github.techytj.tstrio.metainfo.xml" "$stage/usr/share/metainfo/io.github.techytj.tstrio.metainfo.xml"
for s in 16 32 48 64 128 256 512; do
  install -Dm644 "$native/assets/icons/${s}x${s}.png" "$stage/usr/share/icons/hicolor/${s}x${s}/apps/tstrio.png"
done
install -Dm644 "$native/assets/icons/tstrio.svg" "$stage/usr/share/icons/hicolor/scalable/apps/tstrio.svg"
install -Dm644 "$native/LICENSE" "$stage/usr/share/doc/tstrio/LICENSE"
install -Dm644 "$native/THIRD_PARTY.md" "$stage/usr/share/doc/tstrio/THIRD_PARTY.md"
install -Dm644 "$native/assets/fonts/OFL.txt" "$stage/usr/share/doc/tstrio/ReadexPro-OFL.txt"

# ---- .deb ----
deb="$work/deb"
cp -a "$stage" "$deb"
size="$(du -sk "$deb" | cut -f1)"
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: tstrio
Version: $version
Section: games
Priority: optional
Architecture: amd64
Installed-Size: $size
Depends: libc6 (>= 2.35), libgcc-s1, libasound2t64 | libasound2, libgl1, libx11-6, libxi6, libxkbcommon0
Replaces: aurora-solitaire
Conflicts: aurora-solitaire
Provides: aurora-solitaire
Recommends: libegl1, libwayland-client0, libwayland-egl1
Maintainer: techytj <31286782+techytj@users.noreply.github.com>
Homepage: https://github.com/techytj/T-S-Solitaire-Trio
Description: Klondike, Pyramid and TriPeaks solitaire
 Three classic solitaire games with daily challenges, achievements,
 three difficulty levels, original card art and synthesised sound.
 Native app written in Rust.
EOF
cat > "$deb/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
EOF
chmod 755 "$deb/DEBIAN/postinst"
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/tstrio_${version}_amd64.deb"

# ---- .rpm ----
rpmbuild -bb "$here/rpm/tstrio.spec" \
  --define "_topdir $work/rpmbuild" \
  --define "app_version $version" \
  --define "stage_dir $stage"
rpm="$(find "$work/rpmbuild/RPMS" -name '*.rpm' | head -1)"
if [ -n "${RPM_SIGN_KEYID:-}" ]; then
  rpmsign --addsign --define "_gpg_name $RPM_SIGN_KEYID" "$rpm"
fi
cp "$rpm" "$out/"

# ---- portable tarball (also the input for the Arch package) ----
tar -C "$stage" -czf "$out/tstrio-${version}-linux-x86_64.tar.gz" usr

# ---- AppImage (appimagetool runs extracted, so FUSE isn't needed to build it) ----
app="$work/AppDir"
cp -a "$stage" "$app"
cp "$here/linux/tstrio.desktop" "$app/tstrio.desktop"
cp "$native/assets/icons/256x256.png" "$app/tstrio.png"
ln -sf tstrio.png "$app/.DirIcon"
printf '#!/bin/sh\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/usr/bin/tstrio" "$@"\n' > "$app/AppRun"
chmod +x "$app/AppRun"
tool="$work/appimagetool"
curl -sSfL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x "$tool"
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$tool" --no-appstream "$app" "$out/tstrio-${version}-x86_64.AppImage" >/dev/null

ls -la "$out"
