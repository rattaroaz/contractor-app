# Portals

Portals are served by the central server at `/portal`, `/portal/crew`, `/portal/client`, and `/portal/sub`. See `docs/adr/ADR-0006-portal-stack.md`.

Portal users live in `portal_users` and are separate from internal users. Magic links are hashed, single-use, and expiring. CSRF uses a double-submit cookie. Crew responses omit pricing. Clients see client-visible records. Subs see work orders with prices masked.

Phone and desktop layouts use the same HTML with a responsive stylesheet.
