#!/usr/bin/env bash
# The sound gate (docs/sound/recordings.md, "Checks"), as check-art.sh is
# the art's. Two steps, each of which can fail the build on its own:
#
#   1. The engine reads the manifest: every name a cue or a layer on its
#      own bus, every file present and decoding (the title theme to the
#      sample), and a busy battle summed through the mixer stays under
#      full scale.
#   2. Every recording measures within bounds: no clipping, DC or silence,
#      lengths, clean starts and ends, true peak under its bus's ceiling,
#      loudness on its target and in its bus's window, loops seamless.
#      Needs python3 with numpy, scipy and soundfile; skipped, with a
#      note, without them.
#
# Run from anywhere. Exit status is non-zero on any violation.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== engine: the manifest loads, every file decodes, a battle does not clip =="
cargo test --quiet -p audio --lib recordings

echo
echo "== recordings: measured against their targets =="
py="${PYTHON:-}"
if [ -z "$py" ]; then
  for c in /usr/bin/python3.13 python3; do
    if command -v "$c" > /dev/null 2>&1; then py="$c"; break; fi
  done
fi
if [ -n "$py" ] && "$py" -c "import numpy, scipy, soundfile" > /dev/null 2>&1; then
  "$py" tools/sound/check.py
else
  echo "skipped: needs python3 with numpy, scipy and soundfile (pip install numpy scipy soundfile)"
fi
