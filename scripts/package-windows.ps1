# Run in Windows PowerShell or PowerShell 7 from the Windows checkout.
# Builds an unsigned per-user NSIS installer via Tauri v2 CLI and writes SHA256SUMS.
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [switch]$SkipTests,
    [switch]$Smoke
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'desktop'
$outDir = Join-Path $root 'build\windows'

function Invoke-PacerStep {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program exited with code $LASTEXITCODE"
    }
}

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if ((Test-Path $cargoBin) -and -not ($env:PATH -split ';' | Where-Object { $_ -eq $cargoBin })) {
    $env:PATH = "$cargoBin;$env:PATH"
}

$previousTarget = $env:CARGO_TARGET_DIR
try {
    $env:CARGO_TARGET_DIR = Join-Path $desktop 'target'
    Push-Location $root

    if (-not $SkipBuild) {
        if (-not (Test-Path (Join-Path $root 'node_modules'))) {
            Invoke-PacerStep npm.cmd @('ci', '--no-audit', '--no-fund')
        }
        Invoke-PacerStep npm.cmd @('run', 'build')
        if (-not $SkipTests) {
            & (Join-Path $PSScriptRoot 'test-windows-docking.ps1')
            foreach ($manifest in @('src-tauri/Cargo.toml', 'desktop/Cargo.toml')) {
                Invoke-PacerStep cargo @('test', '--locked', '--manifest-path', $manifest)
            }
        }
        Invoke-PacerStep cargo @('build', '--release', '--locked', '--manifest-path', 'desktop/Cargo.toml')
    }

    $binary = Join-Path $env:CARGO_TARGET_DIR 'release\codex-pacer-desktop.exe'
    if (-not (Test-Path $binary)) {
        throw "Release binary not found at $binary"
    }

    if ($Smoke) {
        foreach ($mode in @('--background-smoke', '--ui-smoke')) {
            $process = Start-Process -FilePath $binary -ArgumentList $mode -PassThru -Wait
            if ($process.ExitCode -ne 0) { throw "$mode failed ($($process.ExitCode))" }
        }
    }

    Pop-Location
    Push-Location $desktop

    # Bundle the already-built release binary using Tauri v2 CLI without mutating package.json.
    Invoke-PacerStep npx.cmd @('--yes', '@tauri-apps/cli@2', 'bundle', '--bundles', 'nsis', '--no-sign', '--config', 'tauri.windows.conf.json')

    $nsisDir = Join-Path $env:CARGO_TARGET_DIR 'release\bundle\nsis'
    $setup = Get-ChildItem -Path $nsisDir -Filter '*-setup.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $setup) {
        throw "No NSIS setup executable found in $nsisDir"
    }

    $conf = Get-Content -Raw -Path (Join-Path $desktop 'tauri.conf.json') | ConvertFrom-Json
    $version = $conf.version
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $installerName = "Codex-Pacer-$version-windows-x64-setup.exe"
    $installerPath = Join-Path $outDir $installerName
    Copy-Item -Force -Path $setup.FullName -Destination $installerPath

    $installerHash = (Get-FileHash -Algorithm SHA256 $installerPath).Hash.ToLowerInvariant()
    $binaryHash = (Get-FileHash -Algorithm SHA256 $binary).Hash.ToLowerInvariant()
    $checksumPath = Join-Path $outDir 'SHA256SUMS'
    [System.IO.File]::WriteAllText(
        $checksumPath,
        "$installerHash  $installerName`n",
        [System.Text.UTF8Encoding]::new($false)
    )

    Write-Host "Installer: $installerPath"
    Write-Host "Installer SHA-256: $installerHash"
    Write-Host "Binary SHA-256:    $binaryHash"
    Write-Host "Checksums: $checksumPath"
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    Pop-Location
}
