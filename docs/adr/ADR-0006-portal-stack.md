# ADR-0006: Portal stack

## Status

Accepted for Phase 10.

## Context

P10-28 requires a recorded choice for the field, client, and subcontractor portals. Portals talk only to the server API.

## Decision

Use server-rendered HTML plus a small amount of JavaScript, served by `ca-server` from `apps/portal-web`. The pages are a PWA: manifest, service worker, and a phone-first layout. No separate SPA framework is added.

## Consequences

Portal authorization, CSRF, and magic links live on the server. Desktop remains the office UI. PostgreSQL portal writes stay behind the same command layer once the server command path is wired for that backend; the SQLite server backend is the Phase 10 portal host.
