#Requires -Version 7.0
[CmdletBinding()]
param([switch]$Offline)

$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }

    $metadata = cargo metadata --format-version 1 --no-deps @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata.' }
    $target = ($metadata | ConvertFrom-Json).target_directory
    $output = Join-Path $target 'LinkEcho-Slint-x64.exe'

    # Read Cargo's actual artifact path, including custom target directories.
    $artifact = cargo build --bin LinkEcho --release --message-format=json-render-diagnostics @flags |
        ForEach-Object {
            $msg = $_ | ConvertFrom-Json
            if ($msg.reason -eq 'compiler-artifact' -and $msg.target.name -eq 'LinkEcho' -and $msg.executable) {
                $msg.executable
            }
        }
    if ($LASTEXITCODE -ne 0 -or !$artifact) { throw 'LinkEcho release build failed.' }

    $binary = [System.IO.BinaryReader]::new([System.IO.File]::OpenRead($artifact))
    try {
        $binary.BaseStream.Position = 0x3c
        $binary.BaseStream.Position = $binary.ReadInt32()
        if ($binary.ReadUInt32() -ne 0x4550 -or $binary.ReadUInt16() -ne 0x8664) {
            throw 'Build with the x86_64-pc-windows-msvc toolchain.'
        }
    } finally {
        $binary.Dispose()
    }

    Copy-Item -LiteralPath $artifact -Destination $output -Force
    if ((Get-FileHash -LiteralPath $artifact).Hash -ne (Get-FileHash -LiteralPath $output).Hash) {
        throw 'The portable EXE differs from the compiled binary.'
    }
    Get-Item -LiteralPath $output | Select-Object FullName, Length
} finally {
    Pop-Location
}
