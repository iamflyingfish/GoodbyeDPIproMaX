$ErrorActionPreference = "Stop"

$rootDir = $PSScriptRoot
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path -LiteralPath $cargoBin -PathType Container) {
    $env:PATH = "$cargoBin;$env:PATH"
}

$rustProjDir = Join-Path $rootDir "engine-rust"
$builtDll = Join-Path $rustProjDir "target\release\promax_core.dll"
$targetDir = Join-Path $rootDir "core\x86_64"
$targetDll = Join-Path $targetDir "promax_core.dll"

if (-not (Test-Path -LiteralPath (Join-Path $rustProjDir "Cargo.toml") -PathType Leaf)) {
    throw "Rust motor projesi bulunamadi: $rustProjDir\Cargo.toml"
}

Write-Host "Rust DPI Motoru (promax_core.dll) release modunda derleniyor..."
Push-Location $rustProjDir
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release basarisiz oldu (Cikis kodu: $LASTEXITCODE)."
    }
}
finally {
    Pop-Location
}

if (-not (Test-Path -LiteralPath $builtDll -PathType Leaf) -or (Get-Item -LiteralPath $builtDll).Length -le 0) {
    throw "Derlenen DLL bulunamadi veya bos: $builtDll"
}

try {
    $cert = Get-Item 'Cert:\CurrentUser\My\CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF' -ErrorAction SilentlyContinue
    if ($cert) {
        Write-Host "promax_core.dll icin Authenticode dijital imzasi uygulaniyor..."
        $sig = Set-AuthenticodeSignature -FilePath $builtDll -Certificate $cert -TimestampServer 'http://timestamp.digicert.com' -ErrorAction SilentlyContinue
        if (-not $sig -or ($sig.Status -ne "UnknownError" -and $sig.Status -ne "Valid")) {
            Set-AuthenticodeSignature -FilePath $builtDll -Certificate $cert -ErrorAction SilentlyContinue | Out-Null
        }
    }
} catch {}

if (-not (Test-Path -LiteralPath $targetDir -PathType Container)) {
    New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
}

try {
    Copy-Item -LiteralPath $builtDll -Destination $targetDll -Force
} catch {
    $oldDll = "$targetDll.old"
    Remove-Item -LiteralPath $oldDll -Force -ErrorAction SilentlyContinue
    Move-Item -LiteralPath $targetDll -Destination $oldDll -Force
    Copy-Item -LiteralPath $builtDll -Destination $targetDll -Force
}
$finalInfo = Get-Item -LiteralPath $targetDll
Write-Host "RUST ENGINE BUILD SUCCESS: $targetDll ($($finalInfo.Length) bytes)"
