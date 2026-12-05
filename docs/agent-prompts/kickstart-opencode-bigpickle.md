# KICKSTART — OpenCode + Big Pickle (paste NOW)

DeepSeek quota is exhausted on OpenCode. Continue as **Big Pickle**.

Repo: https://github.com/amit0604/Expenser.git  
Lead: Composer · Alerts: GitHub only · Do **not** edit `.github/workflows/**` · Do **not** merge.

## Model / branch

- Model name in commits/branches: `bigpickle` (or `opencode-bigpickle`)
- Prefer continuing existing CSRF work — **do not open a third CSRF PR**

## Active task (W1-3)

There are two CSRF PRs. **Own only one:**

| PR | Branch | Action |
|---|---|---|
| [#16](https://github.com/amit0604/Expenser/pull/16) | `Amit-opencode-global-csrf-20261205` | **Your OpenCode PR — finish this** |
| [#12](https://github.com/amit0604/Expenser/pull/12) | `Amit-antigravity-global-csrf-20261205` | Lead takeover duplicate — leave alone |

### Do this

1. `git fetch origin` and checkout `Amit-opencode-global-csrf-20261205`
2. Rebase onto latest `main` (includes #8 role-authz, #10 IDOR, #17 shared-goal authz fix)
3. Ensure global CSRF on all mutating routes + SPA `expenser_csrf` / `X-CSRF-Token` alignment
4. Fix integration tests: household IDOR (and any mutating helpers) must send CSRF cookie + header
5. `cargo fmt --all`
6. `cargo clippy --workspace --all-targets -- -D warnings`
7. `cargo test --workspace`
8. Push to #16. Await Lead merge.

### Do not

- Touch PR #9 (Copilot OAuth) or create `0007`/`0008` migrations unless CSRF needs none
- Restart DeepSeek IDOR (#10 already merged; #11 closed)
- Take W1-5 prod-guards (assigned to Copilot)

## Attribution (required)

```
Co-authored-by: OpenCode <opencode@users.noreply.github.com>
Co-authored-by: Big Pickle <bigpickle@users.noreply.github.com>
```

See `docs/agent-prompts/attribution-snippet.md`. Big Pickle is an official contributor (`CONTRIBUTORS.md`).
