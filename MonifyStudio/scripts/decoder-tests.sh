#!/bin/bash
# Local diagnostics only, with a generated test tone. No program material.
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTIFY_RAM_DIR="$(mktemp -d)"
trap 'rm -rf "$RUSTIFY_RAM_DIR"' EXIT
ff="${FFMPEG:-ffmpeg}"
make_fixture() {
  "$ff" -hide_banner -loglevel error -f lavfi -i "sine=frequency=211:duration=$1:sample_rate=44100" -ac 2 -c:a "$2" -f "$3" "$RUSTIFY_RAM_DIR/$4"
}
make_fixture 5 pcm_s16le wav local.wav
make_fixture 5 flac flac local.flac
make_fixture 5 libvorbis ogg local.ogg
make_fixture 5 libmp3lame mp3 local.mp3
make_fixture 5 aac mp4 local.m4a
make_fixture 5 aac adts local.aac
make_fixture 240 flac flac normal.ogg
make_fixture 420 flac flac large.ogg
make_fixture 240 libvorbis ogg vorbis.ogg
python3 - <<'PY'
import os,pathlib
root=pathlib.Path(os.environ['RUSTIFY_RAM_DIR'])
# One empty metadata page before the stream.
(root/'prefixed.ogg').write_bytes(b'OggS'+bytes(23)+(root/'vorbis.ogg').read_bytes())
PY
cargo test --release --locked -p rustify-audio --lib -- --ignored --nocapture
