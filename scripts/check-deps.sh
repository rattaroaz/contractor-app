#!/usr/bin/env bash
# W-01: forbidden crate dependencies.
# W-02 / W-03: desktop UI modules must not write storage directly.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

python3 - "$ROOT" <<'PY'
import json, subprocess, sys, os, re

root = sys.argv[1]
def metadata():
    cmd = ["cargo", "metadata", "--format-version", "1", "--locked", "--offline"]
    try:
        return json.loads(subprocess.check_output(cmd, cwd=root, stderr=subprocess.DEVNULL))
    except subprocess.CalledProcessError:
        subprocess.check_call(["cargo", "fetch", "--locked"], cwd=root)
        return json.loads(subprocess.check_output(cmd, cwd=root))

meta = metadata()
lock = open(os.path.join(root, "Cargo.lock"), encoding="utf-8").read()
if "storytold/egui" in lock or "github.com/storytold/egui" in lock:
    print("check-deps failed:")
    print(" - Cargo.lock contains a storytold/egui source")
    sys.exit(1)

packages = {p["id"]: p for p in meta["packages"]}
# Direct dependency names per workspace package.
ws_ids = set(meta["workspace_members"])
resolve = {n["id"]: n for n in meta["resolve"]["nodes"]}

def pkg_name(pid):
    return packages[pid]["name"]

def direct_deps(pid):
    node = resolve.get(pid)
    if not node:
        return []
    names = []
    for dep in node["deps"]:
        kinds = dep.get("dep_kinds") or [{"kind": None}]
        if all(k.get("kind") == "dev" for k in kinds):
            continue
        names.append(pkg_name(dep["pkg"]))
    return names

# Map workspace package name -> direct deps
ws = {}
for pid in ws_ids:
    ws[pkg_name(pid)] = set(direct_deps(pid))

errors = []

UI_CRATES = {
    "egui", "eframe", "egui-winit", "egui-wgpu", "egui_glow", "egui_extras",
    "craft-ui", "craft-ui-shell", "craft-table", "craft-theme",
}
CRAFT_ALLOWED = {
    "ca-ui-adapters", "ca-doc-engine", "ca-files", "ca-agent-mcp", "craft-probe",
}
STORAGE_IMPL = {"ca-storage-sqlite", "ca-storage-pg", "rusqlite", "sqlx"}

for name, deps in ws.items():
    craft_deps = {d for d in deps if d.startswith("craft-")}
    if craft_deps and name not in CRAFT_ALLOWED:
        errors.append(f"W-01: {name} depends on craft crates {sorted(craft_deps)}; only ui-adapters, doc-engine, files, agent-mcp (and the spike) may")
    if name == "ca-doc-engine":
        ui_hit = deps & UI_CRATES
        # doc-engine must stay headless: no egui / craft UI crates
        if ui_hit:
            errors.append(f"W-01: ca-doc-engine depends on UI crates {sorted(ui_hit)}")
    if name == "ca-core-domain":
        forbidden = deps & (STORAGE_IMPL | UI_CRATES | {"ca-storage-core", "ca-storage-sqlite"})
        if forbidden:
            errors.append(f"W-01: ca-core-domain has forbidden deps {sorted(forbidden)}")
    if name == "ca-app-commands":
        if deps & UI_CRATES:
            errors.append(f"W-01/W-02: ca-app-commands depends on UI/MCP transport crates {sorted(deps & UI_CRATES)}")
        # Phase 0 has only the SQLite backend. app-commands is the write choke point and
        # may call storage-sqlite UnitOfWork. UI, MCP, server, and plugins may not.
        if "rusqlite" in deps:
            errors.append("W-02: ca-app-commands must not depend on rusqlite directly")
    if name == "ca-agent-mcp":
        if deps & {"egui", "eframe", "egui_extras", "craft-ui", "craft-ui-shell"}:
            errors.append("W-01: ca-agent-mcp must not depend on egui/UI crates")
    if name == "ca-agent-mcp":
        if "ca-storage-sqlite" in deps or "rusqlite" in deps:
            errors.append("W-02: ca-agent-mcp must not depend on storage-sqlite; dispatch through app-commands")
    if name == "ca-desktop" and "rusqlite" in deps:
        errors.append("W-02: desktop UI must not depend on rusqlite")
    if name == "ca-storage-core":
        if "rusqlite" in deps or deps & UI_CRATES:
            errors.append(f"W-01: ca-storage-core has forbidden deps {sorted(deps & (UI_CRATES | {'rusqlite'}))}")
    if name == "ca-storage-sqlite":
        if deps & UI_CRATES or any(d.startswith("craft-") for d in deps):
            errors.append("W-01: ca-storage-sqlite must not depend on UI or craft crates")
    if name == "ca-storage-pg":
        if deps & UI_CRATES or "rusqlite" in deps or any(d.startswith("craft-") for d in deps):
            errors.append("W-01: ca-storage-pg must not depend on UI, rusqlite, or craft crates")
    if name == "ca-security":
        if deps & UI_CRATES or "rusqlite" in deps or "sqlx" in deps:
            errors.append("W-01: ca-security must not depend on UI or storage engines")
    if name == "ca-server":
        if deps & UI_CRATES:
            errors.append("W-01: server-app depends on egui/UI crates")

# server-app is not created in Phase 0; if it appears, it must not pull egui.
if "ca-server" in ws and (ws["ca-server"] & UI_CRATES):
    errors.append("W-01: server-app depends on egui/UI crates")

# W-02: desktop-app may depend on storage-sqlite as composition root, but UI modules may not write.
# Enforced by the W-03 grep below.

if errors:
    print("check-deps failed:")
    for e in errors:
        print(" -", e)
    sys.exit(1)
print("W-01 dependency rules: pass")
PY

# W-03: desktop UI modules must not call repository writes, UnitOfWork write helpers, or raw SQL writes.
UI_DIR="$ROOT/apps/desktop-app/src/ui"
if [[ -d "$UI_DIR" ]]; then
  if grep -RInE --include='*.rs' \
      'UnitOfWork|insert_company|update_company|soft_delete|repository|\.execute\(|INSERT |UPDATE |DELETE ' \
      "$UI_DIR"; then
    echo "W-03: desktop UI module contains a direct storage write"
    exit 1
  fi
fi

# Also fail if any desktop UI file is planted with the marker used by P0-T25.
if [[ -d "$UI_DIR" ]] && grep -RIn --include='*.rs' 'PLANTED_DIRECT_WRITE' "$UI_DIR"; then
  echo "W-03: planted direct write found in desktop UI"
  exit 1
fi

echo "W-03 desktop UI write lint: pass"
echo "check-deps: pass"
