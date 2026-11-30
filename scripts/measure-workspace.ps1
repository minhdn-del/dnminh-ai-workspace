# Aggregate process counters only. No command lines, URLs, cookies or page data.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidateRange(1, 2147483647)][int]$RootProcessId,
    [ValidatePattern('^[a-zA-Z0-9_-]{1,80}$')][string]$Label = 'workspace',
    [ValidateRange(10, 3600)][int]$DurationSeconds = 60,
    [ValidateRange(250, 10000)][int]$IntervalMilliseconds = 1000,
    [string]$OutputDirectory = (Join-Path (Get-Location) 'test-results/benchmark')
)
$ErrorActionPreference = 'Stop'
$root = Get-Process -Id $RootProcessId -ErrorAction Stop
$rootStart = $root.StartTime.ToUniversalTime().Ticks
$logicalCores = [Environment]::ProcessorCount
$samples = [System.Collections.Generic.List[object]]::new()
$previousCpu = @{}
$clock = [Diagnostics.Stopwatch]::StartNew()
$lastSampleSeconds = 0.0

while ($clock.Elapsed.TotalSeconds -lt $DurationSeconds) {
    $currentRoot = Get-Process -Id $RootProcessId -ErrorAction SilentlyContinue
    if (-not $currentRoot -or $currentRoot.StartTime.ToUniversalTime().Ticks -ne $rootStart) {
        Write-Warning 'Root process exited or its PID was reused; stopping this measurement.'
        break
    }
    # Read only ancestry/name; never request CommandLine or executable arguments.
    $inventory = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
    $included = [System.Collections.Generic.HashSet[int]]::new()
    [void]$included.Add($RootProcessId)
    do {
        $added = $false
        foreach ($entry in $inventory) {
            if ($included.Contains([int]$entry.ParentProcessId) -and $included.Add([int]$entry.ProcessId)) { $added = $true }
        }
    } while ($added)

    $now = $clock.Elapsed.TotalSeconds
    $elapsed = $now - $lastSampleSeconds
    $lastSampleSeconds = $now
    [long]$workingSet = 0
    [long]$privateCommit = 0
    [double]$cpuDelta = 0
    $present = @{}
    $processCount = 0
    foreach ($processId in $included) {
        $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
        if (-not $process) { continue }
        try {
            $identity = "$processId-$($process.StartTime.ToUniversalTime().Ticks)"
            $cpuSeconds = $process.TotalProcessorTime.TotalSeconds
            if ($previousCpu.ContainsKey($identity)) { $cpuDelta += [Math]::Max(0, $cpuSeconds - $previousCpu[$identity]) }
            $present[$identity] = $cpuSeconds
            $workingSet += $process.WorkingSet64
            $privateCommit += $process.PrivateMemorySize64
            $processCount++
        } catch { continue } # A process can terminate between enumeration/counter reads.
    }
    $cpuPercent = if ($samples.Count -gt 0 -and $elapsed -gt 0) { 100 * $cpuDelta / $elapsed / $logicalCores } else { $null }
    $previousCpu = $present
    $samples.Add([pscustomobject]@{
        elapsedSeconds = [Math]::Round($now, 3)
        processCount = $processCount
        workingSetMiB = [Math]::Round($workingSet / 1MB, 2)
        privateCommitMiB = [Math]::Round($privateCommit / 1MB, 2)
        cpuPercent = if ($null -ne $cpuPercent) { [Math]::Round($cpuPercent, 2) } else { $null }
    })
    Start-Sleep -Milliseconds $IntervalMilliseconds
}

if ($samples.Count -lt 2) { throw 'Not enough samples to report a measurement.' }
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$stamp = [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss')
$prefix = Join-Path $OutputDirectory "$Label-$stamp"
$samples | Export-Csv -LiteralPath "$prefix.csv" -NoTypeInformation -Encoding utf8
function Summarize([string]$Property) {
    $values = @($samples | ForEach-Object { $_.$Property } | Where-Object { $null -ne $_ } | Sort-Object)
    if ($values.Count -eq 0) { return $null }
    return @{
        p50 = $values[[Math]::Max(0, [Math]::Ceiling($values.Count * 0.50) - 1)]
        p95 = $values[[Math]::Max(0, [Math]::Ceiling($values.Count * 0.95) - 1)]
        maximum = $values[-1]
    }
}
$report = @{
    label = $Label
    capturedAtUtc = [DateTime]::UtcNow.ToString('o')
    durationSeconds = [Math]::Round($clock.Elapsed.TotalSeconds, 3)
    sampleCount = $samples.Count
    logicalCores = $logicalCores
    workingSetMiB = (Summarize 'workingSetMiB')
    privateCommitMiB = (Summarize 'privateCommitMiB')
    cpuPercent = (Summarize 'cpuPercent')
    scope = 'Root process and currently discoverable descendants by PID ancestry'
    limits = @(
        'Sum of working sets may count shared pages more than once; not unique physical RAM.'
        'Private commit is committed virtual memory, not private resident RAM.'
        'Shared/browser broker processes outside this ancestry and GPU VRAM are excluded.'
        'New/exited processes can make CPU deltas incomplete. Compare steady-state intervals.'
        'No ChatGPT response time or interactive switching latency is measured.'
    )
}
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$prefix.json" -Encoding utf8
$report | ConvertTo-Json -Depth 6
