#!/bin/sh
# Install the built binary, desktop entry, metadata and icons under a prefix.
# Used by the Arch PKGBUILD; also works by hand:
#   packaging/linux/install.sh target/release/quran "$HOME/.local"
# Usage: install.sh <binary> <prefix> [destdir]
set -eu
bin=$1
prefix=$2
dest=${3:-}
here=$(cd "$(dirname "$0")" && pwd)
icons="$here/../icons"
id=io.github.youssofashraf.quran

install -Dm755 "$bin" "$dest$prefix/bin/quran"
install -Dm644 "$here/$id.desktop" "$dest$prefix/share/applications/$id.desktop"
install -Dm644 "$here/$id.metainfo.xml" "$dest$prefix/share/metainfo/$id.metainfo.xml"
for s in 16 32 48 64 128 256 512; do
  install -Dm644 "$icons/quran-$s.png" "$dest$prefix/share/icons/hicolor/${s}x${s}/apps/$id.png"
done
