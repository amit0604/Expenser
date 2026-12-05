import { type AuthPayload, useMe, useSetupStatus } from '../lib/api'
import { LoginPage } from '../pages/LoginPage'
import { SetupPage } from '../pages/SetupPage'

type Props = {
  children: (auth: AuthPayload) => React.ReactNode
}

/**
 * AuthGate sits above the router outlet and decides what to render:
 *   1. First-run setup (needsSetup = true)  → <SetupPage>
 *   2. Not authenticated                     → <LoginPage>
 *   3. Authenticated                         → children(auth)
 *
 * It shows a minimal loading state while the initial /api/auth/me fetch
 * is in flight so we don't flash the login page on hard reload.
 */
export function AuthGate({ children }: Props) {
  const setup = useSetupStatus()
  const me = useMe()

  // Still waiting for the first check — show nothing (avoids flash).
  if (me.isPending || setup.isPending) {
    return (
      <div className="min-h-screen bg-slate-950 flex items-center justify-center">
        <span className="text-sm text-slate-500">Loading…</span>
      </div>
    )
  }

  // First run: no users exist yet.
  if (setup.data?.needsSetup) {
    return (
      <SetupPage
        onDone={() => {
          // useSetup already updates the query cache; a re-render will route
          // us into the authenticated branch automatically.
        }}
      />
    )
  }

  // Not authenticated (401 from /api/auth/me).
  if (!me.data) {
    return (
      <LoginPage
        onDone={() => {
          // useLogin already sets ['me'] in the cache; re-render picks it up.
        }}
      />
    )
  }

  return <>{children(me.data)}</>
}
