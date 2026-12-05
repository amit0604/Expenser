-- M7 hardening: household integrity at the database boundary.
--
-- Every account- and category-linked row must reference a parent that belongs
-- to the same household. The API validates this explicitly and returns 404
-- before these constraints fire; the constraints are the last line of defense
-- against cross-household UUID references (IDOR) and a compromised handler.
--
-- Composite foreign keys require a unique index on the parent (id, household_id).

ALTER TABLE accounts
    ADD CONSTRAINT accounts_id_household_unique UNIQUE (id, household_id);

ALTER TABLE categories
    ADD CONSTRAINT categories_id_household_unique UNIQUE (id, household_id);

ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_id_household_unique UNIQUE (id, household_id);

-- A parent category must belong to the same household as its child.
ALTER TABLE categories
    ADD CONSTRAINT categories_parent_household_fk
    FOREIGN KEY (parent_id, household_id)
    REFERENCES categories (id, household_id)
    ON DELETE SET NULL (parent_id);

-- Transactions inherit their account's household and category's household.
ALTER TABLE transactions
    ADD CONSTRAINT transactions_account_household_fk
    FOREIGN KEY (account_id, household_id)
    REFERENCES accounts (id, household_id)
    ON DELETE CASCADE;

ALTER TABLE transactions
    ADD CONSTRAINT transactions_category_household_fk
    FOREIGN KEY (category_id, household_id)
    REFERENCES categories (id, household_id)
    ON DELETE SET NULL (category_id);

ALTER TABLE transactions
    ADD CONSTRAINT transactions_batch_household_fk
    FOREIGN KEY (import_batch_id, household_id)
    REFERENCES import_batches (id, household_id)
    ON DELETE SET NULL (import_batch_id);

-- Steering rows may only reference accounts/categories in their household.
ALTER TABLE budgets
    ADD CONSTRAINT budgets_category_household_fk
    FOREIGN KEY (category_id, household_id)
    REFERENCES categories (id, household_id)
    ON DELETE CASCADE;

ALTER TABLE goals
    ADD CONSTRAINT goals_account_household_fk
    FOREIGN KEY (account_id, household_id)
    REFERENCES accounts (id, household_id)
    ON DELETE SET NULL (account_id);

ALTER TABLE recurring_rules
    ADD CONSTRAINT recurring_rules_account_household_fk
    FOREIGN KEY (account_id, household_id)
    REFERENCES accounts (id, household_id)
    ON DELETE SET NULL (account_id);

ALTER TABLE recurring_rules
    ADD CONSTRAINT recurring_rules_category_household_fk
    FOREIGN KEY (category_id, household_id)
    REFERENCES categories (id, household_id)
    ON DELETE SET NULL (category_id);

-- Import automation must not point at another household's category.
ALTER TABLE categorization_rules
    ADD CONSTRAINT categorization_rules_category_household_fk
    FOREIGN KEY (category_id, household_id)
    REFERENCES categories (id, household_id)
    ON DELETE CASCADE;

-- Owners must be members of the household that owns the row. A NULL
-- owner_user_id is a shared steering row and is exempt (MATCH SIMPLE).
ALTER TABLE accounts
    ADD CONSTRAINT accounts_owner_membership_fk
    FOREIGN KEY (household_id, owner_user_id)
    REFERENCES household_members (household_id, user_id);

ALTER TABLE bank_connections
    ADD CONSTRAINT bank_connections_owner_membership_fk
    FOREIGN KEY (household_id, owner_user_id)
    REFERENCES household_members (household_id, user_id);

ALTER TABLE budgets
    ADD CONSTRAINT budgets_owner_membership_fk
    FOREIGN KEY (household_id, owner_user_id)
    REFERENCES household_members (household_id, user_id)
    ON DELETE CASCADE;

ALTER TABLE goals
    ADD CONSTRAINT goals_owner_membership_fk
    FOREIGN KEY (household_id, owner_user_id)
    REFERENCES household_members (household_id, user_id)
    ON DELETE CASCADE;

ALTER TABLE recurring_rules
    ADD CONSTRAINT recurring_rules_owner_membership_fk
    FOREIGN KEY (household_id, owner_user_id)
    REFERENCES household_members (household_id, user_id)
    ON DELETE CASCADE;
