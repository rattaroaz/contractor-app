# Connect a local agent (Grok Bot)

## Stdio

If the GUI is not running:

```bash
contractor-app --mcp-stdio --data-dir /path/to/dev-data
```

`--data-dir` works only in development/test builds. Release builds reject it.

If the GUI is running and local MCP is enabled, `--mcp-stdio` forwards JSON-RPC to the GUI over the local socket and does not open a second writer.

## Token

A human admin opens Settings → Agents, clicks **Add agent**, and copies the token shown once. The app stores only the SHA-256 hash.

Pass the token in `tools/call` arguments as `token`.

## Expected approval behavior

Queries run immediately within the agent's scopes. Commands that change company data, money, deletes, or permissions are staged as `pending_approval`. Nothing is applied until a human approves in the Agent Review Queue.

## Server MCP

When a central server is running, connect over MCP Streamable HTTP:

```http
POST /mcp
Accept: application/json, text/event-stream
Authorization: Bearer <agent-token>
```

The server publishes Protected Resource Metadata at `/.well-known/oauth-protected-resource` (RFC 9728) and expects a `resource` indicator (RFC 8707) when an identity provider issues tokens. LAN setups without an identity provider use server-issued agent tokens. Agent scopes can only narrow the sponsoring role. Agents cannot approve proposals.

Event hooks: subscribe with `delivery = webhook`. Payloads contain event id, type, subject reference, and cursor. Poll with `events.list` after a cursor when webhooks are unavailable.

## Transcripts

Real transcripts from this run are stored in the proof directory outside git.
