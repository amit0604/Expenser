import { useRef, useState } from 'react'
import {
  CheckCircle,
  ChevronDown,
  ChevronUp,
  FileUp,
  History,
  Plus,
  Trash2,
  Upload,
} from 'lucide-react'
import {
  type Account,
  type CommitRowRequest,
  type ImportBatch,
  type ImportProfile,
  type ImportProfileRequest,
  type PreviewResponse,
  type PreviewRow,
  ApiError,
  csrfHeaders,
  useAccounts,
  useCommitImport,
  useCreateImportProfile,
  useDeleteImportProfile,
  useImportBatches,
  useImportProfiles,
} from '../lib/api'
import { Card } from '../components/Card'
import { useMe } from '../lib/api'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const inputClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink placeholder:text-muted/70 focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

const selectClass =
  'w-full rounded-lg border border-line bg-panel px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-growth/30 focus:border-growth transition'

function formatMinor(minor: number, currency: string): string {
  try {
    return new Intl.NumberFormat(undefined, {
      style: 'currency',
      currency,
      minimumFractionDigits: 2,
    }).format(minor / 100)
  } catch {
    return `${(minor / 100).toFixed(2)} ${currency}`
  }
}

const COLUMN_FIELDS = [
  { key: 'date', label: 'Date' },
  { key: 'amount', label: 'Amount (combined)' },
  { key: 'debit', label: 'Debit column' },
  { key: 'credit', label: 'Credit column' },
  { key: 'payee', label: 'Payee' },
  { key: 'description', label: 'Description' },
  { key: 'notes', label: 'Notes' },
] as const

type ColumnField = (typeof COLUMN_FIELDS)[number]['key']

// ---------------------------------------------------------------------------
// Step indicator
// ---------------------------------------------------------------------------

type Step = 'upload' | 'preview' | 'done'

function StepBar({ current }: { current: Step }) {
  const steps: Step[] = ['upload', 'preview', 'done']
  const labels = { upload: '1. Upload', preview: '2. Preview', done: '3. Done' }
  const idx = steps.indexOf(current)
  return (
    <div className="flex items-center gap-0 mb-6">
      {steps.map((s, i) => (
        <div key={s} className="flex items-center">
          <div
            className={[
              'rounded-full px-3 py-1 text-xs font-medium',
              i < idx
                ? 'bg-growth/15 text-growth'
                : i === idx
                  ? 'bg-forest text-ink'
                  : 'bg-canvas-deep text-muted',
            ].join(' ')}
          >
            {labels[s]}
          </div>
          {i < steps.length - 1 && (
            <div className={['w-8 h-px mx-1', i < idx ? 'bg-growth/40' : 'bg-line-strong'].join(' ')} />
          )}
        </div>
      ))}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Upload step
// ---------------------------------------------------------------------------

type UploadStepProps = {
  accounts: Account[]
  profiles: ImportProfile[]
  defaultCurrency: string
  onPreview: (response: PreviewResponse, accountId: string, currency: string) => void
}

function UploadStep({ accounts, profiles, defaultCurrency, onPreview }: UploadStepProps) {
  const fileRef = useRef<HTMLInputElement>(null)
  const [file, setFile] = useState<File | null>(null)
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? '')
  const [profileId, setProfileId] = useState('')
  const [delimiter, setDelimiter] = useState(',')
  const [dateFormat, setDateFormat] = useState('%Y-%m-%d')
  const [decimalSeparator, setDecimalSeparator] = useState('.')
  const [hasHeader, setHasHeader] = useState(true)
  const [columnMap, setColumnMap] = useState<Partial<Record<ColumnField, string>>>({})
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')

  const selectedAccount = accounts.find((a) => a.id === accountId)

  function handleProfileChange(pid: string) {
    setProfileId(pid)
    if (!pid) return
    const p = profiles.find((pr) => pr.id === pid)
    if (!p) return
    setDelimiter(p.delimiter)
    setDateFormat(p.dateFormat)
    setDecimalSeparator(p.decimalSeparator)
    // Restore column map from profile
    const cm: Partial<Record<ColumnField, string>> = {}
    for (const f of COLUMN_FIELDS) {
      const idx = p.columnMap[f.key]
      if (idx != null) cm[f.key] = String(idx)
    }
    setColumnMap(cm)
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    setError('')
    if (!file) { setError('Select a file first.'); return }
    if (!accountId) { setError('Select an account.'); return }

    const formData = new FormData()
    formData.append('file', file)
    formData.append('account_id', accountId)
    if (profileId) formData.append('profile_id', profileId)
    formData.append('delimiter', delimiter)
    formData.append('date_format', dateFormat)
    formData.append('decimal_separator', decimalSeparator)
    formData.append('has_header', hasHeader ? 'true' : 'false')

    // Build column_map JSON
    const colObj: Record<string, number> = {}
    for (const [k, v] of Object.entries(columnMap)) {
      const n = parseInt(v as string)
      if (!isNaN(n)) colObj[k] = n
    }
    formData.append('column_map', JSON.stringify(colObj))

    setLoading(true)
    try {
      const res = await fetch('/api/imports/preview', {
        method: 'POST',
        credentials: 'same-origin',
        headers: csrfHeaders(),
        body: formData,
      })
      const data = await res.json()
      if (!res.ok) {
        setError(data.message ?? 'Upload failed.')
        return
      }
      onPreview(data as PreviewResponse, accountId, selectedAccount?.currency ?? defaultCurrency)
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unknown error')
    } finally {
      setLoading(false)
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-5">
      {error && (
        <div className="rounded-lg border border-danger/25 bg-danger/5 px-4 py-3 text-sm text-danger">
          {error}
        </div>
      )}

      {/* File picker */}
      <div
        onClick={() => fileRef.current?.click()}
        className={[
          'flex flex-col items-center justify-center gap-3 rounded-xl border-2 border-dashed p-8 cursor-pointer transition',
          file ? 'border-growth/40 bg-growth/5' : 'border-line hover:border-line-strong bg-canvas-deep/60',
        ].join(' ')}
      >
        <input
          ref={fileRef}
          type="file"
          accept=".csv,.tsv,.txt"
          className="hidden"
          onChange={(e) => setFile(e.target.files?.[0] ?? null)}
        />
        <FileUp className={file ? 'h-6 w-6 text-growth' : 'h-6 w-6 text-muted'} />
        {file ? (
          <div className="text-center">
            <p className="text-sm font-medium text-growth">{file.name}</p>
            <p className="text-xs text-muted">{(file.size / 1024).toFixed(1)} KB · click to change</p>
          </div>
        ) : (
          <div className="text-center">
            <p className="text-sm font-medium text-ink/80">Drop a CSV or TSV file here</p>
            <p className="text-xs text-muted">or click to browse · max 10 MB</p>
          </div>
        )}
      </div>

      <div className="grid grid-cols-2 gap-4">
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1">Account</label>
          <select className={selectClass} value={accountId} onChange={(e) => setAccountId(e.target.value)} required>
            {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
          </select>
        </div>
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1">Saved profile (optional)</label>
          <select className={selectClass} value={profileId} onChange={(e) => handleProfileChange(e.target.value)}>
            <option value="">— none —</option>
            {profiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        </div>
      </div>

      <div className="grid grid-cols-3 gap-4">
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1">Delimiter</label>
          <select className={selectClass} value={delimiter} onChange={(e) => setDelimiter(e.target.value)}>
            <option value=",">Comma (,)</option>
            <option value=";">Semicolon (;)</option>
            <option value={'\t'}>Tab</option>
          </select>
        </div>
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1">Date format</label>
          <input className={inputClass} value={dateFormat} onChange={(e) => setDateFormat(e.target.value)} placeholder="%Y-%m-%d" />
        </div>
        <div>
          <label className="block text-xs font-medium text-ink/80 mb-1">Decimal separator</label>
          <select className={selectClass} value={decimalSeparator} onChange={(e) => setDecimalSeparator(e.target.value)}>
            <option value=".">Period (.)</option>
            <option value=",">Comma (,)</option>
          </select>
        </div>
      </div>

      <div className="flex items-center gap-2">
        <input
          id="has-header"
          type="checkbox"
          checked={hasHeader}
          onChange={(e) => setHasHeader(e.target.checked)}
          className="rounded border-line bg-panel text-growth"
        />
        <label htmlFor="has-header" className="text-xs text-ink/80">First row is a header</label>
      </div>

      {/* Column mapping */}
      <div>
        <p className="text-xs font-semibold uppercase tracking-widest text-muted mb-3">
          Column mapping <span className="text-muted font-normal normal-case">(0-based index)</span>
        </p>
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
          {COLUMN_FIELDS.map((f) => (
            <div key={f.key}>
              <label className="block text-xs font-medium text-muted mb-1">{f.label}</label>
              <input
                className={inputClass}
                type="number"
                min={0}
                value={columnMap[f.key] ?? ''}
                onChange={(e) => setColumnMap((prev) => ({
                  ...prev,
                  [f.key]: e.target.value,
                }))}
                placeholder="col index"
              />
            </div>
          ))}
        </div>
      </div>

      <button
        type="submit"
        disabled={loading || !file}
        className="w-full rounded-xl bg-forest py-3 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 disabled:cursor-not-allowed transition"
      >
        {loading ? 'Parsing…' : 'Preview import'}
      </button>
    </form>
  )
}

// ---------------------------------------------------------------------------
// Preview step
// ---------------------------------------------------------------------------

function PreviewRowItem({ row, currency, selected, onToggle }: {
  row: PreviewRow
  currency: string
  selected: boolean
  onToggle: () => void
}) {
  const isNegative = (row.amountMinor ?? 0) < 0
  const disabled = row.skipped || row.isDuplicate

  return (
    <div className={[
      'flex items-center gap-3 py-2.5 border-b border-line last:border-0',
      disabled ? 'opacity-40' : '',
    ].join(' ')}>
      <input
        type="checkbox"
        checked={selected && !disabled}
        disabled={disabled}
        onChange={onToggle}
        className="rounded border-line bg-panel text-growth disabled:cursor-not-allowed"
      />
      <div className="flex-1 min-w-0 text-xs">
        <div className="flex items-center gap-2">
          <span className="font-medium text-ink">{row.payee ?? '—'}</span>
          {row.isDuplicate && <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-300">duplicate</span>}
          {row.skipped && <span className="rounded bg-red-500/20 px-1.5 py-0.5 text-[10px] text-danger">{row.skipReason ?? 'skipped'}</span>}
        </div>
        <p className="text-muted mt-0.5">{row.date ?? '?'}{row.notes ? ` · ${row.notes}` : ''}</p>
      </div>
      {row.amountMinor != null && (
        <span className={`text-xs font-semibold tabular-nums ${isNegative ? 'text-danger' : 'text-growth'}`}>
          {formatMinor(row.amountMinor, currency)}
        </span>
      )}
    </div>
  )
}

type PreviewStepProps = {
  preview: PreviewResponse
  accountId: string
  currency: string
  onDone: (result: { imported: number }) => void
  onBack: () => void
}

function PreviewStep({ preview, accountId, currency, onDone, onBack }: PreviewStepProps) {
  const commit = useCommitImport()
  const importable = preview.rows.filter((r) => !r.skipped && !r.isDuplicate)
  const [selected, setSelected] = useState<Set<number>>(() => new Set(importable.map((_, i) => preview.rows.indexOf(importable[i]))))
  const [error, setError] = useState('')

  function toggleAll() {
    if (selected.size === importable.length) {
      setSelected(new Set())
    } else {
      setSelected(new Set(importable.map((r) => preview.rows.indexOf(r))))
    }
  }

  async function handleCommit() {
    setError('')
    const rows: CommitRowRequest[] = Array.from(selected)
      .map((i) => preview.rows[i])
      .filter((r) => r.date && r.amountMinor != null)
      .map((r) => ({
        date: r.date!,
        amountMinor: r.amountMinor!,
        currency,
        payee: r.payee,
        notes: r.notes,
        categoryId: r.suggestedCategoryId,
        dedupeHash: r.dedupeHash,
      }))

    try {
      const res = await commit.mutateAsync({
        batchId: preview.batchId,
        accountId,
        rows,
      })
      onDone({ imported: res.imported })
    } catch (err) {
      if (err instanceof ApiError) setError(err.message)
    }
  }

  return (
    <div className="space-y-4">
      {/* Stats */}
      <div className="grid grid-cols-4 gap-3">
        {[
          { label: 'Total rows', value: preview.total },
          { label: 'Skipped', value: preview.skipped },
          { label: 'Duplicates', value: preview.duplicates },
          { label: 'Importable', value: preview.importable, highlight: true },
        ].map((s) => (
          <div key={s.label} className="rounded-xl border border-line bg-panel p-3 text-center">
            <p className={`text-lg font-semibold ${s.highlight ? 'text-growth' : 'text-ink'}`}>{s.value}</p>
            <p className="text-[11px] text-muted">{s.label}</p>
          </div>
        ))}
      </div>

      {error && (
        <div className="rounded-lg border border-danger/25 bg-danger/5 px-4 py-3 text-sm text-danger">
          {error}
        </div>
      )}

      {/* Headers */}
      {preview.headers && (
        <div className="rounded-lg border border-line bg-canvas-deep/60 px-3 py-2 text-xs text-muted">
          <span className="font-medium text-ink/80">Headers: </span>
          {preview.headers.join(' · ')}
        </div>
      )}

      {/* Row list */}
      <Card className="max-h-96 overflow-y-auto">
        <div className="flex items-center justify-between mb-2">
          <span className="text-xs font-medium text-muted">{selected.size} of {importable.length} selected</span>
          <button onClick={toggleAll} className="text-xs text-growth hover:text-growth transition">
            {selected.size === importable.length ? 'Deselect all' : 'Select all'}
          </button>
        </div>
        {preview.rows.map((row, i) => (
          <PreviewRowItem
            key={i}
            row={row}
            currency={currency}
            selected={selected.has(i)}
            onToggle={() => setSelected((s) => {
              const next = new Set(s)
              if (next.has(i)) next.delete(i)
              else next.add(i)
              return next
            })}
          />
        ))}
      </Card>

      <div className="flex gap-3">
        <button
          onClick={onBack}
          className="flex-1 rounded-xl border border-line py-2.5 text-sm font-medium text-ink/80 hover:bg-forest/5 transition"
        >
          Back
        </button>
        <button
          onClick={handleCommit}
          disabled={commit.isPending || selected.size === 0}
          className="flex-1 rounded-xl bg-forest py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 disabled:cursor-not-allowed transition"
        >
          {commit.isPending ? 'Importing…' : `Import ${selected.size} rows`}
        </button>
      </div>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Done step
// ---------------------------------------------------------------------------

function DoneStep({ imported, onReset }: { imported: number; onReset: () => void }) {
  return (
    <div className="text-center py-8 space-y-4">
      <CheckCircle className="h-12 w-12 text-growth mx-auto" />
      <div>
        <p className="text-xl font-semibold text-ink">{imported} transactions imported</p>
        <p className="mt-1 text-sm text-muted">They are now visible in the Transactions ledger.</p>
      </div>
      <button
        onClick={onReset}
        className="inline-flex items-center gap-2 rounded-xl bg-forest px-6 py-2.5 text-sm font-semibold text-canvas hover:bg-forest-deep transition"
      >
        <Upload className="h-4 w-4" />
        Import another file
      </button>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Profile manager panel
// ---------------------------------------------------------------------------

function ProfileManager({ profiles }: { profiles: ImportProfile[] }) {
  const createProfile = useCreateImportProfile()
  const [showForm, setShowForm] = useState(false)
  const [formData, setFormData] = useState<ImportProfileRequest>({
    name: '',
    delimiter: ',',
    dateFormat: '%Y-%m-%d',
    decimalSeparator: '.',
    columnMap: {},
  })
  const [columnMap, setColumnMap] = useState<Partial<Record<ColumnField, string>>>({})
  const [expanded, setExpanded] = useState(false)

  async function handleSave(e: React.FormEvent) {
    e.preventDefault()
    const cm: Record<string, number> = {}
    for (const [k, v] of Object.entries(columnMap)) {
      const n = parseInt(v as string)
      if (!isNaN(n)) cm[k] = n
    }
    await createProfile.mutateAsync({ ...formData, columnMap: cm })
    setShowForm(false)
  }

  return (
    <div className="rounded-2xl border border-line bg-panel">
      <button
        onClick={() => setExpanded((x) => !x)}
        className="flex w-full items-center justify-between px-5 py-4 text-sm font-medium text-ink hover:text-ink transition"
      >
        <span>Saved import profiles ({profiles.length})</span>
        {expanded ? <ChevronUp className="h-4 w-4 text-muted" /> : <ChevronDown className="h-4 w-4 text-muted" />}
      </button>

      {expanded && (
        <div className="border-t border-line px-5 pb-5 pt-4 space-y-3">
          {profiles.length === 0 && (
            <p className="text-xs text-muted">No saved profiles. Create one to reuse column mappings for the same bank.</p>
          )}
          {profiles.map((p) => (
            <ProfileRow key={p.id} profile={p} />
          ))}
          {!showForm && (
            <button
              onClick={() => setShowForm(true)}
              className="inline-flex items-center gap-1.5 text-xs text-growth hover:text-growth transition"
            >
              <Plus className="h-3.5 w-3.5" />
              New profile
            </button>
          )}
          {showForm && (
            <form onSubmit={handleSave} className="space-y-3 rounded-xl border border-line p-4">
              <div>
                <label className="block text-xs font-medium text-ink/80 mb-1">Name</label>
                <input className={inputClass} value={formData.name} onChange={(e) => setFormData((f) => ({ ...f, name: e.target.value }))} placeholder="e.g. Chase CSV" required />
              </div>
              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="block text-xs font-medium text-ink/80 mb-1">Delimiter</label>
                  <select className={selectClass} value={formData.delimiter} onChange={(e) => setFormData((f) => ({ ...f, delimiter: e.target.value }))}>
                    <option value=",">Comma</option>
                    <option value=";">Semicolon</option>
                    <option value={'\t'}>Tab</option>
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-medium text-ink/80 mb-1">Date format</label>
                  <input className={inputClass} value={formData.dateFormat} onChange={(e) => setFormData((f) => ({ ...f, dateFormat: e.target.value }))} />
                </div>
                <div>
                  <label className="block text-xs font-medium text-ink/80 mb-1">Decimal sep.</label>
                  <select className={selectClass} value={formData.decimalSeparator} onChange={(e) => setFormData((f) => ({ ...f, decimalSeparator: e.target.value }))}>
                    <option value=".">.</option>
                    <option value=",">,</option>
                  </select>
                </div>
              </div>
              <div className="grid grid-cols-3 gap-2">
                {COLUMN_FIELDS.map((f) => (
                  <div key={f.key}>
                    <label className="block text-[11px] text-muted mb-0.5">{f.label}</label>
                    <input className={inputClass} type="number" min={0} value={columnMap[f.key] ?? ''} onChange={(e) => setColumnMap((p) => ({ ...p, [f.key]: e.target.value }))} placeholder="idx" />
                  </div>
                ))}
              </div>
              <div className="flex gap-2">
                <button type="button" onClick={() => setShowForm(false)} className="flex-1 rounded-lg border border-line py-1.5 text-xs text-muted hover:bg-forest/5 transition">Cancel</button>
                <button type="submit" disabled={createProfile.isPending} className="flex-1 rounded-lg bg-forest py-1.5 text-xs font-semibold text-canvas hover:bg-forest-deep disabled:opacity-50 transition">
                  {createProfile.isPending ? 'Saving…' : 'Save'}
                </button>
              </div>
            </form>
          )}
        </div>
      )}
    </div>
  )
}

function ProfileRow({ profile }: { profile: ImportProfile }) {
  const del = useDeleteImportProfile(profile.id)
  return (
    <div className="flex items-center justify-between rounded-lg border border-line bg-canvas-deep/60 px-3 py-2">
      <div>
        <p className="text-xs font-medium text-ink">{profile.name}</p>
        <p className="text-[11px] text-muted">
          {profile.delimiter === '\t' ? 'tab' : profile.delimiter} · {profile.dateFormat} · {profile.decimalSeparator}
        </p>
      </div>
      <button
        onClick={() => del.mutate()}
        disabled={del.isPending}
        className="p-1 text-muted hover:text-danger transition disabled:opacity-40"
      >
        <Trash2 className="h-3.5 w-3.5" />
      </button>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Batch history
// ---------------------------------------------------------------------------

function BatchHistory({ batches }: { batches: ImportBatch[] }) {
  const [expanded, setExpanded] = useState(false)
  const statusColors: Record<string, string> = {
    committed: 'text-growth',
    previewing: 'text-sky-300',
    failed: 'text-danger',
    pending: 'text-muted',
  }

  return (
    <div className="rounded-2xl border border-line bg-panel">
      <button
        onClick={() => setExpanded((x) => !x)}
        className="flex w-full items-center justify-between px-5 py-4 text-sm font-medium text-ink hover:text-ink transition"
      >
        <span className="flex items-center gap-2"><History className="h-4 w-4 text-muted" /> Import history ({batches.length})</span>
        {expanded ? <ChevronUp className="h-4 w-4 text-muted" /> : <ChevronDown className="h-4 w-4 text-muted" />}
      </button>
      {expanded && (
        <div className="border-t border-line divide-y divide-line">
          {batches.length === 0 && (
            <p className="px-5 py-3 text-xs text-muted">No imports yet.</p>
          )}
          {batches.map((b) => (
            <div key={b.id} className="flex items-center justify-between px-5 py-3 text-xs">
              <div>
                <p className="font-medium text-ink">{b.filename ?? 'Unnamed upload'}</p>
                <p className="text-muted mt-0.5">{new Date(b.createdAt).toLocaleString()}</p>
              </div>
              <div className="text-right">
                <p className={`font-medium capitalize ${statusColors[b.status] ?? 'text-muted'}`}>{b.status}</p>
                {b.status === 'committed' && (
                  <p className="text-muted">{b.importedCount} imported · {b.skippedCount} skipped</p>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

export function ImportsPage() {
  const { data: auth } = useMe()
  const { data: accounts } = useAccounts()
  const { data: profiles } = useImportProfiles()
  const { data: batches } = useImportBatches()

  const [step, setStep] = useState<Step>('upload')
  const [preview, setPreview] = useState<PreviewResponse | null>(null)
  const [previewAccountId, setPreviewAccountId] = useState('')
  const [previewCurrency, setPreviewCurrency] = useState('ILS')
  const [importedCount, setImportedCount] = useState(0)

  function handlePreview(response: PreviewResponse, accountId: string, currency: string) {
    setPreview(response)
    setPreviewAccountId(accountId)
    setPreviewCurrency(currency)
    setStep('preview')
  }

  function handleDone(result: { imported: number }) {
    setImportedCount(result.imported)
    setStep('done')
  }

  function handleReset() {
    setStep('upload')
    setPreview(null)
  }

  const myAccounts = accounts?.filter((a) => a.ownerUserId === auth?.user.id) ?? []

  return (
    <div>
      <div className="mb-8">
        <p className="text-xs font-medium uppercase tracking-[0.2em] text-growth">
          Imports
        </p>
        <h1 className="mt-1 text-3xl font-semibold tracking-tight text-ink">
          CSV / TSV import
        </h1>
        <p className="mt-2 text-sm text-muted">
          Upload a bank export, map columns, preview rows, and commit atomically with duplicate detection.
        </p>
      </div>

      <div className="grid gap-6 lg:grid-cols-3">
        {/* Main flow */}
        <div className="lg:col-span-2 space-y-4">
          <Card>
            <StepBar current={step} />

            {step === 'upload' && accounts && (
              <UploadStep
                accounts={myAccounts.length > 0 ? myAccounts : (accounts ?? [])}
                profiles={profiles ?? []}
                defaultCurrency={auth?.household.baseCurrency ?? 'ILS'}
                onPreview={handlePreview}
              />
            )}

            {step === 'preview' && preview && (
              <PreviewStep
                preview={preview}
                accountId={previewAccountId}
                currency={previewCurrency}
                onDone={handleDone}
                onBack={handleReset}
              />
            )}

            {step === 'done' && (
              <DoneStep imported={importedCount} onReset={handleReset} />
            )}

            {(!accounts || accounts.length === 0) && step === 'upload' && (
              <div className="py-6 text-center">
                <p className="text-sm text-muted">Create an account first before importing transactions.</p>
              </div>
            )}
          </Card>
        </div>

        {/* Side panels */}
        <div className="space-y-4">
          <ProfileManager profiles={profiles ?? []} />
          <BatchHistory batches={batches ?? []} />
        </div>
      </div>
    </div>
  )
}
