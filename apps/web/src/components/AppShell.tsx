import { Link, Outlet, useRouterState } from '@tanstack/react-router'
import {
  ArrowLeftRight,
  Building2,
  LayoutDashboard,
  LogOut,
  PieChart,
  Settings,
  ShieldCheck,
  Target,
  Upload,
  Wallet,
} from 'lucide-react'
import { type AuthPayload, useLogout } from '../lib/api'

const navItems = [
  { to: '/', label: 'Overview', icon: LayoutDashboard, exact: true },
  { to: '/accounts', label: 'Accounts', icon: Wallet, exact: false },
  {
    to: '/transactions',
    label: 'Transactions',
    icon: ArrowLeftRight,
    exact: false,
  },
  { to: '/imports', label: 'Imports', icon: Upload, exact: false },
  { to: '/budgets', label: 'Budgets', icon: PieChart, exact: false },
  { to: '/goals', label: 'Goals', icon: Target, exact: false },
  { to: '/bank-sync', label: 'Bank sync', icon: Building2, exact: false },
  { to: '/settings', label: 'Settings', icon: Settings, exact: false },
] as const

function Brand({ light = false }: { light?: boolean }) {
  return (
    <Link to="/" className="flex items-center gap-3 rounded-xl px-1 py-1">
      <span
        className={[
          'grid h-9 w-9 place-items-center rounded-full text-sm font-bold ring-1',
          light
            ? 'bg-growth/10 text-growth ring-growth/20'
            : 'bg-wealth/15 text-wealth-soft ring-wealth/25',
        ].join(' ')}
      >
        E
      </span>
      <span>
        <span
          className={[
            'block font-display text-base font-semibold tracking-tight',
            light ? 'text-ink' : 'text-canvas',
          ].join(' ')}
        >
          Expenser
        </span>
        <span
          className={[
            'block text-[11px] uppercase tracking-[0.16em]',
            light ? 'text-muted' : 'text-canvas/45',
          ].join(' ')}
        >
          Household finance
        </span>
      </span>
    </Link>
  )
}

function NavLinks({ mobile = false }: { mobile?: boolean }) {
  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  })

  return (
    <>
      {navItems.map((item) => {
        const isActive = item.exact
          ? pathname === item.to
          : pathname.startsWith(item.to)
        const Icon = item.icon

        return (
          <Link
            key={item.to}
            to={item.to}
            aria-current={isActive ? 'page' : undefined}
            className={[
              'flex items-center gap-3 rounded-xl text-sm font-medium transition',
              mobile ? 'shrink-0 px-3 py-2' : 'px-3 py-2.5',
              mobile
                ? isActive
                  ? 'bg-forest text-canvas'
                  : 'text-muted hover:bg-forest/5 hover:text-ink'
                : isActive
                  ? 'bg-forest-soft text-wealth-soft'
                  : 'text-canvas/65 hover:bg-white/5 hover:text-canvas',
            ].join(' ')}
          >
            <Icon className="h-4 w-4" />
            {item.label}
          </Link>
        )
      })}
    </>
  )
}

function UserMenu({ auth }: { auth: AuthPayload }) {
  const logout = useLogout()
  const initials = auth.user.displayName
    .split(' ')
    .map((w) => w[0])
    .slice(0, 2)
    .join('')
    .toUpperCase()

  return (
    <div className="flex items-center gap-3">
      <div className="hidden text-right sm:block">
        <p className="text-xs font-medium text-ink">{auth.user.displayName}</p>
        <p className="text-[11px] text-muted">{auth.household.name}</p>
      </div>
      <span
        title={auth.user.displayName}
        className="grid h-8 w-8 place-items-center rounded-full bg-forest text-xs font-semibold text-canvas select-none"
      >
        {initials}
      </span>
      <button
        onClick={() => logout.mutate()}
        disabled={logout.isPending}
        title="Sign out"
        className="grid h-8 w-8 place-items-center rounded-lg text-muted hover:text-ink hover:bg-forest/5 transition disabled:opacity-50"
      >
        <LogOut className="h-4 w-4" />
      </button>
    </div>
  )
}

export function AppShell({ auth }: { auth: AuthPayload }) {
  return (
    <div className="min-h-screen bg-canvas text-ink">
      <aside className="fixed inset-y-0 left-0 z-30 hidden w-64 flex-col bg-forest px-4 py-5 lg:flex">
        <Brand />

        <nav className="mt-8 flex-1 space-y-1" aria-label="Primary">
          <NavLinks />
        </nav>

        <div className="rounded-xl border border-white/10 bg-white/5 p-3">
          <div className="flex items-center gap-2 text-xs font-medium text-growth-bright">
            <ShieldCheck className="h-3.5 w-3.5" />
            Private by default
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-canvas/55">
            Personal accounts stay owner-only until explicitly shared.
          </p>
        </div>

        <p className="mt-4 px-1 text-[11px] text-canvas/35">
          Family preview · M8 next
        </p>
      </aside>

      <div className="lg:pl-64">
        <header className="sticky top-0 z-30 flex h-16 items-center justify-between border-b border-line bg-canvas/85 px-4 backdrop-blur sm:px-6 lg:px-8">
          <div className="lg:hidden">
            <Brand light />
          </div>

          <div className="hidden items-center gap-2 text-sm text-muted lg:flex">
            <ShieldCheck className="h-4 w-4 text-growth" />
            <span>{auth.household.name}</span>
          </div>

          <UserMenu auth={auth} />
        </header>

        <nav
          className="flex gap-1 overflow-x-auto border-b border-line bg-panel/70 px-3 py-2 lg:hidden"
          aria-label="Primary mobile"
        >
          <NavLinks mobile />
        </nav>

        <main className="mx-auto w-full max-w-7xl px-4 py-6 sm:px-6 lg:px-8 lg:py-10">
          <Outlet />
        </main>
      </div>
    </div>
  )
}
