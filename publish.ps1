
param(
    [switch]$PrepareOnly,
    [switch]$SkipZipVerify,
    [switch]$AllowX64Only,
    [string]$Token = ""
)

$ErrorActionPreference = "Stop"
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
$ProgressPreference = "SilentlyContinue"

$owner = "iamflyingfish"
$repo = "GoodbyeDPIproMaX"
$branch = "main"
$apiBase = "https://api.github.com/repos/$owner/$repo/contents/"

$appDir = $PSScriptRoot
$programsDir = Split-Path -Parent $appDir
$zipPath = Join-Path $programsDir "GoodbyeDPI-ProMAX.zip"
$primaryFeed = Join-Path $appDir "version.json"
$fallbackFeed = Join-Path $appDir "core\version.json"
$tokenDir = Join-Path $env:LOCALAPPDATA "GoodbyeDPI-ProMAX"
$tokenFile = Join-Path $tokenDir "github_token.txt"
$legacyTokenFile = Join-Path $appDir "github_token.txt"

function Fail($msg) { Write-Host "HATA: $msg"; exit 1 }

if (-not (Test-Path $zipPath)) { Fail "zip bulunamadi: $zipPath" }
if (-not (Test-Path $primaryFeed)) { Fail "birincil feed bulunamadi: $primaryFeed" }
if (-not (Test-Path $fallbackFeed)) { Fail "yedek feed bulunamadi: $fallbackFeed" }

if (-not $PrepareOnly) {
    $packageArchive = $null
    try {
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $packageArchive = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
        $packageEntries = @($packageArchive.Entries | ForEach-Object { $_.FullName })
        $requiredEntries = @(
            "GoodbyeDPI_ProMAX.exe",
            "core/discord_whitelist.txt",
            "core/x86_64/goodbyedpi.exe",
            "core/x86_64/WinDivert.dll",
            "core/x86_64/WinDivert64.sys"
        )
        if (-not $AllowX64Only) {
            $requiredEntries += @(
                "core/x86/goodbyedpi.exe",
                "core/x86/WinDivert.dll",
                "core/x86/WinDivert32.sys"
            )
        }
        $missingEntries = @($requiredEntries | Where-Object { $packageEntries -notcontains $_ })
        if ($missingEntries.Count -gt 0) {
            Fail "Tam yayin durduruldu; ZIP'te gerekli dosya girdileri eksik: $($missingEntries -join ', ')"
        }
        $removedEngineEntries = @($packageEntries | Where-Object { $_ -match '(^|/)(winws\.exe|cygwin1\.dll)$' })
        if ($removedEngineEntries.Count -gt 0) {
            Fail "Tam yayin durduruldu; ZIP kaldirilmis DPI motoru dosyalari (winws.exe / cygwin1.dll) iceriyor."
        }
    } catch {
        if ($_.Exception.Message -like "HATA:*") { throw }
        Fail "ZIP mimari denetimi basarisiz oldu; yayin durduruldu. $($_.Exception.Message)"
    } finally {
        if ($packageArchive) { $packageArchive.Dispose() }
    }
}

$zipHash = (Get-FileHash -Algorithm SHA256 $zipPath).Hash
Write-Host "ZIP: $zipPath"
Write-Host "ZIP_SHA256: $zipHash"

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

$setupPath = Join-Path $programsDir "ProMAX-Setup.exe"
if (-not (Test-Path $setupPath)) { $setupPath = Join-Path $appDir "ProMAX-Setup.exe" }
$setupHash = ""
if (Test-Path $setupPath) {
    $setupHash = (Get-FileHash -Algorithm SHA256 $setupPath).Hash
    Write-Host "SETUP: $setupPath"
    Write-Host "SETUP_SHA256: $setupHash"
}

function Sync-FeedSha($path) {
    $text = [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8)
    $updated = $text
    $eol = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    if ($text -match '"sha256"\s*:\s*"[^"]*"') {
        $updated = [System.Text.RegularExpressions.Regex]::Replace($updated, '"sha256"\s*:\s*"[^"]*"', '"sha256": "' + $zipHash + '"', 1)
    } else {
        $rx = [System.Text.RegularExpressions.Regex]::new('("download_url"\s*:\s*"[^"]*",)\r?\n')
        if ($updated -match '"download_url"\s*:\s*"[^"]*",') {
            $updated = $rx.Replace($updated, ('$1' + $eol + '  "sha256": "' + $zipHash + '",' + $eol), 1)
        } else {
            Fail "feed'de download_url satiri bulunamadi: $path"
        }
    }
    if ($setupHash) {
        $setupUrl = "https://raw.githubusercontent.com/$owner/$repo/$branch/ProMAX-Setup.exe"
        if ($updated -match '"setup_url"\s*:\s*"[^"]*"') {
            $updated = [System.Text.RegularExpressions.Regex]::Replace($updated, '"setup_url"\s*:\s*"[^"]*"', '"setup_url": "' + $setupUrl + '"', 1)
        } else {
            $rxS = [System.Text.RegularExpressions.Regex]::new('("sha256"\s*:\s*"[^"]*",)\r?\n')
            $updated = $rxS.Replace($updated, ('$1' + $eol + '  "setup_url": "' + $setupUrl + '",' + $eol), 1)
        }
        if ($updated -match '"setup_sha256"\s*:\s*"[^"]*"') {
            $updated = [System.Text.RegularExpressions.Regex]::Replace($updated, '"setup_sha256"\s*:\s*"[^"]*"', '"setup_sha256": "' + $setupHash + '"', 1)
        } else {
            $rxSS = [System.Text.RegularExpressions.Regex]::new('("setup_url"\s*:\s*"[^"]*",)\r?\n')
            $updated = $rxSS.Replace($updated, ('$1' + $eol + '  "setup_sha256": "' + $setupHash + '",' + $eol), 1)
        }
    }
    if ($updated -ne $text) {
        [System.IO.File]::WriteAllText($path, $updated, $utf8NoBom)
        Write-Host "  sha guncellendi: $path"
    } else {
        Write-Host "  sha zaten guncel: $path"
    }
    try { $parsedFeed = [System.IO.File]::ReadAllText($path, [System.Text.Encoding]::UTF8) | ConvertFrom-Json }
    catch { Fail "feed JSON bozuk: $path ($($_.Exception.Message))" }
    if ($parsedFeed.sha256 -ne $zipHash) { Fail "sha yazilamadi: $path" }
}

Write-Host "--- feed sha senkronu ---"
Sync-FeedSha $primaryFeed
Sync-FeedSha $fallbackFeed

$localVer = ([System.IO.File]::ReadAllText($primaryFeed, [System.Text.Encoding]::UTF8) | ConvertFrom-Json).version
Write-Host "FEED_VERSION: $localVer"

# Generate SHA256SUMS.txt beside release artifacts.
$sumsLines = New-Object System.Collections.Generic.List[string]
$sumsLines.Add("$zipHash *$(Split-Path -Leaf $zipPath)")
if ($setupHash) {
    $sumsLines.Add("$setupHash *$(Split-Path -Leaf $setupPath)")
}
$appExePath = Join-Path $appDir "GoodbyeDPI_ProMAX.exe"
if (Test-Path -LiteralPath $appExePath -PathType Leaf) {
    $appExeHash = (Get-FileHash -Algorithm SHA256 $appExePath).Hash
    $sumsLines.Add("$appExeHash *GoodbyeDPI_ProMAX.exe")
}
$sumsPath = Join-Path $programsDir "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($sumsPath, (($sumsLines -join "`r`n") + "`r`n"), $utf8NoBom)
Write-Host "SHA256SUMS yazildi: $sumsPath"

# Pre-release local Windows Defender scan (blocks publish if threat detected).
$mpCmd = Join-Path $env:ProgramFiles "Windows Defender\MpCmdRun.exe"
if (Test-Path -LiteralPath $mpCmd -PathType Leaf) {
    $scanTargets = @($zipPath)
    if (Test-Path -LiteralPath $setupPath -PathType Leaf) { $scanTargets += $setupPath }
    if (Test-Path -LiteralPath $appExePath -PathType Leaf) { $scanTargets += $appExePath }
    foreach ($t in $scanTargets) {
        Write-Host "Defender taraniyor: $(Split-Path -Leaf $t)"
        $scanOut = & $mpCmd -Scan -ScanType 3 -File $t 2>&1
        $scanExit = $LASTEXITCODE
        if ($scanExit -eq 2) {
            Fail "Windows Defender tehdit tespit etti ($(Split-Path -Leaf $t))! Yayin durduruldu.`n$($scanOut -join "`n")"
        } elseif ($scanExit -ne 0) {
            Write-Warning "Defender taramasi tamamlanamadi ($(Split-Path -Leaf $t), kod: $scanExit)."
        }
    }
} else {
    Write-Warning "MpCmdRun.exe bulunamadi; yerel Defender taramasi atlandi."
}

if ($PrepareOnly) {
    Write-Host "PREPARE_ONLY tamam: feed'ler bu zip ile hizali ($zipHash). Yukleme yapilmadi."
    exit 0
}

if (-not $Token) {
    if (Test-Path $tokenFile) {
        $Token = ([System.IO.File]::ReadAllText($tokenFile, [System.Text.Encoding]::UTF8)).Trim()
    } elseif (Test-Path $legacyTokenFile) {
        $Token = ([System.IO.File]::ReadAllText($legacyTokenFile, [System.Text.Encoding]::UTF8)).Trim()
    } elseif ($env:GITHUB_TOKEN) { $Token = $env:GITHUB_TOKEN } elseif ($env:GH_TOKEN) { $Token = $env:GH_TOKEN }
}
if (-not $Token) {
    Write-Host ""
    Write-Host "TOKEN YOK - otomatik yayin icin tek seferlik kurulum gerekli:"
    Write-Host "  1) https://github.com/settings/tokens?type=beta  (Fine-grained tokens -> Generate new token)"
    Write-Host "  2) Repository access: Only select repositories -> $owner/$repo"
    Write-Host "  3) Permissions -> Repository permissions -> Contents: Read and write"
    Write-Host "  4) Token'i tek satir olarak su dosyaya kaydet: $tokenFile"
    Write-Host "  Sonrasinda: powershell -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    exit 2
}
if (-not $Token.StartsWith("github_pat_") -and -not $Token.StartsWith("ghp_")) {
    Write-Host "UYARI: token bicimi beklenenden farkli (github_pat_ / ghp_) - yine de deneniyor."
}

$headers = @{
    Authorization = "Bearer $Token"
    "User-Agent" = "GoodbyeDPI-ProMAX-Publisher/1.0"
    Accept = "application/vnd.github+json"
}

try {
    $remoteFeedResponse = Invoke-RestMethod -Method Get -Uri ($apiBase + "version.json?ref=" + $branch) -Headers $headers
    if ($remoteFeedResponse -and $remoteFeedResponse.content -and $remoteFeedResponse.encoding -eq "base64") {
        $remoteFeedText = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String(($remoteFeedResponse.content -replace '\s', '')))
        $remoteFeedSanitized = [System.Text.RegularExpressions.Regex]::Replace($remoteFeedText, ',\s*([\]\}])', '$1')
        $remoteFeed = $remoteFeedSanitized | ConvertFrom-Json
        $remoteVersion = [Version]::Parse([string]$remoteFeed.version)
        $localVersionParsed = [Version]::Parse([string]$localVer)
        if ($localVersionParsed -lt $remoteVersion) {
            Fail "Yerel surum ($localVer), GitHub'daki surumden ($($remoteFeed.version)) eski; yayin durduruldu."
        }
        if ($localVersionParsed -eq $remoteVersion -and $remoteFeed.sha256 -ne $zipHash) {
            Fail "Surum ayni ($localVer) ancak ZIP SHA-256 farkli. Otomatik guncelleme icin iki version.json dosyasindaki surumu artirin."
        }
    } else {
        Fail "GitHub'daki birincil feed okunamadi veya base64 olarak donmedi; yayin durduruldu."
    }
} catch {
    $remoteCode = 0
    if ($_.Exception.Response) { try { $remoteCode = [int]$_.Exception.Response.StatusCode } catch {} }
    if ($remoteCode -eq 404) {
        Write-Host "Uzak birincil feed henuz yok; ilk yayin olarak devam ediliyor."
    } else {
        Fail "Uzak feed surum denetimi yapilamadi; yayin guvenli sekilde durduruldu. $($_.Exception.Message)"
    }
}

function Get-RepoFileSha($relPath) {
    try {
        $r = Invoke-RestMethod -Method Get -Uri ($apiBase + $relPath + "?ref=" + $branch) -Headers $headers
        return $r.sha
    } catch {
        $code = 0
        if ($_.Exception.Response) { try { $code = [int]$_.Exception.Response.StatusCode } catch {} }
        if ($code -eq 404) { return $null }
        throw
    }
}

function Publish-RepoFile($relPath, $localPath, $message) {
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        try {
            $sha = Get-RepoFileSha $relPath
            $b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($localPath))
            $payload = @{ message = $message; content = $b64; branch = $branch }
            if ($sha) { $payload.sha = $sha }
            $json = $payload | ConvertTo-Json -Compress
            $r = Invoke-RestMethod -Method Put -Uri ($apiBase + $relPath) -Headers $headers -Body ([System.Text.Encoding]::UTF8.GetBytes($json)) -ContentType "application/json; charset=utf-8"
            $commit = ""
            try { $commit = $r.commit.sha.Substring(0, 7) } catch {}
            Write-Host ("  YUKLENDI: {0}  (commit {1})" -f $relPath, $commit)
            return
        } catch {
            $code = 0
            if ($_.Exception.Response) { try { $code = [int]$_.Exception.Response.StatusCode } catch {} }
            Write-Host ("  deneme {0}/3 basarisiz ({1}) {2}: {3}" -f $attempt, $code, $relPath, $_.Exception.Message)
            if ($attempt -eq 3) { throw }
            Start-Sleep -Seconds (2 * $attempt)
        }
    }
}

Write-Host "--- yukleniyor ---"
Publish-RepoFile "GoodbyeDPI-ProMAX.zip" $zipPath ("v" + $localVer)
if (Test-Path $setupPath) {
    Publish-RepoFile "ProMAX-Setup.exe" $setupPath ("v" + $localVer + " setup")
}
Publish-RepoFile "core/version.json"    $fallbackFeed ("v" + $localVer)
Publish-RepoFile "version.json"         $primaryFeed  ("v" + $localVer)

Write-Host "--- canli dogrulama ---"
$rawBase = "https://raw.githubusercontent.com/$owner/$repo/$branch/"
$ok = $true

function Get-Raw($rel) {
    $cb = [DateTime]::UtcNow.Ticks
    $u = $rawBase + $rel + "?cb=" + $cb
    $wc = New-Object System.Net.WebClient
    $wc.Headers.Add("User-Agent", "GoodbyeDPI-ProMAX-Publisher/1.0")
    try { return $wc.DownloadString($u) } finally { $wc.Dispose() }
}

$vOk = $false; $fOk = $false; $zOk = $false
for ($i = 1; $i -le 8; $i++) {
    try {
        $pRaw = Get-Raw "version.json" | ConvertFrom-Json
        if ($pRaw.version -eq $localVer -and $pRaw.sha256 -eq $zipHash) { $vOk = $true }
    } catch {}
    try {
        $fRaw = Get-Raw "core/version.json" | ConvertFrom-Json
        if ($fRaw.version -eq $localVer -and $fRaw.sha256 -eq $zipHash) { $fOk = $true }
    } catch {}
    if ($vOk -and $fOk) { break }
    Start-Sleep -Seconds 5
}

if (-not $SkipZipVerify) {
    $tmpZip = Join-Path $env:TEMP ("gdp_verify_" + [Guid]::NewGuid().ToString() + ".zip")
    try {
        $wc2 = New-Object System.Net.WebClient
        $wc2.Headers.Add("User-Agent", "GoodbyeDPI-ProMAX-Publisher/1.0")
        try { $wc2.DownloadFile($rawBase + "GoodbyeDPI-ProMAX.zip", $tmpZip) } finally { $wc2.Dispose() }
        $zHash = (Get-FileHash -Algorithm SHA256 $tmpZip).Hash
        if ($zHash -eq $zipHash) { $zOk = $true } else { Write-Host "  zip uzak hash farkli: $zHash" }
    } catch { Write-Host "  zip indirilemedi: $($_.Exception.Message)" }
    finally { Remove-Item -LiteralPath $tmpZip -Force -ErrorAction SilentlyContinue }
} else {
    $zOk = $true
    Write-Host "  (zip dogrulamasi atlandi: -SkipZipVerify)"
}

Write-Host ""
Write-Host "=== YAYIN ZINCIRI ==="
Write-Host ("  Yerel zip hash : {0}" -f $zipHash)
Write-Host ("  Birincil feed  : {0}" -f $(if ($vOk) { "OK (v" + $localVer + ", sha eslesiyor)" } else { "BASARISIZ" }))
Write-Host ("  Yedek feed     : {0}" -f $(if ($fOk) { "OK (v" + $localVer + ", sha eslesiyor)" } else { "BASARISIZ" }))
Write-Host ("  Uzak zip hash  : {0}" -f $(if ($zOk) { "OK" } else { "BASARISIZ" }))

if ($vOk -and $fOk -and $zOk) {
    Write-Host "SONUC: YAYIN TAMAM - tum kullanicilar bir sonraki denetimde otomatik guncellenir."
    exit 0
} else {
    Write-Host "SONUC: DOGRULAMA TAMAMLANMADI - birkac dakika sonra tekrar calistirin (GitHub onbellegi tazeleniyor olabilir)."
    exit 3
}
