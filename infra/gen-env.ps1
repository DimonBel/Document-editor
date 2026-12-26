# Writes infra/.env with random secrets for the local stack.
# It never overwrites an existing file.
$ErrorActionPreference = 'Stop'

$file = Join-Path $PSScriptRoot '.env'
if (Test-Path $file) {
    Write-Host "$file already exists; leaving it unchanged"
    return
}

function New-Secret {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    ($bytes | ForEach-Object { $_.ToString('x2') }) -join ''
}

# Postgres and Mongo set the password when their volume is first created, so
# data from an earlier version of this stack keeps the old one.
function Get-DatabasePassword($volume) {
    if ((Get-Command docker -ErrorAction SilentlyContinue) -and
        (docker volume ls -q --filter "name=^$volume`$")) {
        Write-Host "note: volume $volume already holds data; keeping its old password"
        return 'ed'
    }
    New-Secret
}

$lines = @(
    "INTERNAL_SERVICE_TOKEN_SECRET=$(New-Secret)"
    "POSTGRES_PASSWORD=$(Get-DatabasePassword 'ed_pg')"
    "MONGO_PASSWORD=$(Get-DatabasePassword 'ed_mongo')"
    "REDIS_PASSWORD=$(New-Secret)"
    "RABBITMQ_PASSWORD=$(New-Secret)"
)
[IO.File]::WriteAllLines($file, $lines)
Write-Host "wrote $file"
