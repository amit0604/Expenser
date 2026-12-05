# KICKSTART — OpenCode: take over W1-3 CSRF (from Anti Gravity)

Anti Gravity is **quota-blocked**. You own global CSRF now. Deadline **17:00** local.

---

You are OpenCode on https://github.com/amit0604/Expenser.git (official contributor).

## Branch
`Amit-opencode-global-csrf-20261205`  
(Do **not** use `Amit-antigravity-global-csrf-20261205` unless you are deliberately continuing that worktree — prefer this OpenCode branch from latest `main`.)

## Task (only)
1. Sync latest `main`.
2. Enforce CSRF on **every** mutating API route.
3. Align `apps/web/src/lib/api.ts` with `expenser_csrf` cookie/header contract.
4. CSRF matrix tests (missing / wrong / valid).
5. `cargo fmt --all` · clippy · test · web lint/build.
6. Open PR. Do not merge. Do not edit CI.

## Attribution
```
Co-authored-by: OpenCode <opencode@users.noreply.github.com>
```

## Do not
- Wait for Anti Gravity
- Duplicate IDOR (#10 merged; #11 if still open — finish fmt only, don’t expand)
- Touch OAuth (Copilot) or prod-guards (Copilot W1-5 next)
