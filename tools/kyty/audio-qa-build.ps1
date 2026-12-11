# Build the Windows audio-removal QA matrix with a private Ninja tree.
param(
    [ValidateSet('Debug', 'Release')][string]$Config = 'Release',
    [string]$Glslang = '',
    [string]$SubmoduleCache = '',
    [string]$QtPrefix = '',
    [ValidateRange(1, 64)][int]$Jobs = 4,
    [switch]$ConfigureOnly,
    [switch]$Launcher
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../..").Path
$build = "$repo/target/audio-qa/kyty-$Config"
$env:CMAKE_BUILD_PARALLEL_LEVEL = "$Jobs"
$deps = if ($Config -eq 'Release') { "$repo/target/audio-qa/deps" } else { "$repo/target/audio-qa/deps-$Config" }
& "$PSScriptRoot/build-kyty.ps1" -Build $build -Deps $deps -CargoTarget "$repo/target/audio-qa/pkgfs" -SubmoduleCache $SubmoduleCache -Glslang $Glslang -Config $Config -ConfigureOnly
if ($LASTEXITCODE) { exit $LASTEXITCODE }
# build-kyty imported MSVC, clang-cl (including its LLVM fallback) and Ninja into
# the process environment. Do not initialize vcvars twice.
$launcherFlag = if ($Launcher) { 'ON' } else { 'OFF' }
$qtArgs = @()
if ($QtPrefix) { $qtArgs = @("-DCMAKE_PREFIX_PATH=$QtPrefix") }
& cmake -S "$repo/third_party/KytyPS5" -B $build -DBUILD_TESTING=ON "-DKYTY_BUILD_LAUNCHER=$launcherFlag" @qtArgs
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if ($ConfigureOnly) { exit 0 }
# Build the configured aggregate, not just the upstream CI selection. Native
# fixture execution is separate so hardware-dependent tests stay explicit.
# svtrace_probe_tests is registered with CTest but is not in kyty_tests.
$targets = @('kyty_emulator', 'kyty_tests', 'svtrace_probe_tests')
if ($Launcher) { $targets += @('launcher', 'launcher_game_views_tests', 'launcher_cheat_tests') }
& cmake --build $build --target @targets --parallel $Jobs -- -k 0
$result = $LASTEXITCODE
$pkgfs = "$repo/target/audio-qa/pkgfs/release/sv_pkgfs.dll"
if (Test-Path $pkgfs) {
    Copy-Item $pkgfs -Destination $build -Force
    if (Test-Path "$build/launcher") { Copy-Item $pkgfs -Destination "$build/launcher" -Force }
}
exit $result
