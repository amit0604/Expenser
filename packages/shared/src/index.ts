/**
 * @expenser/shared — API contract types (types only, no runtime code).
 *
 * Conventions:
 * - JSON is camelCase.
 * - Money is an integer count of minor units (cents) serialized as a decimal
 *   STRING (`MoneyMinor`) so values never lose precision in JavaScript.
 *   Never use `number` for money in new contract types. NOTE: the M1–M6 API
 *   currently serializes money as JSON numbers (i64); this package describes
 *   the target contract and the API/web must migrate together.
 * - Identifiers are UUID strings; timestamps are RFC 3339 strings; calendar
 *   dates are `YYYY-MM-DD`; month periods are `YYYY-MM-01`.
 * - Errors use `ErrorEnvelope`.
 */

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

/** UUID string. */
export type Uuid = string

/** RFC 3339 timestamp, e.g. `2026-12-05T11:37:00Z`. */
export type IsoDateTime = string

/** Calendar date, `YYYY-MM-DD`. */
export type IsoDate = string

/** ISO 4217 currency code, e.g. `EUR`. */
export type CurrencyCode = string

/**
 * Signed integer amount in minor units serialized as a base-10 string,
 * e.g. `"-1250"` for -12.50. Matches `^-?\d+$`.
 */
export type MoneyMinor = string

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

export type ApiErrorCode =
  | 'validation_error'
  | 'unauthenticated'
  | 'invalid_credentials'
  | 'forbidden'
  | 'invalid_origin'
  | 'csrf_invalid'
  | 'setup_already_complete'
  | 'not_found'
  | 'rate_limited'
  | 'internal_error'
  // The server may add codes; clients must tolerate unknown values.
  | (string & {})

export type ErrorDetail = {
  code: ApiErrorCode
  /** Safe, user-presentable message. Never contains internal details. */
  message: string
  /** Present for `validation_error`: field name -> message. */
  fields?: Record<string, string>
}

/** Body of every non-2xx JSON response. `429` also sets `Retry-After`. */
export type ErrorEnvelope = {
  error: ErrorDetail
}

// ---------------------------------------------------------------------------
// Health
// ---------------------------------------------------------------------------

export type HealthResponse = {
  status: 'ok'
  service: string
  version: string
}

export type ReadyResponse = {
  status: 'ready' | 'not_ready'
  database: 'up' | 'down' | 'timeout'
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------

export type Role = 'owner' | 'admin' | 'member'

export type User = {
  id: Uuid
  email: string
  displayName: string
  locale: string
  timezone: string
  currency: CurrencyCode
}

export type AuthPayload = {
  user: User
  household: Household
  role: Role
}

export type SetupStatus = {
  needsSetup: boolean
  publicSignupEnabled?: boolean
}

export type SetupRequest = {
  displayName: string
  email: string
  password: string
  householdName: string
  countryCode: string
  baseCurrency: CurrencyCode
  locale: string
  timezone: string
}

/** Public signup uses the same payload shape as first-run setup. */
export type SignupRequest = SetupRequest

export type LoginRequest = {
  email: string
  password: string
}

export type ForgotPasswordRequest = { email: string }

export type ResetPasswordRequest = { token: string; password: string }

export type VerifyEmailRequest = { token: string }

export type ProfileUpdateRequest = {
  displayName?: string
  locale?: string
  timezone?: string
  currency?: CurrencyCode
}

export type TotpStatusResponse = { enabled: boolean }

export type TotpSetupResponse = {
  /** Base32 secret, shown once. */
  secretB32: string
  /** `otpauth://` URI for QR rendering. */
  provisioningUri: string
}

export type TotpEnableRequest = { code: string; secretB32: string }

export type TotpEnableResponse = { recoveryCodes: string[] }

export type TotpDisableRequest = { password: string; code: string }

// ---------------------------------------------------------------------------
// Household
// ---------------------------------------------------------------------------

export type Household = {
  id: Uuid
  name: string
  baseCurrency: CurrencyCode
  countryCode: string | null
}

export type HouseholdMember = {
  id: Uuid
  displayName: string
  email: string | null
  role: Role
  joinedAt: IsoDateTime
}

export type HouseholdUpdateRequest = {
  name?: string
  baseCurrency?: CurrencyCode
  countryCode?: string | null
}

// ---------------------------------------------------------------------------
// Accounts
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
  id: Uuid
  householdId: Uuid
  ownerUserId: Uuid
  visibility: AccountVisibility
  name: string
  type: AccountType
  currency: CurrencyCode
  openingBalanceMinor: MoneyMinor
  balanceMinor: MoneyMinor
  institution: string | null
  last4: string | null
  isArchived: boolean
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type CreateAccountRequest = {
  name: string
  type: AccountType
  currency: CurrencyCode
  openingBalanceMinor?: MoneyMinor
  visibility?: AccountVisibility
  institution?: string
  last4?: string
}

export type UpdateAccountRequest = {
  name?: string
  visibility?: AccountVisibility
  institution?: string
}

// ---------------------------------------------------------------------------
// Transactions
// ---------------------------------------------------------------------------

export type Transaction = {
  id: Uuid
  householdId: Uuid
  accountId: Uuid
  bookedAt: IsoDate
  amountMinor: MoneyMinor
  currency: CurrencyCode
  categoryId: Uuid | null
  payee: string | null
  notes: string | null
  transferGroupId: Uuid | null
  createdBy: Uuid | null
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type TransactionListQuery = {
  accountId?: Uuid
  /** Default 50. */
  limit?: number
  offset?: number
}

export type TransactionListResponse = {
  items: Transaction[]
  total: number
  limit: number
  offset: number
}

export type CreateTransactionRequest = {
  accountId: Uuid
  bookedAt: IsoDate
  amountMinor: MoneyMinor
  currency: CurrencyCode
  categoryId?: Uuid | null
  payee?: string
  notes?: string
}

export type CreateTransferRequest = {
  fromAccountId: Uuid
  toAccountId: Uuid
  bookedAt: IsoDate
  /** Positive amount moved out of `fromAccountId`. */
  amountMinor: MoneyMinor
  currency: CurrencyCode
  notes?: string
}

export type UpdateTransactionRequest = {
  bookedAt?: IsoDate
  amountMinor?: MoneyMinor
  categoryId?: Uuid | null
  payee?: string | null
  notes?: string | null
}

// ---------------------------------------------------------------------------
// Import (CSV)
// ---------------------------------------------------------------------------

export type ImportProfile = {
  id: Uuid
  householdId: Uuid
  name: string
  delimiter: string
  dateFormat: string
  decimalSeparator: string
  /** Logical column name -> zero-based column index. */
  columnMap: Record<string, number>
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type ImportProfileRequest = {
  name: string
  delimiter: string
  dateFormat: string
  decimalSeparator: string
  columnMap: Record<string, number>
}

export type ImportBatchStatus = 'pending' | 'previewing' | 'committed' | 'failed'

export type ImportBatch = {
  id: Uuid
  householdId: Uuid
  accountId: Uuid
  source: string
  filename: string | null
  profileId: Uuid | null
  status: ImportBatchStatus
  rowCount: number
  importedCount: number
  skippedCount: number
  errorMessage: string | null
  createdAt: IsoDateTime
}

export type ImportPreviewRow = {
  row: number
  date: IsoDate | null
  amountMinor: MoneyMinor | null
  payee: string | null
  notes: string | null
  skipped: boolean
  skipReason: string | null
  isDuplicate: boolean
  dedupeHash: string | null
  suggestedCategoryId: Uuid | null
}

export type ImportPreviewResponse = {
  batchId: Uuid
  headers: string[] | null
  rows: ImportPreviewRow[]
  total: number
  skipped: number
  duplicates: number
  importable: number
}

export type ImportCommitRow = {
  date: IsoDate
  amountMinor: MoneyMinor
  currency: CurrencyCode
  payee?: string | null
  notes?: string | null
  categoryId?: Uuid | null
  dedupeHash?: string | null
}

export type ImportCommitRequest = {
  batchId: Uuid
  accountId: Uuid
  rows: ImportCommitRow[]
}

export type ImportCommitResponse = {
  batchId: Uuid
  imported: number
  skippedDuplicates: number
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

export type CategorySpend = {
  categoryId: Uuid | null
  categoryName: string | null
  totalMinor: MoneyMinor
}

export type MonthlyCashFlow = {
  /** `YYYY-MM-01` */
  month: IsoDate
  incomeMinor: MoneyMinor
  expensesMinor: MoneyMinor
}

export type BalanceSnapshot = {
  /** `YYYY-MM-01` */
  month: IsoDate
  balanceMinor: MoneyMinor
}

export type DashboardSummary = {
  netWorthMinor: MoneyMinor
  incomeThisMonthMinor: MoneyMinor
  expensesThisMonthMinor: MoneyMinor
  savingsRatePercent: number | null
  cashFlow: MonthlyCashFlow[]
  spendingByCategory: CategorySpend[]
  balanceHistory: BalanceSnapshot[]
  currency: CurrencyCode
}

export type SafeToSpend = {
  incomeThisMonthMinor: MoneyMinor
  recurringDueThisMonthMinor: MoneyMinor
  goalContributionsMinor: MoneyMinor
  budgetRemainingMinor: MoneyMinor
  safeToSpendMinor: MoneyMinor
  currency: CurrencyCode
}

// ---------------------------------------------------------------------------
// Budgets
// ---------------------------------------------------------------------------

export type Budget = {
  id: Uuid
  householdId: Uuid
  /** `null` = household budget; otherwise personal to that user. */
  ownerUserId: Uuid | null
  categoryId: Uuid
  categoryName: string | null
  /** `YYYY-MM-01` */
  periodMonth: IsoDate
  limitMinor: MoneyMinor
  spentMinor: MoneyMinor
  remainingMinor: MoneyMinor
  spentPct: number
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type UpsertBudgetRequest = {
  categoryId: Uuid
  periodMonth: IsoDate
  limitMinor: MoneyMinor
  personal?: boolean
}

// ---------------------------------------------------------------------------
// Goals
// ---------------------------------------------------------------------------

export type GoalStatus = 'active' | 'paused' | 'achieved' | 'cancelled'

export type Goal = {
  id: Uuid
  householdId: Uuid
  ownerUserId: Uuid | null
  name: string
  targetMinor: MoneyMinor
  targetDate: IsoDate | null
  accountId: Uuid | null
  status: GoalStatus
  currentMinor: MoneyMinor
  progressPct: number
  monthsRemaining: number | null
  suggestedMonthlyMinor: MoneyMinor | null
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type CreateGoalRequest = {
  name: string
  targetMinor: MoneyMinor
  targetDate?: IsoDate | null
  accountId?: Uuid | null
  personal?: boolean
}

export type UpdateGoalRequest = {
  name?: string
  targetMinor?: MoneyMinor
  targetDate?: IsoDate | null
  accountId?: Uuid | null
  status?: GoalStatus
}

// ---------------------------------------------------------------------------
// Recurring
// ---------------------------------------------------------------------------

export type RecurringFrequency =
  | 'daily'
  | 'weekly'
  | 'biweekly'
  | 'monthly'
  | 'quarterly'
  | 'yearly'

export type RecurringRule = {
  id: Uuid
  householdId: Uuid
  ownerUserId: Uuid | null
  accountId: Uuid | null
  categoryId: Uuid | null
  name: string
  payee: string | null
  amountMinor: MoneyMinor
  currency: CurrencyCode
  frequency: RecurringFrequency
  nextDue: IsoDate
  endDate: IsoDate | null
  autoPost: boolean
  isActive: boolean
  createdAt: IsoDateTime
}

export type CreateRecurringRuleRequest = {
  name: string
  amountMinor: MoneyMinor
  currency: CurrencyCode
  frequency: RecurringFrequency
  nextDue: IsoDate
  accountId?: Uuid | null
  categoryId?: Uuid | null
  payee?: string
  endDate?: IsoDate | null
  autoPost?: boolean
  personal?: boolean
}

// ---------------------------------------------------------------------------
// Bank sync
// ---------------------------------------------------------------------------

export type BankConnectionStatus = 'active' | 'expired' | 'revoked' | 'error'

export type BankConnection = {
  id: Uuid
  provider: string
  externalRef: string
  status: BankConnectionStatus
  consentExpiresAt: IsoDateTime | null
  lastSyncedAt: IsoDateTime | null
  createdAt: IsoDateTime
}

export type SyncJobStatus = 'pending' | 'running' | 'success' | 'error'

export type SyncJob = {
  id: Uuid
  connectionId: Uuid
  status: SyncJobStatus
  fetchedCount: number
  importedCount: number
  skippedCount: number
  /** Redacted, user-safe message; never raw provider output. */
  errorMessage: string | null
  startedAt: IsoDateTime
  finishedAt: IsoDateTime | null
}

export type BankLinkRequest = { provider: string }

export type BankLinkResponse = { redirectUrl: string; state: string }

export type BankConnectRequest = {
  provider: string
  code: string
  state: string
}
