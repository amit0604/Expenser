# KICKSTART — VS Code Copilot: Wave 2 session inventory

Wave 1 is done (#27). OpenCode/Anti Gravity still stood down. Take **Wave 2 #4**.

Repo: https://github.com/amit0604/Expenser.git  
Official contributor — Co-authored-by required. **No CI edits.** Merge only after Lead `LGTM — approved to merge`.

```
Co-authored-by: GitHub Copilot <copilot@users.noreply.github.com>
```

## Branch

```
Amit-copilot-session-inventory-revoke-20261205
```

(If taken, append `-2`.)

## Task

1. List active sessions for the current user (id, created_at, last_seen, user-agent / IP redacted or truncated, current-session flag).
2. Revoke a single session by id (own sessions only) + revoke-all-others.
3. CSRF + auth on all mutate routes; rate-limit revoke endpoints.
4. Never return raw session tokens. Prefer hashed token lookup already used by auth.
5. SPA: minimal sessions page or settings section (reuse AppShell).
6. Tests for: list scoped to user; cannot revoke another user’s session; revoke current logs out.

## Verify

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --filter @expenser/web lint && pnpm --filter @expenser/web build
```

Open one PR → await Lead.

## Do not

- Touch ciphertext / key ring (W1-6 Lead)
- Edit `.github/workflows/**`
- Start bank aggregator work
