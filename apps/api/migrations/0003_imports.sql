-- M3: CSV/TSV import pipeline.
-- import_profiles: saved column-mapping configs per institution/bank.
-- import_batches:  one row per upload, tracks status and counts.
-- categorization_rules: auto-categorize transactions on import.

CREATE TABLE import_profiles (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id     UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name             TEXT NOT NULL,
    delimiter        TEXT NOT NULL DEFAULT ',',
    date_format      TEXT NOT NULL DEFAULT '%Y-%m-%d',
    decimal_separator TEXT NOT NULL DEFAULT '.',
    -- JSONB map of logical field → CSV column index (0-based) or column name.
    -- Keys: date, amount, payee, description, notes, debit, credit, balance.
    column_map       JSONB NOT NULL DEFAULT '{}',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT import_profiles_name_length CHECK (char_length(name) BETWEEN 1 AND 80),
    CONSTRAINT import_profiles_delimiter_valid CHECK (delimiter IN (',', ';', '\t')),
    CONSTRAINT import_profiles_decimal_valid CHECK (decimal_separator IN ('.', ','))
);

CREATE INDEX import_profiles_household_id_idx ON import_profiles (household_id);

CREATE TABLE import_batches (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id     UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    account_id       UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    source           TEXT NOT NULL DEFAULT 'csv',
    filename         TEXT,
    profile_id       UUID REFERENCES import_profiles(id) ON DELETE SET NULL,
    -- status: pending | previewing | committed | failed
    status           TEXT NOT NULL DEFAULT 'pending',
    row_count        INTEGER NOT NULL DEFAULT 0,
    imported_count   INTEGER NOT NULL DEFAULT 0,
    skipped_count    INTEGER NOT NULL DEFAULT 0,
    error_message    TEXT,
    created_by       UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT import_batches_status_valid CHECK (
        status IN ('pending', 'previewing', 'committed', 'failed')
    )
);

CREATE INDEX import_batches_household_id_idx ON import_batches (household_id, created_at DESC);
CREATE INDEX import_batches_account_id_idx ON import_batches (account_id);

-- Categorization rules: pattern matching → auto-assign category.
CREATE TABLE categorization_rules (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- match_field: payee | notes | description
    match_field  TEXT NOT NULL DEFAULT 'payee',
    -- match_type: contains | starts_with | exact | regex
    match_type   TEXT NOT NULL DEFAULT 'contains',
    pattern      TEXT NOT NULL,
    category_id  UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    -- Lower number = higher priority
    priority     INTEGER NOT NULL DEFAULT 100,
    is_active    BOOLEAN NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT categorization_rules_match_field_valid CHECK (
        match_field IN ('payee', 'notes', 'description')
    ),
    CONSTRAINT categorization_rules_match_type_valid CHECK (
        match_type IN ('contains', 'starts_with', 'exact', 'regex')
    ),
    CONSTRAINT categorization_rules_pattern_length CHECK (char_length(pattern) BETWEEN 1 AND 500)
);

CREATE INDEX categorization_rules_household_id_idx ON categorization_rules (household_id, priority ASC);
