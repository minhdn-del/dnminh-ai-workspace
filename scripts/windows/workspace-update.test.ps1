#Requires -Version 7.4
# Disposable data only, isolated from all real user profiles. No installer runs.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$env:GITHUB_ACTIONS -or !$env:RUNNER_TEMP) { throw 'GitHub-hosted checks only.' }
$tool = Join-Path $PSScriptRoot 'workspace-update.ps1'
$root = Join-Path $env:RUNNER_TEMP ('Workspace dữ liệu ' + [guid]::NewGuid().ToString('N'))
$originalLocal = $env:LOCALAPPDATA
$originalHome = $env:USERPROFILE
function Assert-UpdateTest([bool]$Condition,[string]$Failure) { if (!$Condition) { throw $Failure } }
try {
    $env:LOCALAPPDATA = Join-Path $root 'AppData\Local'
    $env:USERPROFILE = Join-Path $root 'Home'
    $program = Join-Path $env:LOCALAPPDATA 'DNMINH AI Workspace'
    $profile = Join-Path $env:USERPROFILE '.cockpit_tools'
    $web = Join-Path $env:LOCALAPPDATA 'com.dnminh.ai-workspace'
    $parent = Join-Path $root 'backups'
    foreach ($folder in @($program,"$web\ai-browser","$web\EBWebView\IndexedDB",$parent,$env:USERPROFILE,"$root\data")) {
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
    }
    New-Item -ItemType Junction -Path $profile -Target "$root\data" | Out-Null
    'old' | Set-Content -LiteralPath "$program\cockpit-tools.exe"
    'before' | Set-Content -LiteralPath "$root\before.exe"
    'after' | Set-Content -LiteralPath "$root\after.exe"
    'settings' | Set-Content -LiteralPath "$profile\config.json"
    'test' | Set-Content -LiteralPath "$profile\instance_registry.sqlite"
    'profiles' | Set-Content -LiteralPath "$web\ai-browser\profiles.json"
    'local data' | Set-Content -LiteralPath "$web\EBWebView\IndexedDB\sample"
    $arguments = @{
        PreviousInstaller="$root\before.exe"; Installer="$root\after.exe"; Version='2.0.0';
        BackupParent=$parent; PreviousSetupHash=(Get-FileHash -LiteralPath "$root\before.exe").Hash
        PreviousProgramHash=(Get-FileHash -LiteralPath "$program\cockpit-tools.exe").Hash
        SetupHash=(Get-FileHash -LiteralPath "$root\after.exe").Hash
        ProgramHash=('0' * 64); BackupOnly=$true
    }
    $bad = $arguments.Clone()
    $bad.SetupHash = '1' * 64
    $rejected = $false
    try { & $tool @bad | Out-Null } catch { $rejected = $_.Exception.Message.Contains('SHA-256') }
    Assert-UpdateTest $rejected 'A changed installer was accepted'
    $bad = $arguments.Clone()
    $bad.BackupParent = "$root\data"
    $rejected = $false
    try { & $tool @bad | Out-Null } catch { $rejected = $_.Exception.Message.Contains('dữ liệu nguồn') }
    Assert-UpdateTest $rejected 'Backup inside the source junction was accepted'
    $directory = & $tool @arguments
    Assert-UpdateTest ((Get-Acl -LiteralPath $directory).AreAccessRulesProtected) 'Backup ACL inherited'
    Assert-UpdateTest ((Get-Content -LiteralPath "$directory\com.dnminh.ai-workspace\EBWebView\IndexedDB\sample") -ceq 'local data') 'Lost WebView state'
    Assert-UpdateTest ((Get-Content -LiteralPath "$directory\.cockpit_tools\instance_registry.sqlite") -ceq 'test') 'Lost app state'
    Assert-UpdateTest ((Get-Content -LiteralPath "$directory\program\cockpit-tools.exe") -ceq 'old') 'Lost previous app'
    Assert-UpdateTest ((Get-Content -LiteralPath "$directory\previous-installer.exe") -ceq 'before') 'Lost rollback installer'
    Assert-UpdateTest ((Get-Content -LiteralPath "$directory\backup.json" -Raw | ConvertFrom-Json).targetVersion -ceq '2.0.0') 'Missing backup manifest'
    Write-Host 'Workspace update backup checks passed.'
} finally {
    $env:LOCALAPPDATA = $originalLocal
    $env:USERPROFILE = $originalHome
}
exit 0
