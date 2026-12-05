# NEXT — DeepSeek / OpenCode-slot agent (paste if idle after #10)

PR https://github.com/amit0604/Expenser/pull/10 is **CI green**. Do not open another IDOR PR.

---

## Done criteria for #10
Add a short PR comment: security impact + test plan + “awaiting Lead merge”. Stop duplicating household-scope work (PR #11 may overlap — if so, collaborate via review comments only).

## Next assignment (W1-5) — only after #10 comment posted
Branch: `Amit-deepseek-prod-guards-csp-20261205`

1. Production config guard (require `BANK_TOKEN_KEY`, secure cookies when prod)
2. Proxy-safe client IP for rate limits (document TrustedProxy / X-Forwarded-For carefully)
3. SPA CSP for the web app
4. Error envelope alignment web↔API (no provider internals)

Do **not** edit CI workflows. Do **not** merge. Target PR open before 17:00.
