#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
clang -fobjc-arc -fblocks -mmacosx-version-min=12.0 -framework Cocoa -framework WebKit \
  src/mac.m scripts/sdk-smoke.m -o "$temp/sdk-check"
"$temp/sdk-check" "$@"
