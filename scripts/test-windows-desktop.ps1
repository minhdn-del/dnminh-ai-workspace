# -All runs every unit test of the app instead of the release list below.
param([switch]$All)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot

Push-Location -LiteralPath $repo
try {
    $artifacts = cargo test --locked -p cockpit-tools --lib --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$testExecutables = @(
    $artifacts | ForEach-Object {
        $message = ConvertFrom-Json -InputObject $_
        if ($message.reason -eq 'compiler-artifact' -and $message.profile.test -and $message.executable) {
            $message.executable
        }
    }
)
if ($testExecutables.Count -ne 1) { throw 'Expected one desktop Rust test executable' }
$testExecutable = $testExecutables[0]

# Tauri embeds this activation dependency in the desktop application only.
# TaskDialogIndirect also needs Common Controls v6 when the test executable loads.
$manifest = "$testExecutable.dnminh.manifest"
@'
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
</assembly>
'@ | Set-Content -LiteralPath $manifest -Encoding ascii

$sdkPaths = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin\*\x64\mt.exe'
$manifestTool = Get-ChildItem -Path $sdkPaths -File | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $manifestTool) { throw 'Windows SDK manifest tool not found' }
& $manifestTool.FullName -nologo -manifest $manifest "-outputresource:$testExecutable;#1"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$filters = @(
    'commands::agent_hub::'
    'modules::ai_browser'
    'commands::codex::switch_safety'
    'modules::codex_app_injection::activity_state'
    'modules::claude_session_usage'
    'modules::codex_instance::switch_tests'
    'codex_store_gui_exe_tests::'
    'codex_windows_default_launch_tests::'
    'codex_windows_managed_launch_tests::manifest_'
    'codex_windows_managed_launch_tests::default_registration_'
    'codex_windows_managed_launch_tests::registration_'
    'codex_windows_managed_launch_tests::native_validation_'
    'codex_windows_managed_launch_tests::registered_store_route_'
    'codex_windows_managed_launch_tests::package_validation_'
    'modules::update_checker'
    'modules::external_import::tests'
    'codex::custom_provider_usage::tests'
    'oauth_projection_preserves_a_manually_configured_loopback_endpoint'
    'codex_local_access::native_diagnostic_tests'
    'codex_model_catalog::tests'
    'modules::websocket::bind_tests'
    'commands::account_auto_refresh::tests'
    'commands::cli_launch_path::tests'
    'modules::claude_account::cli_sync_tests'
    'claude_desktop_gateway_config::tests'
    'tests::windows_periodic_refresh'
    'tests::windows_without_periodic_refresh'
    'account_storage_status'
    'modules::account_groups_store'
    'modules::antigravity_account_index_store'
    'modules::codex_account_index_store'
    'modules::config::tests'
    'modules::data_paths'
    'modules::epoch_time'
    'modules::i18n'
    'modules::instance_registry'
    'modules::local_history_store'
    'modules::history_store'
    'modules::provider_account_index'
    'modules::provider_current_state'
    'modules::tray_layout'
    'google_oauth_config'
    'quota_window_threshold_tests'
)
if ($All) { $filters = @() }
Push-Location -LiteralPath (Join-Path $repo 'src-tauri')
try {
    & $testExecutable --test-threads=1 @filters
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
