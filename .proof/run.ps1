$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$filter = 'window::tests::input::custom_caption_side_resize_stops_at_the_client_edge'

foreach ($line in Get-Content .proof/SHA256SUMS) {
    $sha, $file = $line -split '\s+', 2
    if ((Get-FileHash -Algorithm SHA256 ".proof/$file").Hash -ne $sha) { throw "Wrong checksum for $file" }
    Write-Host "$sha $file"
}

function Run-Case([string]$patch) {
    git apply --check ".proof/$patch.patch"
    if ($LASTEXITCODE -ne 0) { throw "Patch check failed for $patch" }
    git apply ".proof/$patch.patch"
    if ($LASTEXITCODE -ne 0) { throw "Failed to apply $patch" }

    Write-Host "=== $patch ==="
    $output = cargo test --locked -p gpui_platform_windows --lib $filter -- --exact --test-threads=1 --nocapture 2>&1
    $status = $LASTEXITCODE
    $output | ForEach-Object { Write-Host $_ }
    $log = $output -join "`n"
    if ($patch -eq 'red') {
        $verified = $status -eq 101 -and $log -match '0 passed; 1 failed' -and $log -match 'side hit test inside client at \d+ DPI, client x=0: got 10, expected 1'
    } else {
        $verified = $status -eq 0 -and $log -match '1 passed; 0 failed' -and $log -match 'DPI 120:' -and $log -match 'DPI 144:'
    }
    Write-Host "RESULT $patch verified=$verified cargo_exit=$status"
    return $verified
}

$red = Run-Case red
git apply -R .proof/red.patch
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$green = Run-Case candidate
if (!$red -or !$green) { exit 1 }

foreach ($test in @(
    'window::tests::captured_caption_release_respects_resize_border',
    'window::tests::input::title_bar_tab_drag_holds_the_capture_until_release'
)) {
    cargo test --locked -p gpui_platform_windows --lib $test -- --exact --test-threads=1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

node ./script/release-notes check
exit $LASTEXITCODE
