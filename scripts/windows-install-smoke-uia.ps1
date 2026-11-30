# Optional UI Automation on the DNMINH shell only. The caller enforces a timeout.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][int]$ApplicationProcessId,
    [Parameter(Mandatory = $true)][long]$ApplicationWindowHandle,
    [Parameter(Mandatory = $true)][string]$ResultPath
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$result = [ordered]@{
    status = 'not_verified'
    reason = 'uia_not_available'
    navigationInvoked = $false
    addProfileInvoked = $false
    profileNameEntered = $false
    createProfileInvoked = $false
    websiteAutomationUsed = $false
    authenticatedChatVerified = $false
}
$stage = 'load_uia'
try {
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    $root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$ApplicationWindowHandle)
    if ($null -eq $root -or $root.Current.ProcessId -ne $ApplicationProcessId) { throw 'Wrong shell root' }

    function Find-ShellControl([string[]]$Names, [System.Windows.Automation.ControlType]$ControlType) {
        $deadline = [DateTime]::UtcNow.AddSeconds(9)
        do {
            foreach ($name in $Names) {
                $conditions = [System.Windows.Automation.Condition[]]@(
                    [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $ControlType),
                    [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $name)
                )
                $condition = [System.Windows.Automation.AndCondition]::new($conditions)
                $element = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
                if ($null -ne $element -and $element.Current.IsEnabled -and -not $element.Current.IsOffscreen) { return $element }
            }
            Start-Sleep -Milliseconds 300
        } while ([DateTime]::UtcNow -lt $deadline)
        return $null
    }

    function Invoke-ShellControl($Element) {
        $pattern = $null
        if (-not $Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { throw 'InvokePattern unavailable' }
        ([System.Windows.Automation.InvokePattern]$pattern).Invoke()
    }

    # These are exact accessible names from the local React shell, not web content.
    # The parent requires a fresh workspace, so no ChatGPT child exists yet.
    $stage = 'navigation_control'
    $nav = Find-ShellControl @('ChatGPT') ([System.Windows.Automation.ControlType]::Button)
    if ($null -eq $nav) { throw 'Navigation control unavailable' }
    Invoke-ShellControl $nav
    $result.navigationInvoked = $true

    $stage = 'add_profile_control'
    $add = Find-ShellControl @('Thêm hồ sơ', 'Add profile') ([System.Windows.Automation.ControlType]::Button)
    if ($null -eq $add) { throw 'Add profile control unavailable' }
    Invoke-ShellControl $add
    $result.addProfileInvoked = $true

    $stage = 'profile_name_control'
    $name = Find-ShellControl @('Tên hồ sơ', 'Profile name') ([System.Windows.Automation.ControlType]::Edit)
    if ($null -eq $name) { throw 'Profile name control unavailable' }
    $valuePattern = $null
    if (-not $name.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$valuePattern)) { throw 'ValuePattern unavailable' }
    ([System.Windows.Automation.ValuePattern]$valuePattern).SetValue('Windows smoke')
    $result.profileNameEntered = $true

    $stage = 'create_profile_control'
    $create = Find-ShellControl @('Tạo hồ sơ', 'Create profile') ([System.Windows.Automation.ControlType]::Button)
    if ($null -eq $create) { throw 'Create profile control unavailable' }
    Invoke-ShellControl $create
    $result.createProfileInvoked = $true

    # STOP all UIA tree queries here: creating a profile may mount a remote child.
    # A passive screenshot is taken by the parent after a bounded observation period.
    $result.status = 'shell_actions_submitted'
    $result.reason = 'profile_creation_and_public_page_require_visual_review'
} catch {
    # Do not dump accessibility trees, arbitrary names, exception text or web data.
    $result.status = 'not_verified'
    $result.reason = $stage + '_unavailable'
} finally {
    $result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
}
