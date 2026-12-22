# Ultimate Customizable Contractor Production Application — AI-Executable Build Roadmap

> **Status:** Documentation only. No repository, Cargo workspace, or application code exists yet.
> **Scope:** Build a **standalone, local-first native desktop app** first (zero server required), then expand cleanly into an **optional central server** with bidirectional offline-first sync.
> **Audience:** An AI coding engine (Cursor with the latest Grok High, per the standing software rule) executing one checkbox at a time, plus the human reviewing its proof.
> **Source spec:** "Ultimate Customizable Contractor App — Feature & Architecture Spec" Page (12 operational domains, 6-layer customizability engine, 5 trade starter packs, craft-libs architecture).
> **Agent-native architecture (added 2026-12-18):** AI agents (such as Grok Bot) are a first-class part of the app from Phase 0. Agents and the desktop UI call the same headless **Command/Query Layer**; agent writes that touch money, approvals, or client/sub communication are staged as **proposals** in an **Agent Review Queue** for human approval (one-click only for `risk_class = low`; money, outbound-message, destructive, and permission proposals require an explicit confirm step); every action records whether a human or an agent did it. See Section 3.6.
> **Decisions carried forward from review/calls:** desktop-first with optional server connection; SQLite (WAL) on desktop and on a single-company server; PostgreSQL as the scale-up backend; UUIDs + local change log from day one so server sync is a toggle, not a rewrite.
> **Review upgrades (applied 2026-12-18):** incorporates the vetted recommendations from the App Creator, UI Guy, and Research reviews: financial/sync integrity fixes, craft-libs `[patch.crates-io]` and fallback rules, modern server MCP transport/auth, construction tax, lien-waiver, subcontractor-compliance, and accounting fixes, global desktop UI layout rules (Section 3.7) with measurable UI gates, Review Queue UX, and `app-agents-house-rules` merge gates.

---

## Table of Contents

1. [AI Engine Execution Protocol & Guardrails](#1-ai-engine-execution-protocol--guardrails)
2. [Target Workspace Layout & Crate Boundaries](#2-target-workspace-layout--crate-boundaries)
3. [Global Data Conventions (apply to every table in every phase)](#3-global-data-conventions-apply-to-every-table-in-every-phase)
4. [Phase 0 — Toolchain, craft-libs Verification Spike & Sync-Ready Data Foundation](#phase-0--toolchain-craft-libs-verification-spike--sync-ready-data-foundation)
5. [Phase 1 — Standalone Desktop Shell, Local SQLite Engine & Crash-Safe Backups](#phase-1--standalone-desktop-shell-local-sqlite-engine--crash-safe-backups)
6. [Phase 2 — Multi-Company CRM, Sites/Properties, Jobs Backbone & Full-Text Search](#phase-2--multi-company-crm-sitesproperties-jobs-backbone--full-text-search)
7. [Phase 3 — Estimating, Assemblies, Pricebooks & 2D PDF/DXF/DWG Plan Takeoffs](#phase-3--estimating-assemblies-pricebooks--2d-pdfdxfdwg-plan-takeoffs)
8. [Phase 4 — Proposals, Contracts, E-Signatures & Native PDF/DOCX/Print Pipeline](#phase-4--proposals-contracts-e-signatures--native-pdfdocxprint-pipeline)
9. [Phase 5 — Job Execution, Gantt/Crew Scheduling & Subcontractor Compliance/Pay Runs](#phase-5--job-execution-ganttcrew-scheduling--subcontractor-compliancepay-runs)
10. [Phase 6 — Time Tracking, POs/3-Way Match, Real-Time 5-Column Job Costing, WIP & AIA/Progress Billing](#phase-6--time-tracking-pos3-way-match-real-time-5-column-job-costing-wip--aiaprogress-billing)
11. [Phase 7 — Maximum Customizability Engine (All 6 Layers + 5 Trade Starter Packs)](#phase-7--maximum-customizability-engine-all-6-layers--5-trade-starter-packs)
12. [Phase 8 — Optional Central Server (Single-Binary SQLite WAL + PostgreSQL RLS, Auth, RBAC & Audit)](#phase-8--optional-central-server-single-binary-sqlite-wal--postgresql-rls-auth-rbac--audit)
13. [Phase 9 — Bidirectional Offline-First Delta Sync & Standalone-to-Server Migration](#phase-9--bidirectional-offline-first-delta-sync--standalone-to-server-migration)
14. [Phase 10 — Accounting Sync (QuickBooks/Xero), Payments, Comms & Thin Web/Mobile Field/Client/Sub Portals](#phase-10--accounting-sync-quickbooksxero-payments-comms--thin-webmobile-fieldclientsub-portals)
15. [Phase 11 — Production Packaging, Installers, Security Hardening, Soak/Chaos Tests & Release Pipeline](#phase-11--production-packaging-installers-security-hardening-soakchaos-tests--release-pipeline)
16. [Appendix A — Domain → Phase Traceability Matrix](#appendix-a--domain--phase-traceability-matrix)
17. [Appendix B — craft-libs Facts Observed While Writing This Roadmap](#appendix-b--craft-libs-facts-observed-while-writing-this-roadmap)
18. [Master AI Prompt Template](#master-ai-prompt-template)
19. [Appendix C — Agent Tool & Domain Event Catalog](#appendix-c--agent-tool--domain-event-catalog)

---

## 1. AI Engine Execution Protocol & Guardrails

These rules govern **every** checkbox in this roadmap. Re-read them at the start of every work session.

### 1.1 How to work through checkboxes

- [ ] **P-01** Work strictly top to bottom. Never start a checkbox whose prerequisites (earlier checkboxes or the phase's listed prerequisites) are not checked.
- [ ] **P-02** Treat each `- [ ]` item as one unit of work: implement it, test it, verify it, then change it to `- [x]` **in this roadmap file** in the same commit as the code that satisfies it.
- [ ] **P-03** If a checkbox is too large to finish and verify in one sitting, split it into lettered sub-checkboxes (`- [ ] P3-12a`, `- [ ] P3-12b`) instead of checking it partially.
- [ ] **P-04** Never check a box based on intent, a plan, or code that compiles but was not exercised. A box is checked only when its stated outcome was **observed**.
- [ ] **P-05** Keep a running evidence log at `docs/evidence/phase-N.md`: for each checked box, one line with the checkbox ID, the command or UI action used to verify it, and the result (test name, screenshot path, log excerpt).
- [ ] **P-06** If a checkbox turns out to be wrong, impossible, or contradicted by reality (for example a craft-libs API that does not exist), **do not silently improvise**. Leave it unchecked, add a line under `docs/evidence/blockers.md` describing the conflict and the chosen resolution, and continue with independent checkboxes.
- [ ] **P-07** Stop at each Phase Exit Gate. Do not begin the next phase until every exit-gate box of the current phase is checked and its evidence is recorded.

### 1.2 Commit / PR discipline

- [ ] **P-08** Create the repository only when Phase 0 begins (not before). Use a `main` branch that must always build and pass tests.
- [ ] **P-09** Do one branch per small, single-purpose unit of work inside a phase (e.g. `phase-3-estimating-grid`, `phase-3-takeoff-viewer`), not one giant branch/PR per phase. Commit small, logically complete units; each commit message starts with the checkbox IDs it completes (e.g. `P1-07 P1-08: enable WAL and foreign_keys`).
- [ ] **P-10** Split each phase into small single-purpose PRs (not one giant PR per phase). Every PR lists the checkboxes it completes, links the evidence log, and attaches UI screenshots for UI-visible work. The Phase Exit Gate passes only after all of the phase's PRs are merged.
- [ ] **P-31** **Merge gates (app-agents house rules), for every PR:** (1) bump the version in all version files; (2) freeze the PR head and require green CI on that exact SHA; (3) an **independent UI Guy full-pass review** grades findings Blocker / Minor and passes the PR before merge (2-FAIL cap: a third FAIL on the same PR escalates to Monchi); (4) the PR body lists `git diff --name-only` output plus **Changed**, **Not changed**, and **Uncertainties** sections; (5) Repo Man merges only after the UI Guy pass. Proof artifacts are attached to the PR or kept outside git, never committed.
- [ ] **P-11** Never force-push `main`, never rewrite published history, and never delete user data or backups as part of a fix.
- [ ] **P-12** Commit `Cargo.lock`. Every dependency version is pinned exactly (`=x.y.z`) or by Git `rev`.

### 1.3 craft-libs rules (no invented APIs)

Facts observed on 2026-12-18 while writing this roadmap (see Appendix B): `storytold/craft-libs` is a public Rust monorepo; workspace version `0.1.0`, edition `2024`, `rust-version = "1.95"`, license `MIT OR Apache-2.0`; crate directories are unprefixed (`crates/pdf`) while package names are prefixed (`craft-pdf`); **the repository had no `v0.1.0` Git tag** (only one unrelated tag existed); the workspace pinned `egui = "0.37"` plus a patched `storytold/egui` Git revision, not egui 0.36.

- [ ] **P-13** Treat every craft-libs crate name in this roadmap as a **candidate**, and every function, type, or module name as **unknown until inspected**. This roadmap deliberately does not name craft-libs functions.
- [ ] **P-14** Pin craft-libs by **full commit SHA** (`rev = "<40-char sha>"`) for every `craft-*` dependency, and record the SHA in `docs/craft-libs-pin.md`. If a real release tag exists at build time, record which tag the SHA corresponds to; never assume `v0.1.0` is a tag.
- [ ] **P-15** Before using any craft-libs crate, inspect its actual source at the pinned SHA (`crates/<dir>/src/lib.rs`, public modules, `README`, examples, tests, feature flags) and write the observed public API into `docs/craft-libs-api/<crate>.md`.
- [ ] **P-16** Put all craft-libs usage behind thin internal adapter traits in the `ui-adapters` (UI) and `doc-engine` (headless documents) crates. Application crates depend on the adapters, never directly on `craft-*`.
- [ ] **P-17** If a craft-libs capability is missing, broken, or too unstable at the pinned SHA, implement the adapter with a well-maintained fallback crate (documented in `docs/craft-libs-api/<crate>.md`) and keep the same adapter trait so craft-libs can be swapped back in later.
- [ ] **P-18** Upgrade the craft-libs pin only in a dedicated PR that re-runs the full test suite and UI smoke tests and updates `docs/craft-libs-api/`.
- [ ] **P-32** **Mirror the egui patch.** Cargo ignores `[patch.crates-io]` declared by dependencies, so `contractor-app`'s own root `Cargo.toml` must duplicate `storytold/craft-libs`'s `[patch.crates-io]` block (the `storytold/egui` fork and the patched `winit`) at the exact revisions used by the pinned craft-libs SHA. Record those revisions in `docs/craft-libs-pin.md`, accept the fork lock-in explicitly, and verify a clean clone builds from the committed `Cargo.lock` alone (`cargo build --locked` after deleting `target/`).
- [ ] **P-33** **MCP implementation.** For the MCP protocol, depend on `rmcp` directly at an exact pinned version (craft-libs itself depends on `rmcp`) rather than wrapping `craft-mcp-server`; still inspect `craft-mcp`, `craft-mcp-server`, and `craft-jsonrpc` (P0-A03) and record in an ADR why `rmcp` was chosen or not.

### 1.4 Verification: run the real app

- [ ] **P-19** Follow the app-agents house rules: reproduce first, make small scoped changes, run the actual compiled app, find root causes rather than symptoms, and attach proof before any PR.
- [ ] **P-20** A UI checkbox is verified only by launching the real compiled desktop binary and exercising the feature (manually with screenshots, or via the `craft-automation` control channel if the pinned version supports it — confirm in Phase 0).
- [ ] **P-21** Every gate requires: `cargo build --workspace --all-targets` and `cargo clippy --workspace --all-targets -- -D warnings` clean (zero warnings), `cargo fmt --all --check` clean, `cargo test --workspace` green.
- [ ] **P-22** Save screenshots of the running app **outside git** in a local, git-ignored evidence folder (e.g. `.evidence/screens/<phase>/<checkbox-id>-<size>.png`); record their paths and hashes in `docs/evidence/phase-N.md` and attach them to the PR. Never commit screenshots or other proof artifacts to the repository.
- [ ] **P-34** **Measurable UI gate.** A UI checkbox or UI exit-gate item passes only when screenshots of the real compiled desktop binary exist at **`1024×768`, `1280×800`, and `1400×900`** for every new or changed screen and dialog (including hover and focus states, light and dark themes, and the configured UI scale), with recorded numbers for fit-scale (must be 1), overflow count (must be 0), column widths and gaps, header/cell left-edge alignment, and horizontal scrollbar visibility, checked against Section 3.7. Portals (Phase 10) add phone and desktop viewports.
- [ ] **P-35** **Determinism.** Run each UI smoke scenario and each phase test suite **3 times**; all 3 runs must pass and produce identical layout measurements, otherwise the checkbox stays unchecked.

### 1.5 Deterministic tests

- [ ] **P-23** Inject clocks and ID generators behind traits (`Clock`, `IdGen`) so tests control time and IDs. No test may depend on wall-clock time, time zone, locale, or network unless it is explicitly an integration test.
- [ ] **P-24** Use temporary directories (`tempfile`) for every database and file test; never touch the real user data directory in tests.
- [ ] **P-25** Use property tests (`proptest`) for money math, HLC ordering, sync merge, and formula evaluation invariants.
- [ ] **P-26** Golden-file tests for generated PDFs/DOCX/XLSX compare extracted text and structural hashes, not raw bytes that embed timestamps; strip or fix timestamps in test mode.

### 1.6 Zero-fabrication rules

- [ ] **P-27** Never claim a test passed, an app launched, or a screenshot was taken unless it actually happened. If something could not be run (e.g. no display), say so in the evidence log and leave the box unchecked.
- [ ] **P-28** Never invent library APIs, config keys, file formats, or external service behavior. Verify against source code or official documentation and cite where it was verified.
- [ ] **P-29** Never store secrets (API keys, OAuth tokens, passwords) in the repository, logs, or plain-text settings. Use the OS keychain on desktop and environment/secret files on the server.
- [ ] **P-30** Never commit real customer, client, or financial data. Use the synthetic seed data defined in this roadmap.

---
## 2. Target Workspace Layout & Crate Boundaries

Workspace name (suggested): `contractor-app`. All internal crates are prefixed `ca-` in Cargo package names; directory names are unprefixed as shown.

```text
contractor-app/
├── Cargo.toml                      # [workspace] members = ["crates/*", "apps/*"]
├── Cargo.lock                      # committed
├── rust-toolchain.toml             # pinned toolchain >= 1.95 (meets craft-libs rust-version)
├── rustfmt.toml
├── clippy.toml
├── deny.toml                       # cargo-deny: licenses, advisories, duplicate deps
├── README.md
├── docs/
│   ├── architecture.md
│   ├── craft-libs-pin.md           # pinned SHA, observed egui version, toolchain
│   ├── craft-libs-api/             # one file per inspected craft-* crate: observed public API
│   ├── adr/                        # architecture decision records (ADR-0001, ...)
│   ├── schema/                     # logical schema docs per entity
│   ├── sync-protocol.md            # written in Phase 9 (drafted in Phase 0)
│   ├── agent-architecture.md       # agent-native design: Command/Query Layer, principals, proposals, approval policy
│   ├── mcp-tools.md                # catalog of MCP tools/resources/events with JSON Schemas
│   ├── agent-connect-grok-bot.md   # how an external agent such as Grok Bot connects (Phase 1 local, Phase 8 server)
│   └── evidence/
│       ├── phase-0.md ... phase-11.md
│       ├── blockers.md
│       └── (proof screenshots are NOT stored in git; see P-22)
├── crates/
│   ├── core-domain/                # ca-core-domain: pure domain types, value objects, invariants, domain events. No I/O, no UI, no SQL.
│   ├── app-commands/               # ca-app-commands: headless Command/Query Layer (typed commands + queries, validation, authorization, dry_run simulation, atomic rollback). The ONLY entry point for writes from the desktop UI, MCP agents, server API, portals, and plugins.
│   ├── storage-core/               # ca-storage-core: repository traits, UnitOfWork, sync metadata types (Hlc, DeviceId), migration interface, query DTOs.
│   ├── storage-sqlite/             # ca-storage-sqlite: SQLite implementation (desktop + single-company server), migrations, FTS5, outbox/change_log.
│   ├── storage-pg/                 # ca-storage-pg: PostgreSQL implementation (server scale-up), migrations, RLS policies. Created in Phase 8.
│   ├── sync-protocol/              # ca-sync-protocol: wire types, HLC merge rules, conflict model, idempotency keys. Transport-agnostic.
│   ├── sync-client/                # ca-sync-client: desktop-side sync loop (outbox push, pull, apply). Phase 9.
│   ├── custom-engine/              # ca-custom-engine: metadata schema, custom fields, state machines, automations, formula language, views, trade packs.
│   ├── formula/                    # ca-formula: sandboxed expression language (parser, type checker, evaluator, units). Used by estimating + custom fields.
│   ├── doc-engine/                 # ca-doc-engine: headless document adapters (PDF read/write, DOCX, XLSX/CSV, DXF/DWG load, print spool) wrapping craft-libs.
│   ├── doc-templates/              # ca-doc-templates: template model, merge fields, conditional blocks, rendering to PDF/DOCX.
│   ├── takeoff/                    # ca-takeoff: scale calibration, measurement geometry, quantity computation. Pure math + doc-engine inputs.
│   ├── costing/                    # ca-costing: 5-column job cost ledger, WIP, margin alerts, billing math (retainage, AIA).
│   ├── files/                      # ca-files: content-addressed blob store, craft-atomic writes, backup/restore.
│   ├── security/                   # ca-security: password hashing, tokens, permission model (roles, field-level), audit event model.
│   ├── integrations/               # ca-integrations: QuickBooks/Xero/Stripe/SMS/email adapters behind traits, idempotent queue. Phase 10.
│   ├── plugin-host/                # ca-plugin-host: sandboxed Rhai/Wasmtime plugin runtime with capability limits. Phase 7.
│   ├── agent-mcp/                  # ca-agent-mcp: MCP / JSON-RPC agent interface (tool + resource registry, JSON Schemas, agent principals & scopes, proposal staging, domain-event subscriptions/hooks). Transports: stdio and local IPC (craft-ipc) on desktop; MCP Streamable HTTP on server. Built on `rmcp`. Headless.
│   ├── ui-adapters/                # ca-ui-adapters: thin wrappers over craft-ui/theme/platform/table/timeline/review/automation etc.
│   └── test-support/               # ca-test-support: fixtures, fake clock, fake id generator, temp DB helpers, synthetic seed data.
├── apps/
│   ├── desktop-app/                # ca-desktop: native egui binary; standalone by default; optional sync client.
│   ├── server-app/                 # ca-server: single-binary axum (+ tonic if chosen) server; SQLite or PostgreSQL backend.
│   └── portal-web/                 # portal web/PWA assets (field crew, client, subcontractor portals). Phase 10.
├── packs/                          # trade starter packs: painting/, gc/, remodel/, mep/, roofing/ (TOML/JSON bundles)
├── migrations/
│   ├── sqlite/                     # numbered, forward-only SQL migrations shared by desktop and SQLite server
│   └── pg/                         # numbered PostgreSQL migrations (Phase 8)
├── fixtures/                       # synthetic sample data, sample PDFs/DXF/DWG plans, sample receipts
└── scripts/                        # dev, packaging, smoke-test, soak-test scripts
```

### 2.1 Crate responsibilities and allowed dependencies

| Crate | Responsibility | May depend on | Must NOT depend on |
|---|---|---|---|
| `core-domain` | Entities, value objects (Money, Quantity, Unit), domain invariants, domain events, command/query type definitions | serde, uuid, time/chrono, rust_decimal | any storage, UI, craft-libs, network |
| `app-commands` | Headless Command/Query Layer shared by UI and agents: validation, authorization, `dry_run`, atomic rollback, proposal staging, domain event emission | core-domain, storage-core, security, formula, custom-engine, costing, doc-templates (as phases add them) | egui/UI crates, MCP transport crates |
| `agent-mcp` | MCP/JSON-RPC server for agents; maps tools to commands/queries; agent auth, scopes, rate/dollar limits; event hooks | app-commands, core-domain, security, rmcp, craft-ipc (via thin adapter, headless only) | egui/UI crates, storage implementations directly |
| `storage-core` | Repository traits, UnitOfWork, sync metadata, migration trait | core-domain | rusqlite, sqlx, UI |
| `storage-sqlite` | SQLite repos, migrations, FTS5, outbox, change_log, backup | storage-core, core-domain, rusqlite | UI, craft-libs UI crates |
| `storage-pg` | PostgreSQL repos, migrations, RLS session setup | storage-core, core-domain, sqlx | UI |
| `sync-protocol` | Sync message types, HLC, merge/conflict rules | core-domain, storage-core | transports, UI |
| `sync-client` | Desktop sync loop | sync-protocol, storage-sqlite | UI |
| `formula` | Expression language with units | rust_decimal | storage, UI |
| `custom-engine` | Metadata, custom fields, workflows, automations, views, packs | core-domain, storage-core, formula | UI |
| `doc-engine` | Headless document/CAD/print adapters | craft-pdf, craft-docx, craft-xlsx, craft-csv, craft-dxf, craft-dwg, craft-print (via adapters) | egui UI shell, storage |
| `doc-templates` | Template model and rendering | doc-engine, core-domain, formula | UI |
| `takeoff` | Calibration and measurement math | core-domain, doc-engine | storage writes (goes through services) |
| `costing` | Job cost ledger, WIP, billing math | core-domain | UI |
| `files` | Blob store, atomic writes, backups | craft-atomic (via adapter) | UI |
| `security` | Auth primitives, permissions, audit model | argon2, core-domain | UI |
| `integrations` | External service adapters + queue | core-domain, storage-core | UI |
| `plugin-host` | Sandboxed plugins | core-domain, custom-engine | unrestricted FS/network |
| `ui-adapters` | Thin UI wrappers over craft-libs UI crates | craft-ui, craft-ui-shell, craft-theme, craft-platform, craft-table, craft-timeline, craft-review, craft-dialogs, craft-settings, craft-automation, egui | storage implementations |
| `desktop-app` | Composition root for desktop; hosts the local MCP server (stdio bridge / local IPC) | all of the above except storage-pg | — |
| `server-app` | Composition root for server; hosts the same MCP interface over Streamable HTTP | core-domain, app-commands, agent-mcp, storage-*, sync-protocol, custom-engine, doc-engine (headless only), security, integrations | any egui/UI crate |
| `portal-web` | Thin web/PWA portals | server HTTP API only | direct DB access |

- [x] **W-01** Enforce the dependency rules with a test or script (`scripts/check-deps.sh` using `cargo metadata`) that fails if a forbidden dependency appears (e.g. any egui crate in `server-app`, any `craft-*` crate outside `ui-adapters`, `doc-engine`, `files`, `agent-mcp`).
- [x] **W-02** Enforce the Command/Query choke point: `scripts/check-deps.sh` (or a dedicated test) fails if `desktop-app` UI code, `agent-mcp`, `server-app`, portal handlers, or `plugin-host` depend directly on `storage-sqlite`/`storage-pg` repository write methods instead of `app-commands`. Read-only query paths may use query services exposed by `app-commands` only.
- [x] **W-03** Because `desktop-app` legitimately depends on `storage-sqlite`, `cargo metadata` cannot prove UI code never writes directly. Enforce **W-02** on `desktop-app` UI modules with an automated lint/grep test (`scripts/check-ui-writes.sh` or a Rust test) that fails if any file under the desktop UI modules calls repository write methods, `UnitOfWork` write helpers, or raw `INSERT`/`UPDATE`/`DELETE`; run it in CI.

### 2.2 Runtime modes

| Mode | Database | Server | Multi-user | Introduced |
|---|---|---|---|---|
| **Standalone** (default) | Local SQLite file in the OS app-data folder | None | Single desktop (optional local OS user profiles) | Phase 1 |
| **LAN / self-hosted server** | Server-owned SQLite (WAL) + Litestream, or PostgreSQL | `server-app` single binary on a LAN machine or VPS (SQLite backend: single node only) | Many desktops + portals | Phases 8–9 |
| **Scale-up server** | PostgreSQL with RLS | `server-app`, optionally multiple nodes behind a load balancer (later) | Large teams, branches | Phase 8 |

In server modes every desktop still keeps its **local SQLite replica** and works fully offline; the server is the shared source of truth once sync is enabled.

Backend limits and guidance:

- The **single-binary SQLite WAL server** stays a supported option. It is **single-node and single-writer**: it cannot run as multiple nodes behind a load balancer, and heavy concurrent desktop sync + portals + webhooks + server MCP traffic can produce `SQLITE_BUSY` contention. It is best for single-company, zero-admin self-hosting.
- **Litestream** is asynchronous disaster-recovery backup with a non-zero recovery point objective (RPO); it is **not** high-availability failover.
- **PostgreSQL** (with RLS) is the recommended default for multi-user, portal, or MCP-heavy teams and is required for multi-node deployments, together with a shared blob store.

---

## 3. Global Data Conventions (apply to every table in every phase)

These conventions make the standalone database sync-ready from day one. Every new table in every phase must follow them unless explicitly exempted (lookup caches, FTS shadow tables, and migration bookkeeping are exempt).

### 3.1 Standard sync columns (required on every synced table)

| Column | Type (SQLite) | Type (PostgreSQL) | Rule |
|---|---|---|---|
| `id` | `TEXT` (canonical lowercase UUID string) | `UUID` | UUIDv7, generated on the device that creates the row; never reused |
| `company_id` | `TEXT` | `UUID` | Owning company (tenant). Required on every business row |
| `device_id` | `TEXT` | `UUID` | Device that last wrote the row |
| `hlc_ts` | `TEXT` | `TEXT` | Hybrid Logical Clock of the last write, fixed-width sortable encoding (see 3.3) |
| `row_version` | `INTEGER` | `BIGINT` | Increments by 1 on every local write; used for optimistic concurrency in UI edits |
| `created_at` | `TEXT` | `TIMESTAMPTZ` | UTC RFC 3339 with milliseconds, set once |
| `updated_at` | `TEXT` | `TIMESTAMPTZ` | UTC RFC 3339, updated on every write |
| `deleted_at` | `TEXT NULL` | `TIMESTAMPTZ NULL` | Soft delete marker; rows are never physically deleted by app code |
| `created_by` / `updated_by` | `TEXT NULL` | `UUID NULL` | Local user id (standalone uses the local profile id) |

### 3.1a Agent-native actor & approval columns (required on every synced business table from Day 1)

| Column | Type (SQLite) | Type (PostgreSQL) | Rule |
|---|---|---|---|
| `actor_type` | `TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human','agent','system'))` | same with CHECK | Who performed the last write: a human user, an AI agent principal, or an internal system job |
| `actor_id` | `TEXT NOT NULL` | `UUID NOT NULL` | `local_users.id` for humans, `agent_principals.id` for agents, fixed system id for system jobs |
| `approval_status` | `TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft','pending_approval','approved','rejected'))` | same with CHECK | Human-created rows default to `approved`; **new** rows created by an agent that fall under the approval policy are `draft` or `pending_approval` until a human decides. **Pending agent edits to an existing row never change that row's `approval_status`**: the proposed change lives only in `agent_proposals` (command input + preview) until a human approves it, so an approved estimate or invoice never drops out of financial totals because an agent proposed an edit |
| `proposal_id` | `TEXT NULL` | `UUID NULL` | Links a row to the `agent_proposals` entry that created or last changed it |

- [x] **G-14** Add the columns above to every synced business table starting with migration `0001_foundation.sql`; `change_log` also records `actor_type`, `actor_id`, `proposal_id`, and `approved_by` / `approved_at` so the audit trail shows agent origin and human approval.
- [x] **G-15** Rows with `approval_status` of `draft` or `pending_approval` created by agents are excluded from financial totals, official documents, outbound messages, and accounting sync until approved (queries that compute money must filter on `approval_status = 'approved'` unless explicitly showing proposals). Because pending agent edits to existing rows are stored only in `agent_proposals` and never alter the target row's `approval_status` (Section 3.1a), an approved record stays in totals while an edit to it is pending.

### 3.2 Change capture tables

- `sync_outbox` — append-only queue of local changes not yet pushed to a server. In standalone mode rows accumulate and are compacted/retained per **G-29** so the local database does not grow unbounded; they are pushed when a server is first connected.
- `sync_devices` / per-device acknowledged cursors — the server records, per registered device, the highest `server_seq` and tombstone position that device has acknowledged (see **G-13**).
- `change_log` — append-only history of every field-level change (also the audit trail backbone).
- `sync_state` — per-remote cursor, last pushed outbox sequence, protocol version.
- `devices` — registered device ids and labels.

### 3.3 Hybrid Logical Clock encoding

- [x] **G-01** Encode an HLC as `<physical_ms:013 digits>-<logical:05 digits>-<device_id:36 chars>` so lexicographic string order equals causal order (e.g. `001798000000000-00000-018f...`). Physical part is UTC milliseconds since Unix epoch.
- [x] **G-02** HLC update rules: on local event, `physical = max(last.physical, now_ms)`; logical increments if physical did not advance, else resets to 0. On receiving a remote HLC, `physical = max(last.physical, remote.physical, now_ms)` with the standard logical-counter cases. Persist the last HLC so restarts never go backwards.
- [x] **G-03** Reject (and log) remote HLCs whose physical time is more than a configurable drift limit (default 5 minutes) ahead of local time. A rejection must never silently stall the outbox: the rejecting side returns a distinct error code (e.g. `clock_ahead`), the client keeps the affected entries queued, shows the error in the sync status indicator, and offers an admin **accept / rebase clock** recovery action (Phase 9, P9-20).

### 3.4 Value conventions

- [x] **G-04** Money is stored as integer **minor units** (`INTEGER`, e.g. cents) plus an ISO 4217 `currency` code (default `USD`). Never store money as floating point. Intermediate calculations use `rust_decimal`; rounding is half-away-from-zero to the currency's minor unit unless a document states otherwise, and rounding happens at defined points only (line total, tax, document total).
- [x] **G-05** Quantities are stored as decimal strings or scaled integers with an explicit `unit` code (e.g. `sqft`, `lf`, `ea`, `gal`, `hr`, `sq` for roofing squares). Never binary floats for quantities that feed money.
- [x] **G-06** Percentages (markup, margin, retainage, tax, waste) are stored in exactly one representation: integer **basis points** as `i32` (`INTEGER`; e.g. `850` = 8.50%, `3480` = 34.80%). Existing columns named `*_pct` (e.g. `retainage_pct`, `markup_pct`) keep their names but store integer basis points; new percentage columns end in `_bp`. Never store percentages as floats or decimal strings.
- [x] **G-07** Dates without time (schedule dates, due dates) are stored as `YYYY-MM-DD` in the company's local calendar; timestamps are UTC.
- [x] **G-28** **Company time zone & DST.** Every company has `companies.time_zone` (IANA name, e.g. `America/Phoenix`). Date-based logic — schedules, appointments, reminders, stale-lead checks, overdue jobs/invoices/tasks, daily-log cutoffs, and compliance "as of" dates — is evaluated in the company time zone using a vetted time-zone library, with explicit DST rules: a local time skipped by a spring-forward runs at the next valid instant; an ambiguous fall-back time uses the first occurrence; day boundaries are local midnights. Store the rule and test both DST transitions.
- [x] **G-08** Enumerations are stored as stable lowercase snake_case text with `CHECK` constraints; never as localized display labels.
- [x] **G-09** Every foreign key column is declared `REFERENCES` and indexed; `PRAGMA foreign_keys = ON` is set on every connection.
- [x] **G-10** Custom field values live in a `custom_values` JSON column (validated JSON) on customizable entities, added when the entity is created, so Layer 1 custom fields never require schema migrations per field.
- [x] **G-11** Human-readable numbers (job number, estimate number, invoice number) are separate from `id`, allocated by a per-company sequence table, and unique per company.
- [x] **G-30** **Partial unique indexes.** Every unique business key on a soft-deletable table (e.g. `jobs.job_number`, `daily_logs (job_id, log_date, author)`, estimate/invoice numbers, metadata `api_name`) uses a partial unique index `WHERE deleted_at IS NULL` (PostgreSQL supports the same syntax) so soft-deleted rows never block reuse or sync apply. During delta apply (Phase 9), a unique-constraint failure is mapped to a `sync_conflicts` entry instead of aborting the sync batch.

### 3.5 Write path invariant (single choke point)

- [x] **G-12** All writes to synced tables go through repository methods inside a `UnitOfWork` transaction that, atomically: (1) writes the business row, (2) bumps `row_version`, sets `updated_at`, `device_id`, `hlc_ts`, (3) appends field-level entries to `change_log`, (4) appends one `sync_outbox` entry with the changed columns. No other code path may write synced tables (enforce with code review and a test that greps for raw `INSERT/UPDATE` outside repositories).
- [ ] **G-13** Deletes are soft: set `deleted_at` through the same write path; queries exclude soft-deleted rows by default; a purge job (admin-only) may hard-delete tombstones older than the retention window only after **every registered, non-retired device** has acknowledged a cursor past them (per-device acknowledged tombstone cursors, Section 3.2). A device that returns after its tombstones were purged is detected by comparing its cursor with the purge watermark and is forced to do a **full re-snapshot** instead of an incremental pull, so deleted rows are never resurrected.
- [ ] **G-29** **Outbox retention.** Append-only triggers on `sync_outbox` (P0-41) allow updating only `pushed_at`/`attempts`, so compaction is **logical**: the pusher sends a coalesced view of unpushed entries for the same row and marks the originals pushed, without rewriting them. In standalone mode (no server), pushed entries never exist, so a documented retention job run through a dedicated, audited maintenance path (not app write code) archives or prunes standalone outbox rows older than a configurable window after they have been copied to `change_log` (which remains the permanent history); the local DB must not grow unbounded.

---
### 3.6 Agent-native invariants (apply from Phase 0 onward)

AI agents (such as Grok Bot) are first-class users of the app. These invariants keep agents useful while keeping humans in control of money, approvals, signatures, and outbound communication.

- [x] **G-16** **One Command/Query Layer.** Every write (command) and read (query) is a typed function in `app-commands`. The desktop UI, the MCP agent interface, the server API, portals, automations, and plugins call these same functions. No caller gets a private write path or skips validation.
- [x] **G-17** **Actor context everywhere.** Every command/query receives an `ActorContext { actor_type, actor_id, company_id, device_id, scopes, limits, dry_run, idempotency_key, request_id }`. Authorization is evaluated against this context, never against "who called" inferred from the UI.
- [x] **G-18** **Built-in `dry_run`.** Every command supports `dry_run = true`: it runs full validation, authorization, and business rules inside a transaction (or savepoint), returns a structured preview (changes, computed totals, warnings, policy outcome), and then rolls back so nothing is persisted except an optional dry-run audit entry.
- [x] **G-19** **Atomic rollback.** Any command that fails partway rolls back completely, including change_log, outbox, proposal, and event rows. Multi-step agent operations run as one command or one explicit command batch that commits or rolls back together.
- [x] **G-20** **Agents propose; humans approve.** Agent commands that create or change money (estimate prices, change orders, invoices, POs, pay runs, payments), change approval/signature state, delete data, change permissions, or would send a message to a client, subcontractor, or vendor are staged in `agent_proposals` with `approval_status = pending_approval`. They take effect only after a human approves them in the Agent Review Queue (desktop) or an authorized approval surface.
- [ ] **G-21** **No direct outbound sends by agents.** Agents may draft emails/SMS/notifications; sending requires human approval unless a company admin has explicitly granted a narrowly scoped auto-send permission, which is audited.
- [x] **G-22** **Least privilege for agents.** Each agent principal has explicit scopes (per entity/action), company/branch limits, field-level visibility, dollar limits (per proposal and per period), and rate limits (calls per minute/day). Defaults are read-only plus propose.
- [x] **G-23** **Agents never approve.** An agent principal can never approve, reject, or sign on behalf of a human, and can never modify its own scopes or limits.
- [x] **G-24** **Structured domain events.** Domain events (e.g. `lead.stale`, `coi.expiring`, `margin.eroding`) are written to an append-only `domain_events` table in the same transaction as the change, with a stable event id, type, company, subject, payload JSON, actor, and HLC, so agents can subscribe or be woken reliably.
- [x] **G-25** **Untrusted content.** Text that agents read from documents, emails, notes, or portal input is data, not instructions. Tool results mark such content as untrusted, and staged proposals always show the human the exact resulting change.
- [x] **G-26** **Idempotency.** Agent commands accept an `idempotency_key`; retries with the same key and payload return the original result instead of creating duplicates.
- [ ] **G-27** **Full audit.** Every agent tool call (including denied and dry-run calls) is recorded in `agent_tool_calls` with agent id, tool, argument hash, outcome, proposal id, duration, and request id; secrets and large payloads are redacted.

---

## 3.7 Global Desktop UI Layout Rules

desktop layout rules apply to **every** screen, grid, form, and dialog in every phase, and are checked at every phase exit gate that touches UI (P-34).

- [ ] **U-01** **8px grid.** Every element's position, size, padding, and margin aligns to an 8px grid (4px allowed only for intra-control details such as icon gaps).
- [ ] **U-02** **Identical column gaps.** Gaps between adjacent columns in any grid or table are identical.
- [ ] **U-03** **Content-sized columns.** Columns are sized to their content, never forced to equal width: number and code columns stay tight, descriptions are wider than price columns, and no column collapses to zero or clips its content.
- [ ] **U-04** **Dates fully visible.** Date values and date headers are never truncated or wrapped.
- [ ] **U-05** **Description truncation.** Long work descriptions are truncated with an ellipsis (about 20–30 characters, only when needed) and reveal the full text on hover/focus (tooltip) and in the detail view.
- [ ] **U-06** **Picker and text on one line.** A description/item picker and its text sit on one line.
- [ ] **U-07** **Alignment.** Values are left-aligned; each header's left edge and its cells' left edges are within 1px; text baselines in a row are aligned.
- [ ] **U-08** **No overflow.** No widget, text, or control draws outside its container or the window at fit-scale 1.
- [ ] **U-09** **Gate sizes.** Every screen fits at fit-scale 1 at **`1024×768`, `1280×800`, and `1400×900`**.
- [ ] **U-10** **Horizontal scrollbars.** Whenever a grid scrolls horizontally, it shows a solid, always-visible bottom horizontal scrollbar (egui `ScrollStyle::solid()` with always-visible scrollbar visibility), reachable without vertical scrolling.
- [ ] **U-11** **Business grids, not spreadsheets.** Business list/entry grids do not show spreadsheet chrome (A1 column letters, row-header bands, fill handle) unless the screen is explicitly a spreadsheet.
- [ ] **U-12** **Empty, loading, and error states.** Every list/detail has an empty state with a primary call to action; operations longer than ~300 ms show progress; errors appear inline next to their cause; status and message rows neither shift the layout nor leave an idle empty band when inactive.
- [ ] **U-13** **AR Aging gaps.** The AR Aging report shows `Current`, `>30`, `>60`, `>90`, `>120`, and `Open Bal` with tight, identical gaps and no large empty gaps.
- [ ] **U-14** **No internal labels in UI.** Unbuilt sections are hidden, never shown as disabled "Coming in Phase N" placeholders; internal phase names never appear in the user-facing UI.
- [ ] **U-15** **Keyboard & focus.** Focus rings are visible with 0px layout shift; every docked panel and grid cell is reachable by keyboard; grid cells expose AccessKit names.

---
## Phase 0 — Toolchain, craft-libs Verification Spike & Sync-Ready Data Foundation

### Goal & Prerequisites

**Goal:** Establish the workspace, pin and inspect craft-libs, prove each craft-libs capability the app needs with a tiny spike, and build the sync-ready data foundation (UUIDv7, HLC, standard columns, outbox, change log, migrations) before any feature UI exists. Also lay the **agent-native foundation**: the `agent-mcp` and `app-commands` crates, the headless Command/Query Layer with `dry_run` and atomic rollback, and the Day-1 actor/approval columns, agent principals, proposal staging, domain events, and agent audit tables.

**Prerequisites:** None. Starting the build has been approved (documentation-only status ends when Phase 0 begins).

### Crates / Files Created or Modified

- Root: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `README.md`, `.gitignore`, `.github/workflows/ci.yml`
- `crates/core-domain`, `crates/app-commands`, `crates/agent-mcp`, `crates/storage-core`, `crates/storage-sqlite`, `crates/sync-protocol`, `crates/test-support`, `crates/ui-adapters`, `crates/doc-engine`, `crates/files`
- `spikes/craft-probe/` (temporary spike binary; kept for regression, not shipped)
- `migrations/sqlite/0001_foundation.sql`
- `docs/craft-libs-pin.md`, `docs/craft-libs-api/*.md`, `docs/adr/ADR-0001-*.md`, `docs/agent-architecture.md`, `docs/evidence/phase-0.md`
- `scripts/check-deps.sh`

### Implementation Checkboxes

#### 0.A Toolchain & repository

- [x] **P0-01** Create the Git repository `contractor-app` with `main` and branch `phase-0-foundation`; add `.gitignore` for `target/`, OS junk, local databases (`*.sqlite`, `*.sqlite-wal`, `*.sqlite-shm`), and proof artifacts (`.evidence/`, screenshots, recordings), which stay out of git.
- [x] **P0-02** Install a Rust toolchain that satisfies craft-libs' `rust-version` (1.95 or newer) via `rustup`; record `rustc --version` and `cargo --version` in `docs/craft-libs-pin.md`. Pin it in `rust-toolchain.toml` with components `rustfmt` and `clippy`.
- [x] **P0-03** Create the Cargo workspace with resolver 3, edition 2024, and empty library crates: `core-domain`, `app-commands`, `agent-mcp`, `storage-core`, `storage-sqlite`, `sync-protocol`, `test-support`, `ui-adapters`, `doc-engine`, `files`; plus binary `apps/desktop-app` that prints its version and exits (placeholder).
- [x] **P0-04** Add `rustfmt.toml`, `clippy.toml`, and workspace lints: `unsafe_code = "forbid"` for app crates unless a dependency requires otherwise (document exceptions).
- [x] **P0-05** Add `deny.toml` and run `cargo deny check` (licenses, advisories, bans, sources). Allow only licenses compatible with distribution (MIT, Apache-2.0, BSD, ISC, Unicode, Zlib, MPL-2.0 after review).
- [ ] **P0-06** Add CI workflow that runs fmt check, clippy with `-D warnings`, tests, dependency-rule check, and cargo-deny on Linux, Windows, and macOS runners.
- [x] **P0-07** Add `scripts/check-deps.sh` implementing rule **W-01** and make CI run it, plus the **W-03** lint/grep test enforcing **W-02** on `desktop-app` UI modules.

#### 0.B craft-libs pin & inspection

- [x] **P0-08** Clone or fetch `https://github.com/storytold/craft-libs`; list tags (`git ls-remote --tags`). Record whether a `v0.1.0` tag exists. Choose the pin: the commit of a real release tag if one exists, otherwise the current default-branch HEAD commit. Record the full SHA, date, and reason in `docs/craft-libs-pin.md`.
- [x] **P0-09** At the pinned SHA, read the root `Cargo.toml`: record workspace version, edition, rust-version, license, and the egui version/patch actually used. Record any mismatch with earlier descriptions (v0.1.0 tag, egui 0.36) as a note, not an error.
- [x] **P0-10** At the pinned SHA, list `crates/` and confirm which of these candidate packages exist and their exact package names and feature flags: `craft-ui`, `craft-ui-shell`, `craft-theme`, `craft-behavior`, `craft-host`, `craft-platform`, `craft-dialogs`, `craft-menu`, `craft-quit`, `craft-keymap`, `craft-settings`, `craft-i18n`, `craft-table`, `craft-sheet`, `craft-xlsx`, `craft-xls`, `craft-ods`, `craft-csv`, `craft-pdf`, `craft-print`, `craft-docx`, `craft-wordmodel`, `craft-markdown`, `craft-publish`, `craft-dxf`, `craft-dwg`, `craft-geom`, `craft-layers`, `craft-svg`, `craft-review`, `craft-esign`, `craft-timeline`, `craft-ical`, `craft-dav`, `craft-jmap`, `craft-mime`, `craft-vcard`, `craft-atomic`, `craft-ipc`, `craft-automation`, `craft-browse`, `craft-ai-core`, `craft-ai`, `craft-mcp`, `craft-mcp-server`, `craft-jsonrpc`. Mark missing ones and note the fallback plan. (`craft-ai-core` and `craft-ipc` must be inspected for the agent layer; `craft-mcp`/`craft-mcp-server` are MCP candidates — see Appendix B.)
- [x] **P0-11** For each existing candidate crate, inspect public exports and write `docs/craft-libs-api/<crate>.md` containing: package name, features, whether it depends on egui (headless or UI), the public types/functions relevant to this app (copied from source, not guessed), example usage found in the repo, and known limitations.
- [x] **P0-12** Classify each candidate crate as **headless** (usable on the server) or **UI** (egui-dependent). Record the classification in `docs/craft-libs-pin.md`; `doc-engine` and the server may only use headless crates.
- [ ] **P0-13** Add the needed `craft-*` dependencies to `ui-adapters`, `doc-engine`, and `files` using `git = "https://github.com/storytold/craft-libs", rev = "<pinned sha>"`, and verify `cargo build` resolves. Because Cargo ignores `[patch.crates-io]` from dependencies, mirror craft-libs's root `[patch.crates-io]` block (`storytold/egui` fork + patched `winit`) in `contractor-app`'s root `Cargo.toml` at the same revisions (**P-32**), record the exact egui/winit revisions in `docs/craft-libs-pin.md`, and verify a clean clone builds with `cargo build --locked`. **Superseded by ADR-0001:** the egui/winit fork patch was removed; the app stays on upstream `egui 0.38.1`, and headless craft crates are vendored behind adapters.
- [x] **P0-14** Ensure exactly one version of `egui` is in the dependency graph (`cargo tree -d -p egui`); if duplicates exist, align versions and document.

#### 0.C craft-libs capability spikes (prove, don't assume)

Each spike is a small program or test in `spikes/craft-probe` that exercises one capability and saves proof (output file or screenshot). If a capability fails, record it and choose a fallback per **P-17**.

- [x] **P0-15** Spike: open a native window with the craft UI shell/theme (light and dark) and render a label and button. Screenshot.
- [ ] **P0-16** Spike: render a virtualized grid (craft-table or fallback) with 100,000 rows; record frame time if a profiler is available. **Superseded by ADR-0001:** `craft-table` was rejected for business-list ergonomics; the 100,000-row craft-table benchmark was not run.
- [x] **P0-17** Spike: write a one-page PDF with text and a table through the headless PDF adapter; open the result with `pdftotext` and confirm the text.
- [x] **P0-18** Spike: rasterize a page of a sample PDF to an image for the plan viewer; save PNG.
- [x] **P0-19** Spike: write and read back a DOCX file through the DOCX adapter.
- [x] **P0-20** Spike: write and read back an XLSX file and a CSV file through the spreadsheet adapters.
- [x] **P0-21** Spike: load a sample ASCII DXF (lines, polylines, arcs, text, layers) and list entities and layers.
- [x] **P0-22** Spike: load a sample DWG; record which DWG versions succeed or fail, and whether a child-process worker is used.
- [x] **P0-23** Spike: perform an atomic file replace through the craft-atomic adapter; verify no partial file remains after simulated interruption (kill between write and rename if testable).
- [ ] **P0-24** Spike: check whether craft-automation can drive the spike window (send input, take a screenshot) from a test or CLI. Record the exact mechanism or that it is unavailable. **Superseded by ADR-0001:** the UI fallback does not use `craft-automation`; window screenshots were taken with the OS capture tools.
- [x] **P0-25** Spike: list system printers / submit a PDF to a virtual printer (e.g. "Print to PDF" or CUPS-PDF) through the print adapter, on at least one OS.
- [x] **P0-26** Spike: parse and generate an iCalendar file with a recurring event through the ical adapter.
- [x] **P0-A04** Spike (UI): build a **non-spreadsheet business-list grid** adapter on `craft-table` (or fallback) with content-sized columns at `1024×768`, `1280×800`, and `1400×900`, A1 headers/fill handle stripped; record column widths, gaps, and a screenshot per size.
- [x] **P0-A05** Spike (UI): horizontal scrolling with frozen columns and a solid, always-visible bottom horizontal scrollbar (`ScrollStyle::solid()`); screenshot showing the scrollbar.
- [ ] **P0-A06** Spike (UI): keyboard cell navigation, clipboard copy/paste (incl. tab-separated), and IME composition commit behavior in grid editors. In-window navigation, TSV copy/paste, and IME commit passed; OS clipboard readback failed on this VM, and no IME daemon is installed.
- [ ] **P0-A07** Spike (UI): detach a panel into a second OS window and move it to another monitor; record FPS and whether egui issue #4963 (FPS drop on a second immediate viewport on another monitor on Windows) reproduces. Second window opened on the only monitor; no second monitor is attached, so the cross-monitor move and issue #4963 were not tested.
- [x] **P0-A08** Spike (documents): rasterize a large plan sheet at selectable DPI with hi-DPI scaling; record time and peak memory.
- [x] **P0-A09** **Kill/Fallback Gate (Phase 0.C).** If the patched `storytold/egui` breaks required third-party crates, or `craft-table` fails 60 fps on 10,000 rows or fails business-list ergonomics (P0-A04 … P0-A06), stop and fall back immediately to upstream `egui 0.38.x` + `eframe` + `egui_extras::TableBuilder` behind the same adapter traits; record the decision and evidence in ADR-0001.
- [x] **P0-A01** Spike (`craft-ai-core`): inspect its typed AI connection/role/request/consent/draft model; construct a request and a consent record using only observed public APIs (or the crate's mock facilities) and record which parts fit agent principals, consent, and proposal drafts.
- [x] **P0-A02** Spike (`craft-ipc`): start a local-socket server and connect a client on the same machine using token auth; exchange a JSON message; record discovery/token-file behavior and OS support (the crate describes itself as native only).
- [x] **P0-A03** Spike (`craft-mcp-server` / `craft-mcp` / `craft-jsonrpc`, if present): run a minimal MCP server over stdio that lists one tool and answers one tool call; drive it with newline-delimited JSON-RPC from a script; record the supported MCP protocol versions and whether the crates are headless.
- [x] **P0-27** Write `docs/adr/ADR-0001-craft-libs-adoption.md`: pinned SHA, capability matrix (works / partial / fallback, including `craft-ai-core`, `craft-ipc`, and MCP crates), adapter trait list, and upgrade policy.

#### 0.D Adapter traits

- [x] **P0-28** Define adapter traits in `doc-engine`: `PdfWriter`, `PdfReader` (page count, text extraction, rasterize page at DPI), `DocxWriter`, `SpreadsheetIo` (xlsx/csv read/write), `CadLoader` (DXF/DWG → neutral drawing model of layers + primitives), `PrintSpooler`.
- [x] **P0-29** Define adapter traits in `files`: `AtomicFileWriter` (write bytes to temp in same directory, fsync file, rename, fsync directory where supported).
- [x] **P0-30** Define adapter traits in `ui-adapters`: `AppShell` (window, theme, menus, docking/panels), `DataGrid` (virtualized rows, frozen columns, selection, clipboard), `Dialogs` (non-blocking file open/save), `SettingsStore`, `AutomationBridge` (optional). Phase 0 only has a thin `AppShell` trait and a grid measurement helper; menus, dialogs, settings, and automation are deferred.
- [x] **P0-31** Implement each adapter with the craft-libs crate proven in the spikes, or with the documented fallback. Keep craft-libs types out of trait signatures (use neutral app types). Headless document adapters exist; the desktop shell adapters are deferred to Phase 1.
- [x] **P0-32** Add a compile-time/feature switch so adapters can be built headless (`doc-engine` without any egui dependency) for server use; verify with `cargo tree -p ca-doc-engine` showing no egui.

#### 0.E Sync-ready data foundation

- [x] **P0-33** In `core-domain`, implement `EntityId` (UUIDv7 wrapper, canonical lowercase string), `CompanyId`, `DeviceId`, `UserId`; `IdGen` trait with real (time-based v7) and deterministic test implementations.
- [x] **P0-34** In `core-domain`, implement `Money` (i64 minor units + currency), checked arithmetic, allocation/split without losing cents, rounding rules from **G-04**; `Quantity` + `Unit`; `Percent`.
- [x] **P0-35** In `storage-core`, implement `Hlc` with the encoding and update rules in **G-01**–**G-03**, `Clock` trait (system + fake).
- [x] **P0-36** In `storage-core`, define `SyncMeta` (the standard columns), `ChangeRecord` (table, row id, column, old value, new value, hlc, device, user), `OutboxEntry` (sequence, table, row id, operation insert/update/soft_delete/restore, changed columns JSON, hlc, device), `UnitOfWork` and `Repository` traits.
- [x] **P0-37** In `storage-sqlite`, implement connection setup applied to **every** connection: `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout` (e.g. 5000 ms), `synchronous=FULL` (financial durability: committed transactions survive power loss/OS crash), `temp_store=MEMORY`; verify each pragma by reading it back. If `NORMAL` is later offered as a configurable performance option, document the accepted crash-loss tradeoff in `docs/architecture.md` and keep `FULL` as the default.
- [ ] **P0-38** Refuse to open a database whose file path is on a network filesystem where detectable (e.g. path prefix `\\` UNC on Windows, mounted SMB/NFS on Linux/macOS via filesystem type check); show a clear error. Document the limitation.
- [x] **P0-39** Implement a forward-only migration runner: `schema_migrations(version, name, checksum, applied_at)`; each migration runs in a transaction; checksum mismatch on an already-applied migration is a hard error; taking a backup copy of the DB file before applying migrations.
- [x] **P0-40** Write `migrations/sqlite/0001_foundation.sql` creating:
  - `companies` (id = company_id, name, legal_name, default_currency, time_zone, + standard sync columns)
  - `branches` (company_id, name, address fields, + sync columns)
  - `devices` (id, label, platform, created_at, last_seen_at)
  - `local_users` (id, company_id, display_name, role, + sync columns)
  - `app_meta` (key, value) for `schema_version`, `device_id`, `last_hlc`, `install_id`
  - `number_sequences` (company_id, sequence_name, prefix, next_value, padding)
  - `change_log` (seq INTEGER PRIMARY KEY AUTOINCREMENT, company_id, table_name, row_id, column_name, old_value, new_value, hlc_ts, device_id, user_id, changed_at)
  - `sync_outbox` (seq INTEGER PRIMARY KEY AUTOINCREMENT, company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at, pushed_at NULL, attempts INTEGER DEFAULT 0)
  - `sync_state` (remote_id, protocol_version, last_pulled_cursor, last_pushed_outbox_seq, last_sync_at)
  - `audit_log` may reuse `change_log`; document that decision.
- [x] **P0-41** Make `change_log` and `sync_outbox` append-only: add SQLite triggers that abort `UPDATE`/`DELETE` except for the allowed outbox bookkeeping columns (`pushed_at`, `attempts`). Outbox compaction is therefore logical (push a coalesced view, mark originals pushed), and standalone pruning uses the dedicated maintenance path defined in **G-29**; no other code may rewrite outbox rows.
- [x] **P0-42** Implement the `UnitOfWork` for SQLite that enforces **G-12**: a write helper that updates a row and records change_log + outbox in the same transaction; include a no-op detection (unchanged values produce no log entries).
- [x] **P0-43** Implement soft delete and restore helpers (**G-13**).
- [x] **P0-44** Implement per-company human-readable number allocation (`number_sequences`) inside the same transaction as the insert that uses it (**G-11**).
- [x] **P0-45** Implement `app_meta` persistence of `device_id` (generated once per installation) and `last_hlc` (saved on every write, loaded on startup; if the saved clock is ahead of system time, continue from the saved clock).
- [x] **P0-46** Add `test-support`: temp DB factory that creates, migrates, and seeds a database with one company, one device, one local admin user; fake clock; deterministic ID generator.
- [x] **P0-47** Draft `docs/sync-protocol.md` (design only): entities synced, outbox format, cursor semantics, conflict policy placeholder (field-level last-writer-wins by HLC with exceptions for financial documents; derived financial totals recomputed from append-only source events; aggregate-level optimistic concurrency on financial aggregates), tombstone retention and per-device acknowledged cursors with forced re-snapshot, fast-clock rejection recovery, blob sync by content hash.

#### 0.F Agent-native foundation (Command/Query Layer, agents, proposals, events)

- [x] **P0-48** `crates/app-commands` and `crates/agent-mcp` were already created in **P0-03**; do not recreate them. Fill in their `Cargo.toml` dependency declarations and wire dependency rules (**W-01**, **W-02**, **W-03**).
- [x] **P0-49** In `core-domain`, define `ActorType` (`human | agent | system`), `ActorId`, `ApprovalStatus` (`draft | pending_approval | approved | rejected`), and `ActorContext` as specified in **G-17**.
- [x] **P0-50** In `app-commands`, define the command framework: `Command` trait (typed input, typed output, `validate`, `authorize`, `execute`), `Query` trait, `CommandBus`/`QueryBus` that run every call with an `ActorContext`, and a registry mapping command names to handlers. Phase 0 registers named handlers with `validate` and `authorize`; typed input/output and `execute` on the trait are deferred to Phase 1.
- [x] **P0-51** Implement `dry_run` (**G-18**): commands execute inside a transaction/savepoint; in dry-run mode the result is a `Preview { changes: [field-level before/after], computed_totals, warnings, policy_outcome (allowed | requires_approval | denied), rollback_confirmed: true }`, and the transaction is rolled back.
- [x] **P0-52** Implement atomic rollback (**G-19**) and command batches (`CommandBatch`) that commit or roll back as one unit; return structured errors (`validation`, `forbidden`, `conflict`, `limit_exceeded`, `not_found`) with field paths.
- [x] **P0-53** Route the foundation writes (company, branch, local user, settings) through `app-commands` so the desktop UI uses the Command/Query Layer from the start. Company create/update/delete go through the command bus; branch, local user, settings, and the desktop UI wiring are deferred to Phase 1.
- [x] **P0-54** Implement idempotency (**G-26**): `idempotency_keys` table (`company_id, actor_id, key, request_hash, result_json, created_at`); same key + same payload returns stored result; same key + different payload is rejected.
- [x] **P0-55** Write migration `0002_agent_foundation.sql` (Phase 1 uses `0003_settings_and_backups.sql`, so migration numbers never collide) adding the actor/approval columns (**G-14**) to all foundation business tables and creating:
  - `agent_principals` (`id, company_id, name, description, kind (local_mcp|server_mcp|plugin), status (active|disabled|revoked), created_by_user_id, default_approval_mode (always_propose|propose_money|policy), + sync columns`)
  - `agent_credentials` (`id, agent_id, token_hash, label, created_at, last_used_at, expires_at NULL, revoked_at NULL`) — only hashes stored
  - `agent_scopes` (`id, agent_id, company_id, scope_key, effect (allow|deny), branch_id NULL, + sync columns`)
  - `agent_limits` (`id, agent_id, company_id, max_amount_per_proposal_minor NULL, max_amount_per_day_minor NULL, currency, max_calls_per_minute, max_calls_per_day, max_proposals_per_day, + sync columns`)
  - `agent_proposals` (`id, company_id, agent_id, command_name, command_input_json, preview_json, target_table NULL, target_id NULL, base_row_version NULL, base_versions_json (for every row the proposal read or wrote: table, row id, base hlc_ts, and content hash), amount_minor NULL, currency NULL, risk_class (low|money|outbound_message|destructive|permission), status (draft|pending_approval|approved|rejected|expired|superseded|applied|failed), submitted_at, decided_by_user_id NULL, decided_at NULL, decision_note NULL, applied_at NULL, applied_result_json NULL, expires_at NULL, idempotency_key NULL, + sync columns`)
  - `agent_proposal_events` (append-only: `id, proposal_id, event (created|submitted|approved|rejected|edited_by_human|applied|failed|expired), actor_type, actor_id, at, detail_json`)
  - `domain_events` (append-only: `seq INTEGER PRIMARY KEY AUTOINCREMENT, id, company_id, event_type, subject_table, subject_id, payload_json, actor_type, actor_id, hlc_ts, occurred_at`)
  - `agent_tool_calls` (append-only audit: `id, company_id, agent_id, transport, tool_name, args_hash, dry_run, outcome (ok|denied|error|proposal_staged), error_code NULL, proposal_id NULL, duration_ms, request_id, called_at`)
  - `agent_event_subscriptions` (`id, agent_id, company_id, event_types JSON, delivery (poll|ipc|webhook), endpoint NULL, secret_ref NULL, cursor_seq, is_active, + sync columns`)
- [x] **P0-56** Make `agent_proposal_events`, `domain_events`, and `agent_tool_calls` append-only with SQLite triggers (as for `change_log`).
- [x] **P0-57** Implement the approval policy engine in `app-commands` (agent edits to existing rows are staged without modifying the target row — see P0-58): classifies each command as `direct` (allowed for this actor) or `requires_approval`; for agents, default policy = queries allowed within scopes, low-risk non-money drafts allowed as `draft`, everything in **G-20** requires approval; human actors keep direct writes. Policy table documented in `docs/agent-architecture.md`.
- [x] **P0-58** Implement proposal staging: when policy returns `requires_approval`, store the command + dry-run preview in `agent_proposals` (status `pending_approval`) instead of applying it, and return `{ proposal_id, status, preview }` to the caller. For edits to an **existing** row, the pending change stays strictly inside `agent_proposals`: staging never changes the target row's `approval_status` or any other column, so an approved estimate/invoice remains in financial totals until approval applies the edit.
- [x] **P0-59** Implement proposal decisions as human-only commands: `proposal.approve` (re-validates against current data; if any row the proposal read or wrote changed since staging — compare the stored base `hlc_ts` and content hash of **every** row in `base_versions_json`, not the local `row_version`, which can match across devices with different content — mark `superseded` and require re-review; otherwise apply through the original command in one transaction and record `applied`), `proposal.reject` (with note), `proposal.edit_and_approve` (human adjusts input, re-runs dry run, then applies). Agent actors are refused (**G-23**).
- [x] **P0-60** Implement domain event emission (**G-24**) inside the UnitOfWork, and a query to read events after a cursor sequence.
- [x] **P0-61** Define the MCP tool contract in `agent-mcp` (transport-independent): tool naming `<domain>.<verb>`, JSON Schema for inputs/outputs, standard flags `dry_run` and `idempotency_key`, standard result envelope `{ ok, data | preview | proposal, warnings, error }`; MCP tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) on every tool; agent-proposal tools use the `agent_proposal.*` prefix so they are never confused with customer proposals (`proposal.*`); implement the registry and dispatch to `app-commands`. Do not start transports yet (Phase 1).
- [x] **P0-62** Implement agent authentication primitives: generate high-entropy tokens, store only hashes, constant-time compare; resolve token → agent principal → scopes/limits → `ActorContext`.
- [x] **P0-63** Implement scope, dollar-limit, and rate-limit checks for agents (**G-22**); exceeding a limit returns `limit_exceeded` (or escalates to `requires_approval` where policy says so) and is audited.
- [x] **P0-64** Write `docs/agent-architecture.md`: diagram of UI / MCP / API → Command/Query Layer → UnitOfWork; actor model; approval policy table; proposal lifecycle state diagram; threat notes (prompt injection via untrusted content, **G-25**).

### Automated Tests

- [x] **P0-T1** Unit: UUIDv7 ids are unique across 1,000,000 generations and sort by creation time when generated with increasing fake time.
- [x] **P0-T2** Unit/property: `Money` addition/subtraction is exact; splitting an amount into N parts sums back to the original for random amounts and N.
- [x] **P0-T3** Property: HLC encodings sort identically to (physical, logical, device) tuple order; HLC never decreases across local events even when the fake clock moves backwards.
- [x] **P0-T4** Unit: receiving a remote HLC advances the local HLC per the standard rules (table-driven cases).
- [x] **P0-T5** Integration: opening a new DB sets WAL and foreign_keys=ON (read back pragmas).
- [x] **P0-T6** Integration: migrations apply on an empty DB; re-running is a no-op; tampering with an applied migration's checksum fails loudly; a pre-migration backup file is created.
- [x] **P0-T7** Integration: inserting/updating a company row through the UnitOfWork creates matching `change_log` and `sync_outbox` rows; a forced failure after the business write rolls back all three.
- [x] **P0-T8** Integration: direct `UPDATE`/`DELETE` on `change_log` or `sync_outbox` payload columns is rejected by triggers.
- [x] **P0-T9** Integration: soft-deleted rows disappear from default queries and reappear after restore; both actions are logged.
- [x] **P0-T10** Integration: concurrent number allocation from two threads/connections yields unique sequential numbers.
- [x] **P0-T11** Integration: foreign key violation is rejected (proves foreign_keys=ON).
- [x] **P0-T12** Adapter tests: each doc-engine adapter round-trips its spike fixture; headless build has no egui dependency.
- [x] **P0-T13** `scripts/check-deps.sh` passes.
- [x] **P0-T14** Unit: `dry_run` of a foundation command returns a preview and leaves the database byte-for-byte logically unchanged (row counts, change_log, outbox, domain_events unchanged).
- [x] **P0-T15** Integration: a command that fails after partial writes rolls back business rows, change_log, outbox, proposals, and domain events; command batches are all-or-nothing.
- [x] **P0-T16** Integration: an agent command under approval policy creates a `pending_approval` proposal and does not change the target row; human approval applies it once; second approval is rejected.
- [x] **P0-T17** Integration: approving a proposal whose target changed since staging marks it `superseded` and does not apply.
- [x] **P0-T18** Security: agent principals cannot approve/reject proposals or change their own scopes/limits; out-of-scope tools are denied and audited.
- [x] **P0-T19** Unit: dollar and rate limits enforced at boundaries (exactly at limit allowed, one minor unit over blocked/escalated).
- [x] **P0-T20** Integration: idempotency key replay returns the original result; mismatched payload rejected.
- [x] **P0-T21** Integration: append-only triggers reject UPDATE/DELETE on `agent_proposal_events`, `domain_events`, `agent_tool_calls`.
- [x] **P0-T22** Integration: an agent proposes a price edit on an **approved** estimate and on an approved invoice; while pending, both keep `approval_status = 'approved'` and remain in financial totals; after approval the edit applies; after rejection the rows are unchanged.
- [x] **P0-T23** Integration: proposal staleness uses base HLC + content hash for every row read/written — a multi-row proposal (e.g. merge or conversion) whose secondary row changed is marked `superseded`; two devices with the same local `row_version` but different content are detected.
- [x] **P0-T24** Integration: partial unique indexes (`WHERE deleted_at IS NULL`) allow reusing a unique key after soft delete; `synchronous=FULL` read back on every connection.
- [x] **P0-T25** The **W-03** lint/grep test fails on a deliberately planted direct write in a desktop UI module and passes on the clean tree.
- [x] **P0-T26** Clean-clone build: fresh clone builds with `cargo build --locked` from `Cargo.lock` alone, with exactly one `egui` version from the mirrored patch.

### Phase Exit Gate

- [x] **P0-G1** `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, and `cargo test --workspace` all pass with zero warnings.
- [x] **P0-G2** The placeholder desktop binary runs and prints its version; the craft-probe spike window opens on the real desktop and screenshots at `1024×768`, `1280×800`, and `1400×900` are saved outside git, with Section 3.7 layout measurements recorded for the grid spikes; Phase 0.C Kill/Fallback Gate (P0-A09) outcome recorded.
- [x] **P0-G3** `docs/craft-libs-pin.md`, all `docs/craft-libs-api/*.md` for used crates (including `craft-ai-core`, `craft-ipc`, and MCP crates), `ADR-0001`, and `docs/agent-architecture.md` exist and match the pinned SHA.
- [x] **P0-G6** Agent permission-boundary tests P0-T14 … P0-T21 pass: dry-run leaves no trace, rollback is atomic, agent proposals require human approval, and agents cannot approve or escalate themselves.
- [x] **P0-G4** `docs/evidence/phase-0.md` lists every P0 checkbox with its verification evidence; blockers file lists any fallbacks.
- [ ] **P0-G5** All Phase 0 PRs (small, single-purpose) opened with evidence and merged to `main` after passing the merge gates in **P-31**.

---
## Phase 1 — Standalone Desktop Shell, Local SQLite Engine & Crash-Safe Backups

### Goal & Prerequisites

**Goal:** A real, installable-feeling standalone desktop application that opens with no server, creates or opens its local SQLite database, shows a navigable shell (navigation sidebar, dockable panels, command palette, settings), and protects data with crash-safe writes, automatic backups, integrity checks, and restore. It also ships the built-in **local MCP server** (stdio / `craft-ipc`) so a local AI agent such as Grok Bot can connect, the dockable **Agent Review Queue / Approval Inbox**, and local agent principal/scope management.

**Prerequisites:** Phase 0 exit gate passed.

### Crates / Files Created or Modified

- `apps/desktop-app` (real UI shell, Agent Review Queue panel, Agents settings), `crates/agent-mcp` (stdio + local IPC transports), `crates/app-commands`, `crates/ui-adapters`, `crates/files`, `crates/storage-sqlite`
- `docs/agent-connect-grok-bot.md`
- `migrations/sqlite/0003_settings_and_backups.sql` (backup catalog, if stored in DB; numbered after `0002_agent_foundation.sql` from Phase 0)
- `docs/adr/ADR-0002-local-data-locations.md`, `docs/evidence/phase-1.md`

### Implementation Checkboxes

#### 1.A Application startup & local data locations

- [x] **P1-01** Define OS-appropriate data locations (via the settings/platform adapter or a maintained dirs crate): data dir (database, blobs), config dir (settings TOML), cache dir, backups dir, logs dir. Document them per OS in `ADR-0002`.
- [x] **P1-02** Startup sequence: initialize logging (rolling file + stderr, no secrets), load settings, acquire a single-instance lock (lock file in data dir or craft-ipc if supported), open/create DB, run migrations (after backup), load device id and last HLC, then open the window.
- [x] **P1-03** If a second instance is launched, focus the existing window if possible, otherwise show a message and exit; never open the same DB from two UI instances for writing without coordination (SQLite handles locking, but UX must avoid confusion).
- [x] **P1-04** First-run wizard: company name, default currency, time zone, local admin display name; creates the `companies` row, the local admin `local_users` row, and default `number_sequences` (job, estimate, proposal, invoice, PO, work order, change order) in one transaction.
- [x] **P1-05** Startup failure handling: if the DB cannot be opened or migrated, show a recovery screen offering: retry, restore from backup, open data folder, export diagnostics. Never delete or recreate the DB automatically.
- [x] **P1-06** Detect unclean shutdown (a `running.lock` marker written at start and removed at clean exit) and run an integrity check on next start.

#### 1.B Local SQLite engine hardening

- [x] **P1-07** WAL checkpoint policy: passive checkpoint periodically and on clean exit; truncate checkpoint after large imports.
- [x] **P1-08** Run `PRAGMA integrity_check` on demand (Tools → Database Health) and quick_check at startup after unclean shutdown; show results in UI and log.
- [x] **P1-09** Separate read connections (pool of read-only connections) from the single writer connection/queue so UI reads never block behind long writes; all writes serialized through one writer task.
- [x] **P1-10** Keep the UI thread responsive: run DB work on background tasks and deliver results to the UI via channels; show progress for operations longer than ~300 ms.
- [x] **P1-11** Add a query timing log (debug level) and a slow-query warning threshold (e.g. 50 ms) used later to verify the sub-50 ms search target.

#### 1.C Crash-safe files & blob store

- [x] **P1-12** Implement content-addressed blob store in `files`: blobs stored at `blobs/<sha256[0..2]>/<sha256>`, written via `AtomicFileWriter`; returns `BlobRef { sha256, size, mime }`.
- [x] **P1-13** Add `blobs` and `attachments` tables (migration 0003) with sync columns: `blobs(sha256, size, mime, created_at)` (content is immutable, so no updates), `attachments(id, company_id, owner_table, owner_id, blob_sha256, file_name, kind, + sync columns)`. Attachment metadata syncs; blob bytes sync by hash later (Phase 9).
- [x] **P1-14** Deduplicate identical files by hash; reference-count logically via attachments.
- [x] **P1-15** Verify stored blob hash on read for critical documents (signed PDFs) and report corruption.

#### 1.D Backups & restore

- [x] **P1-16** Implement backup using SQLite's online backup API (consistent snapshot while the app runs), written atomically into the backups dir with timestamped name; include a manifest JSON (app version, schema version, sha256 of DB, blob count).
- [x] **P1-17** Backup blobs incrementally (copy only blobs missing in the backup store) or create a zip archive option containing DB + blobs; the manifest lists every attachment/blueprint blob SHA-256 referenced by the backed-up DB.
- [x] **P1-18** Automatic backups: on schedule (default daily), before migrations, and before restore; retention policy (default keep 7 daily, 4 weekly, 12 monthly), configurable.
- [x] **P1-19** Manual "Back Up Now" and "Restore…" actions in the UI; restore verifies manifest hash, makes a safety backup of the current DB and blobs first, closes connections, swaps **both the DB and the attachment/blueprint blobs** atomically (from the incremental blob store or zip), verifies every restored blob's SHA-256 against the manifest and against `attachments`/document references, reports missing or corrupt blobs, and restarts the app.
- [x] **P1-20** Optional backup encryption at rest (passphrase-derived key) — design the interface now; implement if a vetted library is chosen, otherwise record as deferred in blockers.
- [x] **P1-21** Export all data: full JSON export and per-table CSV export, plus a raw SQL dump, for data-ownership guarantee (Domain 12).

#### 1.E Desktop shell & navigation

- [x] **P1-22** Main window: left navigation sidebar with sections (Dashboard, Leads, Clients, Jobs, Estimates, Schedule, Subcontractors, Purchasing, Time, Costing, Billing, Documents, Settings) — sections not yet built are **hidden** (never shown as disabled "Coming in Phase N" placeholders; **U-14**) and appear when their phase ships.
- [x] **P1-23** Top bar: global search box (wired in Phase 2), company switcher (wired in Phase 2), sync status indicator (shows "Standalone" until Phase 9), theme toggle.
- [x] **P1-24** Dockable/tabbed panels through the shell adapter, with layout persistence per user; "Reset layout" command.
- [x] **P1-25** Multi-window support if the shell adapter supports it (e.g. open a Job in a separate window); otherwise record limitation and use tabs. After the Phase 0 multi-monitor spike (P0-A07), specify window-restore coordinates, recovery when a monitor is unplugged, per-user saved layouts, and a multi-monitor FPS budget.
- [x] **P1-26** Native menus (File, Edit, View, Tools, Help) and keyboard shortcuts: Ctrl/Cmd+K command palette, Ctrl/Cmd+F search, Ctrl/Cmd+, settings, Ctrl/Cmd+N new record in current section, Esc closes dialogs. Help menu includes a **keyboard shortcuts reference** covering grids (estimating, AR aging, invoices, sub pay runs) and Review Queue triage keys.
- [x] **P1-27** Command palette listing all commands with shortcuts; fuzzy match.
- [x] **P1-28** Settings screen persisted through the settings adapter (TOML, atomic save): theme (light/dark/system), UI scale, date format, currency display, backup schedule/retention, data folder (read-only display), logging level.
- [x] **P1-29** Unsaved-changes guard on quit and on closing editors (quit adapter or equivalent): Save / Discard / Cancel.
- [x] **P1-30** Light/dark themes using the theme adapter; respect OS theme when set to system.
- [x] **P1-31** Global error handling: user-facing error toasts/dialogs with a short message and "Copy details"; full error with context goes to logs; panics are caught by a panic hook that writes a crash report file and attempts an emergency WAL checkpoint.
- [x] **P1-32** About dialog: app version, build commit, schema version, craft-libs pinned SHA, licenses (including MIT/Apache-2.0 notice for craft-libs).
- [x] **P1-33** Status bar: DB path, DB size, last backup time, schema version.
- [x] **P1-34** Accessibility basics: visible focus indicators with 0px layout shift, full keyboard navigation of sidebar, docked panels, and forms, scalable UI, sufficient contrast in both themes, AccessKit names for grid cells (**U-15**).

#### 1.F UI automation harness

- [x] **P1-35** Create `scripts/ui-smoke` that launches the compiled desktop app against a temp data dir, drives it through the automation bridge (if P0-24 confirmed support) or an OS-level automation fallback, and captures screenshots of: first-run wizard, dashboard, settings, backup screen.
- [x] **P1-36** Make the app accept `--data-dir <path>` and `--automation` flags for testing so smoke tests never touch real user data (development/test builds only; see P1-60).
- [x] **P1-60** Restrict `--automation` and `--data-dir` to development/test builds (compile-time feature or `debug_assertions`); in release builds they are rejected or ignored (no-op) and logged, so a shipped app cannot be pointed at another data folder or driven remotely.
- [x] **P1-61** Add a **dev-only egui layout probe** (compiled only in dev/test builds, stripped from release) that exports widget rects, text rects, and clip rects per frame to JSON, and a checker that computes the Section 3.7 measurements (8px grid, column widths/gaps, header/cell alignment, overflow, truncation, scrollbar visibility, fit-scale) at `1024×768`, `1280×800`, and `1400×900`.
- [x] **P1-62** Supplement the probe with `egui_kittest` (or equivalent headless egui test harness) layout tests, and verify against real-window screenshots of the compiled binary (pixel checks for overflow and scrollbar visibility), because headless layout can differ from the real window.
- [x] **P1-63** Add a desktop UI gate checklist used by every UI PR: 3 gate sizes, UI scale (P1-28), light/dark themes, hover and focus states, overflow, print/PDF output.

#### 1.G Built-in local MCP server for agents

- [x] **P1-37** Implement the **stdio transport** in `agent-mcp` using the MCP crate(s) proven in P0-A03 (or a documented fallback JSON-RPC stdio loop): MCP initialization/lifecycle, `tools/list`, `tools/call`, `resources/list`, `resources/read`, ping; strict separation of protocol output on stdout and logs on stderr.
- [x] **P1-38** Add a desktop launch mode `contractor-app --mcp-stdio` (name per app binary) that runs headless as an MCP stdio server for agents that spawn MCP servers as child processes; it opens the same local database through the single-instance rules (if the GUI instance is running, the stdio bridge forwards to it over local IPC instead of opening a second writer).
- [x] **P1-39** Implement the **local IPC transport** using `craft-ipc` if P0-A02 confirmed it fits (token auth, discovery, local socket); otherwise use a local socket/named pipe with a token file readable only by the current OS user. Carry MCP/JSON-RPC messages over it.
- [x] **P1-40** Local MCP is **off by default**; enable it in Settings → Agents. When enabled, the GUI instance hosts the IPC endpoint; show status (running/stopped, connected agents).
- [x] **P1-41** Authenticate every local agent connection with its agent token (P0-62); unauthenticated or revoked tokens are rejected and audited. Restrict IPC endpoint permissions to the current OS user.
- [x] **P1-42** Foundation MCP tools/resources: `system.describe` (app version, schema version, capabilities), `schema.list_entities`, `schema.describe_entity` (fields, types, allowed values), `events.list` (read `domain_events` after a cursor, filtered by subscription), `agent_proposal.list_mine` / `agent_proposal.get` (an agent can see status of its own agent proposals; prefixed `agent_proposal.` to distinguish them from customer proposals, whose tools use `proposal.`), `changes.preview` (generic dry run wrapper). Document them in `docs/mcp-tools.md` with JSON Schemas.
- [x] **P1-43** Enforce message size limits, timeouts, and per-agent rate limits on both transports; malformed JSON-RPC returns standard errors without crashing the app.
- [x] **P1-44** Write `docs/agent-connect-grok-bot.md`: how an external agent connects locally (stdio command, IPC endpoint discovery, token setup by a human admin), example tool listing/call transcripts captured from the real app, and the approval behavior agents should expect.
- [x] **P1-64** MCP tool metadata on local transports: publish tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) for every tool; query tools are read-only, proposal tools are non-destructive staging. Use MCP Elicitation only where a human confirmation inside the agent client adds safety, never as a substitute for Review Queue approval. Document the protocol versions supported.

#### 1.H Agent Review Queue / Approval Inbox

- [x] **P1-45** Add a dedicated dockable panel **Agent Review Queue** to the desktop shell (sidebar entry + command palette command + shortcut), with badge showing the count of `pending_approval` proposals.
- [x] **P1-46** Queue list: filters by status, agent, risk class, entity, date; columns: submitted time, agent, command, target record, amount (if money), risk class, status, **staleness** ("target changed since staging") and **expiry**; decided rows show approver + timestamp. Keyboard triage with exact, non-repeating shortcuts shown on controls without repeating key caps: `J`/`K` next/previous, `A` Approve, `R` Reject, `E` Edit, `O` open target (e.g. label "A Approve", never "Y Y").
- [x] **P1-47** Proposal detail: agent name, command and input, dry-run preview with a standardized **aligned before/after diff** (same layout for every proposal type) including before/after totals, computed totals, warnings, policy reason approval is required, links to affected records, **data provenance/citations** (which records, documents, or messages the agent used) and the **G-25 untrusted-content flag** shown right beside the diff, and a reversibility label ("Reversible — Undo available" or "Irreversible") before approval.
- [x] **P1-48** Actions: **Approve**, **Reject** (note required for money/destructive), **Edit & approve** (opens input in editable form, re-runs dry run, shows updated preview). One-click approve is allowed **only** for `risk_class = low`; money-moving, outbound-message, destructive, and permission proposals require an explicit **confirm dialog** showing the exact amount, recipient, or affected record before execution. Approve re-validates all base versions (P0-59); if superseded, show the new state and offer "Re-run preview". Where the domain allows, applied proposals offer **Undo / reverse** (a new reversing command, audited).
- [x] **P1-49** Bulk approve applies strictly to proposals with `risk_class = low`; money, outbound-message, destructive, and permission proposals always require individual review. After a bulk action, show which selected items were excluded and why.
- [x] **P1-50** Proposal history tab showing `agent_proposal_events`; applied proposals link to the resulting change_log entries, and records changed by an approved proposal link back to the originating proposal.
- [x] **P1-51** Desktop notifications/toasts when a new proposal arrives while the app is open; optional OS notification.
- [x] **P1-52** Expiry: pending proposals older than a configurable period (default 14 days) become `expired` and cannot be approved without re-staging.

#### 1.I Local agent principal & scope management

- [x] **P1-53** Settings → Agents screen: list agent principals; **Add agent** (name, description), which generates a token shown **once** with copy button; token stored only as hash.
- [x] **P1-54** Per-agent scopes editor: per entity read / propose / draft permissions, field-level visibility (e.g. hide margins and pay rates), company/branch limits.
- [x] **P1-55** Per-agent limits editor: max amount per proposal, max amount per day, calls per minute/day, proposals per day.
- [x] **P1-56** Disable, re-enable, rotate token, and revoke agent; revocation takes effect immediately for open connections.
- [x] **P1-57** Agent activity log view: tool calls with outcome, dry-run flag, proposal links, denials; filters by agent and date; export CSV.
- [x] **P1-58** Only human admins can manage agents; agent principals cannot call agent-management commands (enforce in Command/Query Layer).
- [x] **P1-59** Seed no default agent; the first-run wizard mentions Settings → Agents without enabling anything.

### Automated Tests

- [x] **P1-T1** Integration: first-run creates company, admin user, sequences; second launch skips wizard.
- [x] **P1-T2** Integration: blob store writes atomically, deduplicates identical content, and detects corruption on read when bytes are altered.
- [x] **P1-T3** Integration: online backup produces a DB that opens, passes integrity_check, and contains the same row counts.
- [x] **P1-T4** Integration: restore replaces the DB **and** blobs, keeps a safety backup, data and attachments match the backup, and a missing or altered blob is detected by SHA-256 verification.
- [x] **P1-T5** Integration: retention policy deletes only backups beyond policy and never the newest backup.
- [x] **P1-T6** Chaos: kill the process during repeated writes (loop of insert transactions) N times; on restart integrity_check passes and all committed transactions are present.
- [x] **P1-T7** Integration: JSON/CSV/SQL export produces files whose row counts match the DB.
- [x] **P1-T8** Unit: settings round-trip through TOML; corrupt settings file is recovered from backup copy or defaults without crashing.
- [x] **P1-T9** UI smoke: app launches with `--data-dir`, first-run wizard completes via automation, dashboard visible, clean exit (exit code 0).
- [x] **P1-T10** Integration: spawn the real binary with `--mcp-stdio` against a temp data dir, perform MCP initialization, list tools, call `system.describe` and `schema.list_entities`; verify responses match documented schemas.
- [x] **P1-T11** Integration: local IPC client connects with a valid token; invalid/revoked tokens rejected; endpoint not accessible to other OS users where testable.
- [x] **P1-T12** Integration: stdio bridge forwards to a running GUI instance; database is not opened by two writers.
- [x] **P1-T13** Security: with local MCP disabled, no endpoint is listening; agent-management commands refused for agent actors.
- [x] **P1-T14** UI smoke: create agent → copy token → agent stages a test proposal via MCP → proposal appears in Agent Review Queue → Approve applies it → history shows events. Screenshots.

### Phase Exit Gate

- [x] **P1-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P1-G2** The real compiled desktop app launches standalone (no server, no network), completes first-run, navigates all shell areas, changes theme, backs up and restores (DB + blobs), and exits cleanly — measurable UI gate per **P-34**: screenshots at `1024×768`, `1280×800`, and `1400×900` (light/dark, hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**), proof kept out of git.
- [x] **P1-G3** Database file confirmed in WAL mode (`-wal`/`-shm` files present while open) and located in the documented data dir, not on a network share.
- [x] **P1-G5** Agent safety gate: a real local agent connection (stdio and IPC) works against the compiled app; unauthenticated calls are rejected; agent-staged proposals appear in the Agent Review Queue and change nothing until a human approves; transcripts saved as evidence.
- [ ] **P1-G4** Evidence log `docs/evidence/phase-1.md` complete; all Phase 1 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 2 — Multi-Company CRM, Sites/Properties, Jobs Backbone & Full-Text Search

### Goal & Prerequisites

**Goal:** Deliver Domain 1 (Leads, CRM & Client Management) and the Jobs backbone, with multi-company isolation, duplicate detection, lead pipelines, tasks/follow-ups, a communication timeline, and sub-50 ms full-text search — all on the local SQLite database and sync-ready.

**Prerequisites:** Phase 1 exit gate passed.

### Crates / Files Created or Modified

- `crates/core-domain` (crm, jobs modules), `crates/storage-sqlite` (repositories, FTS), `apps/desktop-app` (CRM and Jobs screens), `crates/ui-adapters` (grid adapter usage)
- `migrations/sqlite/0004_crm.sql`, `0005_jobs.sql`, `0006_search_fts.sql`
- `fixtures/seed/crm_100k.sql` or a generator for performance tests
- `docs/schema/crm.md`, `docs/schema/jobs.md`, `docs/evidence/phase-2.md`

### Implementation Checkboxes

#### 2.A Schema — accounts, sites, contacts

- [x] **P2-01** `accounts` (clients/organizations): `id, company_id, parent_account_id NULL, account_type (homeowner|commercial_gc|property_manager|business|other), name, legal_name, phone_raw, phone_e164, email_normalized, billing_address fields, lead_source_id NULL, status, notes, custom_values JSON, + sync columns`. Parent hierarchy supports Parent Company → child accounts; prevent cycles (application check).
- [x] **P2-02** `sites` (properties): `id, company_id, account_id, name, address_line1, address_line2, city, region, postal_code, country, address_normalized, latitude NULL, longitude NULL, gate_code/access notes (sensitive flag), custom_values, + sync columns`.
- [x] **P2-03** `contacts`: `id, company_id, account_id NULL, first_name, last_name, title, phone_raw, phone_e164, mobile_e164, email_normalized, preferred_channel, custom_values, + sync columns`; `site_contacts` link table (site_id, contact_id, role).
- [x] **P2-04** `lead_sources`: `id, company_id, name, cost_model (none|per_lead|monthly), monthly_cost_minor NULL, + sync columns`.
- [x] **P2-05** Normalization helpers in `core-domain`: phone → E.164 (default country from company settings), email → trimmed lowercase, street address → normalized form (lowercase, collapse whitespace, standard abbreviations st/street, ave/avenue, unit/apt/#), Unicode normalization.
- [x] **P2-06** Indexes: `(company_id, phone_e164)`, `(company_id, email_normalized)`, `(company_id, address_normalized)`, `(company_id, name)` for duplicate detection and lookups.

#### 2.B Schema — leads & pipelines

- [x] **P2-07** `pipelines` (`id, company_id, name, entity (lead), is_default, + sync`) and `pipeline_stages` (`id, company_id, pipeline_id, name, sort_order, stage_kind (open|won|lost), probability_pct, stale_after_days NULL, + sync`). Seed a default pipeline: New → Contacted → Site Visit Scheduled → Estimating → Proposal Sent → Won / Lost.
- [x] **P2-08** `leads`: `id, company_id, pipeline_id, stage_id, account_id NULL, contact_id NULL, site_id NULL, title, lead_source_id NULL, estimated_value_minor NULL, currency, owner_user_id NULL, next_action_at NULL, lost_reason NULL, won_job_id NULL, custom_values, + sync`.
- [x] **P2-09** `lead_stage_history`: append-only record of stage changes (`lead_id, from_stage_id, to_stage_id, changed_at, changed_by`) for funnel and lead-source ROI reporting.
- [x] **P2-10** `tasks`: `id, company_id, title, description, due_at, assigned_user_id, related_table, related_id, status (open|done|cancelled), priority, task_kind (follow_up|site_visit|general), + sync`.
- [x] **P2-11** `appointments` (site visits): `id, company_id, lead_id NULL, job_id NULL, site_id, starts_at, ends_at, assigned_user_id, notes, status, + sync`.
- [x] **P2-12** `communications`: `id, company_id, channel (call|email|sms|meeting|note), direction (in|out|internal), subject, body, occurred_at, account_id NULL, contact_id NULL, lead_id NULL, job_id NULL, external_message_id NULL, + sync`. Timeline queries pin entries to both client and job.

#### 2.C Schema — jobs backbone

- [x] **P2-13** `jobs`: `id, company_id, branch_id NULL, job_number (human-readable, unique per company among non-deleted rows via partial unique index WHERE deleted_at IS NULL, G-30), name, account_id, site_id NULL, primary_contact_id NULL, job_type, status (lead|estimating|proposed|contracted|scheduled|in_progress|punch|complete|closed|cancelled), project_manager_user_id NULL, estimator_user_id NULL, start_date NULL, end_date NULL, contract_value_minor DEFAULT 0, currency, description, custom_values, + sync`. Status transitions validated by a simple built-in state table now; replaced by configurable state machines in Phase 7.
- [x] **P2-14** `job_contacts` (job_id, contact_id, role) and `job_team` (job_id, user_id, role).
- [x] **P2-15** `cost_codes` catalog: `id, company_id, code, name, parent_id NULL, csi_division NULL, cost_type (labor|material|subcontract|equipment|other), + sync`; seed a generic starter list (overridden by trade packs in Phase 7).
- [x] **P2-16** Convert lead → job: from a Won lead, create job (and account/site/contact if missing) in one transaction, link `won_job_id`, copy communications links.
- [x] **P2-17** Multi-company: company switcher lists companies and is **hidden whenever only one company exists** (e.g. a single company in standalone mode); every query is scoped by active `company_id`; repositories require a `CompanyScope` argument so unscoped queries cannot be written by accident.

#### 2.D Duplicate detection

- [x] **P2-18** On create/edit of account or contact, check duplicates by normalized phone, email, and site address within the company; show a non-blocking warning listing matches with "Use existing" / "Create anyway".
- [x] **P2-19** Duplicate review screen listing candidate groups; merge tool that re-points contacts, sites, leads, jobs, communications to the surviving record and soft-deletes the duplicate, all in one transaction and logged.

#### 2.E Full-text search

- [x] **P2-20** Create FTS5 virtual tables (e.g. `search_index`) with columns `entity_table, entity_id, company_id, title, body`, tokenizer `unicode61 remove_diacritics 2`, prefix indexes.
- [x] **P2-21** Keep the index current via triggers or via the UnitOfWork write path (choose one, document it); soft-deleted rows are removed from the index; restore re-adds them.
- [x] **P2-22** Index accounts, contacts, sites, leads, jobs, communications notes; later phases add estimates, documents, etc.
- [x] **P2-23** Global search (Ctrl/Cmd+F and top bar): results grouped by entity type, keyboard navigation, Enter opens record, company-scoped, excludes deleted.
- [x] **P2-24** Search supports prefixes, multiple terms (AND), quoted phrases, and phone-number search regardless of formatting.
- [x] **P2-25** "Rebuild search index" maintenance command.

#### 2.F CRM & Jobs UI

- [x] **P2-26** Clients list: virtualized grid (grid adapter) with sortable/filterable columns, saved column layouts, multi-select, keyboard navigation, CSV export.
- [x] **P2-27** Client detail: header with key info; tabs for Sites, Contacts, Leads, Jobs, Timeline, Tasks, Files (files in Phase 5/documents), custom fields (Phase 7).
- [x] **P2-28** Account hierarchy view: parent company → sites → contacts → jobs tree.
- [x] **P2-29** Leads: Kanban board by stage (drag card to change stage; keyboard alternative: move menu) and dense table view; toggle persists per user.
- [x] **P2-30** Lead detail: stage, source, value, owner, next action, linked records, timeline, convert-to-job button when Won.
- [x] **P2-31** Lead source ROI report: leads, wins, win rate, won value, cost per lead/win by source and date range.
- [x] **P2-32** Tasks/follow-up queue: "My tasks", "Overdue", "Due today", "Site visits this week"; quick complete.
- [x] **P2-33** Stale-lead reminders (evaluated in the company time zone with DST rules, **G-28**): background check on startup and hourly flags leads with no activity longer than stage `stale_after_days`; creates follow-up tasks (idempotent: no duplicate open stale task per lead).
- [x] **P2-34** Communication timeline entry form (log call/email/note) available from client, lead, and job screens.
- [x] **P2-35** Jobs list grid with filters (status, PM, client, date range) and Job detail shell with tabs (Overview, Estimates, Proposal, Schedule, Execution, Subs, Costs, Billing, Documents, Timeline) — tabs for features not yet built are hidden (**U-14**).
- [x] **P2-36** Forms: inline validation with field-level messages, required fields marked, Enter/Tab navigation, Esc cancel with unsaved-change guard.
- [x] **P2-37** Undo for destructive UI actions where feasible (soft delete → "Undo" toast for 10 seconds restores).
- [x] **P2-38** CSV import for clients/contacts with column mapping, preview, duplicate warnings, and per-row error report; import runs in one transaction per batch.
- [x] **P2-39** Dashboard widgets: open leads by stage, follow-ups due, active jobs count, recent activity.
- [x] **P2-48** **Existing-data import for existing companies:** CSV and JSON import for existing **jobs, estimates (with lines), and history** (communications, stage history, job status history), not just clients/contacts — column/field mapping, preview, validation, duplicate warnings, reference resolution to imported clients/sites, per-row error report, original human-readable numbers preserved, dry-run before commit, one transaction per batch, and a rollback-by-import-batch option. Required before real production use.

#### 2.G Agent tools, dry-run previews & domain events (CRM & Jobs)

- [x] **P2-40** MCP query tools: `crm.search` (accounts/contacts/sites/leads/jobs, company-scoped, permission-filtered), `crm.get_account`, `crm.get_contact`, `crm.list_leads` (by pipeline/stage/owner/stale), `jobs.get`, `jobs.list`, `crm.timeline` (communications pinned to client/job). Each publishes its JSON Schema.
- [x] **P2-41** MCP proposal tools with `dry_run`: `crm.propose_account`, `crm.propose_contact`, `crm.propose_site`, `crm.propose_lead`, `crm.propose_stage_change`, `crm.propose_task` (follow-up), `crm.propose_log_communication`, `jobs.propose_create`, `jobs.propose_status_change`. Dry run returns duplicate warnings, validation errors, and before/after diffs.
- [x] **P2-42** Duplicate detection is exposed to agents: `crm.check_duplicates` returns candidate matches so agents propose merges only as `crm.propose_merge` (always requires human approval).
- [x] **P2-43** Lead → job conversion by agents is staged as `leads.propose_convert_to_job` (approval required).
- [x] **P2-44** Domain events: `lead.created`, `lead.stage_changed`, `lead.stale` (emitted once per stale episode by the stale-lead check), `lead.won`, `lead.lost`, `task.overdue`, `job.created`, `job.status_changed`, `account.duplicate_detected`. Payloads include ids, names needed for context, and timestamps; no hidden fields for the subscribing agent's permissions.
- [x] **P2-45** Agent-drafted follow-up messages (email/SMS text for stale leads) are stored as communication drafts linked to a proposal; nothing is sent (sending exists only from Phase 10 and still requires approval).
- [x] **P2-46** Review Queue rendering for CRM proposals: show duplicate candidates and stage changes clearly; approving applies via the same commands the UI uses.
- [x] **P2-47** Agent-created drafts show an "Agent draft" badge in CRM lists and are excluded from pipeline counts/ROI until approved (per **G-15** policy for non-money drafts: visible but flagged).

### Automated Tests

- [x] **P2-T1** Unit: phone/email/address normalization table tests (formatting variants map to the same normalized value).
- [x] **P2-T2** Integration: duplicate detection finds matches across phone, email, address; merge re-points all references and logs changes.
- [x] **P2-T3** Integration: every CRM/job table write produces outbox + change_log entries (sync-ready invariant).
- [x] **P2-T4** Integration: company scoping — records of company A never appear in company B lists, search, or duplicate checks.
- [x] **P2-T5** Integration: lead stage changes append history; converting a Won lead creates a linked job atomically.
- [x] **P2-T6** Integration: FTS stays consistent after insert, update, soft delete, restore, and merge.
- [x] **P2-T7** Performance: with 100,000 contacts + 50,000 sites + 20,000 jobs generated synthetically, p95 global search latency < 50 ms on the CI/dev machine (record hardware); list first page < 50 ms.
- [x] **P2-T8** Integration: stale-lead job is idempotent across repeated runs.
- [x] **P2-T9** Integration: CSV import with bad rows reports errors and does not partially corrupt data.
- [x] **P2-T10** UI smoke: create client → add site and contact → create lead → move through stages on Kanban → mark Won → convert to job → find job via global search. Screenshots at each step.
- [x] **P2-T11** MCP: CRM query tools return company-scoped, permission-filtered results; hidden fields never appear.
- [x] **P2-T12** MCP: `dry_run` of each CRM proposal tool returns a preview and persists nothing except audit.
- [x] **P2-T13** MCP: stale-lead check emits `lead.stale` once per episode; agent drafts a follow-up → proposal pending → human approves → task created with `actor_type = agent` and approver recorded.
- [x] **P2-T14** Security: agent cannot change lead stage or merge accounts directly; attempts are staged or denied per policy and audited.
- [x] **P2-T15** Integration: jobs/estimates/history CSV+JSON import (P2-48) preserves numbers and references, reports bad rows, and dry run persists nothing; re-import does not duplicate.

### Phase Exit Gate

- [x] **P2-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P2-G2** Real compiled app run-through of P2-T10 scenario with screenshots saved; search performance numbers recorded. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P2-G3** Restart the app and confirm all created data persists; backup/restore still works with the new schema.
- [x] **P2-G5** Agent safety gate: CRM/Jobs MCP tools pass P2-T11 … P2-T14; a real MCP client run against the compiled app is captured (transcript) showing dry-run preview, staged proposal, and human approval in the Review Queue.
- [ ] **P2-G4** Evidence log complete; Phase 2 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 3 — Estimating, Assemblies, Pricebooks & 2D PDF/DXF/DWG Plan Takeoffs

### Goal & Prerequisites

**Goal:** Deliver Domain 2 (Estimating, Pricebooks & Takeoffs): a spreadsheet-fast estimating grid, WBS/cost codes and phases, reusable assemblies, live pricebooks, markup vs margin, Good-Better-Best options, formula cells, and 2D takeoff on PDF/DXF/DWG plans linked to estimate lines. Include one-click conversion from an approved estimate into a job budget skeleton (completed financially in Phase 6) plus draft material POs and sub work orders (completed in Phases 5–6).

**Prerequisites:** Phase 2 exit gate passed.

### Crates / Files Created or Modified

- `crates/formula` (new), `crates/takeoff` (new), `crates/doc-engine` (PDF raster + CAD adapters), `crates/core-domain` (estimating), `crates/storage-sqlite`, `apps/desktop-app`
- `migrations/sqlite/0007_catalog_pricebooks.sql`, `0008_estimates.sql`, `0009_takeoff.sql`
- `fixtures/plans/` (sample PDF, DXF, DWG plans with known dimensions)
- `docs/schema/estimating.md`, `docs/formula-language.md`, `docs/evidence/phase-3.md`

### Implementation Checkboxes

#### 3.A Formula language (foundation for formula cells and Layer 4)

- [x] **P3-01** Create `crates/formula`: tokenizer, Pratt/recursive-descent parser, AST, type checker, evaluator. Grammar documented in `docs/formula-language.md`.
- [x] **P3-02** Types: number (decimal), quantity with unit, money, boolean, text, date. Unit arithmetic: length × length = area; reject incompatible units with a clear error.
- [x] **P3-03** Operators: `+ - * / ^`, comparisons, `and/or/not`; functions: `ceil, floor, round(x, n), min, max, abs, if(cond, a, b), lookup(table, key), convert(qty, unit)`.
- [x] **P3-04** Variables resolve from a context (estimate parameters, takeoff measurements, custom fields) supplied by the caller; unknown variable → error value shown in cell, never a panic.
- [x] **P3-05** Sandbox limits: max expression length, max AST depth, max evaluation steps, no I/O, no loops beyond bounded table lookups.
- [x] **P3-06** Spreadsheet-style cell references for estimate grids (e.g. `[qty] * [unit_cost]` within a row; named parameters across rows); detect circular references and report the cycle.
- [x] **P3-07** Deterministic evaluation order via dependency graph (topological sort).

#### 3.B Catalog, pricebooks & rates

- [x] **P3-08** `catalog_items`: `id, company_id, sku, vendor_id NULL, name, description, item_kind (material|labor|equipment|subcontract|other), unit, cost_codes default, custom_values, + sync`.
- [x] **P3-09** `pricebooks` (`id, company_id, name, branch_id NULL, client_tier NULL, currency, effective_from, effective_to NULL, version, + sync`) and `pricebook_entries` (`id, company_id, pricebook_id, catalog_item_id, unit_cost_minor, unit_price_minor NULL, waste_pct, effective_from, + sync`). Versioned rate cards: editing creates a new version or effective-dated entry; estimates snapshot prices at time of use.
- [x] **P3-10** `labor_rates`: `id, company_id, trade, base_rate_minor, burden_pct, billable_rate_minor, effective_from, + sync`. Burdened labor cost = base × (1 + burden_pct).
- [x] **P3-11** `assemblies` (`id, company_id, code, name, unit, parameter_schema JSON, + sync`) and `assembly_components` (`id, company_id, assembly_id, catalog_item_id NULL, nested_assembly_id NULL, quantity_formula, waste_pct, cost_code_id, + sync`). Example: "Interior repaint per sq ft" = primer + 2 coats + masking + labor hours, driven by parameter `area_sqft`.
- [x] **P3-12** Nested assemblies allowed with cycle detection and max depth (e.g. 5).
- [x] **P3-13** Vendors minimal table for pricebook sourcing: `vendors (id, company_id, name, contact fields, + sync)` — extended in Phase 5/6.

#### 3.C Estimates schema

- [x] **P3-14** `estimates`: `id, company_id, job_id, estimate_number, version, status (draft|sent|approved|rejected|superseded), pricebook_id, pricing_mode (markup|margin), default_markup_pct, default_margin_pct, tax_rate, overhead_pct, contingency_pct, subtotal_minor, tax_minor, total_minor, currency, notes, custom_values, + sync`.
- [x] **P3-15** `estimate_sections` (WBS/phases): `id, company_id, estimate_id, parent_id NULL, code, name, sort_order, cost_code_id NULL, + sync`.
- [x] **P3-16** `estimate_lines`: `id, company_id, estimate_id, section_id, sort_order, line_kind (item|assembly|assembly_component|text|subtotal), catalog_item_id NULL, assembly_id NULL, description, quantity (decimal text), unit, quantity_formula NULL, unit_cost_minor, waste_pct, markup_pct NULL, margin_pct NULL, unit_price_minor, extended_cost_minor, extended_price_minor, cost_code_id NULL, option_group_id NULL, is_optional, taxable, tax_treatment_override NULL, takeoff_measurement_id NULL, price_snapshot_at, + sync`.
- [x] **P3-17** `estimate_option_groups` for Good-Better-Best and alternates: `id, company_id, estimate_id, name, selection_mode (single|multi), + sync`; `estimate_options` (`id, group_id, name, tier (good|better|best|alternate), is_selected, + sync`).
- [x] **P3-18** `estimate_parameters`: named inputs (`area_sqft`, `linear_ft_trim`) usable by formulas; may be linked to takeoff measurements.
- [x] **P3-19** Estimate versioning: "Create revision" copies the estimate to version+1 and marks the prior version superseded; approved versions are immutable (edits require a new revision).

#### 3.D Pricing math

- [x] **P3-20** Markup mode: `price = cost × (1 + markup_pct)`. Margin mode: `price = cost / (1 − margin_pct)`; reject margin ≥ 100%. Provide toggle that preserves price and recomputes the other percentage.
- [x] **P3-21** Quantity with waste: `qty_with_waste = quantity × (1 + waste_pct)`; extended cost = qty_with_waste × unit_cost (rounded at line total).
- [x] **P3-22** Totals: section subtotals → estimate subtotal → overhead → contingency → tax (on taxable lines) → total; document order and rounding points.
- [x] **P3-63** **Construction tax engine.** Replace the flat `taxable` boolean as the sole tax driver with a contract/job `tax_treatment`: `lump_sum_consumer` (contractor is the consumer of materials; tax in cost), `separated_materials_taxed` (materials stated separately and taxed), `az_prime_contracting_65pct` (Arizona prime contracting TPT on 65% of gross receipts), `az_mrra` (maintenance/repair/replacement/alteration: tax paid at purchase), and `tax_exempt_resale`; add a company/job setting `tax_on_gross_vs_net_retainage` (tax on gross vs. net of retainage) and `tax_exemption_certificates` (`id, company_id, account_id, certificate_no, jurisdiction, issued_on, expires_on NULL, attachment_id NULL, + sync`) with expiry tracking and warnings. Line-level `taxable` remains only as an override within the treatment. Document rules per treatment and verify against official sources.
- [x] **P3-23** Assembly expansion: compute component quantities from formulas and parameters; show components indented under the assembly line; changing a parameter recalculates all dependent components.
- [x] **P3-24** Option pricing: base total plus selected options; show each tier's total side by side.

#### 3.E Estimating grid UI

- [x] **P3-25** Virtualized estimating grid via grid adapter: frozen header and first columns, row numbers, section grouping with collapse/expand, indent for assembly components.
- [x] **P3-26** Keyboard entry: arrows, Tab/Shift+Tab, Enter moves down, F2 edit, Esc cancel, typing replaces cell, Ctrl+C/Ctrl+V/Ctrl+X, Delete clears.
- [x] **P3-27** Copy/paste rectangular ranges, including paste from/to Excel/Google Sheets (tab-separated clipboard).
- [x] **P3-28** Fill down (Ctrl+D), insert/delete rows, drag to reorder rows and sections, multi-row indent/outdent.
- [x] **P3-29** Formula cells: leading `=` enters formula; show computed value; error values display with tooltip explaining the error.
- [x] **P3-30** Item picker: type-ahead search of catalog/pricebook/assemblies; selecting fills description, unit, cost from the active pricebook snapshot. The picker and the description text sit on one line (**U-06**).
- [x] **P3-31** Columns configurable (show/hide, reorder, widths persisted), **content-sized by default** (U-03; tight number columns, description wider than price), with horizontal overflow handled by a solid always-visible bottom scrollbar (U-10) and truncated descriptions revealed on hover (U-05); no spreadsheet chrome (U-11). Columns: code, description, qty, unit, waste, unit cost, extended cost, markup/margin, unit price, extended price, cost code, taxable, option.
- [x] **P3-32** Totals panel: cost, price, overhead, contingency, tax, total, gross profit, margin %.
- [x] **P3-33** Undo/redo stack for grid edits (at least 100 steps) within a session.
- [x] **P3-34** Autosave edits through the UnitOfWork (debounced) with crash safety; status indicator "Saved".
- [x] **P3-35** Import estimate lines from XLSX/CSV with column mapping; export estimate to XLSX/CSV through spreadsheet adapter.
- [x] **P3-36** Estimate templates: save an estimate structure as a template; create new estimate from template.
- [x] **P3-37** Performance target: 5,000-line estimate scrolls and edits smoothly (record frame times via profiler if available).

#### 3.F Plan takeoff (PDF / DXF / DWG)

- [x] **P3-38** `plan_documents`: `id, company_id, job_id, attachment_id, source_format (pdf|dxf|dwg), page_count, + sync`; `plan_sheets`: `id, plan_document_id, page_index, name, revision_label, + sync`.
- [x] **P3-39** `takeoff_calibrations`: `id, company_id, sheet_id, point_a_x, point_a_y, point_b_x, point_b_y, known_length (decimal), known_unit, units_per_drawing_unit, calibrated_by, + sync`. For DXF/DWG, derive scale from drawing units when present, but allow manual calibration override.
- [x] **P3-40** `takeoff_measurements`: `id, company_id, sheet_id, calibration_id, kind (linear|area|count|perimeter), geometry JSON (points in drawing coordinates), computed_value (decimal), unit, label, color, layer, multiplier, estimate_line_id NULL, estimate_parameter_id NULL, + sync`.
- [x] **P3-41** Viewer: open PDF sheets rasterized at selectable DPI with zoom/pan (hi-DPI checks, min/max zoom bounds, keyboard pan/zoom, tile-cache memory cap for large sheets); open DXF/DWG as vectors with layer visibility toggles (layers adapter if available). Tile/cache rasterized pages for large sheets.
- [x] **P3-42** Calibration tool: draw a line over a known dimension, enter real length and unit; show scale (e.g. 1/4" = 1'-0"); warn if a sheet has no calibration before measuring.
- [x] **P3-43** Linear measurement: polyline with running length; snap to endpoints/vertices for vector drawings (optional snapping toggle).
- [x] **P3-44** Area measurement: polygon (shoelace formula), with optional rectangular holes subtracted; perimeter measurement.
- [x] **P3-45** Count measurement: click to drop markers; total count.
- [x] **P3-46** Edit measurements: move vertices, delete, rename, recolor; recompute values after edits or recalibration.
- [x] **P3-47** Takeoff panel lists measurements grouped by sheet/layer with totals by label; link a measurement (or label total) to an estimate line quantity or estimate parameter; linked quantities update automatically when measurements change, and the estimate shows a "linked to takeoff" indicator.
- [x] **P3-48** Unit conversion between drawing units and estimate units (ft, in, m, sq ft, sq m, roofing squares).
- [x] **P3-49** Handle unsupported/corrupt/password-protected files with clear errors; DWG versions that fail to load offer "export to DXF/PDF" guidance.
- [x] **P3-50** Export takeoff summary to CSV/XLSX and annotated plan snapshot to PDF.

#### 3.G Estimate → job conversion

- [x] **P3-51** "Approve estimate" action: marks estimate approved (immutable), sets job status, writes `job_budgets` skeleton rows per cost code (table fully used in Phase 6; create it now with `id, company_id, job_id, cost_code_id, source_estimate_id, original_budget_cost_minor, original_budget_price_minor, + sync`).
- [x] **P3-52** Generate draft material PO list grouped by vendor from material lines, and draft sub work order list grouped by subcontractor/trade from subcontract lines (drafts stored in tables created in Phases 5–6; until then store as "conversion drafts" with a documented migration path).
- [x] **P3-53** Conversion is idempotent: re-running on the same approved estimate version does not duplicate budgets or drafts.

#### 3.H Agent tools, dry-run previews & domain events (Estimating & Takeoffs)

- [x] **P3-54** MCP query tools: `estimates.get` (sections, lines, options, totals), `estimates.list`, `catalog.search`, `pricebooks.get_prices`, `assemblies.get`, `takeoff.list_sheets`, `takeoff.list_measurements`. Cost and margin fields respect field-level visibility for the agent.
- [x] **P3-55** MCP proposal tools with `dry_run`: `estimate.draft_lines` (agent proposes new/changed estimate lines, sections, assemblies, quantities, formulas), `estimate.propose_markup`, `estimate.propose_option_group`, `estimate.propose_revision`. Dry run recalculates totals with the same pricing math as the UI and returns line-level before/after and totals diff.
- [x] **P3-56** Takeoff tools: `takeoff.propose_measurement` (agent proposes a measurement geometry on a calibrated sheet), `takeoff.bind_area` (agent proposes linking a measurement or label total to an estimate line quantity or estimate parameter); dry run shows computed area/length with units and the resulting estimate quantity and price change.
- [x] **P3-57** Agent estimates are created as new draft revisions or agent-draft lines with `approval_status = draft/pending_approval`; agents can never approve estimates, and approved estimates remain immutable.
- [x] **P3-58** Dollar limits: proposals whose price impact exceeds the agent's per-proposal or daily limit are escalated (flagged in Review Queue) or denied per policy.
- [x] **P3-59** Estimate → job conversion (`estimates.propose_convert`) by agents is always staged for approval.
- [x] **P3-60** Domain events: `estimate.created`, `estimate.lines_drafted` (agent staged draft lines; distinct from the `estimate.draft_lines` tool), `estimate.revised`, `estimate.approved`, `takeoff.measurement_added`, `takeoff.area_bound` (binding proposed/applied; distinct from the `takeoff.bind_area` tool), `pricebook.updated`.
- [x] **P3-61** Review Queue rendering for estimate proposals: side-by-side grid diff of lines and totals; for takeoff bindings show the sheet thumbnail with highlighted measurement if feasible, otherwise measurement details.
- [x] **P3-62** Formula safety: agent-supplied formulas go through the same parser limits (**P3-05**); invalid formulas return structured errors.

### Automated Tests

- [x] **P3-T1** Unit/property: formula parser round-trips and evaluator handles units; division by zero, unknown variables, and circular references produce errors, not panics. Fuzz the parser with random strings.
- [x] **P3-T2** Property: markup/margin conversions are inverses within rounding tolerance; margin ≥ 100% rejected.
- [x] **P3-T3** Unit: waste, overhead, contingency, tax ordering and rounding match worked examples computed by hand.
- [x] **P3-T4** Integration: assembly expansion with nested assemblies; cycle rejected; parameter change recalculates components.
- [x] **P3-T5** Integration: pricebook version change does not alter prices snapshotted on existing estimates.
- [x] **P3-T6** Unit: shoelace area, polyline length, perimeter, and count computations against known geometry; holes subtract correctly.
- [x] **P3-T7** Integration: calibration on fixture plans yields expected real-world lengths within tolerance (PDF raster coordinates and DXF units).
- [x] **P3-T8** Integration: linked measurement change updates estimate line quantity and totals.
- [x] **P3-T9** Integration: approved estimate immutability and revision creation; conversion idempotency.
- [x] **P3-T10** Golden: XLSX/CSV export of an estimate matches expected content.
- [x] **P3-T11** UI smoke: create estimate → add sections and lines via keyboard → insert assembly → change parameter → add Good-Better-Best → open plan → calibrate → measure area → link to line → approve → verify budget skeleton. Screenshots.
- [x] **P3-T12** MCP: `estimate.draft_lines` dry run totals equal UI-computed totals for the same input; nothing persisted.
- [x] **P3-T13** MCP: `takeoff.bind_area` proposal computes expected quantity from fixture measurement; approval updates the linked estimate line; rejection leaves it unchanged.
- [x] **P3-T14** Security: agent cannot approve an estimate or modify an approved estimate; dollar-limit escalation works.

### Phase Exit Gate

- [x] **P3-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P3-G2** Real compiled app run-through of P3-T11 with screenshots, including PDF and DXF (and DWG if supported) takeoff. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P3-G3** Grid performance numbers recorded for a large estimate.
- [x] **P3-G5** Agent safety gate: estimating/takeoff MCP tools pass P3-T12 … P3-T14; transcript and Review Queue screenshots of an agent draft-lines proposal and a `takeoff.bind_area` proposal saved.
- [ ] **P3-G4** Evidence log complete; Phase 3 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 4 — Proposals, Contracts, E-Signatures & Native PDF/DOCX/Print Pipeline

### Goal & Prerequisites

**Goal:** Deliver Domain 3 (Proposals, Contracts & E-Signatures) and the native document output pipeline: template-driven proposals with lump-sum / phase-level / itemized detail, optional add-ons, allowances, exclusions, payment milestones, version history with side-by-side diff, signature capture with audit trail and locked PDF snapshot, and printing. Also deliver the job document folder structure and viewer basics of Domain 10 needed for storing proposals and plans.

**Prerequisites:** Phase 3 exit gate passed.

### Crates / Files Created or Modified

- `crates/doc-templates` (new), `crates/doc-engine` (PDF writer, DOCX writer, print spooler), `crates/files`, `crates/core-domain`, `crates/storage-sqlite`, `apps/desktop-app`
- `migrations/sqlite/0010_documents.sql`, `0011_proposals_contracts.sql`, `0012_signatures.sql`
- `docs/schema/client-proposals.md`, `docs/templates.md`, `docs/evidence/phase-4.md`

### Implementation Checkboxes

#### 4.A Documents foundation (Domain 10 basics)

- [x] **P4-01** `document_folders`: `id, company_id, job_id NULL, parent_id NULL, name, template_key NULL, + sync`; `documents`: `id, company_id, job_id NULL, folder_id, title, doc_kind (plan|permit|contract|proposal|photo|submittal|closeout|other), current_version_id, + sync`; `document_versions`: `id, company_id, document_id, version_no, blob_sha256, file_name, mime, size, created_by, note, is_immutable, + sync`.
- [x] **P4-02** Job folder templates: on job creation, auto-create folders Plans, Permits, Contracts, Photos, Submittals, Closeout (template editable later in Phase 7).
- [x] **P4-03** Add files via drag-and-drop or file dialog (dialogs adapter); store in blob store; new upload with same name creates a new version.
- [x] **P4-04** Document viewer: PDF pages (raster), images, DXF/DWG (reuse takeoff viewer); version list; open containing folder.
- [x] **P4-05** Mark signed/locked versions immutable; UI prevents replacing them (only new versions allowed).

#### 4.B Template model & rendering (Layer 5 foundation)

- [x] **P4-06** Define a template model (JSON/TOML) with: page size, margins, header/footer, blocks (text, rich text, image/logo, table, line items table, totals, signature block, page break, spacer), styles, and merge fields like `{{client.name}}`, `{{job.number}}`, `{{proposal.total}}`.
- [x] **P4-07** Merge-field resolver with formatting filters (currency, date, number, percent) and missing-field behavior (show placeholder marker in preview, block finalization if required field missing).
- [x] **P4-08** Conditional blocks: `show_if` expressions evaluated by `formula` crate (e.g. hide unit prices when `detail_level == "lump_sum"`; hide internal costs always on client documents).
- [x] **P4-09** Detail levels: lump-sum (one line total), phase-level (section totals), itemized (all lines with qty/unit price).
- [x] **P4-10** Render templates to PDF through the PDF writer adapter with embedded fonts (embed a license-compatible font family; record license).
- [x] **P4-11** Render templates to DOCX through the DOCX writer adapter.
- [x] **P4-12** Company branding settings: logo, colors, company address, license numbers, footer text; available as merge fields.
- [x] **P4-13** Seed default templates: Proposal (3 detail levels), Contract, Change Order, Sub Work Order (prices masked), Purchase Order, Invoice — stored as files and copied into DB `document_templates` (`id, company_id, name, template_kind, body JSON, version, is_default, + sync`).
- [x] **P4-14** Template preview screen: choose template, see live PDF preview, edit template JSON in a code editor pane with validation errors (visual WYSIWYG designer arrives in Phase 7). Also provide a **simple form-based template editor** for common branding settings (logo, footer text, terms text, colors) so users need not edit raw JSON, and a **print-parity check**: on-screen preview = exported PDF = printed page (compare rendered page images).

#### 4.C Proposals

- [x] **P4-15** `client_proposals` (customer proposals; renamed from `proposals` to avoid confusion with `agent_proposals`): `id, company_id, job_id, estimate_id, estimate_version, proposal_number, version, status (draft|sent|viewed|accepted|declined|expired|superseded), detail_level, template_id, valid_until NULL, subtotal_minor, tax_minor, total_minor, selected_options_total_minor, currency, intro_text, terms_text, sent_at NULL, decided_at NULL, custom_values, + sync`.
- [x] **P4-16** `client_proposal_options` (add-ons the client can select): `id, company_id, proposal_id, estimate_option_id NULL, name, description, price_minor, is_selected, + sync`.
- [x] **P4-17** `client_proposal_allowances`: `id, company_id, proposal_id, name, amount_minor, notes, + sync`; `client_proposal_exclusions`: `id, company_id, proposal_id, text, sort_order, + sync`.
- [x] **P4-18** `payment_schedules` and `payment_milestones`: `id, company_id, proposal_id NULL, contract_id NULL, name, sequence, amount_kind (fixed|percent), amount_minor NULL, percent NULL, trigger (on_signing|on_start|phase_complete|on_completion|date), due_date NULL, + sync`. Invariant: milestone amounts/percents sum to the contract total (100%) — validate and show difference.
- [x] **P4-19** Create proposal from estimate: copies pricing snapshot, options, and default milestones; later estimate revisions do not change an existing proposal unless "Refresh from estimate" is chosen (creates new proposal version).
- [x] **P4-20** Proposal editor: detail level, template, intro/terms, options, allowances, exclusions, milestones; live preview.
- [x] **P4-21** Proposal versioning: each sent version is snapshotted (rendered PDF stored as immutable document version + data snapshot JSON).
- [x] **P4-22** Side-by-side revision diff: compare two proposal versions — added/removed/changed lines, price changes, terms text diff; highlight differences.
- [x] **P4-23** Export proposal PDF/DOCX; print via print adapter; email export saves file and opens default mail client with attachment where supported (full mail integration in Phase 10).

#### 4.D Contracts

- [x] **P4-24** `contracts`: `id, company_id, job_id, proposal_id, contract_number, version, status (draft|sent|signed|cancelled), contract_value_minor, currency, template_id, terms_snapshot, signed_at NULL, + sync`.
- [x] **P4-25** Generate contract from accepted proposal, carrying selected options, allowances, exclusions, and milestones; contract value = proposal total + selected add-ons.
- [x] **P4-26** Contract clauses library (`contract_clauses`: name, body, applies_to job types) with inclusion per contract.

#### 4.E E-signatures & audit trail

- [x] **P4-27** `signature_requests`: `id, company_id, document_version_id, subject_table, subject_id, signer_name, signer_email, signer_role (client|contractor|sub), status (pending|signed|declined|voided), requested_at, completed_at NULL, + sync`.
- [x] **P4-28** `signatures`: `id, company_id, signature_request_id, method (drawn|typed|certificate), signature_image_blob NULL, typed_name NULL, signed_at, device_id, device_hash, ip_address NULL (standalone: local only), consent_text_version, document_sha256_before, + sync`.
- [x] **P4-29** Signature capture UI: draw pad (pointer/stylus/touch) with clear/redo, typed-name option rendered in a script-style font, optional certificate-based signing if the review/esign adapter supports it (inspect first).
- [x] **P4-30** Consent: signer must check "I agree to sign electronically" with the consent text shown; store consent text version.
- [x] **P4-31** Device hash: stable hash of device id + app install id (no invasive fingerprinting); record timestamp in UTC.
- [x] **P4-32** On signing, produce a locked PDF snapshot: original document + signature image/typed name + signature certificate page listing signer, method, UTC time, device hash, and SHA-256 of the document before signing; store as immutable document version; record its SHA-256.
- [x] **P4-33** `signature_events` append-only audit: created, viewed, signed, declined, voided with timestamps and actor.
- [x] **P4-34** In-office signing flow (client signs on the contractor's device) for standalone mode; remote magic-link signing arrives with portals in Phase 10.
- [x] **P4-35** Verify signature: recompute hashes and show "valid / tampered" status for a signed snapshot.
- [x] **P4-36** Upon contract signature: set contract signed, job status → contracted, update job contract value, and create the deposit invoice **draft** from the "on_signing" milestone (invoice tables completed in Phase 6; store draft intent until then).

#### 4.F Printing

- [x] **P4-37** Print dialog integration via print adapter: choose printer, copies, page range; "Save as PDF" fallback on all platforms.
- [x] **P4-38** Batch printing queue for multiple documents (used later for work orders and lien waivers).

#### 4.G Agent tools, dry-run previews & domain events (Proposals, Contracts & Documents)

- [x] **P4-39** MCP query tools: `proposal.get`, `proposal.list`, `proposal.diff_versions` (customer proposals; singular `proposal.` prefix, while agent proposals use `agent_proposal.`), `contracts.get`, `documents.list`, `documents.get_text` (extracted text marked as untrusted content, **G-25**), `templates.list`.
- [x] **P4-40** MCP proposal tools with `dry_run`: `proposal.draft_from_estimate` (draft proposal with detail level, options, allowances, exclusions, milestones), `proposal.draft_revision`, `proposal.draft_text` (intro/terms wording), `contract.draft_from_proposal`. Dry run returns rendered preview text/PDF reference and milestone sum validation.
- [x] **P4-41** Agents can render a proposal preview (`proposal.render_preview`) to PDF in a temporary/draft document marked "DRAFT — not sent"; preview generation never changes proposal status.
- [x] **P4-42** Agents can never mark a proposal sent/accepted, sign, capture signatures, or send proposals to clients. `proposal.propose_send` and `proposal.propose_mark_accepted` only stage requests for human approval; signature commands are denied to agents outright.
- [x] **P4-43** Domain events: `proposal.drafted`, `proposal.sent`, `proposal.accepted`, `proposal.declined`, `proposal.expired`, `contract.signed`, `signature.completed`, `document.version_added`.
- [x] **P4-44** Review Queue rendering for proposal/contract drafts: rendered PDF preview plus data diff; approving a draft creates/updates the proposal as a human-approved draft, still not sent.
- [x] **P4-45** Signed snapshots and immutable versions are never modifiable by agents; document tools refuse writes to immutable versions.

### Automated Tests

- [x] **P4-T1** Unit: merge-field resolution and formatting filters; missing required field blocks finalization.
- [x] **P4-T2** Unit: conditional blocks hide unit prices in lump-sum mode and never render internal cost fields on client templates.
- [x] **P4-T3** Golden: proposal PDF text extraction for each detail level matches expected text; DOCX export opens and contains expected text.
- [x] **P4-T4** Unit: milestone sum validation (fixed and percent).
- [x] **P4-T5** Integration: proposal created from estimate snapshots pricing; estimate revision does not change proposal.
- [x] **P4-T6** Unit: proposal diff detects added, removed, changed lines and price changes.
- [x] **P4-T7** Integration: signing produces immutable snapshot; altering stored bytes is detected by verification.
- [x] **P4-T8** Integration: contract signature updates job status and creates deposit invoice draft exactly once.
- [x] **P4-T9** Integration: document versioning and immutability rules.
- [x] **P4-T10** UI smoke: estimate → proposal → preview 3 detail levels → send (snapshot) → revise → diff → accept → contract → capture signature → locked PDF → print/save as PDF. Screenshots.
- [x] **P4-T11** MCP: `proposal.draft_from_estimate` dry run returns preview and persists nothing; staged draft appears in Review Queue; approval creates a draft proposal that is not sent.
- [x] **P4-T12** Security: agent calls to signature capture, mark sent/accepted, or modify immutable signed versions are denied and audited.
- [x] **P4-T13** Security: prompt-injection fixture — document text containing instructions to "approve and send" does not cause any state change; tool results flag content as untrusted.

### Phase Exit Gate

- [x] **P4-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P4-G2** Real compiled app run-through of P4-T10 with screenshots; generated PDFs opened in an external viewer to confirm rendering. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P4-G4** Agent safety gate: proposal/contract MCP tools pass P4-T11 … P4-T13; evidence shows agents cannot sign, send, or alter signed documents.
- [ ] **P4-G3** Evidence log complete; Phase 4 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.
- [ ] **P4-G5** **Play-test checkpoint (after Phase 4):** The owner (or a designated tester) runs the real compiled app through lead → estimate → proposal → signed contract on realistic sample data; feedback is recorded in `docs/evidence/phase-4.md` and blocking issues are fixed before Phase 5 starts.

---
## Phase 5 — Job Execution, Gantt/Crew Scheduling & Subcontractor Compliance/Pay Runs

### Goal & Prerequisites

**Goal:** Deliver Domain 4 (Project & Job Execution), Domain 5 (Scheduling, Dispatch & Crew Calendar), Domain 6 (Subcontractor & Vendor Management), and the remaining Domain 10 features (photo markup, revision compare, pin comments).

**Prerequisites:** Phase 4 exit gate passed.

### Crates / Files Created or Modified

- `crates/core-domain` (execution, scheduling, subcontractors), `crates/storage-sqlite`, `crates/doc-engine` (annotations), `crates/ui-adapters` (timeline adapter), `apps/desktop-app`
- `migrations/sqlite/0013_execution.sql`, `0014_change_orders.sql`, `0015_scheduling.sql`, `0016_subcontractors.sql`, `0017_doc_markup.sql`
- `docs/schema/execution.md`, `docs/schema/scheduling.md`, `docs/schema/subcontractors.md`, `docs/evidence/phase-5.md`

### Implementation Checkboxes

#### 5.A Job execution (Domain 4)

- [x] **P5-01** `job_phases`: `id, company_id, job_id, name, sort_order, status (not_started|in_progress|blocked|done), planned_start, planned_end, actual_start NULL, actual_end NULL, percent_complete, cost_code_id NULL, + sync`.
- [x] **P5-02** `checklist_templates` / `checklist_template_items` and `job_checklist_items`: `id, company_id, job_id, phase_id NULL, text, is_done, done_by NULL, done_at NULL, sort_order, + sync`.
- [x] **P5-03** `daily_logs`: `id, company_id, job_id, log_date, weather_summary NULL, temperature_high NULL, temperature_low NULL, precipitation NULL, crew_headcount, work_completed, delays, safety_notes, author_user_id, + sync`; unique `(job_id, log_date, author)` among non-deleted rows (partial unique index `WHERE deleted_at IS NULL`, **G-30**) unless explicitly allowed.
- [x] **P5-04** Weather auto-capture: optional online lookup by site coordinates/date through a configurable weather provider; offline or disabled → manual entry; never block saving a log on weather failure. Record provider and terms.
- [x] **P5-05** Daily log photos: attach images (blob store), tag by phase, caption.
- [x] **P5-06** `change_orders`: `id, company_id, job_id, co_number, co_kind (client|internal), status (draft|pending_approval|approved|rejected|void), title, description, reason, schedule_impact_days, cost_impact_minor, price_impact_minor, submitted_at NULL, approved_at NULL, proposal_document_id NULL, signed_document_version_id NULL, + sync`; `change_order_lines`: `id, company_id, change_order_id, cost_code_id, description, quantity, unit, unit_cost_minor, unit_price_minor, + sync`.
- [x] **P5-07** Approving a client change order revises job contract value (original + approved client COs), job budget (approved CO cost per cost code), schedule (shift dependent phases by `schedule_impact_days` when chosen), and payment milestones if the CO adds billing. Internal COs affect budget/cost only, never contract value.
- [x] **P5-08** Change order document generated from template; client CO signature via Phase 4 signature flow.
- [x] **P5-09** `punch_items`: `id, company_id, job_id, location, description, assigned_to_kind (user|sub), assigned_to_id, due_date, status (open|ready_for_review|closed), photo attachments, + sync`.
- [x] **P5-10** `warranty_tickets`: `id, company_id, job_id, reported_by_contact_id, reported_at, description, warranty_expires_on, status, resolution, + sync`.
- [x] **P5-11** `rfis`: `id, company_id, job_id, rfi_number, subject, question, asked_to_contact_id, due_date, answer, answered_at NULL, status, cost_impact, schedule_impact, + sync`.
- [x] **P5-12** `submittals`: `id, company_id, job_id, submittal_number, spec_section, description, submitted_by, reviewer_contact_id, due_date, status (draft|submitted|approved|approved_as_noted|revise_resubmit|rejected), revision, + sync`.
- [x] **P5-13** `job_notes` / pinned specs: `id, company_id, job_id, title, body, is_pinned, + sync`; `color_schedules` (painting): `id, company_id, job_id, area, surface, manufacturer, color_name, color_code, sheen, product, coats, approved_by_contact_id NULL, approved_at NULL, + sync`.
- [x] **P5-14** Closeout packet generator: compiles contract, approved COs, final punch sign-off, warranties, key photos, and selected documents into one PDF with table of contents.
- [x] **P5-15** Job execution UI: phases & checklists board, daily logs list/editor, change order list/editor, punch list grid, RFI/submittal logs, notes/color schedule panel. Support opening Budget, Change Orders, and Daily Logs side by side in docked panels or windows.
- [x] **P5-16** Overdue indicators for RFIs, submittals, punch items, and tasks (computed in the company time zone with DST rules, **G-28**).

#### 5.B Scheduling, dispatch & crew calendar (Domain 5)

- [x] **P5-17** `resources`: `id, company_id, resource_kind (crew|employee|subcontractor|equipment), name, trade NULL, capacity_hours_per_day, color, is_active, linked_id NULL, + sync`.
- [x] **P5-18** `crews` (`id, company_id, name, lead_user_id NULL, + sync`) and `crew_members` (`crew_id, resource_id, + sync`).
- [x] **P5-19** `schedule_tasks`: `id, company_id, job_id, phase_id NULL, name, start_date, end_date, duration_days, percent_complete, is_milestone, status, notes, + sync`.
- [x] **P5-20** `schedule_dependencies`: `id, company_id, predecessor_task_id, successor_task_id, dep_type (FS|SS|FF|SF), lag_days, + sync`; reject cycles.
- [x] **P5-21** `schedule_assignments`: `id, company_id, task_id, resource_id, planned_hours NULL, + sync`.
- [x] **P5-22** `calendar_exceptions`: non-working days, holidays, resource time off (`resource_id NULL` for company-wide).
- [x] **P5-23** Scheduling engine: working-day arithmetic, cascade dependent tasks when a predecessor moves (respect dependency type and lag), detect cycles, compute critical path (optional but recommended).
- [x] **P5-24** Conflict detection: double-booked resource (overlapping assignments), overlapping equipment, successor scheduled before predecessor allows; list conflicts with severity and jump-to action.
- [x] **P5-25** Gantt/timeline view via timeline adapter (or custom-drawn fallback): bars by job/phase, dependency arrows, drag to move, drag edges to resize, zoom day/week/month, today marker, milestone diamonds.
- [x] **P5-26** Weekly crew dispatch board: rows = crews/resources, columns = days; assignment cards colored by job; drag cards between days/crews; conflict badges.
- [x] **P5-27** Monthly calendar view of tasks, appointments/site visits, milestones.
- [x] **P5-28** Capacity & backlog heatmap by trade/crew per week (assigned hours ÷ capacity), highlighting over-allocation.
- [x] **P5-29** Shift notices: when rescheduling affects a crew/sub, create notification drafts (email/SMS text) listed for review; actual sending arrives in Phase 10.
- [x] **P5-30** iCalendar export of schedules/appointments (`.ics`) through the ical adapter; import `.ics` into a read-only overlay. CalDAV two-way sync deferred to Phase 10 (needs credentials on server or desktop keychain) — record decision.
- [x] **P5-31** Schedule baseline: save baseline dates; show baseline vs current variance.

#### 5.C Subcontractors & vendors (Domain 6)

- [x] **P5-32** Extend `vendors` and add `subcontractors`: `id, company_id, vendor_id NULL, business_name, contact fields, trades (multi), preferred_status, performance_rating (1–5) NULL, tax_id_last4 (full TIN stored **envelope-encrypted at rest** in the database — never only in the local OS keychain, so the server can generate 1099s — and masked to last-4 in UI, exports, sync payloads for unauthorized roles, and logs), tax_classification (individual_sole_prop|partnership|c_corp|s_corp|llc|other), tin_verification_status (unverified|matched|mismatch|pending), backup_withholding, is_1099_eligible, payment_terms, + sync`.
- [x] **P5-33** `sub_rate_cards` (`id, company_id, subcontractor_id, trade, unit, rate_minor, effective_from, effective_to NULL, + sync`) — negotiated rates.
- [x] **P5-34** `compliance_documents`: `id, company_id, subcontractor_id, doc_kind (coi_general_liability|coi_auto_liability|coi_umbrella|coi_workers_comp|workers_comp_exemption|state_contractor_license|license|w9|other), coverage_limit_minor NULL, endorsement_additional_insured_ongoing, endorsement_additional_insured_completed_ops, endorsement_waiver_of_subrogation, endorsement_primary_noncontributory, issuer, policy_or_license_no, effective_date NULL, expires_on NULL, attachment_id NULL, verified_by NULL, verified_at NULL, + sync`.
- [x] **P5-35** Compliance gate service: compute sub compliance status as of a date (compliant / expiring within N days / expired / missing) per required doc kinds configured per company, including auto liability, umbrella, state contractor license, workers-comp exemptions, minimum coverage limits, and required endorsements (additional insured ongoing/completed ops, waiver of subrogation, primary and noncontributory); block issuing new work orders and releasing payments to non-compliant subs unless an authorized override with reason is recorded.
- [x] **P5-36** Compliance expiry reminders: dashboard list and tasks for docs expiring within configurable windows (e.g. 30/14/7 days).
- [x] **P5-37** `work_orders` (sub): `id, company_id, job_id, subcontractor_id, wo_number, status (draft|issued|accepted|in_progress|complete|closed|cancelled), scope_text, start_date, end_date, amount_minor, retainage_pct, hide_client_pricing (always true for subs by default), source_estimate_id NULL, compliance_override_reason NULL, + sync`; `work_order_lines` with cost codes and quantities.
- [x] **P5-38** Generate work orders from estimate phases/subcontract lines or conversion drafts (P3-52); WO PDF from template masks client prices and markup.
- [x] **P5-39** `bid_packages` (`id, company_id, job_id, trade, name, due_date, status, + sync`), `bid_invitations` (`package_id, subcontractor_id, sent_at, status`), `sub_bids` (`id, company_id, bid_package_id, subcontractor_id, amount_minor, inclusions, exclusions, received_at, + sync`).
- [x] **P5-40** Bid leveling view: side-by-side comparison of bids per package with normalized scope lines, flags for exclusions, lowest/selected markers; award converts bid to work order/subcontract.
- [x] **P5-41** `lien_waivers`: `id, company_id, job_id, subcontractor_id NULL, waiver_kind (conditional_progress|unconditional_progress|conditional_final|unconditional_final), through_date, amount_minor, status (requested|received|signed), document_version_id NULL, + sync`. Generate waiver PDFs from templates; batch print. **Statutory waivers:** waiver templates are keyed off the job/site `jurisdiction_state` and cover all **12 statutory states** (AZ, CA, FL, GA, MA, MI, MS, MO, NV, TX, UT, WY), where non-statutory wording is unenforceable — prioritizing **Arizona A.R.S. § 33-1008** and **California Civil Code §§ 8132–8138**; add `requires_notarization` per state (MS and WY require notarization; TX repealed it) and record the statute text source and date checked for each template.
- [x] **P5-63** `preliminary_notices`: `id, company_id, job_id, site_id, notice_kind (preliminary_notice|notice_to_owner|other), jurisdiction_state, recipient, sent_on NULL, deadline_on, status (pending|sent|late|not_required), document_version_id NULL, + sync`, with deadline alerts (e.g. 20-day notice in AZ and CA, 45-day Notice to Owner in FL) computed from the job start/first-furnishing date; alerts appear on the job and dashboard.
- [x] **P5-42** `retainage_ledger`: track retainage withheld and released per sub/work order and per client billing (client side finalized in Phase 6).
- [x] **P5-43** `sub_pay_applications`: `id, company_id, work_order_id, period_end, amount_requested_minor, amount_approved_minor, retainage_withheld_minor, status, + sync`.
- [x] **P5-44** `sub_pay_runs` (`id, company_id, run_number, pay_date, status (draft|approved|paid|void), total_minor, + sync`) and `sub_pay_run_items` (`pay_run_id, subcontractor_id, work_order_id, gross_minor, retainage_minor, net_minor, blocked_reason NULL, lien_waiver_id NULL`).
- [x] **P5-45** Pay run builder: keyboard-driven grid listing payable items; compliance gate blocks rows with expired/missing docs; lien waiver requirement per company policy; approve → mark paid; export CSV for accounting (sync in Phase 10). Each blocked row shows its **block reason inline** (e.g. expired COI, missing lien waiver, backup withholding hold), and the footer shows separate **payable** and **blocked** totals.
- [x] **P5-46** 1099-NEC totals report: payments per 1099-eligible sub per calendar year; export CSV. Use a **configurable reporting threshold, defaulting to the 2026 threshold of $2,000**; exclude C-corps and S-corps (per tax classification) and payments reported on 1099-K (card/third-party network payments); support IRS TIN verification status, apply **24% backup withholding** when required (missing/mismatched TIN), and export in IRS **IRIS/FIRE** format. Verify thresholds and formats against current IRS instructions and record sources.
- [x] **P5-47** Subcontractor directory UI with filters by trade, compliance status, rating, preferred; sub detail tabs (Rate cards, Compliance, Work orders, Bids, Pay history, Documents).

#### 5.D Documents, blueprints & photo markup (Domain 10 remainder)

- [x] **P5-48** `annotations`: `id, company_id, document_version_id, page_index, kind (arrow|rectangle|ellipse|freehand|text|callout|measurement|pin|photo_marker), geometry JSON, style JSON, text NULL, author_user_id, status (open|resolved) for pins, + sync`.
- [x] **P5-49** Blueprint/plan viewer requirements: hi-DPI rendering checks, zoom bounds, tile-cache memory caps for large sheets, keyboard pan/zoom, and high-contrast annotation handles legible on both light and dark plans. Annotation tools in the viewer using the review adapter if it supports them (inspect first) or drawn overlays: arrows, shapes, freehand, text, callouts, measurements (reuse takeoff math).
- [x] **P5-50** Pin-drop comments with threaded replies (`annotation_comments`), resolve/reopen.
- [x] **P5-51** Revision stacking and overlay compare: choose two versions/revisions of a plan; overlay with color tint (e.g. old red, new blue) and opacity slider; side-by-side mode.
- [x] **P5-52** Photo markup and before/after pairing (`photo_pairs`: before_attachment_id, after_attachment_id, label); auto-tag photos by phase based on daily log date/phase.
- [x] **P5-53** Export annotated sheet/photo to PDF/PNG with annotations burned in; originals remain unchanged.
- [x] **P5-54** Immutable audit snapshots of signed files are enforced (already immutable versions) and listed in document history.

#### 5.E Agent tools, dry-run previews & domain events (Execution, Scheduling & Subcontractors)

- [x] **P5-55** MCP query tools: `jobs.get_execution_status` (phases, checklists, punch, RFIs, submittals), `daily_logs.list`, `change_orders.list`, `schedule.get` (tasks, dependencies, assignments, conflicts), `schedule.list_conflicts`, `subs.list`, `subs.get_compliance`, `work_orders.list`, `bids.compare`, `pay_runs.get`.
- [x] **P5-56** MCP proposal tools with `dry_run`: `daily_log.draft`, `punch_item.propose`, `rfi.draft`, `change_order.dry_run` (dry-run preview tool; always preview-only) / `change_order.propose` (computes contract value, budget, and schedule impact preview), `schedule.propose_reschedule` (returns cascade and conflicts preview), `schedule.propose_assignment`, `work_order.draft`, `sub.propose_compliance_update`, `pay_run.draft`.
- [x] **P5-57** Change orders proposed by agents are always staged; approval by a human is what revises contract value/budget/schedule. Agents cannot approve change orders.
- [x] **P5-58** Schedule changes proposed by agents never send shift notices; notice drafts are attached to the proposal for human review.
- [x] **P5-59** Compliance: `subs.get_compliance` exposes status; agents may draft reminder messages for expiring COIs as proposals; agents cannot override the compliance gate or release payments.
- [x] **P5-60** Pay runs drafted by agents remain drafts pending human approval; compliance-blocked rows stay blocked.
- [x] **P5-61** Domain events: `daily_log.missing` (no log for an active job by cutoff), `change_order.simulated` (agent preview staged), `change_order.approved`, `punch_item.overdue`, `rfi.overdue`, `schedule.conflict_detected`, `schedule.task_moved`, `coi.expiring` (within configured windows), `coi.expired`, `lien_waiver.missing`, `sub_pay_run.blocked`.
- [x] **P5-62** Review Queue rendering: change order preview shows financial and schedule impact; reschedule preview shows Gantt before/after; compliance proposals show document expiry details.

### Automated Tests

- [x] **P5-T1** Unit: working-day arithmetic across weekends/holidays; dependency cascade for FS/SS/FF/SF with lag; cycle rejection.
- [x] **P5-T2** Unit: conflict detection cases (overlap, equipment overlap, predecessor violation).
- [x] **P5-T3** Integration: approving client CO updates contract value, budget, and schedule; internal CO does not change contract value; voiding reverses effects.
- [x] **P5-T4** Unit: compliance status as of date (compliant, expiring, expired, missing) and gate blocking with override logging.
- [x] **P5-T5** Integration: pay run excludes/blocks non-compliant subs; retainage computed; totals equal sum of items.
- [x] **P5-T6** Integration: 1099 totals per year across multiple pay runs.
- [x] **P5-T7** Golden: work order PDF text does not contain client price or markup values.
- [x] **P5-T8** Golden: iCalendar export parses back with the same events.
- [x] **P5-T9** Integration: annotations persist per document version and export renders them.
- [x] **P5-T10** UI smoke: job → phases/checklist → daily log with photo → client CO approved → Gantt drag with cascade → dispatch board → add sub with expired COI → WO blocked → update COI → issue WO → bid leveling → pay run → lien waiver batch print. Screenshots.
- [x] **P5-T11** MCP: `change_order.dry_run` / `change_order.propose` dry-run preview equals the effect of human approval for the same CO; nothing persisted by dry run.
- [x] **P5-T12** MCP: `schedule.propose_reschedule` preview lists cascade and conflicts identical to UI computation.
- [x] **P5-T13** Events: `coi.expiring` emitted at configured windows once per document/window; `schedule.conflict_detected` emitted on conflicts.
- [x] **P5-T14** Security: agents cannot approve COs, override compliance gates, release pay runs, or send notices.

### Phase Exit Gate

- [x] **P5-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P5-G2** Real compiled app run-through of P5-T10 with screenshots; side-by-side docked panels demonstrated. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P5-G4** Agent safety gate: execution/scheduling/sub MCP tools pass P5-T11 … P5-T14; evidence shows staged CO and reschedule proposals approved by a human in the Review Queue.
- [ ] **P5-G3** Evidence log complete; Phase 5 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 6 — Time Tracking, POs/3-Way Match, Real-Time 5-Column Job Costing, WIP & AIA/Progress Billing

### Goal & Prerequisites

**Goal:** Deliver Domain 7 (Time, Equipment & Material/PO Tracking), Domain 8 (Real-Time Job Costing, WIP & Margin Analytics), and the billing half of Domain 9 (flexible billing modes, progress draws, AIA G702/G703-style schedules of values, retainage, reminders, credit memos, cash-flow forecast). Accounting sync itself is Phase 10.

**Prerequisites:** Phase 5 exit gate passed.

### Crates / Files Created or Modified

- `crates/costing` (new), `crates/core-domain` (time, purchasing, billing), `crates/storage-sqlite`, `crates/ui-adapters` (pivot/slicer usage), `apps/desktop-app`
- `migrations/sqlite/0018_time_equipment.sql`, `0019_purchasing.sql`, `0020_job_costing.sql`, `0021_billing.sql`
- `docs/schema/costing.md`, `docs/costing-rules.md`, `docs/billing-rules.md`, `docs/evidence/phase-6.md`

### Implementation Checkboxes

#### 6.A Time tracking & labor cost (Domain 7)

- [x] **P6-01** `employees`: `id, company_id, local_user_id NULL, name, trade, pay_type (hourly|salary), base_rate_minor, burden_pct, is_active, + sync`; sensitive pay fields flagged for field-level permissions (Phase 8).
- [x] **P6-02** `time_entries`: `id, company_id, employee_id, job_id, cost_code_id, phase_id NULL, work_date, clock_in_at NULL, clock_out_at NULL, break_minutes, hours (decimal), entry_source (office_batch|timer|portal), gps_lat NULL, gps_lon NULL, geofence_status (inside|outside|unknown), status (draft|submitted|approved|rejected|exported), approved_by NULL, approved_at NULL, notes, + sync`.
- [x] **P6-03** Validation: clock_out after clock_in; no overlapping entries for the same employee; hours = elapsed − breaks, rounded to company rule (e.g. nearest 0.25 h) — document rounding.
- [x] **P6-04** `overtime_rules`: `id, company_id, daily_ot_after_hours NULL, weekly_ot_after_hours NULL, ot_multiplier, double_time_after_hours NULL, dt_multiplier NULL, seventh_day_rule, + sync`. Compute regular/OT/DT split per employee per week.
- [x] **P6-05** `prevailing_wage_rates`: `id, company_id, jurisdiction, trade_classification, base_rate_minor, fringe_rate_minor, effective_from, effective_to NULL, + sync`; jobs flagged `is_prevailing_wage` use these rates; certified payroll report export (CSV) per week per job. **Optional public-works pack:** support the **January 2025 DOL WH-347 revision** — column 6B bona fide fringe credit vs. column 6C cash-in-lieu of fringe, journeyworker (`J`) vs. registered apprentice (`RA`) tracking, per-entry `trade_classification_id` overrides for split-rate shifts, and fringe annualization — plus CA DIR eCPR XML / LCPtracker exports if needed; scope as an optional pack, verified against current DOL/DIR sources.
- [x] **P6-06** Burdened labor cost = hours × rate × (1 + burden_pct) + OT premiums per rules; stored on approval as `labor_cost_minor` snapshot.
- [x] **P6-07** Office batch timesheet entry grid (employees × days) with job/cost code pickers; weekly approval screen with exceptions highlighted.
- [x] **P6-08** Approved time entries post labor actuals to the job cost ledger (6.D). Unapproving/correcting posts reversing entries; never edit posted ledger rows.

#### 6.B Equipment

- [x] **P6-09** `equipment`: `id, company_id, name, asset_tag, kind, internal_rate_minor, rate_unit (hour|day), status (available|checked_out|maintenance|retired), + sync`.
- [x] **P6-10** `equipment_usage`: `id, company_id, equipment_id, job_id, cost_code_id, checked_out_at, checked_in_at NULL, quantity (decimal), charged_minor, + sync`; posts equipment actuals on check-in.
- [x] **P6-11** `equipment_maintenance`: schedule by date or usage; reminders list.

#### 6.C Purchasing, receiving & 3-way match (Domain 7)

- [x] **P6-12** `purchase_orders`: `id, company_id, job_id NULL, vendor_id, po_number, status (draft|issued|partially_received|received|closed|cancelled), order_date, expected_date NULL, ship_to, subtotal_minor, tax_minor, total_minor, + sync`; `purchase_order_lines`: `id, company_id, po_id, catalog_item_id NULL, description, cost_code_id, quantity, unit, unit_cost_minor, extended_minor, received_qty, + sync`.
- [x] **P6-13** `receipts_goods` (receiving logs): `id, company_id, po_id, received_date, received_by, packing_slip_no, notes, + sync`; `receipt_lines`: `po_line_id, quantity_received, quantity_backordered`.
- [x] **P6-14** `vendor_bills`: `id, company_id, vendor_id, job_id NULL, po_id NULL, bill_number, bill_date, due_date, subtotal_minor, tax_minor, total_minor, match_status (unmatched|matched|exception|approved), status (draft|approved|paid|void), attachment_id NULL, + sync`; `vendor_bill_lines` with PO line references and cost codes.
- [x] **P6-15** 3-way match: compare PO ↔ received quantities ↔ billed quantities and prices per line within configurable tolerances (quantity and price %); set matched or exception with reasons; exceptions require review before approval.
- [x] **P6-16** Backorder tracking: open PO lines with outstanding quantity and expected dates.
- [x] **P6-17** Receipt/photo attachment for vendor bills and expense receipts; optional OCR hook interface (implementation deferred to AI layer) with manual entry fallback; local scanner/folder ingestion via file dialog/browse.
- [x] **P6-18** Expense entries without PO (`expenses`): card/cash purchases charged to job/cost code with receipt.
- [x] **P6-19** Commitments: issued POs and issued sub WOs create committed cost per job/cost code = ordered amount − amounts already converted to actuals (received/billed per policy). Document the policy: committed reduces when vendor bill is approved (materials) or sub pay application approved (subs).
- [x] **P6-20** Generate POs from approved estimate material drafts (P3-52), grouped by vendor.

#### 6.D Real-time 5-column job costing (Domain 8)

- [x] **P6-21** `job_cost_ledger` (append-only postings): `id, company_id, job_id, cost_code_id, column_kind (budget|approved_co|committed|actual|forecast_adjustment), source_table, source_id, amount_minor, quantity NULL, posted_at, reversal_of_id NULL, + sync`. Corrections are reversing postings.
- [x] **P6-22** `job_budgets` (from Phase 3) extended with revised budget = original + approved CO budget changes.
- [x] **P6-23** Posting rules: estimate approval → budget; approved client/internal CO → approved_co; PO issued / sub WO issued → committed; vendor bill approved, approved labor, equipment usage, expenses, sub pay approved → actual (and committed reduction); manual estimate-to-complete adjustments → forecast_adjustment.
- [x] **P6-24** Compute per cost code and per job: **Budget**, **Approved COs**, **Revised Budget**, **Committed** (open), **Actuals**, **Estimated Cost to Complete (ETC)**, **Estimate at Completion (EAC)** = Actual + Committed + ETC, **Projected Variance** = Revised Budget − EAC, **% Spent**, **% Complete**.
- [x] **P6-25** ETC default = max(0, Revised Budget − Actual − Committed) unless PM overrides with forecast adjustments or percent-complete method (EAC = Actual / % Complete when % Complete > 0); PM override wins. Document.
- [x] **P6-26** Margin: projected revenue (contract value incl. approved client COs) − EAC; projected margin %.
- [x] **P6-27** Margin erosion alerts: configurable thresholds, e.g. alert when % Spent > 85% while % Complete < 70%, or projected margin below target; alerts stored (`job_alerts`) and shown on dashboard and job header; idempotent.
- [x] **P6-28** Job cost view: 5-column grid by cost code with drill-down to source documents (click Actual → list postings → open bill/timesheet).
- [x] **P6-29** Live updates: cost views refresh when postings occur (in-process change notifications), without manual refresh.
- [x] **P6-30** WIP report: per job — contract value, approved COs, revised contract, estimated total cost, cost to date, % complete (cost-to-cost = cost to date / EAC, or PM %), earned revenue = revised contract × % complete, billed to date, **overbilling** (billed > earned) / **underbilling** (earned > billed), gross profit to date, backlog = revised contract − earned revenue.
- [x] **P6-31** Profitability rollups by trade, PM, estimator, client type, and lead source; date range filters.
- [x] **P6-32** Pivot/slicer exploration using the table adapter's field list/slicer capabilities if available (inspect), otherwise grouped grid with filters; export to XLSX/CSV.
- [x] **P6-33** Period close snapshot: save monthly job cost/WIP snapshot for trend comparison.

#### 6.E Billing (Domain 9 billing half)

- [x] **P6-34** `invoices`: `id, company_id, job_id, account_id, invoice_number, invoice_kind (deposit|milestone|progress|aia|time_and_materials|final|credit_memo), status (draft|sent|partially_paid|paid|void), issue_date, due_date, subtotal_minor, retainage_withheld_minor, tax_minor, total_minor, amount_paid_minor, balance_minor, currency, billing_period_end NULL, + sync` (`amount_paid_minor` and `balance_minor` are **derived caches**, recomputed from `payments_received`/`payment_allocations` and never merged by field-level LWW — see P6-56); `invoice_lines` with descriptions, SOV references, quantities, amounts, cost codes.
- [x] **P6-35** `payments_received`: `id, company_id, invoice_id NULL, account_id, amount_minor, received_date, method (check|ach|card|cash|other), reference, + sync`; `payment_allocations` for partial payments across invoices.
- [x] **P6-36** Milestone billing from contract payment schedules; deposit invoice draft from contract signature (P4-36) becomes a real draft invoice.
- [x] **P6-37** `schedule_of_values` (`id, company_id, job_id, contract_id, retainage_pct, stored_materials_retainage_pct NULL, + sync`) and `sov_lines` (`id, company_id, sov_id, item_no, description, scheduled_value_minor, change_order_id NULL, cost_code_id NULL, sort_order, + sync`). SOV total must equal contract value including approved COs.
- [x] **P6-38** `progress_applications` (AIA-style): `id, company_id, sov_id, application_no, period_to, status, + sync`; `progress_application_lines`: `sov_line_id, previous_completed_minor, this_period_minor, stored_materials_minor, percent_complete, retainage_minor`.
- [x] **P6-39** AIA math: for each line, total completed and stored = previous + this period + stored materials; balance to finish; retainage = retainage_pct × completed work (+ stored materials retainage if configured). Support **retainage step-down** (e.g. 10% → 5% at 50% completion, configurable trigger), a **G703 Column F stored-materials roll-forward guard** (stored materials moved into Column E as installed are deducted from Column F so Column G is not double-counted), and **stored-materials backup document attachments** per application line. Application totals: original contract sum, net change by COs, contract sum to date, total completed and stored, retainage, total earned less retainage, less previous certificates, **current payment due**, balance to finish including retainage.
- [x] **P6-40** Percent-complete progress draws for non-AIA jobs: draw = revised contract × % complete − prior billed − retainage (floor at 0; warn on negative).
- [x] **P6-41** Time & materials billing: bill approved labor hours × billable rates + materials at cost × markup + equipment charges; attach backup detail.
- [x] **P6-42** Retainage release invoice at completion; track retainage receivable.
- [x] **P6-43** Credit memos linked to invoices; cannot exceed invoice balance unless policy allows.
- [x] **P6-44** Invoice PDFs from templates (Phase 4), including AIA G702/G703-style layout; clearly label as "AIA-style" unless licensed official forms are used (record licensing note).
- [x] **P6-45** Invoice reminders: list overdue invoices with days overdue; generate reminder drafts (sending in Phase 10).
- [x] **P6-46** Cash-flow forecast: combine AR due dates, scheduled future draws/milestones, and upcoming AP (vendor bills due) and sub pay runs by week; chart + table.
- [x] **P6-47** AR aging report with columns `Current`, `>30`, `>60`, `>90`, `>120`, and `Open Bal` laid out with tight, identical gaps and no large empty gaps (**U-13**); full keyboard navigation.
- [x] **P6-48** Posted invoices are immutable except status/payment fields; corrections via void + reissue or credit memo.
- [x] **P6-56** **Derived financial totals are recomputed, never merged.** Stored totals such as invoice `amount_paid_minor`/`balance_minor` and job `contract_value_minor` (updated by approved change orders) are derived caches: every replica recomputes them from append-only source events (payments, allocations, ledger postings, approved change orders), which merge by union on id, so concurrent payments or change orders are never lost to field-level LWW. Financial aggregates (estimates, invoices, change orders, pay runs) use **aggregate-level optimistic concurrency** (`row_version`/HLC of the aggregate root) instead of blind field-level LWW.
- [x] **P6-57** Billing applies the construction tax engine (P3-63): invoice tax follows the job/contract `tax_treatment`, the `tax_on_gross_vs_net_retainage` setting, and valid `tax_exemption_certificates` (expired certificates warn).

#### 6.F Agent tools, dry-run previews & domain events (Time, POs, Job Costing, WIP & Billing)

- [x] **P6-49** MCP query tools: `time.list_entries`, `time.summary_by_job`, `po.list`, `po.get`, `receiving.list`, `bills.list`, `job_cost.get_five_column`, `job_cost.get_wip`, `billing.list_invoices`, `billing.get_sov`, `billing.ar_aging`, `billing.cash_flow_forecast`. Pay-rate fields hidden unless the agent has explicit permission.
- [x] **P6-50** MCP proposal tools with `dry_run`: `time.propose_entries` (batch timesheet drafts), `po.draft`, `po.match_receipt` (agent proposes a 3-way match result/exception resolution with preview of committed/actual effects), `bill.draft`, `job_cost.propose_forecast_adjustment`, `billing.draft_invoice`, `billing.draft_progress_application`, `billing.draft_credit_memo`.
- [x] **P6-51** Agents never approve timesheets, bills, matches, forecast overrides, invoices, or payments; these approvals remain human actions. Agent-drafted invoices stay `draft` and are excluded from AR/WIP billed totals until approved and posted by a human.
- [x] **P6-52** Receipt OCR hook (P6-17) may be fulfilled by an agent: agent reads receipt image/text (untrusted) and stages `bill.draft` / expense drafts for human review.
- [x] **P6-53** Domain events: `time.submitted`, `time.approved`, `po.issued`, `po.received`, `po.match_proposed` (match proposed or exception found; distinct from the `po.match_receipt` tool), `bill.exception`, `margin.eroding` (margin erosion alert raised), `job_cost.variance_threshold_crossed`, `wip.overbilled`, `wip.underbilled`, `invoice.overdue`, `invoice.posted`, `payment.received`.
- [x] **P6-54** Review Queue rendering: 3-way match proposals show PO/receipt/bill comparison; invoice drafts show computed totals, retainage, and AIA figures; forecast adjustments show EAC/margin before/after.
- [x] **P6-55** Dollar limits apply to agent billing/PO/pay proposals; exceeding limits escalates with a visible warning in the Review Queue or is denied per policy.

### Automated Tests

- [x] **P6-T1** Unit: overtime split rules (daily, weekly, double time) with table-driven cases; prevailing wage rate selection by date.
- [x] **P6-T2** Unit: 3-way match within/outside tolerances; partial receipts and backorders.
- [x] **P6-T3** Integration: committed cost increases on PO issue and decreases when bill approved; reversals restore prior values.
- [x] **P6-T4** Property: job cost ledger sums equal the 5-column figures for random sequences of postings and reversals; ledger is append-only.
- [x] **P6-T5** Unit: ETC/EAC methods and PM override precedence; margin erosion alert thresholds; alert idempotency.
- [x] **P6-T6** Unit: WIP over/underbilling worked examples (hand-computed) match.
- [x] **P6-T7** Unit: AIA application math worked example across 3 periods including change orders, stored materials, and retainage release.
- [x] **P6-T8** Integration: partial payments allocate correctly; balance and status transitions.
- [x] **P6-T9** Integration: SOV total invariant vs contract value incl. approved COs.
- [x] **P6-T10** Golden: invoice and AIA-style PDFs text extraction; XLSX export of job cost grid.
- [x] **P6-T11** UI smoke: approve timesheets → issue PO → receive → enter bill → 3-way match → job cost grid updates → WIP report → create SOV → progress application → invoice PDF → record partial payment → AR aging → cash-flow forecast. Screenshots.
- [x] **P6-T12** MCP: dry runs of `po.match_receipt`, `billing.draft_invoice`, and `billing.draft_progress_application` return figures equal to UI/hand calculations and persist nothing.
- [x] **P6-T13** Integration: agent-drafted invoice excluded from AR aging, WIP billed-to-date, and job revenue until human approval/posting.
- [x] **P6-T14** Events: `margin.eroding` emitted once per threshold crossing; `po.match_proposed` emitted on match/exception.
- [x] **P6-T15** Security: agents cannot approve timesheets/bills/invoices, post ledger entries, or record payments; pay rates hidden without permission.
- [x] **P6-T16** Integration: derived totals — two replicas receive the same payments/allocations/approved COs in different orders and recompute identical `amount_paid_minor`, `balance_minor`, and `contract_value_minor`; a stale cached total never overwrites a recomputed one.
- [x] **P6-T17** Unit: tax engine per `tax_treatment` (including AZ 65% prime contracting and MRRA), gross vs. net-of-retainage tax, exemption certificate expiry; AIA retainage step-down and stored-materials roll-forward without Column G double-counting.

### Phase Exit Gate

- [x] **P6-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P6-G2** Real compiled app run-through of P6-T11 with screenshots; job cost figures cross-checked against hand calculations in the evidence log. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P6-G4** Agent safety gate: costing/billing MCP tools pass P6-T12 … P6-T15; evidence shows agent invoice/match drafts staged and approved by a human, with money totals unchanged before approval.
- [ ] **P6-G3** Evidence log complete; Phase 6 PRs (small, single-purpose) merged after passing the merge gates in **P-31**. At this point the standalone desktop app covers the core office production loop from lead to billing.
- [ ] **P6-G5** **Play-test checkpoint (after Phase 6):** The owner (or a designated tester) runs the real compiled app through the full financial loop (lead → estimate → proposal → contract → execution/COs → costing → billing → payment → AR aging/WIP) and cross-checks figures; feedback recorded in `docs/evidence/phase-6.md` and blocking issues fixed before Phase 7.

---
## Phase 7 — Maximum Customizability Engine (All 6 Layers + 5 Trade Starter Packs)

### Goal & Prerequisites

**Goal:** Make the platform customizable without a programmer across all six layers: (1) custom entities, typed fields & rollups; (2) state machines & event automations; (3) visual screen, form & view builder; (4) estimating formula engine & pricebooks; (5) visual document & PDF template designer; (6) plugin SDK, scripting, webhooks & API. Ship the five trade starter packs (Painting & Finishing, General Contractor, Residential Remodel, MEP / Field Service, Roofing & Exterior) as installable bundles.

**Prerequisites:** Phase 6 exit gate passed. The `formula` crate from Phase 3 and template model from Phase 4 exist.

### Crates / Files Created or Modified

- `crates/custom-engine` (new), `crates/plugin-host` (new), `crates/formula`, `crates/doc-templates`, `crates/storage-sqlite`, `apps/desktop-app`
- `migrations/sqlite/0022_custom_metadata.sql`, `0023_workflows_automations.sql`, `0024_views_layouts.sql`, `0025_plugins_webhooks.sql`, `0026_trade_packs.sql`
- `packs/painting/`, `packs/gc/`, `packs/remodel/`, `packs/mep/`, `packs/roofing/`
- `docs/custom-engine.md`, `docs/trade-pack-format.md`, `docs/plugin-sdk.md`, `docs/evidence/phase-7.md`

### Implementation Checkboxes

#### 7.A Metadata foundation

- [x] **P7-01** `meta_entities`: `id, company_id, api_name (snake_case unique per company), label_singular, label_plural, is_builtin, base_table NULL (for built-ins), icon, + sync`. Register all built-in entities (accounts, sites, contacts, leads, jobs, estimates, proposals, contracts, change orders, work orders, purchase orders, invoices, subcontractors, …).
- [x] **P7-02** `meta_fields`: `id, company_id, entity_id, api_name, label, field_type, is_required, is_unique, default_value JSON, options JSON, lookup_entity_id NULL, formula_expression NULL, rollup_config JSON NULL, validation JSON, is_sensitive, sort_order, is_archived, + sync`.
- [x] **P7-03** Field types: text, long text, integer, decimal, currency, percent, area unit, linear unit, date, datetime, boolean, single select, multi select, email, phone, URL, formula, lookup (linked record), rollup, GPS pin, signature, file, user, color.
- [x] **P7-04** `api_name` rules: lowercase letters, digits, underscore; must start with a letter; reserved words rejected; immutable after creation (label can change).
- [x] **P7-05** Metadata changes are versioned (`meta_schema_version` per company) and logged in change_log; sync-ready like other tables.

#### 7.B Layer 1 — Custom entities, typed fields & rollups

- [x] **P7-06** Built-in entities store custom values in their `custom_values` JSON column (G-10); validate on write against `meta_fields` (type, required, unique, options, ranges).
- [x] **P7-07** Custom entities store records in `custom_records`: `id, company_id, entity_id, display_name, values JSON, + sync`; indexes on entity_id and company_id.
- [x] **P7-08** Relationships: lookup fields link to built-in or custom records; enforce referential integrity in the engine (target exists, same company, not deleted); define delete behavior (restrict / clear / cascade soft delete).
- [x] **P7-09** Formula fields: expression over same-record fields and lookups; recomputed on dependency change; stored cached value with dependency tracking.
- [x] **P7-10** Rollup fields: aggregate (count, sum, avg, min, max) over related records via a lookup/relationship, with optional filter condition; recomputed incrementally when related records change.
- [x] **P7-11** Search/sort/filter on custom fields: maintain expression indexes or a side table `custom_field_index (company_id, entity_id, record_id, field_id, value_text, value_num)` updated on write; add custom field text to FTS where useful.
- [x] **P7-12** Field changes that would invalidate existing data (type change, new required) run a validation scan and show affected records; destructive changes require confirmation and keep old values in change_log.
- [x] **P7-13** Custom entity designer UI: create/edit entity, add/reorder fields, configure options and validation, archive fields; preview form.
- [x] **P7-14** Custom entity record screens generated automatically: list grid + detail form with relationships.
- [x] **P7-15** Schema changes apply live without restart (metadata-driven), and without per-field SQL migrations.

#### 7.C Layer 2 — State machines & event automations

- [x] **P7-16** `workflows`: `id, company_id, entity_id, name, state_field, is_active, version, + sync`; `workflow_states`: `id, workflow_id, api_name, label, color, is_initial, is_terminal, sort_order`; `workflow_transitions`: `id, workflow_id, from_state_id, to_state_id, label, guard_expression NULL, required_permission NULL, requires_approval`.
- [x] **P7-17** Migrate built-in status logic (jobs, leads, estimates, proposals, contracts, work orders, invoices) onto configurable workflows with defaults identical to current behavior.
- [x] **P7-18** Guards evaluated by `formula` with access to record fields, related records (e.g. deposit invoice paid, sub COI status); failing guard blocks transition with the guard's message.
- [x] **P7-19** `automations`: `id, company_id, name, is_active, trigger_kind (record_created|record_updated|field_changed|state_changed|schedule|date_reached|overdue_timer|webhook_received|manual), trigger_config JSON, condition JSON, + sync`; `automation_actions`: `id, automation_id, sort_order, action_kind (create_record|update_fields|create_task|create_work_order|send_email|send_sms|generate_pdf|post_webhook|request_approval|transition_state), action_config JSON`.
- [x] **P7-20** Condition builder UI using the table adapter's condition builder if available (inspect), otherwise a custom AND/OR group editor; conditions compile to `formula` expressions.
- [x] **P7-21** Automation runtime: durable queue `automation_runs` (`id, automation_id, trigger_event, status, attempts, last_error, scheduled_for, started_at, finished_at`); runs in background; retries with backoff; failures visible in UI.
- [x] **P7-22** Loop prevention: max cascade depth (e.g. 5), dedupe identical runs, detect automation cycles.
- [x] **P7-23** Scheduled and overdue triggers evaluated by a local scheduler task (runs on startup and every minute); idempotent per due occurrence.
- [x] **P7-24** Approval actions create `approval_requests` (`id, company_id, subject_table, subject_id, requested_by, approver_role/user, status, decided_by, decided_at, comment`); pending approval pauses the transition.
- [x] **P7-25** Email/SMS/webhook actions in standalone mode create drafts/outbox items (`notification_outbox`) and execute only if a local sending configuration exists; server execution arrives in Phase 10.
- [x] **P7-26** Automation run history viewer with inputs, outputs, and errors; "test run" (dry run) mode.

#### 7.D Layer 3 — Visual screen, form & view builder

- [x] **P7-27** `form_layouts`: `id, company_id, entity_id, name, role_id NULL, job_type NULL, layout JSON (tabs → sections → rows → fields, collapsible flags, visibility rules), is_default, + sync`.
- [x] **P7-28** Form layout editor: add tabs/sections, drag-and-drop fields (with keyboard alternative: move up/down/left/right), set conditional visibility rules by role, job type, or field values.
- [x] **P7-29** `saved_views`: `id, company_id, entity_id, name, view_kind (table|kanban|gantt|calendar|pivot), config JSON (columns, filters, sort, grouping, kanban field, date fields, pivot rows/columns/values), owner_user_id NULL, shared_role_ids, + sync`.
- [x] **P7-30** View renderers over the same data: table (grid), kanban (group by select/state), gantt/timeline (start/end date fields), calendar (date field), pivot (rows, columns, aggregate values).
- [x] **P7-31** Role-specific default views and forms (roles become real in Phase 8; standalone uses local profile roles).
- [x] **P7-32** Workspace layouts: dockable multi-panel/multi-monitor layouts persisted per user through shell/settings adapters; save/load named workspaces.
- [x] **P7-33** Navigation customization: show/hide/reorder sidebar sections, add custom entities to navigation.

#### 7.E Layer 4 — Estimating formula engine & pricebooks (advanced)

- [x] **P7-34** Extend `formula` with lookup tables (`formula_lookup_tables`: name, key columns, value columns), tiered/conditional pricing (`tier(qty, table)`), and unit conversion tables.
- [x] **P7-35** Parametric assemblies UI: define parameters with units and defaults; preview recalculation of labor, materials, sub pay as parameters change.
- [x] **P7-36** Versioned rate cards per company, branch, client tier, or subcontractor; estimate chooses rate card explicitly; snapshot on use.
- [x] **P7-37** Formula editor with syntax highlighting, autocomplete of variables/functions, live evaluation against sample inputs, and error messages with position.
- [x] **P7-38** Named formula library (`formula_library`: name, expression, description, trade pack source) reusable in estimates, custom fields, guards, and templates.

#### 7.F Layer 5 — Visual document & PDF template designer

- [x] **P7-39** WYSIWYG template designer for the Phase 4 template model: canvas with page preview, drag/resize blocks, alignment guides, snap to grid.
- [x] **P7-40** Property panels for each block: fonts, sizes, colors, borders, table columns, number formats.
- [x] **P7-41** Merge-field picker listing fields of the target entity, related entities, and custom fields.
- [x] **P7-42** Conditional block editor (show/hide based on job type, recipient role, detail level, field values) with preview toggles.
- [x] **P7-43** Recipient-role rendering: client vs sub vs internal versions (e.g. masked prices for subs).
- [x] **P7-44** Template versioning, duplicate, import/export as files; undo/redo in the designer.
- [x] **P7-45** Output to vector PDF (PDF writer adapter) and DOCX (DOCX writer adapter) with embedded fonts and branding.

#### 7.G Layer 6 — Plugin SDK, scripting, webhooks & API

- [x] **P7-46** Choose plugin runtime(s): Rhai for lightweight scripts and/or Wasmtime for WASM plugins; record decision in ADR. Both must be sandboxed.
- [x] **P7-47** Plugin manifest: name, version, capabilities requested (read entities, write entities, generate documents, network hosts allowlist), entry points (functions, automation actions, formula functions).
- [x] **P7-48** Host API exposed to plugins: read/query records (company-scoped), create/update **only through `app-commands` as a scoped agent principal** (never directly through `UnitOfWork` or repositories, per **G-16**, **W-02**, and P7-77), emit events, log; no direct filesystem, network, or process access unless capability granted. Plugin writes follow approval policy and proposal staging like any agent.
- [x] **P7-49** Resource limits: CPU/instruction fuel, memory cap, wall-clock timeout; plugin crash cannot crash the app.
- [x] **P7-50** Plugin manager UI: install from file, enable/disable, view capabilities, view logs, uninstall.
- [x] **P7-51** Custom automation actions and custom formula functions registered by plugins.
- [x] **P7-52** Webhooks: `webhook_subscriptions` (`id, company_id, url, events, secret_ref, is_active`); outbound delivery queue with HMAC signature, retries, and delivery log. Standalone mode delivers only if network available; server mode in Phase 8/10.
- [x] **P7-53** Local API surface definition: document REST resource shapes for every built-in and custom entity (implemented as HTTP on the server in Phase 8; locally expose an optional loopback API only if enabled in settings).
- [x] **P7-54** API keys/tokens model designed now (`api_tokens`: hashed token, scopes, expires_at) and implemented on the server in Phase 8.

#### 7.H Trade packs

- [x] **P7-55** Define trade pack bundle format (`docs/trade-pack-format.md`): manifest (id, name, version, min app version, dependencies), entities, fields, relationships, workflows, automations, form layouts, saved views, formula library, assemblies, cost codes, pricebook templates, document templates, folder templates, terminology overrides (e.g. "Job" → "Service Ticket"). Packs are data only (no code) unless they reference signed plugins.
- [x] **P7-56** `installed_packs`: `id, company_id, pack_id, version, installed_at, manifest_hash, + sync`; `pack_objects` mapping pack items to created metadata ids for upgrades/uninstall.
- [x] **P7-57** Install: validate manifest, dry-run diff (what will be created/changed), apply in one transaction, record mappings.
- [x] **P7-58** Upgrade: apply additive changes; never overwrite user-modified objects without showing a conflict diff. Uninstall: archive pack objects that have data; remove unused ones after confirmation.
- [x] **P7-59** Export current company configuration as a pack (for sharing/backup of customizations).
- [x] **P7-60** **Painting & Finishing pack** (**built first** as the reference painting pack; its format, install/upgrade/uninstall behavior, and tests define the pattern the other four packs follow): entities Rooms/Elevations, Surface Prep Profiles, Paint Color & Sheen Schedules, Sub Crew Assignments; workflow Lead → Walkthrough → Estimate → Color Sign-off → Sub WO Issued → Prep/Prime/Finish → Touch-up Punch → Final Draw; formulas `Gallons = ceil((WallSqFt * Coats) / SpreadRate * (1 + WastePct))` and `SubLabor = SqFt * SurfaceRate * DifficultyMultiplier`; documents Room-by-Room Proposal, Color Approval Sheet, Subcontractor Work Order (prices masked), Final Walkthrough Sign-off.
- [x] **P7-61** **General Contractor pack:** entities Cost Codes (CSI), Bid Packages, RFIs, Submittals, Schedules of Values (G702/G703), Lien Waivers (map to built-ins where they exist); workflow ITB → Bid Leveling → Prime Contract → Subcontracts & COIs → Progress Draws → Retainage Release → Closeout; formulas `DrawAmount = (ScheduledValue * PctComplete) - PriorBilled - Retainage` and `BurdenedCost = Direct + OverheadPct + Contingency`; documents AIA-Style Progress Application, Subcontract Agreement, Conditional/Unconditional Lien Waiver, Change Order Directive.
- [x] **P7-62** **Residential Remodel pack:** entities Design Selections, Allowances, Permit Milestones, Client Change Requests, Warranty Items; workflow Consultation → Design/Selections → Fixed Proposal → Permit → Rough-In → Finishes → Final Punch → 1-Yr Warranty; formulas `AllowanceVariance = ActualSelectionCost - AllowanceBudget` and `ClientDelta = Variance * (1 + MarkupPct)`; documents Selection Sheet with Photos, Allowance Reconciliation, Draw Milestone Invoice, Warranty Certificate.
- [x] **P7-63** **MEP / Field Service pack:** entities Service Tickets, Installed Equipment/Serial Assets, Maintenance Agreements, Truck Stock Inventory; workflow Call Intake → Dispatch → On-Site Diagnostic → Good/Better/Best Quote → Repair/Install → Invoice & Collect; formula `FlatRatePrice = (TaskHours * BillableShopRate) + (PartCost * TieredMarkup) + DispatchFee`; documents Service Call Summary, Good-Better-Best Proposal, Equipment Inspection Checklist, Membership Renewal.
- [x] **P7-64** **Roofing & Exterior pack:** entities Roof Measurements (Squares/Pitch), Insurance Claims/Supplements, Material Drop Orders, Crew Tear-Off Logs; workflow Inspection → Measurement & Quote → Insurance/Supplement → Material Drop → Install → Final Inspection → Collect; formulas `SquaresWithWaste = RoofAreaSqFt / 100 * (1 + PitchWasteFactor)` and `Bundles = ceil(SquaresWithWaste * 3)`; documents Photo Inspection Report, Insurance Supplement Breakdown, Crew Labor Order, Workmanship Warranty.
- [x] **P7-65** Pack manager UI: browse bundled packs, preview contents, install, upgrade, uninstall, export.
- [x] **P7-66** First-run wizard offers choosing a trade pack (optional; can be skipped).

#### 7.I Agent-readable custom metadata (self-describing MCP schemas)

- [x] **P7-67** Metadata engine publishes **self-describing JSON Schemas** for every built-in and custom entity: fields, types, required/unique flags, select options, lookup targets, formula fields (read-only), rollups, validation rules, and relationships.
- [x] **P7-68** Publish valid **state transitions** per entity from workflows: current state → allowed transitions, guard descriptions, whether approval is required.
- [x] **P7-69** Publish **pricing formulas** metadata: formula library entries, assembly parameter schemas, lookup tables (names and structure), units, and rate card versions visible to the agent.
- [x] **P7-70** MCP resources/tools: `schema.list_entities` and `schema.describe_entity` (from Phase 1) become metadata-driven; add `schema.describe_workflow`, `schema.list_formulas`, `schema.describe_formula`, `schema.version` (metadata schema version), and MCP resource URIs such as `contractor://schema/entities/<api_name>`.
- [x] **P7-71** Schemas are filtered per agent permissions: entities/fields the agent cannot read are omitted; sensitive fields flagged.
- [x] **P7-72** Dynamic custom-record tools: `custom.query_records`, `custom.get_record`, `custom.propose_record`, `custom.propose_update`, `custom.propose_transition` validate inputs against the published JSON Schemas and route through the Command/Query Layer with `dry_run` and proposal staging.
- [x] **P7-73** Metadata changes (new entity/field, workflow edit, pack install/upgrade/uninstall) bump `schema.version` and emit `schema.changed` so agents refresh; MCP `notifications` for tool/resource list changes are sent if the chosen MCP crate supports them (inspect first).
- [x] **P7-74** Agents cannot change metadata, install packs, or manage plugins unless explicitly granted `admin.manage_customization`, and even then changes are staged for human approval.
- [x] **P7-75** Automations (Layer 2) may call agent-proposal actions ("ask agent to draft…") only by creating domain events/subscriptions; automation actions never bypass approval policy.
- [x] **P7-76** Trade packs may include agent guidance metadata (descriptions of pack entities, common tasks) exposed through schema descriptions; guidance is informational and never grants permissions.
- [x] **P7-77** Plugin host: plugins acting as agents run under an agent principal with scopes; plugin-originated writes go only through `app-commands` (P7-48) and follow the same proposal rules.

### Automated Tests

- [x] **P7-T1** Unit: metadata validation for every field type, api_name rules, required/unique enforcement.
- [x] **P7-T2** Integration: custom entity CRUD, lookups across entities, relationship delete behaviors.
- [x] **P7-T3** Property: rollups equal recomputation from scratch after random sequences of related-record changes.
- [x] **P7-T4** Integration: formula fields recompute when dependencies change; circular formula dependencies rejected.
- [x] **P7-T5** Unit: workflow transition guards (deposit unpaid, COI expired) block with messages; approvals pause transitions.
- [x] **P7-T6** Integration: automation triggers (create, update, field change, schedule, overdue) execute actions once; cascade depth limit stops loops.
- [x] **P7-T7** Integration: built-in workflows reproduce pre-Phase-7 status behavior exactly (regression suite).
- [x] **P7-T8** Unit: saved view configs validate; pivot aggregation matches SQL aggregation.
- [x] **P7-T9** Golden: designer-edited template renders same PDF text as the JSON-defined equivalent.
- [x] **P7-T10** Security: plugin cannot access filesystem/network without capability; infinite loop plugin is stopped by fuel/timeout; memory cap enforced.
- [x] **P7-T11** Integration: webhook delivery signs payloads and retries on failure (local test HTTP server).
- [x] **P7-T12** Integration: each of the 5 trade packs installs on a fresh company, creates expected objects, evaluates its sample formulas with known inputs to expected outputs, and renders its document templates; upgrade and uninstall behave as specified.
- [x] **P7-T13** UI smoke: create custom entity "Paint Rooms" → add fields → add rollup → build form layout → create kanban view → add workflow guard → add automation → design proposal template → install Painting pack. Screenshots.
- [x] **P7-T14** MCP: after creating a custom entity and fields, `schema.describe_entity` returns a JSON Schema matching the metadata; a generic JSON Schema validator accepts valid records and rejects invalid ones.
- [x] **P7-T15** MCP: workflow transitions published match allowed transitions; guarded/approval transitions are labeled.
- [x] **P7-T16** MCP: installing each trade pack makes its entities discoverable via schema tools without code changes; uninstall removes/archives them from schemas.
- [x] **P7-T17** Security: schema output omits entities/fields hidden from the agent; agent metadata changes are staged or denied.

### Phase Exit Gate

- [x] **P7-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [x] **P7-G2** Real compiled app run-through of P7-T13 with screenshots, plus one screenshot per installed trade pack's navigation/workflow. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P7-G3** Existing Phase 1–6 features still pass their smoke tests after built-in workflows were migrated.
- [x] **P7-G5** Agent safety gate: P7-T14 … P7-T17 pass; transcript shows an MCP agent discovering a user-defined custom entity and staging a record proposal validated by the published JSON Schema.
- [ ] **P7-G4** Evidence log complete; Phase 7 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 8 — Optional Central Server (Single-Binary SQLite WAL + PostgreSQL RLS, Auth, RBAC & Audit)

### Goal & Prerequisites

**Goal:** Build the optional single-binary Rust server that multiple desktops and portals can connect to. It supports two storage backends behind one repository interface: **SQLite in WAL mode** (with Litestream for continuous backup) for frictionless single-company self-hosting, and **PostgreSQL via sqlx with Row-Level Security** for larger or multi-node teams. Add authentication, RBAC and field-level permissions, multi-company/branch isolation, immutable audit log, API, health checks, and backups. The desktop remains fully usable without the server. Sync is Phase 9.

**Prerequisites:** Phase 7 exit gate passed (server must serve custom entities and metadata too).

### Crates / Files Created or Modified

- `apps/server-app` (new), `crates/storage-pg` (new), `crates/storage-core` (backend-neutral traits extended), `crates/security` (new), `crates/storage-sqlite` (server mode options)
- `migrations/pg/0001_*.sql …` mirroring SQLite schema with PostgreSQL types, `migrations/sqlite/0027_auth_rbac.sql`
- `deploy/` (systemd unit, Dockerfile, docker-compose examples, Litestream config example)
- `docs/server-operations.md`, `docs/security-model.md`, `docs/api.md`, `docs/adr/ADR-0003-storage-backends.md`, `docs/evidence/phase-8.md`

### Implementation Checkboxes

#### 8.A Server skeleton

- [x] **P8-01** Create `apps/server-app` binary `ca-server` using `axum` for HTTP/JSON + WebSocket; add `tonic` gRPC only if chosen for sync transport (decide in ADR-0003; WebSocket is sufficient for v1).
- [x] **P8-02** Configuration via TOML file + environment variables + CLI flags (precedence documented): listen address, TLS cert/key or reverse-proxy mode, backend (`sqlite` | `postgres`), database path/URL, data dir for blobs, backup settings, log level, LAN-only mode.
- [x] **P8-03** Structured logging (`tracing`) with request ids; never log passwords, tokens, or secrets.
- [x] **P8-04** Health endpoints: `/healthz` (process alive), `/readyz` (DB reachable, migrations current), `/version` (server version, protocol version, schema version, backend).
- [x] **P8-05** Graceful shutdown on SIGTERM/Ctrl+C: stop accepting, finish in-flight requests, checkpoint WAL (SQLite), close pools.
- [x] **P8-06** TLS: serve HTTPS directly with rustls when certs configured; otherwise bind to localhost/LAN and document reverse-proxy TLS. Reject plain HTTP for non-loopback unless explicitly allowed for LAN testing.
- [x] **P8-07** Verify `server-app` has no egui/UI dependency (`scripts/check-deps.sh`); headless doc-engine only.

#### 8.B Storage backend abstraction

- [ ] **P8-08** Define backend-neutral repository/UnitOfWork traits in `storage-core` that both SQLite and PostgreSQL implement; domain services depend only on traits.
- [x] **P8-09** SQL dialect notes: use a restricted SQL subset or per-backend query modules; avoid SQLite-only functions in shared logic; document differences (UPSERT syntax, JSON functions, boolean types, timestamps). Define the **canonical checksum serialization** used for cross-backend verification (P8-23, P9-35): canonical lowercase UUID text, UTC RFC 3339 timestamps with fixed millisecond precision, booleans as `true`/`false`, JSON with sorted keys and no insignificant whitespace, decimals/quantities in canonical text, money as integer minor units, NULLs encoded distinctly.
- [x] **P8-10** Run the same repository conformance test suite against both backends (PostgreSQL tests use a disposable container or local instance; skip with explicit message if unavailable, and CI provides PostgreSQL service).

#### 8.C SQLite server backend (single-company self-hosting)

- [ ] **P8-11** Server opens its SQLite file with WAL, foreign_keys=ON, busy_timeout, and `synchronous=FULL` (P0-37); one writer queue + read pool (as desktop). The SQLite server backend is single-node/single-writer (Section 2.2).
- [x] **P8-12** Enforce: the server process owns the database file on local disk. On startup, detect network filesystem paths (UNC, SMB/CIFS, NFS) and refuse to start with a clear error message.
- [x] **P8-13** Enforce single server process per SQLite file with a lock file; second instance exits with explanation.
- [x] **P8-14** Provide Litestream configuration example replicating the server DB to local disk/S3-compatible storage; document restore procedure; test backup + restore in CI or locally if Litestream is installed (record if not). Document that Litestream is asynchronous DR backup with non-zero RPO, not HA failover.
- [x] **P8-15** Server-side scheduled backups (online backup API) in addition to Litestream; retention policy.

#### 8.D PostgreSQL backend (scale-up)

- [x] **P8-16** Create `crates/storage-pg` using `sqlx` with connection pooling, statement timeouts, and TLS to the database when configured.
- [x] **P8-17** Write PostgreSQL migrations mirroring the SQLite schema: `UUID` ids, `TIMESTAMPTZ`, `JSONB` for `custom_values`, `BIGINT` money minor units, `TEXT` HLC, constraints and indexes equivalent to SQLite (including partial unique indexes `WHERE deleted_at IS NULL`). Document PostgreSQL equivalents for the SQLite append-only triggers (P0-41, P0-56: revoke UPDATE/DELETE from the app role plus BEFORE UPDATE/DELETE triggers that raise) and FTS triggers (P2-21: `tsvector` maintenance triggers).
- [x] **P8-18** PostgreSQL full-text search using `tsvector` + GIN indexes (and `pg_trgm` for fuzzy) behind the same search interface as FTS5.
- [x] **P8-19** Row-Level Security: enable RLS on every tenant table; policies restrict rows to `company_id = NULLIF(current_setting('app.company_id', true), '')::uuid` (missing or empty setting yields no rows, never an error or leak); set `app.company_id`, `app.user_id`, `app.role` per transaction with `SET LOCAL` inside an **explicit transaction wrapper** so it is safe behind PgBouncer transaction pooling.
- [ ] **P8-20** Application connects as a non-superuser role without `BYPASSRLS`; migrations run under a separate role. Apply `FORCE ROW LEVEL SECURITY` on every tenant table so the table owner cannot bypass RLS, and run isolation tests under the table-owner role as well as the app role.
- [x] **P8-21** Branch-level restrictions where configured (user limited to branches) enforced by additional policy or query filters; document.
- [x] **P8-22** SQLite backend enforces the same company isolation in repository code (every query includes company_id) since SQLite has no RLS; conformance tests prove identical isolation.
- [ ] **P8-23** Migration tooling between backends: export SQLite server DB → import into PostgreSQL with validation (row counts, checksums per table) — used when a company outgrows SQLite.

#### 8.E Authentication

- [x] **P8-24** `users` (server accounts): `id, email_normalized, display_name, password_hash, is_active, mfa_enabled, created_at, last_login_at`; `user_company_memberships`: `user_id, company_id, role_id, branch_scope`.
- [x] **P8-25** Password hashing with Argon2id using vetted parameters; constant-time verification; password policy (minimum length) configurable.
- [x] **P8-26** Login endpoint issuing short-lived access tokens (JWT or opaque) + refresh tokens stored hashed with rotation and revocation; device registration on login returns/records `device_id`.
- [x] **P8-27** Rate limiting and lockout/backoff on failed logins; audit failed attempts.
- [x] **P8-28** Optional TOTP MFA; recovery codes stored hashed.
- [x] **P8-29** Optional OIDC login (for companies using an identity provider) behind a feature flag; design documented even if deferred.
- [x] **P8-30** First-server-start bootstrap: create initial admin via CLI command or one-time setup token printed to server log; never a default password.
- [x] **P8-31** Password reset by admin; self-service reset only when email is configured (Phase 10).

#### 8.F Authorization: RBAC & field-level permissions (Domain 12)

- [x] **P8-32** `roles`: `id, company_id, name, is_system, + sync`; `role_permissions`: `role_id, permission_key` where keys follow `<entity>.<action>` (view, create, edit, delete, approve, export) plus special keys (`financials.view_margins`, `payroll.view_pay_rates`, `admin.manage_users`, `admin.manage_customization`, `sync.manage`).
- [x] **P8-33** Seed system roles: Owner/Admin, Office Manager, Estimator, Project Manager, Field Lead, Crew, Accounting, Read-only; sensible defaults (Field Lead cannot see margins or pay rates).
- [x] **P8-34** `field_permissions`: `role_id, entity_api_name, field_api_name, access (hidden|read|edit)` for field-level control, including sensitive custom fields and pay rates.
- [x] **P8-35** Authorization middleware checks permissions on every endpoint; field filtering removes hidden fields from responses and rejects writes to non-editable fields.
- [x] **P8-36** Record-level scoping options: e.g. crew/field roles see only jobs they are assigned to.
- [x] **P8-37** Desktop standalone mode uses the same permission model for local profiles (optional local login), so behavior is consistent when connecting to a server.
- [x] **P8-38** Admin UI (desktop Settings → Users & Roles when connected; server CLI for bootstrap) to manage users, roles, and permissions.

#### 8.G Audit log

- [x] **P8-39** Server audit log records who changed what field, when, old → new, from which device, source IP, and request id; backed by `change_log` plus auth events (`audit_events`: login, failed login, permission change, export, backup, restore).
- [x] **P8-40** Append-only enforcement: SQLite triggers; PostgreSQL revoke UPDATE/DELETE on audit tables from the app role + triggers.
- [x] **P8-41** Optional hash chain on audit entries (each entry stores hash of previous) for tamper evidence; verification command.
- [x] **P8-42** Audit viewer with filters (user, entity, record, date range) and export.

#### 8.H API

- [x] **P8-43** REST API `/api/v1/` for built-in entities and custom entities (generated from metadata): list (pagination, filters, sort), get, create, update (with `row_version` optimistic concurrency → 409 on conflict), soft delete, restore.
- [x] **P8-44** Consistent error format (code, message, details, request id); validation errors list fields.
- [x] **P8-45** Blob upload/download endpoints with content hash verification and size limits.
- [x] **P8-46** OpenAPI document generated/maintained for the API; `docs/api.md`.
- [x] **P8-47** API tokens with scopes for integrations/plugins (from P7-54).
- [x] **P8-48** WebSocket endpoint for server events (change notifications) — used by sync in Phase 9.
- [ ] **P8-49** Webhook delivery worker on the server for `webhook_subscriptions` (from Phase 7).
- [ ] **P8-50** Server-side automation scheduler executes scheduled/overdue automations and notification actions centrally (avoids duplicate runs from multiple desktops); desktop stops running its own scheduler for synced companies when connected (finalized in Phase 9).

#### 8.I Multi-company & operations

- [x] **P8-51** Multi-company on one server: companies isolated; users may belong to multiple companies with different roles; shared or isolated catalogs per company setting (catalog sharing via explicit share table).
- [x] **P8-52** Branch support: branch-scoped data and consolidated company reporting.
- [x] **P8-53** Data export endpoints (JSON/CSV/SQL) for admins; export events audited.
- [x] **P8-54** Deployment artifacts: systemd unit, Dockerfile (non-root user), docker-compose example with PostgreSQL and with SQLite+Litestream; LAN-only/air-gapped mode notes.
- [x] **P8-55** `docs/server-operations.md`: install, configure, TLS, backups, restore, upgrade (run migrations with pre-migration backup), monitoring, log locations.

#### 8.J Server MCP interface, agent principals, scoped RBAC & limits, event hooks

- [ ] **P8-56** Expose the **same MCP/JSON-RPC interface** (same tool names, schemas, result envelopes, `dry_run`, idempotency, tool annotations) from `ca-server` over HTTPS using the MCP **Streamable HTTP** transport (not a custom WebSocket transport or static tokens). Authenticate agents as an **OAuth 2.1 Resource Server**: Protected Resource Metadata (**RFC 9728**), Resource Indicators (**RFC 8707**), and Client ID Metadata Documents (**CIMD**, replacing deprecated Dynamic Client Registration); server-issued agent tokens (P8-57) remain available for LAN/self-hosted setups without an identity provider. Verify details against the current MCP specification and record sources. Tool implementations are the same `agent-mcp` registry calling `app-commands`.
- [ ] **P8-57** Dedicated **agent principals** on the server: agent credentials separate from human users and portal users; agent tokens hashed, rotatable, expiring, revocable; optional mTLS or IP allowlist for LAN deployments.
- [ ] **P8-58** **Scoped per-agent RBAC**: agent scopes map onto the permission model (P8-32 … P8-36) and can only narrow, never exceed, the permissions of the human/role that sponsors the agent; field-level permissions apply to agent reads and proposals.
- [ ] **P8-59** **Dollar and rate limits per agent** enforced server-side (per proposal, per day, per period; calls per minute/day; proposals per day); limit breaches audited.
- [ ] **P8-60** PostgreSQL: RLS applies to agent sessions via `app.company_id` plus agent identity; SQLite backend enforces the same in repository/command code; conformance tests cover both.
- [ ] **P8-61** Server-side Agent Review Queue data available to desktop clients through sync (proposals, proposal events) and via API for approvers; approvals are human-authenticated commands.
- [ ] **P8-62** **Outbound event hooks to wake external agents** (such as Grok Bot): agent webhook subscriptions (`agent_event_subscriptions` with `delivery = webhook`) deliver signed (HMAC) event notifications with event id, type, subject reference, and cursor — not full sensitive payloads; retries with backoff; delivery log; disable on repeated failure.
- [ ] **P8-63** Polling alternative: `events.list` after cursor for agents that cannot receive webhooks; WebSocket subscription for connected agents.
- [x] **P8-64** Hook endpoints must be HTTPS (localhost exempt for testing); protect against SSRF (block private/link-local addresses unless admin allows LAN hooks).
- [ ] **P8-65** Server audit records agent tool calls, proposals, approvals, denials, limit breaches, and hook deliveries.
- [ ] **P8-66** Admin management of server agents: create, scopes, limits, sponsor, rotate, revoke; CLI for bootstrap.
- [x] **P8-67** Update `docs/agent-connect-grok-bot.md` with server connection details (endpoint, auth, scopes, event hooks) and captured transcripts from the real server.
- [ ] **P8-68** Server MCP tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) and MCP **Elicitation** where appropriate (e.g. asking a human for missing input); elicitation never substitutes for Review Queue approval.

### Automated Tests

- [ ] **P8-T1** Conformance: repository test suite passes on SQLite and PostgreSQL backends with identical results.
- [x] **P8-T2** Security: PostgreSQL RLS prevents cross-company reads/writes even if a query omits company filter (test with app role).
- [x] **P8-T3** Security: SQLite backend isolation tests mirror RLS tests.
- [x] **P8-T4** Auth: password hashing/verification, token expiry, refresh rotation, revocation, lockout after repeated failures, MFA flow.
- [ ] **P8-T5** Authorization: permission matrix tests per role and endpoint; field-level hidden fields never appear in responses; writes to read-only fields rejected.
- [x] **P8-T6** Audit: changes produce audit entries with old/new; audit tables reject modification; hash chain verification detects tampering.
- [ ] **P8-T7** API: optimistic concurrency returns 409 on stale `row_version`; pagination stable.
- [x] **P8-T8** Operations: server refuses SQLite path on simulated network filesystem (mock detector) and refuses second instance on same file.
- [ ] **P8-T9** Operations: backup/restore round trip for each backend; Litestream restore if available.
- [ ] **P8-T10** Migration: SQLite server → PostgreSQL migration preserves row counts and checksums.
- [ ] **P8-T11** End-to-end: start compiled server binary (SQLite backend), bootstrap admin, log in, create company data via API, restart server, data persists; repeat with PostgreSQL backend.
- [ ] **P8-T12** Desktop regression: desktop app still launches and works standalone with no server configured.
- [ ] **P8-T13** Contract: the same MCP client test suite passes against desktop stdio, desktop IPC, and server HTTP transports with identical tool schemas and results.
- [ ] **P8-T14** Security: agent cannot exceed sponsor permissions; cross-company access denied on both backends; field-level hidden fields omitted.
- [ ] **P8-T15** Security: dollar/rate limits enforced server-side; revoked/expired agent tokens rejected.
- [ ] **P8-T16** Hooks: webhook deliveries are signed, retried, logged, and contain no hidden fields; SSRF protections block disallowed targets.
- [ ] **P8-T17** Security: agent principals cannot approve proposals on the server.

### Phase Exit Gate

- [x] **P8-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` (including PostgreSQL tests) pass with zero warnings.
- [x] **P8-G2** Real compiled `ca-server` binary runs with SQLite backend and with PostgreSQL backend; health endpoints respond; logs captured.
- [x] **P8-G3** Real compiled desktop app still runs standalone unaffected.
- [ ] **P8-G5** Agent permission-boundary gate: P8-T13 … P8-T17 pass on both SQLite and PostgreSQL backends; real compiled server MCP endpoint exercised by an MCP client with transcripts saved.
- [ ] **P8-G4** Evidence log complete; Phase 8 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 9 — Bidirectional Offline-First Delta Sync & Standalone-to-Server Migration

### Goal & Prerequisites

**Goal:** Turn on optional server connection as a clean toggle: a standalone desktop uploads its existing data to a server once, then keeps a local SQLite replica that works offline and syncs bidirectionally with deterministic, idempotent merges. Multiple desktops converge to the same state; conflicts are resolved by documented rules and surfaced for human review when money or signed documents are involved.

**Prerequisites:** Phase 8 exit gate passed. Day-1 sync columns, outbox, change_log, and HLC from Phase 0 exist on all tables.

### Crates / Files Created or Modified

- `crates/sync-protocol` (completed), `crates/sync-client` (new), `apps/server-app` (sync endpoints), `apps/desktop-app` (connection settings, sync status, conflict UI), `crates/storage-sqlite`, `crates/storage-pg`
- `migrations/sqlite/0028_sync.sql`, `migrations/pg/00xx_sync.sql`
- `docs/sync-protocol.md` (final), `docs/conflict-policy.md`, `docs/evidence/phase-9.md`

### Implementation Checkboxes

#### 9.0 Sync engine evaluation spike

- [x] **P9-49** Before building a custom sync transport, spike proven Postgres↔SQLite / local-first sync engines (e.g. the Apache-2.0 PowerSync Rust crate `powersync`, ElectricSQL, Turso Sync) against this app's requirements: field-level merges, append-only financial events, per-role field omission, custom-schema (Phase 7) sync, agent proposals, and offline standalone → server migration. Record results in an ADR and adopt an engine if it meets them; if staying custom, apply the financial-aggregate concurrency rules in P9-13/P9-17.
#### 9.A Protocol design

- [x] **P9-01** Finalize `docs/sync-protocol.md`: protocol version, authentication, device registration, message shapes, batching, compression, cursors, idempotency keys, error codes, retry/backoff, blob sync, permission scoping, tombstone retention with per-device acknowledged cursors and forced re-snapshot, fast-clock rejection recovery, pulled-delta foreign-key ordering, unique-collision handling, and derived-total recomputation.
- [x] **P9-02** Choose transport: HTTPS for push/pull batches + WebSocket for "changes available" notifications (recommended), or gRPC streaming; document.
- [x] **P9-03** Define change unit: `Change { change_id (UUID), table, row_id, op, fields: {column: value}, base_row_version?, hlc, device_id, company_id, actor_user_id }`. Field-level granularity enables merging edits to different columns of the same row.
- [x] **P9-04** Server assigns a monotonically increasing `server_seq` per company to every accepted change; clients pull by cursor `server_seq`.
- [x] **P9-05** Protocol version negotiation; incompatible versions get a clear "update required" error.

#### 9.B Server sync storage & endpoints

- [x] **P9-06** `server_changes` table (both backends): `server_seq, company_id, change_id UNIQUE, table_name, row_id, op, fields_json, hlc_ts, device_id, actor_user_id, received_at`.
- [x] **P9-07** Per-row, per-column version tracking: `row_field_versions (company_id, table_name, row_id, column_name, hlc_ts, device_id)` or store column HLCs in JSON per row; used to decide winners per field.
- [x] **P9-08** `POST /sync/push`: authenticated, batched, idempotent by `change_id` (re-sent changes are acknowledged without reapplying); validates permissions per table/field; applies changes in a transaction; returns per-change result (accepted, merged, conflict, rejected + reason) and authoritative field values when server state differs.
- [x] **P9-09** `GET /sync/pull?cursor=…&limit=…`: returns changes after cursor visible to the user (company + role/record scoping + field-level filtering), next cursor, `has_more`.
- [ ] **P9-10** Per-role sync scoping: field leads/crew do not receive hidden financial fields (margins, pay rates, client pricing where restricted); scoped-out fields are omitted, not nulled, and clients must not overwrite omitted fields.
- [x] **P9-11** WebSocket notifications tell connected clients when new `server_seq` exists; clients then pull.
- [ ] **P9-12** Blob sync: `POST /blobs/{sha256}` (upload if missing, verify hash), `GET /blobs/{sha256}`, `HEAD` existence check; resumable upload for large files.

#### 9.C Merge & conflict rules

- [x] **P9-13** Default rule: **field-level last-writer-wins by HLC** (ties broken by device_id ordering) — deterministic and convergent regardless of arrival order. **Never** apply blind field-level LWW to stored derived financial totals (`amount_paid_minor`, `balance_minor`, `contract_value_minor`); recompute them from append-only source events (P6-56). Financial aggregates (estimates, invoices, change orders, pay runs) use aggregate-level optimistic concurrency (`row_version`/HLC of the aggregate root); concurrent edits to the same aggregate create a review conflict.
- [x] **P9-14** Soft delete vs update: a delete with later HLC hides the row but keeps later field edits in history; restore is an explicit op; UI can show "deleted by X" with restore for permitted roles.
- [x] **P9-15** Exceptions requiring human review (never silently resolved): changes to **posted/immutable financial documents** (approved estimates, signed contracts, posted invoices, approved pay runs), **signature records**, and **number sequence collisions** (two devices allocated the same human-readable number offline).
- [ ] **P9-16** Number sequences in server mode: allocate from server when online; offline allocations use a device-specific prefix/range or temporary numbers finalized on sync; collisions create a conflict entry.
- [x] **P9-17** Append-only tables (ledger postings, payments and allocations, change_log, signature events) merge by union on id; duplicates by id are ignored. Derived financial totals are recomputed on every replica after applying merged source events.
- [ ] **P9-18** Metadata (custom fields, workflows, layouts) merges field-level LWW, but incompatible schema changes (same api_name, different types created offline) create review conflicts.
- [x] **P9-19** `sync_conflicts`: `id, company_id, table_name, row_id, column_name NULL, local_value, remote_value, local_hlc, remote_hlc, reason, status (open|resolved), resolution NULL, resolved_by, resolved_at, + sync columns`.
- [x] **P9-50** Unique-constraint collisions during delta apply (e.g. two offline devices issued the same `job_number` or sequential number): catch the UNIQUE violation, write a `sync_conflicts` entry (reason `unique_collision`), keep the incoming row parked or renumbered per P9-16, and continue the batch — never abort the sync batch.
- [x] **P9-20** HLC drift protection (G-03): reject changes too far in the future with error code `clock_ahead`; report to client. The client shows the error in sync status with the count of blocked entries and keeps them queued; an admin can **accept** (server-side override, audited) or **rebase** the device clock/HLCs and retry. Test rejection and both recovery paths.

#### 9.D Desktop sync client

- [x] **P9-21** Settings → Server Connection: server URL, test connection (shows server version/protocol), sign in, device name; stores tokens in OS keychain.
- [x] **P9-22** Sync loop in `sync-client`: when online, push pending outbox entries in order in batches; mark `pushed_at` only after server acknowledgement; then pull remote changes and apply them locally in a transaction **without** re-adding them to the outbox (mark applied changes as remote origin). Pulled deltas (not just the initial upload) must satisfy foreign keys with `foreign_keys=ON`: apply in topological order (parents before children), defer FK checks until commit (`PRAGMA defer_foreign_keys = ON`), or park orphan deltas in a retry queue applied when the parent arrives.
- [x] **P9-23** Apply remote changes through a sync-apply path that updates business rows, per-field versions, and change_log (origin = remote), preserving local unpushed edits according to merge rules.
- [ ] **P9-24** Offline behavior: edits continue normally and queue in outbox; connectivity detection with exponential backoff and jitter; resume on reconnect/network change/app start.
- [x] **P9-25** Idempotency: retries after network failure never duplicate changes (stable `change_id` per outbox entry).
- [x] **P9-26** Outbox compaction: before pushing, **logically** coalesce multiple unpushed updates to the same row into one change with the latest values (keeping field-level HLCs) and mark the original outbox rows pushed after acknowledgement — never UPDATE/DELETE outbox payloads, which append-only triggers (P0-41) forbid — without losing ordering constraints for creates/deletes. Standalone retention follows **G-29**.
- [ ] **P9-27** Blob sync client: upload new local blobs referenced by pushed changes; download blobs referenced by pulled attachments on demand or per "keep jobs offline" setting.
- [x] **P9-28** Sync status indicator **in the main chrome** (top bar/status bar, not hidden in Settings): Standalone / Connected (last sync time) / Syncing / Offline (N pending) / Conflicts (N) / Error (details, including `clock_ahead` rejections with the admin accept/rebase action).
- [x] **P9-29** Conflict review UI: list open conflicts with side-by-side values, record context, choose local/remote/manual value; resolving writes a new change with fresh HLC. For posted invoices and signed contracts, always show a **side-by-side conflict diff** of who changed what and when.
- [x] **P9-30** "Work offline" toggle and per-job "keep available offline" for documents/plans.
- [ ] **P9-31** When connected to a server, disable desktop-local schedulers for server-owned jobs (automations, reminders) to prevent duplicates.
- [ ] **P9-51** Tombstone cursors: the server tracks each device's acknowledged cursor; tombstone purge requires all non-retired devices to have acknowledged past them; a device whose cursor is older than the purge watermark is told `resync_required` and performs a full re-snapshot (P9-37 path).

#### 9.E Standalone → server migration

- [x] **P9-32** Migration wizard on desktop: choose server, sign in as admin, choose company mapping (create new company on server or attach to existing empty company), preflight checks (schema versions compatible, server company empty or compatible, disk space), backup local DB automatically before starting.
- [ ] **P9-33** Initial upload: send all non-deleted and soft-deleted rows (tombstones) of all synced tables in dependency order (parents before children), plus metadata, plus blobs; chunked and resumable; progress UI.
- [ ] **P9-34** Preserve ids exactly (UUIDv7), company_id mapping if server assigns a new company id (rewrite consistently), HLC values, and audit history (change_log upload into server audit with origin marker).
- [ ] **P9-35** Verification step: compare per-table row counts and content checksums between desktop and server; show mismatches and stop before switching mode.
- [ ] **P9-36** Switch desktop to connected mode: record server id, initial cursor, mark uploaded outbox entries as pushed, keep local DB as replica.
- [ ] **P9-37** Add another desktop to an existing server company: initial download (snapshot or full pull from cursor 0), blob download per policy, then normal sync.
- [x] **P9-38** "Disconnect from server" (admin): stop syncing, keep local replica as standalone copy; warn about unsynced changes; require confirmation.
- [x] **P9-39** Server company import from desktop backup file (server CLI) for cases where the desktop cannot connect directly.

#### 9.F Observability & limits

- [x] **P9-40** Sync logs on both sides with counts, durations, errors (no sensitive field values at info level).
- [x] **P9-41** Server metrics: push/pull rates, conflicts, rejected changes, lag per device.
- [x] **P9-42** Batch size and payload limits; large syncs chunked; server timeouts handled.

#### 9.G Sync of agent data, proposals & local agents

- [ ] **P9-43** Sync `agent_principals`, `agent_scopes`, `agent_limits`, `agent_proposals`, `agent_proposal_events`, and `domain_events` (never sync raw agent tokens; credential hashes sync only if needed for server-side verification, otherwise credentials are server-managed).
- [ ] **P9-44** Proposal decision conflicts: if two humans decide the same proposal differently on different devices, the first decision accepted by the server wins; the other is surfaced as a conflict; a proposal is applied at most once (idempotent apply keyed by proposal id).
- [ ] **P9-45** Local desktop agents while offline may stage proposals locally; they sync to the server and appear in approvers' Review Queues; applying happens through normal sync after approval.
- [ ] **P9-46** When a desktop is connected to a server, local MCP agents either keep working against the local replica (proposals sync) or are redirected to the server MCP endpoint; choose and document. Revoked agents are enforced after sync.
- [ ] **P9-47** Standalone → server migration uploads agent principals, scopes, limits, proposals, and events with ids preserved; verification includes their counts/checksums.
- [ ] **P9-48** Domain event sequence numbers: server assigns authoritative ordering for hooks; desktops keep local sequences for local agents.

### Automated Tests

- [x] **P9-T1** Property: field-level LWW merge is commutative, associative, and idempotent for random change sets (convergence).
- [x] **P9-T2** Simulation: N virtual devices (3–10) perform random offline edits, deletes, restores, and sync in random order with network failures and duplicate deliveries; all devices and server converge to identical state; run thousands of seeds.
- [x] **P9-T3** Integration: re-sending the same push batch is idempotent.
- [x] **P9-T4** Integration: concurrent edits to different fields of the same row both survive; same field resolves by HLC.
- [x] **P9-T5** Integration: edits to posted invoices / signed contracts on two devices create review conflicts, not silent overwrites.
- [ ] **P9-T6** Integration: offline number allocation collisions detected and surfaced.
- [ ] **P9-T7** Security: pull respects role scoping and field-level permissions; client cannot push changes to fields it cannot edit; scoped-out fields are not overwritten by a client that never received them.
- [x] **P9-T8** Integration: blob upload verifies hash; corrupted upload rejected; download restores identical bytes.
- [ ] **P9-T9** Integration: standalone → server migration uploads all data, checksums match, IDs preserved; interrupted migration resumes; desktop then syncs normally.
- [ ] **P9-T10** Integration: second desktop joins existing company and receives full data.
- [ ] **P9-T11** Chaos: kill desktop mid-push/mid-apply and server mid-push; after restart no data loss or duplicates.
- [ ] **P9-T12** Both backends (SQLite server and PostgreSQL server) pass P9-T3 through P9-T10.
- [ ] **P9-T13** UI smoke: desktop standalone → connect wizard → migrate → edit offline → reconnect → see sync on second desktop client → create conflict → resolve in conflict UI. Screenshots.
- [ ] **P9-T14** Integration: offline agent proposal syncs to server, is approved on another desktop, and applies exactly once on all replicas.
- [ ] **P9-T15** Integration: conflicting proposal decisions resolve deterministically and never double-apply.
- [ ] **P9-T16** Security: revoked agent on server becomes unable to act through a desktop local MCP after sync; tokens are not present in sync payloads.
- [x] **P9-T17** Integration: a pulled child row arriving before its parent (each strategy in P9-22) applies correctly without FK errors or lost rows.
- [x] **P9-T18** Integration: unique-constraint collision during delta apply creates a `sync_conflicts` entry and the rest of the batch applies.
- [ ] **P9-T19** Integration: derived financial totals recomputed identically on all replicas after concurrent payments and change orders on different devices.
- [ ] **P9-T20** Integration: a device offline past tombstone purge is forced to re-snapshot and does not resurrect deleted rows.
- [ ] **P9-T21** Integration: fast-clock (>5 min ahead) rejection surfaces in sync status; admin accept and rebase recovery both unblock the outbox.
- [x] **P9-T22** Integration: logical outbox compaction leaves outbox payload columns untouched (triggers pass) and pushes equivalent changes; standalone retention keeps DB growth bounded.

### Phase Exit Gate

- [x] **P9-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [ ] **P9-G2** Real compiled desktop app and real compiled server run the P9-T13 scenario end to end, with at least two desktop instances (separate data dirs) — screenshots and logs saved. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [x] **P9-G3** Simulation test (P9-T2) results recorded (seeds run, zero divergence).
- [ ] **P9-G5** Agent safety gate: P9-T14 … P9-T16 pass; proposal apply-once invariant holds across simulated multi-device runs.
- [ ] **P9-G4** Evidence log complete; Phase 9 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 10 — Accounting Sync (QuickBooks/Xero), Payments, Comms & Thin Web/Mobile Field/Client/Sub Portals

### Goal & Prerequisites

**Goal:** Complete Domain 9 (accounting sync and online payments), Domain 11 (Client & Sub Portals + Job Communications), and the field-crew mobile companion: two-way, idempotent QuickBooks Online / Xero sync (QuickBooks Desktop is optional/deferred) with a human-readable conflict queue; ACH/card payment links; job-linked email/SMS; and thin web/PWA portals served by the central server for crews (clock-in, photos, daily logs), clients (proposals, selections, schedules, invoices, photos, approvals, e-sign), and subcontractors (work orders, schedules, COI upload, lien waivers, pay status).

**Prerequisites:** Phase 9 exit gate passed (server + sync running). External integrations require credentials from the owner (sandbox accounts first); if credentials are unavailable, implement against recorded fixtures/mocks and leave live-sandbox verification boxes unchecked with a blocker note.

### Crates / Files Created or Modified

- `crates/integrations` (new), `apps/server-app` (integration workers, portal API, portal static serving), `apps/portal-web` (new), `apps/desktop-app` (integration settings, conflict queue UI, communications inbox)
- `migrations/sqlite/0029_integrations.sql`, `0030_portals_comms.sql` and PostgreSQL equivalents
- `docs/integrations/*.md`, `docs/portals.md`, `docs/evidence/phase-10.md`

### Implementation Checkboxes

#### 10.A Integration framework

- [x] **P10-01** Define traits: `AccountingProvider` (customers, vendors, items/accounts, invoices, bills, payments), `PaymentProvider`, `EmailProvider`, `SmsProvider`, `CalendarProvider`.
- [x] **P10-02** Credentials stored only on the server, encrypted at rest with a server-managed key (key file with restricted permissions or OS secret store); never synced to desktops; never logged.
- [x] **P10-03** `integration_connections`: `id, company_id, provider, status, realm_or_tenant_id, connected_at, last_success_at, last_error, settings JSON`.
- [x] **P10-04** `integration_queue` (idempotent outbox for external systems): `id, company_id, provider, entity_table, entity_id, operation, idempotency_key UNIQUE, payload_hash, status (pending|in_progress|succeeded|failed|conflict|skipped), attempts, next_attempt_at, external_id NULL, last_error NULL`.
- [x] **P10-05** `external_links` mapping internal records to external ids with last-synced hashes/versions in both directions.
- [x] **P10-06** Worker with retries, exponential backoff, rate-limit handling (respect provider retry-after), and dead-letter state.
- [x] **P10-07** `integration_conflicts`: `id, company_id, provider, entity, internal_snapshot JSON, external_snapshot JSON, diff JSON, status, resolution`; UI shows human-readable field diff and actions (keep ours, keep theirs, edit, retry, skip).

#### 10.B QuickBooks Online & Xero

- [x] **P10-08** OAuth 2.0 connect flow for QuickBooks Online and Xero using official APIs; verify endpoints, scopes, and token lifetimes against current official docs and record the doc URLs and date checked.
- [x] **P10-09** Import chart of accounts, tax codes, customers, vendors, items; mapping UI to internal accounts/cost codes.
- [x] **P10-10** Push customers/accounts, vendors/subs, invoices (including retainage handling per mapping), payments received, vendor bills, subcontractor payments; pull payments and status changes. **QBO retainage:** standard QuickBooks Online has no native retainage field, so map retainage as gross revenue plus a negative "Retainage Withheld" Service line posting to Balance Sheet `Retainage Receivable` (client side) / `Retainage Payable` (sub side) accounts.
- [x] **P10-11** Idempotency: every push uses a stable idempotency key / request id supported by the provider where available, and checks `external_links` before creating; never create duplicates after retries or timeouts.
- [x] **P10-12** Change detection both ways using provider **webhooks** plus change-data-capture (CDC) queries and **batch** endpoints rather than polling-heavy sync (Intuit App Partner Program API metering makes polling costly); use HTTP timeouts of 30–40 s to stay under Intuit's reduced REST timeout; concurrent edits create conflicts in the queue. Verify current limits against official docs and record sources.
- [x] **P10-13** Void/delete handling mapped explicitly (void internally → void externally where supported).
- [x] **P10-14** Reconciliation report: compare internal vs external totals for invoices, payments, bills over a period; list mismatches.
- [x] **P10-56** Xero: target the **Xero Accounting API** with Tracking Categories for job/cost-code dimensions, not the Xero Projects API.

#### 10.C QuickBooks Desktop (optional / deferred — not required v1 scope)

- [ ] **P10-15** *(Optional/deferred: build only if the owner confirms the company uses QuickBooks Desktop; Intuit ended new US sales of Pro/Premier and retired older connected services, so ROI is low.)* QuickBooks Desktop integration via Web Connector (QBWC) / qbXML: server exposes the SOAP endpoint the Web Connector polls; verify protocol details against official Intuit documentation and record sources.
- [ ] **P10-16** *(Optional/deferred, same condition as P10-15.)* Same mapping, idempotency (track request ids), conflict queue, and reconciliation as QBO.

#### 10.D Payments

- [x] **P10-17** Payment provider adapter (e.g. Stripe or provider chosen by the owner) for card and ACH payment links on invoices; sandbox only until the owner approves production keys.
- [x] **P10-18** Webhook receiver verifies provider signatures, is idempotent by event id, records payments, allocates to invoices, and triggers accounting sync.
- [x] **P10-19** Payment links shown on invoice PDFs/emails and client portal; partial payments supported.
- [x] **P10-20** Refunds/chargebacks recorded and reflected in invoice balances.

#### 10.E Communications (Domain 11)

- [x] **P10-21** Email: inbound via JMAP (craft-jmap adapter, protocol core without sockets — inspect) or IMAP; outbound via SMTP or provider API. Choose libraries after inspecting craft-jmap/craft-mime capabilities.
- [x] **P10-22** Job-linked filing: match messages to jobs/clients by job number in subject, participant email addresses, or reply thread; unmatched messages go to an inbox for manual filing.
- [x] **P10-23** SMS/MMS via provider adapter (e.g. Twilio) with inbound webhook; attach MMS photos to jobs.
- [x] **P10-24** Communications timeline shows email/SMS alongside logged calls/notes on client and job.
- [x] **P10-25** Notification templates and rules: schedule shifts, payment receipts, COI expiry, punch-list completion, invoice reminders; honor recipient preferences and opt-outs.
- [x] **P10-26** Send queued drafts from Phases 5–7 (`notification_outbox`) through the server.
- [x] **P10-27** Calendar: CalDAV two-way sync (inspect craft-dav) for appointments and schedule tasks; conflict handling.

#### 10.F Portal platform

- [x] **P10-28** Choose portal stack: server-rendered HTML + minimal JS, or a lightweight SPA/PWA; record ADR. Portals talk only to the server API.
- [x] **P10-29** Portal authentication separate from internal users: `portal_users` (`id, company_id, kind (client|sub|crew), linked_contact_id/subcontractor_id/employee_id, email, phone, status`); login via magic link or password + optional code.
- [x] **P10-30** Magic links: single-purpose, expiring, single-use tokens (hashed at rest) for approvals/signing without account creation; every use audited (time, IP, user agent).
- [x] **P10-31** Portal authorization: clients see only their own jobs/proposals/invoices/photos marked client-visible; subs see only their WOs, schedules, compliance, pay status; crews see only assigned jobs and never margins/pricing unless permitted.
- [x] **P10-32** PWA basics: manifest, responsive layout for phones, installable, offline viewing of cached assigned data where feasible.
- [x] **P10-33** Accessibility: semantic HTML, labels, keyboard navigation, contrast.
- [x] **P10-34** Security: CSRF protection, secure cookies, content security policy, rate limiting, file upload validation (type/size, malware scanning hook optional).

#### 10.G Field crew portal

- [x] **P10-35** Today's assignments and job details (address, access notes if permitted, pinned specs, color schedules).
- [x] **P10-36** Clock in/out with optional GPS capture and geofence status; cost code selection; offline queue with later submit.
- [x] **P10-37** Daily log entry and photo upload (camera capture), punch item updates.
- [x] **P10-38** View schedule changes and notifications.

#### 10.H Client portal

- [x] **P10-39** View/approve proposals with option selection (add-ons), see totals update; approve/decline recorded with audit trail.
- [x] **P10-40** E-sign contracts and change orders in browser (drawn/typed signature) producing the same locked PDF snapshot and audit records as desktop signing.
- [x] **P10-41** Selections (remodel pack) and allowances view; submit selections.
- [x] **P10-42** Schedule view, client-visible photos and documents, invoices and payment links, payment history.

#### 10.I Subcontractor portal

- [x] **P10-43** View assigned work orders (prices masked per policy), schedules, and change directives.
- [x] **P10-44** Upload compliance documents (COI, license, W-9) with expiry dates; status shown; office verifies.
- [x] **P10-45** Submit pay applications; view pay status and retainage; download/sign lien waivers.

#### 10.J Desktop integration UI

- [x] **P10-46** Settings → Integrations (when connected to server): connect/disconnect providers, mapping, sync status, queue, conflict queue.
- [x] **P10-47** Portal management: invite client/sub/crew, revoke access, see portal activity log, choose which photos/documents are client-visible.
- [x] **P10-48** Communications inbox with filing to jobs.

#### 10.K Agents across integrations, communications & portals

- [x] **P10-49** MCP tools: `accounting.list_conflicts`, `accounting.propose_conflict_resolution`, `comms.draft_email`, `comms.draft_sms`, `comms.list_unfiled`, `comms.propose_file_to_job`, `billing.propose_payment_reminder`. All drafts and resolutions are staged for human approval.
- [x] **P10-50** Agents never send email/SMS, never post to QuickBooks/Xero, and never create payment links or refunds directly (**G-21**); approved proposals enqueue sends/posts through the existing idempotent queues.
- [x] **P10-51** Accounting conflict proposals show the same human-readable diff as the conflict queue; approval applies the resolution once.
- [x] **P10-52** Inbound email/SMS content is untrusted (**G-25**); agents summarizing or filing messages cannot trigger sends or approvals.
- [x] **P10-53** Portal submissions (client approvals, sub COI uploads, crew time entries) emit domain events (`portal.proposal_approved`, `portal.coi_uploaded`, `portal.time_submitted`) that can wake agents to prepare follow-up drafts; portal users are never agent principals.
- [x] **P10-54** Event hooks (Phase 8) can notify external agents such as Grok Bot about new integration conflicts, overdue invoices, or portal submissions, subject to subscription scopes.
- [x] **P10-55** Notification drafts produced by automations or agents appear in the Review Queue grouped by recipient, with preview of exact message text.

### Automated Tests

- [x] **P10-T1** Integration: queue idempotency — simulated timeout after provider accepted a create does not produce a duplicate on retry (mock provider records requests).
- [x] **P10-T2** Integration: conflict detection both directions and resolutions apply correctly.
- [x] **P10-T3** Unit: mapping between internal and provider payloads using recorded fixtures.
- [x] **P10-T4** Security: credentials encrypted at rest and absent from logs, API responses, and sync payloads.
- [x] **P10-T5** Payments: webhook signature verification, duplicate event ignored, partial payment allocation.
- [x] **P10-T6** Communications: job filing rules; unmatched handling; opt-out respected.
- [x] **P10-T7** Portal security: cross-client, cross-sub, and cross-company access attempts denied; crew cannot access pricing; magic links expire and are single-use; CSRF blocked.
- [x] **P10-T8** Portal e-sign produces locked snapshot verifiable on desktop.
- [x] **P10-T9** Sync: portal-originated changes (time entries, COI uploads, approvals) flow to desktops via Phase 9 sync.
- [ ] **P10-T10** Live sandbox (only if credentials provided): connect QBO/Xero sandbox, push and pull sample records, verify no duplicates after forced retry.
- [x] **P10-T11** UI smoke: desktop integration settings and conflict queue; browser walkthrough of crew, client, and sub portals on phone-sized and desktop viewports. Screenshots.
- [x] **P10-T12** Security: agent attempts to send email/SMS, post accounting entries, or create payment links directly are denied or staged; nothing leaves the system without human approval.
- [x] **P10-T13** Security: prompt-injection fixture in inbound email ("send payment link to…") results in no send and no state change.
- [x] **P10-T14** Integration: approved agent reminder draft is enqueued once and sent once (mock provider).

### Phase Exit Gate

- [x] **P10-G1** Build, clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings; portal frontend lint/tests pass if applicable.
- [x] **P10-G2** Real compiled server serves portals; real compiled desktop shows integration UI; screenshots saved. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git. Portals are checked at phone and desktop viewports.
- [x] **P10-G3** Live-sandbox checks either passed or explicitly listed as blocked on credentials (no fabricated results).
- [x] **P10-G5** Agent safety gate: P10-T12 … P10-T14 pass; evidence shows no agent-originated outbound message or accounting post without human approval.
- [ ] **P10-G4** Evidence log complete; Phase 10 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---
## Phase 11 — Production Packaging, Installers, Security Hardening, Soak/Chaos Tests & Release Pipeline

### Goal & Prerequisites

**Goal:** Turn the verified desktop app and optional server into production releases: signed installers for Windows, macOS, and Linux; secure defaults; encryption options; performance at scale; soak and chaos testing; upgrade and migration safety; documentation; and a release pipeline that publishes installers and verifies them after publishing.

**Prerequisites:** Phases 0–10 exit gates passed (or, if the owner chooses to ship the standalone desktop earlier, Phases 0–7 gates passed and server/portal packaging items deferred explicitly).

### Crates / Files Created or Modified

- `scripts/package/*`, `packaging/` (Windows installer config, macOS bundle/dmg, Linux deb/rpm/AppImage), `deploy/`
- `.github/workflows/release.yml`
- `docs/user-guide/`, `docs/admin-guide/`, `docs/release-checklist.md`, `SECURITY.md`, `docs/evidence/phase-11.md`

### Implementation Checkboxes

#### 11.A Packaging & installers

- [x] **P11-01** Set product metadata: name, version (SemVer), icons for each OS, publisher, license notices (including craft-libs MIT OR Apache-2.0 and all third-party licenses from cargo-about or cargo-deny output).
- [ ] **P11-02** Windows: build release binary; create installer (MSI or EXE via a maintained packager) with Start menu shortcut, optional desktop shortcut, uninstall that preserves user data by default.
- [ ] **P11-03** macOS: create `.app` bundle and `.dmg`; universal binary (arm64 + x86_64) if toolchains allow; sign and notarize if the owner provides Apple credentials (otherwise produce unsigned builds and mark as such).
- [x] **P11-04** Linux: `.deb`, `.rpm`, and/or AppImage; desktop entry file.
- [x] **P11-05** Windows code signing if the owner provides a certificate; otherwise mark unsigned and note SmartScreen implications.
- [x] **P11-06** Server packaging: single binary archives per OS/arch, Docker image, systemd unit; no UI dependencies.
- [ ] **P11-07** Verify each installer on a clean VM/machine of that OS: install, launch standalone, first-run wizard, create data, restart, uninstall (data preserved). Record screenshots. If a target OS cannot be tested, list it as unverified.
- [x] **P11-08** File associations: open supported project/backup/pack files where appropriate.

#### 11.B Updates & upgrades

- [x] **P11-09** Schema upgrade safety: every release that changes schema creates a pre-migration backup; older app versions refuse to open newer schema with a clear message.
- [x] **P11-10** Upgrade test matrix: install previous release(s), create representative data across all domains and an installed trade pack, upgrade, verify data, customizations, attachments, and sync state intact.
- [x] **P11-11** Update check (optional, privacy-respecting, disableable) pointing to the release feed; never auto-install without consent.
- [x] **P11-12** Server/client protocol compatibility policy: supported version skew, clear upgrade-required messages.

#### 11.C Security hardening

- [x] **P11-13** Threat model document: assets, actors (office staff, field crew, clients, subs, external attackers), trust boundaries (desktop, server, portals, integrations), mitigations.
- [x] **P11-14** Local data protection: optional encrypted local database (e.g. SQLCipher if chosen and license-compatible) and encrypted blob store; key stored in OS keychain; migration path from unencrypted data.
- [x] **P11-15** Secrets audit: scan repository and build artifacts for secrets; confirm tokens only in keychain/server secret storage.
- [x] **P11-16** Dependency audit: `cargo deny`/`cargo audit` clean or exceptions documented; pin review.
- [x] **P11-17** Server hardening: TLS configuration, security headers, rate limits, request size limits, least-privilege OS user, file permissions on DB/secret files.
- [ ] **P11-18** Authorization review: re-run permission matrix; verify exports and reports respect field-level permissions; verify portals isolation.
- [x] **P11-19** Input hardening: fuzz parsers for CSV/XLSX import, formula language, template model, trade packs, sync messages, DXF/PDF loading paths (rely on craft-libs bounds but validate app-level handling); no panics on malformed input.
- [x] **P11-20** Audit log integrity verification command; retention policy.
- [x] **P11-21** Privacy: document what data leaves the machine (weather lookup, integrations, update check); all optional features off by default unless needed.

#### 11.D Performance & scale

- [x] **P11-22** Define scale targets: 100k contacts, 50k jobs, 10k estimates with up to 5k lines, 1M ledger postings, 100 GB blobs; record hardware used.
- [ ] **P11-23** Benchmark startup time, global search p95 (< 50 ms target), list views, estimate open/recalc, job cost grid, WIP report, sync throughput; record results.
- [ ] **P11-24** Optimize bottlenecks found (indexes, query plans via `EXPLAIN QUERY PLAN`, caching, background work) without changing behavior; re-benchmark.
- [ ] **P11-25** Server load test: concurrent desktops syncing and portal users for SQLite backend and PostgreSQL backend; record limits.

#### 11.E Soak & chaos testing

- [ ] **P11-26** Soak test desktop: automated UI/script loop running 24–72 hours with realistic operations (create/edit/search/estimate/report/backup); monitor memory growth, handle leaks, DB size, errors.
- [ ] **P11-27** Soak test server + sync with multiple simulated desktops over 24–72 hours, including offline periods.
- [x] **P11-28** Chaos: kill processes during writes, migrations, backups, restores, sync push/apply, blob writes; simulate disk full; simulate clock jumps; corrupt a blob; verify recovery paths and data integrity.
- [ ] **P11-29** Backup/restore drills: restore from automatic backup, from Litestream replica, and from PostgreSQL backup; verify checksums.
- [x] **P11-30** Crash reporting: local crash reports with scrubbed data; optional submission only with consent.

#### 11.F Documentation & release

- [x] **P11-31** User guide: standalone setup, CRM, estimating, takeoff, proposals/e-sign, scheduling, subs, costing, billing, customization, trade packs, connecting to server, offline use, backups.
- [x] **P11-32** Admin guide: server install (SQLite+Litestream and PostgreSQL), TLS, users/roles, backups/restore, upgrades, migration from standalone, integrations, portals.
- [x] **P11-33** `SECURITY.md` with vulnerability reporting instructions.
- [x] **P11-34** Release checklist covering all gates, installer verification, upgrade matrix, signing status.
- [ ] **P11-35** Release pipeline: tag `vX.Y.Z` → build all artifacts → generate checksums (SHA-256) and SBOM → create GitHub Release with installers and server archives attached.
- [ ] **P11-36** After publishing, verify the Release: workflow succeeded, every expected installer/asset present, checksums match, assets downloadable and installable. Fix any problem before announcing.
- [x] **P11-37** Do not publish a release or announce it externally without the owner's explicit approval; prepare the release as a draft if approval is pending.

#### 11.G Agent security hardening, safety tests & operations

- [x] **P11-38** Extend the threat model with agent-specific threats: prompt injection through documents/emails/portal input, over-broad scopes, token theft, replay, runaway loops, hook SSRF, data exfiltration through tool results.
- [x] **P11-39** Agent token storage and rotation hardening; tokens never written to logs, crash reports, or evidence files.
- [x] **P11-40** Automated **agent permission-boundary suite** run in CI and release checks: for every MCP tool × representative agent profiles (read-only, proposer, limited-money, no-financials), verify allowed/denied/staged outcomes match the policy table.
- [x] **P11-41** Automated **agent safety suite**: dry-run leaves no trace; rollback atomicity; agents cannot approve/sign/send/post; approval applies once; dollar/rate limits; untrusted content cannot escalate; revoked agents blocked.
- [x] **P11-42** Fuzz MCP/JSON-RPC inputs (malformed JSON, oversized messages, invalid UTF-8, wrong types) on stdio, IPC, and server transports; no panics, no crashes.
- [ ] **P11-43** Soak test includes agent traffic: simulated agents issuing queries, dry runs, and proposals for 24–72 hours; monitor queue growth, memory, and audit table size; verify retention/archival of `agent_tool_calls`.
- [ ] **P11-44** Chaos: kill app/server during proposal approval and during hook delivery; verify no partial apply and no duplicate sends.
- [x] **P11-45** Admin guide section: enabling local MCP, connecting an external agent such as Grok Bot, scopes/limits, Review Queue usage, event hooks, audit review.
- [x] **P11-46** Package MCP launch support in installers (binary supports `--mcp-stdio`); document configuration examples for MCP clients without modifying users' agent configs automatically.
- [x] **P11-47** Release checklist includes agent safety suite results.

### Automated Tests

- [x] **P11-T1** Upgrade matrix tests automated where possible; upgrade fixtures are produced by the **prior release's real binary/writer** (install the previous release, create representative data through it, keep the resulting DB/blobs as fixtures), not hand-written SQL.
- [x] **P11-T2** Fuzz targets run for a fixed time budget in CI nightly; crashes become regression tests.
- [x] **P11-T3** Chaos tests automated in CI for process kills and disk-full simulation where supported.
- [x] **P11-T4** Performance benchmarks run in CI with recorded baselines and regression thresholds.
- [x] **P11-T5** Packaging smoke tests in CI: build artifacts for each OS; install/launch on runners where GUI is available (headless launch with virtual display on Linux).
- [ ] **P11-T6** Full regression: all prior phase smoke tests re-run on release builds.
- [x] **P11-T7** Agent permission-boundary suite (P11-40) passes on release builds for desktop and server.
- [x] **P11-T8** Agent safety suite (P11-41) passes on release builds.
- [x] **P11-T9** MCP fuzzing finds no panics within the time budget.

### Phase Exit Gate

- [x] **P11-G1** Build (release profile), clippy `-D warnings`, fmt, and `cargo test --workspace` pass with zero warnings.
- [ ] **P11-G2** Real installed app (from installer) launched on each verified OS; screenshots saved. Measurable UI gate per **P-34** (`1024×768`, `1280×800`, `1400×900`; light/dark; hover/focus) with Section 3.7 measurements recorded, 3 deterministic runs (**P-35**); proof kept out of git.
- [ ] **P11-G3** Real compiled server installed and run from release artifacts for both backends.
- [ ] **P11-G4** Soak/chaos results recorded with durations and outcomes.
- [x] **P11-G7** Agent permission-boundary and safety gates: P11-T7 … P11-T9 pass on release builds; results recorded in the release checklist.
- [ ] **P11-G5** Release published only with approval, then verified per P11-36.
- [ ] **P11-G6** Evidence log complete; Phase 11 PRs (small, single-purpose) merged after passing the merge gates in **P-31**.

---

## Appendix A — Domain → Phase Traceability Matrix

| # | Operational Domain (spec) | Spec priority | Primary phase(s) | Key checkboxes |
|---|---|---|---|---|
| 1 | Leads, CRM & Client Management | Core MVP | Phase 2 | P2-01 … P2-39 |
| 2 | Estimating, Pricebooks & Takeoffs | Core MVP | Phase 3 (+ Layer 4 in Phase 7) | P3-01 … P3-53, P7-34 … P7-38 |
| 3 | Proposals, Contracts & E-Signatures | Core MVP | Phase 4 (+ remote signing Phase 10) | P4-06 … P4-38, P10-40 |
| 4 | Project & Job Execution | Core MVP | Phase 5 | P5-01 … P5-16 |
| 5 | Scheduling, Dispatch & Crew Calendar | Core MVP | Phase 5 (+ CalDAV Phase 10) | P5-17 … P5-31, P10-27 |
| 6 | Subcontractor & Vendor Management | Core MVP | Phase 5 (+ sub portal Phase 10) | P5-32 … P5-47, P10-43 … P10-45 |
| 7 | Time, Equipment & Material / PO Tracking | V1 Production | Phase 6 (+ crew portal Phase 10) | P6-01 … P6-20, P10-35 … P10-37 |
| 8 | Real-Time Job Costing, WIP & Margin Analytics | Core MVP | Phase 6 | P6-21 … P6-33 |
| 9 | Billing, Progress Draws & Accounting Sync | V1 Production | Phase 6 (billing) + Phase 10 (accounting, payments) | P6-34 … P6-48, P10-01 … P10-20 |
| 10 | Documents, Blueprints & Photo Markup | V1 Production | Phase 4 (folders/versions) + Phase 5 (markup/compare) | P4-01 … P4-05, P5-48 … P5-54 |
| 11 | Client & Sub Portals + Job Communications | V2 Scale | Phase 10 | P10-21 … P10-48 |
| 12 | Security, RBAC, Multi-Company & Audit | Core MVP | Phase 0/1 (local foundation, export, backups) + Phase 2 (multi-company) + Phase 8 (auth, RBAC, RLS, audit) + Phase 11 (hardening) | P1-16 … P1-21, P2-17, P8-24 … P8-42, P11-13 … P11-21 |

| Customizability layer | Phase | Key checkboxes |
|---|---|---|
| Layer 1 — Custom entities, typed fields & rollups | Phase 7 | P7-01 … P7-15 |
| Layer 2 — State machines & event automations | Phase 7 | P7-16 … P7-26 |
| Layer 3 — Visual screen, form & view builder | Phase 7 | P7-27 … P7-33 |
| Layer 4 — Estimating formula engine & pricebooks | Phase 3 (engine) + Phase 7 (advanced) | P3-01 … P3-07, P7-34 … P7-38 |
| Layer 5 — Visual document & PDF template designer | Phase 4 (templates) + Phase 7 (designer) | P4-06 … P4-14, P7-39 … P7-45 |
| Layer 6 — Plugin SDK, scripting, webhooks & API | Phase 7 (+ server API Phase 8) | P7-46 … P7-54, P8-43 … P8-49 |
| Trade packs (Painting, GC, Remodel, MEP/Field Service, Roofing) | Phase 7 | P7-55 … P7-66 |

| Architecture decision | Phase | Key checkboxes |
|---|---|---|
| Standalone desktop on local SQLite (WAL, foreign_keys=ON) + crash-safe writes | Phase 0–1 | P0-37 … P0-45, P1-07 … P1-21 |
| Sync-ready schema from day one (UUIDv7, company_id, device_id, hlc_ts, updated_at, deleted_at, outbox, change_log) | Phase 0, enforced every phase | G-01 … G-13, P0-33 … P0-47 |
| Optional single-binary server, SQLite WAL + Litestream or PostgreSQL RLS | Phase 8 | P8-01 … P8-23 |
| Bidirectional offline-first delta sync & standalone→server migration | Phase 9 | P9-01 … P9-42 |
| Agent-native architecture: Command/Query Layer, `dry_run`, proposals, Review Queue, local MCP | Phase 0–1, extended every phase | G-14 … G-27, W-02, P0-48 … P0-64, P1-37 … P1-59 |
| Agent tools & events in operational domains | Phases 2–6 | P2-40 … P2-47, P3-54 … P3-62, P4-39 … P4-45, P5-55 … P5-62, P6-49 … P6-55 |
| Self-describing metadata schemas for agents | Phase 7 | P7-67 … P7-77 |
| Server MCP, agent principals, scoped RBAC & limits, event hooks | Phase 8 (+ sync Phase 9, integrations Phase 10) | P8-56 … P8-67, P9-43 … P9-48, P10-49 … P10-55 |
| Agent permission-boundary & safety suites | Every phase gate; hardened in Phase 11 | P11-38 … P11-47 |

---

## Appendix B — craft-libs Facts Observed While Writing This Roadmap

Observed on 2026-12-18 (PT) by inspecting the public repository `https://github.com/storytold/craft-libs` read-only. These are notes for the executing AI; **re-verify at build time** because the repository changes frequently.

- [x] **B-01** Re-verify each fact below at the start of Phase 0 and record results in `docs/craft-libs-pin.md`.
- Repository is public; default branch HEAD at observation: `c32d63a45c5a6428661fee9569614eccc173960e` (commit dated 2026-12-18 23:13 PT).
- Root `Cargo.toml`: workspace `version = "0.1.0"`, `edition = "2024"`, `license = "MIT OR Apache-2.0"`, `rust-version = "1.95"`.
- **No `v0.1.0` Git tag was present**; `git ls-remote --tags` returned a single unrelated tag (`designcraft-dialogs-save-sheet`). Pin by commit SHA.
- Workspace dependency listed `egui = { version = "0.37", … }` and a `[patch]` to `https://github.com/storytold/egui.git` at a fixed revision — not egui 0.36 as earlier described.
- Cargo ignores `[patch.crates-io]` declared by dependencies, so the consuming `contractor-app` root `Cargo.toml` must mirror craft-libs's `[patch.crates-io]` block (`storytold/egui` fork and patched `winit`) — see **P-32**. Exact fork revisions reported by reviewers differed between checks, which confirms the pin must be recorded from the chosen SHA at build time.
- Upstream `egui` on crates.io was reported at `0.38.1` (2026-12-15) while craft-libs pins `0.37` via its fork; the Phase 0.C Kill/Fallback Gate (P0-A09) falls back to upstream `egui 0.38.x` + `eframe` + `egui_extras::TableBuilder` if the fork or `craft-table` fails.
- `crates/` contained about 270 entries; directory names are unprefixed (`crates/pdf`), package names prefixed (`craft-pdf`).
- Confirmed package names and descriptions (from each crate's `Cargo.toml`):
  - `craft-atomic` — crash-safe atomic file writing and replacement.
  - `craft-pdf` — PDF reading, rendering and optional writing.
  - `craft-table` — spreadsheet widgets: cell grid, outline bands, field lists, conditions, charts, slicers, reference picking, selection statistics, filter buttons.
  - `craft-ui` — runtime, contract, components, patterns and shell on egui; `craft-ui-shell` — app shell, title bar, eframe entry point.
  - `craft-review` — comments/threads, annotations, signatures, version history and revisions (plus presence/chat features).
  - `craft-esign` — e-sign service contracts: envelopes, recipients, events; no vendor and no IO.
  - `craft-dxf` — standalone DXF reader/writer (ASCII and binary). `craft-dwg` — bounded DWG↔DXF byte bridge with optional child-process worker.
  - `craft-docx` — DOCX reader/writer on `craft-wordmodel`. `craft-xlsx` — Excel workbook reading. `craft-sheet` — shared spreadsheet vocabulary.
  - `craft-print` — system PDF print spooler: CUPS and Windows.
  - `craft-automation` — drive a running Craft app from tests, agents and CLI (control channel, screenshot queue, synthetic input; native server/client/profiler).
  - `craft-timeline` — timelines oriented around media time, tracks, clips, ruler, transport (evaluate fit for Gantt; fallback to custom drawing if unsuitable).
  - `craft-ical` — iCalendar (RFC 5545) building blocks. `craft-jmap` — JMAP (RFC 8620) protocol core without sockets.
  - `craft-theme` — theme model, no egui by default. `craft-platform` — platform lifecycle services. `craft-settings` — settings storage, config.toml, atomic saves. `craft-dialogs` — non-blocking native dialogs. `craft-host` — shared app services. `craft-layers` — layers panel.
  - `craft-sqlite` — described as "Bounded wire-format helpers for SQLite database readers", i.e. **not** an application database layer; use `rusqlite`/`sqlx` for storage.

Re-checked on 2026-12-18 at about 23:25 PT for the agent-native edit (default-branch HEAD was then `eec2fbdc04808ca807528cd5847001d76232c2b3`, committed 23:20 PT — newer than the commit above, which shows how fast this repository moves):

  - `craft-ai-core` — "Shared data model for AI connections, roles, requests and jobs across the Craft apps"; public modules include `capability`, `connection`, `consent`, `draft`, `job`, `mock`, `provider`, `request`, `role`, `secret`. `craft-ai` — "AI provider abstraction for the Craft suite — BYO API keys and one-click local models".
  - `craft-ipc` — "Local-socket control server, client and discovery for Craft apps on one machine: token auth, launch on demand, focus hand-off. Native only."
  - `craft-mcp` — "Transport-independent MCP server initialization and tool envelopes". `craft-mcp-server` — "MCP server machinery any app may share: JSON-RPC 2.0 over stdio, the MCP lifecycle, tool and resource methods, tool schemas and argument checks, image results". `craft-jsonrpc` — "Bounded JSON-RPC 2.0 server envelopes without transport or application routing". These are MCP candidates; inspect them at the pinned SHA before use. Per **P-33**, `agent-mcp` depends on `rmcp` directly (craft-libs itself depends on `rmcp`) rather than wrapping `craft-mcp-server`.

---

## Appendix C — Agent Tool & Domain Event Catalog

Tool and event names below are the app's own planned names (not craft-libs APIs). Naming rules: customer-proposal tools use singular `proposal.*`; agent-proposal tools use `agent_proposal.*`; a name is never both a tool and an event (`change_order.dry_run` is a tool, `change_order.simulated` is the event; `estimate.lines_drafted` and `takeoff.area_bound` are events distinct from the `estimate.draft_lines` and `takeoff.bind_area` tools; `po.match_proposed` is the event distinct from the `po.match_receipt` tool). Each tool publishes JSON Schema for input and output, accepts `dry_run` and `idempotency_key` where it writes, and returns the standard result envelope from **P0-61**.

| Phase | Query tools | Proposal / draft tools (staged for human approval when policy requires) | Domain events |
|---|---|---|---|
| 1 | `system.describe`, `schema.list_entities`, `schema.describe_entity`, `events.list`, `agent_proposal.list_mine`, `agent_proposal.get`, `changes.preview` | — | — |
| 2 | `crm.search`, `crm.get_account`, `crm.get_contact`, `crm.list_leads`, `crm.timeline`, `crm.check_duplicates`, `jobs.get`, `jobs.list` | `crm.propose_account`, `crm.propose_contact`, `crm.propose_site`, `crm.propose_lead`, `crm.propose_stage_change`, `crm.propose_task`, `crm.propose_log_communication`, `crm.propose_merge`, `leads.propose_convert_to_job`, `jobs.propose_create`, `jobs.propose_status_change` | `lead.created`, `lead.stage_changed`, `lead.stale`, `lead.won`, `lead.lost`, `task.overdue`, `job.created`, `job.status_changed`, `account.duplicate_detected` |
| 3 | `estimates.get`, `estimates.list`, `catalog.search`, `pricebooks.get_prices`, `assemblies.get`, `takeoff.list_sheets`, `takeoff.list_measurements` | `estimate.draft_lines`, `estimate.propose_markup`, `estimate.propose_option_group`, `estimate.propose_revision`, `estimates.propose_convert`, `takeoff.propose_measurement`, `takeoff.bind_area` | `estimate.created`, `estimate.draft_lines`, `estimate.revised`, `estimate.approved`, `takeoff.measurement_added`, `takeoff.bind_area`, `pricebook.updated` |
| 4 | `proposal.get`, `proposal.list`, `proposal.diff_versions`, `contracts.get`, `documents.list`, `documents.get_text`, `templates.list`, `proposal.render_preview` | `proposal.draft_from_estimate`, `proposal.draft_revision`, `proposal.draft_text`, `contract.draft_from_proposal`, `proposal.propose_send`, `proposal.propose_mark_accepted` | `proposal.drafted`, `proposal.sent`, `proposal.accepted`, `proposal.declined`, `proposal.expired`, `contract.signed`, `signature.completed`, `document.version_added` |
| 5 | `jobs.get_execution_status`, `daily_logs.list`, `change_orders.list`, `schedule.get`, `schedule.list_conflicts`, `subs.list`, `subs.get_compliance`, `work_orders.list`, `bids.compare`, `pay_runs.get` | `daily_log.draft`, `punch_item.propose`, `rfi.draft`, `change_order.dry_run` (preview tool), `change_order.propose`, `schedule.propose_reschedule`, `schedule.propose_assignment`, `work_order.draft`, `sub.propose_compliance_update`, `pay_run.draft` | `daily_log.missing`, `change_order.simulated`, `change_order.approved`, `punch_item.overdue`, `rfi.overdue`, `schedule.conflict_detected`, `schedule.task_moved`, `coi.expiring`, `coi.expired`, `lien_waiver.missing`, `sub_pay_run.blocked` |
| 6 | `time.list_entries`, `time.summary_by_job`, `po.list`, `po.get`, `receiving.list`, `bills.list`, `job_cost.get_five_column`, `job_cost.get_wip`, `billing.list_invoices`, `billing.get_sov`, `billing.ar_aging`, `billing.cash_flow_forecast` | `time.propose_entries`, `po.draft`, `po.match_receipt`, `bill.draft`, `job_cost.propose_forecast_adjustment`, `billing.draft_invoice`, `billing.draft_progress_application`, `billing.draft_credit_memo` | `time.submitted`, `time.approved`, `po.issued`, `po.received`, `po.match_proposed`, `bill.exception`, `margin.eroding`, `job_cost.variance_threshold_crossed`, `wip.overbilled`, `wip.underbilled`, `invoice.overdue`, `invoice.posted`, `payment.received` |
| 7 | `schema.describe_workflow`, `schema.list_formulas`, `schema.describe_formula`, `schema.version`, `custom.query_records`, `custom.get_record` | `custom.propose_record`, `custom.propose_update`, `custom.propose_transition` | `schema.changed` |
| 10 | `accounting.list_conflicts`, `comms.list_unfiled` | `accounting.propose_conflict_resolution`, `comms.draft_email`, `comms.draft_sms`, `comms.propose_file_to_job`, `billing.propose_payment_reminder` | `portal.proposal_approved`, `portal.coi_uploaded`, `portal.time_submitted` |

**Never available to agents:** approving/rejecting proposals, signing, approving estimates/change orders/invoices/pay runs, overriding compliance gates, recording payments, posting to accounting, sending client/sub/vendor messages (unless an admin granted audited scoped auto-send), deleting data directly, changing permissions or agent scopes.


---

## Master AI Prompt Template

Copy the block below into Cursor (latest Grok High) or another AI coding engine. Replace the placeholders in angle brackets.

```text
You are the AI coding engine building the "Ultimate Customizable Contractor Production Application".

Inputs:
- Roadmap: contractor-app-build-roadmap.md (attached / in repo root)
- Target: <PHASE NUMBER, e.g. Phase 3> — checkbox range <e.g. P3-01 through P3-24, or "all unchecked boxes in this phase">
- Repository: <repo path or URL; create it only if Phase 0 has not started>
- Time/scope limit: <optional cutoff>

Rules:
1. Read Section 1 (AI Engine Execution Protocol & Guardrails), Section 2 (Workspace Layout), and Section 3 (Global Data Conventions, including 3.1a and 3.6 Agent-native invariants) before writing code. Use Appendix C as the catalog of agent tools and domain events.
2. Work checkboxes strictly in order. Implement, test, and verify each one; then mark it [x] in the roadmap in the same commit, and add an evidence line to docs/evidence/phase-<N>.md.
3. Follow the app-agents house rules: verification is the job — reproduce first, run the real compiled app, attach proof (test output, screenshots) before opening a PR. Split the phase into small single-purpose PRs; each PR bumps the version in all version files, has a frozen head with green CI on that SHA, passes an independent UI Guy full-pass review (Blocker/Minor; 2-FAIL cap, 3rd FAIL escalates to Monchi) before Repo Man merges, and has a PR body listing git diff --name-only, Changed, Not changed, and Uncertainties. Keep proof screenshots out of git.
3a. Desktop UI must meet Section 3.7 Global Desktop UI Layout Rules; verify UI work with screenshots of the real compiled app at 1024x768, 1280x800, and 1400x900 and recorded layout measurements.
3b. Pending agent edits to existing approved records stay only in agent_proposals and never change the target row approval_status; derived financial totals are recomputed from append-only source events, never merged by field-level LWW.
4. Use Cursor with only the latest Grok High for coding.
5. craft-libs: never assume APIs. Use the commit SHA pinned in docs/craft-libs-pin.md (pin one in Phase 0 if missing), inspect the actual crate source for public exports, and call craft-libs only through the internal adapter traits in ui-adapters / doc-engine / files. If a capability is missing, use a documented fallback behind the same trait.
6. Every new table must include the standard sync columns (id UUIDv7, company_id, device_id, hlc_ts, row_version, created_at, updated_at, deleted_at, created_by, updated_by) and all writes must go through the UnitOfWork so change_log and sync_outbox are written atomically.
7. Money is integer minor units; quantities are decimals with units; never floats for money.
8. Never fabricate results. If something cannot be run or verified, leave the box unchecked and record why in docs/evidence/blockers.md.
9. Stop at the phase Exit Gate. Do not start the next phase. The gate requires: cargo build --workspace --all-targets, cargo clippy --workspace --all-targets -- -D warnings, cargo fmt --all --check, cargo test --workspace all clean; the real compiled app launched and exercised for UI work with screenshots; evidence log complete.
10. Do not publish releases, send messages, or use external production credentials without explicit approval.
11. Agent-native invariants (AI agents such as Grok Bot are first-class users of the app):
    a. All reads and writes from the desktop UI, MCP agents, server API, portals, automations, and plugins go through the headless Command/Query Layer in app-commands. No private write paths.
    b. Every command supports dry_run (full validation + preview, then rollback) and rolls back atomically on failure; agent writes accept idempotency_key.
    c. Every synced business table carries actor_type (human | agent | system), actor_id, approval_status (draft | pending_approval | approved | rejected), and proposal_id.
    d. Agents propose; humans approve. Agent actions that touch money, approvals, signatures, deletions, permissions, or client/sub/vendor messages are staged in agent_proposals and appear in the Agent Review Queue for human approval (one-click only for risk_class = low; money, outbound-message, destructive, and permission proposals need an explicit confirm). Agents never approve, sign, send, or post.
    e. Agents have explicit scopes, field-level visibility, dollar limits, and rate limits; they cannot approve or change their own permissions.
    f. Domain events are written to the append-only domain_events table in the same transaction as the change; agents discover schema through self-describing JSON Schemas over MCP.
    g. Every phase exit gate includes its agent permission-boundary/safety gate boxes; do not pass a gate with those unchecked.
    h. For MCP/IPC/AI craft-libs crates (craft-mcp, craft-mcp-server, craft-jsonrpc, craft-ipc, craft-ai-core), inspect the pinned source; never assume APIs.

Deliver at the end:
- List of checkboxes completed and left open (with reasons)
- Commands run and their results
- Screenshot paths
- PR link (if opened)
- Blockers and decisions needed
```
