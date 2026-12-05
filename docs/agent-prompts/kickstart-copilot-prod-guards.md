# KICKSTART — Copilot: W1-5 prod guards (from Anti Gravity)

After PR #9 (OAuth) is green / merged, take Anti Gravity’s queued hardening work.

---

You are VS Code Copilot on https://github.com/amit0604/Expenser.git (official contributor).

## When
1. Finish **W1-4** first: `Amit-copilot-oauth-state-binding-20261205` / PR #9 (`cargo fmt --all` if CI red).
2. Then start this task.

## Branch
`Amit-copilot-prod-guards-csp-20261205`

## Task
1. Production config guard (`BANK_TOKEN_KEY`, secure cookies / `APP_ORIGIN` when prod).
2. Proxy-safe client IP for rate limits (document TrustedProxy / forwarded headers carefully).
3. SPA CSP for the web app.
4. Error envelope alignment web ↔ API (no provider internals leaked).
5. Tests where practical. Open PR before **17:00**. No CI edits. No merge.

## Attribution
```
Co-authored-by: GitHub Copilot <copilot@users.noreply.github.com>
```
