#!/usr/bin/env bash
# Builds the Arch package inside an archlinux container (makepkg refuses to run as root).
# Usage (as root in the container): packaging/arch/build.sh <dir with the linux tarball>
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dist="$(cd "$1" && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)"

pacman -Sy --noconfirm --needed base-devel >/dev/null
id builder >/dev/null 2>&1 || useradd -m builder
work="$(mktemp -d)"
sed "s/^pkgver=.*/pkgver=$version/" "$here/PKGBUILD" > "$work/PKGBUILD"
cp "$dist/aurora-solitaire-${version}-linux-x86_64.tar.gz" "$work/"
chown -R builder "$work"
su builder -c "cd '$work' && PKGEXT=.pkg.tar.zst makepkg --nodeps --noconfirm"
cp "$work"/aurora-solitaire-"$version"-*.pkg.tar.zst "$dist/"
ls -la "$dist"
