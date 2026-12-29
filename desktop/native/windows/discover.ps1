$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$pkg = @(Get-AppxPackage -Name OpenAI.Codex)
if ($pkg.Count -ne 1 -or $pkg[0].SignatureKind -ne 'Store') { exit 1 }
$root = $pkg[0].InstallLocation + '\'
$rows = @(Get-CimInstance Win32_Process -Filter "Name='Codex.exe' OR Name='ChatGPT.exe'")
$gui = @($rows | Where-Object {
    $_.ExecutablePath -and $_.ExecutablePath.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -and
    $_.CommandLine -and $_.CommandLine -notmatch '\s--type=' -and
    $_.ExecutablePath.Substring($root.Length) -in @('app\ChatGPT.exe','app\Codex.exe')
})
if ($gui.Count -ne 1) { exit 2 }
$cli = Join-Path (Split-Path $gui[0].ExecutablePath) 'resources\codex.exe'
$parents = @($gui[0].ProcessId)
$parents += @($rows | Where-Object {
    $_.ParentProcessId -eq $gui[0].ProcessId -and $_.ExecutablePath -eq $gui[0].ExecutablePath -and
    $_.CommandLine -match '\s--type=utility(\s|$)'
} | Select-Object -ExpandProperty ProcessId)
$child = @($rows | Where-Object {
    $_.ParentProcessId -in $parents -and $_.ExecutablePath -eq $cli -and
    $_.CommandLine -match '\sapp-server(\s|$)'
})
if ($child.Count -ne 1) { exit 3 }
@{pid=$gui[0].ProcessId; serverPid=$child[0].ProcessId; cli=$cli; version=$pkg[0].Version.ToString()} | ConvertTo-Json -Compress
