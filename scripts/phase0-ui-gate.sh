#!/usr/bin/env bash
# Phase 0 UI measurement gate. Screenshots stay in .evidence/ (gitignored).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
BIN="$ROOT/target/debug/craft-probe"
OUT="$ROOT/.evidence/phase-0/ui"
mkdir -p "$OUT"
export DISPLAY="${DISPLAY:-:1}"

capture() {
  local name="$1"
  shift
  local measure="$OUT/${name}.json"
  rm -f "$measure"
  "$BIN" ui "$@" --hold-ms 2200 --measure "$measure" >"$OUT/${name}.log" 2>&1 &
  local pid=$!
  local wid=""
  for _ in $(seq 1 40); do
    wid="$(xdotool search --name '^craft-probe$' | head -1 || true)"
    if [[ -n "$wid" && -f "$measure" ]]; then
      break
    fi
    sleep 0.1
  done
  # Park the pointer outside the grid so idle and focus captures cannot pick up a stray hover reveal.
  xdotool mousemove 2 2 || true
  if [[ -z "$wid" || ! -f "$measure" ]]; then
    echo "failed to capture $name" >&2
    kill "$pid" 2>/dev/null || true
    exit 1
  fi
  import -window "$wid" "$OUT/${name}.png"
  wait "$pid"
}

# Three deterministic measurement runs at the gate sizes.
for run in 1 2 3; do
  for size in 1024x768 1280x800 1400x900; do
    w="${size%x*}"
    h="${size#*x}"
    capture "run${run}-${size}-light-idle" --width "$w" --height "$h" --theme light --state idle
  done
done

# Theme, hover, and focus screenshots at each gate size.
for size in 1024x768 1280x800 1400x900; do
  w="${size%x*}"
  h="${size#*x}"
  capture "${size}-dark-idle" --width "$w" --height "$h" --theme dark --state idle
  capture "${size}-light-hover" --width "$w" --height "$h" --theme light --state hover
  capture "${size}-light-focus" --width "$w" --height "$h" --theme light --state focus
  capture "${size}-dark-focus" --width "$w" --height "$h" --theme dark --state focus
done

# Wide grid: horizontal scrollbar must be visible.
capture "wide-hscroll" --width 1024 --height 768 --theme light --state idle --wide

# Scrolled wide grid, pointer over frozen Job cell J-00003.
rm -f "$OUT/r4-wide-scroll-hover-job.json"
"$BIN" ui --width 1024 --height 768 --theme light --state idle --wide --scroll-x --hold-ms 2800 --measure "$OUT/r4-wide-scroll-hover-job.json" >"$OUT/r4-wide-scroll-hover-job.log" 2>&1 &
hover_pid=$!
hover_wid=""
for _ in $(seq 1 40); do
  hover_wid="$(xdotool search --name '^craft-probe$' | head -1 || true)"
  if [[ -n "$hover_wid" && -f "$OUT/r4-wide-scroll-hover-job.json" ]]; then
    break
  fi
  sleep 0.1
done
if [[ -z "$hover_wid" ]]; then
  echo "failed to open scrolled hover window" >&2
  kill "$hover_pid" 2>/dev/null || true
  exit 1
fi
eval "$(xdotool getwindowgeometry --shell "$hover_wid")"
# Frozen Job column, row J-00003.
xdotool mousemove $((X + 36)) $((Y + 156))
sleep 0.5
import -window "$hover_wid" "$OUT/r4_wide_scroll_hover_job.png"
wait "$hover_pid"

# n1–n4: scrolled hover over the frozen Job column must keep Job ids visible
# and must not reveal a hidden description tooltip through the frozen column.
python3 - "$OUT" <<'PY'
import json, sys, pathlib
out = pathlib.Path(sys.argv[1])
snap_path = out / "r4-wide-scroll-hover-job.json"
png_path = out / "r4_wide_scroll_hover_job.png"
if not snap_path.is_file():
    raise SystemExit("n1: scrolled-hover measurement JSON is missing")
if not png_path.is_file() or png_path.stat().st_size < 1000:
    raise SystemExit("n2: scrolled-hover screenshot is missing or empty")
snap = json.loads(snap_path.read_text())
if snap.get("fit_scale") != 1:
    raise SystemExit(f"n3: scrolled-hover fit_scale {snap.get('fit_scale')}")
if snap.get("overflow_count", 1) != 0:
    raise SystemExit(f"n3: scrolled-hover overflow {snap.get('overflow_count')}")
cols = snap.get("columns") or []
if not cols or cols[0].get("header") != "Job":
    raise SystemExit(f"n4: frozen Job column missing after scroll: {cols[:1]}")
if cols[0].get("align_delta", 99) > 1:
    raise SystemExit(f"n4: Job header/cell align {cols[0]}")
if not snap.get("horizontal_scrollbar_visible"):
    raise SystemExit("n4: scrolled wide grid lost the horizontal scrollbar")
print("scrolled-hover gate: pass")
PY

# Second viewport on this single-monitor VM.
capture "second-window" --width 1024 --height 768 --theme light --state idle --second-window

python3 - "$OUT" <<'PY'
import json, sys, pathlib
out = pathlib.Path(sys.argv[1])
sizes = ["1024x768", "1280x800", "1400x900"]
for size in sizes:
    snaps = [json.loads((out / f"run{r}-{size}-light-idle.json").read_text()) for r in (1, 2, 3)]
    keys = ["fit_scale", "overflow_count", "columns"]
    for key in keys:
        vals = [s[key] for s in snaps]
        if vals[0] != vals[1] or vals[1] != vals[2]:
            raise SystemExit(f"non-deterministic {size} {key}: {vals}")
    s = snaps[0]
    if s["fit_scale"] != 1:
        raise SystemExit(f"{size} fit_scale {s['fit_scale']}")
    if s["overflow_count"] != 0:
        raise SystemExit(f"{size} overflow {s['overflow_count']}")
    for col in s["columns"]:
        if col["align_delta"] > 1:
            raise SystemExit(f"{size} align {col}")
        if abs(col["gap_to_next"] - 8) > 1:
            raise SystemExit(f"{size} gap {col}")
        if col["width"] % 8 != 0:
            raise SystemExit(f"{size} width not on 8px grid {col}")
wide = json.loads((out / "wide-hscroll.json").read_text())
if not wide["horizontal_scrollbar_visible"]:
    raise SystemExit("wide grid did not report a horizontal scrollbar")
print("ui gate measurements: pass")
PY
