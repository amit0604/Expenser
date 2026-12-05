# M8 orchestration board

Public readiness after family preview `v0.1.0`.

## Board

| ID | Package | Owner | Branch / PR | Status |
|---|---|---|---|---|
| M8-0 | Evergreen UI aligned to README screenshots | Lead (Composer) | `Amit-composer-evergreen-ui-m8-ground-20261206` | In progress |
| M8-1 | Public signup | TBD (feature agent) | [#34](https://github.com/amit0604/Expenser/issues/34) | Ready to start |
| M8-2 | Email verification + password reset | TBD | [#35](https://github.com/amit0604/Expenser/issues/35) | Blocked on M8-1 + SMTP decision |
| M8-3 | Tenant isolation (RLS) | TBD | [#36](https://github.com/amit0604/Expenser/issues/36) | Ready to start (parallel) |
| M8-4 | Salt Edge production | TBD | [#37](https://github.com/amit0604/Expenser/issues/37) · builds on #30 | Ready (needs secrets) |
| M8-5 | Legal + trust pages | TBD | [#38](https://github.com/amit0604/Expenser/issues/38) | Ready (parallel) |
| M8-6 | Load + security gate | Lead | [#39](https://github.com/amit0604/Expenser/issues/39) | After M8-1…M8-5 |

## Open decisions (Owner: Amit)

1. **Email provider** — SMTP self-host vs Resend/Postmark/etc. for verify + reset.
2. **Public hostname** — production `APP_ORIGIN` / Cloudflare Tunnel hostname for cookies + OAuth callbacks.
3. **Salt Edge** — sandbox vs production app credentials; store only in deploy secrets.

## Agent rules

- Branch: `Amit-[model]-[feature]-YYYYMMDD`
- One package per branch/PR; never push to `main`
- Call out security impact in every PR
- Wait for Lead `LGTM — approved to merge` before merging own PR
