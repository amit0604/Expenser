# Wave 1 orchestration board (PM)

**Status:** In progress · **Target:** v0.1.1  
**Council:** https://github.com/amit0604/Expenser/issues/6  
**Alerts:** GitHub only (`@amit0604`)

| ID | Workstream | Agent slot | Branch | Status |
|---|---|---|---|---|
| W1-1 | Household IDOR / UUID integrity | OpenCode | `Amit-opencode-idor-hardening-20261205` | [PR #11](https://github.com/amit0604/Expenser/pull/11) · Fix Command |
| W1-2 | Role authorization + SHA-pin CI | Lead (Composer) | `Amit-composer-role-authz-20261205` | [PR #8](https://github.com/amit0604/Expenser/pull/8) |
| W1-3 | Global CSRF | **Lead takeover** (Anti Gravity quota) | `Amit-antigravity-global-csrf-20261205` | [PR #12](https://github.com/amit0604/Expenser/pull/12) |
| W1-4 | OAuth state binding | Copilot | `Amit-copilot-oauth-state-binding-20261205` | [PR #9](https://github.com/amit0604/Expenser/pull/9) · Fix Command |
| W1-5 | Prod guards / rate limits / CSP | OpenCode / DeepSeek / Copilot | TBD | Queued (not Anti Gravity until 12/12) |
| W1-6 | Ciphertext versioning / AAD | Lead | TBD | Queued |
| W1-7 | SHA-pin Actions | Lead (CI) | with W1-2 | In #8 |

## Quota / capacity

- **Anti Gravity:** paused until **2026-12-12 13:43:48** (free baseline). See `docs/agent-prompts/antigravity-quota-paused.md`.
- Alternate free slots: OpenCode, Copilot, Cursor Lead, DeepSeek.

## Merge order

`#8` → `#9` (OAuth `0007`) → `#11` (IDOR as `0008`) → `#12` (CSRF)

## Rules
- One feature per branch; no pushing to `main`
- No CI edits except Lead on W1-7
- Lead merges only; Fix Commands on CI failure
- Do not start real bank provider until W1-1…W1-4 merge
