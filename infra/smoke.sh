#!/bin/sh
# Smoke test of a running stack: sign up, then compile a document to PDF and DOCX.
set -eu

BASE="${BASE:-http://localhost:5173}"
JAR="$(mktemp)"
OUT="$(mktemp)"
trap 'rm -f "$JAR" "$OUT"' EXIT

SOURCE='{"source":"\\documentclass{article}\\begin{document}Hello $a<b$\\end{document}"}'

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

request() {
    path="$1"
    body="$2"
    shift 2
    curl -sS -o "$OUT" -w '%{http_code}' -b "$JAR" -c "$JAR" \
        -H "Origin: $BASE" -H 'Content-Type: application/json' \
        "$@" --data-binary "$body" "$BASE$path"
}

expect "register" 201 "$(request /auth/register "{\"email\":\"smoke-$(date +%s)@example.test\",\"password\":\"smoke-password-123\"}")"
expect "pdf" 200 "$(request /api/v1/latex-service/api/latex/compile "$SOURCE" -H 'Accept: application/pdf')"
expect "docx" 200 "$(request /api/v1/latex-service/api/latex/to-docx "$SOURCE")"
