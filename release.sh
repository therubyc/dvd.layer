#!/usr/bin/env bash
# Build dvd.layer for Windows (VST3 + CLAP) and put the zips where David gets them.
#   ./release.sh            build, package, copy to the project folder
#   ./release.sh --next     also build "dvd.layer next" (own name and IDs, installs next to dvd.layer)
#   ./release.sh --shots    also take fresh screenshots (needs the Xorg dummy, see README)
# The version comes from Cargo.toml.
set -euo pipefail
cd "$(dirname "$0")"

OUT="${DVD_OUT:-/mnt/project-files/dvd-layer}"
V=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
NAME="dvd.layer-$V"
PKG="$(mktemp -d)"
echo "== dvd.layer $V"

echo "== Windows bundle (VST3 + CLAP)"
rm -rf target/bundled
cargo xtask bundle dvd_layer --release --target x86_64-pc-windows-gnu > "$PKG/build.log" 2>&1 || { tail -40 "$PKG/build.log"; exit 1; }
for f in target/bundled/dvd.layer.clap target/bundled/dvd.layer.vst3/Contents/x86_64-win/dvd.layer.vst3; do
  file "$f" | grep -q "PE32+" || { echo "not a Windows DLL: $f"; exit 1; }
done

if [[ " $* " == *" --next "* ]]; then
echo "== Windows bundle, parallel build (dvd.layer next: own name and IDs)"
NX="$PKG/$NAME-next-windows"
mkdir -p "$NX"
cp -r target/bundled/dvd.layer.vst3 "$PKG/keep.vst3"; cp target/bundled/dvd.layer.clap "$PKG/keep.clap"
rm -rf target/bundled
cargo xtask bundle dvd_layer --release --features next --target x86_64-pc-windows-gnu >> "$PKG/build.log" 2>&1 || { tail -40 "$PKG/build.log"; exit 1; }
mkdir -p "$NX/dvd.layer-next.vst3/Contents/x86_64-win"
cp target/bundled/dvd.layer.vst3/Contents/x86_64-win/dvd.layer.vst3 "$NX/dvd.layer-next.vst3/Contents/x86_64-win/dvd.layer-next.vst3"
cp target/bundled/dvd.layer.clap "$NX/dvd.layer-next.clap"
sed 's/set "NAME=dvd.layer"/set "NAME=dvd.layer-next"/' installer/install-windows.bat > "$NX/install-windows.bat"
cp README.md LICENSE installer/INSTALL.txt "$NX/"
rm -rf target/bundled; mkdir -p target/bundled
mv "$PKG/keep.vst3" target/bundled/dvd.layer.vst3; mv "$PKG/keep.clap" target/bundled/dvd.layer.clap
(cd "$PKG" && zip -qr "$NAME-next-windows.zip" "$NAME-next-windows")
fi

echo "== package"
mkdir -p "$PKG/$NAME-windows" "$PKG/src/dvd-layer-source"
cp -r target/bundled/dvd.layer.vst3 target/bundled/dvd.layer.clap README.md LICENSE installer/install-windows.bat installer/INSTALL.txt "$PKG/$NAME-windows/"
[ -f assets/FONTS.txt ] && cp assets/FONTS.txt "$PKG/$NAME-windows/"
(cd "$PKG" && zip -qr "$NAME-windows.zip" "$NAME-windows")
cp -r src examples xtask assets installer .cargo Cargo.toml Cargo.lock bundler.toml README.md LICENSE release.sh release-mac.sh "$PKG/src/dvd-layer-source/"
[ -f .gitignore ] && cp .gitignore "$PKG/src/dvd-layer-source/"
(cd "$PKG/src" && zip -qr "../$NAME-source.zip" dvd-layer-source)

if [[ " $* " == *" --shots "* ]]; then
  echo "== screenshots"
  S="${DVD_SCRATCH:?set DVD_SCRATCH to the folder with nihp/ and xorg.conf}"
  cargo build --release --features standalone,demo --bin dvd_layer_standalone --target-dir target-shot \
    --config "patch.'https://github.com/robbert-vdh/nih-plug.git'.nih_plug.path='$S/nihp'" \
    --config "patch.'https://github.com/robbert-vdh/nih-plug.git'.nih_plug_egui.path='$S/nihp/nih_plug_egui'" >> "$PKG/build.log" 2>&1
  pgrep Xorg > /dev/null || { setsid Xorg :5 -config "$S/xorg.conf" -logfile "$S/xorg.log" -noreset > /dev/null 2>&1 < /dev/null & sleep 2; }
  mkdir -p "$OUT/$V-preview"
  for m in "glass_echo,close,sel0" "glass_echo,side,inter" "full_wreck,side,inter" "glass_echo,close,sel0,mpos"; do
    f=$(echo "$m" | tr ',' '-')
    DISPLAY=:5 DVD_SHOT=$m timeout 10 target-shot/release/dvd_layer_standalone --backend dummy > /dev/null 2>&1 &
    APP=$!
    sleep 7
    DISPLAY=:5 import -window root -crop 1280x820+0+0 "$OUT/$V-preview/$f.png"
    wait $APP || true
  done
  cp "$OUT/$V-preview/glass_echo-close-sel0.png" "$OUT/dvd-layer-screenshot.png"
fi

echo "== copy to $OUT"
mkdir -p "$OUT"
cp "$PKG/$NAME-windows.zip" "$PKG/$NAME-source.zip" "$OUT/"
[ -f "$PKG/$NAME-next-windows.zip" ] && cp "$PKG/$NAME-next-windows.zip" "$OUT/"
ls -la "$OUT/$NAME-windows.zip" "$OUT/$NAME-source.zip"
rm -rf "$PKG"
echo "== done: $NAME"
