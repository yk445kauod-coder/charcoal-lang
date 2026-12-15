[CmdletBinding()]
param(
    [string]$Prefix = "$env:LOCALAPPDATA\Cortex",
    [switch]$KeepPath
)

$ErrorActionPreference = "Stop"

Get-ChildItem -Path (Join-Path $Prefix "lib") -Directory -Filter "cortex-*" -ErrorAction SilentlyContinue |
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

foreach ($name in @("cortex.exe", "cortex-ide.exe", "cortex-lsp.exe")) {
    Remove-Item (Join-Path $Prefix "bin\$name") -Force -ErrorAction SilentlyContinue
}

Remove-Item (Join-Path $Prefix "uninstall.ps1") -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $Prefix "share") -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Cortex" -Recurse -Force -ErrorAction SilentlyContinue

if (-not $KeepPath) {
    $binDir = Join-Path $Prefix "bin"
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @($userPath -split ";" | Where-Object {
        $_ -and ($_.TrimEnd("\") -ine $binDir.TrimEnd("\"))
    })
    [Environment]::SetEnvironmentVariable("Path", ($entries -join ";"), "User")
}

Write-Host "Removed Cortex from $Prefix"
