# Run in Windows PowerShell or PowerShell 7 from the Windows checkout.
[CmdletBinding()]
param([switch]$Smoke)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
function Invoke-PacerBuildStep {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program exited with code $LASTEXITCODE"
    }
}
Push-Location $root
$previous = $env:CARGO_TARGET_DIR
try {
    $env:CARGO_TARGET_DIR = Join-Path $root 'desktop\target'
    Invoke-PacerBuildStep npm.cmd @('ci','--no-audit','--no-fund')
    Invoke-PacerBuildStep npm.cmd @('run','build')
    & (Join-Path $PSScriptRoot 'test-windows-docking.ps1')
    foreach ($manifest in @('src-tauri/Cargo.toml', 'desktop/Cargo.toml')) {
        Invoke-PacerBuildStep cargo @('test','--locked','--manifest-path',$manifest)
    }
    Invoke-PacerBuildStep cargo @('build','--release','--locked','--manifest-path','desktop/Cargo.toml')
    $binary = Join-Path $env:CARGO_TARGET_DIR 'release\codex-pacer-desktop.exe'
    if ($Smoke) {
        # Hidden WebView2 fixtures require an interactive desktop. No live RPC.
        foreach ($mode in @('--background-smoke', '--ui-smoke')) {
            $process = Start-Process -FilePath $binary -ArgumentList $mode -PassThru -Wait
            if ($process.ExitCode -ne 0) { throw "$mode failed ($($process.ExitCode))" }
        }
    }
    Get-FileHash -Algorithm SHA256 $binary
} finally {
    $env:CARGO_TARGET_DIR = $previous
    Pop-Location
}
