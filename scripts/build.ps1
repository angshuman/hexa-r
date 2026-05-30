<#
.SYNOPSIS
    Builds hexadb (library by default, or with --cli for the binary).
#>

param(
    [switch]$Cli,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$CargoArgs
)

$ErrorActionPreference = "Stop"

$toolchain = ""
if ($IsWindows -or $env:OS -like "*Windows*") {
    $toolchain = "+stable-x86_64-pc-windows-gnu"
    Write-Host "Windows detected - using gnu toolchain" -ForegroundColor Cyan
}

$features = ""
if ($Cli) {
    $features = "--features cli"
}

$command = "cargo $toolchain build $features $($CargoArgs -join ' ')"
Write-Host "Running: $command" -ForegroundColor DarkGray

Invoke-Expression $command
