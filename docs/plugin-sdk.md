# Plugin SDK

See `docs/adr/ADR-0003-plugin-runtime.md`.

A plugin file contains a JSON manifest (`name`, `version`, `capabilities`, `network_hosts`, `entry_points`) and a script. Capabilities are `read_entities`, `write_entities`, `generate_documents`, `filesystem`, and `network`.

The host API can read company-scoped records, stage writes through `app-commands`, emit logs, and list events. Direct filesystem, network, and process access stay closed unless granted.
