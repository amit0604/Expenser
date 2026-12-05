# Backup sidecar: pg_dump 17 + openssl + busybox crond.
FROM postgres:17-alpine

RUN apk add --no-cache bash openssl tzdata

COPY backup.sh restore.sh entrypoint.sh /usr/local/bin/
RUN chmod 0755 /usr/local/bin/backup.sh /usr/local/bin/restore.sh /usr/local/bin/entrypoint.sh \
 && mkdir -p /backups

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
