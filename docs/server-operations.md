# Server operations

`ca-server` is the optional central server. The desktop remains fully usable without it. Sync is Phase 9.

## Install

Build `ca-server` from this workspace. Run as a non-root user. Keep the SQLite file on local disk. The process refuses NFS, CIFS/SMB, and UNC paths.

## Configure

Precedence: CLI flags override environment variables, which override the TOML file.

| Setting | Flag | Environment | TOML |
|---|---|---|---|
| Listen address | `--listen` | `CA_LISTEN` | `listen` |
| Backend (`sqlite` or `postgres`) | `--backend` | `CA_BACKEND` | `backend` |
| Database path or URL | `--database` | `CA_DATABASE` | `database` |
| Data directory | `--data-dir` | `CA_DATA_DIR` | `data_dir` |
| TLS certificate | `--tls-cert` | `CA_TLS_CERT` | `tls_cert` |
| TLS key | `--tls-key` | `CA_TLS_KEY` | `tls_key` |
| Allow plain HTTP on LAN | `--allow-plain-http-lan` | `CA_ALLOW_PLAIN_HTTP_LAN` | `allow_plain_http_lan` |
| LAN-only | `--lan-only` | `CA_LAN_ONLY` | `lan_only` |
| Log level | `--log-level` | `CA_LOG_LEVEL` | `log_level` |

## TLS

When certificate and key paths are set, the server speaks HTTPS with rustls. Without certificates it binds to loopback. Plain HTTP on a non-loopback address is refused unless `--allow-plain-http-lan` is set for LAN testing. Put a reverse proxy in front for production TLS.

## Bootstrap

```bash
ca-server --database /var/lib/ca/server.sqlite bootstrap --email admin@example.com --password 'a-long-password'
```

There is no default password. On first start with no users, a one-time setup token is printed to the server log.

## Backups

`ca-server backup` uses the SQLite online backup API and applies daily retention. Litestream is an asynchronous disaster-recovery replica with a non-zero recovery point objective. It is not high-availability failover.

Example Litestream config is in `deploy/litestream.yml`. Restore by stopping the server, copying the replica back to the database path, and starting the server.

PostgreSQL backups use `pg_dump` of the application database.

## Upgrade

1. Take a pre-migration backup.
2. Stop the server.
3. Start the new binary. Migrations run at startup.
4. Confirm `/readyz` and `/version`.

## Monitoring

- `/healthz` — process alive
- `/readyz` — database reachable and migrations current
- `/version` — server version, protocol version, schema version, backend

Logs go to stderr through `tracing`. Request ids are attached. Passwords, tokens, and secrets are not logged.

## LAN-only and air-gapped mode

Bind to a LAN address with `--lan-only` and `--allow-plain-http-lan` only on a trusted network, or terminate TLS locally. Agent hooks to private addresses stay blocked unless an admin allows LAN hooks.
