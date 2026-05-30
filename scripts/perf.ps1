<#
.SYNOPSIS
    Runs a performance test using the hexadb CLI.
#>

param(
    [int]$Count = 100000
)

$ErrorActionPreference = "Stop"

& "$PSScriptRoot/run-cli.ps1" perf testperf --count $Count
