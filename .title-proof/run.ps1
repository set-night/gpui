$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$base = '7f73dec971bfbb0be7742f8819d113a6368c4b44'
$parent = git rev-parse HEAD^
if ($LASTEXITCODE -ne 0 -or $parent -ne $base) { throw "Wrong upstream SHA: $parent" }
$os = Get-CimInstance Win32_OperatingSystem
Write-Host "Base $parent. $($os.Caption), build $($os.BuildNumber), session $((Get-Process -Id $PID).SessionId)"
if ((Get-Item .).PSDrive.Free -lt 6GB) { throw 'Less than 6 GiB free on the runner' }
$sha, $file = (Get-Content .title-proof/SHA256SUMS) -split '\s+', 2
$actual = (Get-FileHash -Algorithm SHA256 $file).Hash
if ($actual -ne $sha) { throw "Probe SHA mismatch: expected $sha, got $actual" }
Write-Host "Probe SHA256 $actual"
git apply --unidiff-zero --check $file
if ($LASTEXITCODE -ne 0) { throw 'Probe patch check failed' }
git apply --unidiff-zero $file
if ($LASTEXITCODE -ne 0) { throw 'Probe patch did not apply' }
$status = 0
foreach ($case in @('custom_caption_observes_window_appearance', 'dark_mode_follows_system_theme_without_an_appearance_callback', 'visible_caption_tracks_window_appearance')) {
    cargo test --locked -j 2 -p gpui_platform_windows --lib "window::tests::$case" -- --exact --nocapture --test-threads=1
    if ($LASTEXITCODE -ne 0) { $status = $LASTEXITCODE }
}
exit $status
