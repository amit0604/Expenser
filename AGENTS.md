# Expenser Agent Handbook

Multi-agent team for [amit0604/Expenser](https://github.com/amit0604/Expenser.git).

## Roles

| Role | Who | Authority |
|---|---|---|
| Owner | Amit | Final product decisions; may change CI/CD |
| Lead | Composer (Cursor / Grok Build) | Merge PRs; change CI/CD; pen-test; issue fix commands; create security tests |
| Feature agents (official contributors) | OpenCode (+ DeepSeek, Big Pickle), Anti Gravity, VS Code Copilot (free-tier where possible) | Feature/fix branches only; never merge; never edit CI/CD; listed in CONTRIBUTORS.md; use Co-authored-by on commits |

Only **Amit** and **Lead** may:

- Merge or accept PRs
- Modify `.github/workflows/**`, CI secrets, branch protection
- Change this handbook or `CODEOWNERS`

## Branch naming (mandatory)

```
Amit-[model_name]-[feature_name]-[YYYYMMDD]
```

Examples:

- `Amit-composer-fail-closed-keys-20261205`
- `Amit-opencode-csrf-middleware-20261205`
- `Amit-antigravity-idor-household-scope-20261205`
- `Amit-copilot-totp-login-challenge-20261205`
- `Amit-deepseek-idor-household-scope-20261205`
- `Amit-bigpickle-global-csrf-20261205`

Rules:

1. One feature per branch. Never push straight to `main`.
2. Pull latest `main` before starting. Do not overwrite another agent's branch.
3. If a branch name collides, append `-2`, `-3`, …
4. Prefer free-tier models; alternate OpenCode (DeepSeek ↔ Big Pickle) / Anti Gravity / Copilot / Cursor when quota is exhausted.

## Definition of done

1. Feature complete on your branch
2. Local checks green (see README Checks)
3. Security impact reviewed (authz, CSRF, encryption, IDOR)
4. Open a PR against `main` with summary + test plan
5. Stop. Wait for Lead review / merge. Do not self-merge.

## Owner alerts (GitHub only)

Notify **Amit** (`@amit0604`) on GitHub — never email/SMS.

- Releases → GitHub Release + issue mentioning `@amit0604`
- Ready-for-review / blockers → GitHub issue or PR comment with `@amit0604`
- Do not use Gmail/Outlook or other mail integrations for team alerts

## CI failure protocol

If CI fails on your PR:

1. Do **not** edit workflow files.
2. Paste the failing job logs into chat.
3. Lead issues a **Fix Command** (exact steps + files).
4. You apply only that fix on your branch and push.

## Security ethics (always)

- Fail closed on secrets and crypto keys
- Every mutate route: auth + CSRF + household scope + role check where required
- No cross-household UUID references
- Never log tokens, passwords, TOTP secrets, or bank payloads
- Prefer new tests for every security fix
- Treat financial data as highly sensitive

## Tooling split

| Surface | Primary agent |
|---|---|
| Orchestration, merges, CI triage, pen-test | Composer (this Lead) |
| Feature implementation | OpenCode ↔ Anti Gravity ↔ VS Code Copilot (alternate free models) |
| Copilot repo instructions | `.github/copilot-instructions.md` |
| Docs / prompts for other tools | `docs/agent-prompts/` |
