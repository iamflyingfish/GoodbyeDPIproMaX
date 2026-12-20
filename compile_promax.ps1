$ErrorActionPreference = "Stop"

$dir = $PSScriptRoot
$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$src = Join-Path $dir "GoodbyeDPI_GUI.cs"
$out = Join-Path $dir "GoodbyeDPI_ProMAX.exe"
$ico = Join-Path $dir "core\app.ico"
if (-not (Test-Path -LiteralPath $ico)) { $ico = Join-Path $dir "app.ico" }
$manifest = Join-Path $dir "core\app.manifest"
if (-not (Test-Path -LiteralPath $manifest)) { $manifest = Join-Path $dir "app.manifest" }
$tempOut = Join-Path $dir ("GoodbyeDPI_ProMAX.build." + [Guid]::NewGuid().ToString("N") + ".exe")
$backup = Join-Path $dir ("GoodbyeDPI_ProMAX.backup." + [Guid]::NewGuid().ToString("N") + ".exe")
$exitCode = 0

try {
    $wingRes = Join-Path $dir "falcon_wing.png"
    $tailRes = Join-Path $dir "falcon_tail.png"

    foreach ($requiredPath in @($csc, $src, $ico, $manifest)) {
        if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
            throw "Gerekli dosya bulunamadi: $requiredPath"
        }
    }

    # Keep core\app.manifest assemblyIdentity version synced with version.json.
    $versionJsonPath = Join-Path $dir "version.json"
    if (Test-Path -LiteralPath $versionJsonPath -PathType Leaf) {
        try {
            $vj = [System.IO.File]::ReadAllText($versionJsonPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
            if ($vj -and $vj.version) {
                $parts = @($vj.version.ToString().Trim().TrimStart('v', 'V').Split('.') | Where-Object { $_ -match '^\d+$' })
                while ($parts.Count -lt 4) { $parts += "0" }
                $manifestVer = ($parts[0..3] -join '.')
                $mText = [System.IO.File]::ReadAllText($manifest, [System.Text.Encoding]::UTF8)
                $mUpdated = [System.Text.RegularExpressions.Regex]::Replace(
                    $mText,
                    '(<assemblyIdentity\s+version=")[^"]*(")',
                    ('${1}' + $manifestVer + '${2}'),
                    1
                )
                if ($mUpdated -ne $mText) {
                    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
                    [System.IO.File]::WriteAllText($manifest, $mUpdated, $utf8NoBom)
                    Write-Host "app.manifest surumu esitlendi: $manifestVer"
                }
            }
        } catch {
            Write-Warning "app.manifest surumu esitlenemedi: $($_.Exception.Message)"
        }
    }

    if ([System.IO.Path]::GetFileName($out) -eq "GoodbyeDPI_ProMAX.exe" -and (Get-Process -Name "GoodbyeDPI_ProMAX" -ErrorAction SilentlyContinue)) {
        Write-Host "Bilgi: GoodbyeDPI_ProMAX su an acik; NTFS canli yeniden adlandirma (_old.exe) ile yeni EXE yazilacak."
    }

    $compilerArgs = @(
        "/nologo",
        "/warn:4",
        "/warnaserror+",
        "/target:winexe",
        "/optimize+",
        "/win32icon:$ico",
        "/win32manifest:$manifest"
    )
    if (Test-Path -LiteralPath $wingRes -PathType Leaf) {
        $compilerArgs += "/resource:$wingRes,falcon_wing.png"
    }
    if (Test-Path -LiteralPath $tailRes -PathType Leaf) {
        $compilerArgs += "/resource:$tailRes,falcon_tail.png"
    }
    $compilerArgs += @(
        "/out:$tempOut",
        $src
    )

    Write-Host "GoodbyeDPI Pro MAX derleniyor (uyarilar hata sayilir)..."
    $compilerOutput = & $csc $compilerArgs 2>&1
    $compilerExitCode = $LASTEXITCODE
    foreach ($line in $compilerOutput) { Write-Host $line }
    if ($compilerExitCode -ne 0) {
        throw "Derleyici basarisiz oldu (cikis kodu $compilerExitCode). Mevcut EXE korunmustur."
    }
    if (-not (Test-Path -LiteralPath $tempOut -PathType Leaf) -or (Get-Item -LiteralPath $tempOut).Length -le 0) {
        throw "Derleyici basarili kod dondurdu ancak gecerli gecici EXE olusmadi. Mevcut EXE korunmustur."
    }

    try {
        $cert = Get-Item 'Cert:\CurrentUser\My\CB4191136051DDA02CDFC90D8D4CAE152D4B0DFF' -ErrorAction SilentlyContinue
        if ($cert) {
            Write-Host "Authenticode dijital imzasi uygulaniyor..."
            $sig = Set-AuthenticodeSignature -FilePath $tempOut -Certificate $cert -TimestampServer 'http://timestamp.digicert.com' -ErrorAction SilentlyContinue
            if (-not $sig -or ($sig.Status -ne "UnknownError" -and $sig.Status -ne "Valid")) {
                Set-AuthenticodeSignature -FilePath $tempOut -Certificate $cert -ErrorAction SilentlyContinue | Out-Null
            }
        }
    } catch {}

    if (Test-Path -LiteralPath $out -PathType Leaf) {
        try {
            [System.IO.File]::Replace($tempOut, $out, $backup)
            Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
        } catch {
            $oldExe = Join-Path $dir "GoodbyeDPI_ProMAX_old.exe"
            if (Test-Path -LiteralPath $oldExe -PathType Leaf) {
                try { Remove-Item -LiteralPath $oldExe -Force -ErrorAction Stop } catch {
                    $oldExe = Join-Path $dir ("GoodbyeDPI_ProMAX_old" + [DateTime]::UtcNow.Ticks + ".exe")
                }
            }
            Move-Item -LiteralPath $out -Destination $oldExe -Force
            [System.IO.File]::Move($tempOut, $out)
        }
    } else {
        [System.IO.File]::Move($tempOut, $out)
    }

    Write-Host "BUILD SUCCESS: compiler exit code 0; /warn:4 and warnings-as-errors enabled."
}
catch {
    Write-Host "BUILD FAILED: $($_.Exception.Message)"
    $exitCode = 1
}
finally {
    Remove-Item -LiteralPath $tempOut -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
    Get-ChildItem -Path $dir -Filter "GoodbyeDPI_ProMAX.backup.*.exe" -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue }
    Get-ChildItem -Path $dir -Filter "GoodbyeDPI_ProMAX_old*.exe" -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue }
}

exit $exitCode
