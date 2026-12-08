# Pinned first-frame recording and primary preparation input

Normal PS5 retail Windows startup reached the primary preparation guard at ELF 0x06F64C5D. It started a real Vulkan graphics command buffer, ran the stock scheduler timing and outer cookie, then returned AL=1 at ELF 0x06F64C55. The next instruction trapped before the worker could select a guest primary view. [Full pinned trace](../../target/ps5-native-frame-primary-input-final.log) · [Independent replay](../../target/ps5-native-frame-primary-input-coordinator.log)

## Live results

| Stage | Observed behavior |
|---|---|
| Frame entry | The original app +B8 returns. ELF 0x0318C899 calls the original inner helper, whose prologue retains the real outer timing owner 0x10041DDA50 and original stack cookie. The native cut authenticates both original return addresses and uses the existing Vulkan device, graphics queue and worker context. |
| Recording | Vulkan begins a primary graphics command buffer for the initial native epoch 0, recording bank 0 and generation 1. The logical primary slot is 0 of 2 from the retained output owner. The native timing indices after the initial rotation are 1, -6, -7, separate from both output slot and recording bank. Initial prior work is absent in the new command owner and native timer. Stock reciprocal writes match 3840×2160, and the native pending scissor is 16383×16383 from the original constant. |
| Timing and original inner result | The original TSC import supplies the timer's first frame tick after Vulkan begin. Mode, secondary and both once bytes are zero at the original branch sites. The original finishing call supplies the subsequent TSC value and stores it at timing owner +0x10. The inner cookie passes and the original AL branch sees 1. |
| Scheduler | The post-AL native cut verifies the active recording, cold weak marker hook and no marker request. The stock scheduler retains its status logic and epoch-pair helper. The enabled helper is rechecked immediately before entry. Once is warm, selected cleanup/list/request state is cold and the clock pointer resolves to the actual rebased cell. The original clock uses source row 0 and destination row 4, runs its TSC call, and stores EAX into the actual row at ELF 0x0C38CBD0. |
| CPU bindings | The native worker uses the unchanged index-zero title CPU ranges and five real semantic IDs, retaining the source ranges and dirty lanes in its active frame. Bits 8 and 12 are genuine mounted semantic misses. The original phase ORs and consumes yield mask 0x6F0 for selected index 0 and preserve 0x1FFF for the other fourteen. No placeholder legacy semantic or context pointer is published. [Independent title source dump](../../target/ps5-native-frame-context-input-coordinator.log) |
| Rotating roots | The actual worker TLS chooses the indirect serial route. It selects the verified rebased cell ELF 0x0E7C53BC through ELF 0x0E7C53C8, giving serial and slot zero. Three native associations use semantic IDs 0x0248, 0x0250 and 0x024C in stock order. The frame retains the root owner. The first and third have allocated but deferred payloads and no descriptor range available. The second has a real initialized 320-byte Vulkan buffer range. Bit 5 is a mounted miss. The resulting selected mask is 0xC0, with the other masks still 0x1FFF. |
| Return | Stock selectors observe compute count and late copy flag zero. The stock empty tail runs its count clear and marker/cookie check and returns the original AL=1. The worker takes its success branch and executes the deliberate UD2 at ELF 0x06F64C5D. |

## Guard points for IDA handoff

The stock retail PE is pinned to AnyPS5 184c5100c16702818cf09639a47ff1b17024943a. ELF and stock PE SHA-256 identities, original spans and final redirects are covered by the audit. ELF text VA plus 0x10000 gives PE RVA. [Executable byte and trace audit](../../target/ps5-verify-native-frame-primary-input.py)

| Original ELF boundary | Final handling |
|---|---|
| 0x0318C899, 0x0318C89E | Original call and original AL test retained. |
| 0x019886AF..0x01988713 | Complete begin/timer-prior cut. Validates caller returns ELF 0x0318C89E and 0x06F64C55, passes real owner RBX and the stock TSC import, then resumes mode arbitration on success. On refusal it uses the original inner cookie value and failure target, then unwinds with AL=0. |
| 0x0198873E, 0x01988874, 0x01988913, 0x019889BF, 0x019889D0 | Exact guards before legacy attachment/prior-event reads, weak hook or console recording. |
| 0x0318C8A6..0x0318CA72 | Marker-free entry validates live native owner and retains the original AL in its frame slot. Stock scheduler begins at 0x0318CA72. |
| 0x0318CAC0 | Scoped scheduler entry validates cleanup/list/request and both clock row indices before tail-jumping to the genuine helper. The true TSC call and original store at 0x02752105/165 remain executable. |
| 0x0318CAC5..0x0318D557 | The frame CPU constants bridge reads the genuine Windows relinked TLS region and uses current mounted semantic ownership. |
| 0x0318D557..0x0318D661 | The root bridge captures the real serial selector and retains first/third/second backing identities with their real initialization status. |
| 0x0318D693, 0x0318D6BB, 0x0318D8D9, 0x0318D908 | Hard guards for active compute, unresolved queue hook, marker completion and active late copy. |
| 0x0318D8E6, 0x06F64C55, 0x06F64C5D | Original outer cookie and AL test, then hard guard before the first primary access. |

The frame owns real recording and pending state. There is no title framebuffer clear, acquire, submit or present in this stage. Primary admission now requires the existing swapchain image acquired for this live frame, actual pending clear/range and full color/sample coverage, ordered companion access and the title frame-end/retirement path. The proven primary operation uses no deferred first/third root payload. The shader-dependent consumers and their first writes remain guarded. The isolated maintenance1 witness does not enable that feature on the title device. [Primary clear provenance](ps5-first-primary-clear-provenance.md) · [Output and frame-end path](ps5-first-primary-output.md)

## Targeted refusals

The final staged title was started normally for each probe before perturbing one input in CDB.

| Changed input | Verified result |
|---|---|
| Mode 0→1 at frame ingress | Vulkan begin refused. Inner and outer AL=0, stock outer cookie and original failure successor ELF 0x06F6525F. [Trace](../../target/ps5-frame-primary-input-bad-mode.log) |
| Marker magic enabled | Staged int 41h at RVA 0x0319C8BF before scheduler. [Trace](../../target/ps5-frame-primary-input-bad-marker.log) |
| Invalid destination row 5 | Staged int 41h at RVA 0x0319C904 before original scheduler clock. [Trace](../../target/ps5-frame-primary-input-bad-clock-row.log) |
| Enabled scheduler with new request | Same guard before its destructive request exchange. [Trace](../../target/ps5-frame-primary-input-bad-clock-request.log) |
| Changed TLS constant index | Staged int 41h at RVA 0x0319CAF0 before native range publication. [Trace](../../target/ps5-frame-primary-input-bad-binding-index.log) |
| Invalid indirect root serial pointer | Staged int 41h at RVA 0x0319D582 before any dereference or root publication. [Trace](../../target/ps5-frame-primary-input-bad-root-serial.log) |
| Positive compute count | UD2 at ELF 0x0318D693, before raw context/dispatch. [Trace](../../target/ps5-frame-primary-input-bad-compute.log) |
| Active late copy flag | UD2 at ELF 0x0318D908, before stop-gated copy owner. [Trace](../../target/ps5-frame-primary-input-bad-copy.log) |

## Reproduce

Final stage under `target/ps5-boot-native-frame-primary-input-final`. Retail PE SHA-256 c9957d786ce451867b861c983b1f9c3a0b40237a09e4e31b68f01df77bb08c67. Arena DLL SHA-256 0c3e5be1c9a97be1e7bd803132a5b3bf4d56bb5ba34bf245335b3f2d91c2fe99.

~~~powershell
$stage = (Resolve-Path target/ps5-boot-native-frame-primary-input-final).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$normal = (Resolve-Path tools/boot/ps5-native.cdb).Path
$negative = Get-ChildItem target/ps5-frame-primary-input-bad-*.cdb
Push-Location $stage
& $cdb -cf $normal .\retail.exe *> ../ps5-native-frame-primary-input-final.log
foreach ($probe in $negative) {
    & $cdb -cf $probe.FullName .\retail.exe *> "../$($probe.BaseName).log"
}
Pop-Location
py -3.12 target/ps5-verify-native-frame-primary-input.py
$manifest = 'crates/skylinevice-arena-host/Cargo.toml'
cargo test --locked --release --manifest-path $manifest --target-dir target/arena-host
cargo clippy --locked --release --all-targets --manifest-path $manifest --target-dir target/arena-host -- -D warnings
~~~

All 34 release tests, strict Clippy and the byte/trace audit passed. Title content and staged executables remain local under target.

