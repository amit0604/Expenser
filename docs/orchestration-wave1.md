# Wave 1 orchestration board (PM)

**Status:** In progress · **Target:** v0.1.1  
**Council:** https://github.com/amit0604/Expenser/issues/6  
**Alerts:** GitHub only (`@amit0604`)

| ID | Workstream | Agent slot | Branch | Status |
|---|---|---|---|---|
| W1-1 | Household IDOR / UUID integrity | OpenCode / Cursor worker | `Amit-opencode-idor-hardening-20261205` | Dispatched |
| W1-2 | Role authorization policy | Lead (Composer) | `Amit-composer-role-authz-20261205` | Dispatched |
| W1-3 | Global CSRF | Anti Gravity / Cursor worker | `Amit-antigravity-global-csrf-20261205` | Dispatched |
| W1-4 | OAuth state binding | Copilot / Cursor worker | `Amit-copilot-oauth-state-binding-20261205` | Dispatched |
| W1-5 | Prod guards / rate limits / CSP | Anti Gravity (after W1-3) | TBD | Queued |
| W1-6 | Ciphertext versioning / AAD | Lead | TBD | Queued |
| W1-7 | SHA-pin Actions | Lead (CI) | with W1-2 or follow-up | Dispatched |

## Rules
- One feature per branch; no pushing to `main`
- No CI edits except Lead on W1-7
- Lead merges only; Fix Commands on CI failure
- Do not start real bank provider until W1-1…W1-4 merge
