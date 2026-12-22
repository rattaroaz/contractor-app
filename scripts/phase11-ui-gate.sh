#!/usr/bin/env bash
# Phase 11 UI gate. Screenshots and probes stay outside git.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
BIN="${BIN:-$ROOT/target/debug/ca-desktop}"
OUT="${OUT:-${TMPDIR:-/tmp}/contractor-app-phase-11}"
mkdir -p "$OUT/screens" "$OUT/probes"
export DISPLAY="${DISPLAY:-:12}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"

if [[ ! -x "$BIN" ]]; then
  cargo build -p ca-desktop --locked
fi

capture() {
  local name="$1"
  local screen="$2"
  local theme="$3"
  local size="$4"
  local extra="${5:-}"
  local w="${size%x*}"
  local h="${size#*x}"
  local data
  data="$(mktemp -d)"
  local measure="$OUT/probes/${name}.json"
  rm -f "$measure"
  # shellcheck disable=SC2086
  "$BIN" --data-dir "$data" --automation --complete-wizard --screen "$screen" --theme "$theme" \
    --width "$w" --height "$h" --measure "$measure" --hold-ms 1800 $extra \
    >"$OUT/${name}.log" 2>&1 &
  local pid=$!
  local wid=""
  for _ in $(seq 1 60); do
    wid="$(xdotool search --name '^Contractor App$' | head -1 || true)"
    if [[ -n "$wid" && -f "$measure" ]]; then
      break
    fi
    sleep 0.1
  done
  if [[ -z "$wid" ]]; then
    echo "failed to capture $name" >&2
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    exit 1
  fi
  if command -v import >/dev/null; then
    import -window "$wid" "$OUT/screens/${name}.png"
  else
    ffmpeg -y -f x11grab -video_size "${w}x${h}" -i "${DISPLAY}.0" -frames:v 1 "$OUT/screens/${name}.png" >/dev/null 2>&1 || true
  fi
  wait "$pid" || true
}

SCREENS=(
  integrations
  integration-mapping
  integration-queue
  integration-conflicts
  inbox-all
  settings
  security
  updates
  licenses
)

for run in 1 2 3; do
  for size in 1024x768 1280x800 1400x900; do
    capture "run${run}-${size}-integrations-light" integrations light "$size"
  done
done

for size in 1024x768 1280x800 1400x900; do
  for theme in light dark; do
    for screen in "${SCREENS[@]}"; do
      capture "${size}-${screen}-${theme}" "$screen" "$theme" "$size"
    done
    capture "${size}-settings-${theme}-focus" settings "$theme" "$size" "--exercise-keys"
  done
done

python3 - "$OUT" <<'PY'
import json, pathlib, sys
out = pathlib.Path(sys.argv[1])
for size in ["1024x768", "1280x800", "1400x900"]:
    snaps = [json.loads((out / "probes" / f"run{r}-{size}-integrations-light.json").read_text()) for r in (1, 2, 3)]
    for key in ("fit_scale", "overflow_count"):
        vals = [s[key] for s in snaps]
        if vals[0] != vals[1] or vals[1] != vals[2]:
            raise SystemExit(f"non-deterministic {size} {key}: {vals}")
    if snaps[0]["fit_scale"] != 1:
        raise SystemExit(f"{size} fit_scale {snaps[0]['fit_scale']}")
    if snaps[0]["overflow_count"] != 0:
        raise SystemExit(f"{size} overflow {snaps[0]['overflow_count']}")
for path in sorted((out / "probes").glob("*.json")):
    snap = json.loads(path.read_text())
    if snap.get("fit_scale") != 1:
        raise SystemExit(f"{path.name} fit_scale {snap.get('fit_scale')}")
    if snap.get("overflow_count") != 0:
        raise SystemExit(f"{path.name} overflow {snap.get('overflow_count')}")
    if not snap.get("widgets"):
        raise SystemExit(f"{path.name} empty widgets")
print("phase-11 ui gate: pass")
PY
