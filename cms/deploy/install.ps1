[CmdletBinding()]
param(
    [string]$Version = "",
    [string]$Repo = "OpenDash-CMS/opendash-cms",
    [string]$InstallDir = "",
    [string]$BaseUrl = "",
    [switch]$NoPath,
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

if ($Repo -notmatch '^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$') {
    throw "Invalid -Repo '$Repo'. Expected format: owner/repo."
}

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw "LOCALAPPDATA is unset; specify -InstallDir explicitly."
    }
    $InstallDir = Join-Path $env:LOCALAPPDATA "OpenDash\bin"
}

if ([string]::IsNullOrWhiteSpace($BaseUrl) -and -not [string]::IsNullOrWhiteSpace($env:OPENDASH_DOWNLOAD_BASE_URL)) {
    $BaseUrl = $env:OPENDASH_DOWNLOAD_BASE_URL
}

if ([string]::IsNullOrWhiteSpace($BaseUrl)) {
    $BaseUrl = "https://github.com/$Repo/releases"
} elseif ($BaseUrl -notmatch '^(https://|http://(127\.0\.0\.1|localhost|\[::1\])(:[0-9]+)?)') {
    throw "BaseUrl must use https:// (or loopback http://)."
}
$BaseUrl = $BaseUrl.TrimEnd('/')

$Tag = ""
if ([string]::IsNullOrWhiteSpace($Version)) {
    $IndexUrl = "$BaseUrl/latest/download/release-index.json"
    if ($DryRun) {
        Write-Host "[dry-run] Would resolve latest release from $IndexUrl"
        Write-Host "[dry-run] Target install dir: $InstallDir"
        return
    }
    $IndexResp = Invoke-RestMethod -Uri $IndexUrl -UseBasicParsing
    $Tag = [string]$IndexResp.tag
} else {
    $Tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
}

if ($Tag -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$') {
    throw "Invalid release tag '$Tag'."
}

$Target = "x86_64-pc-windows-msvc"
$Stem = "opendash-$Tag-$Target"
$ArchiveName = "$Stem.zip"
$ArchiveUrl = "$BaseUrl/download/$Tag/$ArchiveName"
$SumsUrl = "$BaseUrl/download/$Tag/SHA256SUMS.txt"

if ($DryRun) {
    Write-Host "[dry-run] Tag     : $Tag"
    Write-Host "[dry-run] Archive : $ArchiveUrl"
    Write-Host "[dry-run] Checksum: $SumsUrl"
    Write-Host "[dry-run] Install : $InstallDir"
    return
}

$TempDir = Join-Path ([IO.Path]::GetTempPath()) ("opendash-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

try {
    $SumsPath = Join-Path $TempDir "SHA256SUMS.txt"
    $ArchivePath = Join-Path $TempDir $ArchiveName
    $ExtractDir = Join-Path $TempDir "extract"

    Invoke-WebRequest -Uri $SumsUrl -OutFile $SumsPath -UseBasicParsing
    Invoke-WebRequest -Uri $ArchiveUrl -OutFile $ArchivePath -UseBasicParsing

    $ExpectedSha = ""
    foreach ($line in (Get-Content -Path $SumsPath)) {
        $trimmed = $line.Trim()
        if ($trimmed -match '^(?i)([0-9a-f]{64})\s+\*?([^\s]+)$') {
            if ($Matches[2] -eq $ArchiveName) {
                $ExpectedSha = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if ([string]::IsNullOrWhiteSpace($ExpectedSha)) {
        throw "Checksum entry for '$ArchiveName' missing in SHA256SUMS.txt."
    }

    $ActualSha = (Get-FileHash -Algorithm SHA256 -Path $ArchivePath).Hash.ToLowerInvariant()
    if ($ActualSha -ne $ExpectedSha) {
        throw "SHA-256 verification failed for '$ArchiveName' (expected $ExpectedSha, got $ActualSha)."
    }

    New-Item -ItemType Directory -Path $ExtractDir -Force | Out-Null
    Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir -Force

    $BundleRoot = Join-Path $ExtractDir $Stem
    $SrcExe = Join-Path $BundleRoot "opendash.exe"
    if (-not (Test-Path -LiteralPath $SrcExe -PathType Leaf)) {
        throw "Extracted archive missing '$Stem\opendash.exe'."
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    if (Test-Path -LiteralPath (Join-Path $BundleRoot "SOURCE.md")) {
        $Docs = Join-Path $InstallDir "docs/$Tag"
        New-Item -ItemType Directory -Path $Docs -Force | Out-Null
        foreach ($Doc in @("LICENSE","NOTICE","THIRD_PARTY_NOTICES.txt","SOURCE.md")) {
            Copy-Item -LiteralPath (Join-Path $BundleRoot $Doc) -Destination $Docs -Force -ErrorAction Stop
        }
        Write-Host "Source and licenses: $Docs/SOURCE.md"
    }
    $DestExe = Join-Path $InstallDir "opendash.exe"
    try {
        Copy-Item -LiteralPath $SrcExe -Destination $DestExe -Force
    } catch [IO.IOException] {
        throw "Cannot overwrite '$DestExe' because OpenDash is running. Stop any running 'opendash' server and re-run."
    }

    $SrcQuickstart = Join-Path $BundleRoot "QUICKSTART.md"
    if (Test-Path -LiteralPath $SrcQuickstart -PathType Leaf) {
        Copy-Item -LiteralPath $SrcQuickstart -Destination (Join-Path $InstallDir "QUICKSTART.md") -Force
    }

    if (-not $NoPath) {
        $NormInstall = $InstallDir.TrimEnd('\')
        $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
        $Entries = @()
        if (-not [string]::IsNullOrWhiteSpace($UserPath)) {
            $Entries = $UserPath.Split(';') | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
        }
        $HasEntry = $false
        foreach ($entry in $Entries) {
            if ($entry.TrimEnd('\').Equals($NormInstall, [StringComparison]::OrdinalIgnoreCase)) {
                $HasEntry = $true
                break
            }
        }
        if (-not $HasEntry) {
            $Updated = ($Entries + $InstallDir) -join ';'
            [Environment]::SetEnvironmentVariable("Path", $Updated, "User")
        }
        if ($env:Path -notlike "*$NormInstall*") {
            $env:Path = "$InstallDir;$env:Path"
        }
    }

    Write-Host "Installed OpenDash $Tag to $DestExe"
    Write-Host "Next steps:"
    Write-Host "  opendash init .\my-site"
    Write-Host "  opendash serve --site .\my-site --open"
} finally {
    if (Test-Path -LiteralPath $TempDir) {
        Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
