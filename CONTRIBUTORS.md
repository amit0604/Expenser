# Contributors

## Humans

- **Amit** ([@amit0604](https://github.com/amit0604)) — Owner. Product decisions. May change CI/CD and merge.

## Agents

- **Composer Lead** (Cursor / Grok Build) — Team lead agent.
  - Merge authority on PRs
  - Sole agent allowed to change CI/CD (with Amit)
  - Issues Fix Commands when other agents' CI fails
  - Continuous internal pen-test / security review
  - May author security tests

- **OpenCode agents** — Feature implementers on branched work only. No merge. No CI edits.
  - **DeepSeek V4.1 Flash Free** — Security feature implementer on OpenCode. Contributed household IDOR hardening and privacy-safe budget/goal aggregates.

- **Anti Gravity agents** — Feature implementers on branched work only. No merge. No CI edits.

- **VS Code Copilot agents** — Feature implementers on branched work only. No merge. No CI edits. Follow `.github/copilot-instructions.md`.

Branch convention for all agents: `Amit-[model_name]-[feature_name]-[YYYYMMDD]`.

See [AGENTS.md](./AGENTS.md) and [docs/team-workflow.md](./docs/team-workflow.md).
