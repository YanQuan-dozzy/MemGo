param([string]$OutDir = 'target/shots')
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo run --locked -p mr-app --features screenshots -- --screenshots $OutDir
    if ($LASTEXITCODE -ne 0) { throw "Screenshot capture failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}
