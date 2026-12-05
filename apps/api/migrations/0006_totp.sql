-- M7: TOTP 2FA columns on the users table.
-- totp_secret_enc: AES-256-GCM encrypted TOTP seed (same key as bank tokens).
-- totp_enabled: whether 2FA is currently active.
-- totp_recovery_codes: 8 single-use recovery codes, stored as bcrypt hashes.

ALTER TABLE users
    ADD COLUMN totp_secret_enc     TEXT,
    ADD COLUMN totp_enabled        BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN totp_recovery_codes JSONB;

-- Only valid when totp_enabled = TRUE.
ALTER TABLE users
    ADD CONSTRAINT users_totp_secret_required
        CHECK (NOT totp_enabled OR totp_secret_enc IS NOT NULL);
