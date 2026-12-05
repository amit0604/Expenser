# Wave 1 orchestration board (PM)

**Status:** In progress · **Target:** v0.1.1 · **Deadline:** 17:00 local 2026-12-05  
**Council:** https://github.com/amit0604/Expenser/issues/6  
**Alerts:** GitHub only (`@amit0604`)

## Capacity (2026-12-05 ~15:30)

**Active agents only:** Lead (Composer) + VS Code Copilot.  
OpenCode is **fully blocked** (DeepSeek → Big Pickle already exhausted) — stand down: `docs/agent-prompts/opencode-standdown.md`.  
Anti Gravity remains paused until **2026-12-12 13:43** — `docs/agent-prompts/antigravity-standdown.md`.

## Reassignment (2026-12-05 15:04 → updated 15:30)

Anti Gravity hit **model quota** — Wave 1 split to OpenCode + Copilot. OpenCode later hit hard quota; leftovers moved to **Lead**.

| ID | Workstream | Agent slot | Branch | Status |
|---|---|---|---|---|
| W1-1 | Household IDOR / UUID integrity | OpenCode / DeepSeek | `Amit-opencode-idor-hardening-20261205` / PR #10 | ✅ merged |
| W1-2 | Role authorization + SHA-pin CI | Lead (Composer) | `Amit-composer-role-authz-20261205` | ✅ #8 merged |
| W1-3 | Global CSRF + SPA header | OpenCode + Big Pickle | `Amit-opencode-global-csrf-20261205` | ✅ #16 merged |
| W1-4 | OAuth state binding | Copilot | `Amit-copilot-oauth-state-binding-20261205` | ✅ #9 merged · provider-error redact [PR #25](https://github.com/amit0604/Expenser/pull/25) |
| W1-5 | Prod guards / rate limits / CSP / error envelope | **Copilot** | `Amit-copilot-prod-guards-csp-20261205` | **START NOW** |
| W1-BP | Sum-cast + private account UUID leak | **Lead** (was Big Pickle) | `Amit-composer-sum-cast-private-account-20261205` | In progress |
| W1-6 | Ciphertext versioning / AAD | Lead | TBD | Queued |
| W1-7 | SHA-pin Actions | Lead | with W1-2 | ✅ in #8 |

## Kickstarts

| Agent | File |
|---|---|
| Copilot (W1-5 only) | `docs/agent-prompts/kickstart-copilot-now.md` · `docs/agent-prompts/kickstart-copilot-prod-guards.md` |
| OpenCode / Big Pickle | **Stand down** — `docs/agent-prompts/opencode-standdown.md` |
| Anti Gravity | **Stand down W1** — `docs/agent-prompts/antigravity-standdown.md` |

## Rules

- One feature per branch; no pushing to `main`
- No CI edits except Lead
- Lead merges only; Fix Commands on CI failure
- Do not start real bank provider until W1-1…W1-4 merge
- Use `Co-authored-by` trailers (`docs/agent-prompts/attribution-snippet.md`)
