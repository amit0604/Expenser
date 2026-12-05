import { ShieldCheck } from 'lucide-react'
import { useState } from 'react'
import { ApiError, useSetup } from '../lib/api'

// A minimal list of common timezones for the dropdown.
const TIMEZONES = [
  'Africa/Cairo',
  'Africa/Lagos',
  'Africa/Nairobi',
  'America/Chicago',
  'America/Denver',
  'America/Los_Angeles',
  'America/New_York',
  'America/Sao_Paulo',
  'America/Toronto',
  'Asia/Bangkok',
  'Asia/Dubai',
  'Asia/Hong_Kong',
  'Asia/Jakarta',
  'Asia/Jerusalem',
  'Asia/Karachi',
  'Asia/Kolkata',
  'Asia/Seoul',
  'Asia/Shanghai',
  'Asia/Singapore',
  'Asia/Tokyo',
  'Australia/Melbourne',
  'Australia/Sydney',
  'Europe/Amsterdam',
  'Europe/Berlin',
  'Europe/Istanbul',
  'Europe/London',
  'Europe/Madrid',
  'Europe/Moscow',
  'Europe/Paris',
  'Europe/Rome',
  'Pacific/Auckland',
  'Pacific/Honolulu',
  'UTC',
]

const LOCALES = [
  { value: 'he-IL', label: 'Hebrew (Israel)' },
  { value: 'en-IL', label: 'English (Israel)' },
  { value: 'en-US', label: 'English (US)' },
  { value: 'en-GB', label: 'English (UK)' },
  { value: 'en-AU', label: 'English (AU)' },
  { value: 'de-DE', label: 'German (Germany)' },
  { value: 'fr-FR', label: 'French (France)' },
  { value: 'es-ES', label: 'Spanish (Spain)' },
  { value: 'pt-BR', label: 'Portuguese (Brazil)' },
  { value: 'ja-JP', label: 'Japanese (Japan)' },
  { value: 'zh-CN', label: 'Chinese (Simplified)' },
  { value: 'ko-KR', label: 'Korean (Korea)' },
  { value: 'ar-SA', label: 'Arabic (Saudi Arabia)' },
  { value: 'hi-IN', label: 'Hindi (India)' },
  { value: 'ru-RU', label: 'Russian (Russia)' },
  { value: 'tr-TR', label: 'Turkish (Turkey)' },
  { value: 'nl-NL', label: 'Dutch (Netherlands)' },
  { value: 'pl-PL', label: 'Polish (Poland)' },
  { value: 'sv-SE', label: 'Swedish (Sweden)' },
]

const CURRENCIES = [
  { value: 'ILS', label: 'ILS — New Israeli Shekel (NIS ₪)' },
  { value: 'USD', label: 'USD — US Dollar' },
  { value: 'EUR', label: 'EUR — Euro' },
  { value: 'GBP', label: 'GBP — British Pound' },
  { value: 'AUD', label: 'AUD — Australian Dollar' },
  { value: 'CAD', label: 'CAD — Canadian Dollar' },
  { value: 'CHF', label: 'CHF — Swiss Franc' },
  { value: 'JPY', label: 'JPY — Japanese Yen' },
  { value: 'CNY', label: 'CNY — Chinese Yuan' },
  { value: 'INR', label: 'INR — Indian Rupee' },
  { value: 'BRL', label: 'BRL — Brazilian Real' },
  { value: 'MXN', label: 'MXN — Mexican Peso' },
  { value: 'SGD', label: 'SGD — Singapore Dollar' },
  { value: 'HKD', label: 'HKD — Hong Kong Dollar' },
  { value: 'SEK', label: 'SEK — Swedish Krona' },
  { value: 'NOK', label: 'NOK — Norwegian Krone' },
  { value: 'DKK', label: 'DKK — Danish Krone' },
  { value: 'NZD', label: 'NZD — New Zealand Dollar' },
  { value: 'ZAR', label: 'ZAR — South African Rand' },
  { value: 'TRY', label: 'TRY — Turkish Lira' },
  { value: 'RUB', label: 'RUB — Russian Ruble' },
  { value: 'KRW', label: 'KRW — South Korean Won' },
  { value: 'AED', label: 'AED — UAE Dirham' },
  { value: 'SAR', label: 'SAR — Saudi Riyal' },
  { value: 'PLN', label: 'PLN — Polish Złoty' },
]

const COUNTRIES = [
  { value: 'AU', label: 'Australia' },
  { value: 'AT', label: 'Austria' },
  { value: 'BE', label: 'Belgium' },
  { value: 'BR', label: 'Brazil' },
  { value: 'CA', label: 'Canada' },
  { value: 'CN', label: 'China' },
  { value: 'DK', label: 'Denmark' },
  { value: 'EG', label: 'Egypt' },
  { value: 'FI', label: 'Finland' },
  { value: 'FR', label: 'France' },
  { value: 'DE', label: 'Germany' },
  { value: 'HK', label: 'Hong Kong' },
  { value: 'IN', label: 'India' },
  { value: 'ID', label: 'Indonesia' },
  { value: 'IE', label: 'Ireland' },
  { value: 'IL', label: 'Israel' },
  { value: 'IT', label: 'Italy' },
  { value: 'JP', label: 'Japan' },
  { value: 'KE', label: 'Kenya' },
  { value: 'MX', label: 'Mexico' },
  { value: 'NL', label: 'Netherlands' },
  { value: 'NZ', label: 'New Zealand' },
  { value: 'NG', label: 'Nigeria' },
  { value: 'NO', label: 'Norway' },
  { value: 'PK', label: 'Pakistan' },
  { value: 'PL', label: 'Poland' },
  { value: 'PT', label: 'Portugal' },
  { value: 'RU', label: 'Russia' },
  { value: 'SA', label: 'Saudi Arabia' },
  { value: 'SG', label: 'Singapore' },
  { value: 'ZA', label: 'South Africa' },
  { value: 'KR', label: 'South Korea' },
  { value: 'ES', label: 'Spain' },
  { value: 'SE', label: 'Sweden' },
  { value: 'CH', label: 'Switzerland' },
  { value: 'TH', label: 'Thailand' },
  { value: 'TR', label: 'Turkey' },
  { value: 'AE', label: 'UAE' },
  { value: 'GB', label: 'United Kingdom' },
  { value: 'US', label: 'United States' },
]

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

  const [form, setForm] = useState(() => {
    const detected = Intl.DateTimeFormat().resolvedOptions().timeZone || 'Asia/Jerusalem'
    const timezone = TIMEZONES.includes(detected) ? detected : 'Asia/Jerusalem'
    return {
      displayName: '',
      email: '',
      password: '',
      householdName: '',
      countryCode: 'IL',
      baseCurrency: 'ILS',
      locale: 'he-IL',
      timezone,
    }
  })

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
