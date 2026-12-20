param(
    [switch]$AllowX64Only
)

$ErrorActionPreference = "Stop"

$dir = $PSScriptRoot
$programsDir = Split-Path -Parent $dir
$rustDir = Join-Path $dir "setup-rust"
$payloadBin = Join-Path $rustDir "payload_store.bin"
$builtExe = Join-Path $rustDir "target\release\goodbyedpi_setup.exe"
$outParent = Join-Path $programsDir "ProMAX-Setup.exe"
$outLocal = Join-Path $dir "ProMAX-Setup.exe"

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path -LiteralPath $cargoBin -PathType Container) {
    $env:PATH = "$cargoBin;$env:PATH"
}

foreach ($req in @("GoodbyeDPI_ProMAX.exe", "core\app.ico", "core\app.manifest", "core\x86_64\promax_core.dll", "core\x86_64\goodbyedpi.exe", "core\x86_64\WinDivert.dll", "core\x86_64\WinDivert64.sys")) {
    $reqPath = Join-Path $dir $req
    if (-not (Test-Path -LiteralPath $reqPath -PathType Leaf)) {
        throw "Gerekli dosya bulunamadi: $reqPath"
    }
}

Write-Host "1/3 PMX1 kurulum paketi hazirlaniyor (payload_store.bin)..."
$entries = New-Object System.Collections.ArrayList
$entries.Add(@{ Rel = "GoodbyeDPI_ProMAX.exe"; Full = (Join-Path $dir "GoodbyeDPI_ProMAX.exe") }) | Out-Null

$coreDir = Join-Path $dir "core"
$coreFiles = Get-ChildItem -LiteralPath $coreDir -Recurse | Where-Object {
    -not $_.PSIsContainer -and
    $_.Name -ne "github_token.txt" -and
    $_.Name -ne "update_url.txt" -and
    $_.Name -ne "winws.exe" -and
    $_.Name -ne "cygwin1.dll" -and
    $_.Name -ne "app.manifest" -and
    $_.Name -ne "GoodbyeDPI_Cert.cer" -and
    $_.FullName -ne (Join-Path $coreDir "version.json") -and
    $_.Name -notlike "*.tmp" -and
    $_.Name -notlike "*.old*" -and
    $_.Name -notlike "*.running*" -and
    (-not $AllowX64Only -or $_.FullName -notmatch '[\\/]x86[\\/]')
}
foreach ($file in $coreFiles) {
    $relative = "core/" + $file.FullName.Substring($coreDir.Length).TrimStart('\', '/').Replace('\', '/')
    $entries.Add(@{ Rel = $relative; Full = $file.FullName }) | Out-Null
}

$fs = [System.IO.File]::Create($payloadBin)
$bw = New-Object System.IO.BinaryWriter($fs)
try {
    $bw.Write([System.Text.Encoding]::ASCII.GetBytes("PMX1"))
    $bw.Write([uint32]$entries.Count)
    foreach ($e in $entries) {
        $nameBytes = [System.Text.Encoding]::UTF8.GetBytes($e.Rel)
        $dataBytes = [System.IO.File]::ReadAllBytes($e.Full)
        $bw.Write([uint16]$nameBytes.Length)
        $bw.Write($nameBytes)
        $bw.Write([uint32]$dataBytes.Length)
        $bw.Write($dataBytes)
    }
}
finally {
    $bw.Dispose()
    $fs.Dispose()
}

Write-Host "2/3 Native Rust Setup (goodbyedpi_setup.exe) release modunda derleniyor..."
Push-Location $rustDir
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release basarisiz oldu (cikis kodu $LASTEXITCODE)."
    }
}
finally {
    Pop-Location
}

if (-not (Test-Path -LiteralPath $builtExe -PathType Leaf)) {
    throw "Derlenen Rust Setup bulunamadi: $builtExe"
}

try {
    $cert = Get-Item 'Cert:\CurrentUser\My\CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF' -ErrorAction SilentlyContinue
    if ($cert) {
        Write-Host "3/3 Authenticode dijital imzasi uygulaniyor..."
        $sig = Set-AuthenticodeSignature -FilePath $builtExe -Certificate $cert -TimestampServer 'http://timestamp.digicert.com' -ErrorAction SilentlyContinue
        if (-not $sig -or ($sig.Status -ne "UnknownError" -and $sig.Status -ne "Valid")) {
            Set-AuthenticodeSignature -FilePath $builtExe -Certificate $cert -ErrorAction SilentlyContinue | Out-Null
        }
    } else {
        Write-Warning "Authenticode imza sertifikasi bulunamadi (CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF). ProMAX-Setup.exe IMZASIZ uretildi (SmartScreen uyarisi verebilir)."
    }
} catch {
    Write-Warning "Dijital imza uygulanamadi: $($_.Exception.Message)"
}

Copy-Item -LiteralPath $builtExe -Destination $outLocal -Force
Copy-Item -LiteralPath $builtExe -Destination $outParent -Force

$sizeMb = [Math]::Round(((Get-Item -LiteralPath $outParent).Length / 1MB), 2)
Write-Host "RUST SETUP BUILD SUCCESS: $outParent ($sizeMb MB)"
