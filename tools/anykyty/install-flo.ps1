# Builds flo's pinned PSVI library and installs its matching C header.
# Apply patches 0001 through 0009 first. Rebuild AnyKyty after this script.
[CmdletBinding()]
param(
    [string] $Fork = 'G:/sv-flo-kyty',
    [string] $AnyKyty = 'G:/ak',
    [string] $Toolchain = 'stable'
)
$ErrorActionPreference = 'Stop'
$pin = 'cc30493d5bd46942f0da94cc418c7bcfe1abe700'
if (!(Test-Path -LiteralPath $Fork)) {
    git clone --no-checkout https://git.disroot.org/flo/kyty.git $Fork
    if ($LASTEXITCODE) { throw 'PSVI clone failed' }
    git -C $Fork checkout --detach $pin
    if ($LASTEXITCODE) { throw 'PSVI checkout failed' }
}
if ((git -C $Fork rev-parse HEAD) -ne $pin) { throw "Expected flo/kyty at $pin" }
if ((git -C $Fork status --porcelain --untracked-files=no) -or $LASTEXITCODE) { throw 'Expected an unmodified PSVI checkout' }
$shim = Join-Path $AnyKyty 'core/libs/prx/libSceAgcDriver/KytyShim/src'
if (!(Test-Path -LiteralPath "$shim/EntryGpu.cpp")) { throw 'Missing AnyKyty GPU shim' }
$header = Join-Path $Fork 'crates/psvi-ffi/include/psvi_ffi.h'
$dest = Join-Path $shim 'psvi_ffi.h'
if ((Test-Path -LiteralPath $dest) -and (Get-FileHash $dest).Hash -ne (Get-FileHash $header).Hash) {
    throw "Existing $dest differs from the pinned header"
}
$patch = Join-Path $PSScriptRoot '0010-flo-psvi.patch'
$spans = Join-Path $PSScriptRoot '0011-psvi-spans.patch'
$installed = Test-Path -LiteralPath "$shim/PsviObserver.hpp"
$hasSpans = Test-Path -LiteralPath "$shim/PsviOrigin.hpp"
if ($hasSpans -and $installed) { git -C $AnyKyty apply --reverse --check $spans }
elseif ($installed) { git -C $AnyKyty apply --reverse --check $patch }
else { git -C $AnyKyty apply --check $patch }
if ($LASTEXITCODE) { throw 'Check AnyKyty revision and patches through 0009' }
Push-Location $Fork
try {
    cargo "+$Toolchain" build --release --locked -p psvi-ffi --lib --target-dir target
    if ($LASTEXITCODE) { throw 'PSVI build failed' }
    $dll = (Resolve-Path 'target/release/psvi_ffi.dll').Path
} finally { Pop-Location }
if (!$installed) {
    git -C $AnyKyty apply $patch
    if ($LASTEXITCODE) { throw 'Observer patch failed' }
}
if (!$hasSpans) {
    git -C $AnyKyty apply $spans
    if ($LASTEXITCODE) { throw 'Span trace patch failed' }
}
Copy-Item -LiteralPath $header -Destination $dest
Write-Output "Rebuild AnyKyty, then launch run2.sh --psvi '$dll' reference 300"
