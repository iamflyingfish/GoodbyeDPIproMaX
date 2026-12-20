param(
    [switch]$AllowX64Only
)

$ErrorActionPreference = "Stop"

$srcDir = $PSScriptRoot
$programsDir = Split-Path -Parent $srcDir
$downloadsDir = Join-Path ([Environment]::GetFolderPath("UserProfile")) "Downloads"
$zip1 = Join-Path $programsDir "GoodbyeDPI-ProMAX.zip"
$zip2 = Join-Path $downloadsDir "GoodbyeDPI-ProMAX.zip"
$buildId = [Guid]::NewGuid().ToString("N")
$zipStage = Join-Path $env:TEMP ("GoodbyeDPI-ProMAX." + $buildId + ".zip")
$stagedTargets = New-Object System.Collections.ArrayList
$committedTargets = New-Object System.Collections.ArrayList
$archive = $null

try {
    foreach ($required in @("GoodbyeDPI_ProMAX.exe", "core\app.ico", "core\app.manifest", "core\x86_64\promax_core.dll", "core\x86_64\goodbyedpi.exe", "core\x86_64\WinDivert.dll", "core\x86_64\WinDivert64.sys")) {
        $requiredPath = Join-Path $srcDir $required
        if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
            throw "Paket icin gerekli dosya bulunamadi: $requiredPath"
        }
    }

    $x86Required = @("core\x86\goodbyedpi.exe", "core\x86\WinDivert.dll", "core\x86\WinDivert32.sys")
    $x86Missing = @($x86Required | Where-Object { -not (Test-Path -LiteralPath (Join-Path $srcDir $_) -PathType Leaf) })
    if ($x86Missing.Count -gt 0 -and -not $AllowX64Only) {
        throw "32-bit motor dosyalari eksik: $($x86Missing -join ', '). Yalniz x64 ZIP'i bilerek olusturmak icin -AllowX64Only kullanin."
    }
    if ($x86Missing.Count -gt 0) {
        Write-Warning "Bu ZIP yalniz x64 icin hazirlaniyor; eksik x86 dosyalari: $($x86Missing -join ', ')"
    }

    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::Open($zipStage, [System.IO.Compression.ZipArchiveMode]::Create)

    $rootFiles = @("GoodbyeDPI_ProMAX.exe")
    foreach ($name in $rootFiles) {
        $fullPath = Join-Path $srcDir $name
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $fullPath, $name, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }

    $coreDir = Join-Path $srcDir "core"
    $coreFiles = Get-ChildItem -LiteralPath $coreDir -Recurse | Where-Object {
        -not $_.PSIsContainer -and
        $_.Name -ne "github_token.txt" -and
        $_.Name -ne "update_url.txt" -and
        $_.Name -ne "GoodbyeDPI_Cert.cer" -and
        $_.Name -ne "winws.exe" -and
        $_.Name -ne "cygwin1.dll" -and
        $_.Name -ne "app.manifest" -and
        $_.FullName -ne (Join-Path $coreDir "version.json") -and
        $_.Name -notlike "*.tmp" -and
        $_.Name -notlike "*.old*" -and
        $_.Name -notlike "*.running*" -and
        (-not $AllowX64Only -or $_.FullName -notmatch '[\\/]x86[\\/]')
    }
    foreach ($file in $coreFiles) {
        $relative = "core/" + $file.FullName.Substring($coreDir.Length).TrimStart('\', '/').Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $relative, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
    $archive.Dispose()
    $archive = $null

    $checkArchive = [System.IO.Compression.ZipFile]::OpenRead($zipStage)
    try {
        $entries = @($checkArchive.Entries | ForEach-Object { $_.FullName })
        foreach ($entry in $entries) {
            if ($entry -match '(^|/)github_token\.txt$' -or $entry -match '\.(cs|ps1|md)$' -or $entry -match '(^|/)logs(/|$)') {
                throw "Paket icinde dagitilmamasi gereken dosya bulundu: $entry"
            }
        }
        $removedEngineEntries = @($entries | Where-Object { $_ -match '(^|/)(winws\.exe|cygwin1\.dll)$' })
        if ($removedEngineEntries.Count -gt 0) {
            throw "Paket kaldirilan DPI motoruna ait winws.exe veya cygwin1.dll dosyasini iceriyor."
        }
        foreach ($requiredEntry in @("GoodbyeDPI_ProMAX.exe", "core/x86_64/promax_core.dll", "core/x86_64/goodbyedpi.exe", "core/x86_64/WinDivert.dll", "core/x86_64/WinDivert64.sys")) {
            if ($entries -notcontains $requiredEntry) { throw "Olusturulan ZIP'te gerekli girdilerden biri eksik: $requiredEntry" }
        }
        if ($x86Missing.Count -eq 0 -and -not $AllowX64Only) {
            foreach ($requiredEntry in @("core/x86/goodbyedpi.exe", "core/x86/WinDivert.dll", "core/x86/WinDivert32.sys")) {
                if ($entries -notcontains $requiredEntry) { throw "Olusturulan ZIP'te gerekli x86 girdilerinden biri eksik: $requiredEntry" }
            }
        }
    }
    finally {
        $checkArchive.Dispose()
    }

    $destinations = @($zip1, $zip2)
    foreach ($destination in $destinations) {
        $parent = Split-Path -Parent $destination
        if (-not (Test-Path -LiteralPath $parent -PathType Container)) { throw "Hedef klasor bulunamadi: $parent" }
        $targetStage = Join-Path $parent (".GoodbyeDPI-ProMAX." + $buildId + ".stage.zip")
        $targetBackup = Join-Path $parent (".GoodbyeDPI-ProMAX." + $buildId + ".backup.zip")
        [System.IO.File]::Copy($zipStage, $targetStage, $true)
        $state = New-Object PSObject -Property @{
            Target = $destination
            Stage = $targetStage
            Backup = $targetBackup
            HadOriginal = (Test-Path -LiteralPath $destination -PathType Leaf)
            Committed = $false
        }
        $null = $stagedTargets.Add($state)
    }

    foreach ($state in $stagedTargets) {
        if ($state.HadOriginal) {
            [System.IO.File]::Replace($state.Stage, $state.Target, $state.Backup)
        }
        else {
            [System.IO.File]::Move($state.Stage, $state.Target)
        }
        $state.Committed = $true
        $null = $committedTargets.Add($state)
    }

    $hash1 = (Get-FileHash -LiteralPath $zip1 -Algorithm SHA256).Hash
    $hash2 = (Get-FileHash -LiteralPath $zip2 -Algorithm SHA256).Hash
    if ($hash1 -ne $hash2) { throw "Masaustu ve Indirilenler ZIP hash'leri eslesmiyor." }

    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    foreach ($verJsonRel in @("version.json", "core\version.json", "cloudflare_worker_telemetry.js")) {
        $verJsonPath = Join-Path $srcDir $verJsonRel
        if (Test-Path -LiteralPath $verJsonPath -PathType Leaf) {
            $verContent = [System.IO.File]::ReadAllText($verJsonPath, [System.Text.Encoding]::UTF8)
            $updatedVerContent = [regex]::Replace($verContent, '(?<![A-Za-z0-9_])("?sha256"?\s*:\s*")[0-9A-Fa-f]{64}(")', ('${1}' + $hash1 + '${2}'))
            if ($updatedVerContent -ne $verContent) {
                [System.IO.File]::WriteAllText($verJsonPath, $updatedVerContent, $utf8NoBom)
            }
        }
    }

    foreach ($state in $stagedTargets) {
        if (Test-Path -LiteralPath $state.Backup) { Remove-Item -LiteralPath $state.Backup -Force -ErrorAction SilentlyContinue }
    }
    Write-Host "ZIP'ler guvenli sekilde guncellendi:"
    Get-Item -LiteralPath $zip1, $zip2 | Select-Object FullName, LastWriteTime, Length
    Write-Host "SHA256: $hash1"
}
catch {
    for ($i = $committedTargets.Count - 1; $i -ge 0; $i--) {
        $state = $committedTargets[$i]
        try {
            if ($state.HadOriginal -and (Test-Path -LiteralPath $state.Backup -PathType Leaf)) {
                [System.IO.File]::Replace($state.Backup, $state.Target, $null)
            }
            elseif (-not $state.HadOriginal -and (Test-Path -LiteralPath $state.Target -PathType Leaf)) {
                Remove-Item -LiteralPath $state.Target -Force -ErrorAction Stop
            }
        }
        catch {
            Write-Warning "Geri alma basarisiz; yedek dosyayi koruyun: $($state.Backup)"
        }
    }
    Write-Host "ZIP guncellemesi basarisiz oldu: $($_.Exception.Message)"
    exit 1
}
finally {
    if ($archive) { $archive.Dispose() }
    Remove-Item -LiteralPath $zipStage -Force -ErrorAction SilentlyContinue
    foreach ($state in $stagedTargets) {
        Remove-Item -LiteralPath $state.Stage -Force -ErrorAction SilentlyContinue
    }
}
