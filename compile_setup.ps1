param(
    [switch]$AllowX64Only
)

$ErrorActionPreference = "Stop"

$dir = $PSScriptRoot
$programsDir = Split-Path -Parent $dir
$issPath = Join-Path $dir "promax_setup.iss"
$outLocal = Join-Path $dir "ProMAX-Setup.exe"
$outParent = Join-Path $programsDir "ProMAX-Setup.exe"

# Locate ISCC.exe (Inno Setup 6)
$iscc = $null
$candidates = @(
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
)
foreach ($c in $candidates) {
    if ($c -and (Test-Path -LiteralPath $c -PathType Leaf)) { $iscc = $c; break }
}
if (-not $iscc) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) {
    throw "Inno Setup 6 (ISCC.exe) bulunamadi. Kurulum: winget install --id JRSoftware.InnoSetup -e"
}

foreach ($req in @("GoodbyeDPI_ProMAX.exe", "core\app.ico", "core\discord_whitelist.txt", "core\x86_64\promax_core.dll", "core\x86_64\goodbyedpi.exe", "core\x86_64\WinDivert.dll", "core\x86_64\WinDivert64.sys")) {
    $reqPath = Join-Path $dir $req
    if (-not (Test-Path -LiteralPath $reqPath -PathType Leaf)) {
        throw "Gerekli dosya bulunamadi: $reqPath"
    }
}

$version = "0.6.6"
$versionJsonPath = Join-Path $dir "version.json"
if (Test-Path -LiteralPath $versionJsonPath -PathType Leaf) {
    $vj = [System.IO.File]::ReadAllText($versionJsonPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    if ($vj -and $vj.version) {
        $version = $vj.version.ToString().Trim().TrimStart('v', 'V')
    }
}

$x64Flag = if ($AllowX64Only) { "1" } else { "0" }
Write-Host "1/3 Inno Setup 6 derleniyor (v$version, AllowX64Only=$x64Flag)..."
& $iscc "/DAppVersion=$version" "/DAllowX64Only=$x64Flag" $issPath
if ($LASTEXITCODE -ne 0) {
    throw "ISCC.exe basarisiz oldu (cikis kodu $LASTEXITCODE)."
}

if (-not (Test-Path -LiteralPath $outLocal -PathType Leaf)) {
    throw "Derlenen Setup bulunamadi: $outLocal"
}

try {
    $cert = Get-Item 'Cert:\CurrentUser\My\CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF' -ErrorAction SilentlyContinue
    if ($cert) {
        Write-Host "2/3 Authenticode dijital imzasi uygulaniyor..."
        $sig = Set-AuthenticodeSignature -FilePath $outLocal -Certificate $cert -TimestampServer 'http://timestamp.digicert.com' -ErrorAction SilentlyContinue
        if (-not $sig -or ($sig.Status -ne "UnknownError" -and $sig.Status -ne "Valid")) {
            Set-AuthenticodeSignature -FilePath $outLocal -Certificate $cert -ErrorAction SilentlyContinue | Out-Null
        }
    } else {
        Write-Warning "Authenticode imza sertifikasi bulunamadi (CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF). ProMAX-Setup.exe IMZASIZ uretildi (SmartScreen uyarisi verebilir)."
    }
} catch {
    Write-Warning "Dijital imza uygulanamadi: $($_.Exception.Message)"
}

Copy-Item -LiteralPath $outLocal -Destination $outParent -Force

Write-Host "3/3 Yerel Windows Defender taramasi..."
$mpCmd = Join-Path $env:ProgramFiles "Windows Defender\MpCmdRun.exe"
if (Test-Path -LiteralPath $mpCmd -PathType Leaf) {
    & $mpCmd -Scan -ScanType 3 -File $outParent | Out-Null
    if ($LASTEXITCODE -eq 2) {
        throw "Windows Defender tehdit tespit etti: $outParent"
    }
    Write-Host "Defender taramasi temiz (EXIT=$LASTEXITCODE)."
}

$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $outParent).Hash
$sizeMb = [Math]::Round(((Get-Item -LiteralPath $outParent).Length / 1MB), 2)
Write-Host "SETUP BUILD SUCCESS: $outParent ($sizeMb MB)"
Write-Host "SHA256: $hash"
