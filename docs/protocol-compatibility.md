# Server and client protocol compatibility

The sync and MCP protocol version is `1`.

- A client and server that both speak protocol 1 can work together across app versions `0.10.0` through `1.1.0`.
- A protocol mismatch returns `update_required` and a clear upgrade message.
- An older app refuses a newer database schema and leaves the file unchanged.
- App version skew of one release is supported. Larger skew requires upgrading the older side first.
