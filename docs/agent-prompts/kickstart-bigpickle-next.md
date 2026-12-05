# KICKSTART — Big Pickle (paste NOW)

> **SUPERSEDED (2026-12-05):** OpenCode is fully blocked. Lead (Composer) owns this task as `Amit-composer-sum-cast-private-account-20261205`. See `opencode-standdown.md`. Do not start from OpenCode.

CSRF ([PR #16](https://github.com/amit0604/Expenser/pull/16)) is done / merging. You have a **new** security task.

Repo: https://github.com/amit0604/Expenser.git  
Lead: Composer · **No CI edits. No merge.**

```
Co-authored-by: OpenCode <opencode@users.noreply.github.com>
Co-authored-by: Big Pickle <bigpickle@users.noreply.github.com>
```

## Branch

```
Amit-bigpickle-sum-cast-and-private-account-leak-20261205
```

(If taken, append `-2`.)

## Task (security hardening — two related fixes)

### 1) `SUM(bigint)` → numeric 500s
On `main`, some ledger aggregates cast poorly in Postgres (`SUM(bigint)` returns `numeric`).  
Find and fix remaining places that still blow up (especially `apps/api/src/dashboard/repository.rs` and `apps/api/src/steering/routes.rs` — accounts/goals/budgets may already cast). Use `::BIGINT` (or equivalent) consistently. Add/adjust a regression test if practical.

### 2) Private account UUID leak on shared steering
Shared recurring rules (and similar) must **not** expose another member’s private `account_id` in list/API responses.  
Reject linking a private account on **shared** rules at create time (if not already), and redact or omit foreign private account ids from list payloads for non-owners. Add a two-user regression test.

## Verify

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Open a PR → await Lead.

## Do not

- Touch Copilot OAuth ([PR #9](https://github.com/amit0604/Expenser/pull/9)) or W1-5 prod-guards
- Edit `.github/workflows/**`
- Open another CSRF PR
