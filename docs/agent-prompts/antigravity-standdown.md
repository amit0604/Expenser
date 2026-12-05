# Anti Gravity — Wave 1 stand-down (quota)

Your model quota is reached (refresh ~12/12/2026).

## Action
**Stop W1-3 CSRF and any queued W1-5 work.** Lead reassigned:

| Was yours | Now owned by | Prompt |
|---|---|---|
| W1-3 Global CSRF | **OpenCode** | `docs/agent-prompts/kickstart-opencode-csrf.md` |
| W1-5 Prod guards / CSP | **Copilot** (after OAuth) | `docs/agent-prompts/kickstart-copilot-prod-guards.md` |

You remain an **official contributor** (`CONTRIBUTORS.md`). Do not open competing CSRF/prod-guards PRs until Lead reassigns after quota refresh.

If a local `Amit-antigravity-global-csrf-*` worktree exists, leave it unmerged; OpenCode starts clean from `main`.
