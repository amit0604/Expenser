import { Link, useSearch } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import {
  ApiError,
  useForgotPassword,
  useResetPassword,
  useVerifyEmail,
} from '../lib/api'

const inputClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink placeholder:text-muted/70 focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

function Shell({
  title,
  subtitle,
  children,
}: {
  title: string
  subtitle: string
  children: React.ReactNode
}) {
  return (
    <div className="min-h-screen bg-canvas flex items-center justify-center px-4">
      <div className="w-full max-w-sm">
        <div className="text-center mb-8">
          <h1 className="font-display text-3xl font-semibold text-ink">{title}</h1>
          <p className="mt-2 text-sm text-muted">{subtitle}</p>
        </div>
        <div className="rounded-2xl border border-line bg-panel p-6 space-y-4">{children}</div>
        <p className="mt-4 text-center text-sm text-muted">
          <Link to="/" className="text-growth hover:underline">
            Back to sign in
          </Link>
        </p>
      </div>
    </div>
  )
}

export function ForgotPasswordPage() {
  const forgot = useForgotPassword()
  const [email, setEmail] = useState('')
  const [done, setDone] = useState(false)

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    try {
      await forgot.mutateAsync({ email })
      setDone(true)
    } catch {
      // Still show generic success to avoid enumeration via error timing UX.
      setDone(true)
    }
  }

  if (done) {
    return (
      <Shell title="Check your email" subtitle="If an account exists, reset instructions were sent.">
        <p className="text-sm text-muted">
          You can close this page and follow the link in your inbox.
        </p>
      </Shell>
    )
  }

  return (
    <Shell title="Forgot password" subtitle="We’ll email a reset link if the account exists.">
      <form onSubmit={handleSubmit} className="space-y-4">
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1.5">Email</label>
          <input
            className={inputClass}
            type="email"
            required
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            autoComplete="email"
          />
        </div>
        <button
          type="submit"
          disabled={forgot.isPending}
          className="w-full rounded-lg bg-forest py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 transition"
        >
          {forgot.isPending ? 'Sending…' : 'Send reset link'}
        </button>
      </form>
    </Shell>
  )
}

export function ResetPasswordPage() {
  const reset = useResetPassword()
  const search = useSearch({ strict: false }) as { token?: string }
  const [token, setToken] = useState(search.token ?? '')
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [done, setDone] = useState(false)

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setError(null)
    try {
      await reset.mutateAsync({ token, password })
      setDone(true)
    } catch (err) {
      setError(err instanceof ApiError ? err.message : 'Reset failed.')
    }
  }

  if (done) {
    return (
      <Shell title="Password updated" subtitle="Sign in with your new password.">
        <Link
          to="/"
          className="block w-full rounded-lg bg-forest py-2.5 text-center text-sm font-semibold text-canvas hover:bg-forest-deep transition"
        >
          Sign in
        </Link>
      </Shell>
    )
  }

  return (
    <Shell title="Reset password" subtitle="Choose a new password for your account.">
      <form onSubmit={handleSubmit} className="space-y-4">
        {error && (
          <div className="rounded-lg border border-danger/25 bg-danger/5 px-4 py-3 text-sm text-danger">
            {error}
          </div>
        )}
        {!search.token && (
          <div>
            <label className="block text-xs font-medium text-ink/80 mb-1.5">Reset token</label>
            <input
              className={inputClass}
              value={token}
              onChange={(e) => setToken(e.target.value)}
              required
            />
          </div>
        )}
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1.5">New password</label>
          <input
            className={inputClass}
            type="password"
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="new-password"
            placeholder="Minimum 12 characters"
          />
        </div>
        <button
          type="submit"
          disabled={reset.isPending}
          className="w-full rounded-lg bg-forest py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 transition"
        >
          {reset.isPending ? 'Saving…' : 'Update password'}
        </button>
      </form>
    </Shell>
  )
}

export function VerifyEmailPage() {
  const verify = useVerifyEmail()
  const search = useSearch({ strict: false }) as { token?: string }
  const [status, setStatus] = useState<'pending' | 'ok' | 'error'>('pending')
  const [message, setMessage] = useState('Confirming your email…')

  useEffect(() => {
    const token = search.token
    if (!token) {
      setStatus('error')
      setMessage('Missing verification token.')
      return
    }
    verify
      .mutateAsync({ token })
      .then(() => {
        setStatus('ok')
        setMessage('Email verified. You can continue using Expenser.')
      })
      .catch((err) => {
        setStatus('error')
        setMessage(err instanceof ApiError ? err.message : 'Verification failed.')
      })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search.token])

  return (
    <Shell
      title={status === 'ok' ? 'Email verified' : status === 'error' ? 'Verification failed' : 'Verifying'}
      subtitle={message}
    >
      <Link
        to="/"
        className="block w-full rounded-lg bg-forest py-2.5 text-center text-sm font-semibold text-canvas hover:bg-forest-deep transition"
      >
        Continue
      </Link>
    </Shell>
  )
}
