#!/usr/bin/env bash
# Restore (or verify) an encrypted backup produced by backup.sh.
#
# Usage (inside the backup container; see README for the compose command):
#   restore.sh --verify <file.dump.enc>   decrypt + list contents, change nothing
#   restore.sh <file.dump.enc> [--yes]    DESTRUCTIVE: replaces objects in $POSTGRES_DB
#
# Stop the API first so nothing writes during the restore:  docker compose stop api
set -euo pipefail
umask 077

verify_only=false
assume_yes=false
file=""
for arg in "$@"; do
  case "$arg" in
    --verify) verify_only=true ;;
    --yes) assume_yes=true ;;
    -h | --help) sed -n '2,9p' "$0"; exit 0 ;;
    -*) echo "restore: unknown option $arg" >&2; exit 2 ;;
    *) file="$arg" ;;
  esac
done
[ -n "$file" ] || { echo "restore: missing backup file (try --help)" >&2; exit 2; }
[ -r "$file" ] || { echo "restore: cannot read $file" >&2; exit 2; }

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${POSTGRES_PASSWORD:?POSTGRES_PASSWORD is required}"
: "${POSTGRES_DB:?POSTGRES_DB is required}"
: "${BACKUP_PASSPHRASE:?BACKUP_PASSPHRASE is required}"
export PGHOST="${PGHOST:-postgres}"
export PGUSER="$POSTGRES_USER"
export PGPASSWORD="$POSTGRES_PASSWORD"
export PGDATABASE="$POSTGRES_DB"
export BACKUP_PASSPHRASE

# Optional integrity check when the .sha256 sidecar is next to the file.
if [ -r "$file.sha256" ]; then
  (cd "$(dirname "$file")" && sha256sum -c "$(basename "$file").sha256")
fi

decrypt() {
  openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -pass env:BACKUP_PASSPHRASE -in "$file"
}

if $verify_only; then
  decrypt | pg_restore --list >/dev/null
  echo "restore: backup decrypts and is a valid pg_dump archive"
  exit 0
fi

if ! $assume_yes; then
  printf 'This will overwrite data in database "%s" on host "%s". Type the database name to continue: ' \
    "$POSTGRES_DB" "$PGHOST" >&2
  read -r answer
  [ "$answer" = "$POSTGRES_DB" ] || { echo "restore: aborted" >&2; exit 1; }
fi

# Validate before touching the database so a wrong passphrase cannot cause a partial wipe.
decrypt | pg_restore --list >/dev/null

decrypt | pg_restore --clean --if-exists --no-owner --no-privileges \
  --exit-on-error --single-transaction --dbname "$POSTGRES_DB"
echo "restore: complete. Start the API again: docker compose start api"
