#!/bin/sh
# Writes infra/.env with random secrets for the local stack.
# It never overwrites an existing file.
set -eu

file="$(cd "$(dirname "$0")" && pwd)/.env"
if [ -e "$file" ]; then
    echo "$file already exists; leaving it unchanged"
    exit 0
fi

secret() {
    od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
}

# Postgres and Mongo set the password when their volume is first created, so
# data from an earlier version of this stack keeps the old one.
database_password() {
    if command -v docker >/dev/null 2>&1 && [ -n "$(docker volume ls -q --filter "name=^$1\$")" ]; then
        echo "note: volume $1 already holds data; keeping its old password" >&2
        echo ed
    else
        secret
    fi
}

umask 077
cat >"$file" <<VALUES
INTERNAL_SERVICE_TOKEN_SECRET=$(secret)
POSTGRES_PASSWORD=$(database_password ed_pg)
MONGO_PASSWORD=$(database_password ed_mongo)
REDIS_PASSWORD=$(secret)
RABBITMQ_PASSWORD=$(secret)
VALUES
echo "wrote $file"
