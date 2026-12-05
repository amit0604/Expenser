-- M5: Steering — budgets, savings goals, and recurring rules.
-- All money is BIGINT minor units. All timestamps are TIMESTAMPTZ UTC.

-- Monthly category spending limits.
-- owner_user_id = NULL → shared household budget
-- owner_user_id = UUID  → personal budget (private to that user)
CREATE TABLE budgets (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id   UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_user_id  UUID REFERENCES users(id) ON DELETE CASCADE,
    category_id    UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    -- First day of the target month: e.g. 2026-11-01
    period_month   DATE NOT NULL,
    limit_minor    BIGINT NOT NULL CHECK (limit_minor > 0),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT budgets_unique_per_owner_category_month
        UNIQUE (household_id, owner_user_id, category_id, period_month)
);

CREATE INDEX budgets_household_month_idx ON budgets (household_id, period_month DESC);

-- Savings goals.
-- account_id: the linked savings/investment account whose balance tracks progress.
CREATE TABLE goals (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id   UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_user_id  UUID REFERENCES users(id) ON DELETE CASCADE,
    name           TEXT NOT NULL,
    target_minor   BIGINT NOT NULL CHECK (target_minor > 0),
    target_date    DATE,
    -- Optional: link to an account whose balance we use as the current amount.
    account_id     UUID REFERENCES accounts(id) ON DELETE SET NULL,
    -- status: active | paused | achieved | cancelled
    status         TEXT NOT NULL DEFAULT 'active',
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT goals_name_length CHECK (char_length(name) BETWEEN 1 AND 100),
    CONSTRAINT goals_status_valid CHECK (status IN ('active', 'paused', 'achieved', 'cancelled'))
);

CREATE INDEX goals_household_idx ON goals (household_id);

-- Recurring bills and subscriptions.
-- frequency: daily | weekly | biweekly | monthly | quarterly | yearly
-- auto_post: if TRUE, automatically create a transaction on next_due.
CREATE TABLE recurring_rules (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id   UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    owner_user_id  UUID REFERENCES users(id) ON DELETE CASCADE,
    account_id     UUID REFERENCES accounts(id) ON DELETE SET NULL,
    category_id    UUID REFERENCES categories(id) ON DELETE SET NULL,
    name           TEXT NOT NULL,
    payee          TEXT,
    amount_minor   BIGINT NOT NULL,
    currency       TEXT NOT NULL,
    frequency      TEXT NOT NULL DEFAULT 'monthly',
    next_due       DATE NOT NULL,
    end_date       DATE,
    auto_post      BOOLEAN NOT NULL DEFAULT FALSE,
    is_active      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT recurring_rules_name_length CHECK (char_length(name) BETWEEN 1 AND 100),
    CONSTRAINT recurring_rules_currency_format CHECK (currency ~ '^[A-Z]{3}$'),
    CONSTRAINT recurring_rules_frequency_valid CHECK (
        frequency IN ('daily', 'weekly', 'biweekly', 'monthly', 'quarterly', 'yearly')
    )
);

CREATE INDEX recurring_rules_household_idx ON recurring_rules (household_id);
CREATE INDEX recurring_rules_next_due_idx  ON recurring_rules (next_due ASC)
    WHERE is_active = TRUE;
