# KICKSTART — VS Code Copilot (paste NOW)

You are idle / blocked. Unblock **PR #9**, then take W1-5.  
Repo: https://github.com/amit0604/Expenser.git  
Official contributor — use Co-authored-by. **No CI edits. No merge.**

```
Co-authored-by: GitHub Copilot <copilot@users.noreply.github.com>
```

---

## Task A — Finish W1-4 OAuth (required first)

**PR:** https://github.com/amit0604/Expenser/pull/9  
**Branch:** `Amit-copilot-oauth-state-binding-20261205`

### Fix Command (API CI red)

**Failure:** migration version **7 already on `main`** (`0007_household_integrity.sql`). Your `0007_bank_oauth_states.sql` collides → oauth tests cannot migrate.

**Do this (only):**

1. `git fetch origin` and rebase onto latest `main`
2. Rename migration to **`0008_bank_oauth_states.sql`** (no other `0007`/`0008` collision)
3. `cargo fmt --all`
4. `cargo clippy --workspace --all-targets -- -D warnings`
5. `cargo test --workspace`
6. Redact provider/internal error strings returned to clients (log sanitized server-side only)
7. Commit + push to #9
8. Stop and await Lead merge

**Do not:** steal CSRF (#12/#16), IDOR, or role-authz work.

---

## Task B — After #9 is merged (W1-5)

**Branch:** `Amit-copilot-prod-guards-csp-20261205`  
**Spec:** `docs/agent-prompts/kickstart-copilot-prod-guards.md`

Prod config guard, proxy-safe rate limits (incl. bank link/connect), error envelope alignment, SPA CSP. One PR. Await Lead.

---

If the IDE asks for workspace trust / worktree access: **Allow in this Session**.
