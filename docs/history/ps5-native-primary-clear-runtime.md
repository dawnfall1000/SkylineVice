# Pinned title primary acquire and clear recording

The normal title frame acquired a real Vulkan swapchain image and recorded its first primary color clear. The worker retained the acquisition, recording, and exact image access state while selecting the genuine camera in slot zero. Execution stopped at the original camera activation call, ELF 0x06F64D78. Camera activation, frame-end submission, and presentation remain gated. [Full pinned replay](../../target/ps5-native-primary-clear-final.log) · [Independent replay](../../target/ps5-native-primary-camera-coordinator.log)

A focused replay of the same final build recorded the original app callback applying 3840×2160 with its secondary extent disabled, retaining title mode ordinals `[0, 0]`, and confirming SDR on the active Vulkan surface. The original callback returned with aspect-ratio bits `0x3FE38E39` and two title targets before the same worker reached the camera activation guard. [App-to-frame replay](../../target/ps5-app-settings-current-frame-coordinator.log)

## Live frame and output

- The stock frame helper returned AL=1 through its original cookie and worker test. The primary bridge used that worker's live native context, actual recording epoch 0 and logical output slot 0 of 2. The SDL video thread kept the original window and event pump. Its app callback had associated the same Vulkan output generation with the worker.
- The driver returned native image index 0 from generation 1. The color attachment view and storage companion belong to the same swapchain image. Only the color view was used. The recorded barrier moves the fresh image from UNDEFINED to COLOR_ATTACHMENT_OPTIMAL. The retained first access is COLOR_ATTACHMENT_OUTPUT with COLOR_ATTACHMENT_WRITE, covering the eventual acquire dependency and tracking the alias at image scope.
- The title's primary view owns the original four positive-zero channel bits. The verified fresh primary resource selects ordinary prepare with one color view in slot 0, no depth/stencil, and no deferred or companion work before its first access. The original clear recipe and mask-1 native table establish full RGBA. The color bind's mip extent supplies viewport and area (0,0,3840,2160), inside the native begin scissor (0,0,16383,16383). The real view has mip 0 and layer 0 with counts 1/1 and sample count 1. [Retail producer and layout proof](ps5-first-primary-clear-provenance.md)
- The stock mask provenance comes from the title's register-default lookup near ELF 0x08518D6B (key 0xD0771662), copied at 0x0851B03D/0x08518DA1. The pinned register tables give the pair 0x030E/0x030F as all ones. The one-sample record uses the stock default, with no preceding native sample override. Sample 0 is enabled at all four pixel positions in the repeating quad. The attachment loadOp CLEAR and storeOp STORE lower the resulting whole-view uniform write. [Pinned register data](../../external/AnyPS5/core/libs/prx/libSceAgc/Command/include/RegisterDefaultsData.hpp#L593) · [Original state selection](ps5-default-clear-pipelines.md)
- After recording, the worker confirmed all relevant weak hooks were cold and both TLS selector bytes and old active camera were zero. It matched the selected original slot 0 object to its native owner, set up the real camera pointer 0x10042730E0 and mode 1, and stopped before the activation call. The actual frame still retained the image, attachment view, exact range, layout and access. The camera byte +0x716 was 1 and its actual viewport was 3840×2160 with depth interval [0,1]. [Camera and frame-end contract](ps5-primary-to-submit-continuation.md)

The next unresolved operation is matching active-camera publication at 0x06F64D78 → 0x00136AE0. It needs the native camera/projection and prior-binding retirement effects, then temporary camera selection and restoration, the context-mode transition, and the real retirement/timing work before the owner can reach 0x06F65253. Running the guest null-renderer case would drop those effects. A frame-end call remains necessary before a real acquire wait, submit, present, or a RenderDoc capture of the title clear can be claimed. The isolated maintenance1 witness remains component evidence. This build uses the base WSI owner with its existing reacquire-based presentation rules.

## PE and IDA handoff

The final stage uses AnyPS5 184c5100c16702818cf09639a47ff1b17024943a. The staged PE SHA-256 is 58f82801fee35148bd18c4019d33dcb3a0c4bcad5d3a8fae3fb426a86e17a275. The staged DLL SHA-256 is 27d4c8d3e352261604774625b1a1bd618659520a2edc542be77680d30e78f93f. ELF VAs add 0x10000 for PE RVAs. [Pinned byte and trace audit](../../target/ps5-verify-native-primary-clear.py)

| Original ELF boundary | Final handling |
|---|---|
| 0x06F64C55 | Original AL test and failure branch retained. |
| 0x06F64C5D..0x06F64CFC | Guarded whole producer replaces the guest lookup and bind/prepare sequence. It checks the real frame, generation, viewport/range and coverage, then acquires and records on the existing queue's command buffer. The embedded original TLS read at 0x06F64C95 is the only ELF-to-stock-PE difference. |
| 0x06F64CFC..0x06F64D78 | Guarded camera selection translates the original host TLS location and reads the real camera table with native identity checking. The three TLS relinks at 0x06F64D0B/D2A/D4A are the only ELF-to-stock-PE differences in this window. |
| 0x06F64D78 | Deliberate UD2 at PE RVA 0x06F74D78 replaces stock e8631d1df9. Original activation needs matching-renderer projection and retirement. |
| 0x06F65253, 0x01A1D866, 0x08521F70 | Later frame-end caller, earliest raw context gate after the CPU interval prefix, and present producer respectively. This replay never entered them. |

## Failure receipts

| Focused probe | Observed result |
|---|---|
| Secondary enable changed after helper AL=1 | Refused before acquisition and stopped at generated int 41h, PE RVA 0x06F74C6E. [Trace](../../target/ps5-primary-clear-bad-secondary.log) |
| Configured width changed after helper AL=1 | Refused the mismatched frame before acquisition at the same trap. [Trace](../../target/ps5-primary-clear-bad-extent.log) |
| Camera slot cleared after a valid clear was recorded | Refused the disagreement before activation at PE RVA 0x06F74D28. The real acquired lease was abandoned, the unsubmitted recording aborted, and the acquisition fence retired. [Trace](../../target/ps5-primary-clear-bad-camera.log) |

On the positive guard the recording and lease remain active. On lease failure the scope closes the generation, and unproven retirement keeps native synchronization and swapchain resources alive. The shared SDL owner retains its original event pump and the worker only shares the native output handle. No implicit Vulkan layer setting is changed by the title.

## Reproduce

~~~powershell
$stage = (Resolve-Path target/ps5-boot-native-primary-clear-final).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$normal = (Resolve-Path tools/boot/ps5-native.cdb).Path
$focused = (Resolve-Path target/ps5-primary-camera-focused.cdb).Path
$negative = Get-ChildItem target/ps5-primary-clear-bad-*.cdb
Push-Location $stage
& $cdb -cf $normal .\retail.exe *> ../ps5-native-primary-clear-final.log
& $cdb -cf $focused .\retail.exe *> ../ps5-native-primary-camera-final-focused.log
foreach ($probe in $negative) {
    & $cdb -cf $probe.FullName .\retail.exe *> "../$($probe.BaseName).log"
}
Pop-Location
py -3.12 target/ps5-verify-native-primary-clear.py
$manifest = 'crates/skylinevice-arena-host/Cargo.toml'
$env:VK_LOADER_LAYERS_DISABLE = '~implicit~'
cargo test --locked --release --manifest-path $manifest --target-dir target/arena-host -- --test-threads=1
cargo clippy --locked --release --all-targets --manifest-path $manifest --target-dir target/arena-host -- -D warnings
~~~

All 35 release tests, strict Clippy and the PE/runtime audit passed. The first unfiltered test run stalled in the RivaTuner implicit Vulkan layer. The serial rerun above disabled implicit layers only for the test process and completed the WSI acquire/submit/present/abandon test. [Diagnostic stack](../../target/ps5-primary-wsi-test-hang.log)

