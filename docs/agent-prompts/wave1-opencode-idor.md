# Wave 1 — OpenCode (or Cursor worker slot)

**PM:** Composer Lead · **Issue:** https://github.com/amit0604/Expenser/issues/6

If a PR already exists for this branch, do **not** duplicate — review/fix CI only.

## Branch
`Amit-opencode-idor-hardening-20261205`

## Task
Cross-household UUID / IDOR hardening only.

1. Sync latest `main`.
2. For transactions, imports, budgets, goals, recurring: reject account/category UUIDs that are not in the authenticated household (and respect account visibility).
3. Add DB constraints where structurally possible.
4. Add a two-household regression test suite.
5. Do **not** implement role-policy changes (Lead owns that).
6. Do **not** edit `.github/workflows/**` or merge.

## Verify
`cargo fmt --all -- --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` · open PR → await Lead.
