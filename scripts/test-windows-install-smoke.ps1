# Hosted Windows runner only. Tests the exact installed production release.
# Shell UIA exercises the real native manager; no website input or data is read.
# No application logs, profile data, tree dumps or conversation text are uploaded.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ArtifactRoot,
    [Parameter(Mandatory = $true)][string]$OutputDirectory,
    [Parameter(Mandatory = $true)][ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedSourceCommit,
    [Parameter(Mandatory = $true)][ValidatePattern('^[0-9]+$')][string]$ExpectedRunId
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$expected = (Get-Content -LiteralPath (Join-Path $PSScriptRoot '../package.json') -Raw | ConvertFrom-Json).version
if ($expected -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric release version' }
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$report = [ordered]@{
    schemaVersion = 2
    kind = 'NSIS installation, production native session lifecycle and graceful application exit'
    status = 'running'
    sourceCommit = $ExpectedSourceCommit
    sourceWorkflowRunId = $ExpectedRunId
    smokeWorkflowRunId = $env:GITHUB_RUN_ID
    expectedProduct = 'DNMINH AI Workspace'
    expectedVersion = $expected
    package = [ordered]@{ verified = $false; installerHashesVerified = $false }
    msi = [ordered]@{ metadataVerified = $false; installationTested = $false }
    nsis = [ordered]@{ installed = $false; exitCode = $null }
    executable = [ordered]@{ verified = $false }
    startup = [ordered]@{ verified = $false; windowTitleMatched = $false; responsive = $false; stableObservationSeconds = 0 }
    productionLifecycle = [ordered]@{ status = 'not_attempted'; reportFile = 'shell-lifecycle.json' }
    gracefulExit = [ordered]@{ requested = $false; rootExited = $false; exitCode = $null; reportFile = 'graceful-exit.json' }
    screenshots = [ordered]@{ startup = 'not_attempted'; publicPage = 'not_attempted'; visualClassification = 'pending_human_review' }
    cleanup = [ordered]@{ status = 'not_needed'; forcedProcessCount = 0; uninstallExitCode = $null; appExecutableRemoved = $false; isRestartTest = $false }
    acceptance = [ordered]@{
        fullAppStartupVerified = $false
        productionLifecycleVerified = $false
        gracefulRootExitVerified = $false
        authenticatedChatVerified = $false
        publicWebsiteVerified = $false
        multipleAccountsVerified = $false
        loginPersistenceVerified = $false
        performanceVerified = $false
    }
    privacy = [ordered]@{
        freshWorkspaceRequired = $true
        profileDataRead = $false
        profileDataUploaded = $false
        applicationLogsUploaded = $false
        remoteDomRead = $false
        remoteWebsiteAccessibilityRead = $false
        conversationContentRead = $false
        valueOrTextPatternContentRead = $false
        nativeKeyboardInputSent = $false
        credentialsUsed = $false
        ciCredentialsRemovedFromApplicationEnvironment = $true
        customUserAgentOrSecurityFlags = $false
    }
    limitations = @(
        'Shell UIA tests the production manager completion state, not authenticated website behavior.'
        'Both created profiles are fresh and anonymous; no user credentials, website input or conversation content is used.'
        'Warm-switch checks have bounded timeouts; they are not a ChatGPT latency benchmark.'
        'Screenshots require visual review; a challenge or website error is not authenticated chat acceptance.'
        'MSI metadata is verified read-only. MSI installation, upgrade and rollback are not tested.'
        'Graceful exit requires the original application process to exit normally, not merely close or hide its window.'
        'This does not verify account login persistence across restart; no real account is used.'
        'Generated profile data stays on this disposable runner and is never uploaded.'
    )
}
$stage = 'preconditions'
$failureCode = $null
$exitCode = 0
$appProcess = $null
$window = [IntPtr]::Zero
$appFile = $null
$installDirectory = $null
$installationAttempted = $false
$freshWorkspaceVerified = $false
$ownedProcesses = @{}
$startedUtc = [DateTime]::UtcNow

function Require-Check([bool]$Condition, [string]$Reason) {
    if (-not $Condition) { $script:failureCode = $Reason; throw 'Install smoke check failed' }
}

function Remember-OwnedProcess([System.Diagnostics.Process]$Process) {
    try { $script:ownedProcesses[$Process.Id] = $Process.StartTime.ToUniversalTime().Ticks } catch { }
}

function Get-OwnedLiveProcess([int]$ProcessId) {
    try {
        $process = Get-Process -Id $ProcessId -ErrorAction Stop
        if ($script:ownedProcesses.ContainsKey($ProcessId) -and $process.StartTime.ToUniversalTime().Ticks -eq $script:ownedProcesses[$ProcessId]) { return $process }
    } catch { }
    return $null
}

function Update-OwnedDescendants {
    # Only follow currently live, identity-matched parents. A reused PID never
    # authorizes stopping an unrelated process. Do not query command lines.
    $inventory = @(Get-CimInstance Win32_Process -Property @('ProcessId', 'ParentProcessId', 'CreationDate') -OperationTimeoutSec 3 -ErrorAction SilentlyContinue)
    do {
        $added = $false
        foreach ($entry in $inventory) {
            $parentId = [int]$entry.ParentProcessId
            $childId = [int]$entry.ProcessId
            if (-not $script:ownedProcesses.ContainsKey($parentId)) { continue }
            $parent = Get-OwnedLiveProcess $parentId
            if ($null -eq $parent) { continue }
            if ($null -ne (Get-OwnedLiveProcess $childId)) { continue }
            try {
                $child = Get-Process -Id $childId -ErrorAction Stop
                $childStart = $child.StartTime.ToUniversalTime()
                $snapshotStart = ([DateTime]$entry.CreationDate).ToUniversalTime()
                # CIM datetime has microsecond precision; FILETIME can carry
                # another 100ns digit. Match the snapshot's process identity
                # before trusting its ParentProcessId, not just its PID.
                $childMicrosecondTicks = $childStart.Ticks - ($childStart.Ticks % 10)
                $snapshotMicrosecondTicks = $snapshotStart.Ticks - ($snapshotStart.Ticks % 10)
                if ($childMicrosecondTicks -eq $snapshotMicrosecondTicks -and $childStart -ge $parent.StartTime.ToUniversalTime() -and $childStart -ge $script:startedUtc) {
                    Remember-OwnedProcess $child
                    $added = $true
                }
            } catch { }
        }
    } while ($added)
}

function Wait-OwnedExit([System.Diagnostics.Process]$Process, [int]$TimeoutSeconds) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    do {
        Update-OwnedDescendants
        $Process.Refresh()
        if ($Process.HasExited) { $Process.WaitForExit(); return $true }
        Start-Sleep -Milliseconds 300
    } while ([DateTime]::UtcNow -lt $deadline)
    return $false
}

function Stop-OwnedProcesses {
    Update-OwnedDescendants
    # Newer descendants first; never terminate by executable name or wildcard.
    foreach ($entry in @($script:ownedProcesses.GetEnumerator() | Sort-Object Value -Descending)) {
        $process = Get-OwnedLiveProcess ([int]$entry.Key)
        if ($null -ne $process) {
            try {
                $process.Kill()
                $script:report.cleanup.forcedProcessCount++
                [void]$process.WaitForExit(3000)
            } catch { }
        }
    }
}

function Read-MsiMetadata([string]$Path) {
    $installer = $null
    $database = $null
    $summary = $null
    try {
        $installer = New-Object -ComObject WindowsInstaller.Installer
        $database = $installer.GetType().InvokeMember('OpenDatabase', [Reflection.BindingFlags]::InvokeMethod, $null, $installer, @($Path, [int]0))
        $metadata = @{}
        foreach ($property in @('ProductName', 'ProductVersion', 'ProductCode')) {
            $view = $null
            $record = $null
            try {
                $query = 'SELECT `Value` FROM `Property` WHERE `Property` = ''' + $property + ''''
                $view = $database.GetType().InvokeMember('OpenView', [Reflection.BindingFlags]::InvokeMethod, $null, $database, @($query))
                [void]$view.GetType().InvokeMember('Execute', [Reflection.BindingFlags]::InvokeMethod, $null, $view, $null)
                $record = $view.GetType().InvokeMember('Fetch', [Reflection.BindingFlags]::InvokeMethod, $null, $view, $null)
                if ($null -ne $record) { $metadata[$property] = $record.GetType().InvokeMember('StringData', [Reflection.BindingFlags]::GetProperty, $null, $record, @([int]1)) }
            } finally {
                if ($null -ne $record) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($record) }
                if ($null -ne $view) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($view) }
            }
        }
        $summary = $database.GetType().InvokeMember('SummaryInformation', [Reflection.BindingFlags]::GetProperty, $null, $database, @([int]0))
        $metadata['Template'] = $summary.GetType().InvokeMember('Property', [Reflection.BindingFlags]::GetProperty, $null, $summary, @([int]7))
        return $metadata
    } finally {
        if ($null -ne $summary) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($summary) }
        if ($null -ne $database) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($database) }
        if ($null -ne $installer) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($installer) }
    }
}

function Test-ExpectedVersion([string]$Value) {
    return $Value -match ('^' + [regex]::Escape($expected) + '(?:\.0)?$')
}

function Capture-Evidence([IntPtr]$Window, [string]$Name) {
    try { return [InstallSmokeWindow]::Capture($Window, (Join-Path $OutputDirectory $Name)) }
    catch { return 'capture_unavailable' }
}

try {
    Require-Check ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT -and $env:GITHUB_ACTIONS -eq 'true') 'hosted_windows_ci_required'
    Require-Check (-not [string]::IsNullOrWhiteSpace($env:RUNNER_TEMP) -and $env:RUNNER_TEMP -notmatch '\s') 'runner_temp_must_have_no_spaces'
    $installDirectory = Join-Path $env:RUNNER_TEMP ('dnminh-installed-' + [Guid]::NewGuid().ToString('N').Substring(0, 12))
    Require-Check (-not (Test-Path -LiteralPath $installDirectory)) 'install_directory_not_fresh'
    foreach ($base in @($env:LOCALAPPDATA, $env:APPDATA)) {
        Require-Check (-not (Test-Path -LiteralPath (Join-Path $base 'com.dnminh.ai-workspace'))) 'existing_workspace_data_detected'
    }
    Require-Check ([string]::IsNullOrWhiteSpace($env:COCKPIT_TOOLS_DATA_DIR) -and [string]::IsNullOrWhiteSpace($env:COCKPIT_TOOLS_PROFILE)) 'custom_workspace_data_configuration_detected'
    foreach ($base in @($env:USERPROFILE, $env:APPDATA)) {
        foreach ($relative in @('.cockpit_tools', '.cockpit_tools_dev', '.antigravity_cockpit', '.antigravity_cockpit_dev', '.cockpit_tools-data-root.json', '.cockpit_tools_dev-data-root.json')) {
            Require-Check (-not (Test-Path -LiteralPath (Join-Path $base $relative))) 'existing_legacy_workspace_data_detected'
        }
    }
    $existingInstall = @(Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue | ForEach-Object {
        Get-ItemProperty -LiteralPath $_.PSPath -Name DisplayName -ErrorAction SilentlyContinue
    } | Where-Object { $null -ne $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'DNMINH AI Workspace' })
    Require-Check ($existingInstall.Count -eq 0) 'existing_workspace_install_detected'
    $freshWorkspaceVerified = $true

    $stage = 'artifact_verification'
    $buildFiles = @(Get-ChildItem -LiteralPath $ArtifactRoot -Recurse -File -Filter BUILD-INFO.json)
    $hashFiles = @(Get-ChildItem -LiteralPath $ArtifactRoot -Recurse -File -Filter SHA256SUMS.txt)
    $nsisFiles = @(Get-ChildItem -LiteralPath $ArtifactRoot -Recurse -File -Filter '*.exe')
    $msiFiles = @(Get-ChildItem -LiteralPath $ArtifactRoot -Recurse -File -Filter '*.msi')
    Require-Check ($buildFiles.Count -eq 1 -and $hashFiles.Count -eq 1 -and $nsisFiles.Count -eq 1 -and $msiFiles.Count -eq 1) 'artifact_file_count_mismatch'
    $build = Get-Content -LiteralPath $buildFiles[0].FullName -Raw | ConvertFrom-Json
    Require-Check ($build.sourceCommit -ceq $ExpectedSourceCommit -and [string]$build.workflowRunId -eq $ExpectedRunId) 'artifact_provenance_mismatch'
    Require-Check ($build.product -ceq 'DNMINH AI Workspace' -and $build.version -ceq $expected -and $build.signed -eq $false -and $build.channel -eq 'preview') 'artifact_product_mismatch'
    $expectedHashes = @{}
    foreach ($line in @(Get-Content -LiteralPath $hashFiles[0].FullName)) {
        Require-Check ($line -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') 'invalid_installer_hash_record'
        $hash = $Matches[1].ToLowerInvariant()
        $name = $Matches[2].Trim()
        Require-Check ([IO.Path]::GetFileName($name) -ceq $name -and -not $expectedHashes.ContainsKey($name)) 'ambiguous_installer_hash_name'
        $expectedHashes[$name] = $hash
    }
    Require-Check ($expectedHashes.Count -eq 2) 'installer_hash_count_mismatch'
    $verifiedHashLines = @()
    foreach ($file in @($nsisFiles[0], $msiFiles[0])) {
        Require-Check ($file.Length -gt 0 -and $expectedHashes.ContainsKey($file.Name)) 'missing_installer_hash'
        $actualHash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        Require-Check ($actualHash -ceq $expectedHashes[$file.Name]) 'installer_hash_mismatch'
        $verifiedHashLines += "$actualHash  $($file.Name)"
    }
    $verifiedHashLines | Set-Content -LiteralPath (Join-Path $OutputDirectory 'installer-sha256.txt') -Encoding ASCII
    $report.package.verified = $true
    $report.package.installerHashesVerified = $true

    $stage = 'msi_metadata'
    $metadata = Read-MsiMetadata $msiFiles[0].FullName
    Require-Check ($metadata.ProductName -ceq 'DNMINH AI Workspace' -and (Test-ExpectedVersion $metadata.ProductVersion)) 'msi_product_version_mismatch'
    $productGuid = [Guid]::Empty
    Require-Check ([Guid]::TryParse($metadata.ProductCode, [ref]$productGuid) -and $metadata.Template -match '^x64;') 'msi_identity_or_architecture_mismatch'
    $report.msi = [ordered]@{ metadataVerified = $true; installationTested = $false; productName = $metadata.ProductName; productVersion = $metadata.ProductVersion; productCode = $productGuid.ToString(); architecture = 'x64' }

    $stage = 'nsis_install'
    $installationAttempted = $true
    # NSIS requires /S uppercase and an unquoted /D= as the LAST argument.
    # RUNNER_TEMP and this generated destination have been checked for spaces.
    $installerProcess = Start-Process -FilePath $nsisFiles[0].FullName -ArgumentList @('/S', "/D=$installDirectory") -PassThru
    Remember-OwnedProcess $installerProcess
    Require-Check (Wait-OwnedExit $installerProcess 120) 'nsis_install_timeout'
    $report.nsis.exitCode = $installerProcess.ExitCode
    Require-Check ($installerProcess.ExitCode -eq 0) 'nsis_install_failed'
    Require-Check (Test-Path -LiteralPath $installDirectory -PathType Container) 'installed_directory_missing'
    $report.nsis.installed = $true

    $stage = 'installed_executable'
    $candidates = @(Get-ChildItem -LiteralPath $installDirectory -File -Filter '*.exe' | Where-Object { $_.Name -notmatch '^uninstall' -and $_.VersionInfo.ProductName -ceq 'DNMINH AI Workspace' })
    Require-Check ($candidates.Count -eq 1) 'installed_application_identity_mismatch'
    $appFile = $candidates[0]
    Require-Check ((Test-ExpectedVersion $appFile.VersionInfo.ProductVersion) -and (Test-ExpectedVersion $appFile.VersionInfo.FileVersion)) 'installed_application_version_mismatch'
    $report.executable = [ordered]@{ verified = $true; fileName = $appFile.Name; productName = $appFile.VersionInfo.ProductName; productVersion = $appFile.VersionInfo.ProductVersion; fileVersion = $appFile.VersionInfo.FileVersion }
    Add-Type -AssemblyName System.Drawing
    Add-Type -Path (Join-Path $PSScriptRoot 'windows-install-smoke-native.cs') -ReferencedAssemblies System.Drawing
    [InstallSmokeWindow]::Initialize()

    $stage = 'release_startup'
    # Do not let inherited provider modules discover a CI credential. Artifact
    # access uses a token in earlier workflow steps, never the tested app process.
    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $appFile.FullName
    $startInfo.WorkingDirectory = $installDirectory
    $startInfo.UseShellExecute = $false
    foreach ($name in @('GH_TOKEN', 'GITHUB_TOKEN', 'SOURCE_READ_TOKEN', 'ACTIONS_RUNTIME_TOKEN', 'ACTIONS_ID_TOKEN_REQUEST_TOKEN', 'ACTIONS_ID_TOKEN_REQUEST_URL')) {
        $startInfo.EnvironmentVariables.Remove($name)
    }
    $appProcess = [System.Diagnostics.Process]::Start($startInfo)
    Remember-OwnedProcess $appProcess
    $window = [IntPtr]::Zero
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    do {
        Update-OwnedDescendants
        $appProcess.Refresh()
        Require-Check (-not $appProcess.HasExited) 'application_exited_before_window'
        $window = [InstallSmokeWindow]::Find([uint32]$appProcess.Id)
        if ($window -ne [IntPtr]::Zero -and [InstallSmokeWindow]::Responding($window, [uint32]$appProcess.Id)) { break }
        Start-Sleep -Milliseconds 500
    } while ([DateTime]::UtcNow -lt $deadline)
    Require-Check ($window -ne [IntPtr]::Zero -and [InstallSmokeWindow]::Responding($window, [uint32]$appProcess.Id)) 'responsive_application_window_missing'
    # Keep observing the real process/window; a transient splash is insufficient.
    $stableUntil = [DateTime]::UtcNow.AddSeconds(10)
    do {
        Start-Sleep -Milliseconds 500
        Update-OwnedDescendants
        $appProcess.Refresh()
        Require-Check (-not $appProcess.HasExited -and [InstallSmokeWindow]::Responding($window, [uint32]$appProcess.Id)) 'application_failed_during_startup_observation'
    } while ([DateTime]::UtcNow -lt $stableUntil)
    $report.startup = [ordered]@{ verified = $true; windowTitleMatched = $true; responsive = $true; stableObservationSeconds = 10 }
    $report.acceptance.fullAppStartupVerified = $true
    $report.screenshots.startup = Capture-Evidence $window 'installed-startup.png'

    function Invoke-ShellWorker([string]$Phase, [string]$ReportName, [int]$TimeoutSeconds, [string]$BaselineWindowIds = '') {
        $workerResultPath = Join-Path $OutputDirectory $ReportName
        $uiaScript = Join-Path $PSScriptRoot 'windows-install-smoke-uia.ps1'
        $windowsPowerShell = Join-Path $env:WINDIR 'System32/WindowsPowerShell/v1.0/powershell.exe'
        $identityMatchedApp = Get-OwnedLiveProcess $appProcess.Id
        Require-Check ($null -ne $identityMatchedApp -and $freshWorkspaceVerified) 'lifecycle_application_identity_missing'
        $worker = Start-Process -FilePath $windowsPowerShell -ArgumentList @(
            '-NoLogo', '-NoProfile', '-NonInteractive', '-STA', '-File', ('"' + $uiaScript + '"'),
            '-ApplicationProcessId', $appProcess.Id,
            '-ApplicationStartTimeUtcTicks', $identityMatchedApp.StartTime.ToUniversalTime().Ticks,
            '-ApplicationWindowHandle', $window.ToInt64(),
            '-ResultPath', ('"' + $workerResultPath + '"'), '-Phase', $Phase, '-BaselineWindowIds', ('"' + $BaselineWindowIds + '"')
        ) -WindowStyle Hidden -PassThru
        Remember-OwnedProcess $worker
        if (-not (Wait-OwnedExit $worker $TimeoutSeconds)) {
            $workerLive = Get-OwnedLiveProcess $worker.Id
            if ($null -ne $workerLive) { $workerLive.Kill(); [void]$workerLive.WaitForExit(3000); $report.cleanup.forcedProcessCount++ }
            $script:failureCode = 'shell_' + $Phase + '_timeout'
            throw 'Shell worker timed out'
        }
        Require-Check (Test-Path -LiteralPath $workerResultPath -PathType Leaf) ('shell_' + $Phase + '_report_missing')
        $workerResult = Get-Content -LiteralPath $workerResultPath -Raw | ConvertFrom-Json
        Require-Check ($worker.ExitCode -eq 0 -and $workerResult.shellDocumentBound) ('shell_' + $Phase + '_failed')
        return $workerResult
    }

    $stage = 'production_native_lifecycle'
    $lifecycle = Invoke-ShellWorker 'exercise' 'shell-lifecycle.json' 280
    $report.productionLifecycle = [ordered]@{
        status = $lifecycle.status
        reportFile = 'shell-lifecycle.json'
        createdProfiles = $lifecycle.createdProfiles
        warmSwitchesCompleted = $lifecycle.warmSwitchesCompleted
        modalRoundTripVerified = $lifecycle.modalRoundTripVerified
        nativeVisibilityVerified = $lifecycle.nativeVisibilityVerified
        releaseVerified = $lifecycle.releaseVerified
        reopenVerified = $lifecycle.reopenVerified
    }
    Require-Check ($lifecycle.status -eq 'lifecycle_verified' -and $lifecycle.createdProfiles -eq 2 -and $lifecycle.warmSwitchesCompleted -eq 4 -and $lifecycle.modalRoundTripVerified -and $lifecycle.nativeVisibilityVerified -and $lifecycle.releaseVerified -and $lifecycle.reopenVerified) 'production_lifecycle_incomplete'
    $report.acceptance.productionLifecycleVerified = $true

    $stage = 'passive_public_page_observation'
    $observeUntil = [DateTime]::UtcNow.AddSeconds(12)
    do {
        Start-Sleep -Milliseconds 500
        Update-OwnedDescendants
        $appProcess.Refresh()
        Require-Check (-not $appProcess.HasExited -and [InstallSmokeWindow]::Responding($window, [uint32]$appProcess.Id)) 'application_failed_after_lifecycle'
    } while ([DateTime]::UtcNow -lt $observeUntil)
    $report.screenshots.publicPage = Capture-Evidence $window 'installed-public-page.png'

    $stage = 'graceful_application_exit'
    $baselineIds = @($lifecycle.baselineWindowIds) -join ','
    $quit = Invoke-ShellWorker 'quit' 'graceful-exit.json' 35 $baselineIds
    Require-Check ($quit.status -eq 'quit_requested' -and $quit.gracefulQuitRequested -and $quit.closeModalSurfaceHidden) 'normal_quit_not_requested'
    $report.gracefulExit.requested = $true
    Require-Check (Wait-OwnedExit $appProcess 25) 'application_did_not_exit_normally'
    $report.gracefulExit.rootExited = $true
    $report.gracefulExit.exitCode = $appProcess.ExitCode
    Require-Check ($appProcess.ExitCode -eq 0) 'normal_quit_failed'
    $report.acceptance.gracefulRootExitVerified = $true
    $report.status = 'lifecycle_verified'

} catch {
    $exitCode = 1
    $report.status = 'failed'
    $report['failureStage'] = $stage
    $report['failureCode'] = if ($null -ne $failureCode) { $failureCode } else { $stage + '_unavailable' }
    if ($null -ne $appProcess -and $null -ne $window -and $window -ne [IntPtr]::Zero) {
        $appLive = Get-OwnedLiveProcess $appProcess.Id
        if ($null -ne $appLive) { $report.screenshots['failure'] = Capture-Evidence $window 'installed-failure.png' }
    }
    # No raw exception/application output: it can contain paths or page data.
    Write-Host ('Install smoke failed at: ' + $stage)
} finally {
    if ($installationAttempted) {
        $report.cleanup.status = 'running'
        try {
            if ($null -ne $appProcess) {
                $appLive = Get-OwnedLiveProcess $appProcess.Id
                if ($null -ne $appLive) { [void]$appLive.CloseMainWindow(); [void](Wait-OwnedExit $appLive 4) }
            }
            Stop-OwnedProcesses
            $uninstallers = @()
            if (Test-Path -LiteralPath $installDirectory -PathType Container) {
                $uninstallers = @(Get-ChildItem -LiteralPath $installDirectory -File -Filter '*uninstall*.exe')
            }
            if ($uninstallers.Count -eq 1) {
                # _?= is last and unquoted. It disables the NSIS self-copy so
                # this process is the real uninstaller whose completion we await.
                $uninstaller = Start-Process -FilePath $uninstallers[0].FullName -ArgumentList @('/S', "_?=$installDirectory") -PassThru
                Remember-OwnedProcess $uninstaller
                if (-not (Wait-OwnedExit $uninstaller 60)) { throw 'Uninstall timeout' }
                $report.cleanup.uninstallExitCode = $uninstaller.ExitCode
                $remainingApp = if ($null -ne $appFile) { Test-Path -LiteralPath $appFile.FullName } else { $true }
                $report.cleanup.appExecutableRemoved = -not $remainingApp
                if ($uninstaller.ExitCode -ne 0 -or $remainingApp) { throw 'Uninstall not verified' }
                $report.cleanup.status = 'uninstalled'
            } elseif ($report.nsis.installed) { throw 'Uninstaller missing' }
            else { $report.cleanup.status = 'installation_did_not_complete' }
        } catch {
            $exitCode = 1
            $report.cleanup.status = 'not_verified'
            if ($report.status -ne 'failed') { $report.status = 'lifecycle_verified_cleanup_failed' }
        } finally { Stop-OwnedProcesses }
    }
    $report['finishedAtUtc'] = [DateTime]::UtcNow.ToString('o')
    $report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'install-smoke.json') -Encoding UTF8
    Write-Host ('Install smoke result: ' + $report.status)
}
exit $exitCode
