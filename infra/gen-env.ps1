# Writes infra/.env with random secrets for the local stack.
# Values that are already there are never changed; missing ones are added.
$ErrorActionPreference = 'Stop'

$file = Join-Path $PSScriptRoot '.env'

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

$lines = New-Object System.Collections.Generic.List[string]
if (Test-Path $file) { $lines.AddRange([IO.File]::ReadAllLines($file)) }

# Appends $name unless the file already sets it.
function Add-Value($name, $generate) {
    if (-not ($lines | Where-Object { $_.StartsWith("$name=") })) {
        $lines.Add("$name=$(& $generate)")
        Write-Host "added $name"
    }
}

Add-Value 'IDENTITY_TOKEN_SECRET' { New-Secret }
Add-Value 'IDENTITY_LOOKUP_TOKEN' { New-Secret }
Add-Value 'DOC_TOKEN_SECRET' { New-Secret }
Add-Value 'ROOM_TOKEN_SECRET' { New-Secret }
Add-Value 'LATEX_TOKEN_SECRET' { New-Secret }
Add-Value 'POSTGRES_PASSWORD' { Get-DatabasePassword 'ed_pg' }
Add-Value 'MONGO_PASSWORD' { Get-DatabasePassword 'ed_mongo' }
Add-Value 'REDIS_PASSWORD' { New-Secret }
Add-Value 'RABBITMQ_PASSWORD' { New-Secret }

[IO.File]::WriteAllLines($file, $lines)
Write-Host "$file is complete"
