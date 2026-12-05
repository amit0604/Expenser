import { useState } from 'react'
import {
  useCreateGoal,
  useDeleteGoal,
  useGoals,
  useMe,
  useUpdateGoal,
  type CreateGoalRequest,
  type Goal,
  type GoalStatus,
  type UpdateGoalRequest,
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

const STATUS_LABELS: Record<GoalStatus, string> = {
  active: 'Active',
  paused: 'Paused',
  achieved: 'Achieved',
  cancelled: 'Cancelled',
}

const STATUS_COLORS: Record<GoalStatus, { bg: string; border: string; text: string }> = {
  active: { bg: '#eff6ff', border: '#93c5fd', text: '#1d4ed8' },
  paused: { bg: '#fffbeb', border: '#fcd34d', text: '#92400e' },
  achieved: { bg: '#f0fdf4', border: '#86efac', text: '#166534' },
  cancelled: { bg: '#f9fafb', border: '#d1d5db', text: '#6b7280' },
}

// ---------------------------------------------------------------------------
// Progress ring (SVG)
// ---------------------------------------------------------------------------

function ProgressRing({ pct }: { pct: number }) {
  const r = 22
  const circ = 2 * Math.PI * r
  const dash = (Math.min(pct, 100) / 100) * circ
  const color = pct >= 100 ? '#22c55e' : pct >= 60 ? '#3b82d4' : '#f59e0b'
  return (
    <svg width={56} height={56} style={{ flexShrink: 0 }}>
      <circle cx={28} cy={28} r={r} fill="none" stroke="#e5e7eb" strokeWidth={5} />
      <circle
        cx={28} cy={28} r={r}
        fill="none"
        stroke={color}
        strokeWidth={5}
        strokeDasharray={`${dash} ${circ}`}
        strokeLinecap="round"
        transform="rotate(-90 28 28)"
      />
      <text x={28} y={33} textAnchor="middle" fontSize={11} fill="#1f2328" fontWeight={600}>
        {Math.round(pct)}%
      </text>
    </svg>
  )
}

// ---------------------------------------------------------------------------
// Create / edit modal
// ---------------------------------------------------------------------------

type ModalMode = { mode: 'create' } | { mode: 'edit'; goal: Goal }

function GoalModal({ m, onClose }: { m: ModalMode; onClose: () => void }) {
  const existing = m.mode === 'edit' ? m.goal : null
  const [name, setName] = useState(existing?.name ?? '')
  const [targetMajor, setTargetMajor] = useState(existing ? String(existing.targetMinor / 100) : '')
  const [targetDate, setTargetDate] = useState(existing?.targetDate?.slice(0, 10) ?? '')
  const [personal, setPersonal] = useState(existing?.ownerUserId != null)
  const [status, setStatus] = useState<GoalStatus>(existing?.status ?? 'active')
  const [err, setErr] = useState<string | null>(null)

  const create = useCreateGoal()
  const update = useUpdateGoal(existing?.id ?? '')

  function submit(e: React.FormEvent) {
    e.preventDefault()
    const target = Math.round(parseFloat(targetMajor) * 100)
    if (!name.trim()) { setErr('Name is required.'); return }
    if (isNaN(target) || target <= 0) { setErr('Enter a positive target amount.'); return }

    if (m.mode === 'create') {
      const body: CreateGoalRequest = {
        name: name.trim(),
        targetMinor: target,
        targetDate: targetDate || null,
        personal,
      }
      create.mutate(body, { onSuccess: onClose, onError: (e: unknown) => setErr(String(e)) })
    } else {
      const body: UpdateGoalRequest = {
        name: name.trim(),
        targetMinor: target,
        targetDate: targetDate || null,
        status,
      }
      update.mutate(body, { onSuccess: onClose, onError: (e: unknown) => setErr(String(e)) })
    }
  }

  const isPending = create.isPending || update.isPending

  return (
    <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.3)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 50 }}>
      <form onSubmit={submit} style={{ background: '#fff', borderRadius: 8, padding: 24, minWidth: 380, display: 'flex', flexDirection: 'column', gap: 14 }}>
        <h2 style={{ margin: 0, fontSize: 18 }}>{m.mode === 'create' ? 'New goal' : 'Edit goal'}</h2>
        {err && <p style={{ color: '#ef4444', margin: 0 }}>{err}</p>}
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Name
          <input value={name} onChange={e => setName(e.target.value)} required maxLength={100} style={{ padding: '6px 8px', border: '1px solid #e5e7eb', borderRadius: 4 }} />
        </label>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Target amount
          <input type="number" step="0.01" min="0.01" value={targetMajor} onChange={e => setTargetMajor(e.target.value)} required style={{ padding: '6px 8px', border: '1px solid #e5e7eb', borderRadius: 4 }} />
        </label>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Target date (optional)
          <input type="date" value={targetDate} onChange={e => setTargetDate(e.target.value)} style={{ padding: '6px 8px', border: '1px solid #e5e7eb', borderRadius: 4 }} />
        </label>
        {m.mode === 'edit' && (
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
            Status
            <select value={status} onChange={e => setStatus(e.target.value as GoalStatus)} style={{ padding: '6px 8px', border: '1px solid #e5e7eb', borderRadius: 4 }}>
              {(Object.keys(STATUS_LABELS) as GoalStatus[]).map(s => (
                <option key={s} value={s}>{STATUS_LABELS[s]}</option>
              ))}
            </select>
          </label>
        )}
        {m.mode === 'create' && (
          <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 14, cursor: 'pointer' }}>
            <input type="checkbox" checked={personal} onChange={e => setPersonal(e.target.checked)} />
            Personal goal
          </label>
        )}
        <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
          <button type="button" onClick={onClose} style={{ padding: '6px 14px', border: '1px solid #e5e7eb', borderRadius: 4, background: '#fff', cursor: 'pointer' }}>Cancel</button>
          <button type="submit" disabled={isPending} style={{ padding: '6px 14px', background: '#3b82d4', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer' }}>
            {isPending ? 'Saving…' : 'Save'}
          </button>
        </div>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Goal card
// ---------------------------------------------------------------------------

function GoalCard({ g, currency, onEdit }: { g: Goal; currency: string; onEdit: () => void }) {
  const del = useDeleteGoal(g.id)
  const sc = STATUS_COLORS[g.status]

  return (
    <div style={{ background: '#fff', border: '1px solid #e5e7eb', borderRadius: 8, padding: 20, display: 'flex', gap: 16, alignItems: 'flex-start' }}>
      <ProgressRing pct={g.progressPct} />
      <div style={{ flex: 1 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6, flexWrap: 'wrap' }}>
          <span style={{ fontWeight: 600, fontSize: 16 }}>{g.name}</span>
          <span style={{ fontSize: 11, background: sc.bg, border: `1px solid ${sc.border}`, borderRadius: 10, padding: '1px 8px', color: sc.text }}>
            {STATUS_LABELS[g.status]}
          </span>
          {g.ownerUserId && (
            <span style={{ fontSize: 11, background: '#f7f8fa', border: '1px solid #e5e7eb', borderRadius: 10, padding: '1px 7px', color: '#57606a' }}>personal</span>
          )}
        </div>
        <div style={{ fontSize: 14, color: '#57606a', marginBottom: 8 }}>
          <span>{fmt(g.currentMinor, currency)}</span>
          <span style={{ margin: '0 6px' }}>of</span>
          <span style={{ fontWeight: 600, color: '#1f2328' }}>{fmt(g.targetMinor, currency)}</span>
        </div>
        <div style={{ background: '#e5e7eb', borderRadius: 4, height: 6, overflow: 'hidden', marginBottom: 8 }}>
          <div style={{ width: `${Math.min(g.progressPct, 100)}%`, height: '100%', background: g.progressPct >= 100 ? '#22c55e' : '#3b82d4', transition: 'width 0.3s' }} />
        </div>
        <div style={{ display: 'flex', gap: 16, fontSize: 13, color: '#57606a', flexWrap: 'wrap' }}>
          {g.targetDate && <span>Target: {new Date(g.targetDate).toLocaleDateString()}</span>}
          {g.monthsRemaining != null && <span>{g.monthsRemaining} months left</span>}
          {g.suggestedMonthlyMinor != null && (
            <span style={{ color: '#1f2328' }}>Save {fmt(g.suggestedMonthlyMinor, currency)}/mo</span>
          )}
        </div>
      </div>
      <div style={{ display: 'flex', gap: 8, alignSelf: 'flex-start' }}>
        <button onClick={onEdit} style={{ padding: '4px 10px', border: '1px solid #e5e7eb', borderRadius: 4, background: '#fff', cursor: 'pointer', fontSize: 13 }}>Edit</button>
        <button onClick={() => del.mutate()} disabled={del.isPending} style={{ padding: '4px 10px', border: '1px solid #fca5a5', borderRadius: 4, background: '#fff', color: '#ef4444', cursor: 'pointer', fontSize: 13 }}>Delete</button>
      </div>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

export function GoalsPage() {
  const { data: auth } = useMe()
  const { data: goals, isLoading, error } = useGoals()
  const [modal, setModal] = useState<ModalMode | null>(null)

  const currency = auth?.household.baseCurrency ?? 'ILS'

  const active = goals?.filter(g => g.status === 'active') ?? []
  const other = goals?.filter(g => g.status !== 'active') ?? []

  return (
    <div style={{ padding: '24px 32px', maxWidth: 820 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 24 }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 24, fontWeight: 700 }}>Goals</h1>
          <p style={{ margin: '4px 0 0', color: '#57606a', fontSize: 14 }}>Savings targets with deadline tracking</p>
        </div>
        <button
          onClick={() => setModal({ mode: 'create' })}
          style={{ padding: '7px 16px', background: '#3b82d4', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer', fontSize: 14 }}
        >
          + New goal
        </button>
      </div>

      {isLoading && <p style={{ color: '#57606a' }}>Loading…</p>}
      {error && <p style={{ color: '#ef4444' }}>Failed to load goals.</p>}

      {goals && goals.length === 0 && (
        <div style={{ padding: 40, textAlign: 'center', color: '#57606a', border: '1px dashed #e5e7eb', borderRadius: 8 }}>
          No goals yet. Add one to start tracking your savings progress.
        </div>
      )}

      {active.length > 0 && (
        <section style={{ marginBottom: 32 }}>
          <h2 style={{ fontSize: 15, fontWeight: 600, color: '#57606a', marginBottom: 12, textTransform: 'uppercase', letterSpacing: '0.05em' }}>Active</h2>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {active.map(g => (
              <GoalCard key={g.id} g={g} currency={currency} onEdit={() => setModal({ mode: 'edit', goal: g })} />
            ))}
          </div>
        </section>
      )}

      {other.length > 0 && (
        <section>
          <h2 style={{ fontSize: 15, fontWeight: 600, color: '#57606a', marginBottom: 12, textTransform: 'uppercase', letterSpacing: '0.05em' }}>Other</h2>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {other.map(g => (
              <GoalCard key={g.id} g={g} currency={currency} onEdit={() => setModal({ mode: 'edit', goal: g })} />
            ))}
          </div>
        </section>
      )}

      {modal && <GoalModal m={modal} onClose={() => setModal(null)} />}
    </div>
  )
}
