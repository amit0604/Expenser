# KICKSTART — VS Code Copilot (paste NOW)

OpenCode is down. You + Lead are the only active agents.  
**W1-4 OAuth (#9) is merged.** Take **W1-5** now.

Repo: https://github.com/amit0604/Expenser.git  
Official contributor — use Co-authored-by. **No CI edits.** Merge only after Lead posts `LGTM — approved to merge`.

```
Co-authored-by: GitHub Copilot <copilot@users.noreply.github.com>
```

---

## Task — W1-5 prod guards

**Branch:** `Amit-copilot-prod-guards-csp-20261205`  
**Spec:** `docs/agent-prompts/kickstart-copilot-prod-guards.md`

1. `git fetch origin` and branch from latest `main`
2. Production config guard (`BANK_TOKEN_KEY`, secure cookies / `APP_ORIGIN` when prod)
3. Proxy-safe client IP for rate limits (incl. bank link/connect)
4. SPA CSP for the web app
5. Error envelope alignment web ↔ API (no provider internals leaked)
6. Tests where practical
7. `cargo fmt --all` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace`
8. Open one PR → await Lead

**Do not:** touch OpenCode/Big Pickle sum-cast work, ciphertext (W1-6), or `.github/workflows/**`.

---

If the IDE asks for workspace trust / worktree access: **Allow in this Session**.
