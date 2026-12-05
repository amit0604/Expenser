# Bank providers (Wave 2)

## Decision (2026-12-05)

| Item | Choice | Why |
|---|---|---|
| First family country | **IL (Israel)** | Owner/household market; `households.country_code` already collected at setup |
| First real aggregator | **Salt Edge** | Covers Israeli ASPSPs for account information; Connect session fits our redirect + `state` flow |
| Dev / CI | **stub** | Fake OAuth + deterministic transactions; no secrets required |

Regional roadmap (not in this PR):

| Country | Candidate | Status |
|---|---|---|
| IL | Salt Edge | Scaffolded (this PR) |
| US / CA | Plaid | Planned |
| GB / EEA | TrueLayer or Tink | Planned |

## Enable Salt Edge

Set in `.env` / `deploy/.env`:

```bash
BANK_PRIMARY_COUNTRY=IL
ENABLE_DEMO_BANK_PROVIDER=true   # keep stub for local/CI; set false in family prod when live
SALT_EDGE_APP_ID=...
SALT_EDGE_SECRET=...
# Optional override (default https://www.saltedge.com/api/v5)
# SALT_EDGE_BASE_URL=https://www.saltedge.com/api/v5
```

Without `SALT_EDGE_APP_ID` + `SALT_EDGE_SECRET`, the `saltedge` provider is **not listed** and link/connect return a clear configuration error. Secrets are never logged.

## Security notes

- OAuth/`state` remains session-bound via existing `oauth_state` (Wave 1).
- Provider tokens stay AES-GCM encrypted (`BANK_TOKEN_KEY` fail-closed).
- Upstream Salt Edge errors are redacted to stable client envelopes; details stay in server logs only.
- Do not enable a live aggregator until sandbox credentials are rotated into production secrets and redirect URIs are allow-listed.
