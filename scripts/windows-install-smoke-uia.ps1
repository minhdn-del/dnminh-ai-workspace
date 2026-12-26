# Exercises only the local DNMINH shell through Windows UI Automation.
# No website accessibility tree, DOM, values, login or chat is inspected.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][int]$ApplicationProcessId,
    [Parameter(Mandatory = $true)][long]$ApplicationStartTimeUtcTicks,
    [Parameter(Mandatory = $true)][long]$ApplicationWindowHandle,
    [Parameter(Mandatory = $true)][string]$ResultPath,
    [ValidateSet('exercise', 'quit')][string]$Phase = 'exercise',
    [string]$BaselineWindowIds = ''
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$result = [ordered]@{
    schemaVersion = 1
    kind = 'Production installed app lifecycle through local shell UI Automation'
    phase = $Phase
    status = 'running'
    failureStage = $null
    failureLine = $null
    failureHResult = $null
    navigationReady = $false
    shellDocumentBound = $false
    createdProfiles = 0
    warmSwitchesCompleted = 0
    expectedWarmSwitches = 4
    modalRoundTripVerified = $false
    nativeVisibilityVerified = $false
    closeModalSurfaceHidden = $false
    baselineWindowIds = @()
    releaseVerified = $false
    reopenVerified = $false
    gracefulQuitRequested = $false
    remoteWebsiteInputUsed = $false
    remoteWebsiteTreeRead = $false
    credentialsUsed = $false
    authenticatedChatVerified = $false
    performanceBenchmark = $false
}
$stage = 'root_identity'
$exitCode = 1

function Assert-RootIdentity {
    $process = Get-Process -Id $ApplicationProcessId -ErrorAction Stop
    if ($process.HasExited -or $process.StartTime.ToUniversalTime().Ticks -ne $ApplicationStartTimeUtcTicks) { throw 'Application identity changed' }
}

try {
    if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Hosted Windows CI required' }
    Assert-RootIdentity
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    Add-Type -AssemblyName System.Drawing
    Add-Type -Path (Join-Path $PSScriptRoot 'windows-install-smoke-native.cs') -ReferencedAssemblies System.Drawing
    $root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$ApplicationWindowHandle)
    if ($null -eq $root -or $root.Current.ProcessId -ne $ApplicationProcessId) { throw 'Wrong shell root' }
    $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker

    function Find-Control($Scope, [string[]]$Names, [System.Windows.Automation.ControlType]$ControlType, [int]$TimeoutSeconds = 12) {
        $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
        do {
            Assert-RootIdentity
            foreach ($name in $Names) {
                $conditions = [System.Windows.Automation.Condition[]]@(
                    [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $ControlType),
                    [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $name)
                )
                $condition = [System.Windows.Automation.AndCondition]::new($conditions)
                try {
                    $element = $Scope.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
                    if ($null -ne $element -and $element.Current.IsEnabled -and -not $element.Current.IsOffscreen) { return $element }
                } catch [System.Windows.Automation.ElementNotAvailableException] {
                    # React may replace a control between the lookup and its property reads.
                    # Only retry reads, under the original deadline. Never repeat a command.
                    break
                }
            }
            Start-Sleep -Milliseconds 150
        } while ([DateTime]::UtcNow -lt $deadline)
        throw 'Expected shell control not ready before timeout'
    }

    function Invoke-Control($Element) {
        Assert-RootIdentity
        $pattern = $null
        if (-not $Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { throw 'Shell control cannot be invoked' }
        ([System.Windows.Automation.InvokePattern]$pattern).Invoke()
        # Allow React to enter its pending state before testing completion. This
        # is a bounded liveness test, not an interactive-latency measurement.
        Start-Sleep -Milliseconds 250
    }

    $stage = 'bind_local_shell'
    if ($Phase -eq 'exercise') {
        # A fresh installed app has only its trusted shell WRY container before
        # the first profile is created. Keep that exact HWND for the quit worker.
        $baselineWindows = @([InstallSmokeWindow]::WryChildren([IntPtr]$ApplicationWindowHandle, [uint32]$ApplicationProcessId, $false))
        if ($baselineWindows.Count -ne 1) { throw 'Fresh shell native container is not unique' }
    } else {
        if ($BaselineWindowIds -notmatch '^[0-9]+$') { throw 'Shell baseline missing' }
        $baselineWindows = @([long]$BaselineWindowIds)
        $currentWindows = @([InstallSmokeWindow]::WryChildren([IntPtr]$ApplicationWindowHandle, [uint32]$ApplicationProcessId, $false))
        if ($baselineWindows[0] -notin $currentWindows) { throw 'Original shell container is unavailable' }
    }
    $result.baselineWindowIds = $baselineWindows
    # Search only beneath the known trusted shell HWND in BOTH phases. Remote
    # WRY children are sibling HWNDs, so even the binding query excludes them.
    $shellNativeRoot = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$baselineWindows[0])
    if ($null -eq $shellNativeRoot) { throw 'Shell accessibility root unavailable' }
    function Get-ShellDocument($NavigationButton) {
        $document = $NavigationButton
        for ($depth = 0; $depth -lt 20; $depth++) {
            if ($document.Current.ControlType -eq [System.Windows.Automation.ControlType]::Document) { return $document }
            $document = $walker.GetParent($document)
            if ($null -eq $document -or $document.Current.ControlType -eq [System.Windows.Automation.ControlType]::Window) { break }
        }
        throw 'Local shell document not found'
    }
    function Find-BrowserNav {
        return Find-Control $shellNativeRoot @('Trình duyệt', 'Trình duyệt AI', 'ChatGPT') ([System.Windows.Automation.ControlType]::Button)
    }
    $nav = Find-BrowserNav
    $shell = Get-ShellDocument $nav
    $result.shellDocumentBound = $true
    $profileWindows = @{}

    function Get-ProfileWindows([bool]$VisibleOnly) {
        return @([InstallSmokeWindow]::WryChildren([IntPtr]$ApplicationWindowHandle, [uint32]$ApplicationProcessId, $VisibleOnly) | Where-Object { $_ -notin $baselineWindows })
    }
    function Wait-NativeVisible([int]$Count, [long]$ExpectedWindow = 0) {
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        do {
            Assert-RootIdentity
            $visible = @(Get-ProfileWindows $true)
            if ($visible.Count -eq $Count -and ($ExpectedWindow -eq 0 -or $visible[0] -eq $ExpectedWindow)) { return }
            Start-Sleep -Milliseconds 150
        } while ([DateTime]::UtcNow -lt $deadline)
        throw 'Native child visibility did not match selected shell state'
    }
    function Wait-SelectedHeading([string]$Name) {
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        do {
            Assert-RootIdentity
            $condition = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.Condition[]]@(
                [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text),
                [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
            ))
            $labels = $shell.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
            foreach ($label in $labels) {
                if ($label.Current.IsOffscreen) { continue }
                $ancestor = $walker.GetParent($label)
                for ($depth = 0; $depth -lt 16 -and $null -ne $ancestor; $depth++) {
                    if ($ancestor.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button) { break }
                    # The selected toolbar heading has no Button ancestor; the
                    # identically named sidebar labels belong to profile buttons.
                    if ($ancestor.Current.ControlType -eq [System.Windows.Automation.ControlType]::Document) { return }
                    $ancestor = $walker.GetParent($ancestor)
                }
            }
            Start-Sleep -Milliseconds 150
        } while ([DateTime]::UtcNow -lt $deadline)
        throw 'Selected profile heading did not update'
    }
    function Remember-NewProfileWindow([string]$Name) {
        $created = @(Get-ProfileWindows $false | Where-Object { $_ -notin @($profileWindows.Values) })
        if ($created.Count -ne 1) { throw 'New native profile controller was not distinct' }
        $profileWindows[$Name] = $created[0]
        Wait-NativeVisible 1 $created[0]
    }

    function Find-ShellButton([string[]]$Names, [int]$TimeoutSeconds = 12) {
        return Find-Control $shell $Names ([System.Windows.Automation.ControlType]::Button) $TimeoutSeconds
    }
    function Wait-WarmCount([int]$Count) {
        $null = Find-Control $shell @("$Count phiên đang giữ", "$Count open sessions") ([System.Windows.Automation.ControlType]::Text) 15
    }
    function Wait-SessionReady([int]$TimeoutSeconds = 40) {
        # This control is disabled until the real native open/action promise
        # completes. A stuck production dispatcher leaves it disabled.
        $names = @('Giải phóng bộ nhớ của hồ sơ này', 'Release memory for this profile')
        $null = Find-ShellButton $names $TimeoutSeconds
        Start-Sleep -Milliseconds 200
        $null = Find-ShellButton $names 3
    }
    function New-SmokeProfile([string]$Name, [int]$ExpectedCount) {
        Invoke-Control (Find-ShellButton @('Thêm hồ sơ', 'Add profile'))
        $nameField = Find-Control $shell @('Tên hồ sơ', 'Profile name') ([System.Windows.Automation.ControlType]::Edit)
        $pattern = $null
        if (-not $nameField.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { throw 'Profile name input unavailable' }
        ([System.Windows.Automation.ValuePattern]$pattern).SetValue($Name)
        Invoke-Control (Find-ShellButton @('Tạo hồ sơ', 'Create profile'))
        $null = Find-ShellButton @($Name)
        Wait-SessionReady
        Wait-WarmCount $ExpectedCount
        Wait-SelectedHeading $Name
        Remember-NewProfileWindow $Name
        $result.createdProfiles++
    }

    if ($Phase -eq 'quit') {
        $stage = 'request_window_close'
        $process = Get-Process -Id $ApplicationProcessId -ErrorAction Stop
        if (-not $process.CloseMainWindow()) { throw 'Close request unavailable' }
        $stage = 'wait_for_close_overlay'
        Wait-NativeVisible 0
        $result.closeModalSurfaceHidden = $true
        $stage = 'find_quit_button'
        # WebView2 can expose the title and description together as one button
        # without a separate UI Automation text element for either child.
        $quit = Find-ShellButton @(
            'Thoát ứng dụng Đóng hoàn toàn ứng dụng',
            'Quit Application Completely close the application',
            'Thoát ứng dụng',
            'Quit Application'
        )
        $stage = 'invoke_quit_button'
        Invoke-Control $quit
        $result.gracefulQuitRequested = $true
        $result.status = 'quit_requested'
    } else {
        $stage = 'navigate_to_chatgpt'
        # Focus the local shell before invoking the navigation button on a cold desktop.
        $nav.SetFocus()
        Start-Sleep -Milliseconds 300
        Invoke-Control (Find-BrowserNav)
        $stage = 'wait_for_browser_page'
        # Do not use an accessible document captured before navigation.
        # Wait on the original, trusted shell HWND. There are no website HWNDs yet.
        $null = Find-Control $shellNativeRoot @('Thêm hồ sơ', 'Add profile') ([System.Windows.Automation.ControlType]::Button) 15
        $shell = Get-ShellDocument (Find-BrowserNav)
        $null = Find-ShellButton @('Thêm hồ sơ', 'Add profile')
        $result.navigationReady = $true
        $stage = 'create_profile_a'
        New-SmokeProfile 'Windows smoke A' 1
        $stage = 'create_profile_b'
        New-SmokeProfile 'Windows smoke B' 2
        foreach ($profile in @('Windows smoke A', 'Windows smoke B', 'Windows smoke A', 'Windows smoke B')) {
            $stage = 'warm_switch_' + ($result.warmSwitchesCompleted + 1)
            Invoke-Control (Find-ShellButton @($profile))
            Wait-SessionReady 8
            Wait-WarmCount 2
            Wait-SelectedHeading $profile
            Wait-NativeVisible 1 $profileWindows[$profile]
            $result.warmSwitchesCompleted++
        }
        $result.nativeVisibilityVerified = $true
        $stage = 'modal_round_trip'
        Invoke-Control (Find-ShellButton @('Thêm hồ sơ', 'Add profile'))
        $null = Find-Control $shell @('Tên hồ sơ', 'Profile name') ([System.Windows.Automation.ControlType]::Edit)
        Wait-NativeVisible 0
        Invoke-Control (Find-ShellButton @('Hủy', 'Cancel'))
        Wait-SessionReady 8
        Wait-WarmCount 2
        Wait-NativeVisible 1 $profileWindows['Windows smoke B']
        $result.modalRoundTripVerified = $true
        $stage = 'release_profile_b'
        Invoke-Control (Find-ShellButton @('Giải phóng bộ nhớ của hồ sơ này', 'Release memory for this profile'))
        Invoke-Control (Find-ShellButton @('Đóng trang, giữ đăng nhập', 'Close page, keep sign-in'))
        $reopen = Find-ShellButton @('Mở lại ChatGPT', 'Reopen ChatGPT') 20
        Wait-WarmCount 1
        $remaining = @(Get-ProfileWindows $false)
        if ($remaining.Count -ne 1 -or $remaining[0] -ne $profileWindows['Windows smoke A']) { throw 'Released controller still exists' }
        Wait-NativeVisible 0
        $profileWindows.Remove('Windows smoke B')
        $result.releaseVerified = $true
        $stage = 'reopen_profile_b'
        Invoke-Control $reopen
        Wait-SessionReady
        Wait-WarmCount 2
        Wait-SelectedHeading 'Windows smoke B'
        Remember-NewProfileWindow 'Windows smoke B'
        $result.reopenVerified = $true
        $result.status = 'lifecycle_verified'
    }
    $exitCode = 0
} catch {
    $result.status = 'failed'
    $result.failureStage = $stage
    $result.failureLine = $_.InvocationInfo.ScriptLineNumber
    $result.failureHResult = $_.Exception.GetBaseException().HResult
    # No arbitrary exception, UI labels, accessibility tree or website data.
} finally {
    $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
}
exit $exitCode
