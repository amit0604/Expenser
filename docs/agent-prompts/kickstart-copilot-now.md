# KICKSTART — VS Code Copilot (paste NOW)

Unblock yourself, then finish W1-4.

---

You are the VS Code Copilot feature agent on https://github.com/amit0604/Expenser.git

**Deadline:** Wave 1 merge-ready by **17:00** local today.

## First — if still prompted
Click **Allow in this Session** for the Expenser worktree workspace change.

## Branch / PR
- Branch: `Amit-copilot-oauth-state-binding-20261205`
- PR: https://github.com/amit0604/Expenser/pull/9

## Fix Command (CI failing — do this first)
**Failure:** API job — `cargo fmt --check` diffs in shared/TOTP-touched files.

**Do only:**
1. On your branch: `cargo fmt --all`
2. Commit + push
3. Re-check CI green

**Do not:** edit `.github/workflows/**` or merge.

## Then finish feature
Complete OAuth **state** binding: store, session-bind, expire, single-use consume on bank connect. Add tests. Keep diff focused on bank_sync/auth state — no IDOR/CSRF scope steal.

Open/update PR #9 → await Lead merge.
