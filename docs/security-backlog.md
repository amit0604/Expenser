# Security backlog (Lead pen-test 2026-12-05)

Prioritized findings for agent assignment. Status updates belong in PRs.

## CRITICAL

1. **Fail-closed encryption key** — missing/invalid `BANK_TOKEN_KEY` must abort startup; never use all-zero key. (`apps/api/src/main.rs`, `bank_sync/encryption.rs`) — assigned: OpenCode (`docs/agent-prompts/opencode-first-prompt.md`)

## HIGH

2. **Axum 0.8 route syntax** — replace `/:id` with `/{id}` so the API boots and tests pass. (`apps/api/src/lib.rs`) — assigned: Anti Gravity (`docs/agent-prompts/antigravity-first-prompt.md`)
3. **Wire TOTP end-to-end** — export/routes, login challenge, recovery codes, rate limits. (`apps/api/src/totp/`, `auth/`) — assigned: VS Code Copilot (`docs/agent-prompts/copilot-first-prompt.md`)
4. **Household IDOR hardening** — reject foreign account/category UUIDs; DB constraints where possible. (goals, budgets, recurring, transactions, imports)
5. **OAuth state binding** — store, bind to session, expire, single-use consume. (`bank_sync/`)
6. **Role authorization** — members must not mutate shared steering/import/household-critical state without policy.

## MEDIUM

7. **Global CSRF** on all mutating routes; align web header with `expenser_csrf` cookie.
8. **Broader rate limits** (TOTP, uploads, sync) and proxy-safe client IP handling.
9. **Key versioning / AAD** for token + TOTP ciphertext.
10. **Idempotent bank sync** — unique `(connection, external_id)`; transactional jobs.
11. **Error envelope contract** — web + API agree; redact provider internals.
12. **Production config guard** — require `BANK_TOKEN_KEY`, `APP_ORIGIN`, secure cookies in prod; document in `.env.example`.
13. **SPA CSP** for the web app origin.

## LOW

14. Session inventory / device revoke UX.
15. Explicit household selection when multi-household arrives.
16. SHA-pin GitHub Actions (Lead / CI only).

## Required new tests (Lead may add)

- Router smoke for every registered route
- CSRF matrix on mutating endpoints
- Two-household IDOR suite
- Encryption missing-key startup failure
- OAuth state one-time consume
- TOTP login / recovery single-use / brute-force limits
