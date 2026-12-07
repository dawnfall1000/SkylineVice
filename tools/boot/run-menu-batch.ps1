param(
    [Parameter(Mandatory)][string]$Batch,
    [switch]$Survey,
    [string]$PrebuiltPe,
    [string]$PrebuiltDll,
    [switch]$RegularUi,
    [string]$KernelProvider,
    [string]$LibcProvider,
    [string]$LibsDir,
    [string]$LibsOverrideDir,
    [switch]$AlternateStreaming,
    [switch]$ObserveTxdDescriptors,
    [switch]$ObserveMapStream,
    [switch]$TraceTxdPublication,
    [string[]]$StartupSite = @(),
    [string[]]$ExtraCdb = @(),
    [switch]$TraceAudio,
    [switch]$TraceStartupJoin,
    [switch]$TraceDistinctMovie,
    [switch]$TraceQrStartup,
    [switch]$TraceRegularScheduler,
    [ValidateRange(0,2147483647)][int]$MinRunSeconds = 0,
    [ValidateRange(0,2147483647)][int]$MaxRunSeconds = 0
)
$ErrorActionPreference='Stop'
if (($MinRunSeconds -or $MaxRunSeconds) -and -not $Survey) { throw 'Run limits require -Survey' }
if ($MaxRunSeconds -and $MaxRunSeconds -lt $MinRunSeconds) {
    throw 'MaxRunSeconds must be zero (unlimited) or at least MinRunSeconds'
}
$bootTools = $PSScriptRoot
$attachScript = (Resolve-Path -LiteralPath (Join-Path $bootTools '../../tools/title-startup/installers/abi/attach_ps5_arena.py')).Path
$stage = Join-Path (Get-Location) "target/ps5-boot-native-menu-$Batch"
$base = (Resolve-Path -LiteralPath target/ps5-boot-native-startup-regular-companion).Path
$dllSource = if ($PrebuiltDll) { $PrebuiltDll } else { 'target/arena-host/release/skylinevice_arena.dll' }
$inputs = @((Join-Path $base 'app0'), (Join-Path $base 'libs'), (Join-Path $base 'ps5-boundary-guards.cdb'), $dllSource)
$inputs += @('ps5-menu.cdb', 'ps5-survey-run.ps1', 'ps5-survey.cdb', 'ps5-survey.js' | ForEach-Object { Join-Path $bootTools $_ })
if ($TraceStartupJoin) { $inputs += Join-Path $bootTools 'ps5-startup-stall.js' }
if ($RegularUi) {
    $inputs += Join-Path $bootTools 'ps5-retail-ui-bank-publication.cdb'
    $inputs += Join-Path $bootTools 'ps5-retail-ui-content-identity.cdb'
}
if ($TraceStartupJoin) { $inputs += Join-Path $bootTools 'ps5-ordered-ui-movie-witness.cdb' }
if ($TraceDistinctMovie) { $inputs += Join-Path $bootTools 'ps5-ordered-distinct-movie.js' }
$inputs += @($KernelProvider, $LibcProvider, $LibsDir, $LibsOverrideDir) | Where-Object { $_ }
if ($LibsDir -and ($KernelProvider -or $LibcProvider)) { throw '-LibsDir already carries libkernel/libc' }
foreach ($path in $inputs) { $null = Resolve-Path -LiteralPath $path }
$titleSource = if ($PrebuiltPe) { $PrebuiltPe } else { 'target/ps5-boot-current/retail.exe' }
$null = Get-Item -LiteralPath $titleSource
New-Item -ItemType Directory $stage | Out-Null
New-Item -ItemType Junction -Path (Join-Path $stage 'app0') -Target (Join-Path $base 'app0') | Out-Null
if ($LibsOverrideDir) {
    # Private witness provider-stage override (r55-n4). The stage libs becomes a real directory of NTFS hard links to the
    # effective libs (no bytes copied, stock never opened for write), with only the override files swapped in.
    if ($KernelProvider -or $LibcProvider) { throw '-LibsOverrideDir replaces -KernelProvider/-LibcProvider' }
    $effLibs = if ($LibsDir) { (Resolve-Path -LiteralPath $LibsDir).Path } else { (Resolve-Path -LiteralPath (Join-Path $base 'libs')).Path }
    $ovDir = (Resolve-Path -LiteralPath $LibsOverrideDir).Path
    $stockRoots = @($effLibs, (Join-Path $base 'libs')) | ForEach-Object { (Resolve-Path -LiteralPath $_).Path.TrimEnd('\') + '\' }
    $ovNorm = $ovDir.TrimEnd('\') + '\'
    foreach ($root in $stockRoots) {
        if ($ovNorm.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) -or $root.StartsWith($ovNorm, [StringComparison]::OrdinalIgnoreCase)) {
            throw "-LibsOverrideDir must be a private directory outside the stock libs ($root)"
        }
    }
    $ovFiles = @(Get-ChildItem -LiteralPath $ovDir -Force)
    if (!$ovFiles.Count) { throw "-LibsOverrideDir is empty: $ovDir" }
    foreach ($f in $ovFiles) {
        if ($f.PSIsContainer -or $f.LinkType) { throw "override entry must be a plain file: $($f.Name)" }
        if ($f.Name -match 'AudioOut|Ajm') { throw "override must not replace the patched AudioOut/AJM provider: $($f.Name)" }
    }
    if ((Get-Item -LiteralPath $effLibs).PSDrive.Name -ne (Get-Item -LiteralPath $stage).PSDrive.Name) { throw 'hard-link staging needs the stage and libs on one volume (refusing to copy the whole libs)' }
    $stageLibs = Join-Path $stage 'libs'
    New-Item -ItemType Directory $stageLibs | Out-Null
    $ovNames = @{}; foreach ($f in $ovFiles) { $ovNames[$f.Name.ToLowerInvariant()] = $f }
    foreach ($f in Get-ChildItem -LiteralPath $effLibs -Force) {
        if ($f.PSIsContainer) { throw "libs subdirectory not handled by the override stage: $($f.Name)" }
        if ($ovNames.ContainsKey($f.Name.ToLowerInvariant())) { continue }
        New-Item -ItemType HardLink -Path (Join-Path $stageLibs $f.Name) -Target $f.FullName | Out-Null
    }
    foreach ($f in $ovFiles) { Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $stageLibs $f.Name) }
    # Prelaunch readback of the staged bytes: override aliases must equal their source, everything else must equal the stock file.
    $readback = New-Object System.Collections.Generic.List[string]
    $readback.Add("name`tkind`tstaged_sha256`tsource_sha256`tstock_sha256`tsource")
    foreach ($f in $ovFiles) {
        $staged = (Get-FileHash -LiteralPath (Join-Path $stageLibs $f.Name) -Algorithm SHA256).Hash
        $src = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash
        $stockPath = Join-Path $effLibs $f.Name
        $stockHash = if (Test-Path -LiteralPath $stockPath) { (Get-FileHash -LiteralPath $stockPath -Algorithm SHA256).Hash } else { '-' }
        if ($staged -ne $src) { throw "override readback mismatch: $($f.Name)" }
        $readback.Add("$($f.Name)`toverride`t$staged`t$src`t$stockHash`t$($f.FullName)")
    }
    foreach ($f in Get-ChildItem -LiteralPath $effLibs -File | Where-Object { $_.Name -match 'AudioOut|Ajm|^libkernel\.prx$|^libc\.prx$' }) {
        $staged = (Get-FileHash -LiteralPath (Join-Path $stageLibs $f.Name) -Algorithm SHA256).Hash
        $stockHash = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash
        if ($staged -ne $stockHash) { throw "patched provider changed by the override stage: $($f.Name)" }
        $readback.Add("$($f.Name)`tpreserved`t$staged`t-`t$stockHash`t$($f.FullName)")
    }
    $readback | Set-Content -LiteralPath (Join-Path $stage 'libs-override-readback.tsv') -Encoding ascii
    Write-Host "LIBS_OVERRIDE stage=$stageLibs (hard links of $effLibs; $($ovFiles.Count) override file(s)); cwd(title)=$stage"
    $readback | ForEach-Object { Write-Host "LIBS_OVERRIDE_READBACK $_" }
} elseif ($LibsDir) {
    New-Item -ItemType Junction -Path (Join-Path $stage 'libs') -Target (Resolve-Path -LiteralPath $LibsDir).Path | Out-Null
} elseif ($KernelProvider -or $LibcProvider) {
    Copy-Item (Join-Path $base 'libs') (Join-Path $stage 'libs') -Recurse
    if ($KernelProvider) {
        Copy-Item -LiteralPath $KernelProvider -Destination (Join-Path $stage 'libs/libkernel.prx')
    }
    if ($LibcProvider) {
        Copy-Item -LiteralPath $LibcProvider -Destination (Join-Path $stage 'libs/libc.prx')
    }
} else {
    New-Item -ItemType Junction -Path (Join-Path $stage 'libs') -Target (Join-Path $base 'libs') | Out-Null
}
Copy-Item (Join-Path $base 'ps5-boundary-guards.cdb') $stage
Copy-Item -LiteralPath $dllSource -Destination (Join-Path $stage 'skylinevice_arena.dll')
$profile = Get-Content -LiteralPath (Join-Path $bootTools 'ps5-menu.cdb') -Raw
# The arena attacher owns this range operand and checks its stock bounds.
$profile = $profile.Replace('bp retail+0x64e3487 ".echo UNEXPECTED_LEGACY_RANGE_LAYOUT;k;q"', '')
# Keep the first scheduler witness after callback application. Clear the
# breakpoint itself so subsequent frames do not enter CDB.
$schedulerOnce = if ($TraceRegularScheduler) { '' } else { 'bc 4092;' }
$scheduler = 'bp4092 retail+0x319c8e6 ".if (@$t14 = 1) {' + $schedulerOnce +
    '.echo ENGINE_REGULAR_SCHEDULER_INPUT;db retail+0xafb9500 L1;dq retail+0xaf9d9f8 L1;dd retail+0xaf19c50 L1;dq retail+0xafa2ad8 L1;.if (poi(retail+0xaf9d9f8) != 0) {dd poi(retail+0xaf9d9f8)+5c L1}};gc"'
$scoped = if ($TraceRegularScheduler) { $scheduler } else { '' }
$initialStage = 'bp4086 retail+0x1858c99 ".if (@$tid = @$t11) {.if ($vvalid(@rdi+12,2)) {.if (wo(@rdi+12) = 3) {bc 4086;.echo ENGINE_INITIAL_STAGE3;~.;dw @rdi+12 L1;db retail+0xafbd5f4 L2;dd retail+0xdcfc710 L1;dd retail+0xc0530b0 L1;dq retail+0xdcfcde8 L1;.if (poi(retail+0xdcfcde8) != 0) {db poi(retail+0xdcfcde8)+1b3 L1}}}};gc"'
if ($RegularUi) {
    $scoped = @(
'bp /1 retail+0x114c4f3 ".echo ENGINE_REGULAR_CALLBACK_GATE;~.;dd retail+0xafbd5f0 L1;db retail+0xafbd5dd L1;db retail+0xafbd600 L1;dd retail+0xafbedf0 L1;db retail+0xafbee19 L1;gc"',
'bp /1 retail+0x114c8cd ".echo ENGINE_REGULAR_CALLBACK_READY_TEST;~.;db retail+0xafbd600 L1;gc"',
'bp /1 retail+0x114c923 ".echo ENGINE_REGULAR_FRAME_ADMISSION;~.;dd retail+0xe7cb960 L4;db retail+0xe7cbb13 L1;db retail+0xe7cbaac L1;dq retail+0xe6c70a8 L1;dd retail+0xe7cbbbc L3;k 6;gc"',
'bp /1 retail+0x114c930 ".echo ENGINE_REGULAR_FRAME_BEGIN_RETURN;r al;db retail+0xc63b9ee L1;db retail+0xc5afde0 L1;gc"',
$scheduler,
'bp /1 retail+0x114cb13 ".echo ENGINE_REGULAR_TARGET_SELECTION;~.;r rbx;r r14;r r15;db retail+0xbf2a5b8 L1;db retail+0xe7cbbb4 L1;dq retail+0xe7cbb58 L1;dq retail+0xafbedf8 L4;gc"',
$initialStage,
'bp /1 retail+0x8be29b7 ".echo ENGINE_SCHEDULER_HANDOFF;~.;r r12;r rdi;dq retail+0xe6c70a0 L2;gc"',
'bp /1 retail+0x8be29c3 ".echo ENGINE_SCHEDULER_HANDOFF_COMPLETED;~.;dq retail+0xe6c6f88 L1;gc"'
    ) -join [Environment]::NewLine
    $ui = @(
        'r @$t13=0',
        'r @$t10=0',
        ('$$><' + ((Join-Path $bootTools 'ps5-retail-ui-bank-publication.cdb').Replace('\', '/'))),
        'bp /1 retail+0x114cf44 ".echo ENGINE_REGULAR_UI_PREPASS_ENTRY;~.;dq @rbp-a0 L1;r r14;r r15;gc"',
        'bp retail+0x114d118 "r @$t13=@$tid;.if (@$t10 = 0) {r @$t10=1;.echo ENGINE_REGULAR_UI_CALL;~.;dd retail+0xbf12f8c L1;db retail+0xafb9500 L1;db retail+0xafa2ad8 L8;dd retail+0xafba0d8 L4;dq retail+0xe6c7038 L3;dd @rbp-70 L8};gc"',
        'bp retail+0x114d11d "r @$t13=0;.if (@$t10 = 1) {r @$t10=2;.echo ENGINE_REGULAR_UI_RETURN;~.};gc"',
        'bp /1 retail+0x114d1f3 ".echo ENGINE_REGULAR_TERMINAL_ROUTE;~.;r r13;dq @rbp-a0 L1;gc"',
        'bp4089 retail+0x114d1ee ".if (poi(retail+0xe3e03e0) != 0) {bc 4089;.echo ENGINE_CAMERA_CALLBACK_ACTIVATION;~.;dq retail+0xe3e03e0 L1;r rdi;r @$t1=poi(poi(@$teb+58)+8*dwo(retail+0xf621028))+1340;dq @$t1-28 L2;dq @$t1-3f0 L1;db @$t1-3f8 L1;db @$t1-144 L1;db @$t1-10c1 L1;dd @$t1-1190 L2;dd @$t1-1170 L1;dd @$t1-1150 L1;dd retail+0xc046a00 L1;db retail+0xc046140 L120};gc"',
        'bp4090 retail+0x114d213 ".if (poi(retail+0xe3e03e0) != 0) {bc 4090;.echo ENGINE_CAMERA_CALLBACK_AFTER_ACTIVATION;~.;r @$t1=poi(poi(@$teb+58)+8*dwo(retail+0xf621028))+1340;dq @$t1-28 L2;dq @$t1-3f0 L1;db @$t1-3f8 L1;db @$t1-144 L1;db @$t1-10c1 L1;dd @$t1-1190 L2;dd @$t1-1170 L1;dd @$t1-1150 L1;dd retail+0xc046a00 L1;db retail+0xc046140 L120};gc"',
        'bp /1 retail+0x114d213 ".echo ENGINE_REGULAR_COMPOSITION_INPUT;r rdi;r rsi;dd retail+0xe7cb964 L2;r @$t1=poi(poi(@$teb+58)+8*dwo(retail+0xf621028))+1340;r @$t2=poi(@$t1-20);.if ($vvalid(@$t2,730)) {r @$t2;db @$t2+714 L4;dd @$t2+718 L6;dd @$t2+240 L10;dd @$t2+280 L20};gc"',
        'bp /1 retail+0x114d221 ".echo ENGINE_REGULAR_FINISH_WRAPPER;~.;gc"',
        'bp /1 retail+0x1a2e599 ".echo ENGINE_REGULAR_FINISH_TIMING_OWNER;~.;r rdi;dd retail+0xe7cbbc0 L2;gc"',
        'bp /1 retail+0x2d701f7 ".echo ENGINE_MODE2_IM_JOB_ENTRY;~.;dps @rbp L2;gc"',
        'bp /1 retail+0x2d7034a ".echo ENGINE_MODE2_IM_CPU_CONTINUATION;~.;gc"',
        'bp4088 retail+0x08aec8c5 ".if ((@$tid = @$t11) and (@$t14 = 1)) {bc 4088;.echo ENGINE_INITIAL_JOB_WAIT;dps @rbp L2;r r15;r rbx;r r14;db retail+0xe402031 L1;.if ($vvalid(@r15+68,20)) {dq @r15+68 L4};.if ($vvalid(@r14,b8)) {dq @r14+48 L1;dq @r14+b0 L1;dd @r14+3c L1}};gc"',
        'bp4087 retail+0x08aec8ca ".if ((@$tid = @$t11) and (@$t14 = 1)) {bc 4087;.echo ENGINE_INITIAL_JOB_WAIT_RETURN;dps @rbp L2;.if ($vvalid(@r14,b8)) {dq @r14+b0 L1}};gc"',
        'bp /1 retail+0x0655d2a0 ".echo ENGINE_FULL_FXDB_LOAD_CALL;~.;r edx;gc"',
        'bp /1 retail+0x0655d2d6 ".echo ENGINE_FULL_FXDB_READY;~.;db retail+0xe402030 L2;gc"',
        'bp /1 retail+0x0655d88f ".echo ENGINE_STARTUP_ARCHIVE_RETIRE;~.;dd retail+0xe3cd440 L1;dq retail+0xe3cd420 L3;db retail+0xe3cd438 L1;gc"',
        'bp /1 retail+0x0655d916 ".echo ENGINE_STARTUP_ARCHIVE_RETIRE_RETURN;~.;gc"',
        'bp /1 retail+0x0655d91b ".echo ENGINE_FULL_ROTATING_BUFFER_RETURN;~.;dq retail+0xbf14df0 L1;gc"',
        'bp /1 retail+0x0655e6f2 ".echo ENGINE_FULL_PRESET_FIRST_ROW;~.;da @rbp-180 L40;db @rbp-200 L1;gc"',
        'bp /1 retail+0x0655daf3 ".echo ENGINE_FULL_PRESET_STREAM_RETURN;~.;dd retail+0xe405130 L2;gc"',
        'bp /1 retail+0x0655db44 ".echo ENGINE_FULL_IM_VIEW_ENTRY;~.;dq retail+0xe7cb878 L1;dw retail+0xe393a4e L1;dw retail+0xe7893f0 L1;db retail+0xe7791c6 L1;gc"',
        'bp /1 retail+0x0655db69 ".echo ENGINE_FULL_CAMERA_CALLBACK_PUBLISHED;~.;dq retail+0xe3e03e0 L1;gc"',
        'bp /1 retail+0x0655dba1 ".echo ENGINE_STANDARD_RDP_ENTRY;~.;gc"',
        'bp /1 retail+0x0655e577 ".echo ENGINE_FULL_MESHLET_RETURN;~.;gc"',
        'bp /1 retail+0x0655e583 ".echo ENGINE_FULL_VISIBILITY_RETURN;~.;gc"',
        'bp /1 retail+0x02beac15 ".echo ENGINE_REGULAR_CONTEXT_CONSTANTS;~.;r rsi;dw retail+0xbf1d702 L1;gc"',
        'bp /1 retail+0x0655e57c ".echo ENGINE_FULL_FXDB_JOB_EPILOGUE;~.;db retail+0xe402030 L2;gc"',
        'bp /1 retail+0x084132e0 ".echo ENGINE_STARTUP_HEADER_SCOPE;r esi;r edx;gc"',
        'bp /1 retail+0x0841345a ".echo ENGINE_STARTUP_HEADER_READ;r rsi;r rdx;.if ($vvalid(@rdi,18)) {dq @rdi L3};gc"',
        'bp /1 retail+0x084136de ".echo ENGINE_STARTUP_HEADERS_RETURN;~.;gc"',
        'bp4079 retail+0x0404c9f1 ".printf \"ENGINE_STARTUP_PAYLOAD_SCOPE credits=%x estimate=%x flush=%x wait=%x rows=%x caller=%p\n\",@esi,@edx,@ecx,@r8d,@r14d,poi(@rbp+8);gc"',
        'bp /1 retail+0x008f066a ".echo ENGINE_STARTUP_PAYLOAD_FIRST_READ;r rsi;r rdx;r rcx;r r8;.if ($vvalid(@rdi,18)) {dq @rdi L3};gc"',
        'bp /1 retail+0x0404d494 ".echo ENGINE_STARTUP_PAYLOAD_BATCH_CONSUMER;~.;gc"',
        'bp /1 retail+0x064c0fb3 ".echo ENGINE_STARTUP_ACES_REGISTRATION;~.;db retail+0xe402031 L1;gc"',
        'bp retail+0x89f0b6f ".echo ENGINE_BINK_DECODED_FRAME;~.;r r13;db @rbp-d0 La0;dd @r13+58 L6;db @r13+200 L2;.if ((dwo(@r13+6c) < dwo(@r13+58)) and (dwo(@r13+6c) <= 2)) {db @r13+70+50*dwo(@r13+6c) L50};.if ($vvalid(poi(@r13+50),98)) {db poi(@r13+50) L98};gc"',
        'bp retail+0x31c6dfb ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_ONCE_ELECTED;k 6;~0 k 8;q};gc"',
        'bp retail+0x648f486 ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_AUXILIARY_ACTIVE;r r13;dd retail+0xa929be4 L1;k 6;~0 k 8;q};gc"',
        'bp retail+0x18f5003 ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_RENDERER_B8;k 6;~0 k 8;q};gc"',
        'bp retail+0x5261f70 ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_FADE;k 6;~0 k 8;q};gc"',
        'bp retail+0x114eb89 ".if (poi(@rbp+8) = retail+0x114d122) {.echo ENGINE_REGULAR_UI_FADE_CONTINUATION;k 6;~0 k 8;q};gc"',
        'bp retail+0x31c6e75 ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_MOVIE_POLL;r rdi;dq retail+0xafa2a60 L1};gc"',
        'bp retail+0x18f4a61 ".if (@$tid = @$t13) {.echo ENGINE_REGULAR_UI_MOVIE_SUBMIT;r rdi;r rsi;r rcx;k 6;~0 k 8;q};gc"'
    )
    foreach ($rva in '0x31c6c41','0x31c6d0b','0x31c6d85','0x18f4698','0x18f4737') {
        $ui += ('bp retail+{0} ".if (@$tid = @$t13) {{.echo ENGINE_REGULAR_UI_ORDERED_DISPATCH;r rdi;dps @rcx+30 L1;k 6;~0 k 8;q}};gc"' -f $rva)
    }
    $scoped += [Environment]::NewLine + ($ui -join [Environment]::NewLine)
    $profile = $profile.Replace('.echo REACHED_PS5_ENTRY;', '.echo REACHED_PS5_ENTRY;r @$t11=@$tid;')
}
$failureSnapshot = '~0 k 8;'
if ($TraceStartupJoin) {
    $failureSnapshot += '.if (@rip = retail+0x0319c904) {' +
        '.echo ENGINE_REGULAR_SCHEDULER_AT_STOP;' +
        'db retail+0x0af18870 L1;db retail+0x0afb9500 L1;' +
        'dd retail+0x0af19c50 L1;db retail+0x0afa2ad8 L8;' +
        'dq retail+0x0af9d9f8 L1;' +
        '.if ($vvalid(poi(retail+0x0af9d9f8)+0x5c,4)) {dd poi(retail+0x0af9d9f8)+0x5c L1}};'
    $failureSnapshot += '.if (@rip = retail+0x0114c964) {' +
        '.echo ENGINE_REGULAR_SCENE_AT_STOP;dq retail+0x0bf81bd0 L1;' +
        '.if ($vvalid(@rdi+0x30,0xc0)) {dd @rdi+0x30 L30};' +
        'r @$t0=poi(poi(@$teb+0x58)+8*dwo(retail+0x0f621028))+0x1340;' +
        '.if ($vvalid(@$t0-0x28,8)) {dq @$t0-0x28 L1;r @$t1=poi(@$t0-0x28);' +
        '.if ($vvalid(@$t1+0x12180,0x29)) {db @$t1+0x12180 L29};' +
        '.if ($vvalid(@$t1+0x1e838,4)) {dd @$t1+0x1e838 L1}};' +
        'dd retail+0x0e405374 L2;dd retail+0x0e7cb964 L1};'
    $failureSnapshot += '.if (@rip = retail+0x00522c2a) {' +
        '.echo ENGINE_UI_VIEWPORT_AT_STOP;' +
        '.if ($vvalid(@rbx+0x258,8)) {dq @rbx+0x258 L1};' +
        '.if ($vvalid(@rsi+0xa0,0x2c)) {dd @rsi+0xa0 Lb};' +
        '.if ($vvalid(@r9,0x2c)) {dd @r9 Lb};' +
        '.if ($vvalid(@rsp+0x60,8)) {dq @rsp+0x60 L1}};'
    $failureSnapshot += '.echo ENGINE_TRANSIENT_MODE_AT_STOP;db retail+0x0e394158 L1;' +
        'dd retail+0x0e3e1f28 L1;dq retail+0x0e3e1f00 L1;' +
        '.if ($vvalid(poi(retail+0x0e3e1f00)+0x40,8)) {dq poi(retail+0x0e3e1f00)+0x40 L1};' +
        'db retail+0x0e7cbbac L9;dq retail+0x0e7cbb58 L1;' +
        'dq retail+0x0bf2a428 L1;dq retail+0x0bf2a5b0 L4;'
    $failureSnapshot += '.if ((@$t17 != 0) and $vvalid(@$t17+0xb0,4)) {' +
        '.echo ENGINE_STARTUP_CLAIMS_AT_STOP;dd @$t17+0xb0 L1;' +
        ('.scriptload ' + ((Join-Path $bootTools 'ps5-startup-stall.js').Replace('\', '/')) + ';') +
        'dx @$startupStallSnapshot(@$t17)};'
    $failureSnapshot += '.if (dwo(retail+0x0e3e1f28) = 1) {' +
        '.echo ENGINE_TRANSIENT_LIST_HEADS;' +
        '.for (r @$t0=0; @$t0<4; r @$t0=@$t0+1) {' +
        'r @$t1=poi(retail+0x0e3e1f00+8*@$t0);' +
        '.if ($vvalid(@$t1+0x28,0x10)) {dq @$t1+0x28 L2;' +
        'r @$t2=poi(@$t1+0x30);.if ((@$t2 != @$t1+0x28) and $vvalid(@$t2+0x10,8)) {dq @$t2+0x10 L1}}};' +
        'r @$t0=poi(retail+0x0e3e1f00);.if ($vvalid(@$t0+0x28,0x20)) {' +
        'r @$t1=poi(@$t0+0x30);.if (poi(@$t0+0x40) <= 0x25) {' +
        '.echo ENGINE_TRANSIENT_PRIMARY_NODES;' +
        '.for (r @$t2=0; (@$t2<poi(@$t0+0x40)) and (@$t1!=@$t0+0x28); r @$t2=@$t2+1) {' +
        '.if ($vvalid(@$t1+8,0x20) = 0) {.break};r @$t3=poi(@$t1+0x10);' +
        'dq @$t1+0x10 L1;dd @$t1+0x20 L2;' +
        '.if ($vvalid(@$t3+0x10,4)) {dw @$t3+0x10 L2};r @$t1=poi(@$t1+8)}}}};'
}
$failure = 'dps poi(poi(@rbp)) L2;.if (@rip = retail+0x14da5db) {.echo ENGINE_CHILD_BUFFER_CALLERS;dps poi(poi(poi(@rbp))) L2;dps poi(poi(poi(poi(@rbp)))) L2;dd @rbx L12;dq retail+0xe3cec80 L5} .else {da @rsp L30};k;' + $failureSnapshot + 'q}'
$profile = $profile.Replace('dps poi(poi(@rbp)) L2;k;q}', $failure)
if ($TraceStartupJoin) {
    $profile = $profile.Replace('.echo ILLEGAL_INSTRUCTION_STOP;r rip;k;q',
        ('.echo ILLEGAL_INSTRUCTION_STOP;~.;r;' +
        '.if ($vvalid(@rbp,0x10)) {dps @rbp L2;' +
        '.if ($vvalid(poi(@rbp),0x10)) {dps poi(@rbp) L2;' +
        '.if ($vvalid(poi(poi(@rbp)),0x10)) {dps poi(poi(@rbp)) L2}}};k;' + $failureSnapshot + 'q'))
}
if ($AlternateStreaming) {
    $streaming = @(
        'bp /1 retail+0x2bbd0d0 ".echo ENGINE_STARTUP_METADATA_REQUEST;r esi;gc"',
        'bp4072 retail+0x8aebdf3 ".if ((dwo(@r10) and 0xfffffff) = 0x529fc) {bc 4072;.echo ENGINE_STARTUP_METADATA_STATE4;db @r10 L1c};gc"',
        'bp4073 retail+0x8af1993 ".if (dwo(@rbx) = 0xa) {bc 4073;.echo ENGINE_STARTUP_SMALL_STAGING_RESULT;r rax;dq @rbx+20 L2};gc"',
        'bp4076 retail+0x8af1ba3 ".if (dwo(@rbx) = 0xa) {bc 4076;.echo ENGINE_STARTUP_SMALL_STAGING_PUBLISHED;dq @rbx+20 L2;gc};gc"',
        'bp /1 retail+0x8af49e3 ".echo ENGINE_STARTUP_ALTERNATE_BACKEND;~.;r rdi;dps @rax+310 L1;gc"',
        'bp4074 retail+0x8c12790 ".if (@esi = 0x028004ad) {bc 4074;.echo ENGINE_STARTUP_METADATA_LOAD;r rdi;r rsi;r rdx;.if ($vvalid(@rdx,18)) {dq @rdx L3};k 6};gc"',
        'bp4075 retail+0x11e3387 ".if ((dwo(@r13) and 0xfffffff) = 0x529fc) {bc 4075;.echo ENGINE_STARTUP_METADATA_COMPLETE;r rdi;r rsi;r rdx;dps @rax+30 L2};gc"',
        'bp4077 retail+0x8af5f98 ".if ((dwo(@r15) and 0xffffffe) = 0x529fc) {.echo ENGINE_STARTUP_METADATA_MOUNTED_TOKEN;dd @r15 L6};gc"',
        'bp4078 retail+0x8af5803 ".if (dwo(@r15) = 0x529fc) {bc 4078;.echo ENGINE_STARTUP_METADATA_STAGING_CONSUMER;r rdi;r rsi;r rdx;r rcx;dps @rax+d8 L1;dq @rdx L3};gc"',
        'bp4081 retail+0x8af61cf ".if ($vvalid(@r15,8)) {.if ((dwo(@r15) and 0xfffffff) = 0x529fd) {bc 4081;.echo ENGINE_STARTUP_METADATA_SUCCESSOR_READER;r rdi;r rsi;dps poi(@rdi)+2d8 L2}};gc"',
        'bp4082 retail+0x8af14e3 "r @$t7=poi(@rbp-248);.if (dwo(@$t7+64) = 1) {r @$t7=poi(poi(@$t7+68));.if (dwo(@$t7) = 0x3f) {bc 4082;.echo ENGINE_STARTUP_3F_SCOPE;r esi;dq @$t7 L6}};gc"',
        'bp4083 retail+0x8af14e8 "r @$t7=poi(@rbp-248);.if (dwo(@$t7+64) = 1) {r @$t7=poi(poi(@$t7+68));.if (dwo(@$t7) = 0x3f) {bc 4083;.echo ENGINE_STARTUP_3F_STOCK_SCOPE;r eax;db @r15+4 L1}};gc"',
        'bp4084 retail+0x84132e0 ".if (@esi > 0x10) {bc 4084;.echo ENGINE_STARTUP_LARGE_HEADER_SCOPE;r esi;r edx;r ecx;r r8d;dps @rbp L2};gc"',
        'bp4085 retail+0x8af5503 ".if (@rdi = retail+0xe7a23b0) {bc 4085;.echo ENGINE_STARTUP_TXD_STORE;r rdi;r rsi;r rdx;r r15;dq @r15 Lc;dq @rdx L3;k 6};gc"',
        'bp /1 retail+0x3827d07 ".echo ENGINE_STARTUP_ETPF_OPEN;r rdi;r rsi;r rdx;da @rsi L50;dps poi(@rdi)+30 L1;dps poi(@rdi)+68 L1;gc"',
        'bp /1 retail+0x21e18a7 ".echo ENGINE_STARTUP_ALL_STREAMING_DRAIN_RETURN;~.;gc"'
    )
    $scoped += [Environment]::NewLine + ($streaming -join [Environment]::NewLine)
}
if ($ObserveTxdDescriptors) {
    $texture = @(
        'bp /1 retail+0xad3a23 ".echo ENGINE_TXD_OPTIONAL_RENDERER_BOUNDARY;r rbx;r rsi;db @rbx L50;k 8;~0 k 8;q"',
        'bp /1 retail+0xad41e4 ".echo ENGINE_TXD_TEXTURE_DESCRIPTOR;r rdi;r rsi;db @rdi L60;dq @rsi L8;.if ($vvalid(poi(@rsi+10),40)) {db poi(@rsi+10) L40};k 8;~0 k 8;q"'
    )
    $scoped += [Environment]::NewLine + ($texture -join [Environment]::NewLine)
} elseif ($TraceTxdPublication -or $AlternateStreaming) {
    $texture = @(
        'bp /1 retail+0xad4295 ".echo ENGINE_TXD_VIEW_STORE;r rax;r rbx;dq @r12+18 L1;k 5;gc"',
        'bp4080 retail+0x8af5509 ".if ((dwo(@r15) and 0xfffffff) = 0x3a508) {bc 4080;.echo ENGINE_STARTUP_TXD_CALLBACK_RETURN;r r15;dd @r15 L3;dps @rbp L2};gc"'
    )
    $scoped += [Environment]::NewLine + ($texture -join [Environment]::NewLine)
}
if ($TraceStartupJoin) {
    if (-not $RegularUi) {
        $profile = $profile.Replace('.echo REACHED_PS5_ENTRY;', '.echo REACHED_PS5_ENTRY;r @$t11=@$tid;')
        $scoped += [Environment]::NewLine + 'bp4068 retail+0x08aec8ca ".if (@$tid = @$t11) {bc 4068;.echo ENGINE_INITIAL_JOB_WAIT_RETURN;r rax;dps @rbp L2;.if ($vvalid(@r14+b0,4)) {r @$t17=@r14;dd @r14+b0 L1}};gc"'
        $scoped += [Environment]::NewLine + $initialStage
    }
    $joins = @(
        'bp /1 retail+0x03e0117e ".echo ENGINE_WEATHERING_CALLBACK_TABLE_TAILS;dq retail+0x0bf9f700 L6;dq retail+0x0bf9f940 L6;gc"',
        'bp /1 retail+0x064e5b74 ".echo ENGINE_WEATHERING_RANGE_MODE;r edi;gc"',
        'bp /1 retail+0x063ff72d ".echo ENGINE_WEATHERING_RANGE_BUFFER;r edi;r esi;r edx;r rcx;r r8d;r r9d;dq @rsp L3;dps @rbp L2;gc"',
        'bp /1 retail+0x063ffc19 ".echo ENGINE_ROW180_ROTATING_BUFFER;r rdi;r esi;r edx;r ecx;r r8d;r r9;dq @rsp L3;.if ($vvalid(@rdi,20)) {dq @rdi L4};gc"',
        'bp /1 retail+0x0387ee38 ".echo ENGINE_MIRROR_OPTIONAL_CHILD;r esi;r edx;r ecx;r r8d;r r9d;r rbx;.if ($vvalid(@rdi,0x18)) {dq @rdi L3};gc"',
        'bp /1 retail+0x0114c969 ".echo ENGINE_REGULAR_SCENE_RETURN;r rbx;db @rbx+0x694 L1;db retail+0x0b9bb73c L1;dd retail+0x0b9bb738 L1;dq retail+0x0a923b60 L1;dq retail+0x0b9bb748 L1;db retail+0x0b9bded8 L1;dq retail+0x0bf7def0 L1;dq retail+0x0d70f3f0 L1;gc"',
        'bp /1 retail+0x00523709 ".echo ENGINE_ORDERED_UI_RING_RETURN;r rbx;dd @rbx+0x5c L1;gc"',
        ('$$><' + ((Join-Path $bootTools 'ps5-ordered-ui-movie-witness.cdb').Replace('\', '/'))),
        'bp4069 retail+0x044ad655 ".if (@$tid = @$t11) {bc 4069;.echo ENGINE_INITIAL_GROUP_CALLBACK_RETURN;.if ($vvalid(@rbx+48,4)) {dd @rbx+48 L1}};gc"',
        'bp4070 retail+0x044ad689 ".if (@$tid = @$t11) {bc 4070;.echo ENGINE_INITIAL_OUTER_JOIN;.if ($vvalid(@rbx+48,4)) {dd @rbx+48 L1};.if ((@$t17 != 0) and $vvalid(@$t17+b0,4)) {dd @$t17+b0 L1};r @$t17=0};gc"',
        'bp4067 retail+0x044ac70b ".if (@$tid = @$t11) {bc 4067;.echo ENGINE_INITIAL_OUTER_RETURN;dq retail+0xdcebca0 L1;.if ($vvalid(poi(retail+0xdcebca0)+b0,4)) {dd poi(retail+0xdcebca0)+b0 L1}};gc"'
    )
    $scoped += [Environment]::NewLine + ($joins -join [Environment]::NewLine)
}
if ($ObserveMapStream -or $TraceStartupJoin) {
    $mapContinue = if ($ObserveMapStream) { 'q' } else { 'gc' }
    $mapStream = @(
        'bp /1 retail+0x0364d1f0 ".echo ENGINE_MAP_STREAM_REQUEST;r rdi;r rsi;r rdx;dq @rdi L1;gc"',
        ('bp /1 retail+0x0364d1f5 ".echo ENGINE_MAP_STREAM_RETURN;dq retail+0x0af19ce8 L1;k 5;{0}"' -f $mapContinue)
    )
    $scoped += [Environment]::NewLine + ($mapStream -join [Environment]::NewLine)
}
if ($TraceDistinctMovie) {
    $scoped += [Environment]::NewLine + (
        @(('.scriptload ' + ((Join-Path $bootTools 'ps5-ordered-distinct-movie.js').Replace('\', '/'))),
          'dx @$armOrderedDistinctMovie()') -join [Environment]::NewLine)
}
if ($TraceQrStartup) {
    $qr = @(
        'bp /1 retail+0x0303399b ".echo ENGINE_QR_STREAM_REQUEST;r rdi;r rsi;r rdx;dq @rdi L1;gc"',
        'bp /1 retail+0x030339a0 ".echo ENGINE_QR_STREAM_RETURN;dq retail+0x0bf11040 L1;gc"',
        'bp /1 retail+0x03032b77 ".echo ENGINE_QR_INITIALIZER_RETURN;~.;gc"'
    )
    $scoped += [Environment]::NewLine + ($qr -join [Environment]::NewLine)
}
$StartupSite = @($StartupSite | ForEach-Object { $_ -split '[,\s]+' } | Where-Object { $_ })
foreach ($s0 in $StartupSite) { if ($s0 -notmatch '^0[xX][0-9A-Fa-f]{1,8}$') { throw "invalid StartupSite $s0" } }
$ExtraCdb = @($ExtraCdb | ForEach-Object { $_ -split '[,;]+' } | Where-Object { $_ })
foreach ($site in ($StartupSite | ForEach-Object { '0x{0:x}' -f [Convert]::ToUInt32($_.Substring(2), 16) } | Select-Object -Unique)) {
    $scoped += [Environment]::NewLine + ('bp /1 retail+{0} ".echo ENGINE_STARTUP_SITE {0};~.;r rax;r rdi;r rsi;u @rip L1;k 5;gc"' -f $site)
}
foreach ($extra in $ExtraCdb) {
    $scoped += [Environment]::NewLine + ('$$><' + ((Resolve-Path $extra).Path -replace '\\','/'))
}
$profile = $profile.Replace('r rip;k;q" ii', ('r rip;k;' + $failureSnapshot + 'q" ii'))
$profile = $profile.Replace('$$ The shared worker dispatch also handles other callbacks.', $scoped)
if ($Survey) {
    $surveyRunner = Join-Path $bootTools 'ps5-survey-run.ps1'
    Copy-Item -LiteralPath (Join-Path $bootTools 'ps5-survey.cdb'), (Join-Path $bootTools 'ps5-survey.js') -Destination $stage
    $profile = $profile.TrimEnd()
    if ($profile -cnotmatch '(?m)^g\z') { throw 'Menu profile does not end with a standalone g' }
    $profile = $profile.Substring(0, $profile.Length - 1) + '$$><ps5-survey.cdb' + [Environment]::NewLine + 'g'
}
if ($RegularUi) { Copy-Item -LiteralPath (Join-Path $bootTools 'ps5-retail-ui-content-identity.cdb') -Destination $stage }
$profile | Set-Content (Join-Path $stage 'ps5-menu.cdb') -Encoding ascii
[string[]]$attachOptions = @()
if ($ObserveTxdDescriptors) { $attachOptions += '--observe-txd-descriptors' }
if ($ObserveMapStream) { $attachOptions += '--observe-map-stream' }
if ($PrebuiltPe) {
    $sidecar = Join-Path (Split-Path -Parent $titleSource) 'skylinevice_arena.svsym'
    if (-not (Test-Path -LiteralPath $sidecar -PathType Leaf)) { throw "missing $sidecar; reattach the prebuilt PE with its symbol table" }
    Copy-Item -LiteralPath $titleSource -Destination (Join-Path $stage 'retail.exe')
    Copy-Item -LiteralPath $sidecar -Destination $stage
} else {
    py -3.12 $attachScript $titleSource (Join-Path $stage 'retail.exe') @attachOptions
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
$imports = llvm-readobj --coff-imports (Join-Path $stage 'retail.exe')
if ($LASTEXITCODE) { throw 'Could not read the staged title imports' }
$exports = llvm-readobj --coff-exports (Join-Path $stage 'skylinevice_arena.dll')
if ($LASTEXITCODE) { throw 'Could not read the staged arena exports' }
$arenaImports = ($imports | Select-String '\bSymbol: (skylinevice_\w+)').Matches | ForEach-Object { $_.Groups[1].Value }
$arenaExports = ($exports | Select-String '\bName: (skylinevice_\w+)').Matches | ForEach-Object { $_.Groups[1].Value }
$missingExports = @($arenaImports | Where-Object { $_ -cnotin $arenaExports } | Select-Object -Unique)
if ($missingExports.Count) { throw ('Staged arena DLL is missing ' + ($missingExports -join ', ')) }
$env:VK_LOADER_LAYERS_DISABLE = '~implicit~'
$env:SKYLINEVICE_SHOW_WINDOW = '1'
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$previousAudioTrace = $env:APS5_TRACE_AUDIOOUT2
Push-Location $stage
try {
    if ($TraceAudio) { $env:APS5_TRACE_AUDIOOUT2 = '1' }
    $next = if ($RegularUi -or $TraceRegularScheduler) { '0x8be137f' } else { '0x0' }
    $witness = if ($RegularUi) { '0x1' } else { '0x0' }
    if ($Survey) {
        & $surveyRunner -Cdb $cdb -Command ('$$>a<ps5-menu.cdb ' + $next + ' ' + $witness) `
            -LogPath "../ps5-menu-$Batch.log" -SummaryPath "../ps5-survey-$Batch.tsv" `
            -MinRunSeconds $MinRunSeconds -MaxRunSeconds $MaxRunSeconds
    } else {
        & $cdb -c ('$$>a<ps5-menu.cdb ' + $next + ' ' + $witness) .\retail.exe *> "../ps5-menu-$Batch.log"
    }
} finally {
    if ($TraceAudio) { $env:APS5_TRACE_AUDIOOUT2 = $previousAudioTrace }
    Pop-Location
}
