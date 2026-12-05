import { ShieldCheck } from 'lucide-react'
import { useState } from 'react'
import { ApiError, useSetup } from '../lib/api'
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
      <label className="block text-xs font-medium text-slate-300 mb-1.5">
        {label}
      </label>
      {children}
      {error && (
        <p className="mt-1 text-xs text-red-400">{error}</p>
      )}
    </div>
  )
}

const inputClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition'

const selectClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition'

export function SetupPage({ onDone }: { onDone: () => void }) {
  const setup = useSetup()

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
      await setup.mutateAsync(form)
      onDone()
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.fields) {
          setFieldErrors(err.fields)
        }
      }
    }
  }

  return (
    <div className="min-h-screen bg-slate-950 flex items-center justify-center px-4 py-12">
      <div className="w-full max-w-lg">
        {/* Header */}
        <div className="text-center mb-8">
          <div className="inline-flex items-center justify-center h-12 w-12 rounded-2xl bg-emerald-400/10 ring-1 ring-emerald-400/20 mb-4">
            <span className="text-xl font-bold text-emerald-300">E</span>
          </div>
          <h1 className="text-2xl font-semibold text-white">Welcome to Expenser</h1>
          <p className="mt-2 text-sm text-slate-400">
            Set up your household — this takes about a minute.
          </p>
        </div>

        <form
          onSubmit={handleSubmit}
          className="rounded-2xl border border-slate-800 bg-slate-900/60 p-6 space-y-5"
        >
          {/* Global error */}
          {setup.isError && setup.error instanceof ApiError && !setup.error.fields && (
            <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-300">
              {setup.error.message}
            </div>
          )}

          {/* Section: Your account */}
          <div>
            <p className="text-xs font-semibold uppercase tracking-widest text-slate-500 mb-3">
              Your account
            </p>
            <div className="space-y-3">
              <Field label="Display name" error={fieldErrors.displayName}>
                <input
                  className={inputClass}
                  type="text"
                  value={form.displayName}
                  onChange={set('displayName')}
                  placeholder="e.g. Alex"
                  autoComplete="name"
                  required
                />
              </Field>
              <Field label="Email" error={fieldErrors.email}>
                <input
                  className={inputClass}
                  type="email"
                  value={form.email}
                  onChange={set('email')}
                  placeholder="you@example.com"
                  autoComplete="email"
                  required
                />
              </Field>
              <Field label="Password" error={fieldErrors.password}>
                <input
                  className={inputClass}
                  type="password"
                  value={form.password}
                  onChange={set('password')}
                  placeholder="Minimum 12 characters"
                  autoComplete="new-password"
                  required
                />
              </Field>
            </div>
          </div>

          <hr className="border-slate-800" />

          {/* Section: Household */}
          <div>
            <p className="text-xs font-semibold uppercase tracking-widest text-slate-500 mb-3">
              Household
            </p>
            <div className="space-y-3">
              <Field label="Household name" error={fieldErrors.householdName}>
                <input
                  className={inputClass}
                  type="text"
                  value={form.householdName}
                  onChange={set('householdName')}
                  placeholder="e.g. The Smith Family"
                  required
                />
              </Field>
              <Field label="Country" error={fieldErrors.countryCode}>
                <select
                  className={selectClass}
                  value={form.countryCode}
                  onChange={set('countryCode')}
                >
                  {COUNTRIES.map((c) => (
                    <option key={c.value} value={c.value}>
                      {c.label}
                    </option>
                  ))}
                </select>
              </Field>
            </div>
          </div>

          <hr className="border-slate-800" />

          {/* Section: Preferences */}
          <div>
            <p className="text-xs font-semibold uppercase tracking-widest text-slate-500 mb-3">
              Money &amp; locale
            </p>
            <div className="space-y-3">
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
                <Field label="Locale" error={fieldErrors.locale}>
                  <select
                    className={selectClass}
                    value={form.locale}
                    onChange={set('locale')}
                  >
                    {LOCALES.map((l) => (
                      <option key={l.value} value={l.value}>
                        {l.label}
                      </option>
                    ))}
                  </select>
                </Field>
                <Field label="Timezone" error={fieldErrors.timezone}>
                  <select
                    className={selectClass}
                    value={form.timezone}
                    onChange={set('timezone')}
                  >
                    {TIMEZONES.map((tz) => (
                      <option key={tz} value={tz}>
                        {tz.replace(/_/g, ' ')}
                      </option>
                    ))}
                  </select>
                </Field>
              </div>
            </div>
          </div>

          <div className="flex items-start gap-2 rounded-lg border border-emerald-400/10 bg-emerald-400/5 px-3 py-2.5">
            <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400" />
            <p className="text-xs leading-relaxed text-slate-400">
              Accounts are <span className="text-emerald-300 font-medium">private by default</span>. Sharing with the household is an explicit, audited action.
            </p>
          </div>

          <button
            type="submit"
            disabled={setup.isPending}
            className="w-full rounded-lg bg-emerald-500 py-2.5 text-sm font-semibold text-white hover:bg-emerald-400 disabled:opacity-50 disabled:cursor-not-allowed transition"
          >
            {setup.isPending ? 'Creating…' : 'Create my household'}
          </button>
        </form>
      </div>
    </div>
  )
}
