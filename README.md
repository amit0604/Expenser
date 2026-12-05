# Expenser

A private, household-aware personal-finance cockpit for one family first — ledger, dashboard, budgets, goals, CSV import, and demo bank sync — designed to self-host securely.

**Release:** `v0.1.0` family preview (M0–M7). M8 public readiness is next (signup, email verify/reset, RLS, Salt Edge IL production, legal pages) — see [docs/milestones/M8.md](./docs/milestones/M8.md).

![Dashboard](docs/screenshots/dashboard.jpg)

## Tech stack

| Layer | Choice |
|---|---|
| API | Rust, Axum 0.8, Tokio, SQLx, Argon2, AES-256-GCM |
| Web | React, TypeScript, Vite, TanStack Router/Query, Tailwind CSS |
| Data | PostgreSQL 17 (money as integer minor units) |
| Shared types | `@expenser/shared` in `packages/shared` |
| Local infra | Docker Compose (`compose.yaml` for Postgres) |
| Self-host | `deploy/` — Caddy + API + Postgres + encrypted backups (+ optional Cloudflare Tunnel) |

## Architecture

```mermaid
flowchart TB
  Browser["Browser — React SPA"]
  Caddy["Caddy — TLS / static SPA /api proxy"]
  API["Rust API — Axum"]
  PG[(PostgreSQL)]
  Backup["Backup job — encrypted pg_dump"]
  Demo["Demo Bank Provider — fake data only"]

  Browser -->|HTTPS| Caddy
  Caddy -->|static| Browser
  Caddy -->|/api| API
  API --> PG
  Backup --> PG
  Demo -.->|optional sync| API
```

```
expenser/
├── apps/
│   ├── api/          # Rust/Axum service + SQL migrations
│   └── web/          # React SPA
├── packages/
│   └── shared/       # @expenser/shared API contract types
├── deploy/           # Production Compose, Caddy, Dockerfiles, backups
├── docs/             # Plan, design, security backlog, screenshots
├── compose.yaml      # Local Postgres only
└── PLAN.md
```

The API serves `/api/*`. In production, Caddy serves the built SPA and proxies `/api` so the SPA and API share an origin (cookies + CSRF stay simple).

## Screenshots

| Setup | Import | Steering | Demo bank |
|---|---|---|---|
| ![Setup](docs/screenshots/setup.jpg) | ![Imports](docs/screenshots/imports.jpg) | ![Steering](docs/screenshots/steering.jpg) | ![Bank sync](docs/screenshots/bank-sync.jpg) |

## Features (v0.1.0)

- First-run setup wizard (owner, household, country, currency, locale, timezone)
- Email + password sessions, CSRF origin checks, optional TOTP 2FA + recovery codes
- Household roles (owner / admin / member); personal accounts private by default
- Accounts, transactions, transfers, CSV/TSV import with profiles and dedupe
- Dashboard KPIs, budgets, goals, recurring bills, Safe to Spend
- Demo bank sync (fake data; real aggregators come in M8)
- Self-host pack: Compose, Caddy, encrypted backups + restore drill docs

## Prerequisites

- Rust stable ([rustup](https://rustup.rs/))
- Node.js 24+ and [pnpm](https://pnpm.io/)
- Docker Desktop

## Local setup

1. Copy env and generate an encryption key:

   ```powershell
   Copy-Item .env.example .env
   # Set BANK_TOKEN_KEY to 64 hex chars (required — API fails closed without it):
   #   openssl rand -hex 32
   ```

2. Start PostgreSQL:

   ```powershell
   docker compose up -d
   ```

3. Run the API:

   ```powershell
   cargo run -p expenser-api
   ```

   - Health: <http://127.0.0.1:8081/api/health>
   - Ready: <http://127.0.0.1:8081/api/ready>

4. Run the web app:

   ```powershell
   pnpm install
   pnpm dev:web
   ```

   Open <http://localhost:5173>. First visit shows the setup wizard.

## Self-host release (deploy/)

```powershell
cd deploy
Copy-Item .env.example .env
# Fill BANK_TOKEN_KEY, APP_ORIGIN, COOKIE_SECURE=true, BACKUP_PASSPHRASE, Postgres password
docker compose up -d --build
```

- Optional Cloudflare Tunnel: `docker compose --profile tunnel up -d --build`
- Backup / restore: see [deploy/backup/README.md](./deploy/backup/README.md)

## Packages

| Package | Path | Purpose |
|---|---|---|
| `expenser-api` | `apps/api` | Rust API crate (`0.1.0`) |
| `@expenser/web` | `apps/web` | Vite React app |
| `@expenser/shared` | `packages/shared` | Shared TypeScript API contracts |

## Checks

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

pnpm --filter @expenser/web lint
pnpm --filter @expenser/web build
```

## Security notes

- `BANK_TOKEN_KEY` is required at API startup (no all-zero fallback)
- Mutating requests require an allowed `Origin` (`APP_ORIGIN`)
- Bank tokens and TOTP secrets use AES-256-GCM
- Treat demo bank data as fake; do not connect real credentials to the stub provider
- Remaining hardening items: [docs/security-backlog.md](./docs/security-backlog.md)

## Contributing (multi-agent team)

- Handbook: [AGENTS.md](./AGENTS.md)
- Workflow: [docs/team-workflow.md](./docs/team-workflow.md)
- Sibling prompts: [docs/agent-prompts/](./docs/agent-prompts/)
- Contributors: [CONTRIBUTORS.md](./CONTRIBUTORS.md)

Branch format: `Amit-[model_name]-[feature_name]-[YYYYMMDD]`. Only Amit and the Lead agent may merge or change CI/CD.

## Milestones

| # | Milestone | Status |
|---|---|---|
| M0–M6 | Skeleton → bank sync (demo) | ✅ in v0.1.0 |
| M7 | Self-host release | ✅ in v0.1.0 |
| M8 | Public readiness | 🚧 in progress — signup/email/RLS/legal landing; see [docs/milestones/M8.md](./docs/milestones/M8.md) |

See [PLAN.md](./PLAN.md#12-milestones) for definitions of done. Board: [docs/orchestration-m8.md](./docs/orchestration-m8.md).
