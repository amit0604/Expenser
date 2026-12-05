import {
  Activity,
  Database,
  Sparkles,
  TrendingDown,
  TrendingUp,
  Wallet,
} from 'lucide-react'
import {
  type BalanceSnapshotView,
  type CategorySpendView,
  type MonthlyCashFlowView,
  useDashboard,
  useHealth,
  useReadiness,
  useSafeToSpend,
  useUpcomingBills,
} from '../lib/api'
import { Card } from '../components/Card'
import { StatusPill } from '../components/StatusPill'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function fmt(minor: number, currency: string): string {
  try {
    return new Intl.NumberFormat(undefined, {
      style: 'currency',
      currency,
      notation: Math.abs(minor) >= 100_000_00 ? 'compact' : 'standard',
      minimumFractionDigits: 0,
      maximumFractionDigits: 0,
    }).format(minor / 100)
  } catch {
    return `${(minor / 100).toFixed(0)} ${currency}`
  }
}

function monthLabel(iso: string): string {
  const d = new Date(iso + 'T00:00:00')
  return d.toLocaleDateString(undefined, { month: 'short', year: '2-digit' })
}

// ---------------------------------------------------------------------------
// SVG bar chart for cash flow
// ---------------------------------------------------------------------------

function CashFlowChart({ data }: { data: MonthlyCashFlowView[] }) {
  if (data.length === 0) {
    return (
      <div className="flex h-48 items-center justify-center text-xs text-muted">
        No transaction data yet.
      </div>
    )
  }

  const W = 480
  const H = 160
  const PAD_LEFT = 8
  const PAD_RIGHT = 8
  const PAD_TOP = 12
  const PAD_BOT = 24
  const chartW = W - PAD_LEFT - PAD_RIGHT
  const chartH = H - PAD_TOP - PAD_BOT

  const maxVal = Math.max(...data.flatMap((d) => [d.incomeMinor, d.expensesMinor]), 1)
  const groupW = chartW / data.length
  const barW = Math.max(2, (groupW - 4) / 2)

  const scaleY = (v: number) => chartH - (v / maxVal) * chartH

  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="w-full" aria-hidden>
      {/* Zero line */}
      <line
        x1={PAD_LEFT}
        x2={W - PAD_RIGHT}
        y1={PAD_TOP + chartH}
        y2={PAD_TOP + chartH}
        stroke="#d5ddd6"
        strokeWidth={1}
      />
      {data.map((d, i) => {
        const x = PAD_LEFT + i * groupW + 2
        const incomeH = (d.incomeMinor / maxVal) * chartH
        const expH = (d.expensesMinor / maxVal) * chartH

        return (
          <g key={d.month}>
            {/* Income bar (emerald) */}
            <rect
              x={x}
              y={PAD_TOP + scaleY(d.incomeMinor)}
              width={barW}
              height={incomeH}
              fill="#1a2f24"
              opacity={0.9}
              rx={1}
            />
            {/* Expense bar (red) */}
            <rect
              x={x + barW + 1}
              y={PAD_TOP + scaleY(d.expensesMinor)}
              width={barW}
              height={expH}
              fill="#a3b8ac"
              opacity={0.7}
              rx={1}
            />
            {/* Month label */}
            <text
              x={x + barW}
              y={H - 4}
              textAnchor="middle"
              fontSize={8}
              fill="#5c7366"
            >
              {monthLabel(d.month)}
            </text>
          </g>
        )
      })}
      {/* Legend */}
      <rect x={PAD_LEFT} y={2} width={6} height={6} fill="#1a2f24" rx={1} />
      <text x={PAD_LEFT + 8} y={9} fontSize={7} fill="#5c7366">Income</text>
      <rect x={PAD_LEFT + 48} y={2} width={6} height={6} fill="#a3b8ac" rx={1} />
      <text x={PAD_LEFT + 56} y={9} fontSize={7} fill="#5c7366">Expenses</text>
    </svg>
  )
}

// ---------------------------------------------------------------------------
// SVG line chart for net-worth history
// ---------------------------------------------------------------------------

function NetWorthChart({ data }: { data: BalanceSnapshotView[] }) {
  if (data.length < 2) {
    return (
      <div className="flex h-40 items-center justify-center text-xs text-muted">
        Need at least 2 months of data.
      </div>
    )
  }

  const W = 480
  const H = 120
  const PAD = { top: 10, right: 8, bottom: 20, left: 8 }
  const cW = W - PAD.left - PAD.right
  const cH = H - PAD.top - PAD.bottom

  const values = data.map((d) => d.balanceMinor)
  const minV = Math.min(...values)
  const maxV = Math.max(...values)
  const range = maxV - minV || 1

  const pts = data.map((d, i) => ({
    x: PAD.left + (i / (data.length - 1)) * cW,
    y: PAD.top + cH - ((d.balanceMinor - minV) / range) * cH,
    month: d.month,
    value: d.balanceMinor,
  }))

  const polyline = pts.map((p) => `${p.x},${p.y}`).join(' ')
  const area = `M${pts[0].x},${PAD.top + cH} ` +
    pts.map((p) => `L${p.x},${p.y}`).join(' ') +
    ` L${pts[pts.length - 1].x},${PAD.top + cH} Z`

  const isUp = values[values.length - 1] >= values[0]

  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="w-full" aria-hidden>
      <defs>
        <linearGradient id="nwGrad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={isUp ? '#1f7a4d' : '#c45b45'} stopOpacity={0.3} />
          <stop offset="100%" stopColor={isUp ? '#1f7a4d' : '#c45b45'} stopOpacity={0} />
        </linearGradient>
      </defs>
      <path d={area} fill="url(#nwGrad)" />
      <polyline
        points={polyline}
        fill="none"
        stroke={isUp ? '#1f7a4d' : '#c45b45'}
        strokeWidth={1.5}
      />
      {/* First and last labels */}
      {[pts[0], pts[pts.length - 1]].map((p, i) => (
        <text
          key={i}
          x={i === 0 ? PAD.left : W - PAD.right}
          y={H - 4}
          textAnchor={i === 0 ? 'start' : 'end'}
          fontSize={8}
          fill="#64748b"
        >
          {monthLabel(p.month)}
        </text>
      ))}
    </svg>
  )
}

// ---------------------------------------------------------------------------
// Spending by category horizontal bar chart
// ---------------------------------------------------------------------------

function SpendingChart({ data, currency }: { data: CategorySpendView[]; currency: string }) {
  if (data.length === 0) {
    return (
      <div className="flex h-40 items-center justify-center text-xs text-muted">
        No expenses this month.
      </div>
    )
  }

  const maxVal = Math.max(...data.map((d) => d.totalMinor), 1)

  const COLORS = [
    '#1f7a4d', '#b29469', '#5eead4', '#c45b45',
    '#5c7366', '#d9b96a', '#16653e', '#efe8dc',
  ]

  return (
    <div className="space-y-2">
      {data.map((d, i) => {
        const pct = (d.totalMinor / maxVal) * 100
        return (
          <div key={d.categoryId ?? 'none'}>
            <div className="flex items-center justify-between text-xs mb-0.5">
              <span className="text-ink/80 truncate max-w-[60%]">
                {d.categoryName ?? 'Uncategorized'}
              </span>
              <span className="text-muted tabular-nums">{fmt(d.totalMinor, currency)}</span>
            </div>
            <div className="h-1.5 w-full rounded-full bg-canvas-deep">
              <div
                className="h-1.5 rounded-full"
                style={{ width: `${pct}%`, backgroundColor: COLORS[i % COLORS.length] }}
              />
            </div>
          </div>
        )
      })}
    </div>
  )
}

// ---------------------------------------------------------------------------
// KPI card
// ---------------------------------------------------------------------------

function KpiCard({
  label,
  value,
  hint,
  trend,
}: {
  label: string
  value: string
  hint?: string
  trend?: 'up' | 'down' | null
}) {
  return (
    <Card>
      <p className="text-xs font-medium uppercase tracking-[0.14em] text-muted">
        {label}
      </p>
      <div className="mt-3 flex items-end justify-between gap-2">
        <p className="text-2xl font-semibold tracking-tight text-ink">
          {value}
        </p>
        {trend === 'up' && <TrendingUp className="h-4 w-4 text-growth shrink-0" />}
        {trend === 'down' && <TrendingDown className="h-4 w-4 text-danger shrink-0" />}
      </div>
      {hint && (
        <p className="mt-2 text-xs leading-relaxed text-muted">{hint}</p>
      )}
    </Card>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

const todayLabel = new Intl.DateTimeFormat(undefined, { dateStyle: 'long' }).format(new Date())

export function DashboardPage() {
  const { data: summary, isPending, isError } = useDashboard()
  const health = useHealth()
  const readiness = useReadiness()
  const sts = useSafeToSpend()
  const upcoming = useUpcomingBills()

  const cur = summary?.currency ?? '—'

  const apiTone = health.isPending ? 'neutral' : health.isError ? 'error' : 'ok'
  const apiLabel = health.isPending ? 'Checking…' : health.isError ? 'Offline' : 'Online'
  const dbUp = readiness.data?.database === 'up'
  const dbTone = readiness.isPending ? 'neutral' : readiness.isError ? 'error' : dbUp ? 'ok' : 'warn'
  const dbLabel = readiness.isPending ? 'Checking…' : readiness.isError ? 'Unreachable' : dbUp ? 'Connected' : 'Unavailable'

  return (
    <div>
      {/* Header */}
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between mb-8">
        <div>
          <p className="text-xs font-medium uppercase tracking-[0.2em] text-growth">
            Overview
          </p>
          <h1 className="mt-1 font-display text-3xl font-semibold tracking-tight text-ink">
            Your financial overview
          </h1>
          <p className="mt-2 text-sm text-muted">
            {todayLabel}
          </p>
        </div>
      </div>

      {/* KPIs */}
      {isPending && (
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4 mb-6">
          {[...Array(4)].map((_, i) => (
            <Card key={i}>
              <div className="h-4 w-24 rounded bg-canvas-deep animate-pulse" />
              <div className="mt-3 h-7 w-32 rounded bg-canvas-deep animate-pulse" />
            </Card>
          ))}
        </div>
      )}

      {isError && (
        <Card className="mb-6 border-danger/20 bg-danger/5">
          <p className="text-sm text-danger">Failed to load dashboard data. Is the API running?</p>
        </Card>
      )}

      {summary && (
        <>
          {/* KPI row */}
          <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4 mb-6">
            <KpiCard
              label="Net worth"
              value={fmt(summary.netWorthMinor, cur)}
              hint="All accessible account balances combined"
              trend={summary.netWorthMinor >= 0 ? 'up' : 'down'}
            />
            <KpiCard
              label="Income this month"
              value={fmt(summary.incomeThisMonthMinor, cur)}
              hint="Excluding transfers"
              trend={summary.incomeThisMonthMinor > 0 ? 'up' : null}
            />
            <KpiCard
              label="Expenses this month"
              value={fmt(summary.expensesThisMonthMinor, cur)}
              hint="Excluding transfers"
              trend={summary.expensesThisMonthMinor > 0 ? 'down' : null}
            />
            <KpiCard
              label="Savings rate"
              value={
                summary.savingsRatePercent != null
                  ? `${summary.savingsRatePercent.toFixed(1)}%`
                  : '—'
              }
              hint={
                summary.savingsRatePercent == null
                  ? 'No income recorded this month'
                  : undefined
              }
              trend={
                summary.savingsRatePercent != null
                  ? summary.savingsRatePercent >= 0
                    ? 'up'
                    : 'down'
                  : null
              }
            />
          </div>

          {/* Charts row */}
          <div className="grid gap-4 lg:grid-cols-5 mb-6">
            {/* Cash flow */}
            <Card className="lg:col-span-3">
              <div className="flex items-start justify-between gap-4 mb-4">
                <div>
                  <h2 className="text-sm font-semibold text-ink">Cash flow</h2>
                  <p className="mt-0.5 text-xs text-muted">Income vs. expenses — last 6 months</p>
                </div>
                <TrendingUp className="h-4 w-4 shrink-0 text-muted" />
              </div>
              <CashFlowChart data={summary.cashFlow} />
            </Card>

            {/* Spending by category */}
            <Card className="lg:col-span-2">
              <div className="flex items-start justify-between gap-4 mb-4">
                <div>
                  <h2 className="text-sm font-semibold text-ink">Spending this month</h2>
                  <p className="mt-0.5 text-xs text-muted">By category</p>
                </div>
                <Wallet className="h-4 w-4 shrink-0 text-muted" />
              </div>
              <SpendingChart data={summary.spendingByCategory} currency={cur} />
            </Card>
          </div>

          {/* Net worth history */}
          <Card className="mb-6">
            <div className="flex items-start justify-between gap-4 mb-3">
              <div>
                <h2 className="text-sm font-semibold text-ink">Net worth history</h2>
                <p className="mt-0.5 text-xs text-muted">12-month trend</p>
              </div>
            </div>
            <NetWorthChart data={summary.balanceHistory} />
          </Card>
        </>
      )}

      {/* Service health */}
      <Card className="mb-6">
        <div className="flex items-start justify-between gap-4 mb-5">
          <div>
            <h2 className="text-sm font-semibold text-ink">Service health</h2>
            <p className="mt-1 text-xs text-muted">Live checks against the Rust API and PostgreSQL.</p>
          </div>
          <Activity className="h-4 w-4 shrink-0 text-muted" />
        </div>
        <div className="grid gap-3 md:grid-cols-3">
          <div className="rounded-xl border border-line bg-canvas/30 p-4">
            <div className="flex items-center justify-between gap-3">
              <span className="text-xs font-medium text-muted">API</span>
              <StatusPill tone={apiTone}>{apiLabel}</StatusPill>
            </div>
            <p className="mt-3 text-xs text-muted">
              {health.data ? `${health.data.service} v${health.data.version}` : 'Waiting…'}
            </p>
          </div>
          <div className="rounded-xl border border-line bg-canvas/30 p-4">
            <div className="flex items-center justify-between gap-3">
              <span className="text-xs font-medium text-muted">Database</span>
              <StatusPill tone={dbTone}>{dbLabel}</StatusPill>
            </div>
            <p className="mt-3 text-xs text-muted">
              {readiness.data ? `status: ${readiness.data.status}` : 'Waiting…'}
            </p>
          </div>
          <div className="rounded-xl border border-line bg-canvas/30 p-4">
            <div className="flex items-center justify-between gap-3">
              <span className="text-xs font-medium text-muted">Mode</span>
              <StatusPill tone="neutral">Development</StatusPill>
            </div>
            <p className="mt-3 text-xs text-muted">Local data · no external analytics</p>
          </div>
        </div>
      </Card>

      {/* M5 Steering */}
      <div className="grid gap-4 lg:grid-cols-2 mb-6">
        {/* Safe-to-spend */}
        <Card>
          <div className="flex items-start justify-between gap-4 mb-4">
            <div>
              <h2 className="text-sm font-semibold text-ink">Safe to spend</h2>
              <p className="mt-0.5 text-xs text-muted">Income minus bills, goals &amp; budget commitments</p>
            </div>
            <Wallet className="h-4 w-4 shrink-0 text-muted" />
          </div>
          {sts.isPending && <div className="h-16 w-full rounded bg-canvas-deep animate-pulse" />}
          {sts.isError && <p className="text-xs text-danger">Could not load steering data.</p>}
          {sts.data && (() => {
            const d = sts.data
            const cur2 = d.currency
            const isPositive = d.safeToSpendMinor >= 0
            return (
              <div>
                <p className={`text-3xl font-semibold tracking-tight ${isPositive ? 'text-growth' : 'text-danger'}`}>
                  {fmt(d.safeToSpendMinor, cur2)}
                </p>
                <div className="mt-3 grid grid-cols-2 gap-x-4 gap-y-1 text-xs text-muted">
                  <span>Income this month</span>
                  <span className="text-right tabular-nums text-ink/80">{fmt(d.incomeThisMonthMinor, cur2)}</span>
                  <span>Upcoming bills</span>
                  <span className="text-right tabular-nums text-danger">−{fmt(d.recurringDueThisMonthMinor, cur2)}</span>
                  <span>Goal contributions</span>
                  <span className="text-right tabular-nums text-danger">−{fmt(d.goalContributionsMinor, cur2)}</span>
                  <span>Budget headroom</span>
                  <span className="text-right tabular-nums text-danger">−{fmt(d.budgetRemainingMinor, cur2)}</span>
                </div>
              </div>
            )
          })()}
        </Card>

        {/* Upcoming bills */}
        <Card>
          <div className="flex items-start justify-between gap-4 mb-4">
            <div>
              <h2 className="text-sm font-semibold text-ink">Upcoming bills</h2>
              <p className="mt-0.5 text-xs text-muted">Recurring payments due in the next 30 days</p>
            </div>
            <Activity className="h-4 w-4 shrink-0 text-muted" />
          </div>
          {upcoming.isPending && <div className="h-16 w-full rounded bg-canvas-deep animate-pulse" />}
          {upcoming.isError && <p className="text-xs text-danger">Could not load upcoming bills.</p>}
          {upcoming.data && upcoming.data.length === 0 && (
            <p className="text-xs text-muted">No bills due in the next 30 days.</p>
          )}
          {upcoming.data && upcoming.data.length > 0 && (
            <div className="space-y-2">
              {upcoming.data.slice(0, 6).map(r => (
                <div key={r.id} className="flex items-center justify-between gap-3 text-xs">
                  <div className="min-w-0">
                    <span className="text-ink/80 truncate block">{r.name}</span>
                    <span className="text-muted">{r.nextDue} · {r.frequency}</span>
                  </div>
                  <span className="tabular-nums text-danger shrink-0">
                    {fmt(Math.abs(r.amountMinor), r.currency)}
                  </span>
                </div>
              ))}
              {upcoming.data.length > 6 && (
                <p className="text-xs text-muted">+{upcoming.data.length - 6} more</p>
              )}
            </div>
          )}
        </Card>
      </div>

      {/* Next milestone */}
      <Card className="border-growth/20 bg-growth/5 mb-6">
        <div className="flex gap-3">
          <span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-growth/10 text-growth ring-1 ring-growth/20">
            <Sparkles className="h-4 w-4" />
          </span>
          <div>
            <h2 className="text-sm font-semibold text-ink">
              Next: M7 — Self-host release
            </h2>
            <p className="mt-1 max-w-3xl text-xs leading-relaxed text-muted">
              Cloudflare Tunnel, TOTP 2FA, encrypted nightly backups, restore drill, and monitoring.
              M6 bank sync is live — connect bank accounts via the stub provider, trigger syncs, and import transactions automatically.
            </p>
          </div>
        </div>
      </Card>

      <div className="flex items-center gap-2 text-[11px] text-muted">
        <Database className="h-3.5 w-3.5" />
        <span>M6 · bank sync complete</span>
      </div>
    </div>
  )
}
