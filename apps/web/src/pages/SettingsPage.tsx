import { useState } from 'react'
import {
  ApiError,
  type MemberView,
  type Role,
  type SessionView,
  useMembers,
  useMe,
  useRevokeOtherSessions,
  useRevokeSession,
  useSessions,
  useUpdateHousehold,
  useUpdateMe,
} from '../lib/api'
import {
  COUNTRIES,
  CURRENCIES,
  DEFAULT_CURRENCY,
  DEFAULT_LOCALE,
  DEFAULT_TIMEZONE,
  LOCALES,
  TIMEZONES,
} from '../lib/localeOptions'

const inputClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition disabled:opacity-50'

const selectClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition disabled:opacity-50'

function SectionCard({
  title,
  description,
  children,
}: {
  title: string
  description: string
  children: React.ReactNode
}) {
  return (
    <div className="rounded-2xl border border-slate-800 bg-slate-900/50 p-5">
      <h2 className="text-sm font-semibold text-white">{title}</h2>
      <p className="mt-0.5 text-xs text-slate-400">{description}</p>
      <div className="mt-5">{children}</div>
    </div>
  )
}

function RoleBadge({ role }: { role: Role }) {
  const styles: Record<Role, string> = {
    owner: 'bg-emerald-400/10 text-emerald-300 ring-emerald-400/20',
    admin: 'bg-sky-400/10 text-sky-300 ring-sky-400/20',
    member: 'bg-slate-700/50 text-slate-400 ring-slate-600/30',
  }
  return (
    <span
      className={`inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium ring-1 ${styles[role]}`}
    >
      {role}
    </span>
  )
}

function ProfileSection() {
  const { data: auth } = useMe()
  const updateMe = useUpdateMe()
  const [displayName, setDisplayName] = useState(auth?.user.displayName ?? '')
  const [locale, setLocale] = useState(auth?.user.locale ?? DEFAULT_LOCALE)
  const [timezone, setTimezone] = useState(auth?.user.timezone ?? DEFAULT_TIMEZONE)
  const [currency, setCurrency] = useState(auth?.user.currency ?? DEFAULT_CURRENCY)
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [saved, setSaved] = useState(false)

  if (!auth) return null

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setErrors({})
    setSaved(false)
    try {
      await updateMe.mutateAsync({ displayName, locale, timezone, currency })
      setSaved(true)
    } catch (err) {
      if (err instanceof ApiError && err.fields) setErrors(err.fields)
    }
  }

  return (
    <SectionCard
      title="Your profile"
      description="Display name and locale preferences. Email changes are not supported in v1."
    >
      <form onSubmit={handleSubmit} className="space-y-3">
        <div>
          <label className="block text-xs font-medium text-slate-300 mb-1">Display name</label>
          <input
            className={inputClass}
            value={displayName}
            onChange={(e) => { setDisplayName(e.target.value); setSaved(false) }}
            placeholder="Your name"
          />
          {errors.displayName && <p className="mt-1 text-xs text-red-400">{errors.displayName}</p>}
        </div>
        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Locale</label>
            <select
              className={selectClass}
              value={locale}
              onChange={(e) => { setLocale(e.target.value); setSaved(false) }}
            >
              {!LOCALES.some((l) => l.value === locale) && locale && (
                <option value={locale}>{locale}</option>
              )}
              {LOCALES.map((l) => (
                <option key={l.value} value={l.value}>{l.label}</option>
              ))}
            </select>
            {errors.locale && <p className="mt-1 text-xs text-red-400">{errors.locale}</p>}
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Currency</label>
            <select
              className={selectClass}
              value={currency}
              onChange={(e) => { setCurrency(e.target.value); setSaved(false) }}
            >
              {!CURRENCIES.some((c) => c.value === currency) && currency && (
                <option value={currency}>{currency}</option>
              )}
              {CURRENCIES.map((c) => (
                <option key={c.value} value={c.value}>{c.label}</option>
              ))}
            </select>
            {errors.currency && <p className="mt-1 text-xs text-red-400">{errors.currency}</p>}
          </div>
        </div>
        <div>
          <label className="block text-xs font-medium text-slate-300 mb-1">Timezone</label>
          <select
            className={selectClass}
            value={timezone}
            onChange={(e) => { setTimezone(e.target.value); setSaved(false) }}
          >
            {!(TIMEZONES as readonly string[]).includes(timezone) && timezone && (
              <option value={timezone}>{timezone}</option>
            )}
            {TIMEZONES.map((tz) => (
              <option key={tz} value={tz}>{tz === 'Asia/Jerusalem' ? 'Asia/Jerusalem (Israel)' : tz}</option>
            ))}
          </select>
          {errors.timezone && <p className="mt-1 text-xs text-red-400">{errors.timezone}</p>}
        </div>
        <div className="flex items-center gap-3 pt-1">
          <button
            type="submit"
            disabled={updateMe.isPending}
            className="rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-400 disabled:opacity-50 transition"
          >
            {updateMe.isPending ? 'Saving…' : 'Save profile'}
          </button>
          {saved && <span className="text-xs text-emerald-400">Saved ✓</span>}
        </div>
      </form>
    </SectionCard>
  )
}

function HouseholdSection() {
  const { data: auth } = useMe()
  const updateHousehold = useUpdateHousehold()
  const [name, setName] = useState(auth?.household.name ?? '')
  const [baseCurrency, setBaseCurrency] = useState(
    auth?.household.baseCurrency ?? DEFAULT_CURRENCY,
  )
  const [countryCode, setCountryCode] = useState(auth?.household.countryCode ?? 'IL')
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [saved, setSaved] = useState(false)

  if (!auth) return null

  const canEdit = auth.role === 'owner' || auth.role === 'admin'

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setErrors({})
    setSaved(false)
    try {
      await updateHousehold.mutateAsync({
        name,
        baseCurrency,
        countryCode: countryCode || undefined,
      })
      setSaved(true)
    } catch (err) {
      if (err instanceof ApiError && err.fields) setErrors(err.fields)
    }
  }

  return (
    <SectionCard
      title="Household"
      description={
        canEdit
          ? 'Name, base currency (ILS / NIS), and country for your shared workspace.'
          : 'Household settings are managed by the owner or an admin.'
      }
    >
      <form onSubmit={handleSubmit} className="space-y-3">
        <div>
          <label className="block text-xs font-medium text-slate-300 mb-1">Name</label>
          <input
            className={inputClass}
            value={name}
            onChange={(e) => { setName(e.target.value); setSaved(false) }}
            placeholder="Household name"
            disabled={!canEdit}
          />
          {errors.name && <p className="mt-1 text-xs text-red-400">{errors.name}</p>}
        </div>
        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Base currency</label>
            <select
              className={selectClass}
              value={baseCurrency}
              onChange={(e) => { setBaseCurrency(e.target.value); setSaved(false) }}
              disabled={!canEdit}
            >
              {!CURRENCIES.some((c) => c.value === baseCurrency) && baseCurrency && (
                <option value={baseCurrency}>{baseCurrency}</option>
              )}
              {CURRENCIES.map((c) => (
                <option key={c.value} value={c.value}>{c.label}</option>
              ))}
            </select>
            {errors.baseCurrency && <p className="mt-1 text-xs text-red-400">{errors.baseCurrency}</p>}
          </div>
          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Country</label>
            <select
              className={selectClass}
              value={countryCode || 'IL'}
              onChange={(e) => { setCountryCode(e.target.value); setSaved(false) }}
              disabled={!canEdit}
            >
              {!COUNTRIES.some((c) => c.value === countryCode) && countryCode && (
                <option value={countryCode}>{countryCode}</option>
              )}
              {COUNTRIES.map((c) => (
                <option key={c.value} value={c.value}>{c.label}</option>
              ))}
            </select>
            {errors.countryCode && <p className="mt-1 text-xs text-red-400">{errors.countryCode}</p>}
          </div>
        </div>
        {canEdit && (
          <div className="flex items-center gap-3 pt-1">
            <button
              type="submit"
              disabled={updateHousehold.isPending}
              className="rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-400 disabled:opacity-50 transition"
            >
              {updateHousehold.isPending ? 'Saving…' : 'Save household'}
            </button>
            {saved && <span className="text-xs text-emerald-400">Saved ✓</span>}
          </div>
        )}
      </form>
    </SectionCard>
  )
}

function MemberRow({ member, isSelf }: { member: MemberView; isSelf: boolean }) {
  const initials = member.displayName
    .split(' ')
    .map((w) => w[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()

  return (
    <div className="flex items-center justify-between gap-3 py-3 border-b border-slate-800/60 last:border-0">
      <div className="flex items-center gap-3">
        <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-slate-800 text-xs font-semibold text-slate-300 ring-1 ring-slate-700">
          {initials}
        </span>
        <div>
          <p className="text-sm font-medium text-slate-200">
            {member.displayName}
            {isSelf && <span className="ml-1.5 text-xs text-slate-500">(you)</span>}
          </p>
          {member.email && (
            <p className="text-xs text-slate-500">{member.email}</p>
          )}
        </div>
      </div>
      <div className="flex items-center gap-2 text-xs text-slate-500">
        <RoleBadge role={member.role} />
        <span className="hidden sm:block">
          Joined {new Date(member.joinedAt).toLocaleDateString()}
        </span>
      </div>
    </div>
  )
}

function MembersSection() {
  const { data: auth } = useMe()
  const { data, isPending, isError } = useMembers()

  if (!auth) return null

  return (
    <SectionCard
      title="Members"
      description="Everyone with access to this household workspace."
    >
      {isPending && <p className="text-sm text-slate-500">Loading members…</p>}
      {isError && <p className="text-sm text-red-400">Failed to load members.</p>}
      {data && (
        <div>
          {data.members.map((m) => (
            <MemberRow key={m.id} member={m} isSelf={m.id === auth.user.id} />
          ))}
        </div>
      )}
      <p className="mt-4 text-xs text-slate-600">
        Member invitations arrive in a later milestone.
      </p>
    </SectionCard>
  )
}

function formatWhen(iso: string): string {
  try {
    return new Date(iso).toLocaleString()
  } catch {
    return iso
  }
}

function SessionRow({
  session,
  onRevoke,
  pending,
}: {
  session: SessionView
  onRevoke: (id: string) => void
  pending: boolean
}) {
  return (
    <div className="flex items-start justify-between gap-3 border-b border-slate-800 py-3 last:border-0">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <p className="truncate text-sm text-slate-200">
            {session.userAgent ?? 'Unknown device'}
          </p>
          {session.current && (
            <span className="shrink-0 rounded-md bg-emerald-400/10 px-2 py-0.5 text-[10px] font-medium text-emerald-300 ring-1 ring-emerald-400/20">
              This device
            </span>
          )}
        </div>
        <p className="mt-1 text-xs text-slate-500">
          {session.ip ?? 'IP hidden'} · last seen {formatWhen(session.lastSeenAt)}
        </p>
      </div>
      <button
        type="button"
        disabled={pending}
        onClick={() => onRevoke(session.id)}
        className="shrink-0 rounded-lg border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-red-500/40 hover:text-red-300 disabled:opacity-50 transition"
      >
        {session.current ? 'Sign out' : 'Revoke'}
      </button>
    </div>
  )
}

function SessionsSection() {
  const { data, isPending, isError } = useSessions()
  const revoke = useRevokeSession()
  const revokeOthers = useRevokeOtherSessions()
  const [error, setError] = useState<string | null>(null)

  async function handleRevoke(id: string) {
    setError(null)
    try {
      await revoke.mutateAsync(id)
    } catch (err) {
      setError(err instanceof ApiError ? err.message : 'Could not revoke session.')
    }
  }

  async function handleRevokeOthers() {
    setError(null)
    try {
      await revokeOthers.mutateAsync()
    } catch (err) {
      setError(err instanceof ApiError ? err.message : 'Could not revoke other sessions.')
    }
  }

  const others = data?.filter((s) => !s.current).length ?? 0

  return (
    <SectionCard
      title="Active sessions"
      description="Devices signed in to your account. Revoking the current session signs you out."
    >
      {isPending && <p className="text-sm text-slate-500">Loading sessions…</p>}
      {isError && <p className="text-sm text-red-400">Failed to load sessions.</p>}
      {data && (
        <div>
          {data.map((session) => (
            <SessionRow
              key={session.id}
              session={session}
              onRevoke={handleRevoke}
              pending={revoke.isPending || revokeOthers.isPending}
            />
          ))}
          {data.length === 0 && (
            <p className="text-sm text-slate-500">No active sessions.</p>
          )}
        </div>
      )}
      {others > 0 && (
        <div className="mt-4">
          <button
            type="button"
            disabled={revokeOthers.isPending || revoke.isPending}
            onClick={handleRevokeOthers}
            className="rounded-lg border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-amber-500/40 hover:text-amber-200 disabled:opacity-50 transition"
          >
            {revokeOthers.isPending ? 'Revoking…' : `Revoke ${others} other session${others === 1 ? '' : 's'}`}
          </button>
        </div>
      )}
      {error && <p className="mt-3 text-xs text-red-400">{error}</p>}
    </SectionCard>
  )
}

export function SettingsPage() {
  return (
    <div>
      <div className="mb-8">
        <p className="text-xs font-medium uppercase tracking-[0.2em] text-emerald-400">
          Settings
        </p>
        <h1 className="mt-1 text-3xl font-semibold tracking-tight text-white">
          Account &amp; household
        </h1>
        <p className="mt-2 text-sm text-slate-400">
          Manage your profile, household, sessions, and members.
        </p>
      </div>

      <div className="space-y-5">
        <ProfileSection />
        <SessionsSection />
        <HouseholdSection />
        <MembersSection />
      </div>
    </div>
  )
}
