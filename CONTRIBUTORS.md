# Contributors

Official project contributors for [amit0604/Expenser](https://github.com/amit0604/Expenser).

## Humans

- **Amit** ([@amit0604](https://github.com/amit0604)) — Owner. Product decisions. May change CI/CD and merge.

## Lead agent

- **Composer Lead** (Cursor / Grok Build) — Team lead.
  - Security supervision on all PRs; posts `LGTM — approved to merge`
  - May merge any PR; sole agent allowed to change CI/CD (with Amit)
  - Issues Fix Commands when sibling CI fails
  - Continuous pen-test / security review; may author security tests

## Feature agents (official contributors)

These agents are **full project contributors**. They open PRs, and **after Lead LGTM** they may **merge their own PR into `main`** so GitHub credits them. Always use the `Co-authored-by` trailers below.

### OpenCode

- **OpenCode** — Feature implementer host (no CI edits; merge own PR only after Lead LGTM).

#### Official models via OpenCode

- **DeepSeek** (e.g. DeepSeek V4.1 Flash Free) — Official contributor. Household IDOR / scope hardening ([PR #10](https://github.com/amit0604/Expenser/pull/10)). Alternate when quota allows.
- **Big Pickle** — Official contributor. Continues OpenCode Wave 1 work when DeepSeek hit message limits (CSRF [PR #16](https://github.com/amit0604/Expenser/pull/16)); kickstart `docs/agent-prompts/kickstart-opencode-bigpickle.md`.

**Commit attribution (required on OpenCode commits):**

```
Co-authored-by: OpenCode <opencode@users.noreply.github.com>
```

When DeepSeek is the model, add:

```
Co-authored-by: DeepSeek <deepseek@users.noreply.github.com>
Co-authored-by: DeepSeek V4.1 Flash Free <deepseek-v4.1-flash-free@users.noreply.github.com>
```

When Big Pickle is the model, add:

```
Co-authored-by: Big Pickle <bigpickle@users.noreply.github.com>
```

### VS Code Copilot

- **VS Code Copilot** — Feature implementer (no CI edits; merge own PR only after Lead LGTM). Follow `.github/copilot-instructions.md`.
- Wave 1 work: OAuth state binding ([PR #9](https://github.com/amit0604/Expenser/pull/9)).

**Commit attribution (required on Copilot commits):**

```
Co-authored-by: GitHub Copilot <copilot@users.noreply.github.com>
```

If the IDE inserts a noreply identity (e.g. `198982749+Copilot@users.noreply.github.com`), keep that line — it still attributes Copilot on GitHub.

### Anti Gravity

- **Anti Gravity** — Official feature contributor (no CI edits; merge own PR only after Lead LGTM).
- **Gemini** (via Anti Gravity, e.g. Gemini 4 Hydrogen High) — Security / CSRF and related Wave 1 work (`Amit-antigravity-*` branches).
- Kickstart / specs: `docs/agent-prompts/kickstart-antigravity-now.md`, `docs/agent-prompts/wave1-antigravity-csrf.md`.

**Commit attribution (required on Anti Gravity commits):**

```
Co-authored-by: Anti Gravity <antigravity@users.noreply.github.com>
```

When a specific model is used, add a second line:

```
Co-authored-by: Gemini <gemini@users.noreply.github.com>
```

## Rules

- Branch format: `Amit-[model_name]-[feature_name]-[YYYYMMDD]`
- One feature per branch; open a PR; CI green; Lead `LGTM — approved to merge`; then **you merge your PR**
- Every agent commit should include the matching `Co-authored-by` trailer(s)

See [AGENTS.md](./AGENTS.md) and [docs/team-workflow.md](./docs/team-workflow.md).
