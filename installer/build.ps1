# Build patra.exe lalu installer. Butuh Rust dan NSIS 3 (makensis di PATH).
# Contoh dengan tanda tangan:  .\build.ps1 -Thumbprint "AB12..."
param([string]$Thumbprint = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

function Sign($file) {
    if (-not $Thumbprint) { return }
    & signtool sign /sha1 $Thumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $file
    if ($LASTEXITCODE) { throw "signtool gagal: $file" }
}

Push-Location $root
try { cargo build --release -p patra-app; if ($LASTEXITCODE) { throw "cargo build gagal" } } finally { Pop-Location }
$exe = "$root\target\release\patra.exe"
Sign $exe

$extra = @()
if ($Thumbprint) {
    $extra += "/DSIGNCMD=signtool sign /sha1 $Thumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256"
}
Push-Location $PSScriptRoot
try { & makensis "/DVERSION=$version" "/DEXE=$exe" @extra patra.nsi; if ($LASTEXITCODE) { throw "makensis gagal" } } finally { Pop-Location }
Get-FileHash "$PSScriptRoot\Patra-Setup-$version-x64.exe" -Algorithm SHA256
