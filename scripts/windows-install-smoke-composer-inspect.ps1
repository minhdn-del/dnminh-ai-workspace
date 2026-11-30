# Read-only metadata inspection of Edit/TextBox controls in a fresh anonymous app.
# No values, text ranges, documents, conversation text, focus changes or input.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][int]$ApplicationProcessId,
    [Parameter(Mandatory = $true)][long]$ApplicationStartTimeUtcTicks,
    [Parameter(Mandatory = $true)][long]$ApplicationWindowHandle,
    [Parameter(Mandatory = $true)][string]$ResultPath,
    [switch]$FreshWorkspaceVerified,
    [switch]$FreshProfileCreationSubmitted
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$result = [ordered]@{
    schemaVersion = 1
    kind = 'Edit/TextBox accessibility metadata only; fresh anonymous profile'
    status = 'not_verified'
    stopReason = 'inspection_not_started'
    rootProcessId = $ApplicationProcessId
    rootProcessStartTimeVerified = $false
    rootWindowOwnerVerified = $false
    freshWorkspaceVerified = [bool]$FreshWorkspaceVerified
    freshProfileCreationSubmitted = [bool]$FreshProfileCreationSubmitted
    remoteComposerAccessibilityUsed = $false
    conversationContentRead = $false
    valueOrTextPatternContentRead = $false
    documentOrTreeDumped = $false
    nativeKeyboardInputSent = $false
    chatSubmitted = $false
    maximumControls = 16
    maximumLabelCharacters = 100
    editControlCount = 0
    composerCandidateIndexes = @()
    controls = @()
}
$stage = 'fresh_profile_guard'

function Test-RootIdentity {
    try {
        $process = Get-Process -Id $ApplicationProcessId -ErrorAction Stop
        return $process.StartTime.ToUniversalTime().Ticks -eq $ApplicationStartTimeUtcTicks -and -not $process.HasExited
    } catch { return $false }
}

function Limit-MetadataLabel([string]$Label) {
    if ([string]::IsNullOrEmpty($Label)) { return '' }
    $sanitized = [regex]::Replace($Label, '[\p{Cc}\p{Cf}]', ' ').Trim()
    return $sanitized.Substring(0, [Math]::Min(100, $sanitized.Length))
}

function Read-ControlBounds($Element) {
    $rect = $Element.Current.BoundingRectangle
    if ($rect.IsEmpty -or [double]::IsInfinity($rect.X) -or [double]::IsNaN($rect.X)) { return $null }
    return [ordered]@{ x = [Math]::Round($rect.X, 2); y = [Math]::Round($rect.Y, 2); width = [Math]::Round($rect.Width, 2); height = [Math]::Round($rect.Height, 2) }
}

try {
    if ($env:GITHUB_ACTIONS -ne 'true' -or -not $FreshWorkspaceVerified -or -not $FreshProfileCreationSubmitted) { throw 'Fresh anonymous profile required' }
    $stage = 'root_identity_guard'
    if (-not (Test-RootIdentity)) { throw 'Root process identity unavailable' }
    $result.rootProcessStartTimeVerified = $true
    Add-Type -AssemblyName System.Drawing
    Add-Type -Path (Join-Path $PSScriptRoot 'windows-install-smoke-native.cs') -ReferencedAssemblies System.Drawing
    [InstallSmokeWindow]::Initialize()
    $window = [IntPtr]$ApplicationWindowHandle
    if ([InstallSmokeWindow]::Find([uint32]$ApplicationProcessId) -ne $window -or -not [InstallSmokeWindow]::Responding($window, [uint32]$ApplicationProcessId)) { throw 'Root window identity unavailable' }
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
    if ($null -eq $root -or $root.Current.ProcessId -ne $ApplicationProcessId) { throw 'Wrong accessibility root' }
    $result.rootWindowOwnerVerified = $true

    $stage = 'edit_metadata_query'
    # UIA represents a standard TextBox or exposed contenteditable textbox as
    # ControlType.Edit. No Document/Text controls or unfiltered tree are read.
    $condition = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
    $result.remoteComposerAccessibilityUsed = $true
    $edits = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    $result.editControlCount = $edits.Count
    if ($edits.Count -eq 0 -or $edits.Count -gt 16) {
        $result.status = 'stopped'
        $result.stopReason = 'no_edit_controls_or_unknown_page'
    } else {
        $controls = [System.Collections.Generic.List[object]]::new()
        $loginOrChallenge = $false
        for ($index = 0; $index -lt $edits.Count; $index++) {
            if (-not (Test-RootIdentity)) { throw 'Root identity changed' }
            $element = $edits.Item($index)
            $current = $element.Current
            # A password field is a stop signal. Never obtain its pattern value.
            if ($current.IsPassword) { $loginOrChallenge = $true; break }
            $name = Limit-MetadataLabel $current.Name
            $help = Limit-MetadataLabel $current.HelpText
            $label = ($name + ' ' + $help).Trim()
            if (-not $current.IsOffscreen -and $current.IsEnabled -and $label -match '(?i)email|e-mail|password|passcode|verification|one.time|captcha|challenge|verify.{0,30}human|security code|phone number|mật khẩu|xác minh|số điện thoại') { $loginOrChallenge = $true; break }
            # Pattern PROGRAMMATIC NAMES only. Never obtain a ValuePattern value
            # or TextPattern range, and never invoke a pattern on this element.
            $patterns = @($element.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName } | Sort-Object -Unique)
            $controls.Add([ordered]@{
                index = $index
                name = $name
                helpText = $help
                controlType = $current.ControlType.ProgrammaticName
                supportedPatternNames = $patterns
                keyboardFocusable = [bool]$current.IsKeyboardFocusable
                enabled = [bool]$current.IsEnabled
                offscreen = [bool]$current.IsOffscreen
                bounds = Read-ControlBounds $element
                processId = [int]$current.ProcessId
            })
        }
        if ($loginOrChallenge) {
            $result.status = 'stopped'
            $result.stopReason = 'login_or_challenge_control_detected'
            # Do not persist any metadata from a page classified as auth/challenge.
            $result.controls = @()
        } else {
            $result.controls = $controls.ToArray()
            $candidates = @($result.controls | Where-Object {
                $_.enabled -and $_.keyboardFocusable -and -not $_.offscreen -and
                ($_.name -match '^(?i:Ask ChatGPT|Message ChatGPT|Send a message|Hỏi ChatGPT|Nhắn tin cho ChatGPT)$' -or $_.helpText -match '^(?i:Ask ChatGPT|Message ChatGPT|Send a message|Hỏi ChatGPT|Nhắn tin cho ChatGPT)$')
            })
            $result.composerCandidateIndexes = @($candidates | ForEach-Object { $_.index })
            if ($candidates.Count -eq 1) {
                $result.status = 'metadata_only_composer_candidate'
                $result.stopReason = 'inspection_complete_no_input_or_chat_authorized'
            } else {
                $result.status = 'stopped'
                $result.stopReason = 'composer_unknown_or_ambiguous'
            }
        }
    }
    if (-not (Test-RootIdentity) -or -not [InstallSmokeWindow]::Responding($window, [uint32]$ApplicationProcessId)) { throw 'Root identity changed after inspection' }
} catch {
    $result.status = 'not_verified'
    $result.stopReason = $stage + '_unavailable'
    $result.controls = @()
    $result.composerCandidateIndexes = @()
} finally {
    # No exception text, arbitrary UI tree, input value, URL, credentials or chats.
    $result['inspectionFinished'] = $true
    $result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
}
