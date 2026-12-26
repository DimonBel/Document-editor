#!/bin/sh
# Writes infra/.env with random secrets for the local stack.
# Values that are already there are never changed; missing ones are added.
set -eu

file="$(cd "$(dirname "$0")" && pwd)/.env"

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

# add NAME GENERATOR [ARG] -- appends NAME unless the file already sets it.
add() {
    name="$1"
    shift
    if ! grep -q "^$name=" "$file"; then
        value="$("$@")"
        printf '%s=%s\n' "$name" "$value" >>"$file"
        echo "added $name"
    fi
}

umask 077
touch "$file"
# Appending must start on a new line.
if [ -s "$file" ] && [ -n "$(tail -c 1 "$file")" ]; then
    echo >>"$file"
fi

add IDENTITY_TOKEN_SECRET secret
add IDENTITY_LOOKUP_TOKEN secret
add DOC_TOKEN_SECRET secret
add ROOM_TOKEN_SECRET secret
add LATEX_TOKEN_SECRET secret
add POSTGRES_PASSWORD database_password ed_pg
add MONGO_PASSWORD database_password ed_mongo
add REDIS_PASSWORD secret
add RABBITMQ_PASSWORD secret
echo "$file is complete"
