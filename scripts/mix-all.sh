#!/usr/bin/env bash
# Render every factory scene through the lab's --mix (ADR-0008) into one
# folder, for before/after comparisons of the compositor:
#   scripts/mix-all.sh tmp/mix-before
#   (change things, rebuild the lab)
#   scripts/mix-all.sh tmp/mix-after
#   target/release/audioviz-lab.exe --compare tmp/mix-before tmp/mix-after
# Extra arguments go to the lab (default: a 120 BPM groove, 6 s, 960x540).
set -euo pipefail
out=${1:?usage: mix-all.sh <out dir> [lab args]}
shift
args=("$@")
[ ${#args[@]} -eq 0 ] && args=(--groove 120 --at 6 --size 960x540)
cd "$(dirname "$0")/.."
lab=target/release/audioviz-lab.exe
[ -x "$lab" ] || lab=target/release/audioviz-lab
for f in assets/scenes/*.json; do
    name=$(basename "$f" .json)
    "$lab" --mix "$name" --out "$out" "${args[@]}" | head -1
done
