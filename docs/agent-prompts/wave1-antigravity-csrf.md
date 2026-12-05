# Wave 1 — Anti Gravity (or Cursor worker slot)

**PM:** Composer Lead · **Issue:** https://github.com/amit0604/Expenser/issues/6

If a PR already exists for this branch, do **not** duplicate — review/fix CI only.

## Branch
`Amit-antigravity-global-csrf-20261205`

## Task
Global CSRF enforcement only.

1. Sync latest `main`.
2. Enforce CSRF on **every** mutating API route (middleware or extractor consistently).
3. Align web client header with `expenser_csrf` cookie contract in `apps/web/src/lib/api.ts`.
4. Keep Origin checks as defense in depth.
5. Add a CSRF matrix test (missing / invalid / valid).
6. Do **not** broaden into rate limits, CSP, or CI edits. Do not merge.

## Verify
Local cargo + web lint/build · open PR → await Lead.
