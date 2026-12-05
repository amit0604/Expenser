import { useState } from 'react'
import {
  useBudgets,
  useDeleteBudget,
  useMe,
  useUpsertBudget,
  type Budget,
  type UpsertBudgetRequest,
} from '../lib/api'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function fmt(minor: number, currency: string) {
  return (minor / 100).toLocaleString(undefined, {
    style: 'currency',
    currency,
    minimumFractionDigits: 2,
  })
}

function currentMonthStr() {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-01`
}

function monthLabel(isoDate: string) {
  const [y, m] = isoDate.split('-')
  return new Date(Number(y), Number(m) - 1, 1).toLocaleString(undefined, {
    year: 'numeric',
    month: 'long',
  })
}

// ---------------------------------------------------------------------------
// Progress bar
// ---------------------------------------------------------------------------

function ProgressBar({ pct, over }: { pct: number; over: boolean }) {
  const clamped = Math.min(pct, 100)
  return (
    <div style={{ background: '#d5ddd6', borderRadius: 4, height: 8, overflow: 'hidden' }}>
      <div
        style={{
          width: `${clamped}%`,
          height: '100%',
          background: over ? '#c45b45' : pct > 80 ? '#c4842d' : '#1a2f24',
          transition: 'width 0.3s',
        }}
      />
    </div>
  )
}

// ---------------------------------------------------------------------------
// Upsert modal
// ---------------------------------------------------------------------------

type ModalProps = {
  defaultPeriod: string
  onClose: () => void
  editing?: Budget
}

function UpsertModal({ defaultPeriod, onClose, editing }: ModalProps) {
  const [categoryId, setCategoryId] = useState(editing?.categoryId ?? '')
  const [period, setPeriod] = useState(editing?.periodMonth?.slice(0, 7) ?? defaultPeriod.slice(0, 7))
  const [limitMajor, setLimitMajor] = useState(editing ? String(editing.limitMinor / 100) : '')
  const [personal, setPersonal] = useState(editing?.ownerUserId != null)
  const [err, setErr] = useState<string | null>(null)

  const upsert = useUpsertBudget()

  function submit(e: React.FormEvent) {
    e.preventDefault()
    const limit = Math.round(parseFloat(limitMajor) * 100)
    if (!categoryId.trim()) { setErr('Category ID is required.'); return }
    if (isNaN(limit) || limit <= 0) { setErr('Enter a positive limit amount.'); return }

    const body: UpsertBudgetRequest = {
      categoryId: categoryId.trim(),
      periodMonth: `${period}-01`,
      limitMinor: limit,
      personal,
    }
    upsert.mutate(body, { onSuccess: onClose, onError: (e: unknown) => setErr(String(e)) })
  }

  return (
    <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.3)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 50 }}>
      <form onSubmit={submit} style={{ background: '#fff', borderRadius: 8, padding: 24, minWidth: 360, display: 'flex', flexDirection: 'column', gap: 14 }}>
        <h2 style={{ margin: 0, fontSize: 18 }}>{editing ? 'Edit budget' : 'Add budget'}</h2>
        {err && <p style={{ color: '#c45b45', margin: 0 }}>{err}</p>}
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Category ID
          <input value={categoryId} onChange={e => setCategoryId(e.target.value)} required style={{ padding: '6px 8px', border: '1px solid #d5ddd6', borderRadius: 4 }} />
        </label>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Month (YYYY-MM)
          <input type="month" value={period} onChange={e => setPeriod(e.target.value)} required style={{ padding: '6px 8px', border: '1px solid #d5ddd6', borderRadius: 4 }} />
        </label>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Limit
          <input type="number" step="0.01" min="0.01" value={limitMajor} onChange={e => setLimitMajor(e.target.value)} required style={{ padding: '6px 8px', border: '1px solid #d5ddd6', borderRadius: 4 }} />
        </label>
        <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 14, cursor: 'pointer' }}>
          <input type="checkbox" checked={personal} onChange={e => setPersonal(e.target.checked)} />
          Personal (not shared with household)
        </label>
        <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
          <button type="button" onClick={onClose} style={{ padding: '6px 14px', border: '1px solid #d5ddd6', borderRadius: 4, background: '#fff', cursor: 'pointer' }}>Cancel</button>
          <button type="submit" disabled={upsert.isPending} style={{ padding: '6px 14px', background: '#1a2f24', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer' }}>
            {upsert.isPending ? 'Saving…' : 'Save'}
          </button>
        </div>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Row
// ---------------------------------------------------------------------------

function BudgetRow({ b, currency, onEdit }: { b: Budget; currency: string; onEdit: (b: Budget) => void }) {
  const del = useDeleteBudget(b.id)
  const over = b.spentPct > 100
  return (
    <div style={{ display: 'grid', gridTemplateColumns: '1fr auto', gap: 8, padding: '14px 0', borderBottom: '1px solid #d5ddd6' }}>
      <div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
          <span style={{ fontWeight: 600 }}>{b.categoryName ?? b.categoryId}</span>
          <span style={{ fontSize: 12, color: '#5c7366' }}>{monthLabel(b.periodMonth)}</span>
          {b.ownerUserId && <span style={{ fontSize: 11, background: '#f7f3eb', border: '1px solid #d5ddd6', borderRadius: 10, padding: '1px 7px', color: '#5c7366' }}>personal</span>}
          {over && <span style={{ fontSize: 11, background: '#fef2f2', border: '1px solid #fca5a5', borderRadius: 10, padding: '1px 7px', color: '#c45b45' }}>over budget</span>}
        </div>
        <ProgressBar pct={b.spentPct} over={over} />
        <div style={{ marginTop: 5, fontSize: 13, color: '#5c7366', display: 'flex', gap: 16 }}>
          <span>Spent: {fmt(b.spentMinor, currency)}</span>
          <span>Limit: {fmt(b.limitMinor, currency)}</span>
          <span style={{ color: over ? '#c45b45' : '#14241c' }}>Remaining: {fmt(b.remainingMinor, currency)}</span>
        </div>
      </div>
      <div style={{ display: 'flex', gap: 8, alignSelf: 'flex-start' }}>
        <button onClick={() => onEdit(b)} style={{ padding: '4px 10px', border: '1px solid #d5ddd6', borderRadius: 4, background: '#fff', cursor: 'pointer', fontSize: 13 }}>Edit</button>
        <button onClick={() => del.mutate()} disabled={del.isPending} style={{ padding: '4px 10px', border: '1px solid #fca5a5', borderRadius: 4, background: '#fff', color: '#c45b45', cursor: 'pointer', fontSize: 13 }}>Delete</button>
      </div>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

export function BudgetsPage() {
  const [period, setPeriod] = useState(currentMonthStr().slice(0, 7))
  const { data: budgets, isLoading, error } = useBudgets(`${period}-01`)
  const [modal, setModal] = useState<'add' | Budget | null>(null)

  const { data: auth } = useMe()
  const currency = auth?.household.baseCurrency ?? 'ILS'

  return (
    <div style={{ padding: '24px 32px', maxWidth: 820 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 24 }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 24, fontWeight: 700 }}>Budgets</h1>
          <p style={{ margin: '4px 0 0', color: '#5c7366', fontSize: 14 }}>Monthly category spending limits</p>
        </div>
        <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
          <input
            type="month"
            value={period}
            onChange={e => setPeriod(e.target.value)}
            style={{ padding: '6px 8px', border: '1px solid #d5ddd6', borderRadius: 4, fontSize: 14 }}
          />
          <button
            onClick={() => setModal('add')}
            style={{ padding: '7px 16px', background: '#1a2f24', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer', fontSize: 14 }}
          >
            + Add budget
          </button>
        </div>
      </div>

      {isLoading && <p style={{ color: '#5c7366' }}>Loading…</p>}
      {error && <p style={{ color: '#c45b45' }}>Failed to load budgets.</p>}

      {budgets && budgets.length === 0 && (
        <div style={{ padding: 40, textAlign: 'center', color: '#5c7366', border: '1px dashed #d5ddd6', borderRadius: 8 }}>
          No budgets for {monthLabel(`${period}-01`)}. Add one to start tracking.
        </div>
      )}

      {budgets && budgets.map(b => (
        <BudgetRow key={b.id} b={b} currency={currency} onEdit={b => setModal(b)} />
      ))}

      {modal === 'add' && (
        <UpsertModal defaultPeriod={`${period}-01`} onClose={() => setModal(null)} />
      )}
      {modal && modal !== 'add' && (
        <UpsertModal defaultPeriod={`${period}-01`} editing={modal} onClose={() => setModal(null)} />
      )}
    </div>
  )
}
