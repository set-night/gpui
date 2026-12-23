$ErrorActionPreference = 'Stop'
$filter = 'window::tests::h17_warp_window_retention'
$proof = Join-Path $PWD '.proof'
function Build-Probe($name) {
    $lines = cargo test --release --locked -j 2 -p gpui_platform_windows --features headless-renderer --lib --no-run --message-format=json
    if ($LASTEXITCODE -ne 0) { throw "Build failed for $name" }
    $matches = $lines | ForEach-Object { ConvertFrom-Json -InputObject $_ } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'gpui_platform_windows' -and $_.profile.test -and $_.executable
    }
    if (@($matches).Count -ne 1) { throw "Expected one test executable for $name" }
    $exe = Join-Path $proof "$name.exe"
    Copy-Item $matches.executable $exe
    Get-FileHash $exe | Out-Host
}
function Run-Probe($name, $mode, $adapter) {
    $env:H17_MODE = $mode
    $env:H17_EXPECT = if ($name -eq 'baseline') { 'retained' } else { 'trimmed' }
    if ($adapter -eq 'warp') { $env:H17_EXPLICIT_WARP = '1' } else { Remove-Item Env:H17_EXPLICIT_WARP -ErrorAction SilentlyContinue }
    if ($mode -eq 'pixels') {
        $env:H17_PIXEL_DIR = (New-Item -ItemType Directory -Path (Join-Path $proof "$adapter-$name-pixels")).FullName
    }
    Write-Host "H17 scenario $name $mode $adapter"
    $exe = Join-Path $proof "$name.exe"
    $log = & $exe $filter --exact --test-threads=1 --nocapture
    $status = $LASTEXITCODE
    $log | Out-Host
    if ($status -ne 0 -or ($log -join "`n") -notmatch '1 passed; 0 failed') { throw "Failed $name $mode $adapter" }
}
Build-Probe 'baseline'
foreach ($adapter in 'auto', 'warp') {
    foreach ($mode in 'memory', 'memory', 'pixels', 'alternating') { Run-Probe 'baseline' $mode $adapter }
}
[IO.File]::WriteAllBytes((Join-Path $proof "candidate.patch"), [Convert]::FromBase64String((Get-Content -Raw .proof/candidate.b64)))
git apply --check .proof/candidate.patch
if ($LASTEXITCODE -ne 0) { throw 'Candidate does not apply' }
git apply .proof/candidate.patch
if ($LASTEXITCODE -ne 0) { throw 'Candidate apply failed' }
Build-Probe 'candidate'
foreach ($adapter in 'auto', 'warp') {
    foreach ($mode in 'memory', 'memory', 'pixels', 'alternating') { Run-Probe 'candidate' $mode $adapter }
    $baseCaptures = @(Get-ChildItem (Join-Path $proof "$adapter-baseline-pixels") | Sort-Object Name)
    $fixCaptures = @(Get-ChildItem (Join-Path $proof "$adapter-candidate-pixels") | Sort-Object Name)
    if ($baseCaptures.Length -ne 3 -or $fixCaptures.Length -ne 3) { throw 'Expected three pre-present captures per run' }
    $hashes = @()
    for ($index = 0; $index -lt $baseCaptures.Length; $index++) {
        $before = [IO.File]::ReadAllBytes($baseCaptures[$index].FullName)
        $after = [IO.File]::ReadAllBytes($fixCaptures[$index].FullName)
        if (-not [System.Linq.Enumerable]::SequenceEqual[byte]($before, $after)) { throw "Pixel mismatch $adapter frame $index" }
        $hashes += (Get-FileHash $fixCaptures[$index].FullName).Hash
        Write-Host "H17 parity $adapter frame=$index bytes=$($after.Length) sha256=$($hashes[-1])"
    }
    if ($hashes[0] -ne $hashes[1] -or $hashes[1] -eq $hashes[2]) { throw 'Capture control failed' }
    foreach ($repeat in 1..5) {
        if ($repeat % 2 -eq 1) {
            Run-Probe 'baseline' 'small' $adapter
            Run-Probe 'candidate' 'small' $adapter
        } else {
            Run-Probe 'candidate' 'small' $adapter
            Run-Probe 'baseline' 'small' $adapter
        }
    }
}
