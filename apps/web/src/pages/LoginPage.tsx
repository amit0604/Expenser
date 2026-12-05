import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { ApiError, useLogin } from '../lib/api'

type FieldErrors = Record<string, string>

const inputClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink placeholder:text-muted/70 focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

export function LoginPage({
  onDone,
  publicSignupEnabled = false,
}: {
  onDone: () => void
  publicSignupEnabled?: boolean
}) {
  const login = useLogin()
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [fieldErrors, setFieldErrors] = useState<FieldErrors>({})

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setFieldErrors({})
    try {
      await login.mutateAsync({ email, password })
      onDone()
    } catch (err) {
      if (err instanceof ApiError && err.fields) {
        setFieldErrors(err.fields)
      }
    }
  }

  const globalError =
    login.isError && login.error instanceof ApiError && !login.error.fields
      ? login.error
      : null

  return (
    <div className="min-h-screen bg-canvas flex items-center justify-center px-4">
      <div className="w-full max-w-sm">
        <div className="text-center mb-8">
          <div className="inline-flex items-center justify-center h-12 w-12 rounded-2xl bg-growth/10 ring-1 ring-growth/20 mb-4">
            <span className="text-xl font-bold text-growth">E</span>
          </div>
          <h1 className="font-display text-3xl font-semibold text-ink">Sign in</h1>
          <p className="mt-1 text-sm text-muted">Your private household workspace.</p>
        </div>

        <form
          onSubmit={handleSubmit}
          className="rounded-2xl border border-line bg-panel p-6 space-y-4"
        >
          {globalError && (
            <div className="rounded-lg border border-danger/25 bg-danger/5 px-4 py-3 text-sm text-danger">
              {globalError.status === 401
                ? 'Invalid email or password.'
                : globalError.message}
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-ink/80 mb-1.5">Email</label>
            <input
              className={inputClass}
              type="email"
              value={email}
              onChange={(e) => {
                setEmail(e.target.value)
                setFieldErrors((p) => {
                  const n = { ...p }
                  delete n.email
                  return n
                })
              }}
              placeholder="you@example.com"
              autoComplete="email"
              required
            />
            {fieldErrors.email && (
              <p className="mt-1 text-xs text-danger">{fieldErrors.email}</p>
            )}
          </div>

          <div>
            <div className="mb-1.5 flex items-center justify-between">
              <label className="block text-xs font-medium text-ink/80">Password</label>
              <Link
                to="/forgot-password"
                className="text-[11px] font-medium text-growth hover:underline"
              >
                Forgot password?
              </Link>
            </div>
            <input
              className={inputClass}
              type="password"
              value={password}
              onChange={(e) => {
                setPassword(e.target.value)
                setFieldErrors((p) => {
                  const n = { ...p }
                  delete n.password
                  return n
                })
              }}
              placeholder="Your password"
              autoComplete="current-password"
              required
            />
            {fieldErrors.password && (
              <p className="mt-1 text-xs text-danger">{fieldErrors.password}</p>
            )}
          </div>

          <button
            type="submit"
            disabled={login.isPending}
            className="w-full rounded-lg bg-forest py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 disabled:cursor-not-allowed transition"
          >
            {login.isPending ? 'Signing in…' : 'Sign in'}
          </button>
        </form>

        {publicSignupEnabled && (
          <p className="mt-4 text-center text-sm text-muted">
            New here?{' '}
            <Link to="/signup" className="font-medium text-growth hover:underline">
              Create an account
            </Link>
          </p>
        )}

        <p className="mt-6 text-center text-[11px] text-muted">
          <Link to="/privacy" className="hover:text-ink">
            Privacy
          </Link>
          {' · '}
          <Link to="/terms" className="hover:text-ink">
            Terms
          </Link>
          {' · '}
          <Link to="/security" className="hover:text-ink">
            Security
          </Link>
        </p>
      </div>
    </div>
  )
}
