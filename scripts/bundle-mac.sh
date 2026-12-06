#!/usr/bin/env bash
# Assembles "Brenden's Empires.app": the release game binary, its sprite
# sets and a manifest, so the game runs from a double-click on a Mac that
# has no toolchain; then a "Brenden's Empires" folder holding the app and the
# player's
# READ ME FIRST.txt, zipped. The Mac build workflow attaches that zip to
# its run and the Playtest build workflow publishes it as a release; it
# also works from a checkout on a Mac.
#
#   scripts/bundle-mac.sh [OUT_DIR]      # default: target/bundle
#
# The bundle is ad-hoc signed where `codesign` exists — Apple Silicon will
# not run an unsigned binary at all — but not notarised, so the first launch
# of a downloaded copy goes through Gatekeeper (README, "Testing a build on
# a Mac"). `ditto` makes the zip because it keeps the bundle's permissions,
# which `zip` in an Actions runner has not always done. On a machine without
# those tools (Linux, for the dry run) the layout is still assembled, which
# is what the tests need.
set -euo pipefail
cd "$(dirname "$0")/.."

out="${1:-target/bundle}"
# The name the player sees (docs/07 D27). The binary, the crate and the data
# folder keep the code name `new-empire`.
name="Brenden's Empires"
app="$out/$name.app"
version="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
build="${GITHUB_RUN_NUMBER:-0}"

echo "== building the game in release =="
cargo build --release -p new-empire

echo "== laying out $app =="
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/assets"
cp target/release/new-empire "$app/Contents/MacOS/new-empire"
cp -R assets/sprites "$app/Contents/Resources/assets/sprites"
# The ground's grain (view::detail), found beside the sprites.
cp -R assets/terrain "$app/Contents/Resources/assets/terrain"
# The new look's colour sets and ground (view::sheets::look_dir), found
# beside the sprites; without them the game falls back to the old art.
cp -R assets/look "$app/Contents/Resources/assets/look"
# The UI font is in the binary; its licence travels with it.
mkdir -p "$app/Contents/Resources/assets/ui"
cp assets/ui/OFL.txt assets/ui/README "$app/Contents/Resources/assets/ui/"
# The campaigns (save::campaigns), found beside the sprites too.
if [ -d assets/campaigns ]; then
  cp -R assets/campaigns "$app/Contents/Resources/assets/campaigns"
fi
# The icon (tools/render/icon.py renders it), named in Info.plist.
cp packaging/macos/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
# The recordings (audio::recordings: the manifest and the files it names),
# found beside the sprites; a cue without one plays its placeholder, which
# is in the binary.
if [ -d assets/sounds ]; then
  cp -R assets/sounds "$app/Contents/Resources/assets/sounds"
fi
sed -e "s/@VERSION@/$version/" -e "s/@BUILD@/$build/" \
  packaging/macos/Info.plist > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"

# The game looks for its art beside the binary and in Contents/Resources
# (view::sheets::candidates), so a set that did not copy is a silent
# fallback to placeholders. Check it copied.
test -f "$app/Contents/Resources/assets/sprites/villager/"*.ron
test -f "$app/Contents/Resources/assets/terrain/detail.png"
test -f "$app/Contents/Resources/assets/look/villager/villager.ron"
test -f "$app/Contents/Resources/assets/look/terrain/grass.png"
test -f "$app/Contents/Resources/assets/ui/OFL.txt"
if [ -d assets/campaigns ]; then
  test -n "$(ls "$app/Contents/Resources/assets/campaigns/"*/campaign.ron)"
fi
if [ -d assets/sounds ]; then
  test -f "$app/Contents/Resources/assets/sounds/sounds.ron"
  test -f "$app/Contents/Resources/assets/sounds/click/click_0.ogg"
  test -f "$app/Contents/Resources/assets/sounds/stem-title/stem-title_0.ogg"
fi
test -f "$app/Contents/Resources/AppIcon.icns"

if command -v plutil >/dev/null 2>&1; then
  plutil -lint "$app/Contents/Info.plist"
fi
if command -v codesign >/dev/null 2>&1; then
  echo "== ad-hoc signing =="
  codesign --force --deep --sign - "$app"
  codesign --verify --deep --strict "$app"
fi
# What the player unzips: a folder with the app and the note that says how
# to open it and what to send back. `ditto` copies the signed bundle whole;
# `cp -R` is the Linux stand-in for the dry run.
echo "== staging the folder the player unzips =="
stage="$out/$name"
rm -rf "$stage"
mkdir -p "$stage"
if command -v ditto >/dev/null 2>&1; then
  ditto "$app" "$stage/$name.app"
else
  cp -R "$app" "$stage/$name.app"
fi
cp "packaging/macos/READ ME FIRST.txt" "$stage/READ ME FIRST.txt"
test -f "$stage/READ ME FIRST.txt"
test -f "$stage/$name.app/Contents/MacOS/new-empire"

if command -v ditto >/dev/null 2>&1; then
  echo "== zipping =="
  rm -f "$out/$name.zip"
  ditto -c -k --keepParent "$stage" "$out/$name.zip"
fi

echo "bundled: $app (version $version, build $build); the player's folder is $stage"
