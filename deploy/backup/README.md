# Encrypted backups

The `backup` service runs `pg_dump` on a schedule (`BACKUP_CRON`, UTC, default `17 3 * * *`), encrypts
the stream, and writes it to the `backup_data` volume (`/backups`). Files older than
`BACKUP_RETENTION_DAYS` (default 14) are pruned.

```
pg_dump --format=custom | openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -salt -pass env:BACKUP_PASSPHRASE
  -> /backups/expenser-<UTC timestamp>.dump.enc  (+ .sha256)
```

**Why openssl, not age:** `age` reads passphrases only from a TTY, so it cannot run unattended with
`BACKUP_PASSPHRASE`. AES-256-CBC is unauthenticated; the `.sha256` sidecar detects accidental corruption but
not an attacker who can rewrite both files, so keep off-site copies in storage that attacker cannot write to.
If you want `age`, swap the encrypt/decrypt lines for `age -r <public-key>` / `age -d -i <identity>`
(public-key mode needs no passphrase on the server).

## Rules

- `BACKUP_PASSPHRASE` must be at least 20 characters; the container refuses to start otherwise. Store it
  **outside the server** (password manager). Without it, backups are unrecoverable.
- Back up `BANK_TOKEN_KEY` separately too; bank tokens in a restored DB are unreadable without it.
- The `backup_data` volume is on the same host as the database. Copy files off-host regularly.
- Never log or share the passphrase, `.env`, or decrypted dumps.

## Run a backup now

```sh
cd deploy
docker compose exec backup backup.sh
docker compose exec backup ls -lh /backups
```

## Copy backups off the server

```sh
docker compose cp backup:/backups ./backups-offsite
```

## RESTORE

Restoring replaces the data in `POSTGRES_DB`. Test the procedure on a scratch stack before you need it.

1. Stop writers: `docker compose stop api`
2. Verify the file decrypts and is a valid archive (changes nothing). If the file is on your machine, first
   `docker compose cp ./expenser-20261205T031700Z.dump.enc backup:/backups/`.
   ```sh
   docker compose run --rm --no-deps --entrypoint restore.sh backup --verify /backups/expenser-20261205T031700Z.dump.enc
   ```
3. Restore (asks you to type the database name; add `--yes` for non-interactive use):
   ```sh
   docker compose run --rm --entrypoint restore.sh backup /backups/expenser-20261205T031700Z.dump.enc
   ```
   Restore runs in one transaction with `--clean --if-exists`; a wrong passphrase or corrupt file is
   rejected before the database is touched.
4. Start the API again: `docker compose start api`. Migrations re-run on startup and are idempotent.
5. Sign in and spot-check recent transactions.

### Manual decrypt (no containers)

```sh
openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -in expenser-....dump.enc -pass env:BACKUP_PASSPHRASE \
  | pg_restore --list
```

### Disaster recovery on a new host

Install Docker, copy `deploy/` + your `.env` (same `BANK_TOKEN_KEY` and `BACKUP_PASSPHRASE`), then
`docker compose up -d postgres`, copy the backup into the `backup_data` volume, and follow the steps above
(skip step 1 since the API is not running yet), then `docker compose up -d`.
