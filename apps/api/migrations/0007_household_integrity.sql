-- Cross-household referential integrity (IDOR hardening).
--
-- Every row that points at an account, category, import batch or import profile
-- must point at a row in the SAME household. Single-column foreign keys cannot
-- express that, so we add a UNIQUE (id, household_id) target on each parent and
-- composite (child_id, household_id) foreign keys on every child.
--
-- Composite FKs use MATCH SIMPLE: a NULL child id (e.g. goals.account_id) skips
-- the check. ON DELETE SET NULL is column-listed (PostgreSQL 15+) so that
-- household_id, which is NOT NULL, is never nulled.
--
-- NOTE: this migration fails closed. If an existing database already contains a
-- row referencing another household's account/category it will refuse to apply;
-- fix or delete the offending rows first.

ALTER TABLE accounts
    ADD CONSTRAINT accounts_id_household_key UNIQUE (id, household_id);
ALTER TABLE categories
    ADD CONSTRAINT categories_id_household_key UNIQUE (id, household_id);
ALTER TABLE import_profiles
    ADD CONSTRAINT import_profiles_id_household_key UNIQUE (id, household_id);
ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_id_household_key UNIQUE (id, household_id);

ALTER TABLE categories
    ADD CONSTRAINT categories_parent_household_fk
    FOREIGN KEY (parent_id, household_id) REFERENCES categories (id, household_id)
    ON DELETE SET NULL (parent_id);

ALTER TABLE transactions
    ADD CONSTRAINT transactions_account_household_fk
    FOREIGN KEY (account_id, household_id) REFERENCES accounts (id, household_id)
    ON DELETE CASCADE,
    ADD CONSTRAINT transactions_category_household_fk
    FOREIGN KEY (category_id, household_id) REFERENCES categories (id, household_id)
    ON DELETE SET NULL (category_id),
    ADD CONSTRAINT transactions_import_batch_household_fk
    FOREIGN KEY (import_batch_id, household_id) REFERENCES import_batches (id, household_id)
    ON DELETE SET NULL (import_batch_id);

ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_account_household_fk
    FOREIGN KEY (account_id, household_id) REFERENCES accounts (id, household_id)
    ON DELETE CASCADE,
    ADD CONSTRAINT import_batches_profile_household_fk
    FOREIGN KEY (profile_id, household_id) REFERENCES import_profiles (id, household_id)
    ON DELETE SET NULL (profile_id);

ALTER TABLE categorization_rules
    ADD CONSTRAINT categorization_rules_category_household_fk
    FOREIGN KEY (category_id, household_id) REFERENCES categories (id, household_id)
    ON DELETE CASCADE;

ALTER TABLE budgets
    ADD CONSTRAINT budgets_category_household_fk
    FOREIGN KEY (category_id, household_id) REFERENCES categories (id, household_id)
    ON DELETE CASCADE;

ALTER TABLE goals
    ADD CONSTRAINT goals_account_household_fk
    FOREIGN KEY (account_id, household_id) REFERENCES accounts (id, household_id)
    ON DELETE SET NULL (account_id);

ALTER TABLE recurring_rules
    ADD CONSTRAINT recurring_rules_account_household_fk
    FOREIGN KEY (account_id, household_id) REFERENCES accounts (id, household_id)
    ON DELETE SET NULL (account_id),
    ADD CONSTRAINT recurring_rules_category_household_fk
    FOREIGN KEY (category_id, household_id) REFERENCES categories (id, household_id)
    ON DELETE SET NULL (category_id);
