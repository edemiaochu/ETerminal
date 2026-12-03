# Measures ETerminal's working set on Windows.
# Usage: .\measure.ps1 -Seconds 10
param(
    [int]$Seconds = 10,
    [string]$Exe = "$PSScriptRoot\target\release\eterminal.exe"
)

if (-not (Test-Path $Exe)) {
    Write-Error "Executable not found: $Exe. Run 'cargo build --release' first."
    exit 1
}

$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds $Seconds

$process = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
if ($null -eq $process) {
    Write-Error "Process exited before measurement."
    exit 1
}

$ownMb = [math]::Round($process.WorkingSet64 / 1MB, 1)
$privateMb = [math]::Round($process.PrivateMemorySize64 / 1MB, 1)

# ConPTY spawns a conhost.exe per session. Walk descendants of the shell.
$all = Get-CimInstance Win32_Process
$descendants = @()
$seen = New-Object 'System.Collections.Generic.HashSet[int]'
$queue = New-Object 'System.Collections.Generic.Queue[int]'
$queue.Enqueue([int]$proc.Id)
while ($queue.Count -gt 0) {
    $parent = $queue.Dequeue()
    foreach ($child in $all | Where-Object { $_.ParentProcessId -eq $parent }) {
        if ($seen.Add([int]$child.ProcessId)) {
            $descendants += $child
            $queue.Enqueue([int]$child.ProcessId)
        }
    }
}

$childMb = 0
foreach ($child in $descendants) {
    $p = Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue
    if ($p) { $childMb += $p.WorkingSet64 / 1MB }
}
$childMb = [math]::Round($childMb, 1)

Write-Host "ETerminal"
Write-Host "  own working set    : $ownMb MiB"
Write-Host "  own private bytes  : $privateMb MiB"
Write-Host "  descendant total   : $childMb MiB ($($descendants.Count) processes)"

Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue
