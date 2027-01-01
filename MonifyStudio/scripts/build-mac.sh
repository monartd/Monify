#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
target_dir="${CARGO_TARGET_DIR:-target}"
cargo build --release --locked -p monify-studio
cache="$HOME/Library/Caches/MonifyStudioBuild"
mkdir -p "$cache"
stage=$(mktemp -d "$cache/artifact.XXXXXX")
app="$stage/Monify.app"
bundle="$app/Contents"
resources="$bundle/Resources"
mkdir -p "$bundle/MacOS" "$resources/Belgeler"
cp "$target_dir/release/monify-studio" "$bundle/MacOS/Monify"
cp assets/Monify.icns "$resources/"
cp assets/Info.plist "$bundle/"
cp -R README.md licenses LICENSE THIRD_PARTY_LICENSES "$resources/Belgeler/"
mkdir "$resources/Belgeler/docs"
cp docs/*.md docs/*.csv docs/*.tsv "$resources/Belgeler/docs/"
plutil -lint "$bundle/Info.plist"
xattr -cr "$app"
codesign --force --sign "${MONIFY_SIGN_IDENTITY:--}" --timestamp=none "$app"
codesign --verify --deep --strict "$app"
echo "$app"
