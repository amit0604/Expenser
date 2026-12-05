-- W1-4: Bank OAuth state binding.
-- Each row is one outstanding OAuth `state` issued by POST /api/bank-sync/link.
-- Only the SHA-256 hash of the state is stored, so a database read never reveals
-- a usable state value. A state is bound to the initiating session, user,
-- household and provider; it expires quickly and can be consumed exactly once.

CREATE TABLE bank_oauth_states (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    state_hash    BYTEA NOT NULL UNIQUE,
    session_id    UUID NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    household_id  UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    provider      TEXT NOT NULL CHECK (char_length(provider) BETWEEN 1 AND 50),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at    TIMESTAMPTZ NOT NULL,
    consumed_at   TIMESTAMPTZ,
    CONSTRAINT bank_oauth_states_expiry_after_creation CHECK (expires_at > created_at)
);

CREATE INDEX bank_oauth_states_expires_at_idx ON bank_oauth_states (expires_at);
CREATE INDEX bank_oauth_states_session_idx ON bank_oauth_states (session_id);
