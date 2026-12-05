-- M6: Bank sync
-- bank_connections stores aggregator links with AES-256-GCM encrypted tokens.
-- sync_jobs tracks each sync attempt for history and debugging.

CREATE TABLE bank_connections (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id    UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_user_id   UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- Provider identifier, e.g. 'plaid', 'tink', 'truelayer'.
    provider        TEXT NOT NULL CHECK (char_length(provider) BETWEEN 1 AND 50),
    -- Provider-side item/connection reference.
    external_ref    TEXT NOT NULL,
    -- AES-256-GCM encrypted token bundle (access + refresh tokens).
    -- Format: base64(nonce || ciphertext || tag)
    token_enc       TEXT NOT NULL,
    -- 'active' | 'expired' | 'revoked' | 'error'
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'expired', 'revoked', 'error')),
    consent_expires_at TIMESTAMPTZ,
    last_synced_at  TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_bank_connections_household  ON bank_connections(household_id);
CREATE INDEX idx_bank_connections_owner      ON bank_connections(owner_user_id);

CREATE TABLE sync_jobs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    connection_id   UUID NOT NULL REFERENCES bank_connections(id) ON DELETE CASCADE,
    household_id    UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- 'pending' | 'running' | 'success' | 'error'
    status          TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'success', 'error')),
    triggered_by    UUID REFERENCES users(id) ON DELETE SET NULL,
    -- Rows fetched from provider.
    fetched_count   INT NOT NULL DEFAULT 0,
    -- Rows newly written to transactions.
    imported_count  INT NOT NULL DEFAULT 0,
    -- Rows skipped (duplicates).
    skipped_count   INT NOT NULL DEFAULT 0,
    error_message   TEXT,
    started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at     TIMESTAMPTZ
);

CREATE INDEX idx_sync_jobs_connection ON sync_jobs(connection_id, started_at DESC);
