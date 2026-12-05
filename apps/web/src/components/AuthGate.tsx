import { useRouterState } from '@tanstack/react-router'
import { type AuthPayload, useMe, useSetupStatus } from '../lib/api'
import {
  ForgotPasswordPage,
  ResetPasswordPage,
  VerifyEmailPage,
} from '../pages/AuthEmailPages'
import { LegalPage } from '../pages/LegalPage'
import { LoginPage } from '../pages/LoginPage'
import { SetupPage } from '../pages/SetupPage'
import { SignupPage } from '../pages/SignupPage'

type Props = {
  children: (auth: AuthPayload) => React.ReactNode
}

const LEGAL: Record<string, 'privacy' | 'terms' | 'security'> = {
  '/privacy': 'privacy',
  '/terms': 'terms',
  '/security': 'security',
}

/**
 * AuthGate sits above the router outlet and decides what to render:
 *   1. Legal / email flows (public)
 *   2. First-run setup (needsSetup = true)
 *   3. Public signup when enabled
 *   4. Login
 *   5. Authenticated shell
 */
export function AuthGate({ children }: Props) {
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const setup = useSetupStatus()
  const me = useMe()

  if (LEGAL[pathname]) {
    return <LegalPage kind={LEGAL[pathname]} />
  }

  if (me.isPending || setup.isPending) {
    return (
      <div className="min-h-screen bg-canvas flex items-center justify-center">
        <span className="text-sm text-muted">Loading…</span>
      </div>
    )
  }

  if (setup.data?.needsSetup) {
    return <SetupPage onDone={() => undefined} />
  }

  if (!me.data) {
    if (pathname === '/signup' && setup.data?.publicSignupEnabled) {
      return <SignupPage onDone={() => undefined} />
    }
    if (pathname === '/forgot-password') {
      return <ForgotPasswordPage />
    }
    if (pathname === '/reset-password') {
      return <ResetPasswordPage />
    }
    if (pathname === '/verify-email') {
      return <VerifyEmailPage />
    }
    return (
      <LoginPage
        onDone={() => undefined}
        publicSignupEnabled={Boolean(setup.data?.publicSignupEnabled)}
      />
    )
  }

  return <>{children(me.data)}</>
}
