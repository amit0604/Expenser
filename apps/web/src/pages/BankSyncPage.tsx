import { useEffect, useState } from 'react'
import {
  useBankConnections,
  useBankProviders,
  useSyncJobs,
  useSyncNow,
  useRevokeConnection,
  useLinkBank,
  useConnectBank,
  type BankConnection,
  type SyncJob,
} from '../lib/api'

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const STATUS_STYLES: Record<string, { bg: string; border: string; text: string }> = {
  active:  { bg: '#f0fdf4', border: '#86efac', text: '#166534' },
  expired: { bg: '#fffbeb', border: '#fcd34d', text: '#92400e' },
  revoked: { bg: '#f9fafb', border: '#d1d5db', text: '#6b7280' },
  error:   { bg: '#fef2f2', border: '#fca5a5', text: '#991b1b' },
}

function StatusBadge({ status }: { status: string }) {
  const s = STATUS_STYLES[status] ?? STATUS_STYLES.error
  return (
    <span style={{ fontSize: 11, background: s.bg, border: `1px solid ${s.border}`, borderRadius: 10, padding: '1px 8px', color: s.text, textTransform: 'capitalize' }}>
      {status}
    </span>
  )
}

function reltime(iso: string | null) {
  if (!iso) return '—'
  const d = new Date(iso)
  const diff = Date.now() - d.getTime()
  const mins = Math.floor(diff / 60_000)
  if (mins < 60) return `${mins}m ago`
  const hrs = Math.floor(mins / 60)
  if (hrs < 24) return `${hrs}h ago`
  return d.toLocaleDateString()
}

// ---------------------------------------------------------------------------
// Sync history panel
// ---------------------------------------------------------------------------

function SyncHistoryPanel({ conn, onClose }: { conn: BankConnection; onClose: () => void }) {
  const { data: jobs, isLoading } = useSyncJobs(conn.id)

  return (
    <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.3)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 50 }}>
      <div style={{ background: '#fff', borderRadius: 8, padding: 24, minWidth: 500, maxWidth: 600, maxHeight: '80vh', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <h2 style={{ margin: 0, fontSize: 18 }}>Sync history — {conn.provider}</h2>
          <button onClick={onClose} style={{ background: 'none', border: 'none', fontSize: 20, cursor: 'pointer', color: '#57606a' }}>×</button>
        </div>
        {isLoading && <p style={{ color: '#57606a' }}>Loading…</p>}
        {jobs && jobs.length === 0 && <p style={{ color: '#57606a', fontSize: 14 }}>No syncs yet.</p>}
        {jobs && jobs.length > 0 && (
          <div style={{ overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 8 }}>
            {jobs.map(j => (
              <SyncJobRow key={j.id} job={j} />
            ))}
          </div>
        )}
      </div>
    </div>
  )
}

function SyncJobRow({ job }: { job: SyncJob }) {
  const statusColor = job.status === 'success' ? '#166534' : job.status === 'error' ? '#991b1b' : '#57606a'
  return (
    <div style={{ padding: '12px 14px', border: '1px solid #e5e7eb', borderRadius: 6, fontSize: 13 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 4 }}>
        <span style={{ fontWeight: 600, color: statusColor, textTransform: 'capitalize' }}>{job.status}</span>
        <span style={{ color: '#57606a' }}>{reltime(job.startedAt)}</span>
      </div>
      <div style={{ color: '#57606a', display: 'flex', gap: 16 }}>
        <span>Fetched: {job.fetchedCount}</span>
        <span>Imported: {job.importedCount}</span>
        <span>Skipped: {job.skippedCount}</span>
      </div>
      {job.errorMessage && <p style={{ margin: '4px 0 0', color: '#ef4444' }}>{job.errorMessage}</p>}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Connection card
// ---------------------------------------------------------------------------

function ConnectionCard({ conn, onHistory }: { conn: BankConnection; onHistory: () => void }) {
  const syncNow = useSyncNow(conn.id)
  const revoke = useRevokeConnection(conn.id)

  return (
    <div style={{ background: '#fff', border: '1px solid #e5e7eb', borderRadius: 8, padding: 20 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', gap: 8 }}>
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
            <span style={{ fontWeight: 600, fontSize: 16, textTransform: 'capitalize' }}>{conn.provider}</span>
            <StatusBadge status={conn.status} />
          </div>
          <div style={{ fontSize: 13, color: '#57606a', display: 'flex', gap: 16, flexWrap: 'wrap' }}>
            <span>Ref: <code style={{ fontSize: 12, background: '#f7f8fa', padding: '1px 5px', borderRadius: 3 }}>{conn.externalRef.slice(0, 20)}…</code></span>
            <span>Last synced: {reltime(conn.lastSyncedAt)}</span>
            {conn.consentExpiresAt && <span>Consent expires: {new Date(conn.consentExpiresAt).toLocaleDateString()}</span>}
          </div>
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          <button
            onClick={onHistory}
            style={{ padding: '5px 12px', border: '1px solid #e5e7eb', borderRadius: 4, background: '#fff', cursor: 'pointer', fontSize: 13 }}
          >
            History
          </button>
          <button
            onClick={() => syncNow.mutate()}
            disabled={syncNow.isPending || conn.status !== 'active'}
            style={{ padding: '5px 12px', border: '1px solid #93c5fd', borderRadius: 4, background: '#eff6ff', color: '#1d4ed8', cursor: 'pointer', fontSize: 13, opacity: conn.status !== 'active' ? 0.5 : 1 }}
          >
            {syncNow.isPending ? 'Syncing…' : 'Sync now'}
          </button>
          <button
            onClick={() => { if (confirm('Disconnect this bank account?')) revoke.mutate() }}
            disabled={revoke.isPending}
            style={{ padding: '5px 12px', border: '1px solid #fca5a5', borderRadius: 4, background: '#fff', color: '#ef4444', cursor: 'pointer', fontSize: 13 }}
          >
            Disconnect
          </button>
        </div>
      </div>
      {syncNow.isError && <p style={{ color: '#ef4444', fontSize: 13, marginTop: 8 }}>Sync failed. Check connection status.</p>}
      {syncNow.isSuccess && <p style={{ color: '#166534', fontSize: 13, marginTop: 8 }}>Sync complete! Imported {(syncNow.data as SyncJob).importedCount} transactions.</p>}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Connect modal
// ---------------------------------------------------------------------------

function ConnectModal({ onClose }: { onClose: () => void }) {
  const { data: providers = [], isLoading } = useBankProviders()
  const [provider, setProvider] = useState('')
  const link = useLinkBank()
  const connect = useConnectBank()

  useEffect(() => {
    if (!provider && providers.length > 0) {
      setProvider(providers[0].id)
    }
  }, [providers, provider])

  function handleConnect(e: React.FormEvent) {
    e.preventDefault()
    const meta = providers.find((p) => p.id === provider)
    link.mutate(provider, {
      onSuccess: (data) => {
        if (meta?.requiresRedirect) {
          window.location.assign(data.redirectUrl)
          return
        }
        // Stub: redirect URL already carries code+state — complete without leaving the SPA.
        const url = new URL(data.redirectUrl)
        const code = url.searchParams.get('code') ?? ''
        const state = url.searchParams.get('state') ?? data.state
        connect.mutate(
          { provider, code, state },
          {
            onSuccess: () => onClose(),
          },
        )
      },
    })
  }

  return (
    <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.3)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 50 }}>
      <form onSubmit={handleConnect} style={{ background: '#fff', borderRadius: 8, padding: 24, minWidth: 360, display: 'flex', flexDirection: 'column', gap: 14 }}>
        <h2 style={{ margin: 0, fontSize: 18 }}>Connect a bank</h2>
        <p style={{ margin: 0, fontSize: 13, color: '#57606a' }}>
          First live region is <strong>Israel (IL)</strong> via Salt Edge when credentials are configured.
          Demo mode stays available for local testing.
        </p>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 14 }}>
          Provider
          <select
            value={provider}
            onChange={(e) => setProvider(e.target.value)}
            disabled={isLoading || providers.length === 0}
            style={{ padding: '6px 8px', border: '1px solid #e5e7eb', borderRadius: 4 }}
          >
            {providers.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>
        </label>
        {(link.isError || connect.isError) && (
          <p style={{ color: '#ef4444', margin: 0, fontSize: 13 }}>Connection failed. Try again.</p>
        )}
        {providers.length === 0 && !isLoading && (
          <p style={{ color: '#92400e', margin: 0, fontSize: 13 }}>
            No providers enabled. Set <code>ENABLE_DEMO_BANK_PROVIDER=true</code> and/or Salt Edge secrets.
          </p>
        )}
        <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
          <button type="button" onClick={onClose} style={{ padding: '6px 14px', border: '1px solid #e5e7eb', borderRadius: 4, background: '#fff', cursor: 'pointer' }}>Cancel</button>
          <button
            type="submit"
            disabled={link.isPending || connect.isPending || !provider}
            style={{ padding: '6px 14px', background: '#3b82d4', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer' }}
          >
            {link.isPending || connect.isPending ? 'Connecting…' : 'Connect'}
          </button>
        </div>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

export function BankSyncPage() {
  const { data: connections, isLoading, error } = useBankConnections()
  const { data: providers = [] } = useBankProviders()
  const connect = useConnectBank()
  const [showConnect, setShowConnect] = useState(false)
  const [historyConn, setHistoryConn] = useState<BankConnection | null>(null)
  const [oauthNote, setOauthNote] = useState<string | null>(null)

  // Complete Salt Edge (or other redirect) return: /bank-sync?code=&state=&provider=
  useEffect(() => {
    const params = new URLSearchParams(window.location.search)
    const code = params.get('code')
    const state = params.get('state')
    const provider = params.get('provider') ?? 'saltedge'
    if (!code || !state) return
    connect.mutate(
      { provider, code, state },
      {
        onSuccess: () => {
          setOauthNote('Bank connected.')
          window.history.replaceState({}, '', '/bank-sync')
        },
        onError: () => {
          setOauthNote('Could not finish bank linking. Try again.')
          window.history.replaceState({}, '', '/bank-sync')
        },
      },
    )
  }, [])

  const hasLive = providers.some((p) => p.kind === 'aggregator')

  return (
    <div style={{ padding: '24px 32px', maxWidth: 820 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 24 }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 24, fontWeight: 700 }}>Bank sync</h1>
          <p style={{ margin: '4px 0 0', color: '#57606a', fontSize: 14 }}>Connect your bank accounts to automatically import transactions</p>
        </div>
        <button
          onClick={() => setShowConnect(true)}
          style={{ padding: '7px 16px', background: '#3b82d4', color: '#fff', border: 'none', borderRadius: 4, cursor: 'pointer', fontSize: 14 }}
        >
          + Connect bank
        </button>
      </div>

      <div style={{ background: '#fffbeb', border: '1px solid #fcd34d', borderRadius: 6, padding: '10px 14px', marginBottom: 20, fontSize: 13, color: '#92400e' }}>
        <strong>Wave 2:</strong> First region is <strong>IL</strong> via <strong>Salt Edge</strong>
        {hasLive ? ' (credentials detected).' : ' — add SALT_EDGE_APP_ID / SALT_EDGE_SECRET to enable live linking.'}
        {' '}Demo stub remains for local/CI. See <code>docs/bank-providers.md</code>.
      </div>
      {oauthNote && (
        <div style={{ background: '#eff6ff', border: '1px solid #93c5fd', borderRadius: 6, padding: '10px 14px', marginBottom: 20, fontSize: 13 }}>
          {oauthNote}
        </div>
      )}

      {isLoading && <p style={{ color: '#57606a' }}>Loading…</p>}
      {error && <p style={{ color: '#ef4444' }}>Failed to load connections.</p>}

      {connections && connections.length === 0 && (
        <div style={{ padding: 40, textAlign: 'center', color: '#57606a', border: '1px dashed #e5e7eb', borderRadius: 8 }}>
          No bank connections yet. Connect a bank to start importing transactions automatically.
        </div>
      )}

      <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        {connections?.map(c => (
          <ConnectionCard key={c.id} conn={c} onHistory={() => setHistoryConn(c)} />
        ))}
      </div>

      {showConnect && (
        <ConnectModal onClose={() => { setShowConnect(false) }} />
      )}
      {historyConn && (
        <SyncHistoryPanel conn={historyConn} onClose={() => setHistoryConn(null)} />
      )}
    </div>
  )
}
