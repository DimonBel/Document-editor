#!/bin/sh
# Smoke test of a running stack: sign up, keep a document private, share it,
# do the same for a room, then compile a document to PDF and DOCX.
set -eu

BASE="${BASE:-http://localhost:5173}"
JAR="$(mktemp)"
OTHER_JAR="$(mktemp)"
OUT="$(mktemp)"
trap 'rm -f "$JAR" "$OTHER_JAR" "$OUT"' EXIT

SOURCE='{"source":"\\documentclass{article}\\begin{document}Hello $a<b$\\end{document}"}'
DOCS=/api/v1/doc-service/api/documents
ROOMS=/api/v1/room-service/api/rooms
RUN="$(date +%s)"
OTHER_EMAIL="smoke-other-$RUN@example.test"

expect() {
    label="$1"
    wanted="$2"
    got="$3"
    if [ "$got" != "$wanted" ]; then
        echo "FAIL $label: expected $wanted, got $got" >&2
        cat "$OUT" >&2
        exit 1
    fi
    echo "ok   $label"
}

# request JAR METHOD PATH [BODY [curl args]] -- prints the status code.
request() {
    jar="$1"
    method="$2"
    path="$3"
    body="${4:-}"
    shift 3
    if [ "$#" -gt 0 ]; then shift; fi
    if [ -n "$body" ]; then
        set -- "$@" --data-binary "$body"
    fi
    curl -sS -o "$OUT" -w '%{http_code}' -X "$method" -b "$jar" -c "$jar" \
        -H "Origin: $BASE" -H 'Content-Type: application/json' "$@" "$BASE$path"
}

account() {
    echo "{\"email\":\"$1\",\"password\":\"smoke-password-123\"}"
}

expect "register" 201 "$(request "$JAR" POST /auth/register "$(account "smoke-$RUN@example.test")")"
expect "register second account" 201 "$(request "$OTHER_JAR" POST /auth/register "$(account "$OTHER_EMAIL")")"

expect "create document" 201 "$(request "$JAR" POST "$DOCS" '{"title":"smoke"}')"
DOC="$(sed -n 's/.*"id":"\([0-9a-f-]*\)".*/\1/p' "$OUT")"
expect "list with a query string" 200 "$(request "$JAR" GET "$DOCS?limit=5")"
expect "hidden from others" 404 "$(request "$OTHER_JAR" GET "$DOCS/$DOC")"
expect "invite" 201 "$(request "$JAR" POST "$DOCS/$DOC/members" "{\"email\":\"$OTHER_EMAIL\"}")"
MEMBER="$(sed -n 's/.*"user_id":"\([0-9a-f-]*\)".*/\1/p' "$OUT")"
expect "visible once invited" 200 "$(request "$OTHER_JAR" GET "$DOCS/$DOC")"
expect "only the owner deletes" 403 "$(request "$OTHER_JAR" DELETE "$DOCS/$DOC")"
expect "remove member" 204 "$(request "$JAR" DELETE "$DOCS/$DOC/members/$MEMBER")"
expect "hidden again" 404 "$(request "$OTHER_JAR" GET "$DOCS/$DOC")"
expect "delete document" 204 "$(request "$JAR" DELETE "$DOCS/$DOC")"

expect "create room" 201 "$(request "$JAR" POST "$ROOMS" '{"name":"smoke"}')"
ROOM="$(sed -n 's/.*"id":"\([0-9a-f-]*\)".*/\1/p' "$OUT")"
expect "room hidden from others" 404 "$(request "$OTHER_JAR" GET "$ROOMS/$ROOM")"
expect "invite to room" 201 "$(request "$JAR" POST "$ROOMS/$ROOM/members" "{\"email\":\"$OTHER_EMAIL\"}")"
expect "room visible once invited" 200 "$(request "$OTHER_JAR" GET "$ROOMS/$ROOM")"
expect "delete room" 204 "$(request "$JAR" DELETE "$ROOMS/$ROOM")"

COMPILE=/api/v1/latex-service/api/latex
expect "pdf" 200 "$(request "$JAR" POST "$COMPILE/compile" "$SOURCE" -H 'Accept: application/pdf')"
BROKEN='{"source":"\\documentclass{article}\\begin{document}\\nope\\end{document}"}'
expect "compile error" 422 "$(request "$JAR" POST "$COMPILE/compile" "$BROKEN")"
grep -q "Undefined control sequence" "$OUT" || expect "compile error names the cause" yes no
expect "docx" 200 "$(request "$JAR" POST "$COMPILE/to-docx" "$SOURCE")"

expect "sign out" 204 "$(request "$JAR" POST /auth/logout)"
expect "signed out" 401 "$(request "$JAR" GET "$DOCS")"
