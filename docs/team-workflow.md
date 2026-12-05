# Team workflow (Grok Build + OpenCode + Anti Gravity + VS Code Copilot)

## Operating model

```
Amit (owner)
    │
    ▼
Lead = Composer on Cursor / Grok Build
    │  - assigns work / Fix Commands
    │  - pen-tests & reviews PRs
    │  - merges to main
    │  - owns CI/CD changes
    │
    ├── OpenCode (free models)     → feature branches → PRs
    ├── Anti Gravity (free)        → feature branches → PRs
    └── VS Code Copilot (free tier when possible) → feature branches → PRs
```

Alternate OpenCode, Anti Gravity, and Copilot when free-tier limits hit. Lead may also implement critical security fixes directly.

OpenCode (**DeepSeek**, **Big Pickle**), VS Code Copilot, and **Anti Gravity** are **official contributors** — see `CONTRIBUTORS.md`. Every agent commit should include the matching `Co-authored-by` trailer so they appear on GitHub’s contributors list after merge.

- Copilot: `.github/copilot-instructions.md`
- Anti Gravity: `.github/antigravity-instructions.md`
- Kickstarts: `docs/agent-prompts/`

## Starting work

1. Sync `main`.
2. Create a dedicated git worktree and branch `Amit-[model_name]-[feature_name]-[YYYYMMDD]`.
3. Implement only that feature.
4. Run local checks from README.
5. Open PR → assign Lead for review.
6. If CI fails → request Fix Command from Lead (do not edit workflows).

## Workspace isolation (agents must not overwrite each other)

Multiple agents may work in the same repository at the same time. To keep one
agent from running over another:

1. Every agent works in its own git worktree, for example
   `../Expenser-worktrees/<feature>`. Never share or reuse another agent's
   worktree.
2. Never edit, stage, commit, reset, stash, clean, or force-push another agent's
   branch or working tree. Touch only the branch named in your assignment.
3. Before starting, fetch the latest base and branch from it. If the intended
   branch name already exists, append `-2`, `-3`, … instead of reusing it.
4. One feature per branch. Do not push unrelated WIP or another agent's files.
5. If you find another agent's uncommitted work, leave it untouched and report
   it to the Lead.
6. Remove a worktree only after its branch is merged, and only with Amit's or the
   Lead's approval.

## Lead Fix Command format

When CI or review fails, Lead replies with:

```md
## Fix Command
**PR / branch:** …
**Failure:** …
**Do this (only):**
1. …
2. …
**Do not:** touch `.github/workflows/**`, unrelated files, or merge.
**Verify:** …
```

## Merge policy

- Squash or merge only via Lead (or Amit)
- Security-sensitive PRs need Lead pen-test notes in the review
- Feature agents never enable auto-merge

## Owner alerts (GitHub only)

Alert Amit on GitHub only (Release + Issue/PR `@amit0604`). Never send email for agent/team status.

## Priority backlog (security-first)

See [security-backlog.md](./security-backlog.md).
