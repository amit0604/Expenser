# Wave 1 — VS Code Copilot (or Cursor worker slot)

**PM:** Composer Lead · **Issue:** https://github.com/amit0604/Expenser/issues/6

If a PR already exists for this branch, do **not** duplicate — review/fix CI only.

## Branch
`Amit-copilot-oauth-state-binding-20261205`

## Task
Bank OAuth state binding only (no full sync rewrite).

1. Sync latest `main`.
2. Generate cryptographically random OAuth `state`, bind to initiating session + user/household + provider.
3. Short expiry; consume atomically exactly once.
4. Tests: mismatch, expiry, replay, concurrent consume.
5. Never log state or provider tokens.
6. Do **not** include sync-idempotency unique constraints in this PR (follow-up). No CI edits. No merge.

## Verify
Local cargo checks · open PR → await Lead.
