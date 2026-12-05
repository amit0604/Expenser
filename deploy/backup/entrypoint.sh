#!/usr/bin/env bash
# Starts busybox crond running backup.sh on BACKUP_CRON (UTC).
# Secrets stay in the container environment / a 0600 file on tmpfs; never logged.
set -euo pipefail
umask 077

: "${BACKUP_CRON:=17 3 * * *}"
: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${POSTGRES_PASSWORD:?POSTGRES_PASSWORD is required}"
: "${POSTGRES_DB:?POSTGRES_DB is required}"
: "${BACKUP_PASSPHRASE:?BACKUP_PASSPHRASE is required}"

# Fail closed on weak/placeholder passphrases before scheduling anything.
if [ "${#BACKUP_PASSPHRASE}" -lt 20 ] || [[ "${BACKUP_PASSPHRASE}" == CHANGE_ME* ]]; then
  echo "backup: refusing to start: BACKUP_PASSPHRASE must be >= 20 chars and not a CHANGE_ME placeholder" >&2
  exit 1
fi

# cron jobs do not reliably inherit the container env; hand it over via tmpfs file.
env_file=/run/backup.env
: >"$env_file"
chmod 600 "$env_file"
for var in POSTGRES_USER POSTGRES_PASSWORD POSTGRES_DB BACKUP_PASSPHRASE \
           BACKUP_RETENTION_DAYS PGHOST BACKUP_DIR; do
  if [ -n "${!var:-}" ]; then
    printf 'export %s=%q\n' "$var" "${!var}" >>"$env_file"
  fi
done

mkdir -p /etc/crontabs
printf '%s /usr/local/bin/backup.sh >/proc/1/fd/1 2>/proc/1/fd/2\n' "$BACKUP_CRON" >/etc/crontabs/root

echo "backup: scheduled '${BACKUP_CRON}' (UTC); retention ${BACKUP_RETENTION_DAYS:-14} days"
exec crond -f -l 8
