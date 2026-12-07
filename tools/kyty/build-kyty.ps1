<#
.SYNOPSIS
Build the vendored KytyPS5 (third_party/KytyPS5) with the SkylineVice bridge on Windows.

.DESCRIPTION
1. Fetches Kyty's submodules at the commits pinned in third_party/KytyPS5/PINNED into
   third_party/KytyPS5/3rdparty/<name> (git-ignored). -SubmoduleCache names a directory
   holding existing clones at the same relative paths (for example an earlier KytyPS5
   checkout); otherwise each submodule is fetched from its upstream URL.
2. Enters the MSVC x64 environment (headers, libraries, Windows SDK) and puts LLVM
   clang-cl and the Visual Studio Ninja on PATH. Kyty builds with clang-cl only.
3. Builds crates/sv-pkgfs (cargo, release, -CargoTarget) unless -NoPkgFs: Kyty links its
   import library so /app0 can be mounted from a game .pkg in place (--pkg), and the
   sv_pkgfs.dll is copied beside kyty_emulator.exe.
4. Configures with -DSKYLINEVICE_KYTY_BRIDGE_DIR=tools/kyty/bridge (compiles
   sv_kyty_bridge.cpp into kyty_emulator_core and defines SKYLINEVICE_KYTY_BRIDGE)
   and builds the kyty_emulator target (no Qt launcher, no tests).

Requirements: Visual Studio / Build Tools 2022+ with the x64 C++ tools and Windows SDK,
LLVM clang-cl (VS "C++ Clang tools" or C:\Program Files\LLVM), CMake >= 3.22,
glslang (glslang.exe or glslangValidator.exe; -Glslang, PATH or %VULKAN_SDK%\Bin), git,
network access for the first configure (FetchContent: opus, OpenXR, xbyak, zydis, zstd,
ZArchive) unless -Deps already holds them.

.EXAMPLE
pwsh tools/kyty/build-kyty.ps1 -Glslang C:\tools\glslang\bin
pwsh tools/kyty/build-kyty.ps1 -SubmoduleCache D:\src\KytyPS5 -Deps D:\cache\kyty-deps
#>
param(
    [string]$Build = "target/kyty/build",
    [string]$Deps = "target/kyty/deps",
    [string]$Glslang = "",
    [string]$SubmoduleCache = "",
    [string]$Config = "Release",
    [switch]$SkipSubmodules,
    [switch]$ConfigureOnly,
    # Cargo target directory for sv-pkgfs (default: $env:CARGO_TARGET_DIR, else target/wk-r57).
    [string]$CargoTarget = "",
    # Build without .pkg support (no sv-pkgfs).
    [switch]$NoPkgFs,
    # CMake targets (comma-separated or array), e.g. kyty_emulator,svtrace_tests.
    [string[]]$Targets = @('kyty_emulator')
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kyty = Join-Path $repo 'third_party/KytyPS5'
$bridge = (Join-Path $PSScriptRoot 'bridge') -replace '\\', '/'
foreach ($name in 'Build', 'Deps') {
    $value = Get-Variable -Name $name -ValueOnly
    if (-not [IO.Path]::IsPathRooted($value)) { Set-Variable -Name $name -Value (Join-Path $repo $value) }
}
$pinned = Get-Content (Join-Path $kyty 'PINNED') | Where-Object { $_ -notmatch '^\s*(#|$)' }
$commit = ($pinned | Where-Object { $_ -match '^commit ' }) -replace '^commit ', ''
Write-Host "KytyPS5 $commit (vendored) + SkylineVice bridge"

# 1. Submodules at their pinned commits.
function Test-Checkout([string]$dir, [string]$sha) {
    if (-not (Test-Path (Join-Path $dir '.git'))) { return $false }
    $head = git -C $dir rev-parse HEAD 2>$null
    return $LASTEXITCODE -eq 0 -and $head -eq $sha
}
if (-not $SkipSubmodules) {
    foreach ($line in $pinned | Where-Object { $_ -match '^submodule ' }) {
        $null, $path, $sha, $url = $line -split '\s+'
        $dir = Join-Path $kyty $path
        if (Test-Checkout $dir $sha) { continue }
        if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
        $source = if ($SubmoduleCache) { Join-Path $SubmoduleCache $path } else { '' }
        if ($source -and (Test-Path (Join-Path $source '.git'))) {
            git clone --quiet --no-checkout $source $dir
        } else {
            git init --quiet $dir
            git -C $dir remote add origin $url
        }
        if ($LASTEXITCODE) { throw "submodule ${path}: clone failed" }
        git -C $dir cat-file -e "$sha^{commit}" 2>$null
        if ($LASTEXITCODE) {
            git -C $dir fetch --quiet --depth 1 $url $sha
            if ($LASTEXITCODE) { throw "submodule ${path}: fetch $sha from $url failed" }
        }
        git -C $dir -c advice.detachedHead=false checkout --quiet --detach $sha
        if ($LASTEXITCODE) { throw "submodule ${path}: checkout $sha failed" }
        if (Test-Path (Join-Path $dir '.gitmodules')) {
            git -C $dir submodule update --quiet --init --recursive --depth 1
            if ($LASTEXITCODE) { throw "submodule ${path}: nested submodules failed" }
        }
        Write-Host "submodule ${path} @ $sha"
    }
}

# 2. MSVC x64 environment; clang-cl compiles, lld-link links.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -prerelease -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio with the x64 C++ tools is required' }
$vars = cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && set"
foreach ($line in $vars) { if ($line -match '^([^=]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] } }
$llvm = @("$vs\VC\Tools\Llvm\x64\bin", "$env:ProgramFiles\LLVM\bin") | Where-Object { Test-Path "$_\clang-cl.exe" } | Select-Object -First 1
if (-not $llvm) { throw 'clang-cl not found (install the VS C++ Clang tools or LLVM)' }
$ninja = "$vs\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja"
$env:PATH = "$llvm;$ninja;$env:PATH"

$glslangExe = $null
$candidates = @()
if ($Glslang) { $candidates += @($Glslang, (Join-Path $Glslang 'glslang.exe'), (Join-Path $Glslang 'glslangValidator.exe')) }
$candidates += @((Get-Command glslang, glslangValidator -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source))
if ($env:VULKAN_SDK) { $candidates += @("$env:VULKAN_SDK\Bin\glslang.exe", "$env:VULKAN_SDK\Bin\glslangValidator.exe") }
$glslangExe = $candidates | Where-Object { $_ -and (Test-Path $_ -PathType Leaf) } | Select-Object -First 1
if (-not $glslangExe) { throw 'glslang not found (pass -Glslang <dir or exe>, or install the Vulkan SDK)' }

# 3. sv-pkgfs (Rust, C ABI) for in-place .pkg mounts.
$pkgfsArgs = @()
$pkgfsDll = $null
if (-not $NoPkgFs) {
    if (-not $CargoTarget) { $CargoTarget = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target/wk-r57' } }
    if (-not [IO.Path]::IsPathRooted($CargoTarget)) { $CargoTarget = Join-Path $repo $CargoTarget }
    $env:CARGO_TARGET_DIR = $CargoTarget
    cargo build --release --manifest-path (Join-Path $repo 'Cargo.toml') -p sv-pkgfs
    if ($LASTEXITCODE) { throw 'sv-pkgfs build failed' }
    $pkgfsLib = Join-Path $CargoTarget 'release/sv_pkgfs.dll.lib'
    $pkgfsDll = Join-Path $CargoTarget 'release/sv_pkgfs.dll'
    foreach ($file in $pkgfsLib, $pkgfsDll) { if (-not (Test-Path -LiteralPath $file)) { throw "missing $file" } }
    $pkgfsArgs = @("-DSKYLINEVICE_PKGFS_INCLUDE=$((Join-Path $repo 'crates/sv-pkgfs/include') -replace '\\', '/')",
        "-DSKYLINEVICE_PKGFS_LIB=$($pkgfsLib -replace '\\', '/')")
}

# 4. Configure and build.
$cmakeArgs = @('-S', $kyty, '-B', $Build, '-G', 'Ninja', "-DCMAKE_BUILD_TYPE=$Config",
    '-DCMAKE_C_COMPILER=clang-cl', '-DCMAKE_CXX_COMPILER=clang-cl',
    '-DKYTY_BUILD_LAUNCHER=OFF', '-DBUILD_TESTING=OFF',
    "-DKYTY_GLSLANG_VALIDATOR=$($glslangExe -replace '\\', '/')",
    "-DFETCHCONTENT_BASE_DIR=$($Deps -replace '\\', '/')",
    "-DSKYLINEVICE_KYTY_BRIDGE_DIR=$bridge") + $pkgfsArgs
cmake @cmakeArgs
if ($LASTEXITCODE) { throw 'KytyPS5 configure failed' }
if ($ConfigureOnly) { return }
$Targets = @($Targets | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
cmake --build $Build --target @Targets --parallel
if ($LASTEXITCODE) { throw 'KytyPS5 build failed' }
if ($pkgfsDll) { Copy-Item -LiteralPath $pkgfsDll -Destination $Build -Force }
Write-Host "Built $(Join-Path $Build 'kyty_emulator.exe')"
