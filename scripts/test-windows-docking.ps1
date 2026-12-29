# Compile and run standalone C++ unit tests for Windows docking geometry.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root 'tests\windows\docking_test.cpp'
$outDir = Join-Path $root 'desktop\target\docking-tests'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$exe = Join-Path $outDir 'docking_test.exe'

$cl = Get-Command cl.exe -ErrorAction SilentlyContinue
if (-not $cl) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) {
        throw 'MSVC cl.exe not found and vswhere.exe is unavailable.'
    }
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vsPath) {
        throw 'Visual Studio C++ Build Tools installation not found.'
    }
    $vcvars = Join-Path $vsPath 'VC\Auxiliary\Build\vcvars64.bat'
    if (-not (Test-Path $vcvars)) {
        throw "vcvars64.bat not found at $vcvars"
    }
    $cmd = "call `"$vcvars`" >nul && cl.exe /nologo /std:c++17 /EHsc /utf-8 /W4 /WX `"$src`" /Fo:`"$outDir\\`" /Fe:`"$exe`""
    cmd.exe /d /c $cmd
    if ($LASTEXITCODE -ne 0) {
        throw "cl.exe exited with code $LASTEXITCODE"
    }
} else {
    & $cl.Source /nologo /std:c++17 /EHsc /utf-8 /W4 /WX $src "/Fo:$outDir\\" "/Fe:$exe"
    if ($LASTEXITCODE -ne 0) {
        throw "cl.exe exited with code $LASTEXITCODE"
    }
}

& $exe
if ($LASTEXITCODE -ne 0) {
    throw "docking_test.exe exited with code $LASTEXITCODE"
}
