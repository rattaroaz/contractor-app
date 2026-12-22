# Trade pack format

A trade pack is a JSON bundle. Packs are data only unless they reference a signed plugin.

## Manifest

| Field | Meaning |
|---|---|
| `id` | Stable pack id (`painting`, `gc`, `remodel`, `mep`, `roofing`) |
| `name` | Display name |
| `version` | Pack semver |
| `min_app_version` | Minimum app version |
| `dependencies` | Other pack ids |

## Contents

- `entities` and `fields`
- `workflows` with states and transitions
- `formulas` with sample inputs and expected outputs
- `documents`
- optional `cost_codes`, `folder_templates`, `terminology`, `agent_guidance`

Painting & Finishing is the reference pack. Install validates the manifest, can dry-run a diff, and applies in one command transaction. Upgrade is additive and refuses to overwrite user-modified objects without confirmation. Uninstall archives objects that still have records and removes unused objects after confirmation.
