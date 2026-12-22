# Admin guide

## Server install

SQLite: run `ca-server` as the `ca-server` user with `deploy/ca-server.service`. Keep the database on local disk.

PostgreSQL: set `--backend postgres` and a migrator URL. The application role must not bypass row-level security.

Litestream can replicate the SQLite file. It is disaster recovery, not failover.

## TLS

Set `--tls-cert` and `--tls-key`, or put a reverse proxy in front. Non-loopback plain HTTP is refused unless LAN testing is explicitly allowed.

## Users and roles

Bootstrap the first admin. Invite users and assign system roles. Field roles cannot see margins or pay rates.

## Backups and restore

`ca-server backup` writes an online SQLite backup. Restore by stopping the server and replacing the database from a verified backup. PostgreSQL uses `pg_dump`.

## Upgrades

Take a backup, stop the server, start the new binary, and confirm `/readyz` and `/version`. Older apps refuse newer schemas.

## Standalone to server

Use Migrate on the desktop, then verify checksums.

## Integrations and portals

Connect accounting, payments, email, and SMS from Integrations. Invite portal users from Portals. Tokens stay encrypted.

## Agents

Enable local MCP in Settings. Create an agent, copy the token once, and set scopes and limits. Review Queue holds proposals. Event hooks must be HTTPS except localhost. Review `agent_tool_calls` and the audit log.

Connect Grok Bot or another MCP client with the examples in `docs/agent-connect-grok-bot.md`. The installer does not edit agent config files.
