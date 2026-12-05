import { createRootRoute, createRoute, createRouter } from '@tanstack/react-router'
import { AuthGate } from './components/AuthGate'
import { AppShell } from './components/AppShell'
import { AccountsPage } from './pages/AccountsPage'
import { BankSyncPage } from './pages/BankSyncPage'
import { BudgetsPage } from './pages/BudgetsPage'
import { DashboardPage } from './pages/DashboardPage'
import { GoalsPage } from './pages/GoalsPage'
import { ImportsPage } from './pages/ImportsPage'
import { SettingsPage } from './pages/SettingsPage'
import { TransactionsPage } from './pages/TransactionsPage'

// Root route: wraps everything in AuthGate so unauthenticated users hit
// Login/Setup before reaching any child route.
const rootRoute = createRootRoute({
  component: () => (
    <AuthGate>
      {(auth) => <AppShell auth={auth} />}
    </AuthGate>
  ),
})

const dashboardRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: DashboardPage,
})

const accountsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/accounts',
  component: AccountsPage,
})

const transactionsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/transactions',
  component: TransactionsPage,
})

const importsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/imports',
  component: ImportsPage,
})

const budgetsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/budgets',
  component: BudgetsPage,
})

const goalsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/goals',
  component: GoalsPage,
})

const bankSyncRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/bank-sync',
  component: BankSyncPage,
})

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  component: SettingsPage,
})

const routeTree = rootRoute.addChildren([
  dashboardRoute,
  accountsRoute,
  transactionsRoute,
  importsRoute,
  budgetsRoute,
  goalsRoute,
  bankSyncRoute,
  settingsRoute,
])

export const router = createRouter({
  routeTree,
  defaultPreload: 'intent',
})

declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}
