import { Link } from '@tanstack/react-router'
import { ShieldCheck } from 'lucide-react'
import { useState } from 'react'
import { ApiError, useSignup } from '../lib/api'
import {
  COUNTRIES,
  CURRENCIES,
  DEFAULT_COUNTRY,
  DEFAULT_CURRENCY,
  DEFAULT_LOCALE,
  LOCALES,
  TIMEZONES,
  resolveTimezone,
} from '../lib/localeOptions'

type FieldErrors = Record<string, string>

function Field({
  label,
  error,
  children,
}: {
  label: string
  error?: string
  children: React.ReactNode
}) {
  return (
    <div>
      <label className="block text-xs font-medium text-ink/80 mb-1.5">{label}</label>
      {children}
      {error && <p className="mt-1 text-xs text-danger">{error}</p>}
    </div>
  )
}

const inputClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink placeholder:text-muted/70 focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

const selectClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

export function SignupPage({ onDone }: { onDone: () => void }) {
  const signup = useSignup()
  const [form, setForm] = useState(() => ({
    displayName: '',
    email: '',
    password: '',
    householdName: '',
    countryCode: DEFAULT_COUNTRY,
    baseCurrency: DEFAULT_CURRENCY,
    locale: DEFAULT_LOCALE,
    timezone: resolveTimezone(),
  }))
  const [fieldErrors, setFieldErrors] = useState<FieldErrors>({})

  function set(key: keyof typeof form) {
    return (e: React.ChangeEvent<HTMLInputElement | HTMLSelectElement>) => {
      setForm((prev) => ({ ...prev, [key]: e.target.value }))
      setFieldErrors((prev) => {
        const next = { ...prev }
        delete next[key]
        return next
      })
    }
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setFieldErrors({})
    try {
      await signup.mutateAsync(form)
      onDone()
    } catch (err) {
      if (err instanceof ApiError && err.fields) {
        setFieldErrors(err.fields)
      }
    }
  }

  return (
    <div className="min-h-screen bg-canvas flex items-center justify-center px-4 py-12">
      <div className="w-full max-w-lg">
        <div className="text-center mb-8">
          <div className="inline-flex items-center justify-center h-12 w-12 rounded-2xl bg-growth/10 ring-1 ring-growth/20 mb-4">
            <span className="text-xl font-bold text-growth">E</span>
          </div>
          <h1 className="font-display text-3xl font-semibold text-ink">Create your household</h1>
          <p className="mt-2 text-sm text-muted">
            Public signup for a new Expenser workspace.
          </p>
        </div>

        <form
          onSubmit={handleSubmit}
          className="rounded-2xl border border-line bg-panel p-6 space-y-5"
        >
          {signup.isError && signup.error instanceof ApiError && !signup.error.fields && (
            <div className="rounded-lg border border-danger/25 bg-danger/5 px-4 py-3 text-sm text-danger">
              {signup.error.message}
            </div>
          )}

          <div className="space-y-3">
            <Field label="Display name" error={fieldErrors.displayName}>
              <input
                className={inputClass}
                value={form.displayName}
                onChange={set('displayName')}
                required
                autoComplete="name"
              />
            </Field>
            <Field label="Email" error={fieldErrors.email}>
              <input
                className={inputClass}
                type="email"
                value={form.email}
                onChange={set('email')}
                required
                autoComplete="email"
              />
            </Field>
            <Field label="Password" error={fieldErrors.password}>
              <input
                className={inputClass}
                type="password"
                value={form.password}
                onChange={set('password')}
                required
                autoComplete="new-password"
                placeholder="Minimum 12 characters"
              />
            </Field>
            <Field label="Household name" error={fieldErrors.householdName}>
              <input
                className={inputClass}
                value={form.householdName}
                onChange={set('householdName')}
                required
              />
            </Field>
            <Field label="Country" error={fieldErrors.countryCode}>
              <select className={selectClass} value={form.countryCode} onChange={set('countryCode')}>
                {COUNTRIES.map((c) => (
                  <option key={c.value} value={c.value}>
                    {c.label}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Base currency" error={fieldErrors.baseCurrency}>
              <select
                className={selectClass}
                value={form.baseCurrency}
                onChange={set('baseCurrency')}
              >
                {CURRENCIES.map((c) => (
                  <option key={c.value} value={c.value}>
                    {c.label}
                  </option>
                ))}
              </select>
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label="Local" error={fieldErrors.locale}>
                <select className={selectClass} value={form.locale} onChange={set('locale')}>
                  {LOCALES.map((l) => (
                    <option key={l.value} value={l.value}>
                      {l.label}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Timezone" error={fieldErrors.timezone}>
                <select className={selectClass} value={form.timezone} onChange={set('timezone')}>
                  {TIMEZONES.map((tz) => (
                    <option key={tz} value={tz}>
                      {tz.replace(/_/g, ' ')}
                    </option>
                  ))}
                </select>
              </Field>
            </div>
          </div>

          <div className="flex items-start gap-2 rounded-lg border border-growth/20 bg-growth/5 px-3 py-2.5">
            <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0 text-growth" />
            <p className="text-xs leading-relaxed text-muted">
              By creating an account you agree to the{' '}
              <Link to="/terms" className="text-growth hover:underline">
                Terms
              </Link>{' '}
              and{' '}
              <Link to="/privacy" className="text-growth hover:underline">
                Privacy Policy
              </Link>
              .
            </p>
          </div>

          <button
            type="submit"
            disabled={signup.isPending}
            className="w-full rounded-lg bg-forest py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 transition"
          >
            {signup.isPending ? 'Creating…' : 'Create account'}
          </button>
        </form>

        <p className="mt-4 text-center text-sm text-muted">
          Already have an account?{' '}
          <Link to="/" className="font-medium text-growth hover:underline">
            Sign in
          </Link>
        </p>
      </div>
    </div>
  )
}
