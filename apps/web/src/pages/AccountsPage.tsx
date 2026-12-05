import { useState } from 'react'
import { Archive, ChevronRight, Eye, EyeOff, Plus, X } from 'lucide-react'
import {
  type Account,
  type AccountType,
  type AccountVisibility,
  type CreateAccountRequest,
  ApiError,
  useAccounts,
  useArchiveAccount,
  useCreateAccount,
  useUpdateAccount,
} from '../lib/api'
import { Card } from '../components/Card'
import { useMe } from '../lib/api'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const ACCOUNT_TYPE_LABELS: Record<AccountType, string> = {
  checking: 'Checking',
  savings: 'Savings',
  credit_card: 'Credit card',
  cash: 'Cash',
  loan: 'Loan',
  investment: 'Investment',
  other: 'Other',
}

function formatMinor(minor: number, currency: string): string {
  return new Intl.NumberFormat(undefined, {
    style: 'currency',
    currency,
    minimumFractionDigits: 2,
  }).format(minor / 100)
}

// ---------------------------------------------------------------------------
// Account form modal
// ---------------------------------------------------------------------------

const inputClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder-slate-500 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition'

const selectClass =
  'w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/60 focus:border-emerald-500/60 transition'

type AccountFormProps = {
  defaultCurrency: string
  onClose: () => void
  editing?: Account
}

function AccountForm({ defaultCurrency, onClose, editing }: AccountFormProps) {
  const create = useCreateAccount()
  const update = useUpdateAccount(editing?.id ?? '')

  const [name, setName] = useState(editing?.name ?? '')
  const [accountType, setAccountType] = useState<AccountType>(editing?.type ?? 'checking')
  const [currency, setCurrency] = useState(editing?.currency ?? defaultCurrency)
  const [openingBalance, setOpeningBalance] = useState(
    editing ? String(editing.openingBalanceMinor / 100) : '0',
  )
  const [visibility, setVisibility] = useState<AccountVisibility>(editing?.visibility ?? 'private')
  const [institution, setInstitution] = useState(editing?.institution ?? '')
  const [last4, setLast4] = useState(editing?.last4 ?? '')
  const [error, setError] = useState('')

  const isPending = create.isPending || update.isPending

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setError('')
    const openingMinor = Math.round(parseFloat(openingBalance || '0') * 100)

    try {
      if (editing) {
        await update.mutateAsync({ name, visibility, institution: institution || undefined })
      } else {
        const body: CreateAccountRequest = {
          name,
          type: accountType,
          currency: currency.toUpperCase(),
          openingBalanceMinor: openingMinor,
          visibility,
          institution: institution || undefined,
          last4: last4 || undefined,
        }
        await create.mutateAsync(body)
      }
      onClose()
    } catch (err) {
      if (err instanceof ApiError) setError(err.message)
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4"
      onClick={(e) => e.target === e.currentTarget && onClose()}
    >
      <div className="w-full max-w-md rounded-2xl border border-slate-700 bg-slate-900 p-6 shadow-2xl">
        <div className="flex items-center justify-between mb-5">
          <h2 className="text-base font-semibold text-white">
            {editing ? 'Edit account' : 'New account'}
          </h2>
          <button onClick={onClose} className="text-slate-500 hover:text-slate-200 transition">
            <X className="h-4 w-4" />
          </button>
        </div>

        {error && (
          <div className="mb-4 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-3">
          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Name</label>
            <input className={inputClass} value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Main checking" required />
          </div>

          {!editing && (
            <>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-medium text-slate-300 mb-1">Type</label>
                  <select className={selectClass} value={accountType} onChange={(e) => setAccountType(e.target.value as AccountType)}>
                    {Object.entries(ACCOUNT_TYPE_LABELS).map(([v, l]) => (
                      <option key={v} value={v}>{l}</option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-medium text-slate-300 mb-1">Currency</label>
                  <input className={inputClass} value={currency} onChange={(e) => setCurrency(e.target.value.toUpperCase())} maxLength={3} placeholder="e.g. USD" required />
                </div>
              </div>
              <div>
                <label className="block text-xs font-medium text-slate-300 mb-1">Opening balance</label>
                <input className={inputClass} type="number" step="0.01" value={openingBalance} onChange={(e) => setOpeningBalance(e.target.value)} />
              </div>
            </>
          )}

          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Visibility</label>
            <select className={selectClass} value={visibility} onChange={(e) => setVisibility(e.target.value as AccountVisibility)}>
              <option value="private">Private (only you)</option>
              <option value="household">Household (all members)</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-300 mb-1">Institution (optional)</label>
            <input className={inputClass} value={institution} onChange={(e) => setInstitution(e.target.value)} placeholder="e.g. Chase Bank" />
          </div>

          {!editing && (
            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1">Last 4 digits (optional)</label>
              <input className={inputClass} value={last4} onChange={(e) => setLast4(e.target.value)} maxLength={4} placeholder="e.g. 4242" />
            </div>
          )}

          <div className="flex gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="flex-1 rounded-lg border border-slate-700 py-2 text-xs font-medium text-slate-300 hover:bg-slate-800 transition"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isPending}
              className="flex-1 rounded-lg bg-emerald-500 py-2 text-xs font-semibold text-white hover:bg-emerald-400 disabled:opacity-50 transition"
            >
              {isPending ? 'Saving…' : editing ? 'Save changes' : 'Create account'}
            </button>
          </div>
        </form>
      </div>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Account row
// ---------------------------------------------------------------------------

function AccountRow({
  account,
  isMine,
  onEdit,
}: {
  account: Account
  isMine: boolean
  onEdit: (a: Account) => void
}) {
  const archive = useArchiveAccount(account.id)
  const isNegative = account.balanceMinor < 0

  return (
    <div className="flex items-center gap-4 py-3.5 border-b border-slate-800/60 last:border-0">
      {/* Type + name */}
      <div className="flex-1 min-w-0">
        <div className="flex items-center gap-2">
          <span className="text-sm font-medium text-slate-200 truncate">{account.name}</span>
          {account.visibility === 'private' ? (
            <span title="Private"><EyeOff className="h-3 w-3 shrink-0 text-slate-600" /></span>
          ) : (
            <span title="Household"><Eye className="h-3 w-3 shrink-0 text-slate-500" /></span>
          )}
        </div>
        <p className="mt-0.5 text-xs text-slate-500">
          {ACCOUNT_TYPE_LABELS[account.type]}
          {account.institution ? ` · ${account.institution}` : ''}
          {account.last4 ? ` ···· ${account.last4}` : ''}
        </p>
      </div>

      {/* Balance */}
      <div className="text-right">
        <p className={`text-sm font-semibold tabular-nums ${isNegative ? 'text-red-400' : 'text-emerald-300'}`}>
          {formatMinor(account.balanceMinor, account.currency)}
        </p>
        <p className="text-[11px] text-slate-600">{account.currency}</p>
      </div>

      {/* Actions */}
      {isMine && (
        <div className="flex items-center gap-1">
          <button
            onClick={() => onEdit(account)}
            className="p-1.5 text-slate-500 hover:text-slate-200 hover:bg-slate-800 rounded-lg transition"
            title="Edit"
          >
            <ChevronRight className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => archive.mutate()}
            disabled={archive.isPending}
            className="p-1.5 text-slate-600 hover:text-red-400 hover:bg-slate-800 rounded-lg transition disabled:opacity-40"
            title="Archive"
          >
            <Archive className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

export function AccountsPage() {
  const { data: auth } = useMe()
  const { data: accounts, isPending, isError } = useAccounts()
  const [showForm, setShowForm] = useState(false)
  const [editing, setEditing] = useState<Account | undefined>()

  const myAccounts = accounts?.filter((a) => a.ownerUserId === auth?.user.id) ?? []
  const sharedAccounts = accounts?.filter((a) => a.ownerUserId !== auth?.user.id) ?? []

  const totalBalanceMinor = accounts?.reduce((sum, a) => sum + a.balanceMinor, 0) ?? 0

  return (
    <div>
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between mb-8">
        <div>
          <p className="text-xs font-medium uppercase tracking-[0.2em] text-emerald-400">
            Accounts
          </p>
          <h1 className="mt-1 text-3xl font-semibold tracking-tight text-white">
            Your finances
          </h1>
          <p className="mt-2 text-sm text-slate-400">
            All accounts you can access, with live balances.
          </p>
        </div>
        <button
          onClick={() => { setEditing(undefined); setShowForm(true) }}
          className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-white hover:bg-emerald-400 transition"
        >
          <Plus className="h-4 w-4" />
          New account
        </button>
      </div>

      {/* Net balance banner */}
      {accounts && accounts.length > 0 && (
        <Card className="mb-6 border-emerald-400/10 bg-emerald-400/[0.03]">
          <div className="flex items-center justify-between">
            <p className="text-xs font-medium text-slate-400">Net balance across all accounts</p>
            <p className={`text-2xl font-semibold tabular-nums ${totalBalanceMinor < 0 ? 'text-red-400' : 'text-emerald-300'}`}>
              {auth && formatMinor(totalBalanceMinor, auth.household.baseCurrency)}
            </p>
          </div>
        </Card>
      )}

      {isPending && (
        <p className="text-sm text-slate-500">Loading accounts…</p>
      )}
      {isError && (
        <p className="text-sm text-red-400">Failed to load accounts.</p>
      )}

      {accounts && accounts.length === 0 && (
        <Card className="text-center py-12">
          <p className="text-sm font-medium text-slate-300">No accounts yet</p>
          <p className="mt-1 text-xs text-slate-500">
            Create your first account to start tracking your finances.
          </p>
        </Card>
      )}

      {myAccounts.length > 0 && (
        <Card className="mb-4">
          <h2 className="text-xs font-semibold uppercase tracking-widest text-slate-500 mb-1">My accounts</h2>
          {myAccounts.map((a) => (
            <AccountRow
              key={a.id}
              account={a}
              isMine
              onEdit={(acc) => { setEditing(acc); setShowForm(true) }}
            />
          ))}
        </Card>
      )}

      {sharedAccounts.length > 0 && (
        <Card>
          <h2 className="text-xs font-semibold uppercase tracking-widest text-slate-500 mb-1">Shared with me</h2>
          {sharedAccounts.map((a) => (
            <AccountRow
              key={a.id}
              account={a}
              isMine={false}
              onEdit={() => {}}
            />
          ))}
        </Card>
      )}

      {showForm && (
        <AccountForm
          defaultCurrency={auth?.household.baseCurrency ?? 'USD'}
          editing={editing}
          onClose={() => { setShowForm(false); setEditing(undefined) }}
        />
      )}
    </div>
  )
}
