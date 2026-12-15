[CmdletBinding()]
param(
    [string]$Prefix = "$env:LOCALAPPDATA\CharCoal",
    [string]$Version = "",
    [string]$Archive = "",
    [string]$SigningKey = "",
    [switch]$AddToPath
)

$ErrorActionPreference = "Stop"
$Repo = if ($env:CHARCOAL_REPO) { $env:CHARCOAL_REPO } else { "yk445kauod-coder/charcoal-lang" }
$Token = if ($env:GH_TOKEN) { $env:GH_TOKEN } elseif ($env:GITHUB_TOKEN) { $env:GITHUB_TOKEN } else { "" }
$Target = "windows-x86_64"

function Get-AuthHeaders {
    if ($Token) {
        return @{ Authorization = "Bearer $Token" }
    }
    return @{}
}

function Invoke-Download([string]$Url, [string]$OutFile) {
    try {
        Invoke-WebRequest -Uri $Url -OutFile $OutFile -Headers (Get-AuthHeaders) -UseBasicParsing
    } catch {
        # Release assets redirect to a storage host that may reject the
        # Authorization header. Retry without it for public downloads.
        Invoke-WebRequest -Uri $Url -OutFile $OutFile -UseBasicParsing
    }
}

function Get-LatestVersion {
    $release = Invoke-RestMethod `
        -Uri "https://api.github.com/repos/$Repo/releases/latest" `
        -Headers (Get-AuthHeaders)
    return $release.tag_name.TrimStart("v")
}

function Get-FileSha256([string]$Path) {
    return (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

$temp = Join-Path ([IO.Path]::GetTempPath()) ("charcoal-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $temp | Out-Null

try {
    $src = $null
    $local = Join-Path $PSScriptRoot "bin\charcoal.exe"
    if (-not $Archive -and (Test-Path $local)) {
        $src = $PSScriptRoot
    } else {
        if (-not $Archive) {
            if (-not $Version) {
                $Version = Get-LatestVersion
            }
            $asset = "charcoal-$Version-$Target.tar.gz"
            $url = "https://github.com/$Repo/releases/download/v$Version/$asset"
            $Archive = Join-Path $temp $asset
            Write-Host "Downloading $asset"
            Invoke-Download $url $Archive
            $shaFile = "$Archive.sha256"
            Invoke-Download "$url.sha256" $shaFile
            $sigFile = "$Archive.sig"
            try {
                Invoke-Download "$url.sig" $sigFile
            } catch {
                Write-Warning "archive signature not found; skipping signature verification"
            }
            $expected = ((Get-Content $shaFile -Raw).Trim() -split '\s+')[0]
            $actual = Get-FileSha256 $Archive
            if ($expected -and ($expected.ToLowerInvariant() -ne $actual)) {
                throw "checksum mismatch for $asset"
            }
        } elseif (-not (Test-Path $Archive)) {
            throw "archive not found: $Archive"
        }

        if ($Archive -like "*.zip") {
            Expand-Archive -Path $Archive -DestinationPath $temp -Force
        } else {
            $tar = Get-Command tar.exe -ErrorAction SilentlyContinue
            if (-not $tar) {
                throw "tar.exe is required to extract .tar.gz archives on Windows 10+."
            }
            & $tar.Source -xzf $Archive -C $temp
            if ($LASTEXITCODE -ne 0) {
                throw "failed to extract $Archive"
            }
        }
        $src = Get-ChildItem -Path $temp -Directory -Filter "charcoal-*" |
            Select-Object -First 1 -ExpandProperty FullName
        if (-not $src) {
            throw "archive does not contain a charcoal-* directory"
        }
    }

    $charcoal = Join-Path $src "bin\charcoal.exe"
    if (-not (Test-Path $charcoal)) {
        throw "package does not contain bin\charcoal.exe"
    }

    $sig = "$Archive.sig"
    $pub = if ($SigningKey) { $SigningKey } else { Join-Path $PSScriptRoot "charcoal-signing.pub" }
    if (Test-Path $sig) {
        if (-not (Test-Path $pub)) {
            # Invoke-Expression installs have no $PSScriptRoot; fetch the
            # pinned key published on main.
            $pub = Join-Path $temp "charcoal-signing.pub"
            Invoke-Download "https://raw.githubusercontent.com/$Repo/main/scripts/charcoal-signing.pub" $pub
        }
        & $charcoal verify $Archive --signature $sig --public-key $pub
        if ($LASTEXITCODE -ne 0) {
            throw "signature verification failed"
        }
    } else {
        Write-Warning "archive signature not found; skipping signature verification"
    }

    if (-not $Version) {
        $Version = (& $charcoal version --json | ConvertFrom-Json).version
    }

    $binDir = Join-Path $Prefix "bin"
    $shareDir = Join-Path $Prefix "share\charcoal-$Version"
    New-Item -ItemType Directory -Force -Path $binDir, $shareDir | Out-Null

    foreach ($name in @("charcoal.exe", "charcoal-ide.exe", "charcoal-lsp.exe")) {
        $source = Join-Path $src "bin\$name"
        if (Test-Path $source) {
            Copy-Item $source (Join-Path $binDir $name) -Force
        }
    }
    Copy-Item (Join-Path $src "*") $shareDir -Recurse -Force

    $uninstallSource = Join-Path $src "uninstall.ps1"
    if (Test-Path $uninstallSource) {
        Copy-Item $uninstallSource (Join-Path $Prefix "uninstall.ps1") -Force
    }

    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CharCoal"
    New-Item -Path $key -Force | Out-Null
    New-ItemProperty -Path $key -Name "DisplayName" -Value "CharCoal $Version" -PropertyType String -Force | Out-Null
    New-ItemProperty -Path $key -Name "DisplayVersion" -Value $Version -PropertyType String -Force | Out-Null
    New-ItemProperty -Path $key -Name "Publisher" -Value "CharCoal" -PropertyType String -Force | Out-Null
    New-ItemProperty -Path $key -Name "InstallLocation" -Value $Prefix -PropertyType String -Force | Out-Null
    New-ItemProperty -Path $key -Name "UninstallString" -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$Prefix\uninstall.ps1`"" -PropertyType String -Force | Out-Null

    if ($AddToPath) {
        $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
        $entries = @($userPath -split ";" | Where-Object { $_ })
        $already = $entries | Where-Object { $_.TrimEnd("\") -ieq $binDir.TrimEnd("\") }
        if (-not $already) {
            $newPath = (@($entries) + $binDir) -join ";"
            [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
            $env:Path = "$binDir;$env:Path"
            Write-Host "Added $binDir to the user PATH."
        } else {
            Write-Host "$binDir is already on the user PATH."
        }
    }

    & (Join-Path $binDir "charcoal.exe") version --json
    Write-Host "Installed CharCoal $Version to $Prefix"
    if (-not $AddToPath) {
        Write-Host "Add $binDir to PATH, or re-run with -AddToPath."
    }
} finally {
    Remove-Item -Recurse -Force $temp -ErrorAction SilentlyContinue
}
