<#
.SYNOPSIS
    Runs the hexadb CLI binary with the correct toolchain on Windows.
#>

param(
    [Parameter(ValueFromRemainingArguments = $true, Position=0)]
    [string[]]$Args
)

$ErrorActionPreference = "Stop"

$toolchain = ""
if ($IsWindows -or $env:OS -like "*Windows*") {
    $toolchain = "+stable-x86_64-pc-windows-gnu"
}

$command = "cargo $toolchain run --features cli --bin hexadb -- $($Args -join ' ')"
Write-Host "Running: $command" -ForegroundColor DarkGray

Invoke-Expression $command
