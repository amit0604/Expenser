-- M2: accounts, categories, and transactions.
-- All money is BIGINT minor units (cents). All timestamps are TIMESTAMPTZ UTC.

CREATE TABLE accounts (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id     UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_user_id    UUID NOT NULL REFERENCES users(id),
    visibility       TEXT NOT NULL DEFAULT 'private',
    name             TEXT NOT NULL,
    type             TEXT NOT NULL,
    currency         TEXT NOT NULL,
    opening_balance_minor BIGINT NOT NULL DEFAULT 0,
    institution      TEXT,
    last4            TEXT,
    is_archived      BOOLEAN NOT NULL DEFAULT FALSE,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT accounts_visibility_valid CHECK (visibility IN ('private', 'household')),
    CONSTRAINT accounts_type_valid CHECK (
        type IN ('checking', 'savings', 'credit_card', 'cash', 'loan', 'investment', 'other')
    ),
    CONSTRAINT accounts_currency_format CHECK (currency ~ '^[A-Z]{3}$'),
    CONSTRAINT accounts_name_length CHECK (char_length(name) BETWEEN 1 AND 100),
    CONSTRAINT accounts_last4_format CHECK (last4 IS NULL OR last4 ~ '^\d{4}$')
);

CREATE INDEX accounts_household_id_idx ON accounts (household_id);
CREATE INDEX accounts_owner_user_id_idx ON accounts (owner_user_id);

-- Categories are household-scoped; NULL parent_id = top level.
CREATE TABLE categories (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL,
    parent_id    UUID REFERENCES categories(id) ON DELETE SET NULL,
    color        TEXT,
    icon         TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT categories_kind_valid CHECK (kind IN ('income', 'expense')),
    CONSTRAINT categories_name_length CHECK (char_length(name) BETWEEN 1 AND 80)
);

CREATE INDEX categories_household_id_idx ON categories (household_id);

CREATE TABLE transactions (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id      UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    account_id        UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    booked_at         DATE NOT NULL,
    amount_minor      BIGINT NOT NULL,
    currency          TEXT NOT NULL,
    category_id       UUID REFERENCES categories(id) ON DELETE SET NULL,
    payee             TEXT,
    notes             TEXT,
    transfer_group_id UUID,
    import_batch_id   UUID,
    external_id       TEXT,
    dedupe_hash       TEXT,
    created_by        UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT transactions_currency_format CHECK (currency ~ '^[A-Z]{3}$'),
    CONSTRAINT transactions_payee_length CHECK (payee IS NULL OR char_length(payee) <= 200),
    CONSTRAINT transactions_notes_length CHECK (notes IS NULL OR char_length(notes) <= 1000)
);

CREATE INDEX transactions_household_booked_idx ON transactions (household_id, booked_at DESC);
CREATE INDEX transactions_account_booked_idx ON transactions (account_id, booked_at DESC);
CREATE INDEX transactions_transfer_group_idx ON transactions (transfer_group_id)
    WHERE transfer_group_id IS NOT NULL;
CREATE UNIQUE INDEX transactions_account_dedupe_idx ON transactions (account_id, dedupe_hash)
    WHERE dedupe_hash IS NOT NULL;
