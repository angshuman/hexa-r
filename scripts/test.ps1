<#
.SYNOPSIS
    Runs cargo test for hexadb-rust, automatically using the gnu toolchain on Windows.

.DESCRIPTION
    This script works around the common broken MSVC linker issue on Windows.
    It prefers the stable-x86_64-pc-windows-gnu toolchain when running on Windows.

.EXAMPLE
    .\scripts\test.ps1
    .\scripts\test.ps1 -- --ignored
#>

param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$CargoArgs
)

$ErrorActionPreference = "Stop"

$toolchain = ""
if ($IsWindows -or $env:OS -like "*Windows*") {
    $toolchain = "+stable-x86_64-pc-windows-gnu"
    Write-Host "Windows detected - using gnu toolchain: $toolchain" -ForegroundColor Cyan
}

$command = "cargo $toolchain test $($CargoArgs -join ' ')"
Write-Host "Running: $command" -ForegroundColor DarkGray

Invoke-Expression $command
