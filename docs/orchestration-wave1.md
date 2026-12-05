# Wave 1 orchestration board (PM)

**Status:** In progress · **Target:** v0.1.1 · **Deadline:** 17:00 local 2026-12-05  
**Council:** https://github.com/amit0604/Expenser/issues/6  
**Alerts:** GitHub only (`@amit0604`)

## Reassignment (2026-12-05 15:04)

Anti Gravity hit **model quota** — its Wave 1 assignments are split to **OpenCode** and **Copilot**. Anti Gravity remains an official contributor but has **no active W1 task** until quota refreshes (or Lead reassigns).

| ID | Workstream | Agent slot | Branch | Status |
|---|---|---|---|---|
| W1-1 | Household IDOR / UUID integrity | OpenCode / DeepSeek | `Amit-opencode-idor-hardening-20261205` / PR #10 | #10 ✅ merged · #11 CI |
| W1-2 | Role authorization + SHA-pin CI | Lead (Composer) | `Amit-composer-role-authz-20261205` | PR #8 ✅ merged |
| W1-3 | Global CSRF + SPA header | **OpenCode + Big Pickle** (DeepSeek quota exhausted) | `Amit-opencode-global-csrf-20261205` | [PR #16](https://github.com/amit0604/Expenser/pull/16) — finish; leave #12 alone |
| W1-4 | OAuth state binding | **Copilot** | `Amit-copilot-oauth-state-binding-20261205` | PR #9 · finish |
| W1-5 | Prod guards / rate limits / CSP / error envelope | **Copilot** (after W1-4) | `Amit-copilot-prod-guards-csp-20261205` | **Reassigned from Anti Gravity** |
| W1-6 | Ciphertext versioning / AAD | Lead | TBD | Queued |
| W1-7 | SHA-pin Actions | Lead | with W1-2 | ✅ in #8 |

## Kickstarts

| Agent | File |
|---|---|
| OpenCode + Big Pickle (CSRF) | `docs/agent-prompts/kickstart-opencode-bigpickle.md` |
| Copilot (OAuth then W1-5) | `docs/agent-prompts/kickstart-copilot-now.md` · `docs/agent-prompts/kickstart-copilot-prod-guards.md` |
| Anti Gravity | **Stand down W1** — `docs/agent-prompts/antigravity-standdown.md` |

## Rules

- One feature per branch; no pushing to `main`
- No CI edits except Lead
- Lead merges only; Fix Commands on CI failure
- Do not start real bank provider until W1-1…W1-4 merge
- Use `Co-authored-by` trailers (`docs/agent-prompts/attribution-snippet.md`)
