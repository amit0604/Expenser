#!/usr/bin/env bash
# Encrypted PostgreSQL backup: pg_dump (custom format) | openssl AES-256-CBC (PBKDF2).
#
# Why openssl and not age: `age` only accepts passphrases from a TTY, so it
# cannot run unattended with a BACKUP_PASSPHRASE env var. (If you prefer age,
# use `age -r <public-key>`; see README.)
#
# Output: $BACKUP_DIR/expenser-<UTC timestamp>.dump.enc   (+ .sha256)
set -euo pipefail
umask 077

# When started by cron, load env handed over by entrypoint.sh.
if [ -z "${BACKUP_PASSPHRASE:-}" ] && [ -r /run/backup.env ]; then
  # shellcheck disable=SC1091
  . /run/backup.env
fi

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${POSTGRES_PASSWORD:?POSTGRES_PASSWORD is required}"
: "${POSTGRES_DB:?POSTGRES_DB is required}"
: "${BACKUP_PASSPHRASE:?BACKUP_PASSPHRASE is required}"

BACKUP_DIR="${BACKUP_DIR:-/backups}"
RETENTION_DAYS="${BACKUP_RETENTION_DAYS:-14}"
export PGHOST="${PGHOST:-postgres}"
export PGUSER="$POSTGRES_USER"
export PGPASSWORD="$POSTGRES_PASSWORD"
export PGDATABASE="$POSTGRES_DB"
export BACKUP_PASSPHRASE # read by openssl via -pass env: (never on the command line)

if [ "${#BACKUP_PASSPHRASE}" -lt 20 ] || [[ "$BACKUP_PASSPHRASE" == CHANGE_ME* ]]; then
  echo "backup: BACKUP_PASSPHRASE must be >= 20 chars and not a placeholder" >&2
  exit 1
fi
case "$RETENTION_DAYS" in '' | *[!0-9]*) echo "backup: BACKUP_RETENTION_DAYS must be an integer" >&2; exit 1 ;; esac

mkdir -p "$BACKUP_DIR"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
final="$BACKUP_DIR/expenser-${stamp}.dump.enc"
tmp="$final.partial"
trap 'rm -f "$tmp"' EXIT

echo "backup: starting ${stamp}"
pg_dump --format=custom --no-owner --no-privileges \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -salt -pass env:BACKUP_PASSPHRASE \
  >"$tmp"

# pipefail guarantees we only get here if pg_dump and openssl both succeeded.
size="$(wc -c <"$tmp")"
if [ "$size" -lt 64 ]; then
  echo "backup: output suspiciously small (${size} bytes); aborting" >&2
  exit 1
fi
mv "$tmp" "$final"
(cd "$BACKUP_DIR" && sha256sum "$(basename "$final")" >"$(basename "$final").sha256")
echo "backup: wrote $(basename "$final") (${size} bytes)"

# Retention: delete old encrypted dumps and their checksums.
find "$BACKUP_DIR" -maxdepth 1 -type f \
  \( -name 'expenser-*.dump.enc' -o -name 'expenser-*.dump.enc.sha256' \) \
  -mtime "+${RETENTION_DAYS}" -print -delete | sed 's/^/backup: pruned /'
echo "backup: done"
