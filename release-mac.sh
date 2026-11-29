#!/usr/bin/env bash
# Build dvd.layer on a Mac (universal: Apple Silicon + Intel) and make the zip
# to send around: VST3, CLAP, install-mac.command and INSTALL.txt.
#   ./release-mac.sh            build + zip into ~/Downloads
#   ./release-mac.sh --install  also install into your own plugin folders
set -euo pipefail
cd "$(dirname "$0")"
V=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
NAME="dvd.layer-$V-macos"
cargo xtask bundle-universal dvd_layer --release
for b in target/bundled/dvd.layer.vst3 target/bundled/dvd.layer.clap; do
  xattr -dr com.apple.quarantine "$b" 2>/dev/null || true
  codesign --force --deep -s - "$b"
done
PKG="$(mktemp -d)"
mkdir -p "$PKG/$NAME"
cp -R target/bundled/dvd.layer.vst3 target/bundled/dvd.layer.clap installer/install-mac.command installer/INSTALL.txt README.md LICENSE "$PKG/$NAME/"
chmod +x "$PKG/$NAME/install-mac.command"
rm -f "$HOME/Downloads/$NAME.zip"
(cd "$PKG" && ditto -c -k --sequesterRsrc --keepParent "$NAME" "$HOME/Downloads/$NAME.zip")
rm -rf "$PKG"
echo "zip: $HOME/Downloads/$NAME.zip"
if [ "${1:-}" = "--install" ]; then
  bash installer/install-mac.command < /dev/null || true
fi
