import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

// ---------------------------------------------------------------------------
// Low-level fetch helpers
// ---------------------------------------------------------------------------

export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly fields?: Record<string, string>

  constructor(
    status: number,
    code: string,
    message: string,
    fields?: Record<string, string>,
  ) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.fields = fields
  }
}

async function handleResponse<T>(response: Response): Promise<T> {
  if (response.status === 204) return undefined as T
  const data = await response.json()
  if (!response.ok) {
    // API envelope: `{ error: { code, message, fields? } }`.
    // Never surface non-envelope shapes as raw provider/internal strings.
    const detail =
      data && typeof data === 'object' && data.error && typeof data.error === 'object'
        ? data.error
        : null
    const code =
      (detail && typeof detail.code === 'string' && detail.code) ||
      (typeof data?.error === 'string' ? data.error : null) ||
      'unknown_error'
    const message =
      (detail && typeof detail.message === 'string' && detail.message) ||
      (typeof data?.message === 'string' ? data.message : null) ||
      'An unexpected error occurred.'
    const fields =
      detail && detail.fields && typeof detail.fields === 'object'
        ? (detail.fields as Record<string, string>)
        : undefined
    throw new ApiError(response.status, code, message, fields)
  }
  return data as T
}

// CSRF double-submit contract with the API: the server sets a JS-readable
// `expenser_csrf` cookie at login/setup, and every mutating request must echo
// it in the `X-CSRF-Token` header.
export const CSRF_COOKIE_NAME = 'expenser_csrf'
export const CSRF_HEADER_NAME = 'X-CSRF-Token'

export function getCsrfToken(): string {
  const prefix = `${CSRF_COOKIE_NAME}=`
  for (const part of document.cookie.split(';')) {
    const entry = part.trim()
    if (entry.startsWith(prefix)) {
      return decodeURIComponent(entry.slice(prefix.length))
    }
  }
  return ''
}

/** Header to attach to every mutating (POST/PATCH/PUT/DELETE) request. */
export function csrfHeaders(): Record<string, string> {
  return { [CSRF_HEADER_NAME]: getCsrfToken() }
}

async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(path, {
    credentials: 'same-origin',
    headers: { Accept: 'application/json' },
  })
  return handleResponse<T>(response)
}

async function postJson<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(path, {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      ...csrfHeaders(),
    },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  })
  return handleResponse<T>(response)
}

async function patchJson<T>(path: string, body: unknown): Promise<T> {
  const response = await fetch(path, {
    method: 'PATCH',
    credentials: 'same-origin',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      ...csrfHeaders(),
    },
    body: JSON.stringify(body),
  })
  return handleResponse<T>(response)
}

async function deleteReq<T>(path: string): Promise<T> {
  const response = await fetch(path, {
    method: 'DELETE',
    credentials: 'same-origin',
    headers: {
      Accept: 'application/json',
      ...csrfHeaders(),
    },
  })
  return handleResponse<T>(response)
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export type Health = {
  status: string
  service: string
  version: string
}

export type Readiness = {
  status: string
  database: string
  ok: boolean
}

export type UserRecord = {
  id: string
  email: string
  displayName: string
  locale: string
  timezone: string
  currency: string
}

export type HouseholdRecord = {
  id: string
  name: string
  baseCurrency: string
  countryCode: string | null
}

export type Role = 'owner' | 'admin' | 'member'

export type AuthPayload = {
  user: UserRecord
  household: HouseholdRecord
  role: Role
}

export type MemberView = {
  id: string
  displayName: string
  email: string | null
  role: Role
  joinedAt: string
}

// ---------------------------------------------------------------------------
// Setup / status queries
// ---------------------------------------------------------------------------

export type SetupStatus = {
  needsSetup: boolean
  publicSignupEnabled?: boolean
}

export function useSetupStatus() {
  return useQuery({
    queryKey: ['setup-status'],
    queryFn: () => getJson<SetupStatus>('/api/setup/status'),
    staleTime: Infinity,
    retry: false,
  })
}

export type SetupRequest = {
  displayName: string
  email: string
  password: string
  householdName: string
  countryCode: string
  baseCurrency: string
  locale: string
  timezone: string
}

export type SignupRequest = SetupRequest

export function useSetup() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: SetupRequest) => postJson<AuthPayload>('/api/setup', body),
    onSuccess: (data) => {
      qc.setQueryData(['me'], data)
      qc.setQueryData(['setup-status'], {
        needsSetup: false,
        publicSignupEnabled: true,
      })
    },
  })
}

export function useSignup() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: SignupRequest) => postJson<AuthPayload>('/api/auth/signup', body),
    onSuccess: (data) => {
      qc.setQueryData(['me'], data)
      qc.setQueryData(['setup-status'], {
        needsSetup: false,
        publicSignupEnabled: true,
      })
    },
  })
}

export function useForgotPassword() {
  return useMutation({
    mutationFn: (body: { email: string }) =>
      postJson<{ ok: boolean; message: string }>('/api/auth/forgot-password', body),
  })
}

export function useResetPassword() {
  return useMutation({
    mutationFn: (body: { token: string; password: string }) =>
      postJson<{ ok: boolean }>('/api/auth/reset-password', body),
  })
}

export function useVerifyEmail() {
  return useMutation({
    mutationFn: (body: { token: string }) =>
      postJson<{ ok: boolean }>('/api/auth/verify-email', body),
  })
}

// ---------------------------------------------------------------------------
// Auth queries / mutations
// ---------------------------------------------------------------------------

export function useMe() {
  return useQuery({
    queryKey: ['me'],
    queryFn: () => getJson<AuthPayload>('/api/auth/me'),
    retry: false,
    staleTime: 60_000,
  })
}

export function useLogin() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: { email: string; password: string }) =>
      postJson<AuthPayload>('/api/auth/login', body),
    onSuccess: (data) => {
      qc.setQueryData(['me'], data)
    },
  })
}

export function useLogout() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => postJson<void>('/api/auth/logout'),
    onSuccess: () => {
      qc.setQueryData(['me'], null)
      qc.removeQueries({ queryKey: ['me'] })
    },
  })
}

export type SessionView = {
  id: string
  createdAt: string
  lastSeenAt: string
  expiresAt: string
  ip: string | null
  userAgent: string | null
  current: boolean
}

export function useSessions() {
  return useQuery({
    queryKey: ['sessions'],
    queryFn: () => getJson<SessionView[]>('/api/auth/sessions'),
  })
}

export function useRevokeSession() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (sessionId: string) => deleteReq<void>(`/api/auth/sessions/${sessionId}`),
    onSuccess: (_data, sessionId) => {
      const current = qc
        .getQueryData<SessionView[]>(['sessions'])
        ?.find((s) => s.id === sessionId)?.current
      if (current) {
        qc.setQueryData(['me'], null)
        qc.removeQueries({ queryKey: ['me'] })
      }
      void qc.invalidateQueries({ queryKey: ['sessions'] })
    },
  })
}

export function useRevokeOtherSessions() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => postJson<void>('/api/auth/sessions/revoke-others'),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ['sessions'] })
    },
  })
}

// ---------------------------------------------------------------------------
// Profile / household updates
// ---------------------------------------------------------------------------

export function useUpdateMe() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: Partial<Pick<UserRecord, 'displayName' | 'locale' | 'timezone' | 'currency'>>) =>
      patchJson<AuthPayload>('/api/me', body),
    onSuccess: (data) => qc.setQueryData(['me'], data),
  })
}

export function useUpdateHousehold() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: Partial<Pick<HouseholdRecord, 'name' | 'baseCurrency' | 'countryCode'>>) =>
      patchJson<AuthPayload>('/api/household', body),
    onSuccess: (data) => qc.setQueryData(['me'], data),
  })
}

export function useMembers() {
  return useQuery({
    queryKey: ['members'],
    queryFn: () => getJson<{ members: MemberView[] }>('/api/household/members'),
  })
}

// ---------------------------------------------------------------------------
// Infrastructure health
// ---------------------------------------------------------------------------

export function useHealth() {
  return useQuery({
    queryKey: ['health'],
    queryFn: () => getJson<Health>('/api/health'),
    refetchInterval: 15_000,
  })
}

export function useReadiness() {
  return useQuery({
    queryKey: ['readiness'],
    queryFn: async (): Promise<Readiness> => {
      const response = await fetch('/api/ready', {
        credentials: 'same-origin',
        headers: { Accept: 'application/json' },
      })
      const data = (await response.json()) as Omit<Readiness, 'ok'>
      return { ...data, ok: response.ok }
    },
    refetchInterval: 15_000,
    retry: false,
  })
}

// ---------------------------------------------------------------------------
// M2: Accounts
// ---------------------------------------------------------------------------

export type AccountType =
  | 'checking'
  | 'savings'
  | 'credit_card'
  | 'cash'
  | 'loan'
  | 'investment'
  | 'other'

export type AccountVisibility = 'private' | 'household'

export type Account = {
  id: string
  householdId: string
  ownerUserId: string
  visibility: AccountVisibility
  name: string
  type: AccountType
  currency: string
  openingBalanceMinor: number
  balanceMinor: number
  institution: string | null
  last4: string | null
  isArchived: boolean
  createdAt: string
  updatedAt: string
}

export type CreateAccountRequest = {
  name: string
  type: AccountType
  currency: string
  openingBalanceMinor?: number
  visibility?: AccountVisibility
  institution?: string
  last4?: string
}

export type UpdateAccountRequest = {
  name?: string
  visibility?: AccountVisibility
  institution?: string
}

export function useAccounts(includeArchived = false) {
  return useQuery({
    queryKey: ['accounts', { includeArchived }],
    queryFn: () =>
      getJson<Account[]>(
        `/api/accounts?includeArchived=${includeArchived}`,
      ),
  })
}

export function useAccount(id: string | undefined) {
  return useQuery({
    queryKey: ['accounts', id],
    queryFn: () => getJson<Account>(`/api/accounts/${id}`),
    enabled: !!id,
  })
}

export function useCreateAccount() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CreateAccountRequest) =>
      postJson<Account>('/api/accounts', body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['accounts'] }),
  })
}

export function useUpdateAccount(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: UpdateAccountRequest) =>
      patchJson<Account>(`/api/accounts/${id}`, body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['accounts'] }),
  })
}

export function useArchiveAccount(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => postJson<void>(`/api/accounts/${id}/archive`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['accounts'] }),
  })
}

// ---------------------------------------------------------------------------
// M2: Transactions
// ---------------------------------------------------------------------------

export type Transaction = {
  id: string
  householdId: string
  accountId: string
  bookedAt: string
  amountMinor: number
  currency: string
  categoryId: string | null
  payee: string | null
  notes: string | null
  transferGroupId: string | null
  createdBy: string | null
  createdAt: string
  updatedAt: string
}

export type TransactionListResponse = {
  items: Transaction[]
  total: number
  limit: number
  offset: number
}

export type CreateTransactionRequest = {
  accountId: string
  bookedAt: string
  amountMinor: number
  currency: string
  categoryId?: string | null
  payee?: string
  notes?: string
}

export type CreateTransferRequest = {
  fromAccountId: string
  toAccountId: string
  bookedAt: string
  amountMinor: number
  currency: string
  notes?: string
}

export type UpdateTransactionRequest = {
  bookedAt?: string
  amountMinor?: number
  categoryId?: string | null
  payee?: string | null
  notes?: string | null
}

export function useTransactions(params: {
  accountId?: string
  limit?: number
  offset?: number
}) {
  const search = new URLSearchParams()
  if (params.accountId) search.set('accountId', params.accountId)
  if (params.limit != null) search.set('limit', String(params.limit))
  if (params.offset != null) search.set('offset', String(params.offset))
  const qs = search.toString()

  return useQuery({
    queryKey: ['transactions', params],
    queryFn: () =>
      getJson<TransactionListResponse>(
        `/api/transactions${qs ? `?${qs}` : ''}`,
      ),
  })
}

export function useCreateTransaction() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CreateTransactionRequest) =>
      postJson<Transaction>('/api/transactions', body),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['transactions'] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
    },
  })
}

export function useCreateTransfer() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CreateTransferRequest) =>
      postJson<{ debit: Transaction; credit: Transaction; transferGroupId: string }>(
        '/api/transactions/transfer',
        body,
      ),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['transactions'] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
    },
  })
}

export function useUpdateTransaction(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: UpdateTransactionRequest) =>
      patchJson<Transaction>(`/api/transactions/${id}`, body),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['transactions'] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
    },
  })
}

export function useDeleteTransaction(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/transactions/${id}`),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['transactions'] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
    },
  })
}

// ---------------------------------------------------------------------------
// M3: Imports
// ---------------------------------------------------------------------------

export type ImportProfile = {
  id: string
  householdId: string
  name: string
  delimiter: string
  dateFormat: string
  decimalSeparator: string
  columnMap: Record<string, number>
  createdAt: string
  updatedAt: string
}

export type ImportProfileRequest = {
  name: string
  delimiter: string
  dateFormat: string
  decimalSeparator: string
  columnMap: Record<string, number>
}

export type ImportBatch = {
  id: string
  householdId: string
  accountId: string
  source: string
  filename: string | null
  profileId: string | null
  status: 'pending' | 'previewing' | 'committed' | 'failed'
  rowCount: number
  importedCount: number
  skippedCount: number
  errorMessage: string | null
  createdAt: string
}

export type PreviewRow = {
  row: number
  date: string | null
  amountMinor: number | null
  payee: string | null
  notes: string | null
  skipped: boolean
  skipReason: string | null
  isDuplicate: boolean
  dedupeHash: string | null
  suggestedCategoryId: string | null
}

export type PreviewResponse = {
  batchId: string
  headers: string[] | null
  rows: PreviewRow[]
  total: number
  skipped: number
  duplicates: number
  importable: number
}

export type CommitRowRequest = {
  date: string
  amountMinor: number
  currency: string
  payee?: string | null
  notes?: string | null
  categoryId?: string | null
  dedupeHash?: string | null
}

export type CommitImportRequest = {
  batchId: string
  accountId: string
  rows: CommitRowRequest[]
}

export type CommitResponse = {
  batchId: string
  imported: number
  skippedDuplicates: number
}

export function useImportProfiles() {
  return useQuery({
    queryKey: ['import-profiles'],
    queryFn: () => getJson<ImportProfile[]>('/api/imports/profiles'),
  })
}

export function useCreateImportProfile() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: ImportProfileRequest) =>
      postJson<ImportProfile>('/api/imports/profiles', body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['import-profiles'] }),
  })
}

export function useUpdateImportProfile(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: ImportProfileRequest) =>
      patchJson<ImportProfile>(`/api/imports/profiles/${id}`, body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['import-profiles'] }),
  })
}

export function useDeleteImportProfile(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/imports/profiles/${id}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['import-profiles'] }),
  })
}

export function useImportBatches() {
  return useQuery({
    queryKey: ['import-batches'],
    queryFn: () => getJson<ImportBatch[]>('/api/imports/batches'),
  })
}

export function useCommitImport() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CommitImportRequest) =>
      postJson<CommitResponse>('/api/imports/commit', body),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['import-batches'] })
      qc.invalidateQueries({ queryKey: ['transactions'] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
    },
  })
}

// ---------------------------------------------------------------------------
// M4: Dashboard
// ---------------------------------------------------------------------------

export type CategorySpendView = {
  categoryId: string | null
  categoryName: string | null
  totalMinor: number
}

export type MonthlyCashFlowView = {
  month: string
  incomeMinor: number
  expensesMinor: number
}

export type BalanceSnapshotView = {
  month: string
  balanceMinor: number
}

export type DashboardSummary = {
  netWorthMinor: number
  incomeThisMonthMinor: number
  expensesThisMonthMinor: number
  savingsRatePercent: number | null
  cashFlow: MonthlyCashFlowView[]
  spendingByCategory: CategorySpendView[]
  balanceHistory: BalanceSnapshotView[]
  currency: string
}

export function useDashboard() {
  return useQuery({
    queryKey: ['dashboard'],
    queryFn: () => getJson<DashboardSummary>('/api/dashboard'),
    staleTime: 60_000,
  })
}

// ---------------------------------------------------------------------------
// M5: Budgets
// ---------------------------------------------------------------------------

export type Budget = {
  id: string
  householdId: string
  ownerUserId: string | null
  categoryId: string
  categoryName: string | null
  periodMonth: string
  limitMinor: number
  spentMinor: number
  remainingMinor: number
  spentPct: number
  createdAt: string
  updatedAt: string
}

export type UpsertBudgetRequest = {
  categoryId: string
  periodMonth: string
  limitMinor: number
  personal?: boolean
}

export function useBudgets(periodMonth?: string) {
  return useQuery({
    queryKey: ['budgets', periodMonth ?? 'current'],
    queryFn: () => {
      const qs = periodMonth ? `?periodMonth=${periodMonth}` : ''
      return getJson<Budget[]>(`/api/budgets${qs}`)
    },
    staleTime: 30_000,
  })
}

export function useUpsertBudget() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: UpsertBudgetRequest) =>
      postJson<{ id: string }>('/api/budgets', body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['budgets'] }),
  })
}

export function useDeleteBudget(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/budgets/${id}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['budgets'] }),
  })
}

// ---------------------------------------------------------------------------
// M5: Goals
// ---------------------------------------------------------------------------

export type GoalStatus = 'active' | 'paused' | 'achieved' | 'cancelled'

export type Goal = {
  id: string
  householdId: string
  ownerUserId: string | null
  name: string
  targetMinor: number
  targetDate: string | null
  accountId: string | null
  status: GoalStatus
  currentMinor: number
  progressPct: number
  monthsRemaining: number | null
  suggestedMonthlyMinor: number | null
  createdAt: string
  updatedAt: string
}

export type CreateGoalRequest = {
  name: string
  targetMinor: number
  targetDate?: string | null
  accountId?: string | null
  personal?: boolean
}

export type UpdateGoalRequest = {
  name?: string
  targetMinor?: number
  targetDate?: string | null
  accountId?: string | null
  status?: GoalStatus
}

export function useGoals() {
  return useQuery({
    queryKey: ['goals'],
    queryFn: () => getJson<Goal[]>('/api/goals'),
    staleTime: 30_000,
  })
}

export function useCreateGoal() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CreateGoalRequest) =>
      postJson<Goal>('/api/goals', body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['goals'] }),
  })
}

export function useUpdateGoal(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: UpdateGoalRequest) =>
      patchJson<Goal>(`/api/goals/${id}`, body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['goals'] }),
  })
}

export function useDeleteGoal(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/goals/${id}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['goals'] }),
  })
}

// ---------------------------------------------------------------------------
// M5: Recurring rules
// ---------------------------------------------------------------------------

export type RecurringFrequency =
  | 'daily'
  | 'weekly'
  | 'biweekly'
  | 'monthly'
  | 'quarterly'
  | 'yearly'

export type RecurringRule = {
  id: string
  householdId: string
  ownerUserId: string | null
  accountId: string | null
  categoryId: string | null
  name: string
  payee: string | null
  amountMinor: number
  currency: string
  frequency: RecurringFrequency
  nextDue: string
  endDate: string | null
  autoPost: boolean
  isActive: boolean
  createdAt: string
}

export type CreateRecurringRuleRequest = {
  name: string
  amountMinor: number
  currency: string
  frequency: RecurringFrequency
  nextDue: string
  accountId?: string | null
  categoryId?: string | null
  payee?: string
  endDate?: string | null
  autoPost?: boolean
  personal?: boolean
}

export function useRecurringRules() {
  return useQuery({
    queryKey: ['recurring-rules'],
    queryFn: () => getJson<RecurringRule[]>('/api/recurring'),
    staleTime: 30_000,
  })
}

export function useUpcomingBills() {
  return useQuery({
    queryKey: ['recurring-upcoming'],
    queryFn: () => getJson<RecurringRule[]>('/api/recurring/upcoming'),
    staleTime: 60_000,
  })
}

export function useCreateRecurringRule() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: CreateRecurringRuleRequest) =>
      postJson<RecurringRule>('/api/recurring', body),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['recurring-rules'] })
      qc.invalidateQueries({ queryKey: ['recurring-upcoming'] })
    },
  })
}

export function useDeleteRecurringRule(id: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/recurring/${id}`),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['recurring-rules'] })
      qc.invalidateQueries({ queryKey: ['recurring-upcoming'] })
    },
  })
}

// ---------------------------------------------------------------------------
// M5: Steering — safe-to-spend
// ---------------------------------------------------------------------------

export type SafeToSpend = {
  incomeThisMonthMinor: number
  recurringDueThisMonthMinor: number
  goalContributionsMinor: number
  budgetRemainingMinor: number
  safeToSpendMinor: number
  currency: string
}

export function useSafeToSpend() {
  return useQuery({
    queryKey: ['safe-to-spend'],
    queryFn: () => getJson<SafeToSpend>('/api/steering/safe-to-spend'),
    staleTime: 60_000,
  })
}

// ---------------------------------------------------------------------------
// M6: Bank sync
// ---------------------------------------------------------------------------

export type BankConnectionStatus = 'active' | 'expired' | 'revoked' | 'error'

export type BankProviderInfo = {
  id: string
  label: string
  kind: string
  countries: string[]
  requiresRedirect: boolean
}

export type BankConnection = {
  id: string
  provider: string
  externalRef: string
  status: BankConnectionStatus
  consentExpiresAt: string | null
  lastSyncedAt: string | null
  createdAt: string
}

export type SyncJob = {
  id: string
  connectionId: string
  status: 'pending' | 'running' | 'success' | 'error'
  fetchedCount: number
  importedCount: number
  skippedCount: number
  errorMessage: string | null
  startedAt: string
  finishedAt: string | null
}

export function useBankProviders() {
  return useQuery({
    queryKey: ['bank-providers'],
    queryFn: () => getJson<BankProviderInfo[]>('/api/bank-sync/providers'),
    staleTime: 60_000,
  })
}

export function useBankConnections() {
  return useQuery({
    queryKey: ['bank-connections'],
    queryFn: () => getJson<BankConnection[]>('/api/bank-sync/connections'),
    staleTime: 30_000,
  })
}

export function useSyncJobs(connectionId: string) {
  return useQuery({
    queryKey: ['sync-jobs', connectionId],
    queryFn: () => getJson<SyncJob[]>(`/api/bank-sync/connections/${connectionId}/jobs`),
    staleTime: 10_000,
  })
}

export function useLinkBank() {
  return useMutation({
    mutationFn: (provider: string) =>
      postJson<{ redirectUrl: string; state: string }>('/api/bank-sync/link', { provider }),
  })
}

export function useConnectBank() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (body: { provider: string; code: string; state: string }) =>
      postJson<BankConnection>('/api/bank-sync/connect', body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['bank-connections'] }),
  })
}

export function useSyncNow(connectionId: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => postJson<SyncJob>(`/api/bank-sync/connections/${connectionId}/sync`),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['bank-connections'] })
      qc.invalidateQueries({ queryKey: ['sync-jobs', connectionId] })
      qc.invalidateQueries({ queryKey: ['accounts'] })
      qc.invalidateQueries({ queryKey: ['transactions'] })
    },
  })
}

export function useRevokeConnection(connectionId: string) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: () => deleteReq<void>(`/api/bank-sync/connections/${connectionId}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['bank-connections'] }),
  })
}
