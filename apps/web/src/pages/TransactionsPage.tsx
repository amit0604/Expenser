import { useState } from 'react'
import { ArrowDownLeft, ArrowRightLeft, ArrowUpRight, ChevronLeft, ChevronRight, Plus, Trash2, X } from 'lucide-react'
import {
  type Account,
  type CreateTransactionRequest,
  type CreateTransferRequest,
  type Transaction,
  ApiError,
  useAccounts,
  useCreateTransaction,
  useCreateTransfer,
  useDeleteTransaction,
  useTransactions,
} from '../lib/api'
import { Card } from '../components/Card'
import { useMe } from '../lib/api'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function formatMinor(minor: number, currency: string): string {
  return new Intl.NumberFormat(undefined, {
    style: 'currency',
    currency,
    minimumFractionDigits: 2,
  }).format(minor / 100)
}

function todayIso(): string {
  return new Date().toISOString().slice(0, 10)
}

const inputClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink placeholder:text-muted/70 focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

const selectClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

// ---------------------------------------------------------------------------
// Transaction form modal
// ---------------------------------------------------------------------------

type FormMode = 'transaction' | 'transfer'

type TransactionFormProps = {
  accounts: Account[]
  defaultCurrency: string
  onClose: () => void
}

function TransactionForm({ accounts, defaultCurrency, onClose }: TransactionFormProps) {
  const createTx = useCreateTransaction()
  const createTransfer = useCreateTransfer()

  const [mode, setMode] = useState<FormMode>('transaction')
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? '')
  const [fromAccountId, setFromAccountId] = useState(accounts[0]?.id ?? '')
  const [toAccountId, setToAccountId] = useState(accounts[1]?.id ?? accounts[0]?.id ?? '')
  const [bookedAt, setBookedAt] = useState(todayIso())
  const [amount, setAmount] = useState('')
  const [currency, setCurrency] = useState(defaultCurrency)
  const [payee, setPayee] = useState('')
  const [notes, setNotes] = useState('')
  const [error, setError] = useState('')

  const isPending = createTx.isPending || createTransfer.isPending

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setError('')
    const amountMinor = Math.round(parseFloat(amount) * 100)
    if (isNaN(amountMinor)) {
      setError('Enter a valid amount.')
      return
    }

    try {
      if (mode === 'transaction') {
        const body: CreateTransactionRequest = {
          accountId,
          bookedAt,
          amountMinor,
          currency: currency.toUpperCase(),
          payee: payee || undefined,
          notes: notes || undefined,
        }
        await createTx.mutateAsync(body)
      } else {
        const body: CreateTransferRequest = {
          fromAccountId,
          toAccountId,
          bookedAt,
          amountMinor: Math.abs(amountMinor),
          currency: currency.toUpperCase(),
          notes: notes || undefined,
        }
        await createTransfer.mutateAsync(body)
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
      <div className="w-full max-w-md rounded-2xl border border-line bg-panel p-6 shadow-xl">
        <div className="flex items-center justify-between mb-5">
          <h2 className="text-base font-semibold text-ink">New entry</h2>
          <button onClick={onClose} className="text-muted hover:text-ink transition">
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Mode tabs */}
        <div className="flex gap-1 p-1 rounded-xl bg-canvas-deep mb-4">
          {(['transaction', 'transfer'] as FormMode[]).map((m) => (
            <button
              key={m}
              type="button"
              onClick={() => setMode(m)}
              className={[
                'flex-1 rounded-lg py-1.5 text-xs font-medium transition',
                mode === m ? 'bg-line-strong text-ink' : 'text-muted hover:text-ink',
              ].join(' ')}
            >
              {m === 'transaction' ? 'Transaction' : 'Transfer'}
            </button>
          ))}
        </div>

        {error && (
          <div className="mb-4 rounded-lg border border-danger/25 bg-danger/5 px-3 py-2 text-xs text-danger">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-3">
          {mode === 'transaction' ? (
            <div>
              <label className="block text-xs font-medium text-ink/80 mb-1">Account</label>
              <select className={selectClass} value={accountId} onChange={(e) => setAccountId(e.target.value)}>
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
            </div>
          ) : (
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs font-medium text-ink/80 mb-1">From</label>
                <select className={selectClass} value={fromAccountId} onChange={(e) => setFromAccountId(e.target.value)}>
                  {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                </select>
              </div>
              <div>
                <label className="block text-xs font-medium text-ink/80 mb-1">To</label>
                <select className={selectClass} value={toAccountId} onChange={(e) => setToAccountId(e.target.value)}>
                  {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                </select>
              </div>
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-ink/80 mb-1">Date</label>
              <input className={inputClass} type="date" value={bookedAt} onChange={(e) => setBookedAt(e.target.value)} required />
            </div>
            <div>
              <label className="block text-xs font-medium text-ink/80 mb-1">Currency</label>
              <input className={inputClass} value={currency} onChange={(e) => setCurrency(e.target.value.toUpperCase())} maxLength={3} required />
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-ink/80 mb-1">
              {mode === 'transaction' ? 'Amount (negative = expense)' : 'Amount'}
            </label>
            <input
              className={inputClass}
              type="number"
              step="0.01"
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder={mode === 'transaction' ? 'e.g. -45.00 or 1200.00' : 'e.g. 500.00'}
              required
            />
          </div>

          {mode === 'transaction' && (
            <div>
              <label className="block text-xs font-medium text-ink/80 mb-1">Payee (optional)</label>
              <input className={inputClass} value={payee} onChange={(e) => setPayee(e.target.value)} placeholder="e.g. Whole Foods" />
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-ink/80 mb-1">Notes (optional)</label>
            <input className={inputClass} value={notes} onChange={(e) => setNotes(e.target.value)} placeholder="Optional note…" />
          </div>

          <div className="flex gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="flex-1 rounded-lg border border-line py-2 text-xs font-medium text-ink/80 hover:bg-forest/5 transition"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isPending}
              className="flex-1 rounded-lg bg-forest py-2 text-xs font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 transition"
            >
              {isPending ? 'Saving…' : 'Save'}
            </button>
          </div>
        </form>
      </div>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Transaction row
// ---------------------------------------------------------------------------

function TransactionRow({
  tx,
  accountName,
  isMine,
}: {
  tx: Transaction
  accountName: string
  isMine: boolean
}) {
  const del = useDeleteTransaction(tx.id)
  const isExpense = tx.amountMinor < 0
  const isTransfer = tx.transferGroupId !== null
  const Icon = isTransfer ? ArrowRightLeft : isExpense ? ArrowUpRight : ArrowDownLeft

  return (
    <div className="flex items-center gap-3 py-3.5 border-b border-line last:border-0">
      <div className={[
        'grid h-8 w-8 shrink-0 place-items-center rounded-xl',
        isTransfer ? 'bg-sky-400/10 text-sky-400' : isExpense ? 'bg-red-400/10 text-danger' : 'bg-growth/10 text-growth',
      ].join(' ')}>
        <Icon className="h-3.5 w-3.5" />
      </div>

      <div className="flex-1 min-w-0">
        <p className="text-sm font-medium text-ink truncate">
          {tx.payee ?? (isTransfer ? 'Transfer' : '—')}
        </p>
        <p className="text-xs text-muted">
          {tx.bookedAt} · {accountName}
          {tx.notes ? ` · ${tx.notes}` : ''}
        </p>
      </div>

      <div className="text-right">
        <p className={`text-sm font-semibold tabular-nums ${isExpense ? 'text-danger' : 'text-growth'}`}>
          {tx.amountMinor >= 0 ? '+' : ''}{formatMinor(tx.amountMinor, tx.currency)}
        </p>
      </div>

      {isMine && !isTransfer && (
        <button
          onClick={() => del.mutate()}
          disabled={del.isPending}
          className="p-1.5 text-muted hover:text-danger hover:bg-forest/5 rounded-lg transition disabled:opacity-40"
          title="Delete"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      )}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

const PAGE_SIZE = 50

export function TransactionsPage() {
  const { data: auth } = useMe()
  const { data: accounts } = useAccounts()
  const [filterAccountId, setFilterAccountId] = useState<string | undefined>()
  const [offset, setOffset] = useState(0)
  const [showForm, setShowForm] = useState(false)

  const { data, isPending, isError } = useTransactions({
    accountId: filterAccountId,
    limit: PAGE_SIZE,
    offset,
  })

  const accountMap = new Map(accounts?.map((a) => [a.id, a]))
  const myAccountIds = new Set(accounts?.filter((a) => a.ownerUserId === auth?.user.id).map((a) => a.id))

  const totalPages = data ? Math.ceil(data.total / PAGE_SIZE) : 0
  const currentPage = Math.floor(offset / PAGE_SIZE) + 1

  return (
    <div>
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between mb-8">
        <div>
          <p className="text-xs font-medium uppercase tracking-[0.2em] text-growth">
            Transactions
          </p>
          <h1 className="mt-1 text-3xl font-semibold tracking-tight text-ink">
            Ledger
          </h1>
          <p className="mt-2 text-sm text-muted">
            All transactions across your accessible accounts.
          </p>
        </div>
        <button
          onClick={() => setShowForm(true)}
          disabled={!accounts || accounts.length === 0}
          className="inline-flex items-center gap-2 rounded-xl bg-forest px-4 py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 disabled:cursor-not-allowed transition"
        >
          <Plus className="h-4 w-4" />
          New entry
        </button>
      </div>

      {/* Filter bar */}
      {accounts && accounts.length > 0 && (
        <div className="flex gap-2 mb-5 flex-wrap">
          <button
            onClick={() => { setFilterAccountId(undefined); setOffset(0) }}
            className={[
              'rounded-lg px-3 py-1.5 text-xs font-medium transition',
              !filterAccountId ? 'bg-growth/15 text-growth ring-1 ring-growth/30' : 'bg-canvas-deep text-muted hover:text-ink',
            ].join(' ')}
          >
            All accounts
          </button>
          {accounts.map((a) => (
            <button
              key={a.id}
              onClick={() => { setFilterAccountId(a.id); setOffset(0) }}
              className={[
                'rounded-lg px-3 py-1.5 text-xs font-medium transition',
                filterAccountId === a.id ? 'bg-growth/15 text-growth ring-1 ring-growth/30' : 'bg-canvas-deep text-muted hover:text-ink',
              ].join(' ')}
            >
              {a.name}
            </button>
          ))}
        </div>
      )}

      <Card>
        {isPending && <p className="py-4 text-sm text-muted">Loading…</p>}
        {isError && <p className="py-4 text-sm text-danger">Failed to load transactions.</p>}

        {data && data.items.length === 0 && (
          <div className="py-10 text-center">
            <p className="text-sm font-medium text-ink/80">No transactions yet</p>
            <p className="mt-1 text-xs text-muted">
              {accounts && accounts.length === 0
                ? 'Create an account first, then add transactions.'
                : 'Press "New entry" to record your first transaction.'}
            </p>
          </div>
        )}

        {data && data.items.map((tx) => (
          <TransactionRow
            key={tx.id}
            tx={tx}
            accountName={accountMap.get(tx.accountId)?.name ?? tx.accountId.slice(0, 8)}
            isMine={myAccountIds.has(tx.accountId)}
          />
        ))}

        {/* Pagination */}
        {data && totalPages > 1 && (
          <div className="flex items-center justify-between pt-4 mt-2 border-t border-line">
            <span className="text-xs text-muted">
              Page {currentPage} of {totalPages} · {data.total} total
            </span>
            <div className="flex gap-1">
              <button
                onClick={() => setOffset((o) => Math.max(0, o - PAGE_SIZE))}
                disabled={offset === 0}
                className="p-1.5 rounded-lg text-muted hover:text-ink hover:bg-forest/5 disabled:opacity-30 transition"
              >
                <ChevronLeft className="h-4 w-4" />
              </button>
              <button
                onClick={() => setOffset((o) => o + PAGE_SIZE)}
                disabled={offset + PAGE_SIZE >= data.total}
                className="p-1.5 rounded-lg text-muted hover:text-ink hover:bg-forest/5 disabled:opacity-30 transition"
              >
                <ChevronRight className="h-4 w-4" />
              </button>
            </div>
          </div>
        )}
      </Card>

      {showForm && accounts && (
        <TransactionForm
          accounts={accounts}
          defaultCurrency={auth?.household.baseCurrency ?? 'ILS'}
          onClose={() => setShowForm(false)}
        />
      )}
    </div>
  )
}
