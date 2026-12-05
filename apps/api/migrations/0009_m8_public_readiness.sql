-- M8 public readiness: email lifecycle + RLS-ready household isolation + sync idempotency.

-- ---------------------------------------------------------------------------
-- Email verification / password reset
-- ---------------------------------------------------------------------------

ALTER TABLE users
    ADD COLUMN email_verified_at TIMESTAMPTZ;

CREATE TABLE email_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- 'verify_email' | 'reset_password'
    purpose TEXT NOT NULL,
    -- SHA-256 of the opaque token presented by the client.
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT email_tokens_purpose_valid CHECK (
        purpose IN ('verify_email', 'reset_password')
    )
);

CREATE INDEX email_tokens_user_purpose_idx
    ON email_tokens (user_id, purpose)
    WHERE consumed_at IS NULL;

-- ---------------------------------------------------------------------------
-- Bank sync idempotency (external ids scoped to a connection)
-- ---------------------------------------------------------------------------

ALTER TABLE transactions
    ADD COLUMN IF NOT EXISTS bank_connection_id UUID REFERENCES bank_connections(id) ON DELETE SET NULL;

CREATE UNIQUE INDEX IF NOT EXISTS transactions_connection_external_id_uidx
    ON transactions (bank_connection_id, external_id)
    WHERE bank_connection_id IS NOT NULL AND external_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- RLS-ready policies. When app.household_id is unset, rows remain visible so
-- today's app path keeps working. set_config(..., true) inside a transaction
-- activates isolation (see household_rls.rs).
-- ---------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION app_household_id() RETURNS uuid
LANGUAGE sql STABLE AS $$
    SELECT NULLIF(current_setting('app.household_id', true), '')::uuid
$$;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'accounts',
        'categories',
        'transactions',
        'import_batches',
        'import_profiles',
        'budgets',
        'goals',
        'recurring_rules',
        'bank_connections',
        'sync_jobs'
    ]
    LOOP
        IF to_regclass(format('public.%I', t)) IS NULL THEN
            CONTINUE;
        END IF;
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format('DROP POLICY IF EXISTS household_isolation ON %I', t);
        EXECUTE format(
            'CREATE POLICY household_isolation ON %I
             USING (
               app_household_id() IS NULL
               OR household_id = app_household_id()
             )
             WITH CHECK (
               app_household_id() IS NULL
               OR household_id = app_household_id()
             )',
            t
        );
    END LOOP;
END $$;
