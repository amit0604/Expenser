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

Copilot always loads `.github/copilot-instructions.md`. First assignment: `docs/agent-prompts/copilot-first-prompt.md`.

## Starting work

1. Sync `main`.
2. Create `Amit-[model_name]-[feature_name]-[YYYYMMDD]`.
3. Implement only that feature.
4. Run local checks from README.
5. Open PR → assign Lead for review.
6. If CI fails → request Fix Command from Lead (do not edit workflows).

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
