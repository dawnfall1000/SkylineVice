# Build the Windows audio-removal QA matrix with a private Ninja tree.
param(
    [ValidateSet('Debug', 'Release')][string]$Config = 'Release',
    [string]$Glslang = '',
    [string]$SubmoduleCache = '',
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
& cmake -S "$repo/third_party/KytyPS5" -B $build -DBUILD_TESTING=ON "-DKYTY_BUILD_LAUNCHER=$launcherFlag"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if ($ConfigureOnly) { exit 0 }
# This is the Windows workflow's explicit test-target list, not every optional
# upstream fixture. Keep failures visible: -k 0 collects all link/compile errors.
$targets = @('kyty_emulator', 'controller_settings_tests', 'host_input_tests', 'ime_dialog_tests', 'lru_cache_tests', 'virtual_memory_allocation_tests', 'shader_recompiler_compute_tests', 'resource_tracking_tests', 'scalar_provenance_tests', 'resource_materialization_tests', 'shader_vertex_metadata_tests', 'archive_file_tests', 'memory_tracker_tests', 'page_manager_tests', 'image_page_table_tests', 'bit_array_tests', 'build_flags_tests', 'event_queue_lifetime_tests', 'sync_on_address_tests', 'save_data_memory_tests', 'trophy_system_tests', 'png_enc_tests', 'jpeg_dec_tests', 'jpeg_enc_tests', 'occlusion_queries_tests', 'ces_tests', 'save_data_dialog_tests', 'psml_tests')
if ($Launcher) { $targets += 'launcher' }
& cmake --build $build --target @targets --parallel $Jobs -- -k 0
$result = $LASTEXITCODE
$pkgfs = "$repo/target/audio-qa/pkgfs/release/sv_pkgfs.dll"
if (Test-Path $pkgfs) { Copy-Item $pkgfs -Destination $build -Force }
exit $result
