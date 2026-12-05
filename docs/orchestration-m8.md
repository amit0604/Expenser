# M8 orchestration board

Public readiness after family preview `v0.1.0`.

## Board

| ID | Package | Owner | Branch / PR | Status |
|---|---|---|---|---|
| M8-0 | Evergreen UI aligned to README screenshots | Lead (Composer) | [#40](https://github.com/amit0604/Expenser/pull/40) | ✅ merged |
| M8-1 | Public signup | Lead (Composer) | [#34](https://github.com/amit0604/Expenser/issues/34) · this PR | In progress |
| M8-2 | Email verification + password reset | Lead (Composer) | [#35](https://github.com/amit0604/Expenser/issues/35) · LogMailer scaffold | In progress (SMTP later) |
| M8-3 | Tenant isolation (RLS) | Lead (Composer) | [#36](https://github.com/amit0604/Expenser/issues/36) · GUC + policies | In progress |
| M8-4 | Salt Edge production | TBD | [#37](https://github.com/amit0604/Expenser/issues/37) · builds on #30 | Ready (needs secrets) |
| M8-5 | Legal + trust pages | Lead (Composer) | [#38](https://github.com/amit0604/Expenser/issues/38) · this PR | In progress |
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
