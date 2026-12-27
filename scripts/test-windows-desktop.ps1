# -All runs every unit test of the app instead of the release list below.
param([switch]$All)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot

Push-Location -LiteralPath $repo
try {
    $artifacts = cargo test --locked -p workspace-core --lib --no-run --message-format=json-render-diagnostics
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
    'claude_quota_shows_what_is_left_and_old_configs_switch_once'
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
$source = Join-Path $repo 'src-tauri'
if (-not $All) {
    Push-Location -LiteralPath $source
    try {
        & $testExecutable --test-threads=1 @filters
        exit $LASTEXITCODE
    } finally {
        Pop-Location
    }
}

# Many tests set environment variables, so each process runs one test at a time. Several processes
# share the list, each with its own temporary folder. A test that fails is run again alone, so that
# only real failures count, and a test that never ends is named instead of holding up the rest.
$names = @(& $testExecutable --list --format terse | Where-Object { $_ -match ': test$' } | ForEach-Object { $_ -replace ': test$', '' })
if (-not $names.Count) { throw 'The test executable lists no tests' }
$size = 100
$count = [int][Math]::Ceiling($names.Count / $size)
$work = Join-Path ([IO.Path]::GetTempPath()) "rust-tests-$PID"
$results = 0..($count - 1) | ForEach-Object -ThrottleLimit ([Math]::Max(2, [Environment]::ProcessorCount)) -Parallel {
    $part = $_
    $all = $using:names
    $left = @($all | Select-Object -Skip ($part * $using:size) -First $using:size)
    $folder = Join-Path $using:work $part
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $failed = @(); $stuck = @(); $detail = ''; $ran = 0
    while ($left.Count) {
        $info = [Diagnostics.ProcessStartInfo]::new($using:testExecutable)
        $info.WorkingDirectory = $using:source
        $info.RedirectStandardOutput = $true
        $info.RedirectStandardError = $true
        $info.Environment['TEMP'] = $folder
        $info.Environment['TMP'] = $folder
        foreach ($argument in @('--test-threads=1', '--exact') + $left) { $info.ArgumentList.Add($argument) }
        $process = [Diagnostics.Process]::Start($info)
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        $ended = $process.WaitForExit(240000)
        if (-not $ended) { $process.Kill($true); $process.WaitForExit(10000) | Out-Null }
        $text = if ($output.Wait(10000)) { $output.Result } else { '' }
        $seen = @([regex]::Matches($text, '(?m)^test (\S+) \.\.\. ') | ForEach-Object { $_.Groups[1].Value })
        $ran += $seen.Count
        $failed += @([regex]::Matches($text, '(?m)^test (\S+) \.\.\. FAILED') | ForEach-Object { $_.Groups[1].Value })
        if ($ended -and $process.ExitCode -in 0, 101) {
            $at = $text.IndexOf("`nfailures:")
            if ($at -ge 0) { $detail += $text.Substring($at) }
            break
        }
        # Stopped or crashed: the last test that started is the cause, and the ones after it still have to run.
        $last = if ($seen.Count) { $seen[-1] } else { $left[0] }
        $stuck += "$last ($(if ($ended) { "exit code $($process.ExitCode)" } else { 'no end after 4 minutes' }))"
        if ($errors.Wait(2000)) { $detail += "`n$last`n" + $errors.Result }
        $at = [Array]::IndexOf($left, $last)
        $left = @($left | Select-Object -Skip ([Math]::Max(0, $at) + 1))
    }
    [pscustomobject]@{ Part = $part; Ran = $ran; Failed = $failed; Stuck = $stuck; Detail = $detail; Seconds = [int]$clock.Elapsed.TotalSeconds }
}
$results | Sort-Object Seconds -Descending | Select-Object -First 5 | ForEach-Object { Write-Output "part $($_.Part): $($_.Ran) tests, $($_.Seconds) s" }
$results | Where-Object Detail | ForEach-Object { Write-Output $_.Detail }

$confirmed = @()
Push-Location -LiteralPath $source
try {
    foreach ($name in @($results | ForEach-Object { $_.Failed })) {
        & $testExecutable --test-threads=1 --exact $name | Out-Null
        if ($LASTEXITCODE -ne 0) { $confirmed += $name } else { Write-Output "Passes alone: $name" }
    }
} finally {
    Pop-Location
}
$stuck = @($results | ForEach-Object { $_.Stuck })
$ran = ($results | Measure-Object Ran -Sum).Sum
Write-Output "Listed $($names.Count), started $ran, failed $($confirmed.Count), stopped or crashed $($stuck.Count)"
$confirmed | ForEach-Object { Write-Output "FAILED $_" }
$stuck | ForEach-Object { Write-Output "STUCK $_" }
Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
if ($confirmed.Count -or $stuck.Count -or $ran -lt $names.Count) { exit 1 }
exit 0
