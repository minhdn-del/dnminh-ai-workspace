#Requires -Version 7.4
# Manually invoked after the owner closes Workspace. Hashes are provided by the
# release receiver after matching the artifact to the hosted install evidence.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PreviousInstaller,
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$PreviousSetupHash,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$PreviousProgramHash,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$SetupHash,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ProgramHash,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$BackupParent,
    [switch]$BackupOnly
)
$ErrorActionPreference = 'Stop'
# Robocopy also uses nonzero exit codes for successful copies.
$PSNativeCommandUseErrorActionPreference = $false
Set-StrictMode -Version Latest
$installed = Join-Path $env:LOCALAPPDATA 'DNMINH AI Workspace'
$program = Join-Path $installed 'cockpit-tools.exe'
$profileData = Join-Path $env:USERPROFILE '.cockpit_tools'
$webData = Join-Path $env:LOCALAPPDATA 'com.dnminh.ai-workspace'
function Assert-WorkspaceClosed {
    if (Get-Process -Name cockpit-tools -ErrorAction SilentlyContinue) {
        throw 'Hãy lưu công việc rồi chọn Thoát ứng dụng trong Workspace trước khi chạy lại lối tắt. Không tiến trình nào bị buộc đóng.'
    }
}
function Assert-WorkspaceDigest([string]$Path,[string]$Expected) {
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Expected) {
        throw "Mã SHA-256 không khớp ở $(Split-Path -Path $Path -Leaf)."
    }
}
function Copy-WorkspaceState([string]$Source,[string]$Destination) {
    Assert-WorkspaceClosed
    & robocopy.exe $Source $Destination /E /XJ /COPY:DAT /R:2 /W:1 /NFL /NDL /NP /NJH /NJS | Out-Null
    if ($LASTEXITCODE -ge 8) { throw 'Sao lưu gặp lỗi. Chưa chạy bộ cài.' }
}
function Confirm-WorkspaceBackup([string]$Source,[string]$Destination,[string]$Name) {
    $expected = (Get-FileHash -LiteralPath (Join-Path $Source $Name) -Algorithm SHA256).Hash
    Assert-WorkspaceDigest (Join-Path $Destination $Name) $expected
}

$lock = [System.Threading.Mutex]::new($false,'Local\DNMINH-Workspace-Update')
$owned = $false
try {
    try { $owned = $lock.WaitOne(0) }
    catch [System.Threading.AbandonedMutexException] { $owned = $true }
    if (!$owned) { throw 'Một bản cập nhật khác đang chạy.' }
    if ((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash -eq $ProgramHash) {
        Write-Host "Máy đã có đúng phiên bản $Version."
        return
    }
    Assert-WorkspaceClosed
    Assert-WorkspaceDigest $program $PreviousProgramHash
    Assert-WorkspaceDigest $PreviousInstaller $PreviousSetupHash
    Assert-WorkspaceDigest $Installer $SetupHash
    $parent = Get-Item -LiteralPath $BackupParent -Force
    if (!$parent.PSIsContainer -or $parent.LinkType -or $parent.FullName.StartsWith('\\')) {
        throw 'Chọn một thư mục sao lưu cục bộ độc lập.'
    }
    foreach ($source in @($installed,$profileData,$webData)) {
        $item = Get-Item -LiteralPath $source -Force
        $roots = @($item.FullName)
        if ($item.LinkType) { $roots += $item.ResolveLinkTarget($true).FullName }
        foreach ($root in $roots) {
            if (($parent.FullName + '\').StartsWith(($root + '\'),[StringComparison]::OrdinalIgnoreCase)) {
                throw 'Thư mục sao lưu nằm bên trong dữ liệu nguồn.'
            }
        }
    }
    $suffix = (Get-Date -Format yyyyMMdd-HHmmss) + '-' + [guid]::NewGuid().ToString('N').Substring(0,8)
    $backup = Join-Path $parent.FullName "DN-Workspace-$Version-$suffix"
    New-Item -ItemType Directory -Path $backup | Out-Null
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    & icacls.exe $backup '/inheritance:r' '/grant:r' ("*" + $sid + ":(OI)(CI)F") '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    if ($LASTEXITCODE -ne 0 -or !(Get-Acl -LiteralPath $backup).AreAccessRulesProtected) {
        throw 'Không giới hạn được quyền truy cập bản sao lưu.'
    }
    Write-Host "Đang sao lưu vào $backup"
    Copy-WorkspaceState $installed "$backup\program"
    Copy-Item -LiteralPath $PreviousInstaller -Destination "$backup\previous-installer.exe"
    Assert-WorkspaceDigest "$backup\previous-installer.exe" $PreviousSetupHash
    Assert-WorkspaceDigest "$backup\program\cockpit-tools.exe" $PreviousProgramHash
    Copy-WorkspaceState $profileData "$backup\.cockpit_tools"
    Copy-WorkspaceState $webData "$backup\com.dnminh.ai-workspace"
    foreach ($name in @('config.json','secure-account-storage.key','account_groups.sqlite','provider_current_accounts.sqlite','instance_registry.sqlite')) {
        if ($name -eq 'config.json' -or (Test-Path -LiteralPath (Join-Path $profileData $name))) {
            Confirm-WorkspaceBackup $profileData "$backup\.cockpit_tools" $name
        }
    }
    Confirm-WorkspaceBackup $webData "$backup\com.dnminh.ai-workspace" 'ai-browser\profiles.json'
    Assert-WorkspaceClosed
    Assert-WorkspaceDigest $program $PreviousProgramHash
    Assert-WorkspaceDigest $Installer $SetupHash
    @{ targetVersion=$Version; originalProgram=$PreviousProgramHash; originalInstaller=$PreviousSetupHash;
        targetProgram=$ProgramHash; targetInstaller=$SetupHash; saved=(Get-Date -Format s) } |
        ConvertTo-Json | Set-Content -LiteralPath "$backup\backup.json" -Encoding utf8
    Write-Host 'Đã sao lưu và đối chiếu dữ liệu.'
    if ($BackupOnly) { return $backup }
    Write-Host "Đang cài Workspace $Version. Vui lòng giữ ứng dụng đóng."
    Assert-WorkspaceClosed
    $job = Start-Process -FilePath $Installer -ArgumentList '/S','/UPDATE' -WindowStyle Hidden -Wait -PassThru
    if ($job.ExitCode -ne 0) { throw "Bộ cài trả mã $($job.ExitCode). Bản sao lưu ở $backup" }
    Assert-WorkspaceDigest $program $ProgramHash
    if ((Get-Item -LiteralPath $program).VersionInfo.ProductVersion -cne $Version) {
        throw "Sai phiên bản sau khi cài. Bản sao lưu ở $backup"
    }
    Write-Host "Đã cài và đối chiếu SHA-256 phiên bản $Version."
    return $backup
} finally {
    if ($owned) { $lock.ReleaseMutex() }
    $lock.Dispose()
}
