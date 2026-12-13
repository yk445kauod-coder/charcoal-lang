[CmdletBinding()]
param(
    [string]$Prefix = "$env:LOCALAPPDATA\CharCoal",
    [switch]$KeepPath
)

$ErrorActionPreference = "Stop"

Get-ChildItem -Path (Join-Path $Prefix "lib") -Directory -Filter "charcoal-*" -ErrorAction SilentlyContinue |
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

foreach ($name in @("charcoal.exe", "charcoal-ide.exe", "charcoal-lsp.exe")) {
    Remove-Item (Join-Path $Prefix "bin\$name") -Force -ErrorAction SilentlyContinue
}

Remove-Item (Join-Path $Prefix "uninstall.ps1") -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $Prefix "share") -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CharCoal" -Recurse -Force -ErrorAction SilentlyContinue

if (-not $KeepPath) {
    $binDir = Join-Path $Prefix "bin"
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @($userPath -split ";" | Where-Object {
        $_ -and ($_.TrimEnd("\") -ine $binDir.TrimEnd("\"))
    })
    [Environment]::SetEnvironmentVariable("Path", ($entries -join ";"), "User")
}

Write-Host "Removed CharCoal from $Prefix"
