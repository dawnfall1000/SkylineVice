# Job 62 world frame preparation, December 12

World62e completed the subsurface row and stopped at the ColorPicker graphics bind in job 62. No complete world frame, visible gameplay, audio playback or input was verified.

## Observed failure and staged repair

The world62a diagnostic boot used run-kyty.ps1 after the 1,898-edge census, with 58 open job calls. The coverage-capture wrapper was absent. The visible title uploaded 450 Bink frames and entered world loading. Local logs target/ps5-kyty-world62a.log and its .err record job 62 at 06F684C0. The old 0131FDAA trap was passed. The host reported C0000005 at 0000000901345197 writing 00012124 with R12 zero. The saved return address 0000000901343E56 confirms the call from 01343610 via 01343E51 to 013444E0. RBX was 90BF63F28, [RBX+8] was 1018AD7220, capacity 2000h. The packet at 7EE5972B8 held 204h dwords at 7EE5972CC.

Static continuation declares 99h, marks pending again at 013451BA and calls 0026A900 at 01345209 with 810h source bytes at offset zero. The 83h declaration precedes count publication at 01345249. The world62c probe later reached the count load. No GPU readback was performed. Kind 1 consumes the compact 32-byte CPU source header. The installer skips only the console pending byte on a zero context, preserving all declarations, the transfer and publication. The 17 added windows cover five in 0131FD30, seven in 013444E0 and five in 00219B00 including the tail jump at 00219D3C.

The exporter now distinguishes embedded literals from code and checks the actual RIP-relative references. Re-exporting the old plan reproduced it byte for byte. The world62c plan contains no accepted unmapped references. Local FFmpeg 7 DLLs were verified during preparation. This does not certify playback.

## Subsurface table

06F68725 calls 0406A280. With byte 0BF1FEE0 equal to one, stock builds 128 records of 48 bytes in zeroed stack storage. At 0406A3F5 the native owner stages R14 into the full 1800h storage buffer before the stack expires. It retains the upload and destination through command retirement and rejoins the stock dirty reset at 0406A505. Unpublished tables replay the original load. Failed uploads leave the table dirty. Later read-view and indirect dispatch consumers still have separate guards. This dirty branch has no runtime witness.

## Rotating buffers

The stock call at 06F68538 enters RunRetailPostDefaultRootWriters. Its call at 0131FDAA selects a writable lane through 0133E600. The previous installer stamped the call with UD2 while using the constructor region as a code cave. The staged build restores 039505EC..039506D3, relocates the extent thunk and leaves the map calls, CPU writers, readers and teardown in stock code. The common structured owner provides the backing. The two-lane recipes use the low serial bit. The general selector also handles other shell flags.

| Slot | Map | Selected child check | Bytes | Source |
|---|---|---|---|---|
| 0C036980 | 0131FDAA | 01333A9B | 800h | CPU field writes via 0C036978 |
| 0C036988 | 01333C28 | 01333C9C | 140h | memcpy at 01333C64 |
| 0C036990 | 01334099 | 0133454F | 21Ch | three B4h records ending with qword at +214h |

The close thunks pass RDX and the mapped CPU destination to shared refresh, then reproduce the child test. First and third owned cold CPU buffers are zeroed for padding. Draws lease an initialized buffer by child, auxiliary identity and generation. Refresh can replace the allocation while older leases remain live. Title-side serial stability, teardown and actual Vulkan consumption still need an integrated run.

## Binding evidence

The seven inline compares use the C12 view table at +39C0. Each nonzero semantic selects a slot by shifting right two. On change, stock stores the record and sets the corresponding dirty bit (10h shifted by the low two bits). Four sites after item binding now use the native compute table for a null context and replay the comparison for a live context.

| Compare | Native input | Rejoin |
|---|---|---|
| 06F6E539 | AX and RCX | 06F6E55B |
| 06F6E70A | SI and RAX from ring +58h | 06F6E72E |
| 06F6E828 | AX and RCX | 06F6E84A |
| 06F6E881 | AX and RCX | 06F6E8A3 |

06F6D897, 06F6F8E6 and 06F6FE81 remain unclassified by consumer domain. Separately, 085425C0 snapshots the embedded class-3 constants at enqueue so a later deferred drain cannot read recycled item storage.

## Earlier world62a census

The staged PE SHA-256 is 04c128203105a1f2e0f6046063cb2d84aed783d1029c853b4b5c8e02400b73f5. The census over 5,116 edges reports 1,898 uncovered globally. 58 calls from job 62 remained across 17 callees. A listed installer alone does not establish coverage. The 0023F890 rule checks that the state-block fallback reaches the S1 bridge, including its return and refusal sequence. Other conditional entries still need path review.

Inline accesses are outside that direct-call census. After 01208090, four save/compare pairs at 06F6A442/A47C, 06F6AE52/AE84, 06F6B22F/B261 and 06F6B5F5/B627 access +12200. The first is gated by byte 0B3EFA5E being clear. Compare the pending scissor with 09ABF440, track the +12270 comparison and bit 28 at +123B0 on change, and recover restoration and draw consumers before replacing these regions. A zero context cannot supply this state.

## Verification and provenance

For current checks use the [Zword site and producer walkthrough](../../howto/zword.md#from-a-site-to-a-producer). The observations below identify the tools used during each original run.

The release stage at target/world62-stage passed 3,485 retarget checks with zero overlaps, unmapped windows, ELF or PE mismatches and zero unresolved armed imports. Five arena tests, the sv-prim rotating lifetime GPU test, the post-default close Unicorn test, the staged hair region suite and 14 census tests passed. Unicorn omits AVX spill execution.

REA identified the local x86-64 ELF (SHA-256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a). Its provider did not expose byte reads. Static evidence comes from direct ELF disassembly, the installer audit and IDA. [Name requests](world62-names.tsv) and [fresh reopen](world62-verify.tsv) cover 20 addresses, 15 new names and five interior aliases. The initial publication and eight pooled copies matched 02afbab58b1c5264c03f6e1fbe1c8e668cbb26c7d001155fad3d95d4b0bb8dc1. The local target/ida-world62 receipts cover the backup, rehearsal, publication and export. Four of five selected pseudo-C bodies regenerated. Hex-Rays returned no body for 0131FD30. Its [partial manual reconstruction](world62-roots.c) omits unverified branches and field calculations.

## World62c verification

The staged PE hash is 6f22aa920b8829cb89e9c36cfa26b3a057001595c63f74faf11ea80150db2a9b. The reconstruction audited 3,502 retargets with zero overlaps, unmapped ranges or ELF/PE mismatches. All 969 armed imports resolve. The 64-window staged Unicorn suite, subsurface thunk test, two Rust subsurface tests, 14 census tests and four exporter tests passed. The staged plan is target/kyty-plan/world62c.svkp.

The census leaves 1,832 of 5,116 edges open across 327 endpoints. [33 job calls](world62-open.tsv) remain. Coverage measures isolation from console context. It does not certify native resource availability, GPU execution or indirect callees. These open calls guide verification boots. They no longer block a focused run.

For 0131FD30 the ELF audit counted 240 TLS -28h references. Of these, 79 loads test RAX, 78 compare against zero, and 76 reloads jump to dirty OR instructions whose preceding null branches skip the OR. Two additional reloads have local bypasses at 0132FF70 and 01332E1B. The remaining five capture RBX or R14 for declarations. The staged rules check pending windows, map calls and S1 delegation. The three indirect calls at 01326E04, 01326E7C and 0132AF45 still require target evidence.

## Deferred lighting lookup work

The four one-time gates 0B3EFA5E through 0B3EFA61 group the first three targets together and each remaining target separately. Each group binds rotating frame rows, saves the scissor, selects the default rectangle, runs its draws, restores state, flushes and then publishes readiness. All six calls pass vertex count 3 and first vertex 0. Keep the CPU constant update at 06F6A4E2 and its phase dirty masks. The table is static evidence from the job, attachment recipes and local deferred_lighting technique inventory.

| Draw | Attachment | Recipe | Extent | Format | Selector / variation | PS |
|---|---|---|---|---|---|---|
| 06F6A648 | 0BF1A518 | 0B3EFA20 | 256×256 | 0A | 7 / 0 | 302 |
| 06F6A8FE | 0BF1A520 | 0B3EFA28 | 256×256 | 1A | 7 / 1 | 303 |
| 06F6ABB4 | 0BF1A528 | 0B3EFA30 | 256×256 | 22 | 7 / 2 | 304 |
| 06F6B023 | 0BF1A530 | 0B3EFA38 | 64×2 | 1A | 7 / 3 | 305 |
| 06F6B3ED | 0BF1A538 | 0B3EFA40 | 127×128 | 23 | 8 / 0 | 307 |
| 06F6B7C6 | 0BF1A540 | 0B3EFA48 | 64×64 | 0A | 7 / 4 | 306 |

Selector 7 uses hash 3B21B8EF and selector 8 FAFFA222. Local post_probe generated SPIR-V for VS 151 and all six pixel stages. VS 151 reads a storage buffer at USER[2]+0, set 0 binding 0. Verify the actual buffer, push data, subgroup and pixel-center requirements before claiming a Vulkan draw. No native lookup output has been observed.

The local world62b-stage/151.spv access chains for variable 69 index dwords 4 through 11 and 12. The first is 16 shifted right by two, the next seven add one through seven, and the final one is 48 shifted right by two. The descriptor must cover at least 52 bytes to supply these reads. Do not equate this with the 16-byte update at 06F6A4E2. The generated vertex entry loads push words 0 through 3 twice. The first four locals 37/40/44/47 are overwritten from buffer reads before use and the second four 50/53/56/59 have no loads. The six fragment modules have no push access chains. These IDs apply to the inspected output only. The runtime still needs the declared layout and a verified engine binding.

[Batch B requests](world62b-names.tsv) and [verification](world62b-verify.tsv) cover 42 addresses. Fourteen of 15 pseudo-C bodies refreshed, with 0131FD30 still partial. [Batch C requests](world62c-names.tsv) and [verification](world62c-verify.tsv) cover 19 further addresses. Eight of eight affected bodies regenerated, including 06F684C0. The canonical database reopened with SHA-256 f2e6e36c7baaa79611e0c413a23c34fc986c4d42e2c13699164954d1548f6357.

## World62c normal boot

The five probes installed in target/svtrace/world62c/probes.jsonl. The title submitted a frame capture at epoch 733 and dispatched job 62. At 01345249 the index count was 516, R12 was null, RBX was 90BF63F28 and R14 was 7EE5972B8. This crosses the former fault before the stock count store at 0134524D. The later table and lookup probes did not fire.

The process then faulted at 0000000901325CA9 reading address 38h. RCX was zero, RDI was 90BF1FDB0 and the saved return was 06F6853D. RAX at the fault no longer holds the unmodified view because 01325CA6 writes AL. The scene log confirms 1280×720 and distinct Vulkan views of image FF31EA3CD0. The native publication used a pointer to a Vulkan view handle. Stock needs the CPU view at 0BF1A3A0, its backing pointer at +8, mip flags at +12h and backing width at +38h.

The stock constructor chain at 04236D03, 04236D34 and 04236DAA supplies the same backing, primary and companion layouts as the packed target. The RGBA16F owner uses eight bytes per texel and usage 1A8h. The packed target uses two. Both preserve the shared backing, sampled view and null console fields. See the [partial CPU reconstruction](world62-roots.c). The log also records an audio underrun.

## World62d producer fixes

The scene-color CPU record test and both packed-scene tests passed. The subsurface Vulkan fixture on RTX 5080 exercised dimensions 513×259 and four distinct element counts through the published CPU records. The staged installer test verified 20 factory hooks, three retained guards, the original call at 01325D12 and 19 producer ABIs. The staged PE f6b4e2f515b95d5caa35f5175449da5232c8cbb631bea2dc5be969ae3ce6e041 passed 3,501 retarget checks and resolved 969 imports. The census remained at 33 open job calls.

The packer at 0133DEE0 returns early if owner+98h is absent. Otherwise it reads the four-level color view from owner+90h, its backing at +8, and the two dimension words at +38h and +3Ah. Buffer roots at owner+50h through +68h expose their element counts at +8. The call at 0133E114 maps a rotating row. Success writes the four counts at row+30h through +3Ch, four pairs of dimensions at +40h and reciprocals at +60h. The native producer owns separate CPU records for these reads. The stock packer remains responsible for conversions, map failure and writes. The two later GPU routes and teardown still have their original guards.

[Scene width requests](world62d-names.tsv) and [verification](world62d-verify.tsv) cover 18 new names and one existing name. Four pseudo-C bodies regenerated. The manual fragment for 0131FD30 now includes the scene mip width path. The reopened database and eight pooled copies matched 27ecc374a17a4a1ea923793d780646a3147731405213fe7121369f1cebdab5cc.

## World62d normal boot

Ten probes installed. The local trace at target/svtrace/world62d/probes.jsonl shows the scene view yielded width 1280 and flags 1 (mip zero) at 01325CA2. The stock packer received width 1280, unpacked 640×360 and read counts 7200, 1800, 450 and 113. This verifies the two CPU record fixes on the title path. The earlier guard is gone. The first store at 0133E1B0 failed with RAX 7FF97C715550, a code address, and ECX 4. The captured frame at epoch 1084 preceded this fault.

The shell at 1017471680 held three Arc addresses. Stock interprets each as an engine count/stride object and uses child+18h as its CPU destination. The unmodified map call at 0133E114 succeeded with unrelated Rust data as a pointer. The producer at 0386EE26 clears ESI. 05C7E7EC passes those flags to 08541E80. Both the allocator at 08541EA6 and selector at 0133E66B subtract the carry from three after comparing (flags & 2) with one. Thus this recipe requires two lanes, and the third pointer must remain null. The flags dword 4 in R9D is for the buffer, independent of the shell flags.

## World62e normal boot

The PE was unchanged from world62d. The arena DLL SHA-256 was 2745faa2abb79f399b535fb6aea72277d608fd3dd882e0b2038048b1c0de715e. Five CPU tests and both Vulkan geometry tests passed, including frame retirement, in-flight refusal and host readback. The renderer now publishes two stable count/stride records with separate 128-byte CPU staging per lane. An explicit snapshot can copy the completed row into a retained Vulkan uniform. The later GPU consumer remains guarded and the snapshot has only been verified in the fixture.

The [probe list](../../../tools/kyty/trace/probes-world62.txt) covers the checkpoints. In target/svtrace/world62e/probes.jsonl the title selected lane 1, the third pointer and flags were zero, the map returned 128 bytes and the first store wrote 4. At 0133E269 the four dwords at +30h decoded as 7200, 1800, 450 and 113. The eight dwords at +40h decoded as 640×360, 320×180, 160×90 and 80×45. Execution returned to 01325D17. [Lane names](world62e-names.tsv) and [reopen](world62e-verify.tsv) cover 19 sites. Five of seven pseudo-C bodies regenerated. 0131FD30 returned no body and 0369E590 exceeded the size limit. Canonical and pooled SHA-256 was 5cfdf0f0d3e7d4ef40c0ba4a9bc84b3bab4a4fe95d17f014d15f0f1a7ae73425.

The following stop was a UD2 at guest 0FF4306C, staged PE RVA 0FF5306C inside the C17 thunk for 013394FE. The bytes compare EAX with one, then test for zero. EAX was 2. Saved return 0133456C identifies the call at 01334567 and tail jump 01336FFE. The error text was absent. The native handler requires an existing alias, a nonzero TLS base for nonzero semantic, and a valid graphics destination. A null primary is a candidate based on the previous null-context observations. Verify with a publication log before promoting that inference.

## ColorPicker and the return to job 62

world62f used staged PE SHA-256 f6b4e2f515b95d5caa35f5175449da5232c8cbb631bea2dc5be969ae3ce6e041 and arena 2394aa523bcca40f6ca4a80bec1a6564c1cc13c081104244a067f915aec11a02. The preboot census counted 1832 uncovered direct edges overall and 33 for job 62. Seven thread-state tests and six G4 tests passed, including Vulkan retirement coverage.

The primary graphics context was zero. The binder published semantic 0254 and token 10A69AD9F30 in thread block 10D9E102100 without installing a guest context. A live primary and optional companion keep their existing paths. The trace in target/svtrace/world62f/probes.jsonl shows the other subsurface lane (0), the same completed row bytes, ColorPicker entry, return to 0133456C and return from frame preparation to 06F6853D. [IDA names](world62f-names.tsv) and [fresh reopen](world62f-verify.tsv) cover 13 sites. All eight pool copies matched 7119f9bc0bda45c8533ff76f5592d782c3266a25566c19e48f16dba933aa69de. Hex-Rays produced 16 of 17 bodies. The [partial frame writer](world62-roots.c) covers the remaining call and continuation.

The next UD2 at guest 0FFAB9F5 maps to staged PE 0FFBB9F5, the final two bytes of the guard for 06F68569. RAX held child 1017597430. Stock loads the wrapper at child +7FE8 then backing +8 into RBX. The native owner keeps the six-mip Format1c image separately. The table upload did not run.

The original ELF preserves flags into 06F68574. R15 and R14 independently feed the first two graphics declarations at 06F685D9 and 06F6864B. Only the third consumes RBX, loading a record at +28h and backing at record +8. It conditionally calls 0023F890 with lane 0 and mode 83h at 06F686BD, then rejoins at 06F686C2 before the optional indexed declaration. The native access table orders earlier uses while retaining their layouts. Whole-chain ordering is conservative because the stock packed subrange has no native wrapper. This does not establish a draw or shader read.

Offline FXDB checks for passes 7–12 showed linked sides 0 and 2, VS 151 flag word 8 and zero pixel flags. The USER layout therefore places side 2 at USER[2]. Its first class-0 key is 314B8C17, the selected camera row described in [scalar buffer evidence](../../../crates/skylinevice-arena-host/src/post/native_post/scalar_buffer_evidence/README.md). Live row identity and activation at these draws remain unverified.

## Deferred access and key transfer

world62g staged PE SHA-256 94e1a397fe79d487926acd39476de4c5215ee9c9ce7c5ed795780affa450d1d7, arena DFA7F84A26547782F1E8FA2F14E8415ED2911426F15867F8B7A6841C57B30630. The census remained at 1832 direct edges overall and 33 for job 62. Twelve resource-access tests, three deferred tests including Vulkan retirement and the staged Unicorn checks passed.

For the native arm only, 06F68569 preserves the flags into 06F68574 and carries the complemented user-space child pointer in RBX across the first two declarations. At 06F68675 the native arm recovers the child, acquires its current Format1c target, retains the recording lease and orders the six mips through the shared image tracker. Stock backings replay both original loads. The other five deferred lighting guards remain in place.

In target/svtrace/world62g/probes.jsonl the child was 10175AE540, wrapper zero. The first and third declaration blocks ran, the native log reported one barrier and execution resumed at 06F686C2. The table dirty byte changed from 1 at 0406A280 to 0 at 06F6872A. [IDA names](world62g-names.tsv) and [fresh reopen](world62g-verify.tsv) cover ten sites. Both pseudo-C bodies regenerated. All eight pool copies matched 43fcead9fc0194e6ecdc66329724e46142e18f726fa236ca1e1d76a906f87a0c.

The next stop was a write to 12124h at 06F6C45C with RDI zero. RCX held 90BF0FEF0 and RAX held 10277A6200. The destination object had 256 rows of 36 bytes, flags 108h, selector 2Dh and auxiliary view 10277A6240. The fault precedes stack record construction and the existing 06F6C49B native transfer. A second null-context hazard was its unconditional read of deferred operation count at context +1E690h.

## Native key submission

world62h staged PE SHA-256 b5ab05b24023dd460652abb6d42f623a2776c643105a003f8dd84ad9c611ae55, arena BE9744667783635FE93FC1A5F9D6034B744A0517D9329C7A6B9A993E6C41B4E3. Job 62 retained 33 open direct edges. All 65 staged null and live context windows passed, along with twelve resource access and four key transfer tests, including GPU readback.

At 06F6C45C only the console pending byte is omitted when RDI is zero. Live queues still require zero pending operations at +1E690h for a native transfer. In target/svtrace/world62h/probes.jsonl the title reached 06F6C463 with source 90BF0FEF0 and destination 10273723E0. The native transfer logged 2400h bytes submitted at generation 4453. At 06F6C4A0 the trigger was one and at 06F6875E it was zero. This demonstrates submission. Completion was verified separately in the test. [IDA names](world62h-names.tsv) and [fresh reopen](world62h-verify.tsv) cover eleven sites. The job pseudo-C body regenerated and eight pool copies matched c465feded07566f277810b5cc84f8ecae4f04f528d3536746d43865d9295844d.

A separate rendering gap occurred before the stop. Entry 02499A20 skipped a hair mip dispatch for an unresolved stock view at stage 1 table B slot 1152 dword 5. The first fatal stop was UD2 at guest 1002C532, PE 1003C532 in the check for 06F69FED. The guard returned one for R14 1018700AC0. The shell had mode 2 and three null child slots. The thunk saved RDI at R12 +40h and the selector result RAX at +48h (zero). The original branch loads the selected child and issues a whole-buffer graphics 81h order declaration only for a registered backing.

## Frame record ordering

world62i and world62ir used identical staged PE SHA-256 4559422fab8747550bdfdb1cb20a0037d6e590bfbcbf4628c5fccad2309bf107 and arena 09B09A5595B6AA2FAFB26CDBC2AA3B28EF50ACDE08807972B8E55E2833B912CD. Both preboot censuses had 33 open job 62 edges. The slot, lifetime and barrier tests passed along with staged stock, native and invalid-slot execution. Only the graphics declaration at 06F69FED changed. Other frame-record guards remain. A slot without an earlier write has no prior use to order and remains unavailable for shader reads.

world62i stopped before job 62. The log identified the batch flush at 005129AA selecting 02588A00. The wrapper tail jumps to the mask method at 02588A20. HAL vptr 0A3E60E0 and flags 042F were live. With RCX zero after loading HAL +9BA0, the depth view read at 02588AD5 faulted on 12510h. See the [mask contract](contracts/scaleform-filter.md). This path still needs a native owner.

world62ir reached 06F69FD3 with shell 10186AF580, mode 2. At epoch 1117, populated slot 2 recorded whole-buffer ordering on command 0FF30A8F0D0 and rejoined 06F6A026. [IDA names](world62i-names.tsv) and [fresh reopen](world62i-verify.tsv) cover eight sites. The job pseudo-C regenerated and all pool copies matched 499323df350ecb2bb3822ebd977d15864459e317f6df535a7556a128b0a293ba.

The next guard logged a missing recorder for 06F6A04E and stopped at guest 0FFCD906. RDI held 90E676480, the 128-row bank. Its destination and source were present, CPU map closed, pitch 100h and extent 8000h. The other bank calls are 06F6A05D and 06F6A06C. Stock 0026A660 creates whole-resource records with zero offsets and all-ones sizes before 0026A743 calls 0026A900.

## Hair key bank uploads

world62j and world62jr used PE SHA-256 13d47a5365c66eb0f3f8dcf3b7ea6af7dc157e679966b6bc7ee1d72620b6c615 and arena 253E40B8ACFEF66C93710B23F7F30A47FDE09C3088C172CB7EA7391E59D6EEE5. The census still has 33 direct edges open for job 62. The Windows fixture checked the original ELF and baseline PE at 15 patch sites and 18 witnesses, then executed native, refusal and stock routes. The isolated Vulkan test exercised all three heights, reopening the mapped source, replacing the generation and waiting for the frame fence. Twelve access tests passed.

The copy now snapshots the closed, padded source while holding the bank owner, releases the lock, retains that snapshot and the destination on the active primary, and records a buffer-to-image copy with tracked transitions to transfer destination and back to graphics and compute sampling. The CPU writer can reopen the persistent shadow without overwriting a pending copy. This adds a staging allocation per upload. The six native destruction sites remain guarded.

| ELF call | Height | Pitch | Bytes recorded | Destination |
|---|---:|---:|---:|---|
| 06F6A04E | 128 | 256 | 32768 | RGBA8 UNORM |
| 06F6A05D | 150 | 256 | 38400 | RGBA8 SRGB |
| 06F6A06C | 320 | 256 | 81920 | R32 SFLOAT |

In target/svtrace/world62j/probes.jsonl the three returns at 06F6A053, 06F6A062 and 06F6A071 all fired. Epoch 1027 ordered populated frame-record slot 2. At 06F6A409 the four readiness bytes were zero. The scissor probe recorded null RBX at 06F6A442. The relocated instruction faulted at guest 101241FD. A second boot without svtrace, target/ps5-kyty-world62jr.log and .log.err, ordered slot 1 and recorded the same three copies at epoch 1161. It faulted at guest 906F6A442 reading 12200h with RBX zero. Neither run proves submission or consumption of these particular copies. The isolated fixture verified retirement separately.

[IDA names](world62j-names.tsv) and [fresh reopen](world62j-verify.tsv) include the Scaleform mask wrapper, depth lookup, frame declaration and hair copy sites. All five affected pseudo-C bodies regenerated. Canonical SHA-256 b81f6dd93aec9afe86d94f7e4d12d8c3c9a9ca6162909c088447c81b6885ccb2.

The [lookup group](#deferred-lighting-lookup-work) is now the first repeatable blocker. The native 01208090 bind reported skipping callback 00931AF0. Verify the callback's effects on the selected camera row before consuming USER[2]. Preserve the stock reciprocal and 8.0 constants, TLS phase at -A3Ch, target selection, viewport and scissor restoration, and publish readiness only after the actual group draws. A local scissor read fix alone would leave the pass recipe guard at 06F6A4A5.

## Deferred lookup inputs and ownership

The world62k capture used the world62j build with [input probes](../../../tools/kyty/trace/probes-world62-lookup.txt). At 02530895 the stock read from wrapper offset 13h had returned zero in AL. The native title value identifies Vulkan view storage and the corresponding 256×256 scene attachment has engine format 0Ah. Stage zero now starts at 02530892 before the read and uses the six scene owners to populate the format in each recipe. The original load and stores replay for stock.

At 06F6A433 the primary was null, the phase was zero and both camera selectors were zero. Semantic 0479 matched the camera binding. Row zero began with 44F00000 C4870000 and the other four 52-byte prefixes were zero. This confirms initialized data after the bind on this run. Equivalence of the skipped callback on other paths remains open.

The null-primary route calls the installed rotating-row bind, scopes TLS phase 1 to each group and calls stock 065597C0 for the first group with the reciprocal of 0D79C0EC, 8, 0, 0. The captured divisor was 100. VS151 instead reads the selected camera prefix from 0C036140 with stride 120h. The native encoder retains the buffer, target and pipeline on the active recording, draws three vertices per pass and transitions the images for sampling. Only a successful group resumes stock flush and readiness. A live primary keeps the stock scissor path.

[Batch K](world62k-names.tsv) [verified 11 sites](world62k-verify.tsv) and refreshed four bodies. The oversized MainView function 0369E590 remains partial. [Batch L](world62l-names.tsv) [verified eight sites](world62l-verify.tsv) and regenerated both affected bodies. Reopened database SHA-256 f16fb823f924317350c26b27d715f21d3616c82096b0af22678a302b6fd1d746.

## World62l and world62lr

The staged PE was E995FA0C65081BBEED13620018532FED6FA46304F4E046AFAB5F6F5277829251 and the arena was CBB001C347E0D9ADCEC4AD80B7B3C01BB9A9FC3121A0ACEDC5304116F60B71B0. The census reported 1832 uncovered edges, 33 in this callback. Twelve resource-access and ten deferred tests passed. The staged Unicorn fixture exercised stock, native and refusal paths. [Batch M](world62m-names.tsv) [verified eleven sites](world62m-verify.tsv) and refreshed 06F684C0. Reopened SHA-256 ed0b005661ecfc6c6a92a995a71fca8f3fd8f23419c3d2f3e99e43516e02db2e.

Both runs recorded 3, 1, 1, 1 Vulkan draws using semantic 0479 and row zero. In target/svtrace/world62l/probes.jsonl the original ready stores were reached at 06F6AE12, 06F6B1EF, 06F6B5B5 and 06F6B98F. Both runs saw 01010101h at 06F6B996. This proves recording and CPU publication only. The next view at 06F6B9F7 was nonzero and the process reached the particle path. Both exceptions were reads of 12110h at guest 906F6D282 with RAX zero.

The [second capture](../../../tools/kyty/trace/probes-world62-compute.txt) found a null saved primary at 06F6D276. The native particle owner retained GpuParticleEmit ordinal 87. Technique table row 22 at 0E774440 had an empty legacy pointer and selector 18 decimal. Hash BAFC4F4C selects dispatch_append_emit_clear_buffer, variation zero, CS401. The wrapper binds both views before the stock pointer test. Skipping the operation would leave previous particle records live.

| Producer | Root / view | Class 1 semantic | Native input |
|---|---|---|---|
| 025D67F3 / 025D6817 | 0E77CD10 / 0E77CD18 | EF75CBA6 → 036D | one 4-byte scalar |
| 025D6793 / 025D67B7 | 0E77CCF0 / 0E77CCF8 | E4A40735 → 0369 | 512 records of 8 bytes |

Both roots and both views were populated. At 06F6D3D2 stock requests 8×1×1 workgroups. Local post_probe output in target/world62l-stage/401.spv uses 64 lanes per group. It stores zero in texel zero of USER[2]+10h and writes the pair 2048, 0 to each record through USER[2]+0. Push dword four is the byte stride. The original CPU continuation at 06F6D3D8 begins a separate map operation.

## World62m

The staged PE was 7783D0ECD42E379974C61BCE6E07B0EDABED621BE5A7D8B1850C36E3A6EA724B and arena BBD090B4256A651E092363BA319569DD54125F16607955251C7CC131DCB70519. Twelve access tests, four particle tests and both branches of the staged selector and dispatch tests passed. The native owner resolves the retained effect generation, original class 1 semantic words and two live grid views. The CS401 scalar store bitcasts uint zero to float. The leased R32_SFLOAT view writes those same zero bits into the scalar allocation. The structured view spans exactly 4096 bytes. Synchronization covers those two ranges.

The title recorded CS401 with 8×1×1 groups and reached 06F6D3D8. The next map returned AL 1 at 06F6D42D. The row-36 bind returned at 06F6D627, with callback 02077E40 still skipped. Recording does not establish GPU completion. [Batch N](world62n-names.tsv) [verified 15 sites](world62n-verify.tsv) and refreshed all four bodies. Reopened SHA-256 01ae9eb34e06acc6473aab3973ea8aafa0823e37e3dd4f57d82f127da4c90389.

At 06F6F02F, RDI was null and the console pending byte write to 12124h faulted. RAX was 1F40h, R13 was 101EBA9FC0 and RDX was 101E2598A0. The destination selected at 06F6D70B receives 8000 bytes from the CPU span. The kind-zero destination and kind-one source are assembled by stock at 06F6F036..06F6F078. The call at 06F6F079 targets the installed RendererCopyRegion entry at 0026A900.

## World62n rotating upload

The staged PE was BD08728E98F54BDDE6D0DECAE5D8FE5F2FDEE9119599CE12CA904EECDC6039A3 and arena 70B2642024D153DEE4A53CF1C0141498BFC99846A09B847C7EB9CFBA2069705D. Only the null-primary pending-byte store at 06F6F02F changed in the upload path. The staged test compares the original setup and call bytes and emulates both records through entry to 0026A900. The two deferred and hair fixtures passed, including all 66 conditional console stores. [Batch O](world62o-names.tsv) [verified eight sites](world62o-verify.tsv) and refreshed 06F684C0. Reopened SHA-256 1b0df4493618a6e695c1d7403e64e0b0e3d4bdc5734c1db18c296fc9439e2171. All eight query copies matched.

World62n hit the earlier Scaleform mask read at 02588AD5. The mask capture recorded flags 042Fh, one target and null context. World62nr hit the frame watchdog at 0847C55A during effect loading. Neither boot tested the upload. The watchdog remained enabled.

## World62nr2 and the shared view

With the same staged image the title reached 06F6F027 with 8000 bytes, root 101E2816C0 and source 101EBB8B70. The renderer copy returned at 06F6F07E and joined at 06F6D718 with the same root. GPU completion remains unverified. The next fault at 06F6D897 read address 4C80h. The nonzero semantic at 0D173B64 was 0961h. Stock shifts it by two to row 258h and compares the record from 0D173B90 (101E427380) against the null context's C12 shadow. The null arm now passes AX and RDX to the existing native view binder. A live RCX replays the compare and retains the original dirty-bit update. Both arms rejoin at 06F6D8B9 before the item call.

## Scaleform transition fill

In world62r the viewport and ordered ring returns at 005128E2 and 00513FC8 identified scaleform_shaders_base technique 32, SF_VertexEAlpha, VS54 / PS119. The CPU converter at 0222A6F0 handled eight 12-byte vertices. At 02FE2B29 the packed stride was 16 with RGBA 20 20 2C FF at offset zero, edge factor at four and float2 position at eight. The second interior triangle uses indices 6, 4, 2. Vertex six held factor 00 FF EB FF. Its 7/8 contribution predicts 00 DF CE, matching the sampled primary and window gradient. The first triangle had zero factor RGB.

In the local VS54 program with prefix hash e67891f872d1332e, PC 4Ch reads slots zero and one into s14 and s15. The descriptor at 114h uses s15 and feeds 194h. The descriptor at 11Ch uses s14 and feeds 1E4h. The audited fetch recipe now routes 194h to edge semantic 25 and 1E4h to fill semantic 24. This preserves edge alpha, the packed mesh and the fragment stage. The original recipe failed the Vulkan fixture at (4,2) with RGBA 0,5,5,255 instead of 32,32,44,255.

## World62t

All 13 Scaleform draw tests passed with the mounted effects, including the new VS54 test for both full and partial edge coverage. The normal window capture under target/trans9 shows RGB 32,32,44 across the title area below the overlay in frames 14 and 29–31. The second capture of the same window under target/trans9b shows black in frames 291–292 at the intro handoff. Neither series showed the prior gradient. These are sampled frames. Only the first transition has a matched pre-fix gradient and mesh. A follow-up scan of the BGRA captures trans9 frames 8–37 and trans9b frames 282–302 found no pixels matching the bright part of that gradient (R < 12, G > 100, absolute difference between B and 0.925 × G below 5). This check covers those 51 samples only.

[Batch P](world62p-names.tsv) [verified ten locations](world62p-verify.tsv) and refreshed five pseudo-C bodies. The reopened database and eight query copies matched 31cb1dc96f35db72a485060048ca15eb4a095eedc7ae954586e38a577d80649f.

Staged PE B29C65C8DF98E174111032A4CEC5874CF4621D4CE74A4DF8414F65F5B20F7089 and arena E4D3F6C76FE85E225D77FBBC2E37D005DA04F697BE00E298E81A5771E13BACCD passed both staged fixtures. Job 62 rejoined at 06F6D8B9 with AX 0961h and record 101E4174E0. The next call used item 101E263540 and row zero. The first compute selection reported a missing table C slot 587. At 08542CE2, RDI was null on a pending-byte store at 12124h before the state 85h access call. The indirect dispatch at 08543148 is a separate operation. Its arguments come from item +B0h, then +8, byte offset zero. The stock stage row comes from the effect tables at C68h and C70h. No indirect GPU work is verified.

## World62u

Staged PE 08b89ce9409c1c1927de7928c87202732aacae9f5fb681f87c0d75885b38e38b. The staged tests verified 71 pending stores plus the C12 compare variants. Job 62 reached 08542CA1 with item 101E3203E0. The qword at +30h was 1900h and the qword at +38h was zero. Both +88h and +90h records were populated. At 08542F12 the pass and group count were one. Views +98h and +B0h were populated, +A0h and +A8h were null. After declarations R12 was 101DFAA640. The first inline stage publication at 0854300E wrote to 12198h with R15 null. [Batch Q](world62q-names.tsv) [verified 18 locations](world62q-verify.tsv) and refreshed six pseudo-C bodies. Reopened SHA-256 3b07c0b466258357d9b0a37828d4ff621d7031e2b6c516927a3fba62f1430d94. All eight query copies matched.

The item is the VFX triangle clip compute item published at 03C5A203. It is unrelated to the Scaleform color bug. The stock effect selection at 041C2B20 stores the effect at +28h, returns on null, and writes the technique at +30h. Six inline numeric probes begin at 041C2B59. They see only the guest tables. The mounted effect registry also supplies the native linker. Reading both local FXDB members through FullEffectCatalog gave the following values. They are evidence only and are resolved at runtime.

| Item offset | Class | Hash | ID (decimal) | Slot |
|---|---|---|---|---|
| 32h | 3 | 94D7266B | 713 | 178 |
| 34h | 1 | 2ABA53BA | 2349 | 587 |
| 36h | 1 | 6FFA1143 | 2357 | 589 |
| 38h | 1 | 5FD818B0 | 2409 | 602 |
| 3Eh | 1 | F0ACCFBA | 2405 | 601 |
| 40h | 1 | 7E082F31 | 2413 | 603 |

085425C0 reads the semantic at +34h for the +88h view. A zero value bypasses the bind. This accounts for the missing slot 587. The shared semantic producer now uses the same primary, fallback and mounted lookup as the compute linker. The stock selector, null effect return and unrelated fields remain intact.

## World62v through world62vr2

Staged PE a581c14868e022444302ff4bb85d1bd707bbd8e989b75344670a497f5b2f00c2. The compute-item tail uses a SysV jump with RDI unchanged and RSI set to the image. The staged compute-item, hair-region and deferred fixtures passed. The semantic publisher test covered exact writes, genuine misses and all untouched bytes.

World62v and world62vr both faulted at the separate mask depth read 02588AD5. On the same build world62vr2 observed item 101EB8E510 at 03C5A220. The qwords at +30h and +38h were 0935092D02C90000 and 0965000000000969. The word at +40h was 096D. The same two qwords reached 08542CA1. Slot 587 no longer reported missing. The native dispatch still skipped because binding 2 lacked a typed stride for push dword 4. The indirect root at 08542FD1 was 101DFC2AC0 and the next fault remained 0854300E. Do not infer indirect argument initialization from the root existing. No world frame verified.

[Batch R](world62r-names.tsv) [verified ten locations](world62r-verify.tsv) and refreshed five pseudo-C bodies. The reopened database and eight query copies matched cc30027aa36591d5a8cda89ed317a5007a534095770fa8a6ea45b97f970b8131.

## World62w

The compute descriptor bridge previously collected strides only from context-inline uploads. The native raw-view owner already derives a byte width from the engine recipe. The leased buffer binding now carries that width into the planned descriptor and its absolute push dword. Raw byte views carry one, structured and typed views use their selected element widths. Unknown sources remain unresolved. The slot 587 regression covers all three view classes and absent metadata.

At 0411EEBF the engine creates eight four-byte elements from a zeroed 32-byte seed. 0411EEE2 publishes the argument view at item +B0h. 08542FC8 loads its backing at +8. The null-context path at 08542FF1 uses the saved technique byte and variation zero, retains the live grid allocation, and records vkCmdDispatchIndirect at its base. The first 12 bytes are ordered from compute storage writes to the indirect argument read. A live context still runs the original code. Both paths preserve the optional pass and final rebind starting at 085431B1.

[Batch S](world62s-names.tsv) [verified 18 locations](world62s-verify.tsv) and refreshed four pseudo-C bodies. The reopened database and eight query copies matched c254c735e7f37d4d17ce680eaa95b29bacc02344fde8f2c012f1bbdd12a1d6a1. Staged PE 96b7b73535284cadb13091b219f686c4c973e65909c7067981fde4390e45e4a8 passed the deferred, compute-item and hair-region checks.

World62w recorded direct CS2867 and an indirect CS2867 at offset zero on root 101CDD6E80, generation 343. The direct pass between them still skipped. The compute adapter had resolved buffer_stride_2 from a live owner, but left its dword-four claim in the Vulkan layout request. That rejected layout creation. The indirect command alone therefore cannot show that the producer generated nonempty arguments. The trace reached 085431B1 with item +B8h zero, 06F6D8C9 and 06F6D909. A named refusal stopped execution at the 06F6DAF2 visibility tracker.

## World62x

The compute adapter now removes only the exact compute-stage claim for each mapped stride field. Every invocation must still supply a nonzero stride from the current binding. Unrelated or unmatched layout claims remain errors.

The visibility buffer created at 02523670 has 4096 elements of 12 bytes. Five readers converge on the same whole-buffer operation, 0023F890 with lane one and access 85h. The native tracker retains the allocation, records its ordering through the existing buffer tracker, and lets the stock load read the null guest cell. This also preserves the R15 reload at 031D9901. Releasing the publication forgets its buffer state. The draw capacity and bind readers still require separate lowering. No visibility data is initialized by an ordering operation.

World62x passed 30 compute-item tests, four resource-access tests and all three staged fixtures. The normal title recorded CS2867 direct, CS2868 with one workgroup and binding 2 stride eight at push dword four, then CS2867 indirect on root 101CD9EE80 generation 343. All three used frame epoch 1338, slot zero, generation 445. The log shows the C000h-byte native declaration and the trace confirms 06F6DB46. GPU completion and presentation of a world frame remain unverified. [Batch T](world62t-names.tsv) [verified 14 sites](world62t-verify.tsv) and refreshed five bodies. Reopened database and eight query copies matched 1eedbf0fb5e02ff4003d43eee8341dd91a59f72b8d30802f33f88d01d427fe18.

## Billboard depth phase

After the visibility declaration the title ran the terrain callback and recorded a page feedback clear. Several jobs, including type 66, still reported skipped. The billboard depth virtual method at 00937C40 ran with phase 102DC8A7F0 and vtable 0A1BAA90. At 00937EBE RBX was null. The semantic 07DCh from 0BF1B028 indexed C0 row 1F7h. The wrapper at 0CD71F10 was 10A160F2710 and its +28h record was 10A160F2770. The fault address FF8h matches 40h plus eight times the row. A null wrapper selects a clear through 00937FC4. The primary compare and console release path rejoin at 00937F2E, before the independent TLS companion branch.

World62y PE 2430eb4bc35f3f819a690baaff4e7dfa6b0223c97579ae033a5f64cb4c944940 passed the phase, deferred, compute-item and hair-region staged checks and 13 native render phase tests. A null primary routes the selected record into graphics C0. Job publications drain through the job services queue. The original bind comparison runs when RBX is live. World62y hit the earlier Scaleform mask read at 02588AD5. [Batch U](world62u-names.tsv) [verified 13 locations](world62u-verify.tsv) and refreshed eleven pseudo-C bodies. The reopened database and eight query copies matched 52f53c6197ee2cc85ea2d6811996d1ff6c4b64a7dd7315e2c188df124efce6cc.

## Scene targets and thread state

World62yr repeated the normal boot with the same image. Thread 12144 reached the primary join at 00937F2E with semantic 07DCh and wrapper 10A160F2710, then the epilogue at 00937FB5. This establishes phase return only. The deferred operations had yet to show a drain.

011E3B20 builds the six candidate color slots from 0D6FABC0 through 0D6FABE8 and takes the depth candidate from 0BF1A428. After trimming trailing nulls, 011E3C01 compared EDX six with the count at RBX+1251Ch. RBX was zero. Kyty lowered the FS read at 011E3BC8 to GS[14D8h], giving TCB 20004D300, and 011E3BD6 loaded the context at TCB minus 28h. The native job logged state 10A52FB2100 for FF1F699060, the unrelated AnyPS5 PE TLS calculation. The bridge translates staged title code but the separately loaded Rust DLL needs to query the bridge for the GS slot.

World62z used the bridge export on each calling thread. The staged PE hash was unchanged. Thread 3252 read 20004D340 at 011E3BD1 and 10D7A16B100 at 011E3C01, matching the native log exactly. The six-slot comparison passed and the title entered a proxy draw. The host selection test and four staged suites passed. [Batch V](world62v-names.tsv) [verified 16 sites](world62v-verify.tsv) and refreshed two bodies. The initial import retained some roles as comments because the descriptions included the word “candidate”.

## Proxy structured arrays

World62z reached 001A8C70 from the proxy draw path and faulted at 001A9789 writing count 31 through a null console descriptor. RBX matched the scene context. Slot 2DDh selected record 10D7A18F4E0 with source 10AAD7314C0. The shader element layout remains unknown. The two paths read count at +8, a primary pointer at +78h and an optional second pointer at +80h. The semantic words 0C08BBA0 and 0C08BBA2 select C0 slots with their high bits and dirty flags with their low two bits.

| Stride | Primary | Secondary | Original dirty updates |
|---|---|---|---|
| 64 | 001A9774 | 001A9832 | 001A97A8 and 001A9866 |
| 16 | 001A9ED9 | 001A9F91 | 001A9F08 and 001A9FC0 |

The native route stores typed array metadata per thread, context and slot. The C0 word identifies that stable allocation. Rebinding updates the metadata. A different C0 word supersedes it. The original dirty update, release and pending length clear remain in the title. The slot reader checks identity before passing the CPU span to the existing frame upload owner. A publication alone cannot demonstrate upload, draw submission or presentation.

World63a PE 53e1576d3c16d1817147ac7eb378edf9e3a1ddbc685ccbe3f77d59f937863c54 passed four staged suites and 12 inline-buffer tests. Both 64-byte joins ran with context 10D885A3100, slots 2DDh and 535h, count 27. The 16-byte branches have staged coverage only. [Batch MT](world62mt-names.tsv) [verified 15 names and comments](world62mt-verify.tsv) including BindSceneColorTargetsAndDepth and BindAndDrawProxyInstanceArrays. The refreshed pseudo-C has 47 bodies. 0369E590 and 03837D00 exceeded the exporter size limit and remain header-only. The canonical reopen and eight copies matched 061d5f1898a8ab642b3af6723ec1b4957974eafa69715d537ffe7e90a047896d.

The nested helper 001AD5D0 indexed a row pointer and added four times count times row index. Semantic 0BF6EC40 selected slot 2E0h. The count write at 001ADA36 faulted through a null descriptor with source 10AA92A7A80 and count 27. The producer cut at 001ADA25 rejoins 001ADA55. The next call at 001ADABC selects either a default view or a TLS bitset through 00933580. The shared structured branch at 009365CA carries the already divided count, the source pointer and runtime stride. It rejoins 009365F4 before the dirty update. Raw and typed branches are separate.

World63b passed four staged suites. Both 64-byte joins and 001ADA55 ran with count 37. The latter used context 10D9256B100, pointer 10AA85EBE80, slot 2E0h. 06540230 took the default for semantic 13C9h. The TLS bitset path remains statically mapped and the shared structured cut has staged coverage. [Batch 63A](world63a-names.tsv) [verified 12 sites](world63a-verify.tsv) and refreshed 21 bodies. Canonical and eight query copies matched 65b732760adf3cc5d7bfae22391be391eab21950fb93db00f8bdbb3ba49d02c7.

## Synthesized structured views

The world63b illegal instruction at 0FF7E0D8 was the native mask bit-three trap in the 0654027D load thunk, before comparing slot 4F2h. The 066FEEB0 mode-two producer already made 8192 and 256 element native buffers, each with stride four. The full range aliases are 0C08BAF8 and 0C08BB08. Fourteen RIP-relative loads feed C0 comparisons, twelve in RCX and two in RAX. The separate half-float view has a different reader and is excluded.

The native view word identifies a generation of the alias. Resolving a live word supplies the Vulkan storage range and a lease on the underlying allocation. Each retired generation leaves a 64-byte identity and registry entry until process exit so an old C0 word cannot alias a new view. Retirement drops the registry's GPU reference. Stock code retains its comparison, dirty flag, release and pending-size logic.

World63c PE e2c15b69eb9e8e1c5ab80c9902ffdd12ef4d27f58756a335967917d2fce18218 passed four staged suites and two alias lifetime tests. It reached 009365F4 for the live bitset. World63cr hit the earlier frame watchdog at 0847C55A. World63cr2 selected the fallback and reached 06540284 with slot 4F2h and view 10A73F1A940, then returned at 065402B9. [Batch 63B](world63b-names.tsv) [verified 18 sites](world63b-verify.tsv) and refreshed nine bodies. Reopen and eight copies matched b701afdbee362344ea97aff90232aee4115383cfd5105d4f8508ee5df4bd5fd3.

## Proxy material and mesh stage

World63c and world63cr2 stopped at 002F4F56. The latter captured set 10853249BA0, context 10D3A017100, effect 10C455A3360, prebuilt array 10347644C0 and trailing pointer 10AA8AE7C90 at 001AD969. The native 002EBB00 binder refused graphics scalar 01h and invalidated the pass. On the same thread, 002F54DD found both the linked pass at +121D8h and pending record at +125D8h zero. A native PassHandle holds only two words. Even a valid handle cannot supply the original reads of +79h or a shader object through +8h.

The mounted full FXDB maps prop_batch_slod_regiontint_cpv (EDBFE4DD), technique depthonly_drawmeshlets (560D5DE5), pass zero to fast-launch stage 0-2262 without a fragment stage. Metadata CB30000000050000 gives a two-dword bank, three present side tables (0, 14, 9), one inline pair and two scalar slots. The scalar base is 10. ID one selects dword 11, outside the stage's 11 user dwords. The original graphics branch at 002EBC65 writes shader registers only below each stage end. The trailing epoch stamp at LABEL_28 remains required. The native binder must continue to refuse when any stage can read that scalar or the layout is unknown.

For 0-2262, shader PCs 3BCh through 410h add a common vertex base to all three seven-bit indices before packing. The base-adjusted form is distinct from the CPU decoder's simple triangle table. Ten NGG tests passed. Offline mesh lowering progressed from the primitive export at 410h to a runtime-indexed buffer_load_format_x at 220h on USER[0]{0x20}+0x0[]. The native typed view remains unresolved. [Batch 63C](world63c-names.tsv) [verified 14 sites](world63c-verify.tsv) and refreshed eight bodies. The reopened database and eight query copies matched 2b2259ff866fa12285b0947bdbf9b91aa431f02d89bc68bfb59822710bef516a.

World63d reuses the native item bind helpers at 002F4EF0. The mode comes from vertex metadata bits 56 and 57, with the original missing-wrapper return zero. The fast path prepares raw and meshlet views for mode two. The classic path binds the index root, then raw or declared streams for mode one. The caller still owns the draw. Two preflight tests and four staged suites passed.

The live binder progressed to slot 0152h, 192 bytes. Its success check treated the release pointer as a Boolean and invalidated the pass. The native transient owner deliberately returns zero to keep host addresses out of the console segment release table. Only its internal Rust result distinguishes a successful publication from an error. The proxy draw refused the invalidated pass before any stock shader handle dereference.

## Proxy mesh list selection on world63e and world63er

LivePublisher now checks the Rust result from publish_live_constant and preserves the zero release pointer at the ABI. At 001ADCA9 world63e reached mode two with context 10D4B140100, pass FF1DCC3370 and pending record 10C409B08B0. Both normal boots then faulted at 063EF15D in SetTlsContextShUserDataWord, return 001AE176. The read at address eight followed a lookup at +168h outside the 16-byte native pass. The stock fields at +56h, +168h and +178h have no native equivalents in that handle.

The repeat trace at 001ADD34 recorded header 00042C00028B0009 (low 15 bits nine), owner 10A00441860, flags zero at +A4h, base 1817 decimal at +74h, segment zero and shift zero. Owner +80h points to table 10A0046BC50. The primary list at table +50h was 10AA9131380 and the alternate at +78h was 10AAD41C380. The first 16 bytes of the primary list were zero. The selected row was outside that sample.

Capture the full list identity before 001AE14C truncates it. The stock subtraction at 001AE15B left A9131380h. The engine converts to dwords, adds base and segment and sets bit 27, yielding EDI 2A44CBF9h with ESI zero at 001AE171. The setter adds bit 28 and shift bits 29 through 31. Stage 0-2262 tests bit 28 at PC 130h. The current lower_mesh and apply_push_contract force direct selection, so this path needs a GPU list binding.

The following continuation is static. With flags clear, 001AE194 selects table +38h (10AAD402C00) plus 16 times 1817, giving 10AAD409D90. The alternative uses owner +88h plus 16 times segment. The call at 001AE1E2 to 00014620 is currently skipped by block_only_with. Trace both writers and retain their storage generations through the shader and indirect command reads with appropriate Vulkan barriers. Neither boot issued this draw.

Local evidence includes target/ps5-kyty-world63e.log, target/ps5-kyty-world63er.log and target/svtrace/world63er/probes.jsonl. All 234 native geometry tests, ten NGG tests, two installer preflight tests and four staged Unicorn suites passed. [Batch 63E](world63e-names.tsv) [verified 14 sites](world63e-verify.tsv) with 11 renames and refreshed four pseudo-C bodies without fallback. Reopened retail database SHA-256 was 540431c577c7fea5a08caa357ace70f17f97272c62c45855bce79a37a9415254.

## Scheduled proxy culling

World63f, world63g and world63h used the world63e executable and arena with focused probes. The shader changes below were tested separately. The normal startup path still stops at 063EF15D. Reproduce the joins with tools/kyty/trace/probes-world62.txt and the recorded probe names under target/svtrace/world63h/probes.jsonl.

### From the work queue to the draw

The first world63f read of the actual selected dword at 001AE14C found zero at ordinal 1959. Its four argument words were [0, 1, 0, 0]. The same pattern is stored at 09AB2FF0. PrepareProxyDrawTablesAndIndirectArgs at 06497460 broadcasts that template at 06498B57 and handles individual tail rows at 06498BE4. BuildRetailPassDrawItemIndirectArgs at 028C6F37 stores the table in item +80h. For shared rows it atomically adds to table +1Ch at 028C72EF and stores the old value in item +74h. This explains the captured bytes without assuming a successful cull.

The world63g probes stopped at 56 events per site during loading. Extending the trace through the draw in world63h captured 911 preparations and 911 enqueues across job types 83, 84 and 85. The scheduler logs its skip once per callback. The matching job was type 83, phase ID 35, phase object 102DCC67F0. At 014A7DE5 its +760h work pointer was 102DBF3D60 with 1613 items at +196h. At 06498BF1 that work owned table 10A0046CE80 through +158h. At 001ADD34 the same table and both addresses reappeared. The selected row was 3382 with segment zero, list value zero and arguments [0, 1, 0, 0].

| Table field | Captured address | Engine contract |
| --- | --- | --- |
| +38h | 10AAD1ED680 | 6257 argument records of 16 bytes, allocated at 06498B29 |
| +50h | 10AA8F1F780 | 25028 bytes at +60h, one selection dword per argument row |
| +58h | 10AA8F1F700 | Separate 32-byte reservation, indirect dispatch triplet |
| +68h | 10AAD205E00 | 5040 bytes at +70h, capacity for 1260 packed row indices and shifts |
| +78h | 10AAD207200 | Alternate list, unused by this draw |

### GPU producer and consumer

The callback 024A0070 is skipped in the native scheduler. Its original 024A01FE call passes the work and phase ID to 024A0420. A nonzero work count admits the batch. Work +160h holds 16-byte item/source pairs. The record at item +60h receives the shared indirect offset at 024A1862. Preserve full backing identity and row offsets in native code before conversion to storage-relative dwords.

The earlier InstanceCulling segments and the meshlet_culling dispatches must produce real GPU contents. In the async branch, 0634E710 selects passes 12 and 13, mounted stages 5-664 and 5-665. Pass 12 reserves space with an atomic add and marks the list dword with bit 31. Pass 13 consumes the list and the indirect grid at +58h. The scheduler has not executed either branch on this path. The earlier CPU segment planner in startup_instance_culling.rs covers only part of the producer.

Pass 19 at 024A2F60 or 024A2AB0 selects 5-671. The format-42 input at 024A2E2A and the selection view use the same R32_UINT packing as 00936560 case 42. The raw argument buffer remains a storage buffer. Each active lane reads a +68h entry, uses its low 29 bits as a row and high three bits as a shift, clamps the argument count to 131071 and writes the ceiling of count divided by two to that shift. The selection word receives count shifted left 15 and the old low 15 bits when bit 31 was set, otherwise the low field becomes 7FFFh. The push scalars are the map length in dwords and argument stride 16. The workgroup has 64 lanes.

This pass only adjusts mapped rows. The CPU map builder in 024A0420 requires item +A4h bit 3 and a header with low 15 bits equal to one. The captured item had flags zero and header low bits nine. Do not assume pass 19 generates the missing visibility count for this draw. Resolve the earlier item variant and its GPU writes before replacing the draw. Keep the visibility outputs and their generations live through mesh reads and indirect command consumption.

The separate lower_mesh_list_stage entry preserves both branches of stage 0-2262. PC 130h tests bit 28 of user dword 10, PC 144h tests bit 27, and the typed loads at 1E8h and 220h join at 228h. The old matcher expected an unconditional branch directly before the join, so it never matched this stage. With explicit unsigned runtime reflection the unmodified program passed Vulkan 1.3 spirv-val with 15 push dwords, a texel array at binding 3 and a count at binding 9. Its actual runtime array contents and the view indexed by the draw remain unverified. The direct draw route is unchanged.

### Verification

Twelve NGG tests passed. The local mounted stages 5-664 and 5-671 passed Vulkan 1.3 spirv-val with unsigned texel hints scoped by stage ID and code hash. On the RTX 5080 an isolated 5-664 dispatch with first row 15, two rows and counter 16 converted 33 to 80000001h, preserved 80000007h and advanced the counter to 64. The isolated 5-671 run covered all eight shifts, saturation, a partially occupied second workgroup and an untouched out-of-range record. No generated shader payloads are shipped.

With the local dump and package index configured, `cargo test --release --locked -p skylinevice-arena-host --lib startup_sv_pixel_binding:: -- --include-ignored --test-threads=1` passed 18 tests including the mounted `meshlet_culling_finalize_gpu` regression. It checks all 65 active rows, a zero count, the inactive lane and the rest of the allocation. Local results are in target/world63h-mounted-test.log.

[63F labels](world63f-names.tsv) and [verification](world63f-verify.tsv) cover 14 sites, 64 refreshed bodies and one existing header-only fallback at 077DF1A0 (115529 bytes). The reopened database hash was cd99fbb64c8c48a3b831d0391140e9b6a8f5a2c5ecf3dc190cc9360cee1b2530. [63H labels](world63h-names.tsv) and [verification](world63h-verify.tsv) cover another 14 sites and three refreshed bodies. The reopened database hash was 20720cb40468fbed0dea58f5335ff5c7ec0cbb6126f612a0d05f88649c606f0e.

### Scheduled buffer initialization

The [producer contract](../ps5-instance-culling-contract.md) records the table layout and program checks. In world63j job 83, phase 35 published work 102DC4A950 and table 10A0046FFB0 with 1,620 source records, 6,248 argument rows and 1,262 packed map entries. Epoch 1267 recorded a 24,992-byte selection clear. The proxy draw reused the table, argument address 10AAC6BB800 and list address 10AA95EF880. Row 2580 held selection zero and [0,1,0,0] at the CPU probe. The later fault remained a write at address 8 in 063EF15D. Recording a native transfer does not prove execution or a change to the original CPU buffers.

The declaration at 02996EE2 retained all five InstanceCulling techniques. The first run nevertheless reported an unowned effect for 10A6BFEF0F0 because the diagnostic consulted the separate pass-table registry. The corrected lookup takes the retained readiness from the declaring registry with image, name and pointer checked together. The mounted effect has six variations per technique. Select through the technique range because different variations can share a stage.

[63I labels](world63i-names.tsv) and [verification](world63i-verify.tsv) cover 22 sites and seven refreshed bodies. Reopened database SHA-256 was 8fd0dc64741f579809747c6daeb48268f1496f17d630b9d0222f5bba35d68e7c. [63J labels](world63j-names.tsv) and [verification](world63j-verify.tsv) cover both queues for passes 10 and 11. All 15 sites passed the fresh reopen, including three preserved names with new comments. Reopened SHA-256 was d13a817790d26064c75c64962b9d7010cdd1974bdaf73b682fffbd46ce92c877.

World63k passed 15 focused tests, the staged build and four staged execution suites. The boundary census still lists 33 open job 62 edges. The normal windowed boot recorded vkCmdUpdateBuffer [0,1,1] and vkCmdFillBuffer 24,904 bytes in epoch 1293 for job 83, phase 35. The producer and draw share table 10A0046C8C0, args 10AAD80F480 and list 10AA953FC00. The native publication has 6,226 argument rows and 1,262 map entries. CPU probe row 1742 was still zero with [0,1,0,0] before the same 063EF15D fault.

| Technique | Variation | Mounted CS | Phase 35 items |
|---|---|---|---|
| 0 | 0 | 619 | 672 |
| 1 | 0 | 624 | 284 |
| 1 | 1 | 625 | 186 |
| 3 | 0 | 634 | 151 |
| 2 | 0 | 629 | 109 |
| 4 | 0 | 639 | 14 |
| 0 | 2 | 621 | 193 |

All 1,609 items resolved. The first publications for phases 21 and 22 also resolved every group. The two existing planner variants cover just 823 of those phase 35 items. The next implementation needs the common resource inputs and per-variant differences for all seven programs before consuming the GPU output in the proxy path. The scheduler still reports incomplete work. Logs are local under target/ps5-kyty-world63k.log.err and target/svtrace/world63k. The 63J refresh regenerated seven full pseudo-C bodies with no fallback and refreshed all eight query copies.

### Native culling work list

World63m passed 21 focused tests, the release stage gate and four staged execution suites. The census reported 33 open job 62 edges. The first publication of each phase showed work +19Ch equal to zero. This supports the fresh-table premise in the [group traversal](../ps5-instance-culling-contract.md#group-and-work-list-order). Local logs are target/ps5-kyty-world63m.log.err and target/svtrace/world63m/probes.jsonl.

| Phase | Records | Groups | Capacity | Uploaded indices | Planned segments |
|---|---|---|---|---|---|
| 35 | 1605 | 7 | 32768 | 7843 | 8 |
| 21 | 139 | 2 | 8192 | 147 | 2 |
| 22 | 484 | 5 | 0 | 687 | 5 |

Phase 35 crossed capacity once. Phase 22 had nonempty work with zero total charge. Job 83 used work 102DCB5AA0, table 10A1506CAF0, args 10AAC90E700 and list 10AA863F000. Epoch 1321 recorded dispatch setup and a 24,872-byte clear. The proxy draw matched all three table and buffer addresses, with CPU row 3017 still zero and [0,1,0,0]. The write to address 8 at 063EF15D persists. No instance compute dispatch or dependent draw has been recorded. The next step is resolving the list indices to native source records and the resources those records reference.

[63M labels](world63m-names.tsv) and [verification](world63m-verify.tsv) cover 14 renames and three preserved names, all with verified comments. All three affected pseudo-C bodies regenerated without fallback. The canonical reopen and eight refreshed query copies have SHA-256 e7985a5b81fb81803f3e737d26b8f4546718cd994312e5ad70fbc79c01d99c13.

### Instance source acquisition

The [native record layout](../ps5-instance-culling-contract.md#indexed-instance-inputs) separates CPU arrays from structured resources and preserves the work-list indices across shader groups. World63n passed 23 tests and the release stage gate, then four staged suites and the boundary census ran before normal startup. Job 62 still had 33 open edges.

| Phase | Rows | Direct arrays | Resource references | Absent | CPU bytes uploaded |
|---|---|---|---|---|---|
| 35 | 1609 | 420 | 1189 | 0 | 1386624 |
| 21 | 139 | 0 | 139 | 0 | 0 |
| 22 | 479 | 126 | 353 | 0 | 897536 |

In world63n epoch 1273, job 83 used work 102DC8E220 and table 10A1506A690. The proxy draw matched that table, args 10AAC8FEA00 and list 10AA862F580. CPU row 244 held selection zero and [0,1,0,0]. The same setter fault at 063EF15D followed. No GPU dispatch is inferred from these uploads. The counts come from the first observed publication per phase in target/ps5-kyty-world63n.log.err. Draw correlation uses target/svtrace/world63n/probes.jsonl.

[63N labels](world63n-names.tsv) and [verification](world63n-verify.tsv) cover 12 renames and one existing name with a new comment. The corrected trial distinguished the owner's +68h counts from the shared +68h map before canonical application. Both affected bodies regenerated in full. Reopened database and eight query copies have SHA-256 aedc05dd0a42acdbad8c8bedc3844f7af7b7fb730de4b778e084a6f52afcca61.

World63o passed 24 focused tests and the release stage gate. Four staged suites passed and the census still reported 33 open job 62 edges. The normal boot acquired all 1,681 structured references from the first publications of the three phases. These counts describe references, which can reuse an allocation. Each lease is retained in the frame-owned storage. No missing views were substituted.

| Phase | Rows | Direct arrays | CPU bytes | Leased / requested | Work indices | Segments |
|---|---|---|---|---|---|---|
| 35 | 1615 | 426 | 1393280 | 1189 / 1189 | 7854 | 8 |
| 21 | 139 | 0 | 0 | 139 / 139 | 147 | 2 |
| 22 | 483 | 130 | 897920 | 353 / 353 | 686 | 5 |

At epoch 1313 job 83 used work 102DEB3D80, table 10A0046DBD0, args 10AAC63CA80 and selection list 10AA956EF80. The 25,004-byte clear and dispatch initialization were recorded. CPU row 860 still had zero selection and [0,1,0,0] before the write to address 8 at 063EF15D. See target/ps5-kyty-world63o.log.err and target/svtrace/world63o/probes.jsonl. Native input capture is verified. Shader use, auxiliary list resources, completion of GPU writes and the proxy draw remain unverified.

[63O labels](world63o-names.tsv) and [verification](world63o-verify.tsv) cover 22 sites in 028C6E80. The canonical reopen verified all names and comments at SHA-256 58cc8cd645c806865107f164fd54d535775fba4abcb4c1ffe077219331a0f7a6.
The 028C6E80 pseudo-C body regenerated without fallback and all eight read-only query copies matched the reopened database.

### Mesh lists and phase inputs

World63p passed 27 culling tests and two initialized-view bounds tests. The release gate and four staged execution suites passed, with 33 job 62 census edges open. In a normal boot, phase 35 published 694 count entries and 3,307 triples. The first lookup of root 1086169C510 and alias 1086169C550 failed in the structured factory registry. That registry resolved zero of 1,795 mesh views in phase 35 and zero of 317 in phase 21. Phase 22 had 14 counts and 1,672 triples with no detailed resources. The placement path through 01357CF0 uses the separate raw-view pool, consistent with the meshlet reader in native_geometry/mesh_route.rs.

Job 83 and the failing proxy shared table 10A1506CDD0. CPU row 1908 held zero selection and [0,1,0,0] before the same 063EF15D fault. See target/ps5-kyty-world63p.log.err and target/svtrace/world63p/probes.jsonl.

[63P names](world63p-names.tsv) and [verification](world63p-verify.tsv) cover 20 sites, two refreshed bodies and eight query copies. Reopened database SHA-256 was c6201872670558eaa9355b89857258757e87c0cb44ca43f997bd9a45f4a7b79b. [63Q names](world63q-names.tsv) and [verification](world63q-verify.tsv) cover the phase producer, fallback and placed view alias. The fresh reopen verified 18 sites at SHA-256 27f5ced070e69faee85b73504cfc80196086c819624778f0f72bdb0279456521.

The 63Q export verified 17 new names and 18 comments. Seven pseudo-C bodies regenerated with no fallback and eight query copies matched the reopened database.

World63q passed 29 focused culling tests, the release stage gate and four staged execution suites. The boundary census still reported 33 open job 62 edges. The first publications in the normal boot used the placed raw-view pool for mesh roots and the separate structured factory for source arrays. All requested mesh views were leased, with the original root identity, range, generation and initialized prefix checked. No item exceeded its capacity. Worker and shared constants were present for all three phases without fallback. Each image pair below records whether the two original T32 slots were nonzero. This does not prove a native image binding.

| Phase | Records | Count entries | Triples | Mesh views | Worker slots | Shared slots |
|---|---|---|---|---|---|---|
| 35 | 1616 | 694 | 3321 | 1810 / 1810 | both | both |
| 21 | 139 | 0 | 900 | 317 / 317 | neither | both |
| 22 | 480 | 14 | 1670 | 0 / 0 | first | both |

The shader inputs need the original image choice before descriptor conversion. 064488CF passes the phase ID to 066FFB80. The phase 35 path selects bank zero and the whole companion. The phase 21 path selects the default image. The phase 22 choice depends on runtime state. Capture those identities at 064488ED, 06448A04 and 06448A2B. Keep legacy indices out of native buffers.

Job 83 used work 102DC9B1A0 and table 10A0046CFC0, matching the draw's arguments 10AAB6CD100 and list 10AA85FF800. The CPU probe still saw selection zero and [0,1,0,0] in row 136 before the write to address 8 at 063EF15D. No GPU culling dispatch or rendered world frame has been verified. Local evidence is in target/ps5-kyty-world63q.log.err and target/svtrace/world63q/probes.jsonl.

### Phase image capture

World63r intercepted the selected objects at 064488FA and 06448A08. The normal boot established all three primary routes. The shared input selected the same bank-zero view as phase 35. A zero legacy slot in phase 21 still corresponded to a live native default image.

| Phase | Route | Primary backing | Generations, backing / view | Vulkan format | Mips |
|---|---|---|---|---|---|
| 35 | 0 | 10055D9080 | 67 / 68 | R32_SFLOAT | 7 |
| 21 | 2 | 1001A2AD00 | 1 / 2 | R8G8B8A8_UNORM | 1 |
| 22 | 1 | 10055D9200 | 73 / 74 | R32_SFLOAT | 7 |

The companion record 10173F3660 rejected 10173C36E0 as its backing. 01BC7B3C stores the wrapper there. 01BC7B43 loads its +8h backing and 01BC7B47 loads that object's +28h whole view. The corrected owner checks this backing and each primary object explicitly. The [producer contract](../ps5-instance-culling-contract.md#phase-image-ownership) describes retention and the separate content dependency.

Job 83 and the proxy draw shared table 10A0046F820. Row 1446 remained at zero and [0,1,0,0] before the same 063EF15D write fault. Local evidence is in target/ps5-kyty-world63r.log.err and target/svtrace/world63r/probes.jsonl.

World63s repeated normal startup with the wrapper correction. All three primary routes resolved. Phase 35 and all three shared inputs retained the same R32_SFLOAT pair. The primary at 10055D9380 covered seven mips, generations 69/70. The companion record 10175AC560 resolved to backing 10175AC500 covering nine mips, generations 137/138. This confirms identity and retention only. GPU contents and visibility remain open.

Job 83 prepared 1,622 records for 6,269 rows on table 10A0046D7D0. The draw reused that table, argument address 10AAB9FAE00 and list 10AA8930100. CPU row 2833 still held selection zero and [0,1,0,0]. The title faulted writing address 8 at 063EF15D. The next producer work includes the [optional item bitset](../ps5-instance-culling-contract.md#optional-per-instance-bitset) and the remaining item fields before dispatch. Local evidence is in target/ps5-kyty-world63s.log.err, target/svtrace/world63s/probes.jsonl and target/world63s-sf.log. The Scaleform transition fixture passed with edge alpha 255 and 128.

### Culling item storage

World63t captured [item constants, masks and rows](../ps5-instance-culling-contract.md#per-item-constants-and-rows). Phase 35 supplied 1,613 records, 873 masks totaling 5,756 bytes after deduplication, 225,820 constant bytes and 149,784 bytes for 6,241 rows. Table 10A1506B030 reached proxy row 1636. The 39 focused tests passed.

World63u added native storage for [lane outputs](../ps5-instance-culling-contract.md#lane-output-addresses). Each slot is a byte offset into the native allocation or 0xFFFFFFFF. The CPU builder preserves exact aliases and rejects conflicting overlapping ranges for the native operation. Here are the first published batches.

| Phase | Records | Masks | Constants in bytes | Row bytes | Present outputs / slots | Output bytes |
|---|---|---|---|---|---|---|
| 35 | 1623 | 883 | 227220 | 150576 | 1874 / 8115 | 1485888 |
| 21 | 139 | 4 | 19460 | 28152 | 72 / 695 | 4912 |
| 22 | 483 | 240 | 67620 | 201864 | 483 / 2415 | 305008 |

Job 83 and the draw shared table 10A00470B70, args 10AABCBAF80 and list 10AA8BEE480. Both boots still saw selection zero and [0,1,0,0] in the CPU probe before 063EF15D wrote to address 8. World63u used row 1637. All 43 focused tests passed. Each boot followed five staged suites and a census with 33 open job 62 edges. See target/ps5-kyty-world63t.log.err, target/ps5-kyty-world63u.log.err and the corresponding target/svtrace probe logs.

### Mounted compute pipeline check

The local transformer lowered all seven mounted stages with 64 by 1 by 1 workgroups. The first offscreen probe used the transformer's default FP32 flush setting. The validation layer rejected DenormFlushToZero 32. The RTX 5080 reports shaderDenormFlushToZeroFloat32 false. The windowed renderer already queries this before lowering. Repeating that query in the probe produced seven modules that passed spirv-val for Vulkan 1.3 and created compute pipelines with Khronos validation enabled and no reported errors. The test used layout capacities of 2048 structured buffers and four images. These are test capacities only. No descriptors were populated and no culling dispatch ran.

| CS | Descriptor bindings | Push dwords | Structured array / strides | Sampled array / count | Writable USER[2]+1150h load PC |
|---|---|---|---|---|---|
| 619 | 12 | 9 | 2 / 10 | 4 / 11 | 2138h |
| 621 | 8 | 9 | 2 / 7 | absent | 4CCh |
| 624 | 16 | 10 | 2 / 14 | 6 / 15 | 2580h |
| 625 | 16 | 10 | 2 / 14 | 6 / 15 | 2278h |
| 629 | 14 | 7 | 2 / 12 | 9 / 13 | 1FDCh |
| 634 | 15 | 9 | 3 / 13 | 9 / 14 | 1Ch |
| 639 | 14 | 7 | 2 / 12 | 9 / 13 | 1F98h |

CS621 uses s64 through s67 for the same writable buffer at PCs 5FCh, 6E8h and 70Ch. These respectively update the 24-byte row at +4h, the 16-byte indirect argument row and the lane output. This ties three separate engine products to one writable binding. The read-only item and work list also need native byte offsets before dispatch. Local evidence is in target/world63u-stage.txt and target/world63u-gpu2.log. Shader payloads and variants stay local.

### Unified culling writes

World63v recorded a copy into [one device-local buffer](../ps5-instance-culling-contract.md#writable-culling-storage) for phase 35, table 10A0046CE50, epoch 1467. The 6,242 argument and item rows account for 99,872 and 149,808 bytes. Their sum exactly matches the recorded copy length of 249,680 bytes. The 1,484,340-byte lane region starts there and ends at the 1,734,020-byte allocation boundary. The 1,613 input records account for 225,820 constant bytes and 12,904 span bytes. All 1,189 requested source leases resolved.

Job 83 and the proxy draw shared work 102DBF3A00 through the table, args 10AAB71D800 and list 10AA864F900. The CPU probe still saw zero and [0,1,0,0] in row 2403 before the write to address 8 at 063EF15D. Recording the prefix copy proves neither execution nor GPU culling. Next, translate the read-only work list and item references to native byte offsets, supply the remaining stage bindings and establish producer visibility before dispatch.

All 46 focused tests and five staged suites passed. The preboot census counted 33 open job 62 edges. See target/ps5-kyty-world63v.log.err and target/svtrace/world63v/probes.jsonl. [IDA names](world63t-names.tsv) and the [reopen check](world63t-verify.tsv) cover 15 new names and three preserved names with updated comments. The affected pseudo-C body regenerated without fallback. All eight query copies verified at 3eedec1fc6b8e9ce45a686d3149cb35edf5d0fdbd9d7f61be4610e9970a21a8b.

### Read-only culling upload

World63w replaced the separate per-field uploads with the [native item table and byte-offset work list](../ps5-instance-culling-contract.md#read-only-item-data-and-work-lists). All three observed batches passed independent section-size checks against the source, mask and mesh summaries. The structured descriptor count includes slot zero for the read-only buffer. View and descriptor counts describe retained resources awaiting binding.

| Phase | Records | List dwords | Read-only bytes | Sampled views | Buffer descriptors |
|---|---|---|---|---|---|
| 35 | 1616 | 7850 | 1803208 | 2 | 1190 |
| 21 | 140 | 148 | 46344 | 3 | 140 |
| 22 | 480 | 683 | 1030316 | 3 | 354 |

The original pipeline fixture enabled storage-buffer nonuniform indexing independently of the live device. Repeating the probe without that feature reproduced VUID-VkShaderModuleCreateInfo-pCode-08740 on all seven programs. Enabling only shaderStorageBufferArrayNonUniformIndexing in that comparison removed the errors. The device now enables it when supported. The normal boot logged true. See target/world63w-gpu2.log and target/world63w-gpu3.log.

Job 83 and the proxy draw used table 10A1506F620, arguments 10AAB43CF00 and list 10AA836FA00. Row 2933 still had zero selection and [0,1,0,0] on the CPU before the write to address 8 at 063EF15D. There was no live culling dispatch. The build passed 56 culling tests, the independent Vulkan feature test and five staged suites. The census reported 33 open job 62 edges. See target/ps5-kyty-world63w.log.err and target/svtrace/world63w/probes.jsonl.

The [16 new names](world63w-names.tsv) passed [canonical reopen verification](world63w-verify.tsv). The affected function regenerated with no pseudo-C fallback. All eight query slots verified at 5f76c5f76302197e7eff6deaf8ae98d8e9cee90a557b70f7afce40f92267720a.

### CS621 descriptor preparation

World63x used the same pipeline creation and descriptor writes for the mounted offscreen GPU test and the live callback. The test checks the entire buffer contents after each dispatch. Moving the first argument row to three distinguished the [dispatch counter from selection](../ps5-instance-culling-contract.md#mounted-cs621-bindings). All 60 culling tests passed, including Vulkan readback on the RTX 5080. No validation errors appeared in target/world63x-test.log. Five staged suites passed and the census still reported 33 open job 62 edges.

| Phase | Observed group order | CS621 result |
|---|---|---|
| 35 | 619, 624, 625, 634, 629, 639, 621 | 391 workgroups over two segments. Both descriptor sets retained with 1,187 source descriptors each. |
| 21 | 624, 619 | No CS621 group. |
| 22 | 619, 624, 625, 629, 621 | 296 workgroups in one segment. Zero work-record capacity leaves binding 6 unavailable. |

All three read-only layouts matched the source sizes after separating interleaved log records by table. No live dispatch was recorded. CS621 runs last in both applicable phases. Earlier groups and the capacity flush must preserve shared counter and selection state. For phase 22, establish whether any item reaches the work-record store before choosing a binding strategy.

The job 83 enqueue and proxy draw shared table 10A1506A2E0, arguments 10AABF0FD80 and list 10AA8E3FE80. CPU row 2605 retained selection zero and [0,1,0,0]. The title stopped on the write to address 8 at 063EF15D. See target/ps5-kyty-world63x.log.err, target/ps5-kyty-world63x.log and target/svtrace/world63x/probes.jsonl.

The [seven new names and eight comments](world63x-names.tsv) passed [canonical reopen verification](world63x-verify.tsv). The producer pseudo-C body regenerated without fallback. All eight query copies verified at 44eca404d4526694dcdb8ef4053a3defbfb1f4fdaf628e5634cf361f11cdc7fc.

### Simple mesh triples and zero capacity

World63y resolved the phase 22 descriptor issue. The [mounted control-flow check](../../../crates/skylinevice-arena-host/examples/culling_work_stores.rs) verified the [zero-ID paths](../ps5-instance-culling-contract.md#zero-work-record-capacity) on all four work-record writers. Reproduce with the mounted dump and index configured via `cargo run --release --locked -p skylinevice-arena-host --example culling_work_stores`. All 92 stores were reachable in the unrestricted graphs. None remained reachable when each triple ID was zero.

| Phase | Table | CS621 groups | Segments | Triples in batch | Work-record binding |
|---|---|---|---|---|---|
| 35 | 10A0046D710 | 391 | 2 | 3336 | Real allocation |
| 22 | 10A00424180 | 297 | 1 | 1685 | Unwritten after checking every triple |

Both layouts were retained in the normal boot. All three read-only batches matched their calculated sizes. The proxy draw used the same table, arguments 10AAC0BA980 and list 10AA8FF0200 as job 83. CPU row 2560 remained at zero selection and [0,1,0,0] before the write to address 8 at 063EF15D. There was no live culling dispatch. See target/ps5-kyty-world63y.log.err, target/ps5-kyty-world63y.log and target/svtrace/world63y/probes.jsonl.

All 62 focused tests passed including the simple, simple with binding 6 omitted, and detailed GPU cases on the RTX 5080. No validation errors appeared in target/world63y-test.log. The five staged suites passed and the census still reported 33 open job 62 edges.

CS619 is first in phase 35. Its hash 81cef02d99e11681 selects a 12-binding layout. Binding 3 follows USER[4]+50h at shader PC 3F0h. The indirect loads include four dwords at +A0h (3FCh) and 16 at +160h (C64h). Binding 5 follows USER[2]+100h at A24h. Reads at E90h and EA4h use +8h and +10h near the image extent query at E9Ch. These offsets constrain the search for the engine constants. Their identity and the sampled images' write-to-read dependencies still need verification.

The [world63y annotations](world63y-names.tsv) passed [reopen verification](world63y-verify.tsv) at all ten sites. The named 028C6E80 body regenerated without fallback. All eight query copies verified at 0a699ee5880daa86e6d3db1607d19851aaf36ad063e4b440789f19d5e28e4fff.

### Depth parameters and projection

World63z used the world63y build with additional probes. The [mounted side-table audit](../../../crates/skylinevice-arena-host/examples/culling_work_stores.rs) verified both keys for all four work writers. CS619 binding 3 is the camera projection block and binding 5 is the [depth pyramid parameter record](../ps5-instance-culling-contract.md#depth-pyramid-parameters). A declaration alone does not establish a shader read.

Both probes installed at 009331C0 and 009333AB. Neither fired. All 621 observed enqueues had a zero parameter pointer at 0B3EFDD0. The final job 83 used mip shell 1001423E80, semantic B4 and scheduler indices 0 and 0. Across the run both scheduler indices alternated together between zero and one. Table 10A0046C340 reached draw row 1656 with zero selection and [0,1,0,0]. The same host write at 063EF15D stopped the title. See target/svtrace/world63z/probes.jsonl and target/ps5-kyty-world63z.log.

All [15 world63z names](world63z-names.tsv) passed [canonical reopen verification](world63z-verify.tsv). All 23 affected pseudo-C bodies regenerated without fallback. All eight query copies verified at 334d7eb4472afc05f946fc2a35352b1b8a20a31e78fb2494504fc85fed5e4f97. For world63y and world63z the canonical database files differed in raw hash from the rehearsals. Both batches had byte-identical result JSON and verification TSVs between rehearsal and canonical runs. The exported names and comments were checked against the reopened databases.

### Native depth parameter upload

World64a retained one 20-byte storage buffer per batch for CS619 binding 5. Jobs 83, 84 and 85 selected row zero and mip entry 10055D9300 with extent 128 × 72. At enqueue the independent probe read pair bits 461C40003E19999A and scale 38D1B7E6. The native pair (0.15, 10000.0), scale 0.0001000015 and product 0.15000226 matched those inputs and the two-step float32 calculation bit for bit. Both source rows had identical values in the final phase 35 enqueue. The synthetic tests distinguish row selection, stamp wraparound and multiplication order. No shader consumed this upload in the boot.

The three read-only layouts passed size checks. Both CS621 descriptor modes were retained. All 65 culling tests and five staged suites passed, with 33 job 62 edges still open. Job 83 and the proxy draw shared table 10A0046CC30, arguments 10AABEAE700 and list 10AA8DDF580. CPU row 1460 still held zero selection and [0,1,0,0] before the write to address 8 at 063EF15D. See target/world64a-test.log, target/svtrace/world64a/probes.jsonl and target/ps5-kyty-world64a.log(.err).

### Culling projection and sampled descriptors

World64b captured [camera inputs](../ps5-instance-culling-contract.md#culling-camera-projection) at the title enqueue and independently rebuilt each 480-byte projection. All three native upload hashes matched. Phase 22 used bank one with parity zero and worker flags 2. All three cameras used mode 1.

| Phase | Selected camera | Projection FNV-1a | CS619 groups | Descriptor result |
|---|---|---|---|---|
| 35 | 102DCBEFB0 | FA586C7A097B2FAA | 725 | Retained with work records |
| 21 | 102DCAAB00 | FE266BCACB6D2E99 | 3 | Route 2 primary R8G8B8A8_UNORM rejected |
| 22 | 90BE8C500 | D984E84F48C61A39 | 132 | Retained without work records |

Both CS619 layouts passed offscreen descriptor validation with an R32 float view. CS621 readback and all 68 culling tests passed, as did five staged suites. The 33 open job 62 edges remained. Job 83 and draw row 1024 shared table 10A0046DDA0. The CPU arguments were still [0,1,0,0] with zero selection when the title stopped at 063EF15D. Neither shader dispatched live.

The [19 camera annotations](world64b-names.tsv) passed [canonical reopen verification](world64b-verify.tsv). The refresh produced 75 pseudo-C bodies including 024A0420 and 003ECF30. Two existing header-only files stayed header-only. Hex-Rays returned no body for 0009B250 and the exporter skipped the 139,209-byte 0369E590. Both reference the newly named bank parity. All eight query slots verified at 2bc5e2d57cb284554c6739c490541b6d6b43b073377dc3225eb79b207a1d32e6.

### Depth image readiness

World64c retained CS619 descriptors in phases 35, 21 and 22 for 724, 3 and 128 groups respectively. The default route at 064488FA selected the original RGBA8 UNORM primary. It can supply a float sampled image. The format check now accepts that choice on route 2 only. The other routes and companion still require R32 float. The [camera verifier](../../../tools/kyty/trace/check_cull_projection.py) matched all three projection hashes in both boots, including a changed phase 22 projection. Use the [enqueue probe](../../../tools/kyty/trace/probes-cull-projection.txt) in place of the shorter proxy_cull_enqueue line. Run `py -3.12 tools/kyty/trace/check_cull_projection.py --prefix world64c` from the repository root.

| Backing | Role | Mips | Last uniform access | Upload evidence |
|---|---|---|---|---|
| 10055D9300 | Bank 0 primary | 7 | All transfer, shader read-only layout | CPU lock frame 2399, queue 1 point 40542 |
| 10055D9500 | Bank 1 primary | 7 | All transfer, shader read-only layout | CPU lock frame 2399, queue 1 point 40539 |
| 1001A2AD00 | Route 2 default | 1 | All transfer, shader read-only layout | No matching initial or CPU-lock receipt |
| 101746BA80 | Companion | 9 | Clear, transfer destination layout | No matching initial or CPU-lock receipt |

The CPU-lock receipts identify a successful submission for the matching generation. Relocking invalidates them. A late submission cannot revive an earlier snapshot. The tracker can represent an entire image with one cell until dimensions are set, so a single displayed run of length one did not imply that only mip zero had been written. The new uniform access query rejects mixed and partial state.

Job 66 at 0134EF90 was skipped with argument 102DCAA7F0, the same phase object as job 83. Its conditional call at 0134F03E to 01352640 is a candidate for the missing pyramid work. The observed skip does not establish whether the title needs that output from this frame or a previous frame. Check the phase gate, actual source depth, destination mips and frame order before recording this operation. Transitioning a cleared target alone cannot demonstrate that the pyramid was built.

Job 83 and the proxy draw shared table 10A0046B000, arguments 10AAC5AB300 and list 10AA94E1B80. Row 1153 still had zero selection and [0,1,0,0] before the write to address 8 at 063EF15D. There was no live culling dispatch. All 69 culling tests, four receipt and tracker tests and five staged suites passed. No Vulkan validation errors appeared in the test log. The census reported 33 job 62 edges open. See target/world64c-test.log, target/world64c-prim.log, target/svtrace/world64c/probes.jsonl and target/ps5-kyty-world64c.log(.err).

### Depth pyramid jobs and mounted passes

In world64d the scheduler enqueued jobs 65 and 66 for phase 35 310 times each. Both had flags 429601FF on 253 records and 4296017F on 57. Both values satisfy the local tests at 02E35B87, 02E369DF and 0134EFC4. The first skip messages for phase 102DD02F90 appear in order 65, 83, 66. Neither skipped body called 01352640. Enqueue flags alone cannot establish the complete path through job 65 or a frame dependency.

Job 65 selects scene attachment 5 as depth before its conditional call at 02E36A5C. Job 66 calls at 0134F03E with selector zero. The first input is the sampled record at +28h of the backing reached through [0BF1A428]+8. The output backing through [0B3EFC98]+8 was 10175B8680, also the CS619 companion. Both probes consistently read 1280x720 to 512x256 with nine mips. The mounted effect uses selectors 0 and 1 while the native declaration leaves the legacy effect pointer zero.

| Output mips | Sampled input | Technique and variation | Mounted CS and code FNV-1a | Groups |
| --- | --- | --- | --- | --- |
| 0–3 in job 65 | scene and rotating depth | 1.8 | 329 a847952deb64c052 | 64 x 32 x 1 |
| 0–3 in job 66 | scene depth | 0.8 | 316 b603f2eb5b521b5b | 64 x 32 x 1 |
| 4–7 | mip 3 | 0.3 | 311 2c9370749db198c5 | 4 x 2 x 1 |
| 8 | mip 7 | 0.0 | 308 cd68e11595d56242 | 1 x 1 x 1 |

01352702 uses binary32 reciprocal multiplication followed by ceil and a 2..4 clamp per axis. The first variation is 3*x+y-4. The four scalar words are inverse destination xy and inverse source xy. At 01352EE3 the continuation clears all four words and replaces only the first two with the inverse extent of the first output level. The continuation always uses the default technique and variation min(4,remaining)-1. At 01352F4A it reads 0B3EFCB0[level-1]. The four storage slots map consecutive entries at 0B3EFD30 to USER[2] offsets 50h, 90h, 30h and 70h by semantic, with unused tail slots cleared.

CS329 additionally consumes USER[0] offsets 0 and 10h (CA14DCC1 and AFC3CADE, see 009331C0). The common source uses USER[2]+10h (31F53313). The helper at 026002B0 checks access to the rotating shell entry and supplies a 16-byte CAD86F76 buffer at USER[2]+0. Its first call passes destination xy and source xy. Later calls pass shifted destination xy and original destination xy. All four stages lowered from the local FXDB with 8 x 8 x 1 workgroups. See target/world64d-side.log, target/svtrace/world64d/probes.jsonl and the [verified IDA names](world64d-verify.tsv).

In world64e the first matching skipped job 65, culling job 83 and job 66 shared phase 102DCB27F0, with flags 778001FF at both depth boundaries. The native candidate plans resolved the four hashes above in the expected order. Job 65 selected rotating entry 10055D9300 with CA14DCC1 words 80 48 3E19999A 461C4000 3E199A31 (hex). Phase 35 CS619 used that same entry and pyramid 1014467480. The latter was still in TRANSFER_DST_OPTIMAL with CLEAR / TRANSFER_WRITE. Job 66 came after that read preparation. First-observation logs establish this order for these records only. Neither candidate executes the job. Verify the scene depth writes inside job 65 before using this source for reduction.

The final job 83 and proxy draw both used table 10A0046D7A0, args 10AAC0FBC00 and list 10AA7E31080. Row 3267 still selected zero with arguments [0,1,0,0]. The title wrote to address 8 at 063EF15D. All 72 focused tests including the mounted CS621 readback and three new pyramid tests passed. Five staging suites passed and 33 job 62 edges remain open. Local evidence includes target/world64e-test.log, target/svtrace/world64e/probes.jsonl and target/ps5-kyty-world64e.log(.err). [Extent helper verification](world64e-verify.tsv) covers eight more entries. The canonical and trial database files had different hashes for this second batch, with identical per-address verification tables. The large 0369E590 caller remains header-only after an explicit Hex-Rays retry.

### Job 65 list selection before the depth pyramid

The job starts by resetting each populated slot in MeshletCullingWorkItemQueue8. At 02E335E7 the pass pointer adds 1B0h, or 18 rows of 24 bytes. Mounted meshlet_culling technique 0 pass 18 resolved CS670 with FNV-1a 073388E2B32D24CD. Side 6 class C offset 0 uses semantic 87DA428F. The five instructions load a descriptor and store one zero component at element zero. The dispatch at 02E356B5 has one group and one thread. 025D4578 and 025D46C3 publish the first two views. The second follows a one-element, four-byte backing creation at 025D467B. This is separate from the table +58h dispatch setup. The mounted ISA evidence is local at target/world64f-side.log.

02E35CB1 selects the scene depth target after dropping color targets. The optional rectangle requires configuration byte 0BF6DF00 zero and word 0BF6DF10 equal to 01FFh. World64d read 00FFh. The world lists depend independently on the low three phase bits. 02E364D8 sets the thread selector to 3, so each AF2A0 list has preparation with required pass bit 8 and execution with the original mask. 02E369C2 restores the previous selector. The phase record is loaded at WorldPhaseRecordTable + signed bank * 548h + phase slot * 18h + 210h. The bank is at 0E6B6FEC and the slot is phase +0Ch.

| Phase flag | Header offset in bytes | Dispatch site |
| --- | --- | --- |
| 2 | 360 | 02E366D9 |
| 4 | 320 | 02E367E9 |
| 1 | 400 | 02E368F9 |

The call uses kind 0, view 1, queue view from the render queue, input 1 and slice -1. The native list iterator applies class bit 4. Predicate 06456BA0 rejects byte 6 or 27 at proxy +138h. The new job-local CPU sink tracks scissor transitions and selected proxies without invoking guest render callbacks or claiming GPU work. It retains no title pointers beyond the call. [Job 65 names](world64f-names.tsv) and [verification](world64f-verify.tsv) cover 15 entries. All 17 affected pseudo-C bodies regenerated.

World64f passed 112 focused tests and five staging suites. It hit the earlier mask failure before job 65 could be checked. Probe sequence 1209 at 02588A20 showed HAL 1115B73350, flags 042Fh, one target and null context. Sequence 1210 at 02588ACE showed stack end 11166E4760. The fault at 02588AD5 read address 12510h. See target/svtrace/world64f/probes.jsonl and target/ps5-kyty-world64f.log.

### Scaleform mask depth and mode

For a null HAL context the reads at 02588ACE and 025896FD now select the depth record from the retained top target. The original classification code receives RCX at 02588ADC or RDX at 0258970B. The top entry is 340h bytes before the stack end in RDI or the refreshed end in RAX. Its RT points at the holder at +18h and the holder retains the depth record at +28h. Missing links still yield a null record for stock provisioning. Neither read changes the precleared capability byte. When the HAL context is live the original +12510h load still runs.

08CF7C50 handles a changed mode and stencil reference. The native path updates HAL +1F8h and +1FCh and the active ordered UI child state. A matching pair leaves the current state intact. The depth ID comes from +9F54h indexed by mode. Only a change of class in the 36-byte table at 09EC3B60 refreshes the color ID. Special modes selected by 9Ch use entry 40. Other modes use +20Ch with a 20-entry offset when +210h is set. This covers the common setter, including 02588FF8 and 02589197. Inline state writes, rectangle submission, offscreen mask capture and pop still need independent validation.

The two new staged Unicorn tests exercised live and null contexts, a refresh after rebind, missing links and register preservation. The first Rust run used an older symbol file without ScaleformMaskModeRows. Regenerating it from the current installer table produced the same SHA-256 as the staged sidecar. All 134 focused tests passed with that file. See target/world64g-retest.log. The [IDA batch](world64g-names.tsv) verified 13 new names and two existing names with additional comments. All ten affected pseudo-C bodies regenerated.

### World64g normal startup

Seven staged suites passed, then normal startup reached the 063EF15D write to address 8. This run did not emit mask_begin or mask_depth. It verifies integration with normal startup but gives no live result for the intermittent mask path. The earlier turquoise gradient was a separate VS54 issue.

All 289 job 65 enqueue probes showed only slots 0 and 1 populated in the eight meshlet counter views (10187ED140 and 10187ED0C0), blend 0025h, depth state 000Bh and raster 0. Phase 102DC827F0 had flags 778001FF at the job boundary. The first CPU observations were as follows.

| Offset | Loaded in each traversal | Selected for preparation | Selected for execution | First proxy |
| --- | --- | --- | --- | --- |
| 360 | 3 | 2 | 3 | 1034D9F990 |
| 320 | 234 | 0 | 191 | 10313FA1A0 |
| 400 | 0 | 0 | 0 | none |

The first selected proxy in both nonempty lists had byte +138h equal to 26 and vptr 0A1B86D8. The [existing relocation map](../world-draw-path/E2.tsv) identifies slot +30h as ProxyDrawTransformPair (0634FD60). Slots +80h and +88h identify ProxyPublishPreDrawState and ProxyRestorePostDrawState. Slots +B8h and +C0h select the two inline transform paths. These are static continuations. The CPU sink did not draw or invoke those callbacks. This is a concrete source of depth geometry needed before CS329 and is distinct from the optional rectangle path.

Job 83 and the faulting proxy shared table 10A0046D660, args 10AAD05A980 and list 10AA8D90A00. Row 1700 still had zero selection and [0,1,0,0]. See target/svtrace/world64g/probes.jsonl and target/ps5-kyty-world64g.log(.err). The census retained 33 open job 62 edges. Both IDA batches had different binary hashes for rehearsal and canonical databases. All 30 addresses passed the exact name and comment checks on reopen. See [world64g verification](world64g-verify.tsv).

### World64h normal startup

The normal window boot selected 3 execute entries at offset 360 and 191 at 320. Offset 400 was empty. Two of the first three also ran through CPU prepare selection. The execute entries comprised 182 transform pairs (0A1B86D8), one embedded-or-mixed proxy (0A34CC00) and eleven compound proxies (0A38C768). These are CPU selections before the draw callbacks. Neither installed mask-depth probe fired. Seven staged suites and 140 focused tests passed including the raw bit-16 mask case. The census reported 33 open job 62 edges.

ELF relocations for 0A1B86D8, 0A1B8D58 and 0A1B81E8 point at 0634FD60 in slot 30h. For each matrix at +40h and +80h, let a = 1 + row[1].w and b = 1 + row[2].w. Scale rows 0 through 2 componentwise by [a,a,b,a], then clear row[1].w and row[2].w to positive zero. Preserve the translation row. The scalar implementation matched the AVX shuffle, multiply and blend sequence bitwise across 65,536 finite inputs (local target/world64h-oracle.rs). At 06345CD5 a +118h word masked by 500h unequal to 100h selects B3F55C4. Otherwise bit 11 selects zero and the remaining case scales the low byte by binary32 3B808081.

At job entry both lists had TLS -4286 = 0, -232 = null, -4820 = FFFFFFFF, -3399 = 0 and -3444 = 0. Callbacks can change this state. For selector 3 with all models, the exact lane mask path at 00322D80 produced 9 and 190 possible spans including prepare. The reverse pass path at 002E0F30 produced 5 and 190. It searches forward only while the raw lane mask is zero, clears bit 16 and uses the original lane list. Neither count establishes material acceptance or GPU work.

The signed jump table at 09D4E7CC indexes selector minus one. Selector 3 reaches 003233B7 and emits its mode-zero prefix at 0032350D before a mode-four tail. Selector 4 reaches 00323410 and calls 0032346C. This corrects the earlier selector label in the [original batch](world64h-names.tsv). See [corrected names](world64i-names.tsv), [first reopen](world64h-verify.tsv) and [second reopen](world64i-verify.tsv). All 25 and 7 checks passed respectively. The second rehearsal and canonical file hashes differed. Both exports verified and 20 then 18 pseudo-C bodies regenerated with no fallback.

Job 83 and the faulting proxy shared table 10A0046DFA0, args 10AAC9D9980 and list 10AA8711180. Row 1559 had zero selection and [0,1,0,0] before the write to address 8 at 063EF15D. Local evidence includes target/svtrace/world64h/probes.jsonl, target/ps5-kyty-world64h.log(.err) and target/world64hr-test.log.

### World64j proxy and material selection

The two additional slot-30h callbacks share the 028AC9A0 and 0634FAB0 state callbacks. In 06344EB0 bit 0 of byte +139h selects +180h at 06344EF6. For job 65 the other route passes a raw +40h matrix and decoded +80h matrix at 06345025. In 063540A0 the technique scope is conditional but both paths invoke 063424C0. The main choice at 06342527 is 06344070 or the +1A8h block, optionally followed by +1D0h. The +200h array has A0h-stride parts and a +208h count.

The original 02E364D8 sets selector 3 around all three lists and 02E369C2 restores the prior value. The native observation reads job-entry TLS before that scope. For execute candidates with no overrides or callbacks, 0031CB40 checks model+34h against the high view bits. The group at drawable+10h supplies its +10h material array. Model+20h supplies u16 indices and model+8 supplies geometry pointers. Material+3Ch must intersect the high and low parts of the view mask. In the indexed path 00312805 rejects geometry flags masked by C0h equal to 40h. A non-4 mode advances the output index for 80h. The single-geometry branch skips both flag checks. Mode 4 can still be vetoed by 00312A10. The count at this point cannot establish a submission at 0009B250.

Normal startup selected 3 and 192 execute entries, including one embedded route and eleven +1A8h routes. No selected vtable was unknown. The first compound proxy had +126h bit 2 clear, +374h = D2h and no parts. The initial material-only calculation counted 20 and 1110 mode-zero candidates and 31 and 0 mode-four candidates. It omitted a live callback. Both lists had job-entry TLS -4816 = 4, -4820 and -4824 = FFFFFFFF, -232 = null, -4808 = image + 002E1F30 and -2760, -2640, -2744 = null. The 00312805 exclusion now precedes all material lookups. The boot predates this ordering correction. The expanded suite passed 171 tests including an excluded geometry with no material mapping.

Job 83 and the stopped proxy shared table 10A004589C0, args 10AAD4C7100 and list 10AA91B6780. Selection at row 2667 was zero and arguments were [0,1,0,0]. The write to address 8 at 063EF15D remains. See target/svtrace/world64j/probes.jsonl, target/ps5-kyty-world64j.log(.err), target/world64j-test.log and target/world64jr-test.log. The [names](world64j-names.tsv) and [reopen checks](world64j-verify.tsv) cover 16 entries, including a BSS byte at 0C62C4A1. Rehearsal and canonical hashes differed. The exported names and comments matched and 44 pseudo-C bodies regenerated.

### World64k bounds callback

At 0031CBB3 a nonnull model+18h and TLS -4808 select a whole-model bounds test. For 002E1F30, [TLS-32]+510h through +540h hold four packed plane coefficient vectors. Select opposite corners by the sign of each coefficient and evaluate Z times coefficient plus W, then Y and X with fused operations. Each corner with no ordered negative plane distance contributes one. Zero rejects the span. Two suppresses geometry checks. One leaves the multi-geometry callback active at 00312834, with 32-byte bounds row index+1 after the flag exclusion. The job 65 bit in the callback substitution mask at 06345A20 is clear (65 minus 22 is 43). Entry data may still differ from the state after the proxy transform setup.

The scalar Rust classifier matched an independent AVX/FMA blend and vector test implementation in 65,536 finite cases, including 47,132 zero, 17,615 partial and 789 full results. See local target/world64k-oracle.rs.

The [bounds names](world64k-names.tsv) passed [six reopen checks](world64k-verify.tsv) and three pseudo-C bodies regenerated. The canonical and trial file hashes differed. The 174 focused tests and seven staged suites passed, then the live boot hit the intermittent mask path before job 65. This run gives no live bounds counts.

### World64k mask submission and world64l rectangle draw

In target/svtrace/world64k/probes.jsonl sequence 1170 entered 02588A20 with a null console context. Sequence 1171 rejoined at 02588ADC with depth 10053CD750, offscreen false and one rectangle. The previously intermittent depth read succeeded. The saved return 02589149 traces the subsequent draw to 02589144. The generic material route rejected return 01A1F17A because it read the ordinary mesh frame locals from the rectangle frame. Execution then reached 01A1F2CD → 009210C0 → 009211C8. At return 009211CD the C3 bridge refused semantic D5h outside a native recording scope. This is separate from the corrected VS54 fetch order. See target/ps5-kyty-world64k.log(.err).

The rectangle now keeps a material receipt for its own stack frame and ordered parent. The CPU writes the two transform rows to slot 22 and transparent black to slot 8. At 01A1F2CD RBX is the HAL, R13 the first rectangle and R14D the count. The row address is [RBP-60h] plus 32 times the rectangle index. The engine step contains the UI constant publication, source bind through +338h or +340h and the nonindexed draw of six vertices per rectangle. The native path uses the existing Vulkan solid quad with the selected depth/stencil, reference, colour state, output mask, viewport and scissor. It retains GPU resources with the UI frame, applies the CPU publication stores once per batch and resumes at 01A1F2EF for the original loop and pool rotation. A live console context rejoins 009210C0 with its original return word. The default target and solid materials are the supported path. Temporary targets and other materials still need their own verified rendering contract.

### World64l and world64m normal startup

The installer preflight verified 21 byte windows and disjointness with 38 other windows. All eight staged suites passed, including Unicorn coverage of the rectangle parameters, preserved registers and flags, native return, refusal and original live call. The test and staged symbol files had the same SHA-256. The UI constant fixture initially overwrote its own reflection pointers, then exposed an incorrect expectation of 16 bytes for 16 dwords. The fixture now checks both endpoints of the 64-byte range and retained pointers. No production constant sizes changed. All 199 focused tests and the expanded 207-test run passed, including Vulkan readback for solid rendering and restoration. See target/world64m-test.log and target/world64m-gpu.log. The [rectangle batch](world64l-names.tsv) passed [15 reopen checks](world64l-verify.tsv) with different trial and canonical file hashes. All four affected pseudo-C bodies regenerated.

Both boots used the same staged image with a fresh census (33 job 62 edges open). Neither saw a mask_begin or rectangle probe hit. They reached the write to address 8 at 063EF15D. The job 83 enqueue and faulting proxy shared these resources in target/svtrace/world64l and target/svtrace/world64m respectively.

| Boot | Table | Arguments | List | Row | Selection | Indirect |
| --- | --- | --- | --- | ---: | ---: | --- |
| world64l | 10A1506B5D0 | 10AAC0BB000 | 10AA8FF0580 | 564 | 0 | [0,1,0,0] |
| world64m | 10A0046F540 | 10AACF39300 | 10AA8C71480 | 3532 | 0 | [0,1,0,0] |

World64l selected 3 and 191 execute proxies. The two lists produced 20 and 1109 mode-zero candidates plus 31 mode-four candidates, with no unknown proxy type. However, the plane owner at TLS -32 was null in all 195 model-span checks. No visibility result can be inferred. The native observation in prepare_pending_depth runs before phase setup. The original 02E334AA calls 011E1150 with job 65 and 011E1874 prepares the camera at phase + 7C0h + 730h times the byte at TLS -144h. 02E35E36 calls 011E6BB0 on that row, with subsequent conditional rebinds before selector 3. The native opaque-list job already implements related camera setup in opaque_list_jobs.rs. Job 65 still needs its own ordered activation and retirement before bounds classification, depth recording, the pyramid, culling dispatch and the indirect draw.

### World64n normal startup

Used the world64l staged build and a fresh census with 33 job 62 edges open. Delayed the first Cross input to 18 seconds to vary normal transition timing. No mask rectangle hits appeared. The 3 and 191 CPU-selected entries preceded another write to address 8 at 063EF15D. The enqueue and proxy matched table 10A0046B6B0, args 10AAD26AA80 and list 10AA8FA0700. Row 1850 had zero selection and [0,1,0,0]. See target/svtrace/world64n/probes.jsonl and target/ps5-kyty-world64n.log(.err).

The [camera names](world64n-names.tsv) passed [seven reopen checks](world64n-verify.tsv). The trial and canonical hashes matched. All 13 pseudo-C functions regenerated without fallback and all eight query copies were refreshed.

### World64o job 65 camera scope

The list selection uses the word at phase+5E00h. 02E35BAA..02E35BB2 reduce bits 0 through 2 to the bit tested at 02E364AC. The extra global condition can enter setup without selecting lists. Only the later pyramid requires bits 3 and 4, from a fresh dword at 02E369DF. The native job now tests these separately.

For nonempty selection flags, activate the lane camera and copy its axis byte to TLS -A40h. Set TLS -A3Ch to one and selector -12D0h to three for the lists. Stock clears the marker and restores the selector after traversal, then clears the camera in the job tail. The native observer saves and restores all four fields because it runs inside the existing job scope. A nonzero lane, a previous owner, missing TLS, no lists and unwinding have focused coverage. See [six names](world64o-names.tsv) and [canonical reopen](world64o-verify.tsv). Trial and canonical pins matched. Two pseudo-C bodies regenerated.

The normal boot observed lane 0, phase 102DD04000, camera 102DD047C0, axis 1, mode 1, last and dirty FFFFFFFF, enabled 0. The previous camera was null and previous selector 4. All 195 model spans now had plane data, but reusing the camera output at +510h rejected 193 spans and left only four potential submissions. This run establishes camera availability only. Job 83 and the faulting proxy shared table 10A0046A5F0, args 10AAC2CE000 and list 10AA9201900. Row 883 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. All 213 focused tests and eight staged suites passed. See target/world64o-test.log, target/svtrace/world64o/probes.jsonl and target/ps5-kyty-world64o.log(.err).

### World64p per-draw clip planes

00322F8A and 0032330D call 002EB080 before model geometry selection. The first transform is the matrix at proxy+40h decoded by 0634FD60. Its scale deltas in rows 1 and 2 have already been cleared. The second decode therefore preserves that scale. The signed halves of translation W select 32-unit X and Y sectors using 09C959A8. Source plane coefficients occupy camera+5C0h through +5F0h. The engine writes transformed coefficients to +510h through +540h for 002E1F30. Each of the first three rows starts with X times the first component, then fuses Z, Y and zero times W. Translation starts with Y plus W, then fuses X and Z. The native implementation computes this locally once per selected proxy, preserving the shared camera. A local AVX2/FMA implementation matched all 1,048,576 coefficients bitwise across 65,536 randomized matrix and plane pairs (target/world64p-oracle.rs). The focused suite passed 215 tests including the stale-plane regression.

World64p also reused the native MainView camera publisher inside the lane scope. At epoch 1932, slot 0, generation 644 the phase was 102DCC67F0 and camera 102DCC6FB0. Mode 1 published T and P and left K unchanged. The flush succeeded. The CPU mirror reported zero last, dirty and enabled masks. The previous null camera and selector 4 were restored. This verifies publication to the frame ring only.

List 360 selected three execute proxies and yielded 15 ordinary and three mode 4 candidates. List 320 selected 191 and yielded 1,010 ordinary candidates. List 400 was empty. Across both modes, three model spans were rejected, 53 partial and 139 accepted. No plane reads were missing. These are candidate counts before technique selection. Job 83 and the faulting proxy shared table 10A0046CFD0, args 10AAAFDC900 and list 10AA7F11780. Row 581 retained zero selection and indirect [0,1,0,0] before the write to 8 at 063EF15D. Eight staged suites and the extended 271-test suite passed. See target/ps5-kyty-world64p.log(.err), target/svtrace/world64p/probes.jsonl and target/world64q-test.log. See [nine names](world64p-names.tsv) and [canonical reopen](world64p-verify.tsv).

Canonical refresh covered 2,395 functions because the sector shuffle constant is shared. The reopened database matched the private trial. Hex-Rays produced 2,383 bodies and 12 headers with failed-decompilation diagnostics. No previously successful body was lost. The new name and the shuffle reference are present in target/pseudoc/00/002EB080.c.

### World64q profile selection

02E36695, 02E367A5 and 02E368B5 each read a byte at phase+5E10h before their own list. Context+125D1h is cleared and +125D2h temporarily takes the phase value. This disables the 000A4C10 fallback. On the mode 0 path, 0031CB40 or 003127D0 supplies the material in RDI and zero in ESI. 0009B250 adds eight, reads the effect through the material and indexes effect+8+20*profile+8 at 0009B2C2. The native list caches that selection per effect and uses the selected range to plan relative passes. A plan must identify the same publication and absolute pass. Planning does not apply the writes or issue commands.

For mode 4 the observed multi-geometry callback at TLS -AB8h was null. 003129A4 passes four to 00312A10. An absent wrapper preserves four in execute mode. With a wrapper, an FF at column 16 changes the execute mode to zero. A hit instead counts blocks of 32 meshlets and enters setup. The capture branch separately reserves up to 1000h blocks. A result of 16 suppresses the subsequent pass call. See [profile and setup sites](world64q-names.tsv).

On normal startup the phase selected profile 112 on all three lists. All 15 and 1,010 ordinary candidates failed to acquire a load-time profile snapshot. The first effects were standard_uber_4lyr_spx_dm_hbb at 10BF4568220 and standard at 10B501DEB70. The three mode 4 candidates also required the missing snapshot. None of these errors establishes an FF miss. Row 1075 in table 10A0046B7E0 retained zero selection and [0,1,0,0] before the same 063EF15D fault. The job and proxy shared args 10AAD309080 and list 10AA9040580. Eight staged suites and 298 focused tests passed. See target/ps5-kyty-world64q.log(.err), target/svtrace/world64q/probes.jsonl and target/world64r-test.log.

### World64r technique registration and admission

The native device stage replaced 0854399C → 08517CA0 and omitted the four CPU lookups at 0851BF33, 0851BF41, 0851BF4F and 0851BF5D. The renderer worker now replays them after packet size initialization. The ordinary boot returned IDs 0,1,2,3 for F3136C1C, 74CE311E, FD37C39E and BA24D58E respectively, taking the row count from zero to four. Column eight held C00F21AE, 762C7032, E5EAA1B3 and 62B763E4.

One bridge at 00329E30 serializes the original registrar and an owned copy of each newly completed prefix. The original code writes twenty hashes before publishing the count at 0032AC9A. The staged test verified PE RVA 0FF0E000, gateway 0FF0E014, IAT 0FF03DA0, unchanged seed register and return to entry+10. The registrar keeps its original return value. The loader does not retain a pointer into writable title rows.

0854926F calls 0851E830 once per mounted effect. At 0851FCD6 stock samples the prefix and at 0851FD6D fills the unregistered tail with FF. Both native decoders admit effects in member order immediately after successful decode, before publication. Each ordinal samples the current immutable keys separately. This establishes native operation order only. It does not reconstruct the exact timing of the stock loop relative to other threads. The later material lookup requires matching image, catalog allocation and original ordinal. The weak catalog reference prevents stale matches after a failed or expired publication. This does not cover the separate cold-load path. The first and last effects of both the 22-effect init catalog and the 912-effect full catalog saw 120 rows on this run.

With bootstrap restored, the live phase requested profile 114. All 15 ordinary candidates in list 360 selected a single pass. List 320 had 942 one-pass hits and 68 FF misses, the first on structure_lod_wetness. No profile lookup errors remained. All three mode 4 candidates missed column 16 with capture clear. 00312E22 therefore returns zero, and 003129C0 feeds that result to the ordinary technique lookup. The analogous single-geometry branch forwards EAX at 0031CD86. These three continuations were still absent on this run.

All 957 selected passes stopped at the prebuilt scalar check. The first failures read ID 1 from standard_uber_4lyr_spx_dm_hbb pass zero with trailing index two and standard pass zero with trailing index one. The existing native binder tests the linked scalar base and every stage end at 002EBC65. The world planner rejected every non-FF scalar before inspecting the linked window. Row 1055 at table 10A0046DB00 was still zero with [0,1,0,0], args 10AAB52B280 and list 10AA8460980 at 063EF15D. Nine staged suites and 309 focused tests passed. See target/ps5-kyty-world64r.log(.err), target/svtrace/world64r/probes.jsonl and target/world64s-test.log.

### World64s prebuilt scalar and setup continuation

The [profile sites](world64q-verify.tsv) passed all ten ELF and comment checks on canonical reopen. The second batch's trial and final database hashes differed. Both reopened with the requested names and evidence, and the text export verified all ten changes. Three affected pseudo-C bodies regenerated.

The world material planner now shares the existing binder's test for an inactive graphics scalar. It requires a linked window, a valid ID and a known exclusive end for every present stage. An inactive non-FF scalar still stamps the trailing record's epoch regardless of the constant flag. Only the FF branch may emit the trailing constant. A missing setup selector with capture clear feeds the original ordinal and mode zero back into pass selection. No other setup result takes that continuation.

On normal startup list 360 forwarded three such misses, selected 18 passes and validated 15 plans with 49 operations. List 320 had 942 hits, 68 FF misses and 942 validated plans with 2,826 operations. The 957 plans account for 2,875 proposed operations. None was applied or submitted. Three selections still require an active scalar or lack proof that it is inactive. The first is standard_uber_4lyr_dpm_dfm_dm_hbb pass zero. Job 83 and the faulting proxy shared table 10A0046E360, args 10AAB6BAC00 and list 10AA85F1980. Row 3079 still held zero selection and [0,1,0,0] at the 063EF15D write to address 8. Nine staged suites and 329 focused tests passed. See target/ps5-kyty-world64s.log(.err), target/svtrace/world64s/probes.jsonl and target/world64t-test.log.

The mounted pass-zero shaders below all use fast-launch mesh stages. The mode value at the technique selector does not establish a classic indexed pipeline. Local inspection used target/world63c_stage.rs against the mounted full member. CB30000000050000, three present side tables and one inline pair put two scalars at user dwords 10 and 11. The native mesh lowering accepts each of these three examples offline.

| Effect | Family and ordinal | User dwords | Scalar ID 1 |
| --- | --- | ---: | --- |
| standard | 0-552 | 11 | Outside |
| standard_uber_4lyr_spx_dm_hbb | 0-5108 | 11 | Outside |
| standard_uber_4lyr_dpm_dfm_dm_hbb | 0-5136 | 12 | Read |

For stage 0-5136, USER begins at s8. Shader PC 14h copies s18:s19 into s44:s45. At PC 71Ch the program loads the four-dword storage descriptor at USER[2]+560h into s40:s43. PCs 738h, 7C0h and 7C8h use s45 as the byte offset for loads of one, two and two dwords with additional offsets 8, 16 and 0. The reads reach byte 23. The lowered storage binding is 7. A native owner needs the trailing record's actual extent, its backing and lifetime, and the matching shader binding with a native byte offset. Never forward a truncated guest address. These are shader-relative observations from target/world64s-tail-shader.log, not title ELF offsets. See the [title-side cross-reference](world64s-names.tsv).

The mounted regression path_b_mounted_world_depth_scalar_reflection links the three original passes and checks both the scalar window and stage limits. The extended suite passed 330 tests (target/world64u-test.log). [Canonical verification](world64s-verify.tsv) checked the original bytes and all three names and comments. The trial and canonical database files differed in hash, but the reopened verification tables were byte-identical for both world64q and world64s. The final export and three regenerated pseudo-C bodies cover ApplyEffectTechniqueBindingsToContext, SelectAndDrawIndexedModelGeometry and DrawModelGeometryByMaterialSelection.

### World64v material texture index storage

The [retail producer](world64v-names.tsv) at 0854A0C0 uses the effect byte at +CFDh times four as the size of the trailing texture index record. It clears a temporary block, skips FF destinations, resolves a direct texture or indirect reference, then writes either the T32 slot index or a default from the fallback table. The native bindless heap preserves this slot numbering. The record lives at prebuilt[layout.k3]. When the saved epoch is zero, the producer reuses the allocation. Otherwise 0854A224 claims the prior epoch, 0854A24A retires the used range and 0854A252 allocates another before the final copy at 0854A27B. This is static evidence of the engine contract. Other texture setters can also update these records.

The mounted full catalog identifies standard_uber_4lyr_dpm_dfm_dm_hbb as ordinal 684, with 20 dwords (80 bytes), layout.k3 equal to two, graphics pass zero, mesh stage 0-5136 and no fragment stage. The stage contains 5,024 bytes with FNV-1a 64 D76BD433EED8E318. See target/world64v_meta.rs. The depth planner checks the linked publication, window, layout and program before copying the record. Generic application rejects a plan which needs this attachment. No scalar is silently discarded.

The job batches the owned records after list selection. Each receives a separate leased storage range from the frame ring. Mesh binding 7 points at the beginning of that range, so user dword 11 is zero relative to that descriptor. The binding object keeps the pass, material, relative pass, original bytes and allocation lease together. This path prepares descriptor inputs. The observer releases them on return and does not issue a descriptor update or draw. The native mesh recording owner still needs to consume and retain those bindings through submission.

Normal startup used phase 102DCF27F0, camera 102DCF2FB0 and profile 114. List 360 yielded 18 plans and 67 operations, including three depth records. List 320 yielded 942 plans and 2,826 operations, with 68 FF misses. List 400 was empty. There were no planning refusals. The planner's 2,893 operations include attachment requirements, not executed GPU commands. All three records reached the ring and were flushed under the camera's same owner 1, epoch 1317, slot 0, generation 438. The first binding joined material 109D1AF7D60 to effect 10D166BA370 (registered key 61FAD45C), pass zero, handle 10C4258DC70, slice generation 3, buffer FF32293550, offset 640, range 80, mesh binding 7 and relative user[11] zero.

Job 83 and the faulting proxy shared table 10A00471610, args 10AAB749A00 and list 10AA8680700. Row 687 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. There is still no world depth submission. The next join is the output geometry ordinal of each plan with the mesh program and its resources. [The pass interpreter](../world-draw-path/E6.tsv) has separate direct, visibility and indirect routes. Do not equate the material mode with the visibility mode or the 32-meshlet block count with the Vulkan mesh workgroup count.

Nine staged suites and 336 focused tests passed, including the mounted stage identity, copy and lease tests. See target/world64v-test.log, target/ps5-kyty-world64v.log(.err) and target/svtrace/world64v/probes.jsonl.

[Canonical reopen verification](world64v-verify.tsv) matched all nine instruction anchors, names and comments. The trial and canonical database hashes differed but their verification TSVs were byte-identical. Six pseudo-C bodies regenerated without fallbacks and all eight pooled copies match the reopened database. The inferred caller prototypes omit the material argument at some sites. For ABI evidence use the RDI load at 0854A0E6 and the original call sites, not the inferred parameter count.

### World64w output geometry and meshlet views

The normal list path can advance the geometry at 0031299B after material selection. Mode 4 setup returning Miss(0) at 003129C0 retains the original index. Each validated packet now keeps its source and output ordinals, model, material, plan and optional upload binding. 0009B404 reloads the output index. 0009BB34 reads model+8's array after the preselection callback gate. The alternate item+38h route is separate. The ordinary mesh path requires both low bits at vertex metadata byte 15 and the item+40h wrapper. 000A5122 uses the vertex root at item+8, with byte length count times the low 12 bits of stride. 000A517F reads the auxiliary view at wrapper[0]+28h. Vertex and meshlet ownership are checked independently.

The signed kind adjustment yields tier 8 for kind zero. Visibility comes separately from the TLS -144h lane and 0E3D1D30. A zero mode alone cannot establish that the direct draw runs. The TLS gate at 000A4C8D, global at 000A4CE8, tier and linked programs still matter. 000A6EB0 uses ceil((wrapper count & 7FFFh)/32) blocks. The actual Vulkan group count comes from the meshlet header.

Normal boot world64w reached phase 102DCFB730, camera 102DCFBEF0, epoch 1548 slot 0 generation 516. Profile 114 selected 18 and 942 passes with 68 FF misses and an empty third list. All 960 packets selected fast launch with visibility zero, resolved vertices and missed the generic raw-view registry. First root/view pairs were 1089AB0AAD0/1089AB0AB10 and 108521D1580/108521D15C0. All three material records uploaded. No draw issued. Job 83 and the fault shared table 10A1506DAC0, args 10AAD019700 and list 10AA8D50400. Row 1472 still held zero and [0,1,0,0] before 063EF15D wrote to 8. See target/ps5-kyty-world64w.log(.err), target/svtrace/world64w/probes.jsonl and target/world64w-test.log. Nine staged suites and 349 focused release tests passed.

[Canonical verification](world64w-verify.tsv) checked 14 names and comments. The trial and reopened file hashes differ, with identical verification TSVs. All eight pool slots match the reopen. Hex-Rays produced only a header for 0009B250. The [manual partial pseudo-C](world64w-pass.c) records the verified branches separately from generated output.

### World64x placed meshlets and the transition mask

The auxiliary view selected at 000A517F belongs to serialized buffer placement. 01357CF0 relocates data and auxiliary pointers at 01357D7B and 01357DDE, checks the view at 01357E2F and initializes the vtable 0A398DE0 and root backpointer at 01357E4A and 01357E4D. The 0135DB40 constructor uses a different registry. Job 65 now takes the prefix, generation, range and binding lease in a single placed_view_snapshot call, checks the wrapper root and decodes the header only within the record array bounds. No read uses retired staging data.

World64x hit the intermittent default target branch before job 65. In target/svtrace/world64x/probes.jsonl the HAL 1115B73350 had null context, one rectangle, active depth zero and depth target 10053CDA00 at 02588ADC. The mode 2 reference 0 rectangle reached 01A1F17A, recorded key 708 with viewport 1920x1080 and returned to 01A1F2EF. That verifies recording and continuation, without proving presentation. The subsequent 005128E2 prepared batch (technique 32, VS54/PS119) refused stencil opcode 7 at the 01A1FFA0 cut. This run could not verify the meshlet change. Nine staged suites and 351 focused tests passed. See target/ps5-kyty-world64x.log.err and target/world64x-test.log.

The original front fail, depth-fail and pass maps at 09C883E0, 09C867C0 and 09C8E140 contain 0,1,3,5,6,7,8,9 shifted by 0,8,4 bits respectively. Engine code 7 selects hardware 8 (increment with wrap). Both UI conversions now use the shared DepthStencilState mapping. The menu retains the supplied reference and the UI pipeline sets it dynamically. Arithmetic requires the unit operand at key byte 22. The trace reports the opcode only, so the exact failed field and operand remain unverified. This stop is independent of the earlier VS54 colour routing fix.

[Canonical verification](world64x-verify.tsv) checked the six original byte anchors, names and comments. The trial matched the reopen, nine pseudo-C bodies regenerated, and all eight pooled databases matched 83553c073b8ec1534220f648db42525e4d15c0ea4c66d13b2298949382df6773.

### World64y mounted depth programs and stencil wrap

The original selector now travels with each packet. The depth path validates effect ordinal and relative pass against the same mounted publication and reuses the direct mesh program cache, including readiness identity, device, effect, selector and variation. Failures now retain readiness too, preventing stale cache hits on address reuse. Lowering runs outside the renderer pool lock. Prepared programs are retained for the packet lifetime only.

World64y hit the frame watchdog at 0847C55A before the intro. The unchanged world64yr retry after the census reached phase 102DCD0000 and camera 102DCD07C0 at epoch 1567 slot 1 generation 521. All 18 and 942 passes acquired both inputs at visibility zero, and all 960 shader programs prepared successfully. List 360 first paired 92,324 vertex bytes with meshlet root 1089141AAD0, view 1089141AB10, generation 49628, range 14,976 and 20 groups. List 320 first paired 143,708 bytes with root 109C12EE580, view 109C12EE5C0, generation 49716, range 29,648 and 57 groups. The 18,650 planned groups agreed with every wrapper block count. All three 80-byte records uploaded. These are preparation counts. No draw or depth pyramid issued.

Job 83 and the fault shared table 10A0046E110, args 10AAB5A9380 and list 10AA84DFC80. Row 1471 held zero selection and [0,1,0,0] before the write to 8 at 063EF15D. See target/ps5-kyty-world64yr.log(.err) and target/svtrace/world64yr/probes.jsonl.

Neither run exercised the intermittent mask. The mounted Scaleform technique 32 GPU test cleared D32_SFLOAT_S8_UINT stencil to 255, used front and back increment with wrap, then copied both stencil and RGBA to host memory. For each of two alpha values, all covered pixels were zero in stencil, all uncovered pixels stayed 255 and colour matched the fill/coverage reference. This isolates the opcode and colour mapping from the title's mode selection. Nine staged suites passed and target/world64yr-test.log reports 360 passing focused tests. Optional stock replays without capture directories did not run.

### World64z meshlet slot linkage

0411BC0F requests E0BF99E7 in class zero after the visibility effect producer. 0411BC1B stores AX at VisibilityBufferSemanticCell2 (0E3D036A). The native startup owner already publishes the same cell. The 0009B250 consumer reads it at 000A51A1, takes the zero branch at 000A51AE, and otherwise uses the upper 14 bits for the table A slot. The low two bits select the dirty bit when the auxiliary view changes. 000A51D2 writes the new view and the following code releases the preceding reference. The [manual pseudo-C](world64w-pass.c) includes this branch.

Depth packets now retain the mounted pass link and descriptor plan for the selected program and pass. The match requires an active table A entry with the selected slot, a mesh-stage descriptor and a placed buffer. The plan retains relocated binding indices. A table match does not bind a Vulkan descriptor or satisfy the other shader inputs.

[Reopen verification](world64z-verify.tsv) checked six original instruction anchors and the zero-fill extent of the semantic word. The trial and canonical hashes differed with byte-identical verification TSVs. Eleven pseudo-C bodies regenerated and 0009B250 remained header-only. All eight pooled copies match e7f93b24141d0deabe205921f629cc401d4f54d040d20ebe6a1938bcfb54ce57. Nine staged suites and 361 focused tests passed, including the GPU mask readback and active slot selection. See target/world64z-test.log.

Normal startup world64z reached phase 102DC927F0, camera 102DC92FB0, frame epoch 1452 slot 0 generation 483. All 959 packets matched A[614] at relocated mesh binding 0 across 22 program/pass pairs and 12 distinct vertex stages. The planned 18,647 groups agreed with wrapper blocks. For the 956 ordinary packets, the other storage reads were binding 1 inline user dword 8 (vertices), 2 from A[282] and 3 from F[17], plus scalar user dword 10. The initial camera publication in the same process reported semantic words 0469 and 0045, whose slot indices are 282 and 17. Revalidate these dynamically. The three stage 0-5136 packets also read user[11] and had unserved descriptor-bank requests at bindings 8 and 17 and nested pointer reads at 14–16. Matching the meshlet alone does not resolve them.

No depth draws issued. Job 83 and the fault shared table 10A0046BCA0, args 10AAB468000 and list 10AA839FE00. Row 2834 still held zero selection and [0,1,0,0] before the write to 8 at 063EF15D. See target/ps5-kyty-world64z.log.err and target/svtrace/world64z/probes.jsonl.

### World65a per-object camera transforms

A[282] cannot simply use the phase's initial 128-byte T. 0634FD60 decodes the pair at proxy+40h and +80h. In 06345A20 the extra LOD calls that repeat the first matrix require draw parameter +10h equal to 3 and flag bit 18. The two world64z nonempty lists showed view 1. The ordinary pair reaches 002EB080 as RSI then RDX via 00322F8A or 0032330D. The RDX half is processed first but occupies the second 64 bytes at camera+340h. The RSI half occupies camera+240h. Clear all three linear W lanes after scale decoding. For translation, subtract the origin at camera+400h using floating XYZ differences and independent wrapping 16-bit sector differences in the fourth lane. Sign extend the deltas, fuse the scale (32,32,0) with the XYZ differences, and set W to one. Local clipping uses absolute coordinates earlier in the same routine.

The depth collector snapshots each distinct candidate proxy while its camera is active. After restoring TLS it uploads the ordered 128-byte records into the frame ring and joins their leases by proxy. The shared camera stays unchanged. A local AVX2/FMA implementation of the original shuffles, packed subtractions and multiply-adds agreed bitwise on 2,097,152 components for 65,536 randomized matrix pairs (target/world65a-oracle.rs). This checks arithmetic, not draw submission.

World65a reached phase 102DC9BFA0 and camera 102DC9C760. Under owner 1 epoch 1490 slot 2 generation 496 the three 80-byte records began at offset 640 generation 3. All 182 distinct proxy transforms uploaded in 128-byte slices at offsets 1024 through 24192, generations 6 through 187. Their leases joined all 960 selected packets. The mounted link matched 22 program/pass pairs across 12 stages, with 18,650 planned groups and no block mismatches. Neither the draw nor the pyramid was submitted. Job 83 and the fault used table 10A00457E30, args 10AAC346400 and list 10AA8036100. Row 1396 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. The intermittent mask did not recur. Nine staged suites and 366 focused tests passed. See target/ps5-kyty-world65a.log(.err), target/svtrace/world65a/probes.jsonl and target/world65a-test.log.

The next ordinary draw needs the slot-specific projection lease (F[17] in this run), raw vertex descriptor, per-proxy T, meshlet lease, the verified user[10] producer and fixed state including scissor. The three 5136 packets still have additional requirements. Do not equate packet preparation with executed draws or bypass an empty proxy result.

[Canonical verification](world65a-verify.tsv) checked eight instruction anchors, names and comments. The trial and canonical file hashes differ, with identical verification TSVs. The named 002EB080 pseudo-C body regenerated and all eight pooled copies match b9d262b3fec4ef1f2bbeb4ddc3cd9b3a24f5044a26ac9fca6650bc83bee4ae7b.

### World65b direct selector and storage bindings

A mounted audit of member 0x40000 found 22 selected effect/pass pairs using 12 local stages. All 12 now identify bit 28 of user word 10. For 0-5136, s44 at the branch comes from s18 at shader PC 14h. Treating s44 as an input had put the selector outside the user range. The lowering follows unique scalar copies across the control flow graph, including both halves of a pair, and rejects ambiguous or overwritten sources.

For the four fingerprinted ordinary programs with fast launch, USER base 8 and length 11, 4Ch masks s18, 78h compares and 7Ch branches to D0h for direct mode. The scalar uses at 88h and 90h belong to the list path. Until the overwrite at 2ECh only that bit of s18 matters on the direct path. This permits a clear selector for direct dispatch. It does not supply the extra word and descriptor bank for 0-5136. The shader offsets here are local to the mounted stages. See sv-shader/src/ngg/mesh_lower.rs, target/world65b-spv/audit.log and target/world65b-shader-tests-mounted.log. Nine shader tests passed. spirv-val accepted the 12 Vulkan 1.3 modules.

The frame camera producer now returns the active projection lease. In phase 102DCC0F00, owner 1 epoch 1701 slot 0 generation 566, 957 ordinary packets prepared 3,828 storage writes and 45,936 push bytes. The first meshlet and vertex ranges measured 14,976 and 92,324 bytes. The transform and F[17] projection used 128 bytes at 1024 and 480 bytes at 128 of the current ring. No descriptor sets or draws were submitted. The three 0-5136 packets still lack their material inputs.

Nine staged suites and 388 focused tests passed. Job 83 and the faulting proxy shared table 10A0046DC10, args 10AABA99300 and list 10AA89D0500. Base 980 segment 0 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. See target/ps5-kyty-world65b.log(.err), target/svtrace/world65b/probes.jsonl and target/world65b-test.log.

### World65c depth target and fixed state

The engine depth record at 0BF1A428 in phase 102DCAA7F0 was 100558D070. Its +8 backing 10055D8800 matched both retained scene attachment 5 and the input to the nine-level pyramid. The retained image FF31E6C6D0 had a combined depth and stencil view FF31EAB4D0, one layer and mip, D32_SFLOAT_S8_UINT, 1280 by 720. The recorded depth clear value was zero. This confirms attachment identity. It does not establish a clear at each list start.

Before each of the three calls, 01200E10 loads raster, depth, and blend IDs from 0BF6DBD4, 0BF6DBD2 and 0BF6DBD0, sets reference 255, unit blend constants and an all-ones write mask. All 18 + 942 + 0 packets used IDs 0/11/37 without overrides. The registry decoded fill with no cull, depth test and write GREATER_OR_EQUAL, single-sided stencil ALWAYS with KEEP/REPLACE/KEEP and read/write masks 255.

At 0648E750 only a change of key bit 3 selects a scissor. A falling edge selects 09ABF440 and a rising edge converts bounds 0E6F9C20 using the signed extents at 0D6FABB0 and 0D6FABB4. No edge occurred in these lists. Probe 91 recorded config 0 and configpair 255, so the 511 reset branch in 02E33470 did not run. The bounds [-1,-1,1,1] and screen size cannot establish an inherited rectangle. All 960 packets retain an unknown initial scissor. 011E1150 inverts the pending state at +12200 into the comparison copy at +12270, which does not initialize the pending rectangle.

The nine staged suites and 394 focused tests passed. The normal boot prepared 957 storage plans and issued no depth draws. The three 0-5136 packets still require additional bindings. Job 83 and the faulting proxy shared table 10A0046BC80, args 10AAB9AA080 and list 10AA88DFA80. Base 3070 segment 0 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. No intermittent mask write was observed. See target/ps5-kyty-world65c.log(.err), target/svtrace/world65c/probes.jsonl and target/world65c-test.log.

[Canonical verification](world65c-verify.tsv) checked 13 names and comments. The refreshed pseudo-C includes BindWorldListDrawState, SelectBatchKeyScissor and the job 65 caller. Of 74 files, 72 had bodies and 0131FD30 and 03837D00 retained header-only fallbacks. All eight pool slots match 15cd8e68f8d409bdef9561d575547e6a584810964b31b6da72078b4f05fe1009.

### World65d live depth pipelines and scissor inheritance

The frame begins with the pending rectangle from 09ABF440 at 019889D0, applied on change at 01989525. The native worker retains this in pending_scissor even when the first job begins recording before the regular begin adopts it. The comparison invalidation at 011E171C and 011E1726 preserves the pending rectangle. Job 65 bypasses the special rectangle at 02E35E3E for config 0 and pair 255. In that case the native list reads the matching worker owner and active recording generation. Missing ownership, unreadable config and the separate 511 crop path remain unresolved. The inherited rectangle is carried across lists until a batch key transition changes it.

Phase 102DC94A60 used owner 1 epoch 1561 slot 1 generation 520. All 960 packets inherited (0,0,16383,16383). Image FF31E8C6D0 was initialized by transfer to depth 0 and stencil 0 before its first rendering scope. No per-list clear was assumed. The engine selects zero colors at 02E35C96. The cache uses the mounted program identity, full state interner keys and actual combined D32S8 target format. Vulkan created 21 distinct pipelines serving 957 packets without failures. The other three had no complete storage plan. There was no GPU draw submission.

Job 83 shared table 10A0046ECC0, args 10AAD2E8300 and list 10AA9020780 with the faulting proxy. Base 2378 segment 0 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. Nine staged suites and 398 focused release tests passed. See target/ps5-kyty-world65d.log(.err), target/svtrace/world65d/probes.jsonl and target/world65d-test.log.

[Canonical verification](world65d-verify.tsv) checked eight instruction sites. The trial and canonical database hashes differed, with identical verification TSVs. Both affected pseudo-C bodies regenerated and all eight pooled databases match dc2a28b3a5073dd49db226f8c8e11d20f1199f2b52a562aa8fbaf45c5187eeb8.

### World65e live descriptor sets and ordered mesh plans

At 011E7478 and 011E7480 the camera supplies four rectangle values at +718 and two depth values at +728. When changed, 011E7A97 through 011E7AB8 copy the six floats into pending +121E8 and +121F8. Compare against +12258 for dirty bit 27. The separate bit 28 path at 0012A400 and 0012A423 computes bottom and right by adding the stored sizes to the origin. The native depth planner reads the selected camera before restoring TLS and clips against the retained target.

Probe 91 at 06456BFB in phase 102DC4A7F0 recorded lane zero [0,0,1280,720,0,1] at phase+ED8. The active camera agreed. The native viewport starts at (0,720) with width 1280 and height -720 and uses the full depth range. The clipped scissor covers 1280 by 720.

Owner 1 epoch 1482 slot 0 generation 494 selected 961 packets with 18,736 groups. The batch owned one descriptor pool, 958 Vulkan sets with 3,832 storage writes, 45,984 push bytes and 21 pipelines. The ordered command plans for 958 draws covered 18,720 groups. Three material draws using 0-5136 account for the difference. Their 80-byte records uploaded, but the additional bindings remain open. No commands were recorded in this run.

Job 83 and the faulting proxy shared table 10A0046E890, args 10AAC296C80 and list 10AA91CF580. Base 3874 segment 0 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. Nine staged suites and 403 focused release tests passed. See target/ps5-kyty-world65e.log(.err), target/svtrace/world65e/probes.jsonl and target/world65e-test.log.

[Canonical verification](world65e-verify.tsv) checked seven instruction sites. The trial and canonical database hashes differed, with identical verification TSVs. Both affected pseudo-C bodies regenerated and all eight pooled databases match 88f471f5d97cc3dcab7caed1914407ee7020c0fd2ad4eb710c3bd20e4e8e0883.

### World65f native mesh command recording

The normal title path now records the supported job 65 list draws into the active primary command buffer. Before opening the scope the recorder checks ordered packet indices, descriptor sets, pipeline handles and the permitted mesh commands. It resolves the retained vertex and meshlet handles against their engine roots and declares native mesh reads once per root in first-use order. The frame retains the descriptor pool, buffer leases, pipeline layouts and attachment. The shared tracker requires a defined whole-image state before transitioning the combined depth and stencil aspects. Both aspects use LOAD and STORE. The scope has no color attachments. Each packet sets its own viewport and scissor and executes the original direct group plan with its own descriptor and push data.

In world65f phase 102DC2B970 the primary for owner 1 epoch 1407 slot 0 generation 469 recorded 957 draws, 18,634 groups and 1,896 unique root reads. The target was scene depth image FF31EDC6D0, view FF31F1B4D0, backing 10055D8800. The full selection had 960 packets and 18,650 groups. The only omissions were three 0-5136 material packets. This is partial depth recording. The job still reports incomplete. No downstream pyramid or culling dispatch uses the partial depth. The trace has no matching queue receipt for this generation and the interleaved output ends during earlier frame logs. Neither submission nor depth pixels are verified.

The remaining material uses fixed sampler offsets through the global bank. Local stage 0-5136 PC 724h loads eight dwords through USER[0] into s0..7. The sampler reads through s0 at 780h and 7D0h use 430h, 798h and CB0h use 400h and BE0h uses 420h. At the [16-byte sampler bank stride](../ps5-startup-sampler-default.md) these select slots 67, 64 and 66 respectively. Reflection maps them to bindings 14, 15 and 16. The mounted stage shows ten explicit-LOD samples and no depth comparisons. A live sampler must come from the published state registry. Binding 8 and count 17 still need the sampled-image bank. The remaining block-backed inputs and USER[11] must be linked to their actual producers. These PCs are shader-relative. See target/world64s-tail-shader.log and target/world65b-spv/5136.spv.txt.

The same recording logged the culling setup and 25,052-byte clear. Job 83 and the fault used table 10A0046E0E0, args 10AAD93C200 and list 10AA9670E80. Base 1586 segment 0 retained zero selection and [0,1,0,0] before the write to 8 at 063EF15D. Nine staged suites, 405 focused release tests and 30 sv-prim reader tests passed. See target/ps5-kyty-world65f.log(.err), target/svtrace/world65f/probes.jsonl, target/world65f-test.log and target/world65f-prim.log.

## World65g material records and camera rows

The mounted 5,024-byte mesh stage 0-5136 (SHA-256 818fb45511742872e1868e586aa00e7b727e49ca791e65a7c97571e134fc2da0) copies s18:19 to s44:45 at shader PC 14h. The 4Ch mask, 78h compare and 7Ch branch select D0h for the direct case, skipping list-only uses at 88h and 90h. USER starts at s8. Dword 10 bit 28 selects the path. On the verified direct packet, the 80-byte A[150] slice already starts at the material, so dword 11 is relative offset zero for binding 7. The selector proof is fingerprinted and mutation-tested. See [camera and ambient publications](world65g-names.tsv) and [fresh IDA verification](world65g-verify.tsv).

Phase 102DC927F0 epoch 1407 recorded 957 draws, 18,634 groups and 1,896 roots on the primary. Each of three remaining packets supplied 52 push bytes and bindings 0,1,3,4,7 from A[614], inline, F[17], A[282] and A[150]. The sampler lookup stopped at ID 67. Job 83 and the fault shared table 10A0046D440, args 10AAB6BB400 and list 10AA85F1080. Row 1363 segment zero still had selection zero and indirect [0,1,0,0] before 063EF15D wrote to 8. Nine staged checks, 411 focused host tests and nine mounted shader tests passed. Local evidence includes target/world65g-shader-tests-mounted.log, target/ps5-kyty-world65g.log(.err) and target/svtrace/world65g/probes.jsonl.

## World65h frame buffers and sampler diagnosis

Phase 102DCEE7F0 epoch 1540 slot 1 generation 512 added bindings 2,5,6,9,13 from A[283], A[146], F[162], A[144], A[286]. Each packet carried constants 152h (112 bytes) and 28Ah (656 bytes, field 1 hash 9DBD8609). Only the latter supplies F[162]. All three packets now have ten writes each and remain outside command recording. The missing bindings were 8,10,11,12,14,15,16,17. At job 65, slots 64,66,67 all had default first byte zero. The automatic counter was 10. Job 83 table 10A0046DA20, args 10AAB86B000 and list 10AA87A1380 matched the fault. Row 1477 segment zero still had selection zero and indirect [0,1,0,0]. The same 957 commands were recorded without a verified submission. Nine staged checks and 417 focused host tests passed. See target/world65h-test.log, target/ps5-kyty-world65h.log(.err) and target/svtrace/world65h/probes.jsonl.

The fourth counted state array in DeserializeFxdbEffect is 36-byte sampler keys. The mounted initial catalog contains none. The full catalog contains 10,661 rows, 32 distinct keys, each with a nonzero explicit ID. At 0394D012 byte zero selects explicit versus automatic lookup. The interner compares repeated keys in full, stores the original row on first use and sends a separate effective key to the native packer after LOD policy. The 08514600 refresh loop reads these same CPU rows. The catalog decoder had discarded the array. See target/world65g-bank.rs and target/world65g-bank.log for the local mounted audit.

## World65i explicit sampler publication

The full mount now retains sampler spans and calls the original CPU interner under its original lock once per row. The hooked packer publishes native state. All 10,661 rows ran and yielded 32 distinct IDs. The automatic counter stayed at 10. Slots 64, 66, 67 now start with 40030303, 42010101 and 43010101 in byte order. The three omitted packets each gained three Vulkan sampler writes at bindings 14,15,16 (67,64,66), bringing the total to 39 writes and three 52-byte pushes. Open bindings are 8,10,11,12,17. See [sampler and rotating root names](world65h-names.tsv) and [verification](world65h-verify.tsv).

The first run's trace exceeded the probe field limit. Its first logged phase had 656 ordinary draws and no 0-5136 packets. The same binary ran again with a reduced probe. Phase 102DC767F0 epoch 1558 slot 1 generation 520 recorded 957 draws, 18,634 groups and 1,896 roots. Neither run established submission. Job 83 and the fault shared table 10A1506BB00, args 10AACBC9600 and list 10AA88FFC00. Base 2635 segment zero still had selection zero and indirect [0,1,0,0] before the write to 8 at 063EF15D. Nine staged checks, 418 host tests and five effect decoder tests passed. The optional mounted CPU load test stayed ignored. Local artifacts include target/world65i-test.log, target/world65i-effects.log, target/ps5-kyty-world65ir.log(.err) and target/svtrace/world65ir/probes.jsonl.

### Image producers for mesh stage 0-5136

| Binding | Producer | Observation at job 65 |
| --- | --- | --- |
| 10 | 0094052E checks semantic 92B1B5AE and requires 3472EF9E base. 0094054F selects nonnull 4CA4DDFC override. | ID 3E0h, B248. Base 10A14D92D10, override 10A14D91310. |
| 11 | 00936CE5 checks weathering semantic 7CC91648. Wrapper at 0BE44D00 indexed by 0BE45B6C, then texture at wrapper plus 8. | ID 3E8h, B250. Index 0 then 1. First two wrappers 101E05A360 and 101E05A400. |
| 12 | 009406B1 checks semantic 0D0390FD. 0654F4F8 stores dictionary result 375C13DA and 0654F50B installs black only on miss. | ID 3E4h, B249. Texture 10A14D90A10 differs from default 1001A2AE00. |

These observations establish the source cells. They do not prove the stock publications ran in the native callback. Each texture supplies its alias at +28h. The index at 0BE45B6C is a shared frame selector, flipped by 081FA69A..081FA6BD. IDA groups the 0093F9C0 prologue under 0093F9B0, which tests the owner before entering that block.

The runtime array at binding 8 and count at 17 are separate. Shader PCs 738h, 7C0h and 7C8h load A150 offsets 8, 16/20 and 0/4. The shifts at 75Ch, 848h, 84Ch, 840h and 8A4h multiply by 32 for USER[0]+10h reads at 774h, 850h, 868h, 888h, 8B0h respectively. These are heap indices, distinct from the fixed texture semantics. See target/world64s-tail-shader.log.

## World65j weathering image and material heap lookup

The fixed image owners now read the exact semantic cells and selected texture records. The material bank reads the five verified T32 indices and rewrites only their dwords in a private upload copy after a complete lookup. Its count belongs to the same packet and frame. No title texture handle, descriptor heap index or prebuilt record changes.

Normal startup reached phase 102DBCE7F0 epoch 1510 slot 1 generation 502. B250 resolved for all three packets. The first 294 probes had lane zero and the last had lane one. The wrappers pointed to 101E149F00 and 101E14A000. Each packet now had 14 of 18 writes and a 52-byte push. B248 texture 10A160F1310 and B249 texture 10A160F0A10 both exposed records at +60h, which the first registry query did not resolve. The two material index sequences were [24A3,3C84,2B6C,2B9F,2B86] and [3C8D,2BBC,2B6C,2B9F,2B86] in first-use order. The first lookup in each sequence failed. The remaining indices were not tested by that lookup.

The primary recorded 957 draws and 18,634 groups. Job 83 table 10A0046DE90, args 10AAC7CA480 and list 10AA84FFF80 matched the fault. Base 1654 segment zero still had selection zero and indirect [0,1,0,0] before the same 063EF15D fault. No verified submission. All 425 focused tests and nine staged suites passed. See target/world65j-test.log, target/ps5-kyty-world65j.log(.err) and target/svtrace/world65j/probes.jsonl.

The [fixed texture publications](world65i-names.tsv) passed [canonical verification](world65i-verify.tsv). The 0093F9C0 role was initially attached as a comment because the function begins at 0093F9B0. The refresh regenerated 59 bodies and preserved the existing header-only status for 0369E590.

The [corrected entry and selector](world65j-names.tsv) passed [reopen verification](world65j-verify.tsv) and all 16 affected pseudo-C bodies regenerated.

## World65k complete material inputs

During normal startup the two fixed records carried opaque mounted TXD tokens 10A6BB4AE40 and 10A67815530. Neither is in the T32 heap starting at 10042730E0 with 131,072 slots. Both fixed bindings now require an exact backing, record and token match when the primary resolver has no owner. The lease holds the published 2D view. Depth does not accept a streamed placeholder.

On T32 registry misses the resolver follows the [original material source map](world65k-names.tsv) at 0854A105..0854A1F1. It checks the current effect and last matching destination, follows direct or full u16 tagged references and requires the live view token to equal the heap base plus 32 times the material ID within the published capacity. Missing handles still need their own original default. The five live indices were [374E,3728,26ED,2720,2707] for two packets and [370C,273D,26ED,2720,2707] for the third. The phase 102DCC27F0 epoch 1425 recorded all 54 material input writes in the preparation summary, three 52-byte pushes, no missing bindings and no supplier errors. Only 957 ordinary draws were sent to the primary, as the material pipeline was still separate.

Job 83 and the fault used table 10A0046DD30, args 10AAB00AA00 and list 10AA7F40480. Base 2882 segment zero retained selection zero and indirect [0,1,0,0] before the same 063EF15D fault. All 429 focused tests and nine staged suites passed. See target/world65k-test.log, target/ps5-kyty-world65k.log(.err) and target/svtrace/world65k/probes.jsonl.

The [material indices and reference table](world65k-verify.tsv) verified on fresh reopen. All eight query copies were refreshed. Of 90 dependent pseudo-C files, 89 regenerated with bodies. The existing header-only 0009B250 remained unavailable. The body of 0854A0C0 uses the named reference and default tables.

## World65l material pipeline and first read

The 0-5136 plan now validates the five owner claims, matches 18 descriptors, and assigns binding 8 a five-image Vulkan layout. If fewer distinct indices are live, unused entries repeat the first leased element while binding 17 carries the actual count. The mixed pool budgets 3,861 storage buffers, 24 sampled images and nine samplers for this workload. Native mesh preflight prepares sampled reads before opening the depth rendering scope.

Normal startup phase 102DCBE7F0 epoch 1745 slot 2 generation 582 prepared all 960 descriptor sets, 22 distinct pipelines, 3,882 writes and 46,092 push bytes. The plan covered 18,650 groups. The first-read check for image FF386736D0 stopped recording before the draw loop. Its message reported an open scope, but the job has not yet called begin rendering here. The generic check passes the dynamic-rendering flag as the scope flag. No draw count is claimed for this run.

The scene sampled record was 10055D8860. All nine pairs of sampled and storage mip records were present from 10173BB480 and 10173BB4A0 at stride 40h. Job 83 table 10A1506F370, args 10AAD2A7700 and list 10AA8FE0180 joined the fault at row 1829 segment zero. Selection zero and indirect [0,1,0,0] preceded the write to 8. The 433 focused host tests and 23 reader tests passed. See target/world65l-test.log, target/world65l-prim.log, target/ps5-kyty-world65l.log(.err) and target/svtrace/world65l/probes.jsonl.

## World65m complete depth recording

The streamed owner had already uploaded levels 3 through 7 of the eight-level material image and transitioned that range to SHADER_READ_ONLY_OPTIMAL for sampled reads. The reader now uses the exact resident suffix validated by streamed_view_for_snapshot for partial sampled STREAMED_OWNER bindings. It leaves the other levels alone. The boot confirmed base mip 3 and count 5. Reader errors now include the affected depth resource.

Normal startup at phase 102DCF67F0, epoch 1902, slot 0, generation 634 recorded 960 depth draws and 18,650 mesh groups on the primary command buffer. The plan covered 960 sets, 22 pipelines, 3,882 descriptor writes and 46,092 push bytes. No submission or visible depth result was observed.

Job 83 phase 35 prepared CS619 with 726 groups, one segment and 3,347 triples. Rotating image 10055D9280 was shader readable. Pyramid 10175AB580 still had CLEAR / TRANSFER_WRITE in TRANSFER_DST_OPTIMAL. Neither pyramid generation nor culling dispatched. Table 10A0046DAF0, arguments 10AABECA880 and list 10AA8E00900 joined at row 2340 segment zero with selection zero and indirect [0,1,0,0] before the write to 8 at 063EF15D. See target/ps5-kyty-world65m.log.err and target/svtrace/world65m/probes.jsonl. 433 focused host tests, 73 primitive tests and nine staged checks passed.

## World65n depth pyramid

The job 65 list walk now returns a frame generation only after successful traversal and full draw recording without omissions. The engine gate at 02E369DF then drives 01352640 outside the diagnostic closure. The verified 1280×720 path uses the mounted stages, hashes and side records described in world64d. The Vulkan recorder preflights all three routes before dispatch. It binds the live rotating view and depth-only scene alias, two frame ring slices of 20 and 16 bytes, the stage sampler and individual target mip views. The user payload starts with four relocated descriptor words followed by the inverse extents. Job 66 needs a separate billboard producer and still only reports its plan.

At phase object 102DCA3690 flags 9090BFFF, epoch 1847 slot 2 generation 615, all 960 draws and 18,650 groups recorded. CS329 recorded 64×32 groups, CS311 recorded 4×2 and CS308 recorded 1×1. Job 83 saw all seven levels of 1005419380 sampled at compute. It saw the nine mips of 101759C300 in GENERAL except levels 3 and 7, which the continuation passes had transitioned to shader reads. This is evidence of command recording and barrier order. There is no submission or GPU output confirmation.

Phase 35 prepared 726 CS619 groups with 3,330 triples. Work 102DCA9FE0, table 10A0046EBD0, arguments 10AACDCA800 and list 10AA8B01380 joined at proxy row 2412 segment zero. CPU selection zero and [0,1,0,0] preceded the same 063EF15D write to 8. Local evidence lives in target/svtrace/world65n/probes.jsonl and target/ps5-kyty-world65n.log(.err). All 439 focused host tests, 73 primitive tests and nine staged checks passed.

## World65o first instance culling dispatch

Normal startup at epoch 1547 slot 2 generation 514 recorded the 960 draws and all three depth passes at phase 102DC87360. Job 83 phase 35 matched the producer by frame, work 102DBBBC70, rotating backing 10055D9280 and pyramid backing 101491FE80. Both complete views transitioned to SHADER_READ_ONLY_OPTIMAL at binding 4. The retained stage 5-619 recorded 716 groups at first lane zero, with the work-record array bound, followed by a storage-write dependency for compute and indirect reads. The next group is CS624 with no intervening flush. This is the first of seven groups. The remaining groups and final flush have no completion claim.

Proxy defaults and draw still used table 10A0046D9A0 with arguments 10AACB6CC00 and list 10AA88A2900. The CPU bytes of row 26 segment zero remained [0,1,0,0] and selection zero. GPU storage is separate and the frame did not submit before the write to 8 at 063EF15D. These CPU bytes cannot validate GPU culling. Evidence is in target/svtrace/world65o/probes.jsonl and target/ps5-kyty-world65o.log(.err). All 443 focused host tests, 73 primitive tests and nine staged checks passed.

[Billboard bindings](world65o-names.tsv) and [fresh verification](world65o-verify.tsv) cover 13 sites. IDA preserved g_billboardInstances, named 12 additional sites and regenerated all three affected pseudo-C bodies. The captured shell 1018774F80 carried 801 entries and write records 1018815060, 1018815040 and 1018815020 with state and flags zero. The legacy ID was zero. Its semantic is available through the mounted class one side record. The selected resource, its initial contents and its lifetime require separate checks.

## World65p mask restore

The build added CS624 pipeline preparation and separate [geometry and billboard lookups](../ps5-instance-culling-contract.md#cs624-input-ownership). The 449 focused host tests, 73 primitive tests and nine staged suites passed. Normal startup stopped before the new lookups. The 18 geometry and structured-ring IDA annotations had identical fresh verification tables for the trial and canonical databases despite differing file hashes.

In target/svtrace/world65p/probes.jsonl events 556 to 559, thread 27744 and HAL 1115B73350 had context zero. The mask used a live depth attachment and one rectangle. The mode 2 rectangle at 01A1F17A returned to 01A1F2EF and the mask write reached 0258919C in mode 4 with reference zero. The exception in target/ps5-kyty-world65p.log is a read at address 1221E from 01A1E1C4. The end-mask method inlines mode 6 instead of calling 08CF7C50. Its separate raster reconciliation at 01A1E31E also uses the absent console context. The stock CPU stack handling, flag updates, alternate mode 8 and render target pop must survive.

## World65q mask fix and CS624

01A1E1B6 now restores mode 6, reference, depth and the previous colour class on the native child. 01A1E31E restores raster state and rejoins the stock selector cache write at 01A1E334. Live contexts replay the displaced loads. Both paths passed the extended mask emulator tests. Normal boot did not enter the intermittent path. All 450 focused host tests and nine staged suites passed.

Epoch 2056 slot 1 generation 685 recorded the 960 depth draws, three pyramid passes and 729 CS619 groups. CS624 prepared its pipeline at segment 1 with 302 groups and no flush. Binding 3 retained 960,000 bytes at 10AA9850000. Binding 4 retained 608,000 bytes at 10AAFFAA9D8. The latter is not 16-byte aligned, so binding the containing allocation at that offset requires alignment handling. Binding 13 lane zero had 802 records of stride eight and offset zero. Binding 8 failed the structured read contract for lane 1, root 10188F79A0 and alias 10188F79E0 with generation 2882 and range 44. CS624 did not dispatch.

The stock job 62 [44-byte writer](world65r-billboard.c) is absent from the previous three native close sites. 0131FD30 remains header-only in Hex-Rays after regenerating the [world65p references](world65p-verify.tsv). The other 22 bodies regenerated. The [world65q batch](world65q-verify.tsv) verified 23 sites with matching trial and reopen reports and 22 full pseudo-C bodies. Both database file hashes differed from their respective trials.

Table 10A0046DDF0, args 10AAC52AD80 and list 10AA8260900 met at row 1916 segment zero before the same 063EF15D fault, with no submission. See target/ps5-kyty-world65q.log(.err) and target/svtrace/world65q/probes.jsonl.

## World65r billboard record publication

At 013212B1 the fourth structured close checks the selected child and uses the same backing refresh as the three other post-default writers. Its map destination is at RSP +5A0h. The staged checks and the post-default close Unicorn test passed. The normal boot reached 013212B6 with child 10188F79A0. The eleven dwords matched the [manual writer excerpt](world65r-billboard.c), including the live word 44340000. The original slot selection and failure branches remain in place.

At epoch 1838 slot 2 generation 611 the title recorded all 960 depth draws and three pyramid passes. This time phase 35 ordered the groups 624, 619, 625, 634, 629, 639, 621. CS619 correctly did not run past CS624. The CS624 preparation previously attached to the CS619 continuation was therefore missed. The writer trace proves the data reached the close. A native lease for the consumer still needs confirmation.

Table 10A0046D720, work 102DE33E00, args 10AAC82A700 and list 10AA8561500 joined at proxy row 1607 segment zero before 063EF15D wrote to 8. See target/ps5-kyty-world65r.log(.err) and target/svtrace/world65r/probes.jsonl.

## World65s phase 35 order

CS624 uses 16 descriptors and ten push words. Bindings 3 and 4 snapshot the CPU-written geometry ranges into frame-owned Vulkan storage at offset zero. The source ending in 9D8 is not aligned for a 16-byte storage offset. Binding 8 reads the 44-byte record and binding 13 retains the selected output view. The [writer and close](world65r-names.tsv) were [verified on reopen](world65r-verify.tsv). All eleven words at 10768DB500 for child 10188F39A0 matched the writer, including 44340000.

At epoch 1946 slot 2 generation 647 the title recorded 960 depth draws, three depth reductions and 720 CS619 groups. Phase 35 selected 619, 625, 624, 634, 629, 639, 621. The code only prepared CS624 when it was next, so this run never tested those bindings. CS625 uses technique 1 pass 1 with the same descriptor layout and a distinct pipeline key.

Work 102DC7ABB0, table 10A0046B530, args 10AAB45AE80 and list 10AA8391780 joined at row 1063 segment zero. CPU selection remained zero and args were [0,1,0,0] before the write to 8 at 063EF15D. No submission. All 453 focused host tests and nine staged checks passed. See target/world65s-test.log, target/ps5-kyty-world65s.log(.err) and target/svtrace/world65s/probes.jsonl.

## World65t billboard bindings

The phase 35 callback prepares CS624 and CS625 through the first capacity flush, with separate pipelines and shared geometry, billboard leases and pyramid views. At epoch 2078 slot 2 generation 693, CS624 retained segment 0 (302 groups) and CS625 retained segment 2 (187 groups). CS619 did not dispatch ahead of CS624. The 960 depth draws and three reductions were recorded.

The two snapshots covered 960000 and 608000 bytes at zero buffer offset. Child 10188F7A00 matched binding 8 and all eleven words at 106DBFFF00 matched the writer. Binding 13 selected lane zero of shell 1018774A80, root 1018ADA3E0, generation 277, with 801 records in 6416 bytes. A valid lease does not establish initial atomic values. Both billboard dispatches remain pending.

Work 102DC89E70, table 10A0046E8D0, args 10AAC4F8800 and list 10AA822FD00 joined at row 2949 segment zero. CPU selection was zero and args [0,1,0,0]. The proxy still faulted writing to 8 at 063EF15D before submission. The mask restore probe installed without a hit. Nine staged checks and 453 focused host tests passed. See target/world65t-test.log, target/ps5-kyty-world65t.log(.err) and target/svtrace/world65t/probes.jsonl.

## World65u ordered culling

The native branch at 035099F6 initializes three dedicated coherent allocations after 035099DE. The initial pair is inferred from the matching CPU seed and CS58 next-slot reset. Stock supplies no initial span for these GPU roots. The constructor writes only the logical count after validating all three mappings. The receipt belongs to the allocation generation. Job 66 reads feedback into the CPU mirror, so later dispatches must never upload that mirror over live results. See the [named sites](world65u-names.tsv) and [fresh IDA verification](world65u-verify.tsv). The two fields inside 0BF2AF50 have offset aliases in its repeatable comment. All three affected pseudo-C bodies regenerated.

The normal boot observed shell 101876CA00, roots 1018AD1DE0, 1018AD1E40 and 1018AD1EA0 and 801 logical entries. The first two pairs at 03509A30 were [0,3840]. Binding 13 retained the first root, backing generation 179 and range 6416. The separate 44-byte record from child 10188EF9A0 matched all eleven words.

At epoch 2132 slot 2 generation 710, job 65 recorded 960 depth draws and three reductions. Job 83 recorded CS619 (727), CS624 (302) and CS625 (187) with compute barriers. Segment 3 selected CS629. No later segment or capacity flush was recorded. Work 102DCD4B20, table 10A1506C0A0, args 10AAD269F80 and list 10AA8FA0F00 joined at row 28 segment zero, CPU selection zero and args [0,1,0,0]. The write to address 8 at 063EF15D still precedes submission. Neither GPU output nor next-slot reset is verified.

All 470 focused host tests passed. The row 180 fixture verified 2384 staged thunk bytes, native and stock paths, and rejection of 32 damaged bytes. The other nine staged checks passed. Mask restore had no live hit. See target/world65u-test.log, target/ps5-kyty-world65u.log(.err) and target/svtrace/world65u/probes.jsonl.

## World65v and world65w first capacity flush

The native recorder now covers CS629, CS634 and CS639 and the image-free CS621. [The LOD contract](../ps5-instance-culling-contract.md#lod-culling-inputs) lists the producer inputs. The fifth structured close preserves the original 0132110E child test and null continuation. The [IDA batch](world65v-names.tsv) has [27 reopened matches](world65v-verify.tsv). Of 22 refreshed pseudo-C files, 0131FD30 required a [manual excerpt](world65v-lod.c).

World65v recorded 934 depth draws and 7549 culling workgroups in order 625, 619, 624, 634, 629, 639, 621. The trace parser refused an overlong field list. The runtime logs still show the recording and fault. World65w ran the same staged PE, DLL and plan after a new boundary census with a shorter probe list. It recorded 960 depth draws and 7465 culling workgroups in order 619, 625, 624, 629, 634, 639, 621 at epoch 1915 slot 1 generation 637. Both runs stopped recording at the first flush, segment 6. Neither completed the meshlet passes.

The second boot linked the writer at 01321113 to the E836D48C binding by child 10185A78E0, destination 106E4DFF00 and tail 3ECCCCCD. The phase 35 enqueue snapshot matched table input 10AAA7FFA70 and billboard root 1018AE1D80. Work 1024465660, table 10A0046C130, args 10AAB5E8980 and list 10AA8520280 reached proxy row 1436 segment zero. CPU selection zero and args [0,1,0,0] preceded the same write to address 8 at 063EF15D. There is no GPU submission evidence.

For that enqueue, the first two queue views were 1018819620 and 10188195A0. The output views were 10188195E0 and 1018819560. Both capacity words were 40000h. Remaining entries were zero. Worker index 1 selected gate 1, 0BF6DD20 was 4Fh and 0E7BBB11 was 1. This snapshot alone cannot establish the callback TLS flags or the selected queue slot.

All 474 focused tests passed after a test-only fix to move the scheduled segments into a vector. The post-default close fixture, row 180 staged thunk verification and nine stage checks passed. Vulkan 1.3 spirv-val accepted the five locally transformed CS629, CS634, CS639, CS664 and CS665 modules. Local evidence is target/world65w-test.log, target/world65v-side.log, target/ps5-kyty-world65{v,w}.log(.err) and target/svtrace/world65w/probes.jsonl.

### world65x meshlet reservation

Normal startup reached phase 35, work 102DC04E90, table 10A1506AEB0, epoch 1968. Job 65 recorded the equivalent of CS670 on slots 0 and 1 (generations 175 and 177), then 960 depth draws and 18,650 groups. The first capacity flush reached CS664 with 26,818 charged, range [0,5841), 92 groups, pipeline zero and capacity 262,144. The matching CS665 inputs had table flags 3, shared flags 778001FFh, mode one, extent 3840 × 2160 and 2,983 descriptors (blob, 1,194 sources and 1,788 mesh entries).

CS665 stopped before dispatch. The four runtime-LOD gathers at shader PCs B34h, B9Ch, C08h and C6Ch require an extension absent on this device under the existing lowering. SPIR-V validation alone missed that device requirement. The stock proxy setter still faulted at 063EF15D reading address 8 before submission. No reset after CS665, finalized rows or visible 3D output verified.

The staged attach resolved all armed imports. All 505 targeted host tests passed. The canonical database reopened with 24/24 exact annotations and all six affected Hex-Rays bodies regenerated. Local evidence lives in target/ps5-kyty-world65x.log(.err), target/svtrace/world65x, target/world65x-side.log and target/ida-world65x.

### world65y meshlet finalization

The normal boot recorded 960 depth draws and all eight culling segments at epoch 2154, slot 0, generation 719. CS624/619/625/629/634/639/621/621 recorded 302/737/187/1784/4212/245/6/385 groups (7,858 total). The two CS664 reservations covered [0,5924) and [5924,6318) in 93 and 7 groups. Both CS665 dispatches used 3,039 entries and reset the same vector to [0,1,1]. CS671 recorded 20 groups for 1,268 mapped rows, 6,318 argument slots. Recording did not reach submission.

Phase 35 job 83 and the faulting proxy shared table 10A0046E090. At 001ADCA9 pass 10A6E592620 held the two native handle words [0,1]. At 001AE14C the packet at 7EE59C3E0 selected primary row 2517 (9D5h), segment zero, shift zero, geometry 1085C043980, mesh 1085C043CF0. The setter received 2A388935h, derived from the truncated CPU address. It attempted a write to 8 at 063EF15D after reading pass+168h outside the 16-byte handle. The CPU template still read [0,1,0,0]. This says nothing about the GPU selection buffer FF3A88A750 or arguments FF3A882650. Bind the full table and current generation before truncation and consume the GPU row.

The staged attach passed. All 506 focused host and 17 shader tests passed. The mounted CS664/665/671 modules passed Vulkan 1.3 spirv-val. CS665 now has 16 explicit-mip fetches, four level queries and no AMD gather requirement. Canonical IDA reopened with 10/10 exact matches. Both affected pseudo-C bodies regenerated with no fallback and eight query slots refreshed. Local evidence includes target/ps5-kyty-world65y.log(.err), target/svtrace/world65y, target/world65y-final-test.log, target/world65y-shader-test.log, target/world65y-side.log, target/world65y-vs.log and target/ida-world65y.

### world65z primary proxy producer

At epoch 2049, slot 0 generation 683, phase 35 job 83 recorded both flushes and CS671 for 1,263 mapped rows. The new GPU command buffer FF3B05CE50 contains space for 6,286 indirect mesh draws at stride 12. The primary hook at 001AE14C received the same table 10A0046E0E0, packet 7EE59C3E0 and owner 10A0044F898. Base C99h with segment and shift zero yielded native word 18000C99h. Selection came from the frame-owned storage, independent of the truncated console pointer.

The hook refused before emitting a draw and reached its own UD2 at 910051289. The previous stock layout read at 063EF151 and fault at 063EF15D did not run. The stderr tail truncated during formatting, so this run does not identify which binding failed. Probe 001ADCA9 separately showed viewport [0,0,1280,720,0,1], six colors, depth 10055A8C10 (the job 65 depth attachment) and a zero scissor. The opaque state block starts zeroed. Its initial crop branch alone does not carry the existing 019889D0 worker scissor forward.

The staged PE passed the attach and primary hook replay, native cleanup and rejection tests. The mounted stage 0-2262 passed Vulkan 1.3 spirv-val. All 514 focused arena-host and ten device tests passed. Reopened IDA verified 22 annotations, three pseudo-C bodies regenerated and eight query slots refreshed. Evidence in target/ps5-kyty-world65z.log(.err), target/svtrace/world65z, target/world65z-vs.log, target/world65z-final-test.log and target/ida-world65z.

### world66a primary proxy attachments

Normal startup reached 001AE14C in phase 35, epoch 2135, slot 2 generation 710. CS671 finalized 1,265 of 6,276 rows for table 10A0046DD10. Job 83 used that table at base 1100. The primary prop_batch_slod_regiontint_cpv pass selected 0-2262. Native attachment lookup rejected colour slot 0 before draw or submission. The 063EF15D console access did not recur.

011E3B20 supplied six colour records and depth 10055B2210. The viewport was 1280 by 720. The pending frame scissor was [0,0,16383,16383] with crop disabled, while the proxy had an empty rectangle and a job scope without a frame. Use the active worker key in that case, preserving explicit frame checks. This last change awaits live verification. All 515 focused host tests passed before that adjustment. Local evidence is in target/ps5-kyty-world66a.log.err and target/svtrace/world66a/probes.jsonl.

### world66b keyed scene attachments

Normal startup reached epoch 1959, slot 0 generation 653. Job 65 recorded 960 depth draws and CS671 finalized 1,265 rows. The primary proxy used job 83 table 10A0046EA20 row 2721. The scissor now matched the pending frame [0,0,16383,16383] with crop off. All six colour slots and depth resolved. Colour 0 wrapper 10175181C0 referenced backing 1013EE7000, engine format 1D and 1280 by 720 pixels.

The 001AE14C primary draw stopped during mesh pipeline creation with "stencil state without a stencil aspect" for depth record 10055BA2D0. No primary draw or submission was verified. See target/ps5-kyty-world66b.log.err and target/svtrace/world66b/probes.jsonl. All 26 keyed and 516 host tests passed. Reopened IDA verified 13 annotations and regenerated 0386AD90 and 011E3B20.

### world66c primary mesh recording

Epoch 2139 slot 0 generation 712. Job 65 recorded 960 depth draws. The phase 35 table 10A0046BD70 had 6,276 argument rows and CS671 finalized 1,265. The first 001AE14C prop_batch_slod_regiontint_cpv command used stage 0-2262 and row 1477, indirect FF3AB6DD50 + 453C (1477 times 12). The probe at 001AE255 reached its 16-hit limit. This proves command recording and engine continuation. GPU completion and visible output remain open. A MeshShaderRead declaration for 10D195928D0 lacked an owner.

The next fault read address 8 at 063EF33C, return 001AE180. 001AE178 saves the table and calls 063EF260. The CPU mirror and dirty minima update precede the pass+168 and +178 console metadata reads and AGC calls. 001AE180 uses owner+A4 mask 4 to choose private owner+88 or table+38 plus 16 times the base row. A null argument source skips the draw. This trace did not distinguish the live predicate. Mounted stage 0-2262 PC130 tests USER[10] bit 28. With a cleared word the PC138 branch reaches PC228 without selection or queue loads.

Evidence in target/ps5-kyty-world66c.log, its .err companion, target/svtrace/world66c/probes.jsonl and target/world65z-vs.log.

### world66d cleared mesh recording

The 063EF328 probe observed index 0 cleared in the CPU mirror. 063EF330 retains the original CPU tail while omitting both console register calls for the installed thread state. The original 001AE178 table save and 063EF260 call run before the draw bridge. Non-private arguments use the same GPU row as the selected arm, with a zero selector. A private null source skips like stock and a non-null private source still needs its own native producer.

Epoch 2141 slot 2 generation 714 recorded both 001AE14C row 0x9E6 and 001AE178 row 0xB74 at offsets 0x76C8 and 0x8970 of FF3AB4DD50. The 063EF33C fault did not recur. The next 001AE14C refusal was prop_batch_lod 0-1859, row 0x4A7. All 517 host tests and staged checks passed. The new primary and cleared commands still lack submission evidence. See target/ps5-kyty-world66d.log.err and target/svtrace/world66d/probes.jsonl.

### world66e shared mesh program

Epoch 2081 slot 2 generation 692. The primary and cleared commands recorded with 0-2262 and the byte-identical 0-1859 variant. The eight sampled draw messages cover six effects including prop_batch_lod, prop_batch and prop_batch_retroreflection. This is a lower bound from diagnostic logging. Table 10A1506E500 had both mapped and unmapped rows.

A later prop_batch_lod call at 001AE14C, row 0x178, stopped while preparing buffer_stride_7 for A[733] record 102C335E20. The native binding carried no element stride. Do not infer this record's stride from prior instances. GPU submission and gameplay remain open. See target/ps5-kyty-world66e.log.err, target/world66e-merged-test.log and the [shader comparison](../ps5-instance-culling-contract.md#primary-list-shader-aliases).

### world66f structured view stride

Normal startup reached 001A95AD with semantic B75 (slot 733), resource 102C76AC20, view 102C76AC60, count 2 and stride 64. The earlier missing-stride stop did not recur. 001AE14C reached prop_2lyr_batch technique 0 pass 0 on row 1715h. Vertex family 0 ordinal 1829 has a different program hash, 2515201077AE5D58. Its contract remains unverified. A MeshShaderRead declaration for 102C7467E0 still lacked a native owner. The run did not verify frame submission.

For the next batch, compare the affected mounted pass family offline. Include shader inputs and descriptors, the selected and cleared paths, private argument production, resource access and frame submission. Record unresolved conditions for targeted probes and verify the batch with normal startup. Local evidence is in target/svtrace/world66f/probes.jsonl and target/ps5-kyty-world66f.log.err.

### world66g proxy mesh family

The [offline selection survey](../ps5-instance-culling-contract.md#linked-mesh-list-family) found 1,324 candidate passes and 478 distinct mesh ordinals among 20,749 fast-launch passes. All 136 independently translated mesh modules passed Vulkan 1.3 spirv-val. With default feature flags 287 complete pass plans across 67 vertex ordinals reached the shared bank handoff, including 49 of 74 pass-zero candidates. Open groups include 499 runtime-indexed image accesses, 152 non-USER10 selectors, 100 bindings shared with fragment shaders, and 76 table predicates. Local results are in target/world66g/offline.tsv. All 521 host and 17 targeted shader tests passed.

Normal startup recorded prop_2lyr_batch 0-1829 at 001AE14C in job 69, epoch 2139 slot 0 generation 712. Row 17CBh used word 180017CBh and indirect byte offset 11D84h. A cleared prop_batch draw followed at offset 5D0h. Some MeshShaderRead keys still lack tracker ownership. prepare_mesh_reads supplies a separate buffer barrier. Submission, completion and a visible world frame remain unverified.

Job 70 then applied its inherited scissor. The fault stack contains 0031CDB3 after the single-geometry call to 0009B250. RSI 10B4F0FEA50 and RDX 10A6D9ED440 each contain successive 16-byte ordinal/linked pairs. At 0009D074 both +30h loads read ordinal 3 as a pointer. The four comparisons, the +56h constant base, +79h primitive and linked vertex flags at [pass+8]+38h are incompatible with native handles. Keep the 0009BB00 callback, A4C84 TLS maintenance, A1B60 cleanup and original variation loop. See target/ps5-kyty-world66g.log and its .err companion.

[Fourteen sites](world66g-names.tsv) passed [canonical verification](world66g-verify.tsv). The verified pin 30fa20c79036d40b9f6a3e530f262ad9498b8ce473bea040d142516dc92784a3 was distributed to all eight query copies. Hex-Rays regenerated 0031CB40. For the oversized 0009B250, the header-only fallback is supplemented by target/pseudoc/00/0009B250.manual.c.

### world66h model pass handoff

At handoff the last live result was world66g. The two subsequent verification runs are recorded below.

The installer adds three byte-checked sites to the existing native material installer. The original variation selector, per-item callback, TLS initialization and cleanup, primitive reset and fixed-state iteration stay in the retail function. A thread outside the native render block replays the displaced instructions. Within it a failure is reported by phase and stops before a stale draw.

| Inline operation | Native work | Original continuation |
|---|---|---|
| 0009B44A | Resolve R13 and R15D through the mounted selector and existing material binder. Save the original variation at RBP-268h. | 0009BB00 callback |
| 0009BB48 | Capture the selected model item, opaque pass, raw root and indexed or mesh operation. Hold the operation on the calling thread across CPU callbacks. | 000A4C84 TLS maintenance or 000A1B60 on the original no-draw path |
| 000A4CDF | Reacquire the raw vertex lease, declare its access, require a native indexed or mesh emitter. | 000A615D primitive restore, then pending state and iteration |

The fallback call at 000A7B10 passes zero instances to 00300380. Its direct leg clears the linked scalar through 00920E20. The verified mirror store at 00920EB1 uses context+1E6A8 and the next CPU instructions update nine dirty minima. The native mesh path now reads this same mirror. Vulkan mesh workgroups come from the leased meshlet header. Preserve separate handling for pre-existing descriptor ownership, a live indirect/culling choice and command-lane transitions. The nonempty alternate meshlet-set array and higher mesh tiers remain unserved. The reused binder conservatively invalidates all stage groups when a handle changes. Its dirty mask can exceed the old-to-new per-side delta. No live validation of these transitions has occurred.

The [13 new instruction sites](world66h-names.tsv) passed [fresh reopen verification](world66h-verify.tsv) and the text export was refreshed. All eight query slots match ba841ee155da244353aa414cd4eff2e7d001f45f1feac99aaa531dd1b918f155. The regenerated body of 00920E20 and the manual 0009B250 control-flow excerpt are in target/pseudoc/00. Hex-Rays still returns only the header for 0009B250.

#### Tooling and resume checks

- The ignored mesh_route::proxy_census::mounted_proxy_family test reads the local shaders.rpf through SKYLINEVICE_SHADERS_RPF and writes the optional SV_PROXY_CENSUS TSV. The present run used F:/GTAVIPS5/shaders.rpf directly. The allocated-lane matcher requires proven spill provenance for alternate inline lanes. With default features 311 of 1,324 candidate passes across 77 vertex ordinals reached descriptor planning, including 50 of 74 pass-zero candidates. Remaining failures are listed in target/world66h/offline.tsv. The denominator is a structural candidate set across the catalog, not gameplay coverage.
- target/world66h-merged-test.log records 537 passing host tests. target/world66h/shader-test.log records 18 passing shader tests. The release build and attach gates passed with 987 imports, 1,060 exports and no unresolved armed imports. All three model thunks passed tools/title-startup/tests/prim/test_ps5_model_pass.py. It compares ELF and stock PE bytes, native handoffs and original replay targets in the staged PE.
- Each verification boot uses a fresh boundary census against the staged PE. Recheck the reported turquoise transition artifact separately.
- The Xbox source survey and unpacked PS5 identity checks are in [the shader contract](../ps5-instance-culling-contract.md#xbox-comparison). The Xbox game copy was not opened or run. [Baked BVH reuse](../vulkan-rt/baked-scene-conversion.md#archive-and-reuse-follow-up-2026-12-12) is still a separate streaming and native acceleration structure integration task.

### world66i model visibility

Both normal runs used world66h stage `f9047700e4951ca305b16aa082d2c98d005eb49e69e604f5d9e1ccf3636741de`. The two pre-boot censuses each counted 1,832 uncovered sites among 5,116 edges, spanning 327 renderer entries. Logs and captures are local under `target/` with prefixes world66h and world66ht.

- The intro reached 450 frames. Job 69 recorded the prop_2lyr_batch draw. Job 70 passed 0009D074 and reached the native phase 2 refusal at 000A4CDF for aggregate work. The deliberate stop preceded world submission.
- The [probe](world66i.probes) at 000A4C8D captured the caller chain 0634FEF5 → 06346C45 → 003231B1 → 0031CDB3. The effect registry identified terrain_lod_grass_wetness, selector 0, pass 0, VS6303, hash 5aa8505e22d5f40c. TLS flags 1043h, tier 8, pass byte 10 equal to 10h, wrapper word 033E0007h, mode 1 and a null alternate transform select seven meshlets in one forward group.
- Static analysis of 000A7B10 → 00300380, 01319F00 and 063EEB00 identifies the forward cull and its GPU consumer. The live probe established the inputs only. See the [shader and resource contract](../ps5-instance-culling-contract.md#model-visibility-on-job-70).

[31 instruction sites](world66i-names.tsv) passed [canonical reopen verification](world66i-verify.tsv). Added 26 names and retained five existing names with role comments. All eight query copies use SHA-256 `81356f482b0c37080d0854323278b93d067254681db3fb2eede700debe8b0999`. Hex-Rays regenerated 00300380, 01319F00 and 063EEB00. 0009B250 still needs its separate manual excerpt. Zword sync verified 15,962 mirrored names at revision 5.

Mounted census with F:/GTAVIPS5/shaders.rpf and default features identified 2,401 structurally matching graphics candidates across 402 vertex ordinals. 1,925 reached binding plans including the private queue claim. Pass zero reached 267 of 269. The two remaining pass-zero export failures are VS1088 and VS1122. For terrain, pass zero succeeded. Passes 1–3 still fail derivative checks in paired pixel stages 6063 and 6064. All ten compute variations translated, covering eight distinct stage ordinals. See `target/world66i/model.tsv` and the [mounted test](../../../crates/skylinevice-arena-host/src/prim/native_geometry/model_census.rs).

35 focused tests and the ignored mounted test passed. The Windows stage passed all gates with 987 imports, 1,060 exports and no unresolved armed imports. World66i used the same staged PE and census as world66h with arena DLL SHA-256 `6ee18c324d6c8857ef30fe05e7fd5f375991c141deb4ae70718cb063d4839029`. Normal startup reached 450 intro frames. In epoch 1280, slot 2, generation 425, job 65 recorded 476 depth draws and 10,895 groups. The fixed pyramid check rejected 2560×1440 → 1024×512 with ten mips. CS624/625/629 lacked the required current-frame receipt. Job 69 then stopped at 001AE14C on unfinalized row 957 for prop_batch_slod_regiontint_cpv. The new job 70 route remains unverified. Local evidence is in `target/ps5-kyty-world66i.log.err`, `target/world66i-coverage.log` and `target/world66i-run.txt`.

### world66j depth pyramid dimensions

World66i failed upstream of the model handoff. Frame 1280 reached the existing 720p-only check after the job 65 list draws, leaving the depth receipt unavailable for the visibility chain. The engine already selected all three passes for 1440p. The final block had one more output than in world66ht.

| Engine source → pyramid | Mip count | Stage and workgroups for output levels 0–3 | Levels 4–7 | Remaining levels |
|---|---:|---|---|---|
| 1280×720 → 512×256 | 9 | CS329, 64×32 | CS311, 4×2 | CS308, 1×1, writes 8 |
| 2560×1440 → 1024×512 | 10 | CS329, 128×64 | CS311, 8×4 | CS309, 1×1, writes 8 and 9 |

The original ELF at 01352D7C–01352DAE subtracts the output level from the level count, limits outputs to four, adds that count minus one to the default technique base and publishes a 24-byte pass record. 01352F4A reads the preceding level. 013530E0 dispatches ceil(width/8) × ceil(height/8) × 1. Zword returned partial coverage for 01352640. The instruction bytes and named Hex-Rays body resolve the selection arithmetic.

The job 65 path now checks the mip count against the actual image and the sixteen-entry view arrays. The title still supplies source and destination sizes. [Depth planning](../../../crates/skylinevice-arena-host/src/sched/depth_pyramid.rs) pins nine first-stage hashes and four continuation hashes from the mounted archive. [Image selection](../../../crates/skylinevice-arena-host/src/sched/depth_pyramid_images.rs) validates native dimensions against the engine backing and retains each individual mip view. The pyramid receipt is published after recording the entire chain. Job 66 remains diagnostic.

[Four instruction sites](world66j-names.tsv) passed [reopen verification](world66j-verify.tsv). The verified IDA SHA-256 `d676eebed715fa4e667d5c8add568542070d647eb0171338857248bf15d55d41` was distributed to eight query slots. Hex-Rays regenerated 01352640 and Zword sync verified 15,962 mirrored names at revision 5.

The normal boot used arena DLL `23e778d391f5d3cb9efc21f03cae354b1fc31b784ad390f60a25c2fe3b673f19`. The stage and pre-boot coverage matched world66i, with 1,832 uncovered edges at 327 entries. The intro reached 450 frames. In epoch 1266, slot 0, generation 421, job 65 recorded 476 depth draws and 10,947 groups. CS329, CS311 and CS309 recorded the ten-level chain. CS665 bound 2,983 sources. Job 69 passed the previous proxy stop.

Job 70 recorded CS656 and indirect draws for terrain_lod_grass_wetness (seven meshlets), standard, standard_emissive_layer, standard_anisotropy_dirt and standard_ground. These are first observations per pass. The first failure was a phase 2 refusal for standard_2lyr_pxm pass 0, VS2715 hash e68f78d02195ba4f. World submission, completion and visible rendering remain unverified. Local evidence is in `target/ps5-kyty-world66j.log.err`, `target/world66j-coverage.log` and `target/world66j-run.txt`.

The integrated release test selection passed 50 tests with one mounted test excluded. See target/world66j/suite.log.

### world66k model list addressing

The mounted VS2715 at PC A0 adds the same two scalars as VS6303 in the opposite order. Both require the full dword selectors, destination v0, the group register loaded from LDS and the scaled block in VCC_LO. VS847 interleaves index and block extraction differently, VS733 schedules the descriptor fetch before the address add, and VS2887 preserves USER[10] in s34 before using s18 for the group. Each accepted form still requires the input provenance, branch targets, aligned descriptor registers, waits, low 16-bit mask and direct arm.

The prior census filtered out VS2715 before attempting a plan. The mounted test now independently includes fast-launch stages containing the 17-bit extraction literal, even if the strict matcher rejects them. This is a deliberately broad inventory. It includes nested proxy selectors and instanced shaders which also read the upper 16 bits. Neither qualifies for the single-list path on the strength of the literal. Among 527 pass-zero candidates the swapped addition alone matched 302, and the full set of verified schedules matched 393. These counts describe instruction matching only. Five focused shader tests passed. The mounted test planned 2,396 of 12,239 candidates, including 300 pass-zero graphics rows, and lowered all ten compute entries.

The normal boot used arena DLL `023ab6665f77b9e623c46a7c189d951df49ec27725dd1e59f2b2f46614569102`. The stage resolved 987 imports against 1,060 exports. The pre-boot census still counted 1,832 of 5,116 edges uncovered at 327 entries. The intro reached 450 frames, then job 65, CS665 and the job 69 proxy recorded. Epoch 1229, slot 2, generation 409 recorded the five effects from world66j and standard_2lyr_pxm, one group and one meshlet. These are first observations per pass. The original CPU continuation reached another 0009B44A phase 0 call, where structure_lod_wetness pass zero requested a relative scalar at ID 1 from prebuilt slot 1. No world submission or presentation was verified. Local evidence is in `target/ps5-kyty-world66k.log.err`, `target/world66k-coverage.log`, `target/world66k-run.txt` and `target/world66k/model.tsv`.

### world66l wetness material analysis

Mounted structure_lod_wetness pass zero uses twelve user dwords. VS6257 (c86b681206be16fd) copies USER[10..11] to s32..33 at shader PC 14, then reuses s18 for the group. The follow-up selector matcher tracks a proven copy in an ordinary SGPR. The sixth selector test checks this case. PS5996 (d5448b760be4ced1) carries a scalar table offset through VCC_LO across vector-only VOP3 MAD and MAC operations at PCs 644–744. Preserving that fact permits the implicit-LOD sample at PC 7C0. Both stages consume the relative offset in USER[11] against USER[2]+540h. The mesh stage reads the texture ID at byte 12 and the pixel stage reads IDs at bytes 0, 4, 8 and 16. The mesh stage queries width at PC 4C8 and loads a texel at PC 6A0 through a 1D view. Pixel material samples use 2D views. These are shader-local offsets, separate from the ELF sites in the canonical database. Eight targeted shader tests passed and the pixel stage lowered offline. These follow-up changes were outside the world66k boot.

The native path [joins the two shader stages](../ps5-instance-culling-contract.md#job-70-prebuilt-material-and-typed-texture-arrays) at a private material buffer. The D1 width query emits a scalar OpImageQuerySizeLod. The sampled D1 and D2 arrays have separate descriptor counts. Eight bindless shader tests and 36 host tests passed. Both mounted shaders passed Vulkan 1.3 spirv-val. The mounted family test validated both scalar pushes and the shared binding. It planned 2,467 of 12,239 graphics candidates and lowered all ten compute entries. Of the 307 pass-zero graphics plans, ten use a runtime sampled image array. Only structure_lod_wetness has both D1 and D2 arrays. standard_pv_v2 also reads D1. Passes 1 and 2 of structure_lod_wetness use VS6258/6259 and PS5997. These require their own consumer checks before reusing this record layout.

Zword's 0009B250 graph `123c4a14e9ba7fe16a1d1dd7c49791bf14fa206a14d53aae5994dde212406747` and decompilation `2685b242a9367f29b094249146a60a0c3a0e2eeccb8af8abab6f4bd3a7c79ec3` are partial. Original ELF bytes verified [nine inline sites](world66l-names.tsv). The [reopened database](world66l-verify.tsv) and eight query slots have SHA-256 `2576545ff30aa8765440dffe9b68c7bd2acf60c6c6e9c5a10f1a7c286c86a0e2`. Hex-Rays returned a header only. The named manual partial pseudo-C now includes the prebuilt path. Zword sync verified 15,962 mirrored names at revision 5 and canonical lookup resolved 0009B5AA.

The normal boot used arena DLL `ee57c269fde3f01045146a4856dd3c2b71833776c0eb537250ae52bed7acb120`. The stage resolved 987 imports against 1,060 exports. The pre-boot census counted 1,832 uncovered edges at 327 entries. Epoch 1290, slot 0, generation 429 recorded six job 70 model effects. The previous material refusal cleared and 0009B44A bound structure_lod_wetness pass 0, handle 10C36458F60. At 000A4CDF the model phase 2 hook refused while recording one DirectIndexAuto group, then reached its own UD2 at 91002C95B. The last stderr write ends after the outer recording context. The specific resource and cause are unverified. Local evidence is in `target/ps5-kyty-world66l.log.err`, `target/world66l-run.txt`, `target/world66l-coverage.log` and `target/world66l/`.

### world66m wetness view identities

The failure reporter now assembles the root error and material evidence before writing one stderr record. It probes the five independent material references only on recording failure. Normal startup with arena DLL `4e26091eecf09dd70f89245b4b679a2de05b5cc4815d90e454d30666b06509f5` reached epoch 1316, slot 2, generation 438. The loader resolved all 987 imports against 1,060 exports. The pre-boot census counted 1,832 of 5,116 edges uncovered at 327 entries.

The live 32-byte structure_lod_wetness record resolved all five views. These IDs belong to this boot. The draw stopped before descriptor submission.

| Dword | T32 index | Owner | Format | Extent |
|---|---|---|---|---|
| 0 | 182A | streamed-texture | BC1 RGBA UNORM | 256×256 |
| 1 | 182F | streamed-texture | BC1 RGBA sRGB | 512×512 |
| 2 | 1879 | streamed-texture | BC1 RGBA UNORM | 512×512 |
| 3 | 14 | texfamily | RGBA8 sRGB, 1D | 256×1 |
| 4 | 181D | streamed-texture | BC1 RGBA UNORM | 256×256 |

The refusal at 000A4CDF was an empty F75 at table stage 1, field 12. PS5996 loads USER[4]+60h at PC EC. Its last observed read at PC 650 spans bytes 230h through 23Fh. The mounted side table identifies class 3 hash A6D779F9. The next two address fields at 68h and 70h are camera P (07487391) and K (0AFC9DFB). The material data itself follows semantic 7B09BD38 at USER[2]+540h. Local evidence is in `target/ps5-kyty-world66m.log.err`, `target/world66m-coverage.log` and `target/world66m/probe.txt`.

### world66n mesh frame address row

The stock job prologue installs the two table callbacks at 08BD2136 and 08BD215E. The native job route replaces this prologue. [The named sites](world66n-names.tsv) show how 065492A0 and 0654ABE0 read dirty masks from banks five dwords apart, while their payloads share the same source. The chosen row is byte fs:-144h plus byte fs:-3F8h. The original binders capture that sum separately from the loads that test and clear dirty bit 5. The selected ID comes from 0C036B24. The early startup catalog miss in [the historical account](../../history/ps5-frame-context-semantic-inputs.md) applies to that generation. The full FXDB links this semantic in PS5996.

[The mesh reader](../../../crates/skylinevice-arena-host/src/prim/native_geometry/mesh_frame_row.rs) resolves the current semantic from an empty table F address only after checking every reflected alias is read-only. It supplies the 290h bytes at 0C035430 + row × 290h to the normal frame upload. A pending source, existing record or native view keeps precedence. It leaves the stock dirty masks alone. This is a draw-time read of the live row. General replacement of both callback bodies remains open. The selection and precedence tests passed, including all five source indices, missing semantics, invalid TLS and a changed slot.

[Reopen verification](world66n-verify.tsv) covered all nineteen changes. IDA and eight query slots have pin `efc769b40e6a412ac7cab354bcae04b725de89ca4898ad6b2a0ef5b8724f826a`. Nine Hex-Rays bodies were regenerated, including both callback installers and binders, and Zword sync verified 15,967 names at revision 6. Zword reported complete coverage of the installers and binders. The 0318C870 startup path was partial, so the byte checks and the named callbacks establish the source.

Normal boot used arena DLL `62f8658cc24ebef10e2be52132bb7739b2665bbb2fd6f9e72659e405acfa4b42` with 987 imports resolved, 1,060 exports and unchanged pre-boot census (1,832 of 5,116 edges uncovered at 327 entries). It reached 450 intro frames. In epoch 1246, slot 1, generation 414, F75 resolved ID 012D to row zero at 90C035430. The next refusal was F18 at stage 1 field 14. VS6257 PC 484 loads two addresses. PC 520 reads camera P and PC 534 reads the first K vector through the second address. The five material views resolved again.

The log in `target/ps5-kyty-world66n.log.err` records auxiliary IDs 0469, 0045, 023C, 0049. It also shows job 65 publishing T and P while reporting K unchanged, despite the enabled mask being zero. The initial auxiliary hook retains 0049 but replaces the 01BC418F scalar store. Both native camera operations still consult that cell. The other evidence is in `target/world66n/host.log`, `target/world66n/prim.log`, `target/world66n-coverage.log` and `target/world66n-run.txt`.

### world66o camera semantic publication

The auxiliary startup bridge keeps the four resolved class IDs. Retail 01BC4179 loads hash 0AFC9DFB, 01BC418A calls the class 3 lookup and 01BC418F writes AX to CameraConstantSemanticId at 0E3D03E8. The native bridge now mirrors only that fourth word for the CPU camera paths. Both the writer and reader use the same staged symbol. At 0196D65D the mask at camera+6C8h selects the path. On a zero mask 0196D66B checks this word before publishing the zero record. The nonzero path still computes camera constants. Zword returned partial coverage for 01BC4120 and 0196D630. The original ELF and the existing IDA names establish the store and reads.

Normal startup with arena DLL `84e709b073717cead39bae9c61bee704c50e638ea883f996414eb6cfd0a7cb85` passed loader checks (987 imports, 1,060 exports). The pre-boot census found 1,832 of 5,116 edges uncovered at 327 entries. The intro reached frame 450. At epoch 1335, slot 0, generation 445, job 65 reported T and P published and K zero-bound with the observed zero mask. Job 70 recorded six model effects, resolved F75 and passed the F18 stop. The structure_lod_wetness pipeline then refused immutable sampler `00000400 00FFF000 0AF00000 00000000`. It requests fourfold anisotropy. Mesh pipeline creation passed no enabled limit.

The word-width test checks adjacent bytes. Camera tests also cover zero and nonzero masks. Local evidence is in `target/world66o/host.log`, `target/ps5-kyty-world66o.log.err`, `target/world66o-coverage.log` and `target/world66o-run.txt`.

### world66p model sampler state and common textures

Mesh pipeline creation now obtains the enabled device limit when the plan includes an anisotropic immutable sampler. Unsupported and insufficient limits still refuse. PS5996 uses 4× anisotropy at binding 16. At PC 4DC it sets S48 to 3092h and PC 5EC uses this sampler in a depth comparison. The lowered descriptor at binding 17 now carries comparison use through reflection, plan, pipeline cache and Vulkan sampler creation. The instruction controls comparison enablement and the sampler words select the operation. Ordinary and comparison instructions can share identical words and still require distinct bindings. This also applies to the terrain and world raster consumers of the plan.

The [common texture sites](world66p-names.tsv) distinguish texture records from the material bank. Job 70 calls 00929050 at 036A0966 and 036A0A5D in the original ELF. Native rotating constants report the skipped console bind. At a missing sampled model B slot the mesh reader checks the actual class 0 ID, expected view type and source chain, then acquires the native view and lease through the same registry as the depth pass. Existing entries have priority. A missing resource stays unresolved.

| PS5996 | USER[2] | Class 0 | Engine source |
|---|---|---|---|
| PC 1AC | FA0h | C6F8AAEE | 0164E8DE uses 0BE45AE0 → +8h → +28h. Also read at five shared binder calls. |
| PC 328 | 1220h | 12A7C75B | 064B1332 searches for 36529973. 00929083 reads the selected texture from 0C036BD0, then +28h. Array view required. |
| PC 5EC | 7C0h | 78262FB4 | Comparison input. Requires a separate check of the selected cascade source and its format. |
| PC A44 | 14A0h | 136D4AF8 | 0164DE7F reads RetailParticleSharedRoot1D → +8h → +28h. A 1D view is required. |

The initial mesh texture integration covers the array and 1D rows. The other two rows are mapped here for follow-up. Zword reported complete coverage for 00929050 and partial coverage for 0164DB80 and 0654D070. The original ELF confirmed the loads and publications. [Canonical reopen](world66p-verify.tsv) verified 19 sites. The IDA database and eight query slots have pin `17103a33705150631e148e0c7acd367c67d4da60cfc16a13ab3ddf4bd4b48542`. The pseudo-C refresh produced 40 bodies and a header for 0369E590, where Hex-Rays returned no body. Zword sync verified 15,973 names at revision 7.

The split-mode shader test, frame-row precedence test and 73 focused host tests passed. Mounted VS6257 and PS5996 passed Vulkan 1.3 SPIR-V validation. Local files include `target/world66o/shader.log`, `target/world66p/host.log`, `target/world66p/5996.reflection` and `target/world66p/6257.reflection`.

Normal startup with arena DLL `18e917258a0510a7e1693835f1a1ab2e0a0bac82442cc7fb51ea7e908f6d71ea` resolved all 987 imports against 1,060 exports. The pre-boot census counted 1,832 of 5,116 edges uncovered at 327 entries. The intro reached frame 450. Epoch 1234, slot 1, generation 412 recorded six model effects. The new reader acquired the 32-layer mounted R16_UNORM B168 and the one-dimensional A2B10G10R10_UNORM_PACK32 B154. The pipeline passed sampler creation. Descriptor assembly stopped on A4. The failure reporter captured all eleven empty reads listed below. Evidence is in `target/ps5-kyty-world66p.log.err`, `target/world66p-coverage.log` and `target/world66p-run.txt`.

### world66q shared model inputs

The local probe in `target/world66q/probe.rs` builds the initial semantic registry from the mounted init member and extends it with the full catalog. Applying the class 0 lookup and shifting each ID by two verified all eleven slot identities against the live failure list. Field offsets below are bytes. [The annotated sites](world66q-names.tsv) record the sources and alternate branches. The slot numbers identify this mounted pair. Selection uses the published ID words.

| Input | Hash | Shader field | Producer and lifetime |
|---|---|---|---|
| A4 | DAAF2AC8 | PS +260h | 0091E330 selects current average luminance, with the opposite root also present. The explicit-argument path can override it. |
| A144 | 0048742C | PS +300h | Ambient CPU row of 7FCh bytes uploaded for this recording. |
| A146 | 6E8725E4 | PS +350h | First rotating root. Use the same selected 800h-byte structured child and generation lease as the depth pass. |
| A153 | BD93BF83 | PS +3D0h | RetailParticleSharedGridRoot +28h. The shader reads through EFh. |
| A100 | 9B65BDAD | VS +480h | Ordinal 0 of GeometryFreeListReadHashes. Key 8075E6EB, stride 8. PC 554 indexes the row with the low word read at PC 50C. Reuse its upload within the frame and geometry generation. |
| A145 | E9DA8713 | VS +590h | Same stride-48 extra span as CS624 binding 3. Acquire the retained buffer by image, device, full frame identity, source span and arena generation. |
| B261 | 78262FB4 | PS +7C0h | 00930E30 selects the opposite parity scene row. With both low bits set and a wrapper present, read its child. A null child clears the binding. Otherwise the engine uses RetailDefaultZeroScalar2dSlot. 06552CB0 also accepts an explicit texture. Inspect the active choice on failure. |
| B165 | C6F8AAEE | PS +FA0h | All six readers select 0BE45AE0 → +8h → +28h. The volume bank publishes that wrapper at 06419385. |
| A283 | E688861E | VS +0h | 80h-byte CPU row at 0C0321B0. |
| A285 | A96F368C | VS +10h | 154h-byte projection row at 0C032590. |
| A284 | 3D717C13 | VS +20h | 44h-byte camera basis row at 0C032430. |

CPU rows use the live lane plus stack selector. Only empty read-only slots may request them. For the two geometry buffers the registry holds weak references while the recording retains the resources. The model reader leaves engine publications and dirty state alone. Zword reported complete coverage of 0091E330, 0092A310, 00930E30 and 06552CB0. The volume bank 064149E0 was partial. The ELF, existing named pseudo-C and the native texture family census agree on the 06419366 factory call and 06419385 store.

[Reopen verification](world66q-verify.tsv) covered all 32 sites, with 29 names added and three existing names retained. IDA and eight query slots have pin `b67c93a6745043f5bbd344dbcfa9cec0bd1cf4edd32a9b8622623bc97034020b`. The pseudo-C refresh produced 43 bodies. Zword sync verified 15,980 names at revision 8.

The 88 focused host tests in `target/world66q/integrated.log` passed. Normal startup with arena DLL `a7330132b1b1934e7b40dbc94ac8d4c13f31202ce3ccad91d5b307fb642bee06` passed loader checks (987 imports, 1,060 exports) and census (1,832 of 5,116 edges uncovered at 327 entries). Epoch 1300, slot 1, generation 432 recorded the first six model effects. The first unresolved input was A4. The live class 0 ID was 0010h. Ring 1 selected backing 10171747C0 and record 1017174800, whose +18h field was null. The generic view reader stopped there before the other inputs were tried. Local evidence is in `target/ps5-kyty-world66q.log.err`, `target/world66q-coverage.log` and `target/world66q-run.txt`.

### world66r inline grid ownership

The grid constructor in `startup_prim_grid_roots.rs` with flag 8 puts the backing's primary record at +40h and deliberately leaves its descriptor token empty. Both exposure roots and the particle grid use this layout. A matching inline view now looks up the backing first through the shared root registry, keeping its logical offset, range and lease. A separate override can only use its own view. The test cases exercise lookup order and errors. The model reader also observes the cascade selection before attempting the fixed inputs so a failure in one field cannot obscure the independent scene choice.

[Ten IDA sites](world66r-names.tsv) in the two constructors passed [fresh reopen verification](world66r-verify.tsv) against the original ELF. The canonical database and eight query copies have SHA-256 `98bd744bec76fb3d5953bb59ebbeb069f4d6765b4d9ef6048feb6c284d75bc7d`. Both 029936B0 and 081D8040 have fresh named pseudo-C. The Zword mirror still has 15,980 names at revision 8.

The 90 focused tests passed. Normal startup with arena DLL `9edb1ff1715045786b700f268efa4e3e1abd96c651d8209e27a7f19ddd4506c8` recorded the six model effects at epoch 1281, slot 0, generation 426. Job 70 reached seven of the eleven previously empty inputs. A4 selected ring 1 with a 16-byte backing. A144, A283, A284 and A285 selected live CPU rows, A146 selected a 2,048-byte range and B165 had five mips. The first refusal moved to A153. The separate cascade probe only reported a missing token at record +18h. Local evidence is in `target/world66r/integrated.log`, `target/ps5-kyty-world66r.log.err`, `target/world66r-coverage.log` and `target/world66r-run.txt`.

### world66s particle grid and cascade selection

The stock stores at 081D80E0 and 081D810C must be read alongside `tools/title-startup/installers/sched/attach_ps5_row189_rest.py`. The installed row 189 constructor keeps the 32 by 12-byte backing and its raw alias in the native registry. If A153 selects BD93BF83 with an empty guest root, the draw now acquires that generation by cell 0D51BC10 and retains its lease. A live guest root takes precedence.

The mounted test `mounted_model_shared_fields` reconstructs the init and full FXDB class IDs and checks all 13 shared slot keys against the linked pass. B261 uses 78262FB4 and PS5996 PC 5EC performs a depth comparison. The diagnostic now retains the opposite-parity row, flags, wrapper and image identities even on a failed descriptor lookup. A live sampled depth view must match the selected backing and subresources.

All 94 focused tests passed. The normal boot used arena DLL `503bf5d4e90011cc3c41ecc9540a23b8b61a161eccaa015cb209fa836ab468a8`. Both world66r and world66s used staged PE `f9047700e4951ca305b16aa082d2c98d005eb49e69e604f5d9e1ccf3636741de`. Loader checks counted 987 imports, 1,060 exports and no unresolved armed calls. The pre-boot census still counted 1,832 of 5,116 edges uncovered at 327 entries.

After 450 intro frames, job 70 reached `structure_lod_wetness` pass zero at epoch 1355, slot 2, generation 450. The native A153 grid resolved generation 2, range 180h. A100 and A145 acquired 192,000 and 960,000 bytes respectively. B261 (stage 0, field 248) was the sole remaining empty input. Semantic ID 0414h selected parity 1, flags 01A7h, wrapper 1018601E50, texture 10185C5400 and record 10185C5460. This excluded the shared 1001A2B000 scalar. The texture-family registry had neither the backing nor a sampled view, and the inline token was null. Trace the selected shadow writer and its lifetime before binding. No world submission or presentation was verified. Local evidence is in `target/world66s/integrated.log`, `target/ps5-kyty-world66s.log.err`, `target/world66s-coverage.log` and `target/world66s-run.txt`.

### world66t keyed cascade depth

The model reader at 00930E30 and the scene publication at 06452780 select an opposite-parity row of stride 3360h. The ELF starts the phase-local pointer 2F50h into the row, so its +3268h store reaches +61B8h. If either the wrapper or the related bank is absent, the phase loads the index byte at 0BE869C1, copies the wrapper and companion, then copies D8h bytes of related state. A populated row survives changes to the selector. The draw follows the stored wrapper.

| Factory call | Wrapper | Attachment companion | Key | Description |
|---|---|---|---|---|
| 02F2DC13 | 0BE85BA8 | 0BE85BC0 | 00820036 | Height four times width |
| 02F2DCD0 | 0BE85BB0 | 0BE85BC8 | 00820036 | Dimensions from 06449900 |
| 02F2DD7B | 0BE85BB8 | Separate auxiliary path | 00470036 | Conditional 2048 by 8192 |

The first two calls use 0386A690 with usage 48h and format 37h. The keyed factory creates a D16_UNORM image and distinct sampled and attachment views. The registry now retains the sampled handle alongside the weak generation lease. The model reader checks the backing, factory wrapper, inline record at +60h, dimensions, aspect, usage and planner key before retaining the live image. The separate 01BCA250 attachment is never supplied as the sample. The existing graphics image tracker handles the barrier and recording lease. This proves neither that the shadow raster ran nor that its contents are correct.

Zword returned partial coverage for 02F2DB00, 0386A690 and 06452780. The ELF, named Hex-Rays and installed keyed owner supplied the cross-check. [22 annotations](world66t-names.tsv) passed [reopen verification](world66t-verify.tsv) at database and query pool pin `c0c36c691f608f13acf4515e8cedf3dd84875ffeeb4bccf0019a8fd2051c3c44`. Regenerated 13 pseudo-C bodies with no header-only fallbacks. Zword revision 9 verified 15,983 names.

The three keyed registry tests and 94 focused host tests passed. The stage loaded 987 imports against 1,060 exports with no unresolved armed calls. The staged PE hash and census matched world66s. The arena DLL SHA-256 was `6a6a23bcf4db93005dee7f73d1eb20372bbfad3b27ddc9d01f289845f359f8f9`. Local evidence is in `target/world66t/keyed.log`, `target/world66t/integrated.log`, `target/world66t-coverage.log`, `target/ps5-kyty-world66t.log.err` and `target/world66t-run.txt`.

After 450 intro frames, job 70 selected bank one via the opposite-parity row, flag word 01A7h. The registered transient ID was 0164h, interval 36h through 82h. Factory return 02F2DCD5 supplied the sampled 1024 by 4096 D16_UNORM image. The previously missing eleven inputs resolved. The frame recorded ten distinct model effects including `structure_lod_wetness`, `standard_2lyr_pxm_interior`, `standard_dirt` and `standard_2lyr_interior` at epoch 1330, slot 1, generation 442. There was no world-frame submission or visible result.

#### Next model boundary

The next fault was a read at address 8. The 96-byte fault window matches the ELF at 003016EF. The stock routine loaded 1 from the shader metadata field +168h and read a byte at +7 before register writes 0030170F and 00301742. The saved return address 0031E0B0 identifies the 0031E0AB call to `PrepareModelGeometrySelection` (00312650) and its 003127CB tail jump into 00301320. The staged boundary census counts 19 uncovered edges into 00301320, comprising nine calls each from 00309B60 and 00316860 plus this tail. Only the tail is demonstrated here. Zword coverage was complete for 00312650 and partial for 00301320.

Keep the engine predicates, optional callbacks, item index, material owner, selected kind, group-end flag, TLS publication and return behavior. Kind 4 can enter 00312A10 earlier and return 16 to stop. Map that sibling before committing to a single draw hook. The shared entry at 00301320 still carries engine identities and performs a further technique decision via item +40h, child +8h bit 39. Reuse `native_geometry/world_select.rs`. Stop before command construction. Trace each resource back to stream decode, creation and later writes. An engine object alone does not establish a portable payload. Bind a generation with upload readiness and last GPU use. Leave GPU-produced indirect data on the device.

### world66u model pass handoff

The pass handle at the world66t fault was 10B6B59B210. Earlier in the same frame the 0009B250 model path bound that handle with row 10A6F3DD350 and recorded the standard effect, VS552. The selected engine operation is already served by the native model path. The second stock interpreter attempted to use that handle as a console layout. The solution shares the operation across callers, with no attempt to supply that layout.

Zword had complete coverage of 0031DFB0, 00312650 and 00312A10. The full 00301320 result was partial. The original ELF and named Hex-Rays confirm the frame, branches and continuations. The two count-range loops and the other callers retain their selection logic. In particular 0031272B can return kind 16 before the pass, and 003013CE still resolves the biased technique and original missing-selector path.

| Operation | Existing family | Added family | Native action and stock continuation |
|---|---|---|---|
| Bind variation | 0009B44A | 00301545 | Use the engine binding set and variation. Keep the saved iteration counter and resume the group callback at 00301AD0. |
| Select geometry | 0009BB48 | 00301C5F | Read the group and index from the guest frame after stock publishes the TLS item. Restore the item spill and continue at 003059F1 for TLS maintenance. An empty draw clears the item at 003057F0. |
| Emit | 000A4CDF | 00305A50 | Consume the prepared draw following the conditional 002CDFE0 call. Resume the primitive restore at 0030646F and keep the original pass loop at 00305804. |

The old family uses RBP-relative spills. The new family uses aligned guest RSP with the group at +130h, index at +138h and variation at +124h. The staged test checks the save area, original stack recovery, native and stock branch destinations, refusal, and both no-draw paths. The original CPU code still runs outside native render blocks.

This change moves the handoff above console setup while retaining material conversion, geometry snapshots, Vulkan bindings and existing GPU list owners. It does not convert the whole streaming subsystem or establish CPU/GPU memory coherence. Verify each distinct selector, scene generation and producer separately.

[24 instruction names](world66u-names.tsv) passed [fresh reopen verification](world66u-verify.tsv) and the text export audit. The saved IDA files differed in binary hash between trial and canonical runs. Their annotation results and verification rows matched byte for byte. The reopened canonical database and eight query copies have pin `fc5dcffa06cf114762387d39c3ddd8e65621c01511f8d430b100ebe07860b147`. All four named pseudo-C bodies regenerated. The Zword mirror verified 15,983 names at revision 9.

126 focused host tests and six Python installer tests passed. `tools/title-startup/tests/prim/test_ps5_model_pass.py` verified all six redirects, 22 anchors and stock continuations in the staged PE. Loader gates counted 987 imports, 1,060 exports and no unresolved armed calls. The pre-boot census still counts 1,832 of 5,116 edges uncovered at 327 entries. The hooks are inside the pass body. Do not mark the 19 incoming edges covered on that basis. Staged PE SHA-256 `c0cf4a8b02b72e98756c0cafbb464c0be374b4fde4afbff280030dba7dcb9e33`, arena DLL `d320f00e7a6bb48017549e1f0d255090bf1da8ed4c1c069cb2c7a662d39a00d8`. Local evidence is in `target/world66u/integrated.log`, `target/world66u-coverage.log`, `target/ps5-kyty-world66u.log.err`, `target/ps5-kyty-world66u.log` and `target/world66u-run.txt`.

Normal startup rendered 450 intro frames. At epoch 1284, slot 0, generation 427, job 70 bound pass FFDC983BF0 at 00301545. Its DirectIndexAuto count 2 operation returned from 00305A50 to stock primitive restore. The next recorded effect was standard_interior, bringing the frame to eleven distinct model effects. The first refusal was the private argument arm at 001AE178, owner 10A00465890, flags 4, record 10AA64A1C30, segment zero, table 10A0046A8A0. The earlier shared draws for this table do not own that private row. The boot did not verify a world submission, completion or visible 3D.

### world66v Private proxy arguments

The world66u refusal assumed the non-null private arm needed another GPU producer. The original ELF and the named bodies for 028C6E80, 06497460 and 001AD5D0 show a separate CPU completion path. Zword's partial decompilations were checked against instructions and the existing Hex-Rays output. See the [private argument contract](../ps5-instance-culling-contract.md#private-proxy-arguments).

The culling batch takes one snapshot of both engine input banks after the CPU count job. It deduplicates owners by the first matching phase entry and associates the counts with the existing frame and table receipt. This adds no separate guest patch. A cleared private draw supplies a segment and owner identity. It reuses the pipeline, push constants, descriptors, resource leases and render scope with a direct mesh command. A null record follows the original no-draw edge. The shared path still consumes device-local CS671 output. The snapshot currently depends on a completed culling schedule and live queue. A private-only schedule without a queue is outside the verified contract.

141 focused host tests passed including five new cases for snapshot and branch selection. The staged model and render phase tests checked the installed redirects and original continuations, including 001AE14C and 001AE178. The PE remains `c0cf4a8b02b72e98756c0cafbb464c0be374b4fde4afbff280030dba7dcb9e33`. The new arena SHA-256 is `ba94f5b0347c6b0d07c93ff99afd36c2a0935247a4a1d6e1ef582e824a3aac3a`. The pre-boot census still lists 327 uncovered entries. Local artifacts include `target/world66v/integrated.log`, `target/world66v/proxy-check.log`, `target/world66v-coverage.log`, `target/world66v-run.txt` and `target/ps5-kyty-world66v.log` with its stderr companion.

[19 annotations](world66v-names.tsv) passed [fresh reopen verification](world66v-verify.tsv) with 17 new names. The database and eight query copies have SHA-256 `14f3480d12c2e924769c0ca16f99bb951ce7908c8858b5d0ae9c15959f0130fd`. All 50 affected named pseudo-C bodies regenerated. The Zword mirror verified 15,985 names at revision 10.

Normal startup reached phase 35, epoch 1232, slot 2, generation 410. Table 10A00471770 carried 12 private spans. Job 70 recorded prop_batch pass 0, owner 10A00470120, segment 0 with 54 groups. Twelve distinct model mesh records were logged. A later 0009B250 draw stopped on structure_lod_wetness destination 3. Direct record 108754AB070 held token 10C7C8C2610. Its computed dword E3C327A9 matches the payload but is outside the 131072-slot heap at 10042730E0. Check the original engine handle and dictionary publication. The world frame has no confirmed submission or presentation.

### world66w Material texture identity

Zword reported a complete graph for RefreshMaterialPrebuiltTextureIndices at 0854A0C0 (graph `c1904f0f6d2e462148f98b8f177524debf16bc5e79ca6b6927bda62cb931f920`, decompilation `9eccbfe655467852797de1e67b478de52bb76c43c6754ae4fab18259a6456238`). The original ELF and IDA agree. The loop selects a direct auxiliary record or a tagged texture's +28h alias. 0854A19F reads its token, subtracts the heap base and shifts right five. 0854A1F1 writes the low dword. This encoding loses information and the loop never tests heap membership.

The shared material resolver preserves native heap slots and verifies the engine source for out-of-range values. A direct auxiliary and token must identify the same active dictionary generation. Tagged sources also require their original texture. The draw retains the lease and checks the requested dimensionality. The depth bank now resolves each out-of-range destination separately even when the packed values match.

The pass-zero census in `target/world66l/model.tsv` has 307 planned rows, ten with runtime sampled-image arrays. Only structure_lod_wetness combines the mesh 1D bank and pixel 2D bank. standard_pv_v2 uses only a mesh 1D bank, four standard_uber variants use mesh 2D, and the three emissive variants plus terrain_cb_w_4lyr_2tex_blend use pixel 2D. These contracts can share texture acquisition. Their record offsets and effect-specific bindings need independent verification.

Six texture registry tests and 147 focused host tests passed. Regression cases cover the observed token arithmetic, equal packed dwords with distinct source records, stale tokens and replacement of a texture while the prior lease remains active.

[Six sites](world66w-names.tsv) passed [fresh reopen verification](world66w-verify.tsv) with four new instruction names. The database and all eight query copies have SHA-256 `4cd6383c76deb0733955ba35bb6eb8ffe055a5c4be080d796e1a00dd7d0210bc`. The named body for 0854A0C0 regenerated. Zword verified 15,985 names at revision 10. The PE stayed at the world66v hash and the arena DLL changed to `6dfd396461f33b79234e171006f12507c2b4a5336826c33420b7595ccc830307`. Six model redirects passed the staged checks. All 987 armed imports resolved. The pre-boot census still lists 327 uncovered entries. Local evidence is in `target/world66w/registry.log`, `target/world66w/integrated.log`, `target/world66w-coverage.log`, `target/ps5-kyty-world66w.log.err`, `target/ps5-kyty-world66w.log` and `target/world66w-run.txt`.

Normal startup decoded all 450 intro frames. At epoch 1281, slot 0, generation 428, prop_batch again recorded 54 direct groups. The new path leased a live TYPE_1D view for destination 3, record 10834BE24F0, token 10BAB4EA4E0 and packed ID DD393BA0. The renderer advanced to type 1, 0369E580, and began the main-view job. The first refusal is row 10, 0369EA14 calling 06511AC0. The later exception follows that explicit refusal. The dispatcher also reports unowned job bodies in the earlier visibility and shadow ranges. Entry to the main view establishes neither complete preceding work nor world-frame submission.

### world66x Main-view water handoff

The [renderer development rule](../../../AGENTS.md#development-rule-for-renderer-work) applies at the main-view job. The world66w refusal in `native_mainview/job.rs` combines row 10 with viewport activation. The original 0369EA14 operation is conditional water work with an unconditional prefix. Keep the viewport job at 0195B800 separate.

The ELF, IDA and staged PE agree on the following boundaries. [The static test](../../../tools/title-startup/tests/sched/test_ps5_main_view_water.py) checks the call, prefix, installed shared cuts, water gates, object publication and five virtual targets. It passed against `target/world66w-stage/retail.exe`. The current native main-view owner walks a plan. The presence of original instructions in the PE does not establish their execution.

| Step | Evidence | Required behavior |
| --- | --- | --- |
| Caller | 0369E9DD and 0369E9F0 | Missing view or out-of-range resource bypasses the caller's declaration. Both paths still reach 0369EA14. |
| Common prefix | 06511B9D, 06511BC6, 06511BF8 or 06511C1B | 00227B60 declares the indexed record with 87h and two parity-selected records with 83h where applicable. Use the existing rotating-row and frame-flush owners for row 24 and 01202760. Preserve the full-row phase clear. |
| Receiver | 064892E0, 06489390, 062D5F02, 0650D30C, 0650D352 | 0BF63EE0 is a static water object. Row 181 publishes its address at 0BF68970. The constructor installs vtable 0A34E100. Both +60h and +68h relocate to the single ret at 000012D0. |
| Branch | 06511C4F, 06511C5C | Only mode byte 0BF5F4DC equal to one with flag 0BF5F4DE bit zero set enters the body. Either false edge goes to 06514478. A static zero in BSS does not establish the live branch. |
| Active body | 0651270F, 06513C49, 065143DD | The +50h and +88h slots point to 062D79C0 and 062D9FD0. Preserve the view loop and [attachment evidence](r440a.md). Slot +90h leads to WaterGridTileSamplePass for the separate viewport path. |
| Continuation | 0369EA3D or 0369EA5E, 0369EA78 | The title selects ranges 65 and 66. The native job must keep this order. |

Zword pinned partial graph `f38ace3eff3b40449a8b90263ef692818b75686e2ec1ea591c9d1694b78e0465` and decompilation `a4b0b3adb7445cb5864ba959da694c25632d9907e55fd51fa59dcd397de152e8` for 06511AC0. The constructor and row 181 also had partial coverage. 00227B60 was complete. Check the original bytes and ELF relocations for the virtual edges.

[24 annotations](world66x-names.tsv) passed [fresh reopen verification](world66x-verify.tsv) with 23 new names. Pin `da180187e4942b590604a7a71cb184b5728c475905e710a4b79e01a4ffd630e8` matches all eight query copies. Zword verified 15,992 names at revision 11. Hex-Rays produced 58 bodies and a header for 0369E590. Its separate partial manual excerpt is reproduced below. This batch changes development rules and static evidence. The latest normal boot remains world66w. Row 10 still requires native implementation and live verification.

```c
/* Manual partial pseudo-C, PS5 ELF 0369E590, excerpt 0369E9D3..0369EA7C.
 * Entry assumes RCX already selects the texture cell. The earlier selection,
 * weak callbacks, and all later main-view rows are outside this excerpt.
 * See world66x-names.tsv. This is separate from the Hex-Rays header. */
void MainViewRenderPhase_ExecuteJob_row10_partial(Context *ctx, Texture **cell)
{
    View *view = load_ptr(*cell, 0x28);
    if (view) {
        Resource *resource = load_ptr(view, 8);
        if ((uint16_t)(load_u16(resource, 0x12) - 1) < RendererResourceRegistryCapacity) {
            uint64_t range = load_u32(view, 0x12) | ((uint64_t)load_u16(view, 0x16) << 32);
            store_u8(ctx, 0x12124, 1);
            RecordResourceAccessBookkeeping(ctx, 0, resource, range, 0x83);
        }
    }
    /* Both 0369E9DD and 0369E9F0 branch to the call. */
    RecordMainViewTargetSubpasses();
    SwitchRetailLegacyCommandRange(current_context(), 65);
    SwitchRetailLegacyCommandRange(current_context(), 66);
}
```

### world66y Main-view water prefix

The main-view job now distinguishes caller resource selection, the common water setup, the active target work and the later viewport operation. Row 10 stays on graphics range 64 for setup. The original disabled branch reaches the range 65 switch. The next plan row selects 66. The active branch requires native water subpasses before reaching that continuation.

| Operation | Engine evidence | Native result |
| --- | --- | --- |
| Caller view | 0369E9A5 through 0369EA0F | Resolve the worker parity and optional scene texture, then declare its registered resource with the selected six-byte range and access 83h. |
| Water dependencies | 00227B60 | Declare the rotating resource with 87h and the two enabled parity resources with 83h. All three use whole ranges. The shared 0021EC00 selector uses the worker serial, two or three lanes and the counter's publication ticket. |
| Graphics row 24 | 0120AD30, ELF relocation 09ED2BA0, 0648FB50, 0616FA20 | The native binding callback runs only when the original wrapper reaches it. Publish the selected constant record and up to twelve texture aliases before marking the row bound. Preserve the full-row slot clear and original dirty-mask tail. |
| Texture dictionaries | 0617016D through 06170548 | Resolve four missing cache entries by hash from the indexed dictionary and parent chain. The engine's last dictionary is consulted only after a live chain miss. Store the result before selecting the default texture. The optional context input has its own fallback. |
| Continuation | 06511BF8 or 06511C1B, 06511C4F, 06511C5C | Replay the existing frame flush and mark the graphics tables dirty. Read live mode and flags. A true branch still needs the target work. |

Zword returned complete results for 0021EC00, 0120A6B0, 0120ACB0, 0648FB50 and 0616FA20. For the callback body the graph is `8282342bb0fa7d77cea61246daae6ee7fdb331e45ac5ac65ada29b434dc301df` and decompilation is `728fe749ce793997edc5f3f1670038dccbbb7ba01688034e2b9a683e30a3e506`. The [staged test](../../../tools/title-startup/tests/sched/test_ps5_main_view_water.py) checks the original shell reference from the declaration and callback, the actual callback relocation, row slot, phase clear and the two exit edges.

231 focused host tests passed, including twelve new water tests. Model and water checks passed on the staged PE. 987 imports resolved against 1,060 exports. The pre-boot census lists 327 uncovered entries. Staged PE SHA-256 `c0cf4a8b02b72e98756c0cafbb464c0be374b4fde4afbff280030dba7dcb9e33`, arena DLL `8339074d293854aaa848a96f73c97832c757e0366ecef44ab1eb0bdaa21edece`. Local evidence includes `target/world66y/integrated.log`, `target/world66y-coverage.log`, `target/world66y-run.txt` and `target/ps5-kyty-world66y.log` with its stderr companion.

Normal startup decoded 450 intro frames and logged 17 model mesh indirect records. At epoch 1289, slot 2, generation 429, job 71 reached the terrain item binder before the water branch. At 0091ECC9 the title tried to write the count through a null descriptor pointer (RSI zero). The item at 103259C4B0 supplied 42 rows at 10AA662FB60, slot 530h on native context 10D53998100. Water selection remains unobserved, with no completed visible world frame.

[Names](world66y-names.tsv) and [fresh IDA verification](world66y-verify.tsv) cover 34 exact names and comments. The array head at 0DC90B78 carries the adjacent element roles. Canonical SHA-256 `e765b6aa5f0c106a97ddbd20f8fdf39c0b6fc884ea06494a9c6b00c1e5f13af5`. Refreshed all eight query copies and 43 named pseudo-C files, with 41 bodies and header-only Hex-Rays fallbacks at 0131FD30 and 0369E590. Zword revision 12 verified 16,004 names.

### world66z Terrain item inputs

The world66y stack contains return address 028ACE3A. That identifies the 028ACE35 call to 0091E8E0 in job 71. Both this caller and 0091FFED first ask 00920CA0 to resolve a page item. It checks the key, item fields CDC, A10 and A14, state mask 0Ah and all three source pointers. On a miss both callers use the existing 0091F1A0 default with a null item. On success 0091E8E0 inlines its structured buffer writes, bypassing the six 00933580 callsite hooks in the sibling.

The [terrain item producer](../../../crates/skylinevice-arena-host/src/prim/native_geometry/terrain_item.rs) reads the selected item before console encoding. [Four semantic windows](../../../tools/title-startup/installers/prim/attach_ps5_terrain_item.py) share one export so the CPU work between inputs can run unchanged. The stock F binding E2240C86 uses the 16-byte source at 0C36F598 first. The optional profiler still wraps the row publication. The secondary context at FS base minus 3F0h still gets the original constants call at 0091ED92.

| Hash and handle | Source | Native window and return |
| --- | --- | --- |
| FC4CC2EF at 0C36C29A | +D10h, low 25 bits of +CDCh rows, stride 128 | 0091E9D2 to 0091EA9F with profiling, 0091EC77 to 0091EAA4 otherwise |
| 5CA7CB60 at 0C36C29C | +D08h, one record of 174h bytes | 0091EAA4 to 0091EB6A |
| FE9D6ABC at 0C36C29E | +D18h, 64 records of four bytes, element meaning unresolved | 0091EBA2 to 0091EC68 |

On the current worker, a nonzero semantic selects slot id >> 2. A prior legacy release reference needs an owner before overwriting it. The native structured buffer publisher keeps a full-width CPU pointer and span, updates the dirty group and clears the pending word. The shared reader in `sv-prim/src/startup_reader_chokes.rs` can resolve this slot through `startup_ctx_inline_buffer::bind`, snapshot it at consumption and upload it for Vulkan. The original source must survive until that read. Binding alone proves neither shader selection nor a draw. The observed caller resumes at 028ACE43 for thread-local state. The other caller rejoins at 0091FFF2 before conditional root access at 00920043.

Zword completed 0091E8E0 (graph `3de61daae561c9b2c30e280aea9ffc696adabb61043573fe8923e075cd4422ef`, decompilation `0b651bb30cbe945e2423a27e3aec3a63ce29ac19c1ac329a1c47dbafb19d42ee`), 00920CA0 and 0091F1A0. The effect initializer 0643D8A0 is partial. Original ELF instructions at 0643D956 through 0643D970 and 0643D9BE through 0643D9D4 verify the two additional hashes and handle stores.

234 focused tests passed. The [staged check](../../../tools/title-startup/tests/prim/test_ps5_terrain_item.py) verifies both caller branches, RIP-relative stock replays, ABI arguments, import, native continuations and refusal exits. The model and water checks also passed. All 988 armed imports resolved against 1,061 exports. PE `6afa9de06a20ad10943c8d0354f643aca7400458a3b257a09fb3312305ddbd62`, arena DLL `f574c92cb0bb2807c869fd3f057e86bcd1fb76d3f5c7dee1612b3d05f3ddd761`. The pre-boot census still lists 327 uncovered entry points. Local evidence is in `target/world66z/integrated.log`, `target/world66z-coverage.log`, `target/world66z-run.txt` and `target/ps5-kyty-world66z.log` with its stderr companion.

Normal startup decoded intro frame 450 and logged 16 model mesh indirect records. At epoch 1233, slot 0, generation 411, job 71 published the same item 10359A9070 across all three sections. Handles 14C1h, 1011h and 14C5h selected slots 530h, 404h and 531h. Counts and strides were 42 x 128, 1 x 372 and 64 x 4. The next fault was a read at 00312D45 through R14 zero plus C68h, with 003129B4 and 0031CD69 on the stack. The capture branch of 00312A10 reads the unpopulated stock tessellation effect cell 0BDB04A0 before a one-group dispatch. Main-view water and a completed visible 3D frame remain unverified.

[Names](world66z-names.tsv) and [fresh IDA verification](world66z-verify.tsv) cover 25 addresses including 22 new names. The role of 0C36F598 is on the head at 0C36F580. Canonical SHA-256 `5fae926a104a67ddaeeb740bf5f0a5a64136ee89163e85849792c9839d62dfd7`. All eight query copies and 13 named pseudo-C bodies refreshed, with no fallbacks. Zword revision 13 verified 16,008 names.

### world67a Effect profiles and tessellation capture

World66z reached 00312D45 via 003129AF and 0031CD64. R14 came from the empty guest effect cell 0BDB04A0. Startup retained effect 126, selector zero and CS673 through CS675, along with all nine native meshlet buffers. There are two separate issues.

**Effect loading.** The original 0851FCD6 through 0851FD8D takes a single snapshot of the registered prefix. It searches technique hashes in order and stores each ordinal in the 155 by 20 byte table starting at effect+8. A missing key, missing row or effect without techniques reads FF. The 20 bytes at +C24h report whether any row has a match for the column. The native owner had captured the prefix and left those CPU-visible bytes zero. This could make a stock reader treat an absent technique as technique zero. The [publication](../../../crates/skylinevice-arena-host/src/sched/startup_row180_passtables.rs) now derives the whole table from the same frozen keys as the [native selector](../../../crates/skylinevice-arena-host/src/prim/native_geometry/world_select.rs). No later registration backfills it. The parameter pointer and first stage array remain intact. Missing admission evidence still leaves that publication unresolved.

**Capture.** 00312A90 reads column 16 or 17 of the current profile. A hit with a wrapper uses the low 15 bits of wrapper+8 to count 32-meshlet blocks. The title still owns execute mode, capture capacity, the 00309760 call, TLS flags, the block loop and the return value. The [capture hooks](../../../tools/title-startup/installers/prim/attach_ps5_meshlet_capture.py) rejoin the ordinary stock instructions outside the native scope. The [native setup](../../../crates/skylinevice-arena-host/src/prim/native_geometry/meshlet_capture.rs) handles the first capture before console resource binding.

| Engine work | Evidence and extent |
| --- | --- |
| 00312FB1, tessellation pass 0 | CS673, FNV-1a `4c285ce6627f4288`. One 32-lane group, lanes 0 through 15 active. Scalars 16 and 1134Fh set bin widths to 32768, 8192 and 131072 words. Each lane writes the three starting offsets twice. The final pool ends at 2A0000h words. |
| 003133A2, selected material | For each reserved block, the first pass of the actual material technique receives 44D3C400h plus the low four cursor bits and the first meshlet index. Group count is the remaining meshlet count capped at 32. The native path reports an unowned selection before dispatch. It cannot advance the reservation for unfinished work. |
| 00313792, tessellation pass 1 | CS674, FNV-1a `a9abd58844e07f16`. Reads the setup table and writes GPU outputs. Scalars are 100010h, cursor with low four bits clear, 1134Fh and 20h. This pass remains open. |
| Tessellation pass 2 | CS675, FNV-1a `6c1dd975425bdfe9`. Present in the same mounted technique. No live dispatch established. |

The initial table has no GPU input dependency. The mounted program and workgroup check precede a 384-byte Vulkan buffer update with compute/transfer barriers and a frame lease. Only the first constructor recipe gains transfer destination usage. The other three tessellation allocations remain device-local for their GPU consumers. Command recording would establish the setup step only.

Zword completed 00312A10, graph `e1b120961d181904513fe405489a11fa4a7805a32d649e74917be1e7178807be`, decompilation `0c745a4de4e04295cbdcc8b4934c6bc753a7da12b9bb4d6c719e1ef1e9128b87`. Results for 0851E830 and 000AF2A0 were partial. The selector writes and zero-technique case were checked in original ELF instructions. Local evidence includes `target/world67a/inspect.rs`, the three local disassemblies, `target/world67a/integrated.log`, the stage cycle and boot logs.

242 focused tests passed, including a mounted archive check of the three compute passes, all 3,100 selector bytes, all 20 presence bytes, and exact resource usage. All four staged checks passed. The staged PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 armed imports against 1,062 exports in arena DLL `64cbfe999a0fa06ed99f89e229d83e7e7f7d8c4627797aab4c00cad407c7aa64`. The pre-boot census found 327 uncovered entries.

Normal startup reached intro frame 450 then job 69 (011FD3C0), epoch 1216, slot 1, generation 405. Before job 71, 001AE14C refused primary proxy `prop_batch_slod_regiontint_cpv` pass 18. Mesh stage 0-2302, hash `936ae5c99f5b1c4a`, exported packed binary16 PARAM4 at PC B90h. Pixel stage 2489 reads both halves. Mesh lowering still expected an ordinary PARAM. This boot does not verify a later selector, CS673 recording, water selection, or visible 3D presentation. The separate local census in `target/world67a/techniques.tsv` found 73 first compute passes across 16 effects with names containing tessellatedsetup, covering 46 distinct programs, all 128 by 1 by 1. This is a candidate inventory only.

[Names](world67a-names.tsv) and [fresh IDA verification](world67a-verify.tsv) cover 22 addresses including 21 new names. Canonical SHA-256 `580415b57d2c76049b8979b209000e2ca378f28579ed07eb07549f2630273dbc`. All eight query copies and four named pseudo-C bodies refreshed. Zword revision 14 verified 16,010 names.

### world67b Packed proxy outputs and shared frame data

World67a reached 001AE14C in 001AD5D0. The primary table is still in RDI and the original selection comes from +50h. Both the shared and private record choices reach the same native mesh producer. Zword graph `c0200d301e146c7542003161c145c24fbe4e4d4dd48ae588f907c07be95594f8`, decompilation `fe42bc544595dba601e38897402472d03eabefef703b802f7dc9c4d3ebfda68b` is partial. Original ELF instructions at 001AE14C through 001AE171 confirm the join, subtraction, word conversion and primary queue bit.

The mounted `prop_batch_slod_regiontint_cpv` pass 18 links mesh 2302 to pixel 2489. Mesh PCs B64h and B6Ch pack halves. B90h exports PARAM4 with mask 3, source registers 7 and 12, semantic 300404h. Pixel input 300004h consumes both halves via half interpolation. Pass 19 pairs mesh 2303 with pixel 2490. The [mesh exporter](../../../crates/sv-shader/src/ngg/mesh_lower.rs) now uses the [ordinary vertex conversion](../../../crates/sv-shader/src/io.rs) and writes the two f32 varyings to locations 4 and 12 at the active vertex index. Channel masks, high-location conflicts, flat P0 conflicts and unknown flags retain their existing handling. The pixel stage still interpolates in f32 and rounds at the end. Exact console interpolation rounding is unverified.

The first offline run passed the shader checks, then caught a second failure before boot. At USER[2]+320h the binder combined two readers of semantic 0048742C. The mesh lookup needs the private queue index at byte 7F8h. PS2489 loads the frame descriptor at PC 8 and reads fields including 214h, BCh and ACh. Giving the whole merged binding a private zero table would lose those live scalars. The [proxy binding owner](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_bank.rs) now checks the shared read-only input, preserves the original slot for the fragment stage and redirects just the mesh binding. Only the queue semantic qualifies for the split. [The mesh reader](../../../crates/skylinevice-arena-host/src/prim/native_geometry/mesh_route.rs) can use the existing frame row and shared resource owners for empty proxy slots, preserving live publications.

[Names](world67b-names.tsv) and [fresh IDA verification](world67b-verify.tsv) cover four sites. Two new names and four comments verified at canonical SHA-256 `79b5c2f561919f748155ce639b0523dd559800202666187757fa8e1907274367`. Refreshed all eight query copies and the named 001AD5D0 pseudo-C body. Zword revision 14 verified 16,010 names. The local archive scan and disassembly inputs are in `target/world67a/pairs.tsv` and `target/world67a/m2302*.bin`. The two proxy censuses are in `target/world67b/proxy.tsv` and `target/world67b/proxy2.tsv`. Shader tests are in `target/world67b/shader-final.log`.

25 shader tests and 252 host tests passed. The [mounted proxy regression](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_census.rs) checks the two paired interfaces, remaps, and SPIR-V structure before and after relocation. The same 1,324 candidates yielded 392 planned passes after half conversion and 404 after isolating the queue binding. All twelve changes were successful and no previously planned pair regressed. This includes passes 18, 19, 20 and 38 of the observed effect. 50 of the 74 pass-zero candidates planned successfully. This measures offline preparation with stand-in slots, without proving live residency or GPU execution. Another 113 candidates report a stage-shared selection binding. That is a different field from the private queue index and still requires its own consumer proof.

All four staged checks passed. PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 imports against 1,062 exports in arena DLL `83e8097014988f86298ef693bd57418328f4957da37983e264deaf5cecfde573`. Census remained at 327 uncovered entries. Normal startup reached intro frame 450 then job 69 at epoch 1285, slot 1, generation 428. Pass 18 selected shared record 962h and resolved A144 (row zero, 7FCh bytes), A283 and A284. The first unserved input was fragment binding 12 at USER[0]{0}+420h, after mesh lowering and the queue split. No proxy draw was recorded. See `target/world67b-run.txt` and `target/ps5-kyty-world67b.log.err`.

### world67c Fixed global mesh samplers

Job 69, 001AE14C, pass 18 of `prop_batch_slod_regiontint_cpv` reached fragment binding 12. PS2489 loads the global descriptor through user pair 0 at PC 474h, then four dwords at byte 420h at PC 480h. The ordinary sample at PC 510h takes s20..23. The depth comparison at 1CCh uses a separate sampler. A module-wide comparison flag would select the wrong state. Original ELF 0394D3F7 and 0394D41F confirm the bank and 16-byte stride. 0851A4DB reads the same bank. Zword 0394D3F0 analysis was partial, graph `c6b88a2e03c7b3f510efe50ea805045c505aa1ee186ea6a26c65130fd91841ce`, decompilation `13d4924f6f484c1e616518644b15984a831645b432abf7be372da0dcc926c912`.

[Shader reflection](../../../crates/sv-shader/src/reflect.rs) and [SPIR-V declaration](../../../crates/sv-shader/src/mem/spirv.rs) distinguish regular and depth-comparison reads of the same fixed global origin. The [mesh sampler owner](../../../crates/skylinevice-arena-host/src/prim/native_geometry/mesh_samplers.rs) recognizes a single aligned, fixed, read-only global sampler under the linked bank at USER[0]. It validates the destination and queries the registry for the engine slot with that binding's comparison mode. The registry retains the sampler through idle teardown. Dynamic arrays, inline descriptors, immutable samplers and unrelated table entries retain their existing owners.

The shader suite passed 30 focused tests including the two-use reflection and declaration test. The mounted proxy check now requires PS2489 binding 12 to resolve to slot 66 without comparison. Both packed pairs must serve all descriptor claims before draw-time mesh strides. Local artifacts are in `target/world67c`, `target/world67c-stage/cycles/world67c` and the normal startup logs.

[Names](world67c-names.tsv) and [fresh IDA verification](world67c-verify.tsv) cover three sites, one new name and three annotations. The canonical database reopened at SHA-256 `76a81e4695ca4d37389d1a4f1e4702b942d93d52326509551dca5e097d4d5fc7`. All eight query copies and three named pseudo-C bodies were refreshed. Zword revision 14 verified 16,010 names.

All 256 focused host tests passed. The mounted proxy inventory has the same 404 planned passes out of 1,324 as world67b, with identical outcomes for every candidate. Both packed pairs also passed the new owner checks. All four staged checks passed. PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 imports against 1,062 exports in arena DLL `0aaed628ed52695fdd176bd753344edb9c6da3870c450aa864b87cde8bc77a19`. Preboot census counted 327 uncovered entries.

Normal startup reached decoded intro frame 450. Job 69 selected shared DA9h on pass 18 and served binding 21 from sampler 66 with comparison disabled. Draw assembly reported all five remaining empty inputs together. Stage 0 needs A146 at dword 110, B250 at 206, B258 at 462 and B257 at 466. Stage 1 needs A286 at 10. The first refusal was A146. No proxy draw or world presentation was verified. See `target/world67c-run.txt` and `target/ps5-kyty-world67c.log.err`.

### world67d Opaque frame inputs before console binding

The job 69 draw in world67c had five empty slots. The [mounted semantic check](../../../crates/skylinevice-arena-host/src/prim/native_geometry/model_census.rs) constructs the initial and full registries in title order, then links both packed passes of `prop_batch_slod_regiontint_cpv`. The inputs are shared engine publications. Field numbers below are side record dwords. Multiply by eight to recover the shader byte address for these slots.

| Slot | Class zero hash | ID | Side and field | Engine input |
|---|---|---|---|---|
| A146 | 6E8725E4 | 248h | 0 / 110 | The same selected 800h-byte structured child as model and depth. Lease the selected generation for the proxy too. |
| B250 | 7CC91648 | 3E8h | 0 / 206 | Weather wrapper at 00936CE5. Reuse the depth selector with its two live lanes and the actual sampled view. PS2489 PC488 loads USER[2]+670h. |
| B258 | 362BE893 | 408h | 0 / 462 | Weathering image selected at 0093CE0D..35. Ordinary sample at PC100 from USER[2]+E70h. |
| B257 | FA3E02F7 | 404h | 0 / 466 | Top-down comparison input at 0093C190 and 0093CE02. PC1C0 loads USER[2]+E90h for Dref at PC1CC. |
| A286 | 314B8C17 | 479h | 1 / 10 | Projection row at 0C036140, stride and size 120h. 00136D07/15/27 use the same lane plus stack as depth. |

[Frame selection](../../../crates/skylinevice-arena-host/src/prim/native_geometry/mesh_top_down.rs) applies once per draw when a matching read-only image is empty. Existing live slots take priority. 00939FE0 clears EDI at 0093AA46 then tail calls 0093C190. The opaque path uses this ordinary mode. Other callers such as 00932687 pass one to force defaults. Static analysis alone does not establish a live caller. 06457460 publishes the top-down enable byte. Disabled, forced, or absent depth wrapper selects the scalar pair. Otherwise 0386B519 supplies the depth wrapper. The filtered wrapper at 041EAC24 requires its own ready byte equal to one. A selected null child retains its failure semantics.

The live [keyed target lookup](../../../crates/sv-prim/src/startup_prim_keyedtarget.rs) checks the selected wrapper, record, sample plane, extent, format and lease. Key 00440024 is 1024 square depth with stencil, viewed as depth only. Key 0044000C is 256 square R16 float. The [default producer](../../history/ps5-startup-default-textures.md) stores 1.0 at 01BC42AE and publishes the R32 scalar at 01BC4671. Keep that view for ordinary sampling. [Comparison reads](../../../crates/sv-prim/src/startup_texfamily_one_depth.rs) require a D32 image carrying the same constant. Cache it on the verified scalar generation. The image requires a 1.0 clear and barrier before rendering. The first draw proved that creating the depth image during mesh assembly misses the normal first-init drain. A missing scalar publication cannot create a counterpart.

[Names](world67d-names.tsv) and [fresh verification](world67d-verify.tsv) cover 20 sites. Canonical SHA-256 `0ce9361d407f03ec726f260638c0cdcbbb01513fac783be10f119b2ecca0f9e9` reached all eight query copies. Zword revision 15 verified 16,018 names. 25 of 26 refreshed pseudo-C files have bodies. The 0369E590 header is paired with a manual excerpt at `target/pseudoc/03/0369E590.manual.c` covering the separate main-view consumer at 0369EF0E. Zword reported partial coverage for both functions. Verified against original ELF instructions and named Hex-Rays bodies.

| ELF | Zword graph | Decompilation |
|---|---|---|
| 00939FE0 | `ef5723738185a2707d78b887ac861561eb44b278650b1354f48f5479a6f02589` | `a71041d20f0f867e73fb6444f15cfd73232572f0946a6cd658239afecf73b26d` |
| 0093C190 | `6baf6cb83c3a04d60c09a876e3f945d980d0320d1dbb634bd7c5df86a58820a1` | `714fd1542800ba79e7df7b5bc634e6b77970e58e8ac7001a69b8ac0302b66a08` |

Five focused resource tests and 261 host tests passed, including Vulkan generation replacement, retirement, the engine selection branches and the mounted links. The candidate census stayed at 404 planned passes of 1,324. Nine of the 18 candidates for this effect plan successfully. Passes 21 and 22 still have separate wave and shader input constraints. The staged PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 imports against 1,062 exports in arena DLL `d8398efa1b2449d52fc78334a715d546ccfc0a6c67a9ef54de57f5ea5c1b25e8`. Four staged checks passed. The preboot census counted 327 uncovered entries. Local reports are under `target/world67d`, `target/world67d-coverage.log` and `target/world67d-stage/cycles/world67d`.

Normal startup reached intro frame 450. Job 69 selected shared 66Dh on pass 18 at epoch 1222, slot 1, generation 406. All five inputs resolved. A146 leased 2048 bytes, A286 selected projection row zero and B250 resolved R16G16_UNORM. Both wrappers were zero in the selected pair. B258 used the original R32 view and B257 used a distinct D32 image. Set zero binding 13 refused its first read of that image. No draw was recorded. See `target/ps5-kyty-world67d.log.err` and `target/world67d-run.txt`.

The refusal text reports an open scope. The recorder sets `dynamic_rendering` as a capability before calling the job, and `prepare_mesh_reads` precedes `begin_mesh_rendering`. The message alone cannot prove an active rendering instance. The missing publication is definite. The image was created during mesh assembly after the normal first-init drain. The boot had already passed 7/7 default tail publications and frame 1 had initialized ten native targets. Prepare and register the comparison plane at the same default tail so both regular and early job frame paths can schedule the clear. Preserve the existing reader and scope checks.

### world67e Publish the comparison image with the engine defaults

[Startup default publication](../../../crates/skylinevice-arena-host/src/startup_output.rs) now prepares the depth counterpart after 01BC4671 has published the source, alongside the 01BC4DA3..4E50 consumers. [The owner](../../../crates/sv-prim/src/startup_texfamily_one_depth.rs) validates the current R32 texture, record, view and generation, queues the 1.0 depth clear with the existing first-init tracker and publishes the cache only after registration. Both frame-begin paths drain this queue. Draws acquire a matching lease and cannot allocate the image or enqueue another clear. An absent source leaves the cell untouched. The previous rendering checks remain intact.

The same five Vulkan resource tests and 261 host tests passed. The generation test now checks for an empty queue before preparation, a single pending clear after repeated preparation, a miss after replacement and retained ownership through retirement. This change uses the [world67d verified addresses](world67d-verify.tsv) and the existing names at 01BC4645 and 01BC4671.

Four staged checks passed. The staged PE hash remained `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7`. Arena DLL `6f32f92e8305b5918b75c55bf2587f965f2130c4308e5bd7f93b617a0ec41641` provided 1,062 exports for 989 armed imports. Preboot census counted 327 uncovered entries.

Frame zero recorded a 1.0 depth clear by transfer on D32 image FF249ED8D0. Normal startup reached decoded intro frame 450. Job 69 at epoch 1245, slot 0, generation 414 selected that same handle for B257 and the R32 image FF249E78D0 for B258. A146, A286 and B250 resolved. Pass 18 recorded shared 96Ch with word 1800096Ch, indirect offset 28944. The later cleared draw at 001AE178 selected shared 9B5h with word zero on pass 24. Mesh stage 2305, hash 7a48543fc7004f7d, has no proven selector in the current lowerer. The proxy candidate filter requires two bit tests and misses that branch. Expand the census by actual pass and selection family. The world frame has no confirmed submission, completion or visible presentation. See `target/world67e-run.txt` and `target/ps5-kyty-world67e.log.err`.

### world67f Cleared proxy draws and typed material loads

World67e reached the cleared branch in job 69. The original 001AE178 saves the table in R12 before 001AE17B calls 063EF260. The CPU mirror store at 063EF2E9 precedes the console metadata reads. 001AE183 independently tests owner+A4h bit 2 to choose the shared or private command. A cleared shader word can still select a nonzero indirect command record. Zword 063EF260 was partial, graph `ac613001c637b1a6f51662c5dd6d7e270c8c9a3fb5078f9001367f22e3ad2ba6`, decompilation `dcff7a2b6d5e7c3d6d85975eecfe42c7abd3b08bc6814550f14b6805c8a415da`. Verified the branch instructions against the original ELF.

The old candidate filter expected bit tests for both list selectors. A scan of all mounted fast-launch passes found the shift comparisons in mesh 2305 and 2306. The [cleared contract](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_contract.rs) checks the shader inputs, comparisons, branch targets and selection load. For USER[10] zero, s18 is zero. PC84 skips to 12Ch and PC1DC skips to 264h. PC1EC still declares the selection buffer at USER[2]+560h, linked by 7B09BD38 at dword 172. [The bank](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_bank.rs) binds that retained selection buffer. This variant needs no private queue-index upload, texel array or count. The [mesh path](../../../crates/skylinevice-arena-host/src/prim/native_geometry/mesh_route.rs) retains the original shader body and the command selected by the engine. A separate cache key isolates it from nested queue, model and direct pipelines. The ordinary pixel frame fields remain linked.

The [tessellation scan](../../../crates/skylinevice-arena-host/src/prim/native_geometry/model_census.rs) covers 73 material passes across 16 effects and 46 distinct compute stages. Before the [opcode registration](../../../crates/sv-shader/src/optab_ext.inc) 37 lowered. Nine stopped decoding before a later branch target because the general decoder lacked MTBUF opcode zero. The [existing typed memory implementation and new regression](../../../crates/sv-shader/src/mem/lower.rs) handle E9C01000 as one component from format 56 with a byte offset. CS2309 PC48C, CS2319 PC428 and CS2374 PC55C cover the three forms, including v7 as both address and destination. All 11 focused tests passed. The offline rerun lowered 46 of 46. Local before and after reports are `target/world67e/tess.tsv` and `target/world67f/tess.tsv`. A successful translation still needs matching shader inputs, dispatch, synchronization and downstream verification.

267 host tests passed including all 46 unique setup modules through the structural checker. The [mounted proxy regression](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_census.rs) checks the selected pair and relocated SPIR-V for passes 24, 25 and 26. The scan now covers 1,353 candidates and plans 454. It retained the 404 prior successes, resolved 37 formerly unrecognized selectors, and planned 13 of 29 additional candidates. PS2494 on pass 24 reads B258, B257 and B250 at the same PCs as PS2489. Pass 27 shares the 2305 mesh stage but PS2496 still has a separate lowering issue. The local scan is `target/world67f/proxy.tsv`. Coverage counts represent offline plans, without a claim about whether each draw actually clears its selector.

The [name batch](world67f-names.tsv) and [fresh IDA verification](world67f-verify.tsv) include four new names and five annotations at canonical SHA-256 `babe3bcec62f76f39991e151ff6a8162f954190873a7cb54462c7a343e1f9ec4`. All eight query copies and the 001AD5D0 and 063EF260 pseudo-C bodies were refreshed. Zword revision 15 verified 16,018 names. All four staged checks passed. PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 armed imports against 1,062 exports in arena DLL `afc15ff30bb9bb087b852cbf77c8b9b5e4231174437d3ff6d968da0066af20e8`. The preboot census counted 327 uncovered entries.

Normal startup reached decoded intro frame 450. Job 69 at epoch 1283, slot 2, generation 426 recorded pass 18 of `prop_batch_slod_regiontint_cpv` with shared B66h, indirect offset 35016. Pass 24 admitted the cleared shader word with shared B20h, mesh 2305 and regular sampler 66 at binding 22. Its first refusal was `buffer_stride_8` for A143, side 0 dword 10, empty slot. The mounted link is 63D679FF ID 023Ch. Mesh 2305 PC82C loads USER[2]+50h, then three dwordx4 reads at +0, +10h, +20h. 00924D63..8C supplies 30h stride and 009349A4..A05 uses base 0E639D48 and bytes 0E639E04. Verify the mode-two geometry generation before binding. No world submission or presentation proven. See `target/world67f-run.txt` and `target/ps5-kyty-world67f.log.err`.

### world67g Class-three instance array

The mounted 63D679FF link in `prop_batch_slod_regiontint_cpv` passes 18, 24, 25 and 26 is A143, side 0 dword 10. The running engine retained 023Ch as its third auxiliary input. Resolve it through the same live class-zero registry used for pass linking. Both mesh 2305 and 2306 use USER[2]+50h at binding 8, alongside six USER[4] stride reads. A declared link alone does not imply a shader read. See `target/world67g/family.tsv` and `target/world67f/addr.tsv`.

The engine owns a single instance array. 064D33F1 adds all class-three replicas, variable rows, the final template and archive. 064D36F3 subtracts replica zero to index the template. 00924D63 and 009349A4 use that same base with stride 48. 009349E7 rounds down to complete records. The separate E9DA8713 publication at 00924A0F belongs to the first bank. Keep its snapshot contract separate.

At the shared mesh handoff a vacant A field can acquire the published second-bank range only if all reflected consumers are read-only single storage buffers. The binding supplies its own stride before push packing. It retains the coherent allocation and all published class-three generations through the draw lease. This is conservative because GPU indices can reach across the array. Verify rotation and reuse once the job submits. The engine's writes and the original nonempty views stay intact.

[Names](world67g-names.tsv) and [reopen verification](world67g-verify.tsv) cover 11 sites. Canonical SHA-256 `c4ad99f1f0c673dba1ccdcca0ef7a27a3faf935dad51897ede5a85bfe865cc4f`, eight pooled copies, 53 full pseudo-C bodies, Zword revision 16 with 16,023 verified names. Zword graph and decompilation IDs for the pinned retail ELF follow.

| Entry | Graph | Decompilation | Evidence |
|---|---|---|---|
| 0x924760 | `edea94e74544e25c6d84a36470c56454f70929e11b9217b96301644bd877b2f8` | `825f59cb49d8366149afa90e652467d8c11043c6eb3f819978f9427d933160e5` | Complete with inferred boundary. Checked calls and constants in ELF instructions. |
| 0x934900 | `32daddd2230abd1415577a08898e3955e18b279aa30399dcc34f5e0636d2a720` | `e80138cbac329445d66e08e295cca1fc8e661ba4697531f530db9834680a22cf` | Complete with inferred boundary. Checked calls and constants in ELF instructions. |
| 0x64d2a90 | `21fd532a1092b16956f5a7be5e26eea8db92bda952e7d7936eaca9e4477e9ed9` | `1df7d292502c29aa3e86366430af029d53ec68d3ecbdfc06545b964a85f28a54` | Partial, 298 unknowns. Checked the arithmetic in ELF instructions. |

All 274 focused host tests passed. Staged PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 armed imports against 1,062 exports in DLL `d58fde10827d6bb88f417993753ae99324dbded2dfa5d20fbea05b92563a48fb`. The preboot census counted 327 uncovered entries.

World67g normal startup reached decoded intro frame 450. Job 69 recorded pass 18 at epoch 1332, slot 0, generation 444. Pass 24 reached the instance owner and refused a byte count mismatch. The shader publication was 028FFF20h and the physical span was 02900040h. See `target/ps5-kyty-world67g.log.err`. This was a sizing error in the first version of the native owner.

### world67h Logical instance range before alignment

The 064D33A1 native startup splice sees the raw sizes. 064D31AC writes a whole-record capacity. 064D33C5 reads it for the published total before 064D341F replaces the sizes for allocation. The latter uses a broadcast 7Fh at 09C94F78 and mask 1FFFFFF80h at 09C94330. For the measured difference, padding of 60h times three replicas accounts for 120h, exactly six records. The regression fixture models A00020h raw and A00080h aligned. The retained logical count must equal the title publication and fit the physical span. Placement, cursors and rotation continue to use aligned sizes. The view begins at replica zero, with the original 48-byte indexing.

The [second batch](world67h-names.tsv) verified [four sites](world67h-verify.tsv) including three new names at canonical SHA-256 `750bb94d12ac03efff5cf94c7be18eb3ba318a6d42893504d78c8f257a1db833`. The text exporter found the prior batch still pending in the same commit. Verified all five previous exports byte-for-byte against the world67g staging directory and checked the pin chain before publishing the combined text. Refreshed all eight pooled copies and the full 064D2A90 pseudo-C body. Zword revision 16 verified 16,023 names. Both batches share the graph and decompilation recorded above. All 274 focused host tests passed again.

The mounted 1,353-row proxy inventory was byte-identical across world67f, g and h. Tests cover storage aliases, a missing or changed semantic, logical size mismatch, empty, partial and overflowing ranges. Staged PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7` resolved 989 armed imports against 1,062 exports in DLL `98d7a8e2033464786137a1b5ea5964cec6e0b0c62ecd80b9af6678c68dc66aa8`. The preboot census counted 327 uncovered entries.

Normal startup reached decoded intro frame 450. Job 69, serial 33920, epoch 1329, slot 0, generation 443 recorded both proxy paths. Pass 18 used shared B2Dh at indirect offset 34332. Pass 24 used shared 3BDh with shader word zero at indirect offset 11484. Its A143 instance buffer starts at 05A80010h with 028FFF20h bytes and stride 48, exactly 895,654 records. The next `SelectAndPrepareProxyDrawMode` at 002F4EF0 refused item 1085B61EA60h in context 10D750A0100h because the linked pass lacked a native FXDB identity. No world submission, fence or presentation is established. See `target/world67h-run.txt` and `target/ps5-kyty-world67h.log.err`.

### world67i Prebuilt proxy material at the engine bind

The first world67h failure was the generic material owner at 002EBB00. It refused `prop_batch_slod` pass 18, ID 1 and k3=1, invalidating the linked pass and pending recipe. The later 002F4EF0 missing-pass message was a consequence. The stock lookup reads the last prebuilt pointer and subtracts the old storage origin at 002EBC4D..50. 002EBC9E updates the CPU shadow and each stage has an independent user-data end check at 002EBCEB and 002EBD1C. 002EBD7F stamps the trailing entry.

The engine's linked scalar window begins at 10 and spans two dwords. The relevant mesh programs use twelve user dwords and their paired pixel programs stop at ten. USER10 selects the proxy list. USER11 originally supplied a byte offset for one load from the same aggregate used by selection. The engine bind now captures the binding set, effect and T32 texture ID at byte four of the validated trailing record. A successful bind publishes the value only for the current thread, image, TLS, context, pass and recording invocation. Segments may reuse it. A rebind clears it before planning. Failed plans retain the existing pass invalidation and transaction rollback behavior.

| Mesh | Mounted FNV-1a | Passes | Material instruction | USER11 copy | Destination |
|---|---|---|---|---|---|
| 2274 | 41824934e382abb0 | 18, 21 | 77Ch | s71 | s106 |
| 2275 | e0ae049ae0c4535c | 19, 20, 22 | 770h | s37 | s106 |
| 2277 | b00e26945d89cae9 | 24, 27 | 73Ch | s39 | s34 |
| 2278 | e4a8cfcb97e1e29c | 25, 26, 28 | 73Ch | s41 | s16 |

The local shader variant replaces this load with a copy of the remapped texture index from USER11, preserving the original instruction span. The selection read still goes to USER2+560h. Meshlet base moves to dword 12 and typed strides begin at 13. The cleared variants use the original zero-selector branch and their own indirect command index. Local evidence includes `target/world67i/probe.tsv`, `window.tsv`, `trial.tsv` and the four disassemblies. The initial standalone mesh test lowers all four programs. Pixel programs require separate validation. Zword 002EBB00 graph `a4416af122650b3ab4e3a3815237879bf126039c74c8e364cdeb746e5111cc74`, artifact `1bcfb4f67d65c5720f2df20d6b95175106c5b43817ef743791b11069915acc92` was partial with 13 unknowns. The original ELF verifies the instructions above.

The first integrated census caught an unserved image array before boot. At 790h in both primary programs and 784h in both cleared programs the shader shifts the loaded ID left by five. The 32-byte image descriptor load follows at 7A0h and 790h respectively. The native producer resolves destination 1 through the existing material heap or matching dictionary token and retains a 1D sampled view. A private array of one and its count are bound at the reflected pair (8,13), (9,14), (6,14) or (6,15) respectively. Only after resolving that image does the draw push its local index zero. The original source ID remains unchanged.

The producer at 0854A0C0 uses the destination map, direct or tagged texture source, and 0854A19F..1F1 to write the index. Zword graph `c1904f0f6d2e462148f98b8f177524debf16bc5e79ca6b6927bda62cb931f920`, artifact `9eccbfe655467852797de1e67b478de52bb76c43c6754ae4fab18259a6456238` was complete with inferred boundary. The canonical database already names the texture path. [Material consumption annotations](world67i-names.tsv) and [fresh IDA verification](world67i-verify.tsv) cover six sites, including three new names. Canonical SHA-256 `a45958bd0afa86fdd650ef4a921de33d6692d97921ff15a18cb54444b6ee23ff`. Refreshed all eight query copies and the full 002EBB00 body. Zword revision 16 verified 16,023 names.

After adding the image owner, 279 host checks passed. The mounted check validates the linked scalar window, unique 1D bank and count, remaining stride claims and relocated SPIR-V for passes 18, 19, 20, 24, 25 and 26. The inventory now covers 1,358 candidate plans with 457 accepted. Every previous candidate kept its prior outcome. Five new cleared candidates include three successful plans. Pixel variants 2459, 2460, 2464 and 2465 still lack a proven quad mask and ancillary input path. No replacement was installed for those failures. The table A tuples from `target/world67i/all.tsv` matched `prop_batch_slod_regiontint_cpv` in passes 18, 24, 25 and 26. Equal links do not establish which records are live.

The model, water, terrain and capture checks passed on staged PE `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7`. All 989 armed imports resolved against 1,062 exports in DLL `f1275fb4e31ad3905307458052d553e340c57e33818ba7adb7ed2d4bf12492f4`. The preboot census counted 327 uncovered entries.

Normal startup reached decoded intro frame 450. Job 69 serial 23997 at epoch 1244, slot 2, generation 413 recorded regiontint_cpv passes 18 and 24, `prop_batch_slod` pass 18 (mesh 2274, T32 D355BCF0h resolved to local index zero, shared 60Bh and indirect offset 18564), and `prop_batch_slod_regiontint` pass 18. The first unserved bind is now `prop_batch_lod` pass 18, ID 1, k3=1. The repeated 002F4EF0 symptom follows this different effect. Its pixel 2383 also needs an implicit-LOD proof at 330h after single-sample lowering. See `target/world67i-run.txt`, `target/ps5-kyty-world67i.log.err` and `target/world67i/proxy.tsv`. This is command recording only. Submission, completion and world presentation remain open.

## world67j Paired LOD proxy materials

The world67i stop at 002EBB00 was a prebuilt material bind in job 69. The consumer at 002F4EF0 encountered the pass invalidated by that failure. Fixing the latter in isolation would have lost all five textures. The native owner now takes the checked 20-byte record, binding set and effect at the engine bind. It preserves the original stamp and lifetime. The pass, recording invocation, title image, TLS and context must still agree when the draw takes its snapshot.

| Mounted prop_batch_lod passes | Mesh / pixel | Mesh read of USER11 + 8 | Selector |
| --- | --- | --- | --- |
| 18 | 2218 / 2383 | 9B8h via s71 | Primary |
| 19, 20 | 2219 / 2384 | 9B8h via s59 | Primary |
| 24 | 2221 / 2388 | 8D0h via s43 | Cleared |
| 25, 26 | 2222 / 2389 | 8D0h via s43 | Cleared |

The graphics scalar window begins at 10 and both stages end at 12. USER10 retains the selector. At PC1E4h the pixel program loads the same USER2+560h field as the mesh selection. Split that binding before taking the selection slot. The mesh keeps the GPU selection buffer. Its specialized scalar load uses local 1D bank index zero. The fragment program reads its own private buffer at relative offset zero. PCs 224h, 2ACh, 678h and 884h read destinations 4, 1, 3 and 0. Destination 2 supplies the mesh. The native copy contains [0,1,0,2,3] after resolving all original IDs and retaining their native views. The original memory stays unchanged. Both arrays and counts use the same material owner as the job 70 wetness mapping, with different destination order.

PS2383 copies the material index into VCC_LO at 2E8h. Three mixed FMAs write VGPRs before the descriptor fetch at 308h. The implicit sample at 330h therefore retains the uniform index. The half interpolation pair 208h/27Ch leaves a temporary in v9. The low write at 2C4h replaces the only half used by the following mixes before the sample overwrites v9. Track live halves across branches and preserve the untouched half on a low write. At 27Ch/284h both halves of v15 carry results.

The first integrated census identified a spurious USER0 storage requirement. The sampler OR operations at 23Ch, 304h and 93Ch forward the fourth word after single-sample ballot lowering. Only an identity operation with dead SCC can lose that numeric use. Other numeric reads still require storage. All six pairs require regular sampler slots 66, 67, 75 and 82. Passes 21–23 and 27–28 still need indexed image_get_lod with a proven derivative and sampler contract. PS2385 PC78h uses slot 82 and a dynamic D2 view. The existing weathering query proof covers different literal samplers.

Local evidence under `target/world67j` includes the mounted probe, disassembly, pixel and sibling inventories and the integrated proxy census. Zword 002EBB00 uses the world67i graph and decompilation above. For 0854A0C0 the graph is `c1904f0f6d2e462148f98b8f177524debf16bc5e79ca6b6927bda62cb931f920` and the decompilation is `9eccbfe655467852797de1e67b478de52bb76c43c6754ae4fab18259a6456238`. The ELF store at 0854A1F1 verifies the destination index. [Five comments](world67j-names.tsv) [verified on reopen](world67j-verify.tsv) with canonical SHA-256 `d2e724934f6ee27ba916f36de195b4d8081e18df0720698707dbd082763cf122`. All eight query copies and both named pseudo-C functions refreshed. Zword sync verified 16,023 names at revision 16.

The focused release run passed 23 shader and 283 host checks. The integrated mounted census moved from 457 of 1,358 candidates to 463 of 1,363. All six gains were the pairs above and no previous passing pair was lost. The separate sibling probe tried 36 prop rows with 12 mesh user dwords in passes 18 and 24. Eleven pixel programs needed indexed GetLod and ten more failed other memory checks, including explicit-gradient array samples. This is a static inventory. It makes no prediction about how often these paths run.

The staged PE retained SHA-256 `75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7`. The model, water, terrain and capture checks passed. All 989 armed imports resolved against 1,062 exports in DLL `d596544a7e0e9108f0dcb383cc8bc8157a997c91b360d0b43cfcf695524db82f`. The preboot census counted 327 uncovered entries.

Normal startup reached decoded frame 450. Job 69 serial 35561 at epoch 1270, slot 1, generation 423 recorded the same four preceding effect/pass pairs. The former bind failure cleared. For prop_batch_lod pass 18 the engine supplied [1474h,137Ch,DD2DDEC2h,1468h,1476h]. All five views resolved and sampler slots 75, 67, 66, 82 were bound. Draw assembly refused A145 at field 178 before recording this draw. CS624 had retained 960,000 bytes for E9DA8713 in this same frame. The root resolver still selects that receipt only for models. See `target/ps5-kyty-world67j.log.err` and `target/world67j-run.txt`. World submission, completion and presentation remain open.

## world67k Shared extra geometry for proxy draws

In world67j the mesh draw lacked only (A,145,0,178). The engine already published this buffer. At 00924A0F in BindRetailContextGeometryAndSharedRows the title reads the class-zero E9DA8713 semantic from 0E639EB8. It loads the base and byte capacity from 0E639E18 and 0E639E20 and calls 009252B0 with stride 48. CS624 binding 3 had retained this exact span earlier in the frame. The draw resolver restricted that receipt to the model path, excluding job 69.

| Mounted mesh | USER2 + 590h | Index times 48 | Scalar read at +4 |
| --- | --- | --- | --- |
| 2218, 2219 | 804h | 848h | 854h |
| 2221, 2222 | 10C8h | 110Ch | 1128h |

Request the retained buffer for an empty read-only frame slot after selecting the rotating root. Both model and proxy readers match the registered semantic and validate image, device, frame, span and arena generation. A different slot can continue to model row zero on model draws. A stale snapshot propagates its error. Direct draws and live title views retain their paths. A143 holds the separate instance array. The integrated test uses the initial and full FXDB members to check the real slot assignment and read-only aliases on passes 18–20 and 24–26.

Zword 00924760 returned a complete graph `edea94e74544e25c6d84a36470c56454f70929e11b9217b96301644bd877b2f8` and artifact `825f59cb49d8366149afa90e652467d8c11043c6eb3f819978f9427d933160e5` with zero reported unknowns. Original ELF instructions at 00924A0F through 00924A2C agree. [Canonical annotations](world67k-names.tsv) and [reopen checks](world67k-verify.tsv) use SHA-256 `e6aa82544748f088b330671d3bfa173131eacab790174217921129a8d5e5aa35`.

The focused release run passed 284 host checks. The proxy census preserved all 463 working pairs out of 1,363 candidates. All four staged checks passed with the same PE, 989 resolved armed imports, 1,062 exports and DLL SHA-256 `6b4e2c5c7a3301c3a501e033143cf4668618c921c32b709691bcf2a2d402a369`. The preboot census counted 327 uncovered entries. The eight query copies and the named pseudo-C for 00924760 were refreshed and verified. Zword sync verified 16,023 names at revision 16.

Normal startup reached decoded intro frame 450. Job 69 serial 31838 at epoch 1317, slot 0, generation 438 reused CS624 buffer FF2EB38F50h with exactly 960,000 bytes for A145. The successful prop_batch_lod pass 18 pair was 2218/2383, shared row E73h, indirect offset 44,388. This raised the observed proxy effect/pass count to five. A subsequent 002EBB00 bind failed on prop_batch pass 20 (1873/2007), prebuilt index 1 and ID 1. Its pixel shader uses an indexed 2D array with explicit gradients. The material owner and shader coverage for this family remain open. No world submission, completion or visible 3D was established. See `target/ps5-kyty-world67k.log.err`, `target/world67k-run.txt` and `target/world67k/proxy.tsv`.

## world67l Layered prop materials

Job 69 in world67k selected prop_batch pass 20. Both linked stages use USER10 and USER11. The highest shared material owner at 002EBB00 snapshots six words from the selected prebuilt entry, preserving the original epoch store. The draw takes that record in the same recording and remaps only its own copy. The texture owner checks the original destination and leases the current image. No global T32 table is uploaded.

| Pass | Mesh / pixel | Mesh read of USER11 + 8 | Selector |
| --- | --- | --- | --- |
| 20 | 1873 / 2007 | 9B8h via s39 | Primary |
| 21 | 1874 / 2008 | 99Ch via s39 | Primary |
| 26 | 1877 / 2013 | 978h via s43 | Cleared |
| 27 | 1878 / 2014 | 978h via s43 | Cleared |

The five pixel reads are at PCs 21Ch, 388h, 534h, 94Ch and B40h, in order of destinations 1, 3, 5, 4, 0. Destination 2 supplies the single 1D mesh image. Destinations 0, 1, 4, 5 supply the four ordinary 2D views. At PC3B8h both branches use destination 3 as a layered 2D view. PCs 460h and 470h supply two XY gradients and an XYZ coordinate. PC4D4h uses an adjusted implicit sample. The translator gives each view type its own descriptor array and count on the same reflected resource path. The private material becomes [0,1,0,0,2,3]. The layered bank contains one descriptor regardless of how many layers that view exposes.

PC3D8h also loads a separate frame input from USER2+DF0h. The mounted initial and full FXDB link places class-zero 12A7C75B at B168 field 446 (`target/world67l/all.tsv`). The existing frame owner uses the +28h view read at 0092908A and the semantic at 009290BE. Zword 00929050 graph `7b00ea5b7367a17037e638a5de8bf527ac8254233da818b985b0e4e852480aa0`, artifact `a007437521ec2489339272f900ab76b0b1ad065b1bfb75bdf9608d88c89cbd58` was complete. This input belongs to the frame independently of the material.

Local evidence under `target/world67l` includes the mounted stage disassembly, pixel and proxy inventories. All 34 shader and 289 host checks passed. The integrated census moved from 463 of 1,363 to 467 of 1,367, with four gains and no losses. Sibling pass 22 still has a wave control-flow refusal. Passes 23 and 24 need indexed GetLod. The accepted pairs do not imply coverage for those alternatives. [Five canonical comments](world67l-names.tsv) [verified on reopen](world67l-verify.tsv) with SHA-256 `4be96ad2ad7995e4397dc71ccf167c1689ba4ad3adf433b663d50a30132995ff`.

The staged PE retained its world67k hash. All 989 armed imports resolved against 1,062 exports in DLL `5e3c59000718791693ea3d9e932217bcc8c20efd7d823f8988d2f36c64aa80a3`. Model, water, terrain and capture checks passed. The preboot census counted 327 uncovered entries. Eight query copies and the two named pseudo-C functions refreshed without fallback. Zword verified 16,023 names at revision 16.

The normal boot reached decoded intro frame 450 and recorded the five prior proxy combinations. Job 69 serial 27213 advanced past the previous material refusal. B168 resolved an independent R16_UNORM frame view with 32 layers. Prop_batch pass 20 material destination 3, T32 133Bh, resolved to tagged record 10263B7BE0h. The resident image was BC7_UNORM_BLOCK, 512 by 512, ten mip levels and 32 layers. Validation received no view type for this streamed record and refused the draw. The registry lookup in view_type_of only examines native token records. It does not carry the sampled view shape chosen by streamed_view_for_snapshot. The logs are `target/ps5-kyty-world67l.log.err` and `target/world67l-run.txt`. No world submission or presentation was verified.

## world67m Streamed view identity at the reader

World67l reached a real layered texture through the engine tag and T32 ID, then lost its type at the reader. A record registered by RebuildRetailStreamedTextureView (0133FEE0) lives in the streamed view table. Ordinary token records live in a different table. A second lookup there returned no type for the 32-layer BC7 image. The consumer correctly refused the untyped array.

The engine description starts at backing +38h. Original instructions at 0133FF56 and 0133FF62 read width and height, 0133FF6E reads mip count, 0133FF7A and 0133FF7E read kind and count, 0133FF8F reads format and 0133FFBB reads samples. Kind and count distinguish a 2D array from a cube. Zword graph `d9f092eff5b770bc5d74ad385895f143aa1c43fa914ef2fba80c2bb1d391905c` and artifact `01f78c1450d1ab273c063abdd524072baef6af56533d16191b5faed9ba2c3312` were partial with 95 reported unknowns. These field names rely on ELF bytes and the matching engine record decoder. [Seven labels and eight comments](world67m-names.tsv) [verified on reopen](world67m-verify.tsv) with SHA-256 `5a6a0f646dc64aba039157117fbfd1187684a02696619332317fe43505305315`. The eight query copies and named pseudo-C refreshed. Zword sync verified 16,023 eligible names at revision 16. Instruction labels are available through retail.py lookup.

The streamed owner now supplies the exact Vulkan view type with its resident range and image lease, including cache hits. The primary, material and fixed sampled readers consume that result. The ordinary registry and dictionary paths retain their existing type sources. A placeholder, a missing array type or a mismatched layer or mip range still fails validation.

The fixture run passed 35 resource tests. The new GPU case used a 32-layer BC7 allocation with levels 2–6 resident. It reused the same view and finalized a held snapshot after invalidation and registration of a different shape. The initial test incorrectly expected a second retirement to find the backing already removed by invalidation. The corrected test checks removal of the surviving registration. See `target/world67m/prim2.log`.

The integrated run passed 289 host checks and four staged checks. The staged PE retained the world67k hash. All 989 armed imports resolved against 1,062 exports in DLL `c6577773bef74cd8ed9d75bf751951993cf6ae10889cd09f1c14a57e57897f85`. The preboot census counted 327 uncovered entries.

A broader offline inventory (`target/world67m/family.tsv`) covered 261 prop effect/pass pairs with 12 mesh and 12 pixel user dwords in passes 18–30. Thirty-six pixel programs lowered with the single-sample option. In addition to prop_batch, cutout_hbb, standard_fabric and um_wind have the six-word read pattern on passes 20, 21, 26 and 27. The mesh material load and some pixel scalar loads move. This is a lead for shared material dispatch. Neither full pipeline compatibility nor live use follows from that count.

Normal startup reached decoded intro frame 450. In job 69 serial 38801, prop_batch 20 recorded an indirect draw at offset 70800 after resolving its six material words and independent B168 array. That brings the observed job to six distinct effect/pass combinations. The next 002EBB00 bind lacked a typed material for prop_batch_retroreflection 20. The linked pass then failed at 002F4EF0. No world submission, sampling results or pixels were verified. See `target/ps5-kyty-world67m.log.err` and `target/world67m-run.txt`.

## world67n Layered props at the shared material bind

World67m first encountered prop_batch_retroreflection 20 under 002EBB00. The engine already selects the effect, pass, material set and trailing record. Resolve them together before 002EBC50 turns the pointer into a storage-relative scalar. Capture only the verified span while retaining the original material stamp, user window and failure paths. Reuse the same image owners and leases as world67m. Only the native record receives separate dense indices for the mesh, flat pixel and layered pixel descriptors.

The first stage reads its register base at 002EBCF0. The second stage at 002EBD0C checks the user limit at 002EBD18. Zword graph `a4416af122650b3ab4e3a3815237879bf126039c74c8e364cdeb746e5111cc74` and artifact `1bcfb4f67d65c5720f2df20d6b95175106c5b43817ef743791b11069915acc92` were partial with 13 unknowns. Register and offset evidence comes from the original ELF and the mounted programs. [Three new names and five comments](world67n-names.tsv) [verified on reopen](world67n-verify.tsv) at SHA-256 `3496a208fd0f98391290f6aa6eb8c48d55d1c2534bbba0081f2118002d8f6089`. The eight query copies and two named pseudo-C functions refreshed. Zword verified 16,023 names at revision 16.

All profiles below use word 2 for the mesh 1D view. The column for the array gives the zero-based destination of the pixel 2D array. All remaining destinations supply ordinary pixel 2D views. The [paired profiles](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_contract.rs) retain the hashes, selector checks, scalar reads and three array sample sites for passes 20, 21, 26 and 27.

| prop_batch suffix | Pass 20 mesh and pixel | Words | Array |
| --- | --- | --- | --- |
| base | 1873 / 2007 | 6 | 3 |
| cutout_hbb | 1945 / 2114 | 6 | 3 |
| standard_fabric | 2391 / 2585 | 6 | 3 |
| um_wind | 2429 / 2645 | 6 | 3 |
| anisotropy | 1917 / 2076 | 7 | 3 |
| retroreflection | 2252 / 2421 | 7 | 3 |
| dirt | 2042 / 2208 | 7 | 4 |
| dirt_um_wind | 2066 / 2227 | 7 | 4 |
| dirt_cutout | 2146 / 2300 | 7 | 4 |
| standard_fabric_dirt | 2409 / 2604 | 7 | 4 |
| retroreflection_dirt | 2146 / 2438 | 8 | 4 |

The shared mesh 2146 needs different pixel spans. PS2438 reads word 7 at D4Ch. PS2300 stops at word 6. PS2421 loads the index at B78h into s106. The SDWA comparison at BECh writes s34–35, and C14h writes a vector register. The shift at C30h and fetch at C3Ch therefore retain a lane-uniform index for the E90h implicit sample. PS2438 likewise keeps the shifted scalar across vector interpolation at 528h. A genuine VCC write still invalidates the proof.

The first integrated check caught two more differences before boot. Wind mesh programs also sample through 400h and 420h, so both sampler 66 bindings matter. PS2076 at 2D8h and PS2585 at 524h use half interpolation. Its attribute selector and unused phase-one operand caused reflection to treat the pointer at USER6+0 as numeric data. The block contains a single table F address (9666C6BD). Only the actual IJ operand and phase-two accumulator can read scalar data here. This preserves the address path without turning it into an extra buffer descriptor.

The second mounted run served 36 pairs and found a second mesh image bank in the eight wind pairs. Those eight stay out of live material admission. The census explicitly expects an unserved D2 array and its count there, and the bind test checks for untouched engine state. Mesh 2429 reads a 90h-stride record from USER2+530h, independent of the material. The next section tracks this dependency. Other passes remain separate, including the control flow at 22/28 and the runtime LOD queries at 23/24/29/30. A matching mesh alone is insufficient.

The final run passed 16 shader checks and 292 host checks including the mounted census. See `target/world67n/reflect.log`, `integrated3.log` and `proxy3.tsv` in the same folder. The four staged PE checks passed. The staged DLL SHA-256 was `bd263a5e4f191b936f749b164236c7484333135f6b0f7ae00d17fb1d4feb8e5c`. The preboot census counted 327 uncovered entries.

Normal startup reached decoded intro frame 450. Job 69 serial 30245 recorded seven effect/pass combinations, now including prop_batch_retroreflection 20. Prop_batch_dirt 20 reached assembly and refused an empty A142 at side 0 dword 28. The diagnostic also lists A63/70, A79/102, A146/110 and A145/178. Check the mapped owners before interpreting every unvisited slot as missing. The terminal trap at 910052800h follows the named refusal. No world GPU submission, completion or visible 3D was established. See `target/ps5-kyty-world67n.log.err` and `target/world67n-run.txt`.

## world67o Shared geometry and key records

World67n reached job 69 through seven recorded combinations. The first dirt draw exposed three unserved inputs. The other two entries in its diagnostic were already served earlier in the frame. The mounted link check joins all five semantic hashes to the actual side, slot and shader read in passes 20, 21, 26 and 27 for dirt, dirt_cutout, retroreflection_dirt, standard_fabric_dirt and dirt_um_wind. Wind retains its independent pending dependency.

| Side 0 field | Hash | world67n | Engine owner | PS2208 access |
| --- | --- | --- | --- | --- |
| 28 | 598EAD6B | A142 | Geometry row 9, key 037D22C8 | PC9F8h, A0Ch reads the first dword at index times 32 |
| 70 | 9FC31AF3 | A63 | Geometry row 11, key 55A9DE44 | PC88Ch, 8A8h reads at index times 8 |
| 102 | 1BA19C0E | A79 | Renderer key array, 256 records of 36 bytes | PC904h, 920h and 954h read bytes 0–35 for a nonnegative key |
| 110 | 6E8725E4 | A146 | Existing rotating child | PCCF4h |
| 178 | E9DA8713 | A145 | Existing CS624 snapshot | PC870h, 894h and 9E4h |

Select by current class ID. The observed slots above may change. The three geometry tables at 09E1F150, 09E1F1B0 and 09E1F270 share ordinals with the live owner and read ID arrays. 0653BFB9 publishes the ID, 009248CF reads it, and 0092493F/4B fetch the owner and data. Rows 9 and 11 now use the same validated snapshot implementation as row zero. They have independent leases and retain frame, device, arena generation and source identity. The key buffer already received a native 2400h-byte transfer at 06F6C49B, generation 4453 in world67n. The reader waits for that transfer, checks the current structured alias against its receipt and holds its own lease. Only empty read-only frame bindings request these sources.

### Wind record producer

The wind pair census exposed a second mesh bank beyond the material. The mounted wind meshes read D108AEFF at USER2+530h. In mesh 2429, PC10F0h loads the field. PC123Ch reads offset 8Ch at stride 90h, and PC12A0h samples the selected 2D image. The sibling load/sample sites are 1238h/129Ch for 2430, 13E0h/1444h for 2433–34, 1298h/12FCh for 2066–67, and 1430h/1494h for 2070–71. The name ripple is inferred from shared lighting techniques that use the same hashes.

029A3300 registers 06AD2A7A and D108AEFF in phase 2. Phase 8 conditionally creates the record ring at 0D068628 for twice the count at 0D03D98C. 081FC131 copies the previous records to the second half of the mapped buffer. 081FC5CD reads the engine object table at 0D03D990. Choose the texture at source +D0h or its fallback at 0E769EF0 before 081FC6C0..CF computes the T32 index. Preserve the keyed overrides at 081FC6D6 and the copy of the current half to 0D068880 at 081FCA3D. 00938BF9..00938CA8 publishes the selected replica. A native owner still needs the two generations of image leases and a remapped copy for the wind shader. The ordinary material reader cannot supply them.

Zword artifacts for 029A3300, 00938B10 and 081F94C0 are respectively `086f18a4f146decdeea651f55339ad5d80943e02059cfe5301eaf146c3d64bb9`, `834630c412266b59548a8ae6ba92a6bf777f671ac48276874b2df49b729a2a76` and `5444db56f3ce2697ddb5f779587b05f14c9a46eb4f804ce39deed306dde4a4a7`. The middle result was complete. The others were partial with 18 and 1,024 reported unknowns. The field evidence above comes from the ELF and mounted shader reads. [Wind annotations](world67o-names.tsv) [verified on reopen](world67o-verify.tsv) with 18 labels and 20 comment heads at SHA-256 `332b4e4076bb1d2dd941098a19cf7e1f48907e7abaddbadce1019df2a47c2d13`. Three globals inside existing IDA items retain offset aliases. The query pool and 53 pseudo-C functions refreshed, and Zword verified 16,029 names at revision 17.

### Geometry and key verification

Zword returned complete results for BindRetailContextGeometryAndSharedRows (graph `edea94e74544e25c6d84a36470c56454f70929e11b9217b96301644bd877b2f8`, artifact `825f59cb49d8366149afa90e652467d8c11043c6eb3f819978f9427d933160e5`) and CreateCRendererKeyStructuredBuffer (graph `bba4be52f04f812d3a1bde6ea3cd5de4db2edb21b60601bfe108c37355a03b7f`, artifact `e82ea6651b66c8b0fe838b9fab30a5e082ac38c0f533686b36d84ddff38cfa1c`). InitializeRetailModeTwoGeometryFreeList was partial with seven unknowns (graph `d49c208f95000bd07c0f6a9d48df714b9d1ec6d0e6cffb9f74766c112a4d51a0`, artifact `c838b6c97cbe40bbcb0ab1a30f403ca42ad96c2430c6fe56057b080e56cd57c9`). Original instructions at 0653BF90..0653BFC2 confirm the 24-entry ID append loop.

The integrated run passed 301 host checks, including actual Vulkan transfer of the renderer key data and the mounted census. The four staged PE checks passed. The DLL hash is `0b41ece20d49687f80a970ec95676df7e77858e87e2e39bd48bf22046c5a3a43`. The PE hash is unchanged and the boundary inventory still reports 327 uncovered entries. See `target/world67o/integrated.log`, `target/world67o/proxy.tsv`, `target/world67o-coverage.log` and `target/ps5-kyty-world67o.log.err`.

[Geometry and key symbols](world67p-names.tsv) [verified on reopen](world67p-verify.tsv) with eleven names and fifteen comments at SHA-256 `853b58e0eebfda6a000670953a8d9f66e71bf6698f675e23b4a8e415f6a75500`. This also promoted BindRotatingRippleAndRelatedInputs after verifying its two ID and wrapper pairs. The eight copies and 19 named pseudo-C functions refreshed. Zword verified 16,037 names at revision 18.

Normal startup reached decoded intro frame 450. Job 69 serial 23437 acquired A142 (448,000 bytes), A63 (104,000), A79 (9,216), A146 (2,048) and A145 (960,000). Prop_batch_dirt 20 recorded the indirect draw at offset 11832 with the seven-word record and layered destination 4. Eight distinct effect/pass combinations recorded. The next 002EBB00 refusal was standard_retroreflection_batch 20. The mounted census shows that the mesh and pixel IDs are shared with the already recorded prop_batch_retroreflection 20. World submission and presentation remain unverified.

## world67q Shared programs across effects

World67o reached standard_retroreflection_batch 20 with an active trailing scalar after recording prop_batch_retroreflection 20. Both use the same mounted shader pair, scalar window and side blocks. The generic material reader had an independent name check. 002EBC5E loads the active pass from context +121D8h, and 002EBCE7 and 002EBD18 read the two user limits. This is the point at which the selected pass can supply a typed layout.

Capture now consumes a single layout from the linked graphics stages. The layered path checks the caller's recording scope, scalar ID and position, 12-dword stage windows, selection and queue semantics at 560h and 320h, exact stage ordinals, code hashes and scalar reads. Only one paired profile may match. Wind remains unserved. The material still belongs to the original effect and set. The test census retains the effect names for regression coverage.

| Pass | Mesh / pixel | First local block length and FNV-1a hash |
| --- | --- | --- |
| 20 | 2252 / 2421 | 112 bytes, 46834A743E1D29DE |
| 21 | 2253 / 2422 | 120 bytes, B1E3F590964C861C |
| 26 | 2256 / 2427 | 128 bytes, A321A8934DB25F10 |
| 27 | 2257 / 2428 | 136 bytes, 746489099E1700C8 |

The shared global block has 1,600 bytes (9B7DE38A109F94DB), and the last local block has 32 bytes (6C1897BCB1579BFA). The mounted test compares all linked block bytes across both names. Passes 23/24/29/30 reuse the meshes with PS2424/2425/2430/2431. Those eight combinations must remain outside the verified material contract. See `target/world67q/compare.tsv` and the [mounted census](../../../crates/skylinevice-arena-host/src/prim/native_geometry/proxy_census.rs).

The offline survey joined `target/world67q/all.tsv` and `selector.tsv` by effect, pass and both stage IDs. There were 2,155 fast-launch pairs with 12 user dwords in each stage in passes 18–30. Of these, 164 combinations across 38 effects and 85 meshes had the primary USER10 bit-28 selector. The single-sample pixel probe lowered 32. The other results were 72 wave-control failures, 48 memory failures, six ballot failures, four input layout failures and two half-interpolation failures. This probe cannot establish mesh linkage, runtime reachability or GPU completion. Cleared selectors are a separate family.

The first host build caught a helper visible only inside mesh_route. The corrected helper is scoped to native_geometry. All 301 checks then passed, including 40 supported layered combinations and the eight wind cases with an unresolved secondary bank. [Two new labels and three comments](world67q-names.tsv) [verified on reopen](world67q-verify.tsv) at SHA-256 `3eb5d6aaa762ddcbdf59e102da97657cc19a6b991d4547a90d000dc645f924ea`. The eight copies and the named 002EBB00 pseudo-C refreshed. Zword verified 16,037 names at revision 18.

The staged DLL `e06b334e17f8b37de1a2f324dd6aee746b5f9d3ac778ab368879ac0cd9895db0` resolved all 989 armed entries against 1,062 exports. The PE was unchanged, four staged checks passed and the census reported 327 uncovered entries. Normal startup reached intro frame 450. Job 69 recorded nine distinct effect/pass combinations including standard_retroreflection_batch 20 at epoch 1196. The next prebuilt id 1 was prop_2lyr_batch **pass 4**. Its material bind was skipped and 002F4EF0 refused the missing native identity before world submission. This pass lies outside the 18–30 survey. See `target/ps5-kyty-world67q.log.err`.

## world67r Two-layer material records

World67q stopped at 002F4EF0 because 002EBB00 could not retain the prebuilt id 1 material for prop_2lyr_batch 4. In the ELF, 002EBC47 masks the index and 002EBC65–6A adds the linked graphics base. The first and second stages use +168h and +178h. Zword graph `a4416af122650b3ab4e3a3815237879bf126039c74c8e364cdeb746e5111cc74`, decompilation `1bcfb4f67d65c5720f2df20d6b95175106c5b43817ef743791b11069915acc92` was partial with 13 unknowns. The original instructions, linked window and mounted stage reads establish the layout.

| Pass | Mesh / pixel | Mesh read PC | Selection / queue | Pixel word 3 read PC |
| --- | --- | --- | --- | --- |
| 4 / 5 | 1833 / 1967, 1834 / 1968 | 9D4 / 9D8 | 560 / 320 | 33C |
| 7 / 8 | 1833 / 1970, 1834 / 1971 | 9D4 / 9D8 | 560 / 320 | 340 |
| 21 | 1846 / 1982 | 9D4 | 540 / 300 | 318 |

Both prop_2lyr_batch and prop_2lyr_procedural_batch share these pairs. USER11 addresses a 48-byte record. Mesh reads word 1 as D1. PS1967 reads word 11 at PC100 and reuses the word 3 array view at 5EC/5FC/64C and B50/B60/BB0. Pixel words 0, 2 and 4–11 select ten D2 views. Preserve destinations even for equal IDs. The engine snapshot owns all twelve words, and the draw retains the three separate banks. For pass 21, 7B09BD38 and 0048742C move along with the 9FC31AF3, 1BA19C0E and 6E8725E4 inputs. The pixel record splits from the selection binding before the mesh claim. Negative coverage includes PS2057 and PS6528 sharing mesh 1833, a short payload, invalid view counts and insufficient device limits.

Across all pass numbers, the offline probe found 470 pairs with USER10 bit 28 and 12 user dwords in both stages, across 57 effects and 243 meshes. Standalone pixel lowering succeeded for 67. The first failures were 148 wave preparation, 116 ballot adjustment, 87 memory, 50 I/O layout and two half interpolation. See local `target/world67r/primary.tsv`, `fields.tsv`, `proxy.tsv` and the tracked mounted test. This survey excludes cleared selectors and gives no runtime frequency.

302 focused checks passed. [Three labels and comments](world67r-names.tsv) [verified on reopen](world67r-verify.tsv) at SHA-256 `7fcd89875c46ebd3c07d4a30f08b2f7d685742bb21bb00863a8934bd33fcdada`. Refreshed all eight query copies and the named 002EBB00 pseudo-C without fallback. Zword verified 16,037 names at revision 18. Four staged PE checks passed. DLL `40dc76f5bae27f8e318dc5df7d9056d601b0fcfad3573051da21d44b9c855951` resolved 989 imports from 1,062 exports. The staged census reported 327 uncovered entries.

Normal startup reached intro frame 450. At epoch 1214 job 69 recorded twelve distinct effect/pass combinations. The prop_2lyr_batch 4 snapshot included mesh DB3495FD and layered 133B, plus repeated flat IDs 1DAC, 1DAD and 1DAF. It recorded indirect offset 73476, followed by cleared prop_batch 26. Job 70 then inherited the scissor and stopped at 0009B250 phase 0, terrain_lod_grass_wetness pass 2 prebuilt id 1. No model draw or completed world frame yet. See `target/ps5-kyty-world67r.log.err`. Mesh 6305 shares PS6064 with 6306. Its PC D98 implicit-LOD access also lacks a uniformity proof.

## world67s Model material recipients

The original 0009B250 inline path checks pass+168 and +178 independently at 0009B5FD and 0009B633. USER10 selects the list. USER11 is the record offset only for recipients whose exclusive user limit exceeds 11. Zword graph `123c4a14e9ba7fe16a1d1dd7c49791bf14fa206a14d53aae5994dde212406747`, decompilation `2685b242a9367f29b094249146a60a0c3a0e2eeccb8af8abab6f4bd3a7c79ec3` is partial. [Verified ELF sites](world67s-names.tsv) [reopened](world67s-verify.tsv) at SHA-256 `40f5f588ceb7577b34f04b67a6e83df14ffc1f224783d3f87ddc7eea4cbc673a`. Hex-Rays returned no body. Refreshed the [manual excerpt](world67s-pass.c), IDA header, eight copies and Zword (16,037 names).

| Family and passes | Linked pairs | USER2 field | Minimum and consumers |
| --- | --- | --- | --- |
| terrain_lod_grass_wetness 1–3 | 6304/6063, 6305/6064, 6306/6064 | 540h then 560h | 16 bytes, pixel words 0–3 D2. Mesh ends at 11. |
| structure_lod_wetness 0–2 | 6257/5996, 6258/5997, 6259/5997 | 540h then 560h | 20 bytes, mesh word 3 D1 and pixel words 0,1,2,4 D2. |

Correction to world67r above. The PC D98 refusal was from the old world66i census. Both current PS6064 and PS6063 lower. PS6064 uses two dword pairs at 57C and BDC, PS6063 at 5C8 and E70. A first compile started before the consumer method was in place. The integrated run passed all 308 checks, including linked pushes and relocated stages for all six pairs.

The [batch runner](../../../tools/boot/world-batch.sh) overlapped 53.35 seconds of tests with staging. The reports in `target/world67s/` cover 12,239 model candidates (5,424 distinct stage pairs) and 1,411 proxy candidates (736 pairs). 3,315 model candidates planned, including 450 with a flat pixel bank alone, 296 with mesh D1, pixel D2 and pixel D2Array, and 42 with mesh D1 and pixel D2. A plan may still have unresolved ownership. The [grouping tool](../../../tools/census/world_families.py) preserves that distinction. Results are per batch.

The staged DLL `e40996d63005ea3f2649b4cedc9e81907425817abd04464149cf7de262606ecd` resolved all 989 imports from 1,062 exports. Four PE checks passed and the census listed 327 uncovered entries. Normal startup reached intro frame 450 and recorded twelve combinations in job 69. Job 70 stopped at 0009B250 phase 0, standard 20 prebuilt id 1. This run did not demonstrate a live grass draw or world submission. See `target/ps5-kyty-world67s.log.err`.

## world67t Standard model materials

World67s reached standard pass 20 in the 0009B250 inline model binder. The [manual pseudo-C](world67s-pass.c) separates the 16-byte trailing pointer record from its variable payload at 0009B544. The linked graphics index from 0009B549/56A gives USER11. Mesh 2670 PC738 and 2671 PC708 use USER2+560h to read word 2 as D1. For PS2965/2966 PC358 loads word 3, shifts the ID by five and loads the descriptor into s20–27. PCs 430/440/494 use this array view. Pixel words 0,1,4,5 are D2. Preserve the full owned payload, including bytes after the verified views.

| Pass 20 / 21 pixels | Effects | Minimum |
| --- | --- | --- |
| 2965/2966, 2996/2997 | standard, standard_secmo | 24 bytes |
| 3119/3120 | standard_lod, standard_cloth, standard_cloth_secmo | 24 bytes |
| 4606/4607, 4745/4746, 5083/5084 | standard_flakes, standard_glints, standard_translucency | 24 bytes |
| 5024/5025 | standard_retroreflection, additional word 6 at PC204 | 28 bytes |

Both stages keep the same record binding in job 70. This differs from job 69 where the mesh also needs the selection data at this slot. The two paths share image remapping. The mounted check verifies sampler ownership (66,67,75,82), both push ranges, relocated modules and the bank claims. Standard_specw PS5047/5048 remains outside this set, with a pending implicit sample at E44. No ownership follows from a common mesh alone.

The family report joins prior job 65 depth observations by effect, counting each log once. All three of world67q/r/s mentioned standard, standard_dirt, standard_anisotropy_dirt, standard_2lyr_pxm_interior, standard_emissive_layer, standard_interior and terrain_lod_grass_wetness. Later selections can differ. The projected dirt 20/21 pairs 3801/4044 and 3802/4045 read mesh word 2 at 7BC/7A0, pixel array word 4 at 334 and seven total words. Anisotropy dirt 3378/3656 and 3379/3657 use mesh PCs 7D4/838, pixel array word 4 at 494 and eight words. See local `target/world67t/{families.tsv,siblings.tsv,likely.tsv}`.

[Three names and comments](world67t-names.tsv) [verified on reopen](world67t-verify.tsv) at SHA-256 `d337ca7ead86624ad6d85355afff74c8b3a4194b0ccc592c46fe38a773adf7e3`. The IDA header and manual excerpt were refreshed separately because Hex-Rays returned no body. All eight copies refreshed and Zword verified 16,037 names. Editing the batch script during compilation interrupted its first invocation. The rerun reused the built test binary. 313 checks and two report tests passed. The staged DLL `efa4595f771a22872f35b8aea2ac82d6f37379e11105c54d69c54e99873df75e` resolved all 989 imports from 1,062 exports. Four PE checks passed and the census listed 327 uncovered entries.

Normal startup reached intro frame 450, recorded twelve proxy combinations and reached job 70. This time terrain_lod_grass_wetness 2 acquired its full 16-byte material and four streamed D2 views. IDs 4006/4005/4008/4007 resolved to 512/1024/1024/512 square BC7 or BC1 images. 0009B250 reached phase 2 at epoch 1296. Draw assembly failed at A2. The diagnostic also reported null A146, A227, B51 and B228. It stops resolving frame roots at the first failure, so this is a list of candidates, not five proven missing owners. No model indirect was recorded, no completed world submission was demonstrated, and standard 20 was not verified live. See `target/ps5-kyty-world67t.log.err`.

## world67u Report independent draw failures together

The first null lowered input stopped draw assembly. The surrounding diagnostic previously counted every later null field as missing, even if its owner had no chance to run. The mesh path now remembers which read-only roots it requested. Only on failure, it checks remaining eligible roots once per slot and reports resolved, absent and errored roots separately. Plain descriptors retain their own result even when a read-only field shares the slot. The original error still propagates before descriptor writes, CS656 and the mesh draw. No success status is synthesized for failed work.

The mounted link test now checks all five fields in both grass effects for passes 1–3. The second grass effect has a distinct material layout. These are shared global fields only.

| Table and slot | Semantic | Pass 1 byte offset | Passes 2–3 byte offset |
| --- | --- | --- | --- |
| A2 | 06AD2A7A | 1A0 | 1C0 |
| A146 | 6E8725E4 | 350 | 370 |
| A227 | D108AEFF | 510 | 530 |
| B51 | 3D781CDA | DE0 | B50 |
| B228 | F7387DD4 | 1020 | C90 |

Zword 00938B10 graph `3d39875f3952b2a0ec258b32bd3ba282912e9abe66f81f1924a81293d766baa2`, decompilation `834630c412266b59548a8ae6ba92a6bf777f671ac48276874b2df49b729a2a76` completed with no reported unknowns. The ELF confirms independent rotating shells for A2 and A227. Worker flags select the serial cell. Mode bit 1 selects two or three lanes. With bit 0 set, use the low stamp plus a wrapping late adjustment of count minus one only if the upper stamp exceeds the serial. Select the child at the remainder, then the +28h record.

PS6064 loads the A2 count at PC C4. In the loop, PC150 computes the 90h stride, PC19C reads the +8Ch T32 index from A227, PC1B4 loads the descriptor and PC1C0 samples the same D2 bank used by the four material views. PS6063 has the same access pattern. The rotating record indices need remapping and retained images before any nonempty loop can run.

316 focused checks passed. [Five labels and comments](world67u-names.tsv) [verified on reopen](world67u-verify.tsv) at SHA-256 `1c824c463cbed8b7f2c30b384ef097e7e3860e9755a1ae88ea6e6b07c43f2f85`. The named 00938B10 pseudo-C regenerated without fallback, eight copies refreshed and Zword verified 16,037 names. The staged DLL `45d975eb1a1bc34e83e46cd18090ad32a25b587f4b4f70aef5f7f4d6a0793aeb` resolved 989 imports from 1,062 exports. Four PE checks passed and 327 census entries remain uncovered.

Normal startup reached intro frame 450, twelve proxy combinations and job 70. At epoch 1286, terrain_lod_grass_wetness 2 failed in phase 2. A146 resolved after the A2 miss. A2, A227, B51 and B228 remained absent. Both rotating shells were live, mode 2, serial 1017, lane 0 with +40h record aliases. Constants id 8, child 101E0668C0. Records id 38C, child 1027391C60. The engine count was 2. See `target/ps5-kyty-world67u.log.err`. This was a verified diagnostic result. The failed draw never reached submission.

## world67v Grass frame textures and ripple records

Job 70, 0009B250, terrain_lod_grass_wetness passes 1–3. The missing inputs in world67u came from three publications.

- B51 reads 0C036B60 after engine dictionary selection at 0654F665 and the null path at 0654F67C. B228 independently reads 0C161A20, using the F7387DD4 semantic at 0D06865C. Both use the direct +28h record. The shared resolver fills empty slots only and checks the sampled view.
- A2 and A227 use the original 00938B10 selection for each rotating wrapper. At 081FC104 and 081FC180 the producer locks the selected children separately. 0133E681 multiplies the low twelve stride bits by the element count. Direct storage is at child+18h. The +1600h usage branch adds the lock offset, zero for these calls. The +980h special mapping is outside this proof. Constants include both 2A8h elements. PS6063/6064 use the count at 081FC1B3 and the current 90h rows. History stays with the engine.
- 081FC5D4 indexes the source table by the row ordinal. Use its +D0h owner or the engine default at 081FC79E. Verify the record token against the original +8Ch index, lease that D2 view and rewrite only +8Ch in the private upload. Material indices occupy 0–3. Ripple indices start at 4 in the same fragment bank. The layout signature and sampled-image limits include every entry. A bad lease, inconsistent ID or absent record backing cannot yield a valid draw. No support for wind history is implied.

Zword binary `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Partial functions were checked against the original ELF, including both lock branches, the current loop, the default selection and the T32 store.

| ELF | Status | Graph | Decompilation |
| --- | --- | --- | --- |
| 0x0092CD20 | complete | `e398d2c1930bfb5d73eee6fcca013ac86d21691d615d4570e0d47e44b7c5ffdc` | `79155101163801b03c49f9b91262057d052777813aa1d476f230ea609ada918e` |
| 0x0654ECA0 | partial | `fa9792415fd77af84d57effa8284d0128aace8d19bb21b2f97f6c68a8cb84ece` | `372a90ffd6701404fb73816336d1d1a811d9ceaf746f6d5279977537a6282d68` |
| 0x029A3300 | partial | `70cae77e5c9e4e3abe147dbd1194f5bcb8c1d2530ced889223be69b23d06fce4` | `086f18a4f146decdeea651f55339ad5d80943e02059cfe5301eaf146c3d64bb9` |
| 0x0133E600 | partial | `3e95a40c69600e46cf4d974630a97fd392160bf6ffa6e0de206ea2c2d673d488` | `d144f468428ff3a8595c4db05fe7bea01a8e74d2cb288e37c52c35bfc02dd551` |
| 0x081F94C0 | partial | `d3c09da452f848e5d1c58b6d656c150e83ffc0eedc79602b0a79f509604a8aaa` | `5444db56f3ce2697ddb5f779587b05f14c9a46eb4f804ce39deed306dde4a4a7` |

[Texture names](world67v-names.tsv) and [reopen checks](world67v-verify.tsv) verified nine names and ten comments at `8150a97d2d57f1abe0d023ba0ff809ff28eb7bac5fa53fc8be2ce23c6632d252`. All 13 named pseudo-C functions regenerated. Eight query copies refreshed and Zword synchronized.

[Lock and row names](world67w-names.tsv) and [second reopen](world67w-verify.tsv) verified nine names and comments at `b1f4432ab6683fee98ad5c969965997c01d8eee32a3327e4485a45119d998099`. The export helper initially expected an older prior export. After checking the working text against the verified world67v export, publication succeeded. Both named pseudo-C functions regenerated without fallback, eight query copies refreshed and Zword verified 16,039 names.

322 checks passed. Staged DLL `3ee2abe8a8d84e295c89aa336a4d053e5dd1e6d8d7fdb0b9074f84cdd82d596b` resolved 989 imports from 1,062 exports. Four staged PE checks passed. Boundary census reported 327 uncovered entries before normal startup.

World67v reached intro frame 450, twelve distinct job 69 proxy combinations and two job 70 model recordings at epoch 1333. Standard 20 recorded CS656 with 57 meshlets. Grass 2 recorded CS656 with nine meshlets. A2 uploaded 1,360 bytes, A227 uploaded 288 and the extra texture owners were 10A001EB340 and 10A001EB2C0. B51 resolved to BC7_UNORM_BLOCK and B228 to R16_UNORM. The next 0009B250 phase 0 refused standard_emissive_layer 20 prebuilt scalar 1. No GPU completion or world presentation established. See `target/ps5-kyty-world67v.log.err`.

## world67w Emissive and dirt model materials

The world67v failure was on the 0009B250 inline model path at phase 0. The pass reads scalar 1 relative to engine storage. The existing model capture gives mesh and pixel stages the same private material snapshot at USER[2]+560h, checked against both mounted stage hashes and the pass ordinal. Mesh word 2 remains D1. All remaining image words except the indicated layered word are flat D2. Preserve bytes after the indicated prefix.

| Effect | Passes | Mesh and pixel | Prefix words | D2Array word | Pixel source |
| --- | --- | --- | --- | --- | --- |
| standard_emissive_layer | 20, 21 | 4199/4329, 4200/4330 | 7 | 3 | 7D4, descriptor 7F4, gradient samples 8B8/8C8 and adjusted sample 91C |
| standard_dirt | 20, 21 | 3801/4044, 3802/4045 | 7 | 4 | 334, samples 40C/41C/470 |
| standard_anisotropy_dirt | 20, 21 | 3378/3656, 3379/3657 | 8 | 4 | 494, samples 56C/57C/5D0 |

The emissive implicit sample at 5E0 has a scalar index. PS4329/4330 load material word 1 into s106 at 574, scale by 32 at 5A8 and fetch the T32 descriptor at 5C4. The half interpolation at 584, 58C, 59C and 5BC writes a vector register. Admitting the exact VOP3 35A form preserves the scalar proof. The regression overwrites VCC before the shift and before the fetch to check both invalidations. All five lane-uniform tests passed. The mounted check requires all 24 pass variants across twelve families, validates the paired stage IDs, descriptor bank ownership, sampler slots 66/67/75/82 and relocated SPIR-V.

World67w scanned 12,239 model candidates. Planned cases increased from 3,315 to 3,357, with 42 gains and no losses. The number reporting implicit-LOD failures fell from 201 to 92. A plan may still have missing inputs. The paired 4199/4329 and 4200/4330 programs also occur in standard_emissive_layer_secmo. No new ELF address was identified. The new PCs are relative to the mounted shaders.

A separate paired interface check of standard_interior 20/21 found two independent failures. Mesh 4843/4844 emits 0–10, including packed 300808. Pixel 4814/4815 consumes 1–10, including 300008. The current high-half mapping to 0 overlaps the mesh's existing output even though the pixel does not consume 0. Both stages need a shared free location. Independently the pixel decoder stops at 1C14 on F08C0F0C. Pinned Kyty ImageOps.cpp identifies opcode 23h as image_sample_d_cl, which uses both gradients and a minimum LOD. Verify support for the clamp on the enabled Vulkan device before lowering. Related PS3339/3340 also reaches this opcode at 270C.

322 arena checks passed. Staged DLL `50e7907c78dd15022851c4b46302255617389f21c52ddc71536e35a252779125` resolved 989 imports from 1,062 exports. Four PE checks passed and 327 census entries remained uncovered before the boot.

The normal boot reached intro frame 450, twelve distinct proxy combinations and CS656 model recordings for grass 2 (seven meshlets) and standard 20 (57) at epoch 1264. Standard_emissive_layer 20 passed phase 0 and acquired all seven material views, including the BC7 array. Phase 2 reported A72 absent and resolved A146, A100 and A145 after the failure. No completed world frame. See `target/ps5-kyty-world67w.log.err`.

## world67x Shared geometry read rows

PS4329/4330 at 27C read USER[2]+2C0h. The mounted initial and full FXDB side records map this to class 0 hash 7543300E, slot A72 in world67w. At 298 the shader loads +10h in a 48-byte E9DA8713 record. PCs 2A4 and 2A8 select its high word and scale by 24. PCs 2AC and 2B4 read offsets 0, 4 and Ch from the selected geometry row. A link field alone does not establish a shader read.

| ELF | Zword graph | Decompilation | Evidence |
| --- | --- | --- | --- |
| 00924760 | `edea94e74544e25c6d84a36470c56454f70929e11b9217b96301644bd877b2f8` | `825f59cb49d8366149afa90e652467d8c11043c6eb3f819978f9427d933160e5` | Complete. 009248CF reads the live ID, 0092493F selects the owner and 00924A05 bounds the loop at 24. |
| 0653BD90 | `d49c208f95000bd07c0f6a9d48df714b9d1ec6d0e6cffb9f74766c112a4d51a0` | `c838b6c97cbe40bbcb0ab1a30f403ca42ad96c2430c6fe56057b080e56cd57c9` | Partial, seven unknowns. Original ELF 0653BF90..0653BFC2 confirms the 24 lookups and ID publications. |

Read IDs begin at 0BF8F610 and owners at 0BF8F480. The same ordinal selects a dword capacity key at 09E1F150, a qword stride at 09E1F1B0 and a dword read hash at 09E1F270. Ordinal 12 gives key 698A813B, stride 24, hash 7543300E, live ID cell 0BF8F628 and owner cell 0BF8F4E0. The complete contiguous 384 bytes match in the retail ELF, baseline PE and world67w PE at SHA-256 `1fa151b60b350b91520cfda34888fd164c037823f6c23cf602674514b2a0f2f2`.

Both draw paths select the unique nonzero read ID shifted right two, then validate the selected owner, key, stride, count and arena span. Each ordinal has independent weak receipts. A live lease can be shared only for the same image, device, frame, span and arena generation. The dedicated CS624 input and already published bindings retain precedence. The tests cover the first and last entries, an out-of-table sentinel, duplicate IDs, changed low bits, wrong keys and spans, and expired leases.

[Eight annotations](world67x-names.tsv) [verified on reopen](world67x-verify.tsv) at `635c23bf6be8be425e79103adbe36d40cf769d1f569850196fe17a37caebbc37`, including six new names. Both named pseudo-C functions regenerated without fallback, eight query copies refreshed, Zword revision 20 verified 16,042 names. The boot report now extracts the full slot lists even when the ordinary 700-character excerpt cuts them off. Three report tests passed and the world67u and world67w logs reproduced their original missing and resolved sets.

World67x passed 323 checks and the four PE checks. Staged DLL `ecd0c1fb1a9e4a7178db2064513c0671cd4d9e7d9730044013254a1ff6e3dc54` resolved 989 imports from 1,062 exports. The table digest matched again. The pre-boot census listed 327 uncovered entries.

Normal startup reached intro frame 450, twelve distinct proxy combinations, then standard 20, grass 2 and emissive 20 recordings of 57, nine and 15 meshlets. A72 supplied 27,840 bytes in 24-byte records. The next phase 2 standard_anisotropy_dirt 20 draw resolved A142, A63, A146, A100 and A145, leaving only A79. The proxy had acquired A79 in the same epoch 1353. No world submission established. See `target/ps5-kyty-world67x.log.err`.

## world67y Shared renderer key records

The world67x proxy acquired A79 at epoch 1353 with a 9,216-byte range. The model path at that epoch had the identical class 0 ID, yet routed from the shared frame roots directly to geometry. At 033126C8..033126E8 the engine creates 256 records, each 24h bytes. 033126F8 and 03312712 publish the object and 1BA19C0E semantic ID separately. Zword 033126C0 graph `bba4be52f04f812d3a1bde6ea3cd5de4db2edb21b60601bfe108c37355a03b7f`, decompilation `e82ea6651b66c8b0fe838b9fab30a5e082ac38c0f533686b36d84ddff38cfa1c` completed with no reported unknowns. The ELF matches the creation parameters, publications and lookup.

The initial and full FXDB link resolves USER[2]+330h to 1BA19C0E. PS3656/3657 load this field at 8DC, multiply by 36 at 900 and read +20h at 924. PS4044/4045 have the same sequence at 89C, 8C0 and 910. Model and proxy draws now acquire the same verified transfer after resolving the rotating root and the extra CS624 buffer. Each holds its own alias lease. An earlier error, changed transfer, wrong device or stale generation still fails the acquisition. Direct draws remain outside this path.

[Four annotations](world67y-names.tsv) [verified on reopen](world67y-verify.tsv) at `420005947b7a45c0f337f44673811415fa4273625e97427cee72d65211757aec` with three new names. The named pseudo-C for 033126C0 regenerated without fallback, eight query copies refreshed and Zword verified 16,042 names. 324 arena checks and four PE checks passed. Staged DLL `acda4481b10870cb5537e495da9d3693f524af35dc15d9009c83c76600060511` resolved 989 imports from 1,062 exports. The pre-boot census listed 327 uncovered entries.

World67y reached intro frame 450. Both the proxy and model readers acquired buffer FF265224D0, 9,216 bytes, epoch 1230, frame generation 410. Twelve proxy combinations and four model passes recorded. Standard 20 used ten meshlets, grass 2 five, emissive 20 fifteen and anisotropy dirt 20 one. The next 0009B250 phase 0 refused standard_ground 20 scalar 1. No completed world frame. See `target/ps5-kyty-world67y.log.err`.

The ground mesh pair 2840/2841 loads USER2+560h at 694/690 and reads word 2 at 738/6FC. PS3129/3130 and PS3874/3875 use the same material field, flat words 1, 5, 4 and 0, and D2Array word 3 at 1A8. The runtime array samples use s20 at 280/290/2E4. The earlier array sample at 214 is the separate fixed +DF0h field. Sampler slot 64 joins 66, 67, 75 and 82. PS3862/3863 read the same six words but do not load sampler slot 64. These are candidate siblings for one batch.

## world67z Ground and cutout model shaders

The world67y phase 0 failure was on 0009B250, variation 0. Original ELF 0009B44A..481 loads the technique word through effect+C68h, extracts its nine-bit pass base at bit 15, adds the variation and checks the resulting C78h entry against the active pass. The [manual excerpt](world67s-pass.c) preserves the branch on a change. The installed model thunks are checked separately against the staged PE.

| Pass | Mesh | Pixel | Effects |
| --- | --- | --- | --- |
| 20 / 21 | 2840 / 2841 | 3129 / 3130 | standard_ground, standard_lod_ground |
| 20 / 21 | 2840 / 2841 | 3862 / 3863 | standard_cutout_hbb, standard_cutout_hbb_secmo |
| 20 / 21 | 2840 / 2841 | 3874 / 3875 | standard_cutout_hbb_ground |

The exact pass and two program hashes select the six-word layout. Mesh reads word 2 as D1. Pixel reads word 3 as D2Array and 0,1,4,5 as D2. Both read USER2+560h. The mounted check now covers 34 effect/pass combinations with negative checks on the layout, pair and pass. The ground programs add fixed sampler 64, B248 (92B1B5AE, USER2+AD0h at 694) and B249 (0D0390FD, USER2+A90h at A58). Both inputs are flat sampled D2. The existing shared texture path follows the engine's publications at 0094052E and 009406B1. Field evidence is in the local world67z/fields probe and world67y stage listings.

Zword 0009B250 graph `123c4a14e9ba7fe16a1d1dd7c49791bf14fa206a14d53aae5994dde212406747`, artifact `2685b242a9367f29b094249146a60a0c3a0e2eeccb8af8abab6f4bd3a7c79ec3` was partial. 0093F9C0 graph `1fc1920b3ee7e720a03c8a25a9740fda1a51b476ba87af129eedc15495df3ab3`, artifact `fc7d749d47ac77789054b26a3dc08af90f6cdf02a75e947a2aca2d924b9ef7aa` was also partial. Checked the selector and texture reads against the original instructions.

[Three labels and comments](world67z-names.tsv) [verified on reopen](world67z-verify.tsv) at `d431804d72affa855c4601f6034d0da554c544d8fb849f8eada6bfcdbca237de`. All eight query copies refreshed and Zword verified 16,042 names. Hex-Rays produced only a header for 0009B250, so the checked manual excerpt above carries the body changes. All 324 arena checks and four staged PE checks passed. DLL `b8fcddd7fe477d7fa9dd353993e6bf7bc4eaa0c0b0825ee7d2bfc45f7a5c7992` resolved 989 imports from 1,062 exports. The pre-boot census listed 327 uncovered entries.

World67z reached intro frame 450, twelve proxy combinations and five model recordings. The new standard_ground 20 draw recorded one CS656 group and one meshlet at epoch 1348. No completed world submission was established. The next 0009B250 phase 0 refused standard_2lyr_pxm 4 scalar 1.

The next family has independent shader obligations. Mesh 2966 / PS3302 use twelve user dwords. The mounted check stops on whole-quad execution at 68 with a DPP exchange at 33C. Check the source lanes for 33C, 344 and 35C before changing predication. Passes 5 (2967/3303) and 21 (2972/3309) stop on runtime D2 gradient access at 3D4 and 400 respectively. Preserve explicit derivatives. Local evidence is in `target/world67z/model.tsv`, `target/world67z/stage-3302.txt` and `target/ps5-kyty-world67z.log.err`.

## world68a two-layer model and Scarlett comparison

The existing 0009B250 producer now recognizes the paired fingerprints for standard_2lyr_pxm passes 4, 5 and 21. The twelve-word material prefix uses mesh D1 at word 1 and pixel D2Array at word 3, preserving the tail. USER2 accesses start at 560h for the first two pairs and 540h for the third. The mounted test checks paired stages, sampler slots, push data and relocated SPIR-V structure.

PS3302 shader-relative PCs 33C..35C exchange values within quads under linear predication. DB0 captures gradients before the VCC branch. Nested VCC diamonds at 10CC and 15F8 use the selected VGPRs at the sample. PS3303 also needs explicit flat D2 gradients. PS3309 saves M0 into s10 at 270h, leaving USER11 intact for CC8 and the D74 fetch. These are shader offsets, with no new title VA or canonical name change. The existing [producer pseudo-C](world67s-pass.c) still describes the CPU continuation.

325 integrated checks passed. The separate shader suite passed 267 of 268. The Wave64 projection test at projection.rs:576 also failed on an isolated build of e4c4b61f. The staged PE SHA256 was 75709261c55d2cc382c50ceea6708d58fc56093521268af4db1f3ceee5f0ebe7. The census counted 1,832 uncovered sites across 327 entry points. Normal Kyty startup recorded 12 proxy and seven model combinations, including standard_2lyr_pxm/4, before phase 0 refused the storage-relative scalar for standard_2lyr_pxm_interior/4. The recorder does not establish completed or presented world draws. See target/world68a/model.tsv and target/ps5-kyty-world68a.log.err.

The next family includes PS3339/3340/3345. The decoder stops at MIMG 23h (F08C0F0C at PS3339 PC 270C), preventing branch resolution. Recover the gradient and clamp contract before enabling these pairs. The [Scarlett comparison](../../howto/scarlett-pipelines.md) associates the interior pass with two distinct stencil write masks. Resolve state from the PS5 producer.

## World68b–g Vulkan cache and interior materials

The driver cache belongs to the Vulkan device. The default directory is `%LOCALAPPDATA%/SkylineVice/pipelines`. Set `SKYLINEVICE_PIPELINE_CACHE_DIR` to a directory or `off` to disable persistence. Seeds are bounded to 128 MiB and checked against vendor, device, driver, UUID and digest. A missing or rejected seed starts cold. Checkpoints run on model refusal and device teardown. The request count measures calls using the handle. Vulkan does not report a hit for each request here.

The first-world program cache lowers mounted shader pairs in memory during effect registration. Device, mounted generation and selected pass matter. Live resources, attachments, fixed state and dispatch stay with the draw. Set `SKYLINEVICE_MESH_PREWARM=0` to disable. The cold and warm runs world68b/c each used 19 prewarmed entries before refusing interior pass 4. The driver seed went from empty to 12,056,809 bytes, reloaded that size and wrote 16,741,061 bytes. Request counts were 1,297 and 1,193. Timing benefit is unmeasured.

At RunRetailPassDrawIndirectAndDispatch_9B250, standard_2lyr_pxm_interior passes 4, 5 and 21 select MS/PS 2982/3339, 2983/3340 and 2988/3345. The 16-word material uses D1 at word 1, D2 array at 3, cubes at 4 and 11 and twelve ordinary D2 slots. PS3339 offsets 270C and 2A48 use clamped gradients. Mirror the mixed P0 and smooth varying at pair link. All six modules passed spirv-val for Vulkan 1.3. Offsets are shader-relative. No new ELF label follows from the shader IDs.

World68d consumed the prewarmed interior pair but both cube slots resolved to checkerboards. The live records were 512 square, six layers, ten levels, formats 48h and 5Fh. The existing refusal correctly protected the draw. The stock texture producer CreateRetailStreamingTextureBacking (03004DA0) uses CalculateRetailSurfaceSpanAndAlignment (03819340) and publishes count and stride. RebuildRetailStreamedTextureView (0133FEE0) supplies the drop count. Zword returned partial analyses for all three. For fully resident tile mode 5 only, retain the shared TXD face chains and allow final allocation padding (102000h to 110000h and 204000h to 210000h). The padding is never read. Face order is an inference from the complete surface layout and still needs pixel verification. Sparse records have different residency and remain unserved. Set SKYLINEVICE_CUBE_TRACE=1 for bounded mapping diagnostics.

World68e identified the [smaller cube allocations](../ps5-streamed-texture-assets.md#world68-cube-residency). World68f resolved real BC1 sRGB and BC6H unsigned float cube views in words 4 and 11. The shared planner now derives the reduced face chains from the descriptor and resident base level. World68h subsequently exposed the initial sparse reservations. The retail descriptor rule below resolves their base level even for equal-sized mip tails. See the [allocator excerpt](world68g-stream.c) and [canonical rows](world68g-names.tsv).

### Mesh output budget

World68f then stopped at 34,816 bytes of mesh outputs against 32,768 available. The device computes the parameter budget from its component limit, memory limit and padded vertex and primitive counts. For 128 vertices and 128 primitives on this GPU, position and triangle indices leave room for fourteen user vec4 outputs.

The linker first lowers a normal pair. When its P0 mirror exceeds the budget, it checks the actual VINTRP reads, FXDB linkage and mesh exports. A mixed semantic with one smooth channel can move that value into an unused channel of an ordinary smooth output. The writer reserves that channel, both stages use the same mapping, and the original location carries the flat value. Other interpolation modes, missing links, duplicate exports and insufficient space cannot authorize packing. The binder still checks the final module against the negotiated limits.

For passes 4, 5 and 21 the packed shader reads smooth 12.x at 1.y and keeps flat 12.yzw at location 12. The six packed SPIR-V modules passed Vulkan 1.3 spirv-val locally in target/world68g. Shifted-semantic and conflict fixtures check that the rule does not depend on these ordinals or locations. The offline direct inventory has no device budget and remains a lowering count.

### World68h sparse cube and Scaleform mask pop

The first boot of the compacted build (world68g) reached a separate mask pop via 005129AA. RDX was null at 01A1DE12 with the prior mode six. The stack returned to 005129B6. Zword graph 83d5b991af8aa29dabc11864250e31d319cdd4d6489b3eb9c6b93c290623b17e and pseudo-C 7f428dc0ee3fbfd043ba994da15a33b56305aeabab2fd23aa4f1d844da4aabde are partial. Stock pops and releases items before selecting mode 1 reference zero or mode 6 reference remaining count. The native handoff uses the ordered child state owner at that decision, then rejoins the epilogue. The depth query uses the current target holder. A live console context retains original instructions. See the [mask contract](contracts/scaleform-filter.md).

The same DLL in world68h recorded 49 meshlets for the first interior draw (frame epoch 1234) and stopped on another material with a pair of initial sparse cube records. The renewed [cube analysis](../ps5-streamed-texture-assets.md#world68-cube-residency) uses the engine's dimensions at 013429B2. It supersedes the earlier allocation-size inference. All three packed interior pairs validated offline. No completed world image was observed in either run.

### World68i resident cubes and interior variants

The normal boot of staged PE `5f57e1172ecfb3ca37706aa9bb57ccc22b5cf547ca0f9952c2386954301364fa` had 327 uncovered renderer entries. It played 450 intro frames and consumed 20 prewarmed programs. Both sparse and replacement allocations reached the cube owner. Twelve proxy and nine model pairs recorded, including standard_2lyr_pxm_interior/4 and standard_dirt/20. Phase zero at 0009B250 refused prebuilt scalar storage for standard_2lyr_interior/4. No world completion or present was established.

The [second canonical batch](world68i-names.tsv) verified nine names and ten comments after reopening PS5 IDA, pin `e0d021ad28cf4e5b4c2e981352da1c1ab8bbe4919627fe03d4a6fee3550de452`. The two batches regenerated seven and two pseudo-C bodies respectively, without fallbacks. Each refreshed eight query copies and the Zword working store.

The mounted non-PXM and curved variants share the 16-word interior layout. Mesh 2938/2939/2944 reads word 1 at A58/AAC/A58, and 2731/2732/2738 at 800/B3C/800. Pixel 3265 reads USER11+C at 328 for the array and +10/+2C at 1D08/1E44 for the cubes. Pixel 3019 uses 32C, 1B40 and 1C7C. Both families cover every other word except mesh word 1. The ordinary standard_2lyr family instead spans twelve words. PS3134 reads +C at 2DC and selects the array through s28 at 398 for the gradient sample at 590. Mesh 2848 reads +4 at 92C. Passes 4 and 5 use the USER2 record at 560, pass 21 uses 540 (hex offsets). All eighteen new standalone modules passed Vulkan 1.3 spirv-val. Exact pass and both code fingerprints select the layout and record offset together. This does not authorize an arbitrary prebuilt scalar write.

### World68j–l direct model materials

World68j passed 328 integrated checks and the staged gates. The normal boot consumed 22 prewarms, recorded standard_2lyr_interior/4 for the first time and reached 00301320 phase 3, standard/26. It stopped at the prebuilt scalar before selecting the item. Twelve proxy and ten model pairs recorded. The unchanged PE hash identifies the installed hooks. The native DLL changed.

The [existing 00300380 fallback](../../../crates/skylinevice-arena-host/src/prim/native_geometry/model_pass.rs) chooses direct or indirect work *after* material selection. Zword pseudo-C `f7a300509a35d3f86aa1679f00ff4338207b3f10540d428e2d0e31aae554ed46` is partial. Keep the existing TLS flags, tier, item, skip and linked scalar decisions. Pass the selected material independently of the optional CS656 work. A direct draw uses the leased meshlet header, the linked USER10 mirror, a private USER11 record at offset zero and a stride from the actual typed binding. The indirect branch keeps its GPU list and command.

MS2674 and 2675 read USER2+560 at 6D8 and word 2 at 738. They have no USER10 list branch. Both declare a meshlet base at 12 and a stride at 13 for binding 8 (USER2+50 hex). PS2965 uses word 3 as the array at 430. Twelve direct pairs in passes 26 and 27 passed Vulkan 1.3 validation. The separate specw shaders failed the derivative proof and remain excluded.

World68k checked a second change offline. Interleaved half interpolation can read the same J operand as a full interpolation pair when its actual destination is independent. PS4814 at 308..334 contains this pattern at 320. The mounted model census gained 64 planned stage sets with no prior planned row lost. All 281 shader tests and 328 integrated checks passed. The two single-layer interior families now validate in passes 20 and 21 (eight SPIR-V modules). Their record contains eleven words. The mesh reads word 2. The pixel shader uses word 3 for the array and words 6 and 9 for cubes. Word 5 is unreferenced and remains unchanged. This is separate from the sixteen-word two-layer interior layout.

### World68m–n direct stride and selected image

Both runs used normal startup, a fresh stage and plan, 327 uncovered renderer entries, 450 intro frames and 23 consumed prewarms. World68m passed 330 integrated checks and selected standard/26 via the direct program. The material owner tried to close all claims before the typed buffer could supply buffer_stride_8. This stopped phase 5 at 00305A50. The material owner now claims its own descriptors. The final push owner resolves the stride from the native slot and rejects remaining claims. A mounted fixture exercises twelve exact pairs with a test stride. World68n passed 331 checks including that fixture.

World68n returned from standard/26 to primitive restore and recorded standard_interior/20. Twelve proxy and eleven indirect model pairs recorded. Direct emission is separate from the indirect count. The first refusal moved to a later standard_2lyr_interior/4 instance. Its destination 7 exposed tag owner 10305C9400, sampled record 10305C9460, token 10042A1A40 and matching T32 index 174B. The native view was a six-face BC1 sRGB cube starting at mip 3. PS3265 loads USER11+1C at 1CA8, shifts at 1CC0 and fetches the descriptor at 1CC8 for D2 samples 1CE0 and 1CF8. The same effect and pass recorded earlier with another material. Keep the two cube slots and the D2 refusal intact while comparing producer publications. The original material refresh is already named at 0854A0C0 (partial Zword pseudo-C `9eccbfe655467852797de1e67b478de52bb76c43c6754ae4fab18259a6456238`).

The world68m ordered census checked 7,197 unambiguous stage sets. Direct translation covered 2,446, model/proxy checks covered 901, and their union covered 2,548 sets or 12,003 Scarlett keys. The first gap was request 57,495. PS1769's first remaining-mask loop at 06C8 now passes. The refusal is the second readlane at 0898 with separate lane and value registers and an internal sampler branch.

## World68o-r tagged texture placement

Normal boots o and p recorded 12 model and 12 proxy pairs, including standard/26 and standard_interior/20. The next standard_2lyr_interior/4 instance failed at word 7. The failure-only comparison in p found the same 512 x 512 six-layer BC1 sRGB backing at publication and at use. Object 100C53F198 carried template 1EC and tag 415. The reference table selected entry 1001AFAF10, token 10042A1DE0, ID 1768 and backing 1030565380. The archive declares 6994EF3F as D2. PS3265 loads +1C at 1CA8 and uses D2 at 1CE0 and 1CF8. The cube slots are 4 and 11. Keep refusing this mismatch until the source assignment is understood.

[Placement sites](world68r-names.tsv) in the original ELF give this partial reconstruction of 0854A590. The second loop indexes the handle array directly. The first uses a one-based parameter number and a separate zero-based handle index.

```c
// First loop, tagged arms only. Other arms and cleanup omitted.
if (!lookup(key, flags, instance, &object))
    object = lookup_reference_on_miss(key);
if (object) {
    index = instance->effect->layout->entries[(uint8_t)param - 1].index;
    instance->handles[index] = (uintptr_t)object | (1ULL << 63);
    acquire_tagged_texture_reference(object, 0x20);
}
```

The r trace saw 341 acquisitions for template 1EC at 0854AF60, including one with parameter 8. This does not identify the failing material. Compare the handle index, semantic and actual object at the two stores. This boot stopped earlier at standard_anisotropy/20 after 450 intro frames. The mounted pair 3331/3633 had lowered but lacked a typed scalar record. The r batch passed 331 integrated tests. The canonical database reopened with 15 verified names and comments, 56 pseudo-C bodies refreshed without fallback, eight query copies refreshed and Zword synced to revision 22.

## World68s anisotropy and the first texture store

The pre-AGC model handoff now accepts six additional pass and fingerprint pairs. MS3331/3332 with PS3633/3634 (also secmo) and MS3441/3442 with PS3690/3691 (PXM) use seven words with the array at 3. MS3422/3423 with PS3679/3680 use nine words with the array at 4 and seven flat pixel images. All read USER[2]+560h and use D1 at word 2. Layout recognition stays independent of translation. The mounted tests cover both passes of anisotropy, secmo and dirt_plus_normal. The first boot after this change did not select the plain anisotropy pair.

The s build passed 331 integrated tests and the staged checks. Boundary coverage ran before normal startup. After 450 intro frames, 22 prewarmed selections were consumed and 12 model plus 12 proxy pairs recorded. The trace joined the actual refusal to a specific assignment. Among 1,184 primary hits at index 7 for 6994EF3F, templates 09C, 02E, 078 and 1EC occurred 1,130, 51, 2 and 1 times respectively. The sole 1EC came from texture key 7A1885882AC9748A at 0854AED2, set 10851DD72D0, object 100C540748, tag 4B0. The very same set and object reached phase 2 with ID 1803. The streamed descriptor matched the published cube. The miss path was never used for this assignment. No cube face or substitute texture was bound.

The s ordered sweep still covered 2,548 of 7,197 unambiguous PS5 stage sets across all routes, representing 12,003 Scarlett handout keys. Ancillary handling changed the reported failure on 126 candidate rows without adding passing pairs. Xbox handouts say nothing about completion on either GPU.

## World68t scoped lookup and uniform sampling

[ELF sites](world68t-names.tsv) in LookupShaderParameterTextureByName and its caller were verified on reopening the canonical database. Two Hex-Rays bodies were refreshed. The query pool and Zword were synced. The newly labeled instructions added no function names to Zword.

```c
// Partial reconstruction of the scoped hit at 08549DC0..08549EC8.
// Direct returns, misses and the subsequent live table lookup are omitted.
if (node->keys[i] == key) {
    uint16_t index = read16(node, 0x26 + 2*i);
    if (index != 0 && records) {
        uint32_t packed = records[index-1].packed;
        uint8_t bank = (uint8_t)(packed >> 15);
        if (banks[bank])
            *object_out = &banks[bank][packed & 0x7fff];
    }
}
```

The same 64-bit key 7A1885882AC9748A selected the same object 100C5446C8 on seven placements in t. Six used cube semantic 17D3B5C2 at destination 4 or 6. One used 6994EF3F at destination 7 on set 1086F9D72D0. The output slot was initially zero. Investigate the incoming material parameter and its source reference before changing the lookup. The live stop this time was a different instance, 1086F9D4C90, standard_emissive_layer_dirt/20 in phase 0. No inference about the ordering of pending jobs follows from this change.

Uniform SCC arms inside a proven Wave32 whole-quad expansion can sample with full EXEC. Varying arms, narrowed masks, restores and loops retain their checks. Eight additional PS5 stage sets passed offline checks. The eight mesh and eight pixel outputs passed Vulkan 1.3 spirv-val. The ordered union rose to 2,556 sets of 7,197 and 12,025 Scarlett keys, including 909 model/proxy sets and 2,454 direct sets with overlap. PS3690 now reaches 0F5C where the runtime descriptor still needs a uniformity proof.

## World68u incoming drawable parameter

The mounted census now checks both list passes on 30 standard families. Sixteen more pairs use the shared typed handoff at USER[2]+560h. The mesh reads word 2. Fabric, fabric_pxm, pxm and pxm_secmo use six words with array slot 3. Fabric_dirt, fabric_pxm_dirt and dirt_pxm use seven with array slot 4. Emissive_layer_dirt uses eight with array slot 4. All 32 generated stage outputs passed Vulkan 1.3 spirv-val. The release batch passed 332 tests including the mounted plans. The staged checks passed and the preboot census still lists open edges.

Normal boot played 450 intro frames and recorded 12 model plus 12 proxy pairs before the phase 2 cube refusal. No live selection of emissive_layer_dirt was recorded. For the failing material the incoming tuple at 0854AA1D was already (6994EF3F, 20h). [The source path](world68u-names.tsv) selected a typed texture reference at 108692C2D80 on set 108692D72D0. The type-5 link at 0854AB65 held key 7A1885882AC9748A before the dictionary lookup. The other six traced uses had semantic 17D3B5C2. The optional name probe was rejected because another branch targets its overwrite window. Both link and lookup probes installed, and all seven assignments used the link.

```c
// Partial 0854A590 texture arm. Source and destination indices are independent.
row = incoming[ordinal];
entry = find_by_second_hash(layout, row.hash);
if (entry && (row.bits & 3) == 0 && entry->kind == 0) {
    source = texture_sources[(row.bits & 0xFC) >> 2];
    // For the observed typed reference, a type-5 link carries the key.
    key = read64(link, 8);
    // The following lookup writes to handles[entry->index].
}
```

Source element 8 and destination 7 agree with the engine instructions. The mismatch precedes view creation, tag resolution and parameter placement. Compare the original mounted drawable reference and its relocation to the live tuple, and check whether an engine override changes a reference before consumption. PS3265 uses DIM 1 for both samples under the [RDNA 2 image instruction encoding](https://docs.amd.com/api/khub/documents/Et~wpu9g~Ffl7d9q0QZ~Og/content#page=77). That encoding supplies no evidence for a specific cube face. No substitute view has been introduced.

## World68v-w dictionary input and relocation

An opt-in [serialized word check](../../howto/scarlett-pipelines.md#trace-a-serialized-material-word) reads the mounted generation just before the stock store callback at 08AE5506. Both boots traced DWD stream ID 541F. They reached the phase 2 cube refusal after 12 proxy and 12 model pairs. The checks use the same serialized offsets across generations and compare live addresses only within a generation.

- v, order 31337. The CPU region starts at 50000000, base 1085B200000, length F0000. At serialized 500EB7F8 the word was 7A1885882AC9748A and the previous word was 500EB7E5. The [first matching relocation region](world68w-names.tsv) selected 1085B2EB7F0 at 0854AB65, exactly eight bytes before the watched word. The handle set at refusal was 1085B2D72D0.
- w, order 30798. The typed texture source pointer at 500C2DB0 was already 500EB7F0. Placement saw the parameter table at 10868A493B0 and the source array at 10868A6DC88, relative to dictionary root 10868A00000. An extra source semantic 9C362B2C at index 6 has no matching primary declaration in the mounted base catalog. Source 8 maps by semantic to destination 7.
- The four named relocation instructions were verified on a fresh IDA reopen. The placement pseudo-C body, query pool and Zword working copy were refreshed.

```c
// Partial 0854A590, texture link traversal. Preserve the region order.
while (serialized != 0) {
    region = first_containing_region(serialized);
    link = region.base + (serialized - region.start);
    header = read64(link, 0);
    if ((header & 7) == 5)
        key = read64(link, 8);
    // Other kinds omitted.
    serialized = header & ~7ULL;
}
```

## World68x low-half varying and image results

The x boot found the full parameter tuple 000000206994EF3F at serialized address 500493F8 before the store callback, DWD 541F order 30526. Its immediate neighbors were 0000001CFA0446C7 and 0000002484C69350. The same row reached 0854AB65 at index 8. The source array at 1087536DC88 selected 108753C2D80 and link 108753EB7F0 for set 108753D72D0, which later failed at phase 2. Establish the remaining serialized source pointer before considering a material override.

MS1144 PC904 packs v2 before exporting PARAM8.x at 974. MS1151 does the same for v1 at 496C and 49D8. The mounted output 100808 has a low binary16 value only. PS1134 and PS1142 declare 100008 without reading it. The shared vertex and mesh writer now exports the low component without occupying the paired high location. A declared consumer must link uniquely. Actual half reads must use the low source and a proven interpolation pair. Unconsumed outputs remain occupied. The first run exposed 273 undeclared consumers with no interpolant link. Those producers can keep their output without requesting a second location.

PS1134 also reuses the ancillary VGPR as an image result. At 01F0 the sample writes v6 through v8, and at 049C a multiply reads v6. The lane proof now recognizes definite MIMG results from the register model. Partial, unknown and read-only footprints do not establish an overwrite. Widening EXEC still requires coverage for all readers.

Relative to t, x added 181 direct pairs and 354 planned model rows with no losses on the same input lists. All 181 new direct pairs passed external Vulkan 1.3 validation. Only eight came from the 514 flagged export failures. The ordered union rose to 2,737 of 7,197 unambiguous stage sets and 13,645 of 24,346 handout keys. These are translation checks. PS5627 exposed a separate array channel-mask restriction at 1124.

## World68y mounted drawable chain

Normal startup identified source element 8 in DWD 541F at order 30748. The word at 5006DCC8 was 500C2D80 before placement, bracketed by 500C2D30 and 500C2DD0. The placement callback saw the row, reference array, source and link at their expected addresses relative to root 1085D500000. Set 1085D5D72D0 failed with the published cube. These four independent probes establish the same serialized chain across v, w, x and y.

| Serialized address | Input before placement | Meaning |
| --- | --- | --- |
| 500493F8 | 000000206994EF3F | semantic 6994EF3F, source element 8 |
| 5006DCC8 | 500C2D80 | reference table element 8 |
| 500C2DB0 | 500EB7F0 | typed texture link at reference +30h |
| 500EB7F8 | 7A1885882AC9748A | kind 5 payload at link +8 |

The link, reference and parameter values are present in the mounted generation before the stock relocation callback. Changing the source index or replacing the key would contradict the observed producer. The next comparison belongs at the sampled view builder and shader consumer. Check whether the title supplies an explicit view override, a subresource range or a separate texture generation. The default kind-2 branch in CreateSampledTextureView at 01BCA490 chooses the cube family (partial Zword artifact c91bf0f6c4f54d60b20c741a86c4a957ebf0e065021af77c8b068d2e92f139e6).

PS5627 uses adjusted array samples with masks 3, 6, 4 and 3. The native vec4 result selector already packs active components in mask order. Extending reflection to nonempty masks yielded 114 newly validated direct pairs and 72 additional planned model rows with no losses. The ordered union reached 2,851 sets and 13,894 keys. Explicit LOD zero at 1700 then became visible.

## World68z and world69a stock streamed view

The non-traced z boot consumed 23 prewarmed selections. It recorded 13 model and 12 proxy pairs, including standard_emissive_layer_dirt/20 for the first time in this series. It reached the same phase 2 cube refusal. The direct sweep validated 33 additional pairs after permitting plain LOD zero on normalized, floating-point, sampled 2D arrays in pixel programs. The ordered union rose to 2,884 PS5 sets and 13,957 handout keys. Neither depth comparison nor implicit derivatives without adjustment were added.

The [stock streamed rebuild](world69a-names.tsv) ran after the native hook in 69a on the same staged image. The preboot census was repeated. Both probes installed. All 205 observed kind-2 entries requested operation 2, mip 0, count 15, request dword +0Ch zero and layer count FFFh. Of the 205 exits, 188 had descriptor word 3 high nibble B and word 4 equal to 5. For the other 17 both checked fields were zero. The failing backing 1030596380 was in the first group. Its request dropped 3 levels. The original heap pointer at inline view +18h gave words B0560FAC and 00000005, and the inline view was unchanged across the call. There was no observed face selection. Do not treat a request for all layers as a particular face. This is the streamed backing path, separate from the dictionary placement of the reference.

```c
// Partial RebuildRetailStreamedTextureView observation, Zword artifact
// 01f78c1450d1ab273c063abdd524072baef6af56533d16191b5faed9ba2c3312.
// Instrumentation reads only. Stock rebuild continues through the original body.
saved_backing = backing; // RBP - 948h
// ... original branch and descriptor updates ...
sampled_view = read64(saved_backing, 0x28);
descriptor = read64(sampled_view, 0x18);
```

The remaining comparison is the title's handling of the actual mixed-dimension sample. The pre-placement word checks and the streamed descriptor agree on the supplied resource. No normal startup run has verified GPU completion or a visible world frame.

## World69b correlated shader branches

PS5627 exports from MS5623 now lower as a pair. The pixel shader's interpolation starts at 03B4 using v7 and ends at 0444. The path taking SCC0 at 04F0 bypasses the image write at 0530. It also bypasses the v7 read at 0560 because 0544 repeats the same signed compare against zero with no intervening change to the scalar operand. The liveness check follows that implication only on the first taken edge. Other predecessors keep both successors. This does not change executed branches.

The release run passed 294 shader tests and 332 integrated tests, then staged tests and the normal preboot census with open edges. The ordered sweep reported 2,788 direct and 1,026 model/proxy stage sets, with a union of 2,890 of 7,197 unambiguous sets. These correspond to 14,000 of 24,346 unambiguous Scarlett keys. All 334 additional direct pairs since world68t were rerun through external Vulkan 1.3 spirv-val on the final build and none of the earlier direct passes regressed. The first handout gap remains 57,495, PS1769 PC 0898, a remaining-mask iteration with separate lane and value registers and branches inside the loop.

The uninstrumented normal boot played 450 intro frames, recorded 13 model and 12 proxy pairs and refused the same 512-square BC1 sRGB cube for the 2D sample at standard_2lyr_interior/4. The preboot census did not block startup. No observation here proves a completed world submission. Investigate the dimension mismatch against an independent consumer or known hardware behavior. The full source chain and the stock rebuilt descriptor are already verified, so repeating the same input probes would not settle it.

## World69c packed input selectors and cube content

All 253 ambiguous linkage failures in the 69b ordered direct sweep involved a 30h output flag and a 20h input flag. A scan of 428 distinct stage and semantic combinations with that pairing found only low selectors in the half interpolation instructions. For example, PS5628 attr6.w at 0038 and 0050 consumes input 200006 from MS5623 output 300606. The new link check requires an exact unique producer and input plus a reachable paired interpolation using low selectors exclusively. The flag alone does not establish a general interpretation. The test suite rejects a plain VINTRP, high selector, absent read or mismatched pairing. PS5628 itself next requires proof of descriptor uniformity at 0BAC.

The batch passed 295 shader tests, 22 streamed texture tests and 332 integrated tests. The ordered direct sweep added 82 passing pairs and the model sweep added 49 planned rows relative to b. Against t the final binary passed 416 additional direct pairs and lost none. A separate run of all 416 through external Vulkan 1.3 spirv-val succeeded. Across all offline routes, 2,972 of 7,197 unambiguous PS5 stage sets now cover 14,190 of 24,346 unambiguous Scarlett keys. Bindings and actual draws require separate verification.

After the staged checks and boundary census, normal startup with `SKYLINEVICE_TRACE_CUBE_UPLOAD=1` played 450 intro frames, recorded 12 model and 12 proxy pairs and refused the D2 request for the streamed cube. The opt-in diagnostic compares the exact detiled bytes before upload, without rereading guest pages. At backing 10305C3D00 and image FF3000DED0, the face equality mask was 01h on **every resident mip from 3 to 9**. No other layer was byte-identical to face zero on any of those mips. The test does not compare decoded pixels. Choosing a face arbitrarily would discard observable data. Leave this option unset on ordinary runs.

For the next comparison use an independent consumer of the same material or hardware evidence for this instruction/descriptor combination. Check semantic 6994EF3F and key 7A1885882AC9748A together. A pipeline library key alone cannot establish which layers were sampled.

## World69d material offset and relative source reads

At PS5628 PC 0364, `s_lshl_b32 s10, vcc_lo, 28` cleared the analysis bit for adjacent s11. Replay of the scalar transfer changed the low mask from FF3C to F33C. USER11 supplies the offset for the pair read at 0A64 from the material block loaded at 0084. The shifts at 0A7C and 0AA8 select the two descriptors. Exact one-word arithmetic now invalidates its own destination. Unknown, conditional and wide operations retain conservative invalidation.

PS4618 extracts SampleId at 0270. Later full writes include 0D40 and 0DA4. The relative reads starting at 0F38 can touch v5, but only within subsets of the EXEC saved at 0E80. The new proof checks the two mask saves, key, comparison, M0, removal, back edge, restore and absence of side entries. It asks for prior full coverage at the save, without treating an arbitrary loop's final iteration as representative.

PS3265 consumes the result of the D2 instruction in later arithmetic, including v7 at 3224 and v6 at 325C. A separate [Radeon 610M experiment](https://github.com/boykopovar/AnyPS5/issues/2023) found slice zero on 2D reads of a **3D** allocation. It did not measure a cube descriptor or this gradient and clamp combination. The Zword check of NormalizeTextureViewRequest (01BCABF0) agrees with existing native normalization. An automatic whole-cube view counts cubes while an explicit 2D request counts individual layers. The original request does not select an individual face.

The ordered rerun changed the first reported obstacle on 129 direct rows with no gains or losses in complete pairs. PS4618 reached a later ancillary-register reuse at 2620 and PS5628 reached the packed interpolator at 1474. Local results are under `target/world69d`. All 299 shader and 332 integrated tests passed. Seven staged checks and the census preceded the normal boot. The open 011DE090 boundary remains. Normal startup in `target/ps5-kyty-world69d.log.err` played 450 intro frames, recorded 13 model and 12 proxy pairs and stopped on the same phase 2 D2 request, before world submission.

## World69e complete loop coverage and interpolation

The final Wave32 proof shares the spill analysis of the pending mask saved at 0E84. The possible offsets for the three source-relative reads are 0, 3, 6 and 9. They cannot reach spill bank v37. For nested loops the analysis keeps every EXEC mask visited by the planner. A prior full write outside any loop must dominate the read and the union of such writes must cover every recorded mask. The last iteration alone cannot establish this. PS4618 now reaches the array comparison at 22E0.

PS5628 overwrites the P1 result in v31 after P2. The DPP16 quad move at 154C has every row and bank enabled, a distinct source and bound control. The interpolator now proves this overwrite separately from the conservative register scan. Alpha and packed channel selectors remain checked. The ordered sweep added 12 direct pairs with no losses. All 12 passed external Vulkan 1.3 spirv-val. The union now covers 2,984 of 7,197 unambiguous PS5 mesh sets and 14,247 of 24,346 unambiguous Scarlett keys. All 301 shader tests and 332 integrated tests passed. Seven staged checks and the census preceded a normal boot. The 450 intro frames and 13 model plus 12 proxy pairs recorded in `target/ps5-kyty-world69e.log.err` still ended at the phase 2 mixed view.

## World69f interior gradient views

[RDNA2 hardware measurements](https://github.com/boykopovar/AnyPS5/issues/4139) show that a D2 sample through a cube resource takes the face at BASE_ARRAY. The face coordinate is relative zero. It does not come from another address register. The independent [RDNA1 observations](https://github.com/boykopovar/AnyPS5/blob/184c5100c1/docs/dev/debt/shader.md#L120) also cover multiple mip levels. These experiments establish the base face and coordinate space for the measured sample forms. They do not measure the title's explicit gradients and minimum LOD on gfx1013. The native implementation applies the existing cube gradient transform to these operands. Exact edge filtering and LOD parity are unverified.

The two-layer interior producer leases the image in material T32 slot 7 before program selection. It chooses the variant from the view type and carries that same lease through descriptor writes. A 2D resource retains the ordinary shader. A streamed six-layer cube starting at array layer zero keeps the full cube view and its resident mip suffix. The private remap has 11 flat and 3 cube entries in that case, with cube words 4, 7 and 11. Cache identity includes the selection. No global descriptor, asset reference or shader payload changes.

| Pixel ordinal | Gradient with clamp | Gradient |
| --- | --- | --- |
| 3265, 3266 | 1CE0 | 1CF8 |
| 3271 | 1CB4 | 1CCC |
| 3339, 3340 | 270C | 2724 |
| 3345 | 26BC | 26D4 |
| 3019, 3020 | 1B18 | 1B30 |
| 3025 | 1C00 | 1C18 |

All nine mounted programs have one scalar load at USER11+1Ch feeding these two sites. The mesh and pixel fingerprints are checked together. Reflection accepts only normalized, floating point, runtime indexed D2 gradient reads at the specified byte offsets. The shader maps (s,t) into the positive X face with the signed coordinates (2s−3, 2t−3), bounded just inside the face to avoid a major-axis tie. The derivatives have zero major component. The extra clamp operand retains its original position after the gradients. This is shader-space evidence. The existing named PS5 material and texture functions retain their meanings.

The mounted comparison checks both program selections for MS2938/PS3265. Mesh SPIR-V, descriptors and push interfaces agree, pixel code differs and the model material claim succeeds. The nine mixed-view variants were separately lowered with their original pair interfaces and a 32-location budget. All 18 modules passed Vulkan 1.3 spirv-val (`target/world68i/nine.log`). These are variants of existing stage sets. They do not add nine new keys to the handout totals. World69f passed 303 shader tests, 335 integrated checks and seven staged checks before the boundary census.

World69f consumed the prewarmed ModelBaseCube selection for effect 472, technique 4. Set 108485D72D0 reached the new binding in epoch 1253, slot 2, generation 416. Recording continued through standard_pxm/20. The log counted 14 model and 12 proxy pairs after 450 intro frames. This moved the live frontier to the inverse case in standard_interior/20. No world completion was observed.

## World69g dimension independent solid textures

In f, standard_interior/20 on set 108001F25A0 supplied the same T32 index 14FD to cube slots 6 and 9 and flat slot 8. The resolved stream was a single 4×4 BC3 UNORM block with one mip. PS4814 loads the two cube IDs from USER11+18h and +24h and uses LOD zero and explicit gradients. An arbitrary nonuniform 2D texture would need a separate address contract.

At upload, the streamed texture producer can prove all 16 color and alpha values identical for a complete one-block BC1 RGBA or BC3 image. It checks every selector, including BC1 transparent black and exact BC3 palette aliases. This proof allows a second native representation with the exact original block in all six layers. The transfer uses the existing upload queue and sampled-read barrier. The original 2D image retains its own view. Only a cube request can acquire the companion from the same resident snapshot. Invalidation removes both from future lookups while outstanding command buffers retain their actual image. Nonuniform data and incomplete uploads get no companion. The 27 focused checks include block negatives, typed lookup and a device fixture that retains the cube across retirement. Its upload callback checks bytes, not GPU pixels.

World69g passed 335 integrated tests, seven staged checks and ran the boundary census. The normal boot played 450 intro frames, selected the base cube for MS2938, then sampled bindings for the solid BC3 image pair FF2FB3EAD0 and FF2FB3F0D0. The log recorded 15 model and 12 proxy pairs. The new stop is 0009B250 phase 0, standard_2lyr_ground/4 on set 1094C2F99C0, prebuilt scalar ID 1. No world submission or presentation verified.

### world69h Two layer ground materials

The mounted ground pass 4 mesh MS2718 loads the record at USER10+560h at PC 6DC and reads word 1 at 92C. PS3244 takes USER2+560h at PC 20 and uses the USER11-relative word at Ch (2DC) through the T32 descriptor at 398 to the D2 array sample at 590. The other ten pixel words address flat views. The 13 matching effects share primary texture declarations and hash order. Pass 21 uses 540h and adds sampler 65. Ground passes 4 and 5 add sampler 64. The exact registry gains 22 pairs. Mounted tests check 38 effect/pass combinations over 28 distinct pairs including already supported programs. Fabric PXM pass 4 still fails lowering.

335 integrated tests and seven staged checks passed. After the boundary census, normal startup played 450 intro frames and recorded the ground pair, bringing the totals to 16 model and 12 proxy pairs. Phase 0 of 0009B250 next refused terrain_lod_2lyr_grass_wetness/2, set 108A8511830, prebuilt scalar 1. No completed world image verified.

### world69j Eight word grass records

The two mounted terrain grass effects use the same ripple semantics and different T32 prefixes. MS6295–6297 have 11 user words with no material access. PS6057 reads the record at USER2+540h and PS6058 at +560h. The eight USER11-relative words include paired loads at offsets 0 and 8 and independent loads at 10h, 14h, 18h and 1Ch. The last loads are at F5C and 10C8. All eight views are flat D2. Preserve extra bytes and append the current ripple texture indices after the actual prefix, retaining the native views. Slots come from the linked pass and are validated against the two live ripple IDs at capture.

World69i correctly failed the mounted census before boot. An extra literal slot check confused per-pass test IDs with the live semantic IDs. World69j kept the live check, passed 336 integrated tests and seven staged checks and ran the boundary census. The normal boot recorded MS6296 with 32 bytes at epoch 1308 after 450 intro frames. It recorded 17 model and 12 proxy pairs and stopped on standard_ground/26 in 00301320 phase 3, set 1091FBBE8E0. The batch also registered and tested 32 list pairs across 16 more standard effects for passes 20 and 21. Their primary declarations and USER11-relative texture uses match the six-word standard or seven-word dirt and anisotropy layouts. These additional pairs have offline coverage only.

### world69l Direct ground and material families

The partial Zword body of RunRetailPassDrawIndirectAndDispatch_301320 uses RendererLegacyStorageBaseInput. ELF 00301545 loads RCX from R14+C68h as required by the material installer. Ground MS2844 reads USER10+560h at 6D8 and word 2 at 738. PS3129 is shared with the list pass. The 54 additional direct pairs have the same pixel fingerprints as their mounted pass 20 or 21 siblings. Direct selection keeps the original scalar, private record at offset zero, meshlet base at word 12 and binding-specific stride at 13. The mounted check now covers 66 distinct direct pairs, including linked half exports. It caught an incorrect expectation in k before boot. MS3426 uses binding 8 and MS3427 uses 7.

World69l passed 336 integrated tests and seven staged checks, followed by the staged boundary census and a normal boot. After the 450-frame intro, standard_ground/26 recorded with MS2844 and 32 bytes at epoch 1255. This run recorded 14 model and 12 proxy pairs. Scheduling varies between runs. MainView reached row 10 active water at 06511C69, mode 1, flags 1, native callback, full false, 13 changes. No completed world image verified.

### world69m Active water publications

World69l established the branch at 06511C69. The active path publishes the optional scene texture through root+28h, child+1F8h and wrapper+8, then the required target wrapper 0BF69CC0. 0092A310 maps each texture's +28h sampled record into both available binding domains. Missing optional wrappers preserve the previous binding. Null textures in present wrappers clear it. The alternate scene row selects 16 bytes for frame offset 170h. Phase bit 5 propagates to three selected mask words or all fifteen. The context owners receive their frame dirty marks.

0BF69B40 is the view count, confirmed by 06513C49..63 comparing the incremented index before returning to the 70h record loop at 065132E5. Nonzero enters setup at 06512B24. The zero path declares the target child, three separate default accesses and an optional child in order with 83h. At 06512094 the row wrapper can encounter 02349700 via ELF relocation 09ED2B90. This callback requires 02349940 and 02349720 before the wrapper can publish the row. These publishers, the scene callback at 0651215A, attachment setup and view draws are still open. Keep range 65 after the completed operation.

[18 canonical entries](world69m-names.tsv) verified by fresh reopen. Pin f248f7712f80c5e489d95d05dd4a692e840a4208055d7b278ffe6c93869b8fb0 matches all eight query slots. Hex-Rays regenerated 52 bodies without fallback. Zword revision 23 verified 16,054 names. Zword bodies for 06511AC0, 0092A310 and 02349700 are partial. 342 integrated and seven staged checks passed before the census and normal boot. After 450 intro frames the run recorded 18 model and 12 proxy pairs and stopped earlier in the scheduling order at standard_doublesided/20. The new water path still needs live verification.

### world69n Fragment facing and double sided draws

PS4223 enables 1B02h in both PS input masks. Two perspective words plus X, Y and W put FrontFacing in v5. SPI_BARYC_CNTL (1B8h) bit 24 is set. PC 58C compares v5 with zero. The native entry loads Vulkan FrontFacing as a Boolean and selects a zero back value and all bits for front. Nonzero front suffices here. Exact all-ones is inferred from AnyPS5 InstructionTranslator.cpp and its shader debt note. A clear bit uses signed unit floats. A missing register is rejected. Winding and pixels still need on-device verification.

Six mounted effects share two texture layouts. MS4006 loads USER10+560h at 694 and word 2 at 738. PS4223 uses word 3 for the array and flat views for the other four fragment inputs. Dirt variants move the array to word 4. Added 12 exact pairs and checked all 74 direct material pairs, including three separate reflected stride fields for secondary motion meshes. The 304 shader tests and 342 integrated checks passed. The ordered Scarlett comparison gained 55 direct pairs, all checked by external Vulkan 1.3 spirv-val. Any offline route now covers 3,039 of 7,197 unambiguous PS5 sets and 14,423 of 24,346 corresponding Scarlett keys. These are offline checks only.

Seven staged checks and the census preceded normal boot. After 450 intro frames, MS4006 recorded at epoch 1320, slot 0, generation 441. Active water published the inputs and frame vector and issued one declaration on the zero-count branch. The row 22 callback was 902349700 as predicted. It needs 02349940 and 02349720 in order. The first body also calls the latter internally. Do not elide the second invocation. World submission and presentation remain unverified.

### world69o and world69p Row 22 CPU constants and instance leases

0234996D consumes 0E63A7E0[lane + selector] only when equal to one. 00934900 then takes the graphics semantic at 0E63A808. A nonzero ID binds a deferred class-three array owner in table A. Each resolve acquires a fresh lease from the existing geometry generation. Table B shares the slot namespace but cannot reinterpret this as a sampled texture. No native handle or rotation lease is held indefinitely in the worker's persistent table.

The three CPU publishers at 0234997A, 0234997F and 02349988 now run on the title thread. The staged 0164BE20, 01649DC0 and 00923DD0 bodies differ from the original only at 27, 44 and 31 FS loads respectively. The staged jumps load this worker's guest TLS. The arithmetic takes scale 1.0 and a zero XMM0 vector. Context dirty stores are conditional and the native job marks its tables too. The 02349720 translation preserves the fourteen texture or record publications, worker-bank selection, aliases and the two different tests of water flags. Only fixtures have exercised it. Both calls must stay ordered around the remaining work of 02349940.

45 bind-table and 346 integrated tests passed. Seven staged checks and the census preceded world69o. At 450 intro frames, 19 model and 12 proxy pairs recorded before an independent producer at 003133A2 selected CS2312, bin 0, first 0, seven groups. A fresh census and the same staged image in world69p reached 023499A5 after the three CPU publishers. The flag was consumed with ID zero, so no live instance lease was needed. Owner +Ch keys were 1Dh against 13h, 14h and 1Dh. This selects 0164DB80 at 023499F8 after the per-context wrapper. The wrapper and shared publications remain open.

[Canonical update](world69o-names.tsv) verified 19 comments and 17 renames by reopening IDA. Two meaningful names were retained. Trial and final result rows matched despite different database hashes. Eight query copies match 979720d407338cc9bcb974cc4a4c08ed8026fe39811176c4d8d939f34ed6ee85. Hex-Rays produced 40 named bodies. MainView 0369E590 remains header-only with a separate partial manual excerpt. Zword revision 24 verified 16,058 names.

### world69r Typed tessellation pipelines

The 02994070..02994207 constructor and mounted class 1 table C records fix the UINT view paths for CS673, CS674 and all 46 distinct material setup programs across 73 techniques. See [the canonical batch](world69q-names.tsv). The world69q mounted test caught CS116 still selecting float because of a range exclusion. The corrected route matches ordinal and hash and checks each alias against its own linked side table. All 346 integrated tests passed on world69r, including SPIR-V structure and writable descriptor types. Staged checks and census ran before normal startup. The existing 011DE090 coverage gap remains.

After 450 Bink frames and 19 model / 12 proxy pass pairs recorded, 003133A2 selected CS2312 again for seven groups at bin zero. The CS674 flush pipeline built on the live Vulkan device. The generic material plan rejects four unclaimed descriptors together. Binding 2 needs the USER8 inline span, 7 and 16 need the USER0 dynamic 2D array and count, and 15 needs the USER0 fixed sampler at 400h. Provide these from the mesh/material owners and verify scalar inputs before dispatch. No material dispatch, flush dispatch or world submission was claimed. The independent row 22 water path remains open.

IDA was saved and reopened, with 15 names and 17 comments verified, four named pseudo-C bodies regenerated and eight query slots refreshed.

### world69s Shared RDP water bindings

Row 22 now follows the owner comparison at 023499A5. A match runs the 0164DB80 handoff in title order. Its 16 direct class 0 views mirror to the companion, including the 01651AD0 three-view publication and both temporal slots. The signed C4/C8 constants update one lane or five rows, with dirty bit 8 across three phases. The graphics wrapper uses the current job's native tables for A0 and D8. 016523F0 selects four default views or four scene views plus one rotating record. The history readiness byte and previous bank use different parity calculations. See [the verified IDA batch](world69s-names.tsv). Six names and eight comments verified, 27 pseudo-C bodies refreshed, eight pool copies refreshed and Zword synchronized.

352 integrated tests passed including six focused RDP tests. Staged checks and boundary census ran, with 011DE090 still open. After 450 Bink frames and 18 model and 12 proxy pass pairs recorded, CS2312 reached the material refusal before row 22. The new water handoff has fixture coverage only. No submitted world frame.

### world69v Four layer capture material

[The IDA batch](world69u-names.tsv) covers the capture material list, geometry row callback and frame views. Eight names and ten comments were verified after reopening. 54 pseudo-C bodies were refreshed, eight pool copies refreshed, and Zword synchronized. 360 integrated tests and staged checks passed. Both boots ran after fresh census, with 011DE090 still open.

All 16 mounted occurrences in the four-layer displacement family select one non-arrayed float 2D view at material word 3 and fixed sampler 64. CS2312,2320,2322,2330 load 7B09BD38 at USER2+560h, CS2313,2321,2323,2331 at +540h, CS2319,2329 at +3A0h. The mounted check validates the inline pointer, prebuilt buffer, dynamic array and count and fixed sampler claims independently of live values.

World69u recorded 17 model and 12 proxy pass pairs after 450 Bink frames and failed in water at address 2Ah. World69v recorded 19 and 12 pairs and built both CS674 and CS2312 pipelines on the live device. It resolved the vertex root and sampler but read scalar index 2. At 001537C5 the compute program adds the scalar base before addressing the USER range. A read-only sample in the second boot also showed that BF1A5E8 held the primary view token from native scene 15. Reading that token as a guest wrapper gave 2 at +8. The next guest dereference at +28 would read address 2Ah. C042D08 also held a native primary, from scene 13, with zero at +8.

### world69z Tessellation material preparation

Normal boots world69y and world69z used the same staged image with separate boundary censuses. The nonzero BF69B40 path in y stopped at 06512B24. In z the opaque job reached 003133A2 after bin initialization. CS2312 (standard_uber_4lyr_dpm_dfm_dm_hbb selector 10 pass 10, hash 2da1be57c99cf847) selected seven groups at bin zero. Both material and CS674 pipelines built. The native plan resolved 15 of 17 descriptors including the rebased material, sampler and vertex inputs. A184 D00E950B and B199 BC851C9B were null. Neither material dispatch nor flush was issued. The new water scene views still need a live revisit.

### world70a Geometry callbacks and reservation cursor

Normal startup completed the 450 movie frames. With shared RDP active, row 22 reached 02349A7F after publishing the scene views, serving the geometry request and running 009289C0. This verifies the previous 00927560 native view fix on this path. The row still needs rotating scene publications and downstream work. The separate world70b run with a fresh census faulted on the indexed UI path at ELF 08CF8019 reading null HAL+9BA0 context at offset 124C8. Neither reached the compute material on this schedule.

003130B4 saves the reservation cursor before R14D becomes a meshlet index. The native rejoin restores that cursor just as 003133B2 does before both loop increments. The new material path resolves the mounted structured input and phase-selected texture, checks all bindings, records compute and publishes the prebuilt epochs. The sixteenth bin still requires a separate flush. Canonical world70a verified 10 names and comments, 69 pseudo-C functions and all eight pool copies. Zword revision 28.

### world70f Streamed compute reads and top down views

The c and d normal boots reached 02349DB4 then 02349DCC. The water owner now replays scene parity, rotating texture publications and frame-array declarations. 00929050 passes the selected 48-bit range or whole registered resource to the frame graph and reloads the view after declaration.

The e boot instead reached CS2312. All 17 material descriptors and push values passed. Recording stopped during compute image preparation on a partial upload. Streamed uploads already publish the resident mip suffix in shader-read layout for ALL_COMMANDS sampled reads. Compute now checks the original views before region subdivision and retains each lease. Storage, GENERAL, missing layers and arbitrary partial ranges remain errors. No absent mip is cleared or transitioned. Both material outputs now supply their UINT strides from the backing allocation. The CS674 owner consumes the aligned cursor, two UINT outputs and the indirect backing at bin 15. Live dispatch remains to be verified.

Normal boot f completed the 450 movie frames, bound comparison D32_SFLOAT and filtered R32_SFLOAT on the default path, and advanced to 02349DD8 after 00939FE0. The installed 0093C1CC thunk takes the original depth choice and rejoins the default or live CPU constant branch. Unrelated calls replay the original test. The next row operation is 00932BB0. The distinct UI fault in b remains open. Its source selection 08CF7FA0 and indexed call 08D063CC were unchanged in the staged image. World70d IDA verified seven renames and eight comments, regenerated 20 functions, refreshed the pool and synced Zword revision 29.

### world70h Deferred tessellation and water inputs

Both normal boots passed the staged checks and ran the boundary census with the stock allowlist still open. Both decoded 450 movie frames and recorded 19 model and 12 proxy effect/pass pairs. CS2312 consumed 17 descriptor bindings and recorded seven groups with streamed mip suffixes. No world frame has verified submission, completion or presentation.

In world70g job 71 stopped at 000AF2A0 with pending tessellation bins. MainView cleanup obscured the primary error. S1 now drains remaining reservations before deferred S2. The partial path at 000AF8B3..000B18B6 uses CS674 pass 1 with an aligned base, count OR 0x100000 and the live cursor. The first bin in world70h recorded two entries in one group. Deferred phase 0 then failed at 0009B250 on prebuilt scalar id 1 for standard_uber_4lyr_spx_dm_hbb pass 2. Cleanup now preserves that primary error.

The debit at 011F6728 balances the flag 8 credit at 0009BDC4 through native context +12118. Only actual pressure needs 011F7180 rollover. That branch restores the debit and refuses pending native ownership. Live release remains unverified. Water scene constants, cascades, second RDP publication and row 180 mode 2 bindings are installed. Recheck 01652EC0 at 02349ECD and the alternate matrix path at 06512B24.

Canonical batch world70h refreshed 11 names, 12 comments and 28 pseudo-C exports including the existing header-only 0009B250 fallback. Zword synced at revision 30.

### world70j Four layer terrain materials

The world70h deferred list selected standard_uber_4lyr_spx_dm_hbb pass 2. Carry the original scalar selector and the private material offset through the linked mesh and pixel stages. MS5109/5110 end USER at 11 and require a separate meshlet base. PS5197/5198/5199 use 12 USER words followed by the two structured strides. The mounted check initially exposed two unserved claims. The owner now proves both remapped bindings and snapshots all three current sections before recording.

* At 0091E8E0 section 1 is A1028 (372 bytes), section 0 is A1328 (128 bytes per row), section 2 is A1329 (64 four-byte entries). The world70h worker held 42 rows. PS USER4 offsets 10h, 70h and 40h select those sections. F161 at 90h carries the 28-byte record copied by 0149EDAE..0149EE15. See [verified names and evidence](world70i-names.tsv). Refreshed canonical PS5 IDA, exports, nine pseudo-C bodies, query pool and Zword revision 31.
* Build private flat and array banks from the 17 material words, the page references and the three BC views. Word 6 uses a layered view. Reacquire the live row 181 leases and bind separate R16_UINT indirection and R32_UINT feedback banks. Validate access, features, ranges and limits. Include the descriptor signature in the Vulkan mesh pipeline cache key so changing bank lengths can coexist.
* The shader transformer now handles the verified Wave32 and Wave64 descriptor loops, lane widths, gradient placement and typed feedback operations. Mounted checks exercise all four exact pairs on passes 2, 5, 6 and 7. Other pairs, including PS5174, PS5200 and PS5202, still need their own descriptor proofs.
* 314 shader tests, the independent Vulkan feature test, 430 host checks and staged gates passed. The mounted inventory improved by 20 model rows across 16 distinct pairs with no losses. 1,342 of 5,424 model sets and 190 of 736 proxy sets passed at least one offline check. The preboot census still flags 011DE090.

Normal startup ran 450 movie frames, served 421 effects and recorded 17 model and 12 proxy pairs. T0 selected row 22 with active key 1D, shared RDP and instance semantic zero. It completed the scene inputs, second RDP and buffer publications and stopped at 02349ECD before 01652EC0(0). This run did not establish a live four-layer draw, phase release or visible 3D.

### world70k Row 22 scene and history publications

Normal startup completed 450 movie frames, served 400 effects and recorded 17 model and 12 proxy pairs. T0 passed 01652EC0 and the first 02349720 publication. The 0093F9B0 frame writer then failed on a missing +8 wrapper. Job 62 had already acquired the 1C target of child 1017590190. At 03868434 the native owner publishes all three images without guest wrappers. Use its sampled views at 0093FBD8 rather than interpreting empty guest fields as textures.

01652F0C and 0164F222 share the same 105 RIP references. Reuse the graphics wrapper and apply the extended choices after it. The optional async companion remains open at 016545AD. Keep the second 02349720 after the inner callback. Static downstream coverage includes the two rotation modes in 00925FE0, the existing 0616FA20 owner, 025E9DE0(false), and 062D9EB0 through vtable A34E100+80. These publications still need live confirmation.

440 host checks and staged gates passed. Preboot census still lists 011DE090. [Canonical batch](world70k-names.tsv) verified eight renames and ten comments. Refreshed 68 pseudo-C entries, including a header-only fallback at 0131FD30. Refreshed the eight query slots and Zword revision 32.

### world70m Sampled lighting and temporal inputs

Two normal startups used the world70l build after 449 passing host checks, including the Vulkan retirement test, and the staged gates. Both preboot censuses retained the 011DE090 gap. Both reached 450 movie frames. L recorded 17 model and 12 proxy pairs and selected BF69B40=1 at 06512B24. M recorded 14 and 12, selected the shared row, passed the 0093F9B0 publication, water history, grid and temporal inputs, and reached the native frame-record shell at 00927180. These are recording counts.

The 03868434 owner supplies one generation of three sampled lighting views. Weak table references stop resolving at retirement while recorded work retains existing leases. The CPU writer 02557720 receives the active view and TLS lane. All 57 patched nine-byte windows through 02559D46 are guest TLS loads. The temporal banks retain separate read flags, raw pairs, and history choices. Ripple publications and the raw pair at 0234A04A remain unverified.

The new blocker is the rotating 104-by-136-byte frame-record buffer, whose owner leaves its guest slot empty. Job 62 recorded order for populated slot 2 on shell 10186B3D00. Recompute the reader selection using its own serial. [Canonical batch](world70l-names.tsv) verified 14 names and 16 comments, with 45 pseudo-C entries regenerated and no fallbacks.

### world70n Water row completion and frame record tickets

Normal startup completed the row 22 callback and reached 0651215D. Frame epoch 1265, slot 2, generation 420 recorded job 62 ordering for the populated frame record at shell 10186CBAC0. The water prefix selected mode 1, flags 1, thirteen changes and one active declaration. Its optional scene callback was absent. The native geometry generation was 1 with a zero legacy prefix, banks 2F00000h and 6400000h, and semantic IDs 258h and 20h. The run recorded 16 model and 12 proxy pairs and 450 movie frames.

At 00927180 use the same serial and ticket rotation as 0021EC00. Table references capture a non-owning generation identity. Consumption leases the selected 104-by-136-byte buffer, leaving the CPU writer exclusive access until the first actual use. The geometry entries at 0234A04A identify a shared address space. Existing material and geometry owners select individual spans before generic descriptor resolution. An unclaimed whole-bank read or write remains unsupported and cannot become a null resource. 0093F120 receives 5B, then both domains receive the four shared scene views and TXD lookup 4B60199A before the second billboard publication.

452 host checks, three focused frame and binding tests and staged gates passed. The preboot census still lists 011DE090. The [verified row sites](world70l-names.tsv) are in Zword revision 33. Row completion confirms the publications only. No submitted water draw or visible world result was established.

### world70o Water view dispatch and producer dependency

The T0 path now publishes both sets of water constants. Normal startup reached the asynchronous wait at 065125D1 in epoch 1285. The scene receiver was 90BF63EE0 with zero queued tiles, slot 50 resolved to 9062D79C0 and the next color wrapper was 101CC13960. The wait is live. No claim is made for the downstream camera or scene draws.

The missing signal is upstream. The same run logged unowned job type 82 at 0315CB70, a tail jump to 0315CB80. Its water block consumes BF68960, builds four to seven records and releases the epoch through BF68968 at 031637DF. The consumer sees ticket 101C260B80. A CPU ticket write would leave the GPU inputs unproduced. See [the verified names](world70o-names.tsv).

### world70p Water compute and epoch dependency

The activated wait visitor at 065125D1 now runs both declaration lists through the native 00220730 owner. The low kind is preserved. Source tuple (1,1) becomes A1, destination (5,0) becomes 85 and reread (1,0) becomes 81. At epoch 1234 it emitted 15 registered visits. Several backing lookups were unresolved. There was no GPU signal and the wait still refused the operation.

Type 82 selects range 52 at 03161F49. Its water block at 0316208C depends on BF5F4E3, BF5F4DC and BF5F4DE. When asynchronous, the graphics to compute dependency uses BF68960. The reverse dependency uses BF68968. The decoded records observed at the consumer were three 256-square dual-source items, one 256-square single-source, two 512-square and one 1024-square. Ten sampled inputs include six R16_SFLOAT textures and an unresolved final source. All seven outputs require another registry beyond texfamily. Inspect the 00660031 lifetime from 0386EFE2 and 0386F00E through 062E0E00 and the three later 03DEB3A0 calls with their 01BC9780 storage views. The type 82 entry is still unowned. The consumer inventory does not substitute for the producer.

The local waterTex effect has wetupdate passes 21/22. Both lower with 8 by 8 groups and build Vulkan pipelines on the test device. A separate rerun verified the mounted slot link for both shaders using semantic hashes from 02996AE0. The Vulkan test uses the same FP32 denormal capability query as the live renderer. This verifies pipeline creation only. The downstream mip chain uses the init member's im technique FastMipMaps. Run r63_effect_techniques --init im for that catalog and omit --init for waterTex. [Type 82 names](world70p-names.tsv) were applied, reopened and exported.

### world70r Water image generations and fast mips

World70q stopped in validation. CS17, 21, 25 and 29 require GroupNonUniformShuffle (capability 65). The pipeline checks SHUFFLE against the physical device alongside the existing stage and subgroup-size checks. The device fixture also sets process-wide float controls, interfering with the MS2938 offline fingerprint. Both checks now run in separate processes. World70r passed the original fingerprint and built both wetupdate and all 16 FastMipMaps pipelines on Vulkan. [Canonical labels](world70q-names.tsv) cover the effect semantics, image banks and mip loop. The eight refreshed pseudo-C bodies needed no fallback. Zword revision 36 follows the verified IDA export.

Normal startup reached epoch 1275. All seven result images were in row 252 generation 1 for passes 49 through 102. The seventh source was also placed, with lifetime 4 through 104. The general resource access owner does not recognize these keys. A full-range storage view spans 8, 9 or 10 levels. The shader needs one level at a time. The wetupdate producer supplies the whole-chain alias, and the engine wrapper supplies individual storage records at +48 and sampled records at +38.

The three four-channel SNORM images select mip variations 15 and 14 each. The two-channel SNORM images select 7/6, 7/6, 7/7 and 7/5/6. Item five has a 512-square dispatch input and 256-square output. Preserve those dimensions independently. The offline CS2900 Vulkan 1.3 validation passed and its output write checks both coordinates against OpImageQuerySize. This does not establish source readiness or live execution.

### world70s Live water prewarm and model binding order

Normal startup built 18/18 water pipelines during the row 181 waterTex declaration. The effect generation owns the bank. Retiring the declaration or device detaches the cache and any recording may retain individual pipeline leases. A failure to prepare a variant remains local to that entry. This measures live Vulkan creation only. Type 82 still needs producer work before T0 can consume its signal.

This boot selected the four-layer model on the other recording path first. 0009B250 phase 2 reached standard_uber_4lyr_spx_dm_hbb pass 2. The terrain owner changed the two integer banks from owner claims to explicit image writes before the shared slot resolver ran. The automatic binder correctly refused a partially configured material. The mounted census had gone from claim to push and missed this ordering. Include the automatic view phase for sibling layouts and install the two explicit sources only when their material owner has the views.

### world70t Explicit terrain writes and mip plans

The mounted census now checks automatic binding before explicit terrain writes. Keep the two integer banks owner-resolved until their validated explicit writes. Normal startup passed that step, then PS5197 pass 2 failed on terrain constants +140h flat T32 47D4h. No completed terrain draw. Water prewarmed 18/18. The [mip binding batch](world70s-names.tsv) verified ten names and comments, three pseudo-C exports without fallback and Zword revision 37.

Scarlett live.tsv joined to ps5-pipelines.tsv gives one-based handout positions 76..91 and 95 for FastMipMaps, 52946 for wetupdate variation 5 CS2900 (no direct CS2901 match), 63379 for four-layer pass 2 MS5109 PS5197, 63380 for skinned pass 3 MS5180, 66518 for pass 6 PS5198, 66519 for pass 4 and 73056 for pass 5 PS5199. These rank candidates only. The mounted PS5 contracts govern dispatch.

### world70v Terrain item texture ownership

The world70u repeat failed at +140h again, now index 3A8Ah. 032E6690 uses 06444DE0 to update backing references for the texture tables, constants and row textures. The item owns 210h-byte buckets with 16 control bytes and 16 entries of 20h bytes. The cached backing at entry+10h supplies the sampled record at +28h and the token at record+18h. 0149E860..E878 copies item+8D0 into the 174h-byte constants published at +D08. These ELF regions match the staged PE. Section 1 of 0091E8E0 now preserves the item with its structured binding. Ordinary rebinding drops that identity. The draw joins streamed IDs to the selected item, checks the exact token and acquires the native view. The ordinary heap still supplies default cells. [Canonical batch](world70u-names.tsv) verified nine names and comments, seven pseudo-C exports, eight pool slots and Zword revision 38.

Normal startup passed the six flat constant slots including +140h and found 71 item texture IDs. The next request was +164h TYPE_2D_ARRAY 133Dh, sourced by the separate named texture registry. No four-layer draw completed. Water prewarmed 18 pipelines with descriptor order retained from each lowering.

### world70w Named array and water source leases

032E6DA3 loads key 682239AA6044D0FA. Case 13 probes 0E3BD3E8 from hash 51453498, using 16-byte entries and comparing the full key. The matched backing supplies item+A34 via the sampled view token. The native join checks the actual +164h ID and dimension. [Canonical batch](world70w-names.tsv) verified six names and comments, one refreshed pseudo-C function, eight pool slots and Zword sync at revision 38.

Normal startup recorded the CS2312 meshlet material and resolved the complete four-layer material in epoch 1056. Draw assembly found A146 at field 110 and missed A2 and A227 at fields 56 and 166. PS5197 PC5C08 and 5C80 select USER2+1C0 and +530, with the current ripple count at 5C70 and row texture at 5D1C. PS5198/5199 select the same fields at 5BD4/5BF4. The grass owner already selected those slots on this run. Water now acquires typed source receipts and mip leases together on the wait diagnostic path. This boot stopped before verifying that selection.

### world70y Shared ripple inputs and water dependency check

The mounted catalog joins PS5197/5198/5199 in passes 2, 5, 6 and 7 to 06AD2A7A and D108AEFF at A2 and A227. The current record loop reads the texture at +8Ch. The producer and texture store in 081FC104..1B6 and 081FC5CD..6D7 match the ELF. The 00938B10..8D80 differences are six FS reads redirected through TLS thunks. Grass and four-layer now append the current ripple texture indices to their own flat banks and keep the original engine data intact. Zero active records retain one real inactive row for the descriptor with count zero.

Both world70x and world70y reached the water wait first. The shared ripple owner selected two rows, 1360 bytes of constants and 288 bytes of records. Four-layer recording remains unconfirmed. Both boots prewarmed 18 pipelines. The registered T0 consumer saw 15 successful declarations but type 82 at 0315CB70 was unowned. The six first records have nine sampled views with no tracked initial content receipt. The seventh uses a placed R16_SFLOAT input and still needs its writer. All seven wet output and mip view checks passed. The seventh chain selected variants 7, 5, 6. No water dispatch or signal was issued.

### world70za Terrain draw and ocean simulation selection

Normal startup recorded standard_uber_4lyr_spx_dm_hbb pass 2 MS5109 in epoch 1102 with 20 meshlets and one CS656 group. The run reached 24 model and 12 proxy pairs and stopped on standard_uber_4lyr_dpm_dfm_dm_hbb pass 9, prebuilt id 1 at index 2. The mounted sibling pass 11 also selects MS5142 and PS5116. The prior pass 0 MS5136 proof does not cover this pair. No GPU completion or visible gameplay claimed.

Type 17 serial 17190 selected the async branch. Type 66 serial 17200 read the same BF68958 ticket. All three 0249CCB0 requests selected WaterSimMgrFx variation 9 CS1446, 1024 groups with sampled keyframes 0 and 1. Each primary backing matches its wet input. The BF68DE0 outputs (101C249100/9180/9200) differ from the DC8B150 series (101C24B800/BB80/BF00). A later writer or copy must supply the latter. Neither an initial upload nor aliasing is established. The shared queue runs through 013541B0 from type 17 in inline mode or type 66 after the wait in async mode. This snapshot preceded dispatch and did not execute either unowned job.

The initial world70z fixture caught shared declarations outside CS1446. The corrected linker identifies declarations by the full live shader path and checks each descriptor and semantic. The mounted device fixture and live effect cache built all 26 pipelines, including CS1446/1447 and OceanWaveSim CS725..730. The clear-extra branch needs the preceding 061545E0 ocean work. 00226870 keeps rows, columns and final output in order. The mounted descriptor order reverses both pairs in CS727. [Simulation](world70z-names.tsv) and [ocean](world70za-names.tsv) batches verified 25 names and comments, 25 pseudo-C refreshes without fallback, eight pool slots and Zword revision 40.

### world70zb Complete shader archive accounting

The [archive audit](../../howto/shader-coverage.md) reconciled 18,272 sgaProg wrappers, 52,747 pass-stage references and 29,912 passes in 934 effect records. Main has 17,331 stages and 28,659 passes. Final-init adds 941 and 1,253. All stages have references. Main retains 62 retail skips, 55 unsupported stages and 465 unlowered passes. The two catalogs have distinct ordinal spaces.

Independent raw VGT checks found 5,989 ready fast-launch mesh stages used by 20,749 main passes. The model scan previously covered 12,239 graphics rows and proxy 1,411. Both now attempt all 20,749. Model plans passed for 4,043 and proxy checks for 513. Of 9,719 distinct stage sets, 1,532 passed at least one route for at least one pass. Across the 24,805 distinct Scarlett mesh keys, 4,857 overlap a passing set, 19,489 overlap blocked sets and 459 remain ambiguous. Zero unambiguous mapped keys lack a census result. These are offline checks only.

MS5142/PS5116 appears at handout 63,144. All 15 deferred_drawtessellatedmeshlets primary programs lower generically, five fragment probes pass and neither list route passes for any of the 15. Preserve the actual tessellated path from CS2312 pass 10. PS5116 saves EXEC_LO into v37 lane 5 at EC before WQM at F4. The Wave32 proof now handles that spill. Its next refusal is 5754, an implicit gradient using v5 written at 5748 inside the predicated arm. These offsets are shader-relative. No new ELF address or canonical label was identified.

World70zb passed 489 focused tests, the isolated Vulkan water fixture, staging and eight staged checks. Boundary census still reports 011DE090 pending. Normal boot played 450 movie frames, recorded 15 model and 12 proxy pairs and stopped at T0 water wait 065125D1 with 15 declarations and unresolved GPU writers. This ordering leaves the world70za terrain failure open. No completed 3D presentation. See target/world70zb/archive and target/ps5-kyty-world70zb.log.err.

### world70zc Masked ocean outputs and terrain gradients

The type 17 driver at 0249AAD9 uses the opposite BF5F4F4 parity. The selected owner+38 leads to scene base. The driver writes scene+441688 at 0249E0EC and tests bit 3 at 0249E627. After the optional grids 3..5, 0249E72A..783 selects bits of scene+441310 through the inclusive index at +44130C. Its grid address is scene+440F10 plus index times 90h. The null primary at 0249E768 selects OceanWaveSim variation 4 after the transforms, with UAV B177586 from grid+78 and B17758A from grid+88. The caller clears grid+C on return. The read-only snapshot does not clear it or signal any ticket. See [canonical entries](world70zc-names.tsv).

At job entry the live scene was 90D84A1C0, flags F, last 2, mask 3F. All three CS729 grid+88 outputs resolve to the same image generations as the wet extra inputs, 1418/1421/1427. The earlier mismatch compared these to the separate CS1446 interpolation extra at BF68DE0. Its sampled counterpart at BF68DC8 lacks a native sampled record. The CS729 and CS1446 resources must remain distinct. The masked path still needs producer-time confirmation and proper leases for keyed transform intermediates. Job entry does not prove which flags the driver publishes.

PS5116 at 5744 branches between two implicit samples that overwrite v5/v6. PS5101 at 53B4 has a wait in each arm. Both samples now use explicit gradients from before the branch when the exact diamond and peer proof hold. The memory check accepts an indexed sample with proved arm gradients because the emitted instruction uses Grad. The mounted format probe passed all nine four-layer variations including PS5138. Integer image overrides are offline probes pending live descriptor ownership.

The first canonical batch verified six names and seven comments on reopen, with an alias at 0249E768. Five pseudo-C bodies refreshed. Staging and 492 focused tests plus the water fixture passed. The staged boundary census retained 011DE090 pending. Normal startup reached 450 movie frames, 19 model and 12 proxy pass pairs recorded and the T0 water wait at 065125D1. No completed world frame.

### world70zd Mesh shared memory and ocean texture identity

The retail GS RSRC2 field at bits 19..26 is in 128-dword units. See the pinned Kyty PS5 pm4.h and shader.cpp mesh declaration. MS5142 uses E10018h (28 units), writes the meshlet ID at LDS byte 3600h and reads it after a barrier. The old 16-dword shared array passed spirv-val but could not represent that address. All mesh routes now size the shader array from RSRC2 and include the separate GS_ALLOC_REQ count dword in the device budget. Among 5,989 main fast-launch mesh stages, 5,943 declare one unit and 46 declare more.

For the six distinct mesh programs in the nine tested terrain passes, generated SPIR-V now declares 3,584 LDS dwords plus 128 and 4 for exchange and one for the output counts. Each total of 3,717 was checked against the generated Workgroup variables. MS5122/5123, MS5142/5143 and MS5160/5161 plus their six typed pixels passed spirv-val for Vulkan 1.3. The mounted test verifies hashes and typed image PCs before lowering. MS5142 reads table offset 1A0h and payload 1160h, matching the CS2312 output offset. MS5143 uses 190h and 1780h. These are direct programs with no specialized zero bits. Neither the live group count nor the typed buffer interpretation is established by translation.

Normal startup recorded 13 model and 12 proxy pass pairs after 450 movie frames, then stopped at the water wait. The same three masked grid outputs matched. Input lanes can change, including 3 and 4 this run. 492 focused tests plus the water fixture, eight staged checks, the PE census with 011DE090 pending, and 318 shader tests passed. No completed 3D presentation.

The [second canonical batch](world70zd-names.tsv) maps 038680F0 and its cached object. 041CCCEE looks up hash 83D3A909 via BF5F4F8, the streaming range table, dictionary parents and E799740 fallback. The return value at B1775F0 is a texture object for the CS725 virtual +140h call at 061546F3. Reading its +8 as a wrapper link in the earlier diagnostic yielded 8000400010000h, an invalid identity. Use its +28 sampled record instead. Keep +8 resolution for transform wrappers.

### world70ze Ocean image ownership at job entry

The scheduler diagnostic distinguishes direct dictionary texture B1775F0 from the existing transform wrappers. The CS725 input object 10A1603DAC0 carries sampled record 10A1603DB20. Neither the texfamily registry, streamed record lookup nor row 252 placement resolved it at job entry. Check dictionary texture publication and actual residency before consuming it. The four additional names and comments from world70zd verified on reopen. Eight more pseudo-C bodies and all eight pooled databases were refreshed. Zword sync revision 41.

The three grids each have four intermediate images for CS726 and CS727 at generation 1, interval 04h..28h. Storage records resolve through the placed registry. The sampled wrappers B177572, B177574 and B177578 report no placed view at their wrapper address across all three grids. Resolve their engine view selection and lease the real sampled views on the same backing generations. The wetupdate placement check uses 34h, outside these intermediates' intervals. Do not extend that lifetime. The earlier CS725..729 candidates are inspected before driver entry, with no synthetic GPU writes or completion.

493 focused tests, the isolated Vulkan water fixture, 11 archive audit tests, staged checks and the boundary census ran. 011DE090 remains pending. The new normal boot completed 450 movie frames, recorded 15 model and 12 proxy pass pairs and stopped on the T0 wait with 15 declarations. The refreshed archive audit includes world70za, world70zd and world70ze. No world presentation or gameplay yet.

### world70zf Ocean transform view leases

The existing RenderPhaseType17_ExecuteJob pseudo-C enters command range 4 before ShallowWaterSimStagesDriver and switches to 11 later. The row 252 lease covers 4 through 0x28. Wet range 0x34 cannot resolve this producer. Match CS726 and CS727 outputs by previous variation and backing. Require a single color mip of the selected format and dimensions. Create a separate sampled view because the queued storage view restricts its usage.

The staged PE census found 2,414 unresolved edges. Normal startup recorded 15 model and 12 proxy pass pairs and all 450 movie frames. At type 17 entry all nine active transform reads across three grids resolved to matching Vulkan storage and sampled views. The CS725 dictionary backing has a 256 square one-mip image, format 0x29, tile 5, 0x40000 bytes and inline view +0x60. Check the mounted TXD registry. T0 stopped at 065125D1 with 15 declarations. No dispatch or world completion follows from view creation.

### world70zg Ocean descriptor preparation

Normal startup recorded 24 model and 12 proxy pass pairs before the terrain pass 9 refusal at 0009B250. The pre-driver snapshot prepared 11 of 12 ocean descriptor sets across three cascades. CS725 uses the actual mounted TXD lease keyed by texture, auxiliary record and token. CS726 and CS727 exchange transform images by semantic and backing. CS729 uses the pipeline-owned static sampler. Binding 2 on cascade 2 failed because the R16G16_SFLOAT destination was in the row 252 planner through 0x31. The corresponding destinations on cascades 0 and 1 were persistent. A partial set never enters recording.

The previous opposite-parity interpretation of 0249AAD9 was incomplete. The original ELF and staged branch at 0249AA91 lead to 0249B1DB on primary threads. BF63C92 then selects the scene bank. The fourth argument and BF6D750 lane always use opposite parity. See world70zg-names.tsv. Canonical PS5 IDA reopened with 3 new names and 5 comments. Refreshed 145 pseudo-C bodies with header-only fallbacks for 0131FD30 and 0369E590. All eight query slots refreshed and Zword synchronized at revision 42.

### world70zh Three complete ocean descriptor chains

The type 17 preflight now uses the dispatcher's actual guest TLS, water_inputs parity selection and the opposite driver lane. At 0249DC0F the low two requested bits missing from pending flags select reset. The signed elapsed test can also select reset. The alternate lane at 0249DCF9 avoids the publication at 0249E0EC. On the publication arm use the pending flags to plan the masked updates. The previous range 4 check describes entry only. Context modes 1 and 2 can switch to 5 then 7 before the masked work. Validate transient lifetime from 4 through 7. The keyed grid+78 output uses the exact row 252 storage lease.

After census (2,414 unresolved sites) normal startup selected slot 0, pending flags 0xF, last 2 and mask 0x3F. All three CS725/726/727/729 chains prepared Vulkan sets with 2/3/4/3 image accesses and dispatch dimensions 16x16, 1x256, 256x1 and 16x16. These leases are exercised by the once-only scheduler observation and dropped there. No dispatch, signal, layout transition or grid flag write is implied. Move preparation into the actual job owner for recording. Preserve the existing mounted TXD upload dependency, track first use of aliased placements, connect storage writes to subsequent reads and retire the packets with the frame. CS1446 keyframe uploads and the extra UAV still need proof. Do not equate BF68958 with the final wetupdate ticket.

Normal startup played 450 movie frames and recorded 15 model and 12 proxy pass pairs. The first refusal was T0 at 065125D1 with 15 declarations awaiting producer content. The separate world70zg terrain failure remains open. See target/world70zh/archive and target/ps5-kyty-world70zh.log.err.

### world70zi Masked ocean recording

At 0249A640 serial 44325 the frame primary recorded 12 mounted compute dispatches across three grids with 33 barriers. The job retains views and bindings through retirement. The first aliased write orders earlier image accesses before discarding the alias contents. Grid dirty flags clear after recording. T0 at 065125D1 still waits for wet production. The five-slot queue at 0249E7B5 and interpolation at 0249CCB0 follow this work. Mounted CS1446 reads its previous primary at +D4 and writes it at +100, so initialization and read/write access are required. No world completion or presentation verified.

### world70zj Ocean keyframes and interpolation

Normal startup recorded 75 dispatches on one frame primary at 0249A640 serial 50350, epoch 1253 slot 2 generation 416. The three masked grids used 12 dispatches and 33 barriers, the five pending queue lanes used 60 dispatches and 165 barriers across 15 grid outputs, then the three CS1446 interpolations used 12 barriers. The FIFO at 0249E7B5 selects state-zero lanes. The inlined grid setup at 0249E982 calls 00226870 at 0249EBAD with R32 keyframe storage. The CS1446 primary at USER2+64 has read/write access. Reuse requires the matching image generation and a prior writer. The +96 extra is a separate placed R16 target. Job 66 serial 50360 waits on the early release and job 82 serial 50379 still needs its dependency before wetupdate. No release, completion or visible world claimed.

### world70zk Wetupdate writer receipts

Normal boot confirmed six inputs at job 82 serial 42454 and the T0 inspection. The recorded CS1446 and CS729 generations from serial 42425 resolve on the same primary for records 0..2. The first three wet outputs are R16G16B16A16_SNORM, so the two-channel-only packet check refused them. Their mip programs prepared. Record 6 prepared four descriptor sets but still lacks its placed source writer. Records 3..5 need separate GPU writes. No job completion or release was issued. The IDA batch verified the outer selectors at 0249E635..E71A and allocation at 0386E141. The high dword at DC8B4CC and storage field at DC8B540 are annotated on their containing items. Eight pseudo-C functions regenerated, eight pool slots refreshed, Zword revision 43.

### world70zl Outer ocean grid and wet outputs

The range-seven recorder processed one outer grid before the masked and FIFO phases. Serial 33948 recorded 79 dispatches and 221 barriers on epoch 1290 slot 0 generation 430. At type 82 serial 33977 the first three records resolved CS1446 and CS729 writers and record 3 resolved the CS728 output of grid five. Those four records prepared 12 descriptor sets. Both mounted shaders store XYZW (CS2900+D8 and CS2901+E8), with a four-channel R16G16B16A16_SNORM destination on the extra-input route and R8G8_SNORM otherwise. Records 4 and 5 still lack writers, and record 6 requires its placed writer. No wet dispatch or signal. This run took the active depth-view branch at 06512B24 with one 256x256 tile on a 512x512 target. The differing wait branch remains open.

### world70zm Shallow water pipeline prewarm

The mounted ShallowWaterSim family now passes spirv-val for all 41 programs. Compute lowering tracks literal Wave64 masks by local invocation index and removes dead VCC writes only when SCC and VCC are dead on every successor. Startup built 40 of 41 shallow pipelines and all 26 ocean pipelines. CS1427 still needs runtime table counts and texel view evidence. Prewarm establishes no dispatch.

Normal startup recorded 79 ocean dispatches with 221 barriers in epoch 1224. Job 82 prepared twelve descriptor sets across records 0 through 3. Records 4 and 5 still lack simulation writes and record 6 lacks a placed writer. T0 reached the epoch wait at 065125D1 with 15 declarations. Keep the alternate depth branch observed in world70zl. No verified world completion or present.

515 focused tests, eight compiler tests, eight staged checks and the Vulkan pipeline test passed. PE census reported 2414 unresolved. Canonical IDA reopened with all six findings verified, six pseudo-C refreshes, eight pool copies and Zword revision 44.

### world70zn Per pass shader evidence

The [coverage contract](../../howto/shader-coverage.md) now separates current log evidence from history. Rechecked F:/GTAVIPS5/shaders.rpf against both mounted catalogs and eight logs ending with world70zn using --require-shallow. All 23 report hashes verified. The 29,912 pass rows include BlurCS dummy with no stages. The unlowered GS_VoxelizeGeneric stage 2-0 affects 264 passes. Across 18,272 stages the scanner found 17,549 distinct payloads, 851 unclaimed and 288 CFG errors by stage. Loader or decoder gaps reach 2,717 distinct passes.

The normal boot joined all 41 shallow compute results. Variation 35 at line 756 matches CS1427 ApplyDisturb, 2352 ISA bytes, hash 5f9fa2a3dc4558f5. The specialized lowering awaits engine table counts. The other 40 created Vulkan pipelines. No per-pass prewarm evidence exists for the other 29,871 passes in this scan. No complete submission to consumer join yet.

516 integrated tests, one device test, 53 scan tests and staged checks passed. PE census still reports 2414 uncovered sites. Boot recorded 79 ocean dispatches in epoch 1334. Wet job 43772 supplied the ticket that T0 needed at 065125D1. No new ELF names or types in this instrumentation batch.

### world70zo Vehicle water depth clear

At range 64 the depth branch resolves BF69CC0 with key 00430040, retains its D16 attachment, drains pending initialization and records a full depth-only clear with STORE. The temporary draw camera has no draw consumer on a null selection. The stock slot 5 selector advances on null. The native empty path declares wrapper+18 with access 83h then republishes the saved camera before whole reads. Callbacks and nonempty vehicle draws still require native tile cameras and draw ownership. The latest boot did not reach this branch.

520 integrated tests, two keyed depth tests, the mounted device test, 53 scan checks and staged probes passed. PE census 2414 uncovered. Normal startup recorded 79 ocean dispatches in epoch 1253 then refused standard_uber_4lyr_dpm_dfm_dm_hbb pass 9 at 0009B250. MS5142 and PS5116 need the prebuilt[2] scalar and mesh list handoff. No world completion. Strict archive reconciliation passed. Five canonical sites verified against original bytes on reopen, one pseudo-C function refreshed without fallback, eight pool copies refreshed, Zword revision 44.

### world70zp Surface wave filter handoff

The secondary scene at D84A1C0+220750 has the wet input cell at +2D208. 0249E366 selects it under flags mask 6. The primary has no surface grid in this run. The two scene captures were independent. Mounted ShallowWaterSim side records 35, 36 and 37 match update and filters X and Y. Shader hashes 56a9529230f9dc6d, 9a3ee40ab1e5336c and 6dafac6765203e90 validate with 16 by 16 local sizes. The prewarm owner retains ordered binding plans for those Vulkan pipelines.

Normal boot type 17 serial 32934 saw tick zero, groups 64 by 64 and 11, 5 and 3 bindings. The storage and sampled wrappers paired by backing at 1018707F00, 101C254180 and 101C254200. The last also matched the DA97B18 wet source. This proves CPU identity only. Resolve history initialization, disturbance, the three buffer inputs, the optional array and exact constant snapshots before recording. Verify generation, placement and the CS1434 write before sampling. The other banks BF6E140 and BF6E240 still need their own writers. Ocean recorded 79 dispatches in epoch 1252. T0 stopped at 065125D1 with 15 declarations. No completed world submit.

523 integrated tests plus the mounted Vulkan test passed, including validation of all three surface wave layouts. 53 scan checks, staged probes and strict postboot audit passed. PE census 2414 uncovered. Seven canonical entries verified on reopen including role annotations at 0615CCD8 and DA97B18. Three pseudo-C functions refreshed without fallback, eight pool copies refreshed, Zword revision 44.

Terrain pass 9 from world70zo uses MS5142 and PS5116 with 12 user dwords each. The mesh needs two typed fetches at USER2+1A0 and +1160 plus stride push fields. Pass 13 MS5143 uses +190 and +1780. The regular MS5109 owner has 11 user dwords and no stride fields. Preserve separate paths and verify CS2312 setup and group counts before admitting a draw.

### world70zq Surface wave reset

The type 17 selector now distinguishes the two scene reset calls from the alternate path at 02497347. The empty disturbance and history resets retain their physical attachment leases and order alias writes. Nonempty disturbance draws still require their own graphics operation. See [verified sites](world70zq-names.tsv). Eight names and comments were reopened in canonical IDA, three pseudo-C functions refreshed and Zword synchronized at revision 44.

Normal boot selected the alternate path. Neither reset was exercised. The secondary grid selected 64 by 64 groups and 11/5/3 bindings. Ocean recorded 79 dispatches and 221 barriers. The epoch wait at 065125D1 still stopped the frame. The archive scan found 40 shallow pipelines built and one indexed. There is no world completion or display evidence.

### world70zr Coverage and alternate entries

The [coverage workflow](../../howto/shader-coverage.md) now compares 1,969 stock and staged roots, including the 52 enqueue rows and their bodies. World70zq had an alternate jump at 00B874A5 into the displaced load at 00B8613F. This was the only decoded interior hit. The remaining two byte candidates were inside a displacement at 00512F1B. The repaired staged branch transfers to PE RVA 1001FE42, runs mov rcx,[rdi] and rejoins ELF 00B86142 with RDX and flags intact. The repeated scan found zero interior hits and zero invalid instructions in the walked paths. Dynamic execution of that edge remains unverified. There are 2,414 uncovered sites, 14,028 additional candidate branches, 1,402 staged indirect call observations and 169 indirect jumps counted per root.

The mounted PS5 archive yielded 18,272 stages and 17,549 distinct payloads across 29,912 passes and 52,747 ordered references. Reachable blocks accounted for 192,742,692 of 215,579,056 payload bytes. Another 841,124 bytes were outside reachable blocks within decoded spans, 16,292,392 were trailing and 5,702,848 were wholly unresolved. The 288 control-flow failures, 851 unclaimed programs and loader gaps affected 2,717 passes. The priority report retains 83,549 Scarlett keys and 84,239 requests through their source tables. It found one current refusal, 104 other last-log passes or leads, 22,692 further Scarlett candidates and 7,115 remaining passes. Twelve logs supplied 815 checked UI diagnostics. Five UI passes appeared on the latest boot.

Normal startup played 450 Bink frames and recorded 23 model, 12 proxy and one meshlet material pass. Forty shallow pipelines built including CS1432 with the unsigned disturbance image. CS1433 and CS1434 prepared descriptor sets with three and two image accesses. This confirms preparation only. Ocean recorded 79 dispatches. Native model phase 0 then refused standard_uber_4lyr_dpm_dfm_dm_hbb pass 9 at prebuilt[2]. The same stages serve pass 11. Scarlett request 63,144 is shared. Check the storage-relative scalar, MS5142 list selection and PS5116 indexed feedback write together. The previous wet epoch wait remains open. No completed world submission or presentation was verified.

[Five ELF sites](world70zr-names.tsv) verified in reopened canonical IDA. Two pseudo-C functions refreshed without fallback, eight query copies updated and Zword synchronized. Local evidence is under target/world70zr and target/ps5-kyty-world70zr.log.err.

### world70zs Tessellated material selection

The mounted terrain pairs use direct mesh linkage. The indirect dispatch source is a separate engine dependency. Six pairs covering nine passes validated offline. In standard_uber_4lyr_dpm_dfm_dm_hbb, MS5142/PS5116 and MS5160/PS5138 share the USER11 material record for passes 9 and 11. MS5142 reads offsets 0, 8, 12 and 16 via USER2+560, and the pixel program reads through byte 43. The binder snapshots the id1 K3=2 payload at 002EBB00. Five other pass layouts still lack material evidence. Pixel mip reads and feedback require unsigned views.

Normal boot recorded CS2312 setup and CS674 for two bins starting at zero, then bound ordinal 9 at 0009B44A. Phase 2 at 000A4CDF needs the tier 12 command source. This does not establish descriptor consumption, submission or world display. The wet epoch wait at 065125D1 remains open.

The strict archive check reconciled 29,912 passes and 52,747 references. Model layout checks now pass 4,047 of 20,749 cases. Interleaved log records preserve the second diagnostic. Six canonical names and comments verified on reopen, three pseudo-C entries refreshed including one header-only fallback, Zword revision 44.

### world70zt Tier 12 GPU command export

The 0009B250 and 00301320 mesh branches use TLS -10D0 as first bin and -10CC as count. AEA35 shifts the bin by five for the AEA6B call to 115B0 with [BDB04F8]. AE970 publishes six words per global bin plus the local index shifted **21 decimal**. The [r54vs correction](r54vs-names.tsv) supersedes the earlier interpretation of 15h. AEAF6 and 307508 consume the range. Zword's 115B0 result was partial. The [seven instruction sites](world70zt-names.tsv) were checked against ELF bytes and verified in reopened IDA. Three pseudo-C entries refreshed, one header-only. Zword sync verified 16,135 names.

CS674 hash a9abd58844e07f16 emits its original four words at +0 and the native mesh command [computed X,1,1] at +16 using the same active predicate. This preserves zero work. CS673 resets the receipt and CS674 publishes only recorded intervals for the exact image, frame, command and bank allocations. MS5142 and MS5160 use R32_UINT views for metadata and pool. The draw path precomputes the per-bin pushes, retains all three buffers and records one indirect mesh call per bin. Ordering across different command buffers remains unsupported.

Both world70zt and world70ztb used the same staged PE. Both reached 0369E580 and failed at the water epoch wait with 15 declarations. Neither recorded CS674, so the new draw is unverified in-game. Wet records 4 and 5 still lack readable writes and record 6 lacks a placed writer dependency. Do not signal the ticket until the actual producer work is ordered. Logs are target/ps5-kyty-world70zt{,b}.log.err.

### world70zu Water queue selection and terrain inputs

The queue at 013541B0 checks bit 2 and then bit 1 of the opposite parity lane. Each disabled bank selects its three clears. The timer can reselect them using a signed elapsed comparison. Only a recorded full first-plane clear has an R32 wet input receipt. The split path requires matching primary, generation and ticket from the early job. This does not signal a job or replace later water work. The native terrain command now propagates retention errors.

Normal startup matched 0249A640 serial 41394 with 0134EF90 serial 41404 via 101CBFC1C0. Both reset branches were inactive. Neither scene's tested storage slots +108, +110, +150, +158, +160 and +168 matched the two wet inputs 101C25F000 and 101C25FE80. Both disturbance counts were zero. The secondary filter Y backing 101C25C200 still matched wet record 6. Trace active writes separately.

CS2312 and CS674 recorded two bins. The phase 2 consumer passed the generation, bin range and material bank checks and failed assembling standard_uber_4lyr_dpm_dfm_dm_hbb pass 9. Missing slots A184, A147, B199, B21 and B26 correspond to mounted fields 26, 76, 234, 282 and 302. A146 resolved. No mesh call for this pass or completed world frame. The scan now recognizes bound effect and pass fields on assembly failures.

[Canonical labels](world70zu-names.tsv) verified on reopen. Five pseudo-C entries regenerated with no fallback, eight query copies refreshed and Zword synchronized to revision 45.

### world70zv Tessellated scene and frame bindings

The five absent USER2 fields from world70zu have producer routes. A184 at +D0 (D00E950B) and B199 at +750 (BC851C9B) share the CS2312 setup resource resolver. The graphics path retains the structured record for access declarations and resolves the phase-selected 2D image. A147 at +260 (291C28EC) reads the second rotating shell at C036988 using the worker serial and its own 140h layout. B21 at +8D0 (BBD20F53) follows CDE6AE8 through +8 to texture+28. B26 at +970 (AEAA26D8) uses the saved texture at CD4DFC0 owner+E8. Match live semantic IDs and preserve populated guest slots.

World70zv and world70zvb reached the water epoch wait at 065125D1. Neither selected CS674. The new bindings passed offline tests but live draw assembly is unverified. Both jobs observed clear mask zero at 013541B0. The optional resets cannot substitute for the live simulation writers. In world70zv the first four wet records have compute receipts, 4 and 5 still lack readable writes and 6 has a placed image without a producer receipt.

[Canonical labels](world70zv-names.tsv) verified after reopen. Five pseudo-C entries regenerated with no fallback, eight query copies refreshed and Zword synchronized to revision 46.

### world70zw Surface wave descriptor preparation

Normal startup reached 450 movie frames and the 065125D1 wait. The secondary grid selected CS1432 at 64 by 64 groups. Its live push layout has five dwords. The first two are the lowered USER pointer and the other three are buffer_stride_5, buffer_stride_6 and buffer_stride_7. The two filters prepared separately. No update was recorded.

The original 025D36A5 and 025D36D5 calls allocate 0x400 by 16 and 0x8000 by 4 bytes. At 0615C7A9 and 0615C7BE each shell is rotated independently. The selected roots reach B177648 and B177644. 0135E54C binds the distinct packed disturbance stream at stride 0x70. Mounted CS1432 b3154549fa8f reads the unsigned disturbance mask at +2E4, tests bit 4 at +2F0 and branches on empty EXEC to +13CC before the final store at +13DC. The fallthrough loads the structured descriptor at +38C. The CPU disturbance count cannot establish the GPU mask. Four names and comments were reopened and verified and the owning pseudo-C regenerated.

### world70zx Surface wave structured inputs

The updated binder maps each reflected stride to the semantic cell, rejects duplicate owners and uses the inline buffer owner's zero-record bounds semantics for an empty preflight. Live scene scratch is not a packed publication. The secondary scene actually had two disturbances this time. The update resolved bindings 0..4, 6, 7 and 9 with grid generations 198 and 200. Binding 5 needs the locked 0135E4B0 packed stream. Binding 8 references the frame array via C036BD0+28. Its record was absent from texfamily. The static sampler requires no dynamic write.

The step builder retains the selected image views and grid leases. A prepared step still requires producer readiness, image and buffer barriers and ordered recording before the filters. Normal startup again played 450 movie frames and waited at T0. The archive receipt was rechecked after adding the boot.

### world70zy Surface wave frame array and scene selection

Normal startup played 450 movie frames. Both scenes reported zero disturbances. The secondary CS1432 update prepared all eleven reflected entries including the static sampler, five image accesses and grid generations 198 and 200. CS1433 and CS1434 prepared three and two image accesses. The array resolver checks the texture, sampled record and publication token against the mounted dictionary before attempting texfamily. It requires a float-compatible 2D array and retains the original view and lease. The log proves descriptor preparation but does not identify which registry supplied the view.

The queue clear mask remained zero. The active writers for wet inputs 4 and 5 remain open. Record 6 still needs the actual update and filters before the wet pass. Preserve the nonempty 0135E4B0 packing path seen in world70zx. Do not reuse the job-entry empty descriptor as a dispatch receipt.

Zword and the original ELF show two scene publications at 06222CC0. The default row receives BF6DFD0 and null callback and owner fields. The selected row receives the owner's +20 and +18 virtual results and then the owner itself. Thus the optional 0651215A callback cannot explain every write. No dynamic selection is inferred here. Five names and comments verified on reopen. Six pseudo-C files refreshed including the scene function body. Unrelated caller 042A38A0 exceeded the Hex-Rays size limit and has a header only. Zword revision 47.

### world70zz Locked surface disturbance publication

The type 17 driver now publishes the selected flags and initial scene vector before the primary and secondary calls, applies the timer and list gates, and runs PackShallowWaterDisturbanceRows on the title thread. The staged 0135E4B0 retains both lock operations and its SIMD jump table. A typed native receiver accepts the initialized count dword at slot B8 and both structured ranges at slot 118. It checks publication order, semantic IDs, addresses, strides and counts before copying either range. The count publication does not expose uninitialized padding. This happens for every selected invocation. Expensive read-only packet checks are sampled by scene and empty versus nonempty selection.

Normal startup played 450 movie frames. Both CPU publications contained zero rows. The primary had no wave grid. The secondary validated three dispatch packets with root generations 199 and 201. Its two history inputs and the disturbance image showed whole-image TRANSFER_DST_OPTIMAL, CLEAR, TRANSFER_WRITE. These are tracked states, not proof of the required simulation output. The alternate path did not select either triplet reset. Nonempty packing has synthetic callback coverage only. No wave dispatch submitted.

The boot stopped on standard_uber_4lyr_dpm_dfm_dm_hbb pass 1 at 0009B250 before the wet job. MS5137 and PS5110 use a shared material scalar. Five IDA names and comments verified on reopen. Both pseudo-C bodies refreshed and Zword synchronized.

### world71c Ordinary terrain material pairs

The phase 0 failure in world70zz used ordinary model lists. MS5137 and MS5138 preserve s18:19 in s60:61 at +14. The +848 descriptor uses USER[2]+560h and the +868 read uses s61, the material offset in USER[11]. The six pixel variants consume the same record through +40h. Pin the complete pair by ordinal and hash. These mesh programs share the flat image bank with the pixel shader. Their USER4 block omits the extra tessellated entry, so the two page strides are 128 and 4 at fields 14 and 8. Both stages get a private material offset of zero. USER[10] remains the selector.

The world71a mounted scan rejected the layout and stopped before boot. After fixing the page fields, world71b planned five additional ordinary passes. PS5111 and PS5112 still rejected a four-key descriptor loop. At +23D4 one wait precedes four consecutive reads, then the saved EXEC, four comparisons, the sample, mask subtraction and back edge. The generalized proof checks all four registers and rejects mixed schedules and alternate entries. Eleven waterfall tests passed. World71c planned all eight passes 1..4 across both effects, bringing the model total to 4,055 of 20,749. All eight are required by the mounted test. The latest boots did not prove a live draw of those pairs.

World71b reached a nonempty secondary disturbance publication with two rows and 32 bytes of bounds, and valid update and filter packets. World71c selected empty streams. Both completed 450 movie frames and stopped at 065125D1. The wet inputs at indices 4 and 5 had initial transfer clears on generations 5002 and 5118. Their preflight can now bind these views while retaining the writer dependency. All seven chains prepared. No GPU completion established.

### world71d Surface input provenance and scan coverage

The alternate surface route prepares CS1432 through CS1434. The recorder requires the initial transfer clears on the same primary and frame before relying on a zero disturbance mask. On the mounted main member, stage 5-1432 is ShallowWaterSim CS_SurfaceWaveSimUpdate, offset 177886419, length 5728, code hash 56a9529230f9dc6d. Its mask test at +2E4 through +2F8 branches past grid reads to +13CC when inactive. The other route still needs its disturbance producers.

Normal startup reached type 17. All three inputs had whole-image CLEAR and TRANSFER_WRITE state, but none passed the complete initial-clear check (generations 4877, 4881 and 1). The guard prevented recording. Determine the original command, lease and completion before trusting an earlier clear. The stock job tail supplies no GPU evidence.

The strict archive audit and receipt in target/world71d cover 18,272 stages and 29,912 passes. The new independent blocker list places the unassigned failure at line 17907 first even though no pass was explicitly refused. 851 stages have unclaimed instructions and 288 have control-flow errors. The model route planned 4,055 of 20,749 fast-launch passes offline.

### world71e Surface waves reach wet input six

Move first transfer provenance to the image tracker at the actual Vulkan command. Another access or adoption invalidates it even if the state looks identical. The consumer requires a matching primary or confirmed retirement on the original frame owner. Check the original integer zero clear for CS1432 and revalidate the input identities on the active primary.

Normal startup recorded CS1432 through CS1434 in epoch 1272 slot 0 generation 423, with 64 by 64 groups and eight barriers. Type 82 identified the filtered R16_SFLOAT generation 1 output as record 6. The two scalar clears still need their own proofs. T0 stopped on the missing ticket. Five [ticket sites](world71e-names.tsv) verified in canonical IDA. 03162104 calls 00259DA0 to release BF68960 before the 031621CA wait in the same job. The later output is BF68968.

### world71f Wet dispatch dimensions

The range 34h owner now prepares every selected update, orders all base writes before the individual mip chains and checks native output generations, levels and writer dependencies. The first boot refused record 4 before recording. Its logical size was 512 while the native extent was 256 by 256. At 031627BE the engine stores the low dword from BF6E088. At 03162B21 it uses that size for both dispatch axes. The destination comes separately from BF68E70. Preserve the larger grid. The existing shader lowering in mem/spirv.rs img_store uses ImageQuerySize and a per-coordinate predicate around ImageWrite.

Mapped the [camera and patch consumers](world71f-names.tsv) using Zword, ELF instructions and mounted effect 850. The zero tile branch still has a patch reset. A separate count at receiver+4C gates the two later compute dispatches. BF0780B4 names WMG_GeneratePatches. For flags zero and one the direct pass selects CS2904 or CS2906. Both indirect variants select CS2907 at offset 20h into the indirect buffer. This is static evidence.

### world71g Wet batch consumed by main view

The wet recorder preserves the logical dispatch dimensions. The lowered storage operation checks native bounds. Every output must be covered, including its whole mip chain. The first run recorded three disturbances through the surface chain and stopped before the wet job with a guest null write at 08BD3A40. Cause unresolved. The same staged build on world71gb reached job 82 after the census. The frame owner recorded 79 ocean dispatches with 221 barriers and three surface dispatches with eight barriers. Seven wet base writes precede 15 mip dispatches with 106 barriers in this batch. The T0 handler accepted all seven outputs on epoch 1203 slot 0 generation 401 and ticket 101CBF8460. See target/world71g/archive/water_receipts.tsv lines 2 and 3. This establishes ordering on the primary. Submission, completion and visible results remain open. Other work in these partially owned jobs remains unowned.

The latest stop is the camera path at 062D923F. [Clear and grid sites](world71g-names.tsv) verified in the canonical database. Even with zero tiles, 062D9251 copies 730h camera bytes and 062D9261 evaluates the temporary camera. The call at 062D9BEA selects the receiver+58 block for the shared reset. CS2902 has five sparse stores, not a contiguous buffer clear. USER2 loads eight descriptor words and the two targets receive 16-byte writes at offsets 0, 20h, 40h and 0, 20h respectively. The later count at receiver+4C selects patch work. Verify backing leases and byte ranges before activating the direct and indirect passes. The additional route shares the reset at 062CF4E3.

### world71h Water patch Vulkan pipelines

The mounted Vulkan fixture created seven effect 850 pipelines from six unique programs. WMG_ClearPatches uses CS2902. Its two reflected storage buffers map to [class 1 semantic hashes 044B1E76 and A3F1C5D6](world71h-names.tsv) in Table C at USER2 bytes 0 and 16. The shared effect metadata also lists unrelated fields. WMG_GeneratePatches variations zero through three select CS2903 through CS2906 and variations four and five both select CS2907.

CS2903 and CS2904 at +B44 and CS2905 and CS2906 at +B4C compute an integral mip from ceil(log2(span)), subtract one or two and clamp to zero. The four exact stage hashes now select the existing portable red gather lowering. Tiled sampler creation admits the decoded floating-point border color and checks for mixed sampled-image types. The isolated test enables the device's available descriptor indexing features and uses two entries at binding 3 for each of the four generator pipelines. This tests creation only. Obtain the actual array and leases before dispatch. Local fixture evidence is target/world71h/patch-vk.log.

The normal boot processed 450 movie frames, two packed disturbances, three surface dispatches, seven wet updates and 15 mip dispatches. T0 matched all seven outputs to ticket 101CBF8280 on epoch 1233 generation 410. The next operation still needs the temporary camera at 062D923F and the patch resources. The prior 08BD3A40 fault remains unresolved.

### world71i Water patch buffer ownership

The four calls from 0386E5A0 use the same factory at 0386E620. Zword recovered the typed roots and aliases. The original ELF confirms that the last call is a tail jump. See [the verified IDA sites](world71i-names.tsv).

| Receiver offset | Key | First capacity | Second capacity | Flag |
| --- | --- | --- | --- | --- |
| 58h | 42003F | 251C0h | 28Ah | 1 |
| A8h | 42003F | 251C0h | 0 | 1 |
| 2D90h | 430042 | 10000h | 20h | 0 |
| 2DE0h | 430042 | 800h | 0 | 0 |

Block offsets +8/+10h and +18h/+20h are keyed roots and raw views. The second pair is cleared for zero capacity. Offsets +28h/+30h and +38h/+40h are typed roots and raw views. Their lengths are 24 and 16 dwords. The first pair of reset stores leaves gaps at +10h and +30h. Keep both storage leases through completion. The native reset uses CS2902, declares both registered ranges on lane 1, tracks the storage semantics and checks that the two ranges do not overlap.

The normal boot reached the main block with 516 patches despite an empty tile queue. Both flags were 1, effect 850 selected pass 0, and both offsets were zero. First view generation 207 had ID 333 and 96 bytes. Second generation 208 had ID 2465 and 64 bytes. Recording stopped before dispatch because the initial code mistook the dynamic rendering capability for a currently active rendering scope. The reader recorder always supplies true. Water depth ends its scope before the target publications. Check segment and frame identity instead.

The selected direct branch at 062CE600 adds 1 + 2 times the flag, selecting variation 3 and CS2906. 062CE751 uses the patch count for X with Y and Z equal to one. The earlier helper 062CED50 declares the four rotating inputs and publishes their +28h views. Its shell pointers come from receiver+10h, the first pointer in the second argument, receiver+20h and receiver+30h. CS2906 +244h reads the buffer descriptor at USER0+10h. At +268h the shader scales s35 by 32 for the descriptor fetch at +2A0h. The mounted fixture's array width cannot establish the live descriptor count.

### world71j Water patch reset recording

The staged PE census retained the pending 011DE090 context dependency. Normal startup played 450 movie frames. Row 10 recorded one CS2902 workgroup on primary 0xff24f938d0, owner 1 epoch 1175 slot 2 generation 390. The live effect selected 850/0 and the reset retained the two distinct views at backing generations 207 and 208. The branch again had 516 patches and both flags set. See target/ps5-kyty-world71j.log.err and target/world71j/integrated.log.

This is an independent recording within the unfinished camera operation. The engine normally activates the temporary camera before entering 062CE1B0. Keep the reset at 062CE2A4 when integrating the full pass, after the four rotating views and the receiver+50h resource and before the count test. Avoid a second dispatch. The reset uses neither the camera nor any of those sampled inputs. The job still refuses at 062D923F. No queue completion, generation of the 516 patches or display result is established.

Follow the stack camera copy at 062D923F through 01963F50 and the viewport calculation. The null renderer context takes 062D960B to 062D97B6. Preserve CPU matrix construction and route publication through the native camera constant owner. The nonempty 062CE2BA path makes another camera copy and passes the six vectors to 062CF030. Recover the texture table behind CS2906 and preserve the indirect dependency on the +20h argument before consumption.

### world71k Water patch cameras and constants

The staged PE and original ELF agree on the CPU paths of 01963F50, 019678A0, 01959C50, 0195A3D0, 01969FC0 and 0196C4A0 except for guest TLS reads. A local camera differs from the active TLS pointer, so their renderer publication tails do not run. The native owner initializes the scratch matrices, preserves the evaluated projection, applies the relative view and transposes six planes. The second local camera uses the axis-1 projection before native T/P/K activation. Keep it alive while active and restore the caller before release. See [verified sites](world71k-names.tsv).

The main pass declares four rotating inputs and one work-list read, executes the reset and publishes the 256-byte main constant block through the frame ring. This boot selected 90DCC8A80, mode 1, reused T/P/K, produced six planes and reached CS2906 with 516 groups, capacities 152000 and 650 and constant ID 745. The four live storage ranges were 128E00h, 32C8h, 60h and 40h bytes. USER4+0 and USER4+10h were the two live input views in slots 1159 and 1160. The abbreviated semantic lookup left unrelated table fields unresolved. The direct dispatch remains unrecorded.

CS2906 hash A4B8CDBF6C70F127 reads a work word per group at PC 14h, selects the low 16 bits and multiplies by 54h to index the structured bank. Loads at 3Ch and 54h cover indices at row offsets 4, Ch and 34h. Nonzero tests at 240h, 3E8h and DF0h precede shifts by five at 268h, 400h and E0Ch. The s44 descriptor is loaded from USER0+10h. Preserve zero as the absent-texture branch in each private upload copy.

### world71l Water patch texture bank

The staged PE census retained 011DE090 as pending. The 450-frame normal boot selected CS2906 again. Main-view recording epoch 1290, slot 0, generation 430 reached the direct dispatch handoff. The CPU snapshot of 516 work words selected one distinct row in a 361200-byte bank. Its three texture fields were zero. This does not establish that the current CPU backing includes the last producer writes. Trace the write at the selected rotation before specializing the shader. Never substitute the two-element test array.

| CS2906 location | Live binding |
| --- | --- |
| USER2+10B8h | F6 record, verify constant extent and owner |
| USER4+0 and +10h | A1159 structured bank and A1160 work list |
| USER4+20h | A286 null in bind tables. Mounted side table at shaders.rpf E8DEF0Ah has hash 314B8C17 at +10h. Existing CPU projection row at C036140 has stride 120h. |
| USER4+30h and +50h | B1161 and B1162 R32_UINT, compare with the shader's float image loads before binding |
| USER4+70h | B1163 R32_SFLOAT, ten mip levels |
| USER4+90h through +C0h | C83, C616, C212 and C617. All four raw views resolved. |
| USER4+D0h and +D8h | F17 480-byte projection and F186 256-byte patch constants |

The USER4+20h load at PC E84h supplies the descriptor for EC8h, which reads dword +48h. The existing temporal prefix stops at +34h. Camera activation at 00136F38 rounds camera+720h and +724h toward zero after adding 0.5. If either viewport dimension changed, 00137AEB stores both and their reciprocals at row+44h. The +48h field is height. Preserve that input when materializing this pass's projection row. Validate against the live worker camera.

### world71n Patch inputs and instruction coverage

The world71m mounted device run caught four failures after correcting unsigned resource types. CS2903 through CS2906 read USER4+30h and +50h with image_load at 5B8h and 5C0h. Their R32_UINT values feed floating-point arithmetic as bit patterns. A float border sampler used elsewhere in the stage does not sample those two images. The tiled pipeline now checks the SPIR-V result type of every OpSampledImage and still refuses integer or unresolved sampled pairs when a float border is needed. The mounted test builds all four direct variants. This does not dispatch them.

The five local extracted stage blobs matched the installed archive byte for byte. CS2903 through CS2907 start at DBDF44A, DBE0B39, DBE2318, DBE4058 and DBE5E7E in shaders.rpf and contain 4992, 5200, 6592, 6816 and 672 bytes. CS2904 also masks the work word to 16 bits at 20h and multiplies by 54h at 34h. Its zero-checked texture fields +34h, +Ch and +4h feed s35, s39 and s37 at 268h, 400h and DF8h. Its live path remains untested.

The work source for 01345209 is a temporary array from 01343610 via 013444E0. The destination's initial CPU backing need not reflect that transfer. The copy owner now retains the exact words for the allocation and frame on a successful upload. The reader checks the alias and exact count. Refresh, subsequent copies and retirement invalidate the association. The camera publisher applies 00136F38 and 00137AEB to a private 120h projection row for the active worker. This supplies A286 height at +48h. Eight names and comments were verified after reopening canonical IDA, four pseudo-C functions refreshed without fallback, eight pool copies refreshed and Zword synchronized at revision 51.

The world71n normal boot after the staged PE census (2,414 uncovered sites across 428 entry points) reached 450 movie frames and stopped at 062CE751. CS2906 now resolves 516 distinct rows from 2,064 bytes of work, up from one apparent row. A286 has 288 bytes. Both R32_UINT planes resolve. All three ID fields in those rows were zero in the CPU snapshot. Verify the rotating bank's current producer writes before inferring that the shader skips all three texture lookups. The direct and indirect dispatches, submission, completion and world presentation are open.

The mounted batch passed 574 tests and the device fixture. The border pair, work capture and ISA site tests also ran separately. An edit to the running shell script interrupted the batch after staging. The remaining scan and family checks ran separately on the same staged PE. The [coverage scan](../../howto/shader-coverage.md) now records all 3,548 reachable unclaimed instruction sites across 851 stage records. They comprise 2,840 v_lshrrev_b64, 643 s_quadmask_b32 and 65 s_setreg_b32 occurrences. Another 288 control-flow failures still have unknown instruction coverage. The 17,133 handler-covered records are not a pipeline execution count.

### world71p Water output views and vector shifts

Zword returned partial decompilations of 013457E0 and 01348E10. The original instructions at 01346732 and 01349671 multiply the index by 54h and use the packet+20h mapped bank. Both writers store the two vector ranges at +10h through +27h and the three optional T32 indices at +4h, +Ch and +34h. After the row stores, a source byte +24h of one allows work emission through packet+10h at 01346834 and 01349772. Group ordinals advance by 10000h. See [the six verified sites](world71o-names.tsv). The canonical database and trial had different file hashes. Their verified names, comments and original byte checks agreed. Six pseudo-C scopes refreshed without fallback, eight pooled copies refreshed and Zword synchronized at revision 52.

The CS2904 and CS2906 hashes now share the row decoder. The engine selects 11h with stride eight at 0386E65C. The live raw alias confirms R32G32_UINT. CS2903 through CS2906 write XYZW at PCs 1108h, 11B4h, 1710h and 17C0h. The mounted check in world71o incorrectly expected metadata used only for partial stores. The corrected test requires a writable unsigned texel and a full store. Native allocation usage, handle, extent and format are checked before view creation. Keyed outputs also check the pass interval and generation. Only a recording can prove dispatch.

The staged PE census had 2,414 uncovered sites across 428 entry points. After 450 movie frames, CS2902 recorded on epoch 1148. All 516 referenced rows had nonzero vector data and zero optional texture IDs. The work view covered 2,064 bytes and the patch output covered 1,216,000 bytes. Generation stopped before CS2906 dispatch. No submission or visible world has been established.

The mounted inventory had 2,840 VOP3 300h shift instructions across 188 stages. The count takes one word, the payload two. The lowering reuses the scalar two-word logical shift with a six-bit count and snapshots both inputs before EXEC-predicated writes. Numeric reads of projected masks still require real wave semantics. The scan moved from 17,133 to 17,321 handler-covered stage records and from 3,548 to 708 unclaimed instructions. The 288 control-flow failures remain. Three more pass 8 pixel shaders lowered in ptxsprite_litdiff_proj, ptxsprite_litnormspec_proj and ptxsprite_litnorm_proj. Other stages reached further refusals including exact Wave64 mask reads. Nine shift tests, the owned view and root usage tests, 575 integrated tests and the mounted Vulkan fixture passed.

### world71s Water patch generation and indirect recording

The world71q device used optional EXT_robustness2 nullDescriptor for T32 element zero. The CS2906 comparisons at 240h, 3E8h and DF0h check this sentinel before texture lookups. The count includes the reserved entry and every real view follows the remap order. An ordinary null sampled image is still an error. The optional feature and reserved-slot tests passed. The first boot resolved every direct binding except USER2[10B8h]. F6 is a class-three address record. At 0008EB20..49, nonpending records yield the address at +18h. CS2904/6 PCs 578h and 58Ch fetch three dwords at offsets 10h through 18h. The native reader snapshots the first 28 bytes through checked title memory.

CS2902 writes (0,1,1) at byte 20h of the 96-byte counter buffer. CS2904 checks the job allocation against F186+E0h at 1078h and increments X at 10ACh. CS2906 uses 10A0h and 12B8h. The indirect pass at 062CEA4D selects variation 4 or 5 from the earlier flag. Both resolve CS2907 hash 9DDC88665CCEE5D1. It reads a 20-byte job per group and writes the same R32G32_UINT output as the direct stage. The command keeps arguments on device, validates native usage and buffer identities and orders shader reads and indirect access separately. After camera restore, 062CEB00 clears the class-three generation constant. Six [canonical sites](world71r-names.tsv) verified after reopen. The trial and writer hashes differed, with matching address, name and comment verification. Two pseudo-C functions regenerated without fallback, eight query copies refreshed and Zword synchronized.

The next call at 062D9DDB uses receiver+58h as input and receiver+A8h as output. The alternate texture arm at 062D9E6C rejoins at 062D9C03. 062CF3B0 activates a worker camera, packs zero capacity arguments, resets the output and rebinds four rotating roots. It dispatches the culler at 062CF9AA from the main block's +38h root, argument offset zero. The caller passes variation one. Local extraction of CS2908..2911 matched the mounted stage hashes. CS2909 (B603FF6A27E27ACA) has a typed patch read at USER2+0, a typed write at USER2+D0h, three writable descriptors total and four static samplers. This is static evidence.

In world71r CS2906 recorded 516 groups, but the indirect argument lookup queried the misc registry. The 0386E730 call to 025D58D0 creates a dedicated grid store for the 24 dwords. Resolve that store through the live root, require the same buffer as the writable alias and check indirect usage. A pooled root cannot satisfy this contract.

In world71s the staged PE census counted 2,414 uncovered sites into 428 entries. The integrated run passed 576 tests and the mounted Vulkan fixture. Two focused tests checked grid usage and the null descriptor restriction. After 450 movie frames, log lines 14247, 14249 and 14250 record CS2902, CS2906 [516,1,1] and indirect CS2907 on command 0xff24f638d0 at epoch 1286, slot 2, generation 427. All 516 rows had vector data and zero optional sample IDs. The next line stops at the additional 062CF3B0 passes. No submission, completion or visible result is established.

### world71w Water cull dispatch and sampled image producers

[Seven canonical sites](world71t-names.tsv) cover the main cull call, constant publication, reset, sampled pair, effect selection, indirect dispatch and cleanup. The canonical writer and trial hashes differed. Fresh reopen verified all seven names and comments, two regenerated pseudo-C functions had no fallback, eight query copies refreshed and Zword synchronized. 062D9DDB returns directly to the stack cookie check in the slot +50h callback. The next operation in the caller is the color target selection at 06512753 and preparation at 0651278A.

062CF3B0 activates another local camera and publishes six planes with zero capacity arguments. It resets the +A8h block, rebinds the four rotating views and uses a separate typed read view of the +58h block. CS2906 clips each allocation at 1298h..12A4h and atomically adds ceil(n/64) at 1668h. The sum of those terms cannot exceed the patch capacity. The indirect arguments come from main+38h, offset zero. The generation job buffer at main+28h, offset 20h serves CS2907 instead.

The world71t mounted Vulkan fixture caught explicit LOD gathers in both CS2908 and CS2909. 077Ch..07ECh and 1050h..10C0h choose an integral mip. Both stages now use the hash-pinned portable red gather with the original border sampler. The world71u fixture built both variants. The normal boot recorded the second CS2902 reset, then identified five unresolved dictionary views, two R32_UINT reads and a secondary table with 496-byte records. The 133Ch load reaches +1E0h within a record. Reuse the published dictionary texture, auxiliary record and token with the upload lease. Snapshot both CPU tables through their live generation and bind the actual typed images. World71v prepared the CS2909 bindings but stopped before dispatch on an untracked RGBA8 sample. The postboot report matched both resets and the direct and indirect generation commands at epoch 1285.

World71w passed 577 integrated tests and the mounted Vulkan pipeline fixture. 116 census tests passed. The staged boundary has 2,414 uncovered sites into 428 entries. Normal startup played 450 movie frames. The verified archive receipt pairs CS2902, CS2906, CS2907 and the second CS2902 at epoch 1272, slot 0, generation 423 on primary 0xff24e7c8d0. CS2909 passed descriptor preparation and indirect validation. Three local textures were tracked and the five dictionary reads used the immutable upload path. Two additional global reads have no producer proof. B135 at USER0+480h is 768 by 768 RGBA8 UNORM, backing 102F117500 generation 6135. B56 at USER0+900h is 1536 by 1536 R16 UNORM, backing 102FC84680 generation 6140. Neither had a default identity, initial upload, CPU lock receipt, pending first init or eligible explicit creation clear. See line 13063 of the local stderr log. Trace their slot publications to the original writers before dispatch. The cull was not recorded and there is no GPU completion evidence.

Static continuation after the color target operation includes BF69280, projection dimensions from BF63DA0 at 06512869, depth BF63DB8 and the BF63D98 and D6FABE0 color pair. Slot +88h at 065143DD leads to 062D9FD0. Check the conditional path at 062DA24B and the selected technique before assuming the indirect draw at 062DA439 runs.

### world72a Water atlas samples and cull recording

[Canonical atlas sites](world72a-names.tsv) join the two water slots to their item callers. Type 62 already invokes 02499A20 at 06F68D86. The native type 17 route now restores the parity-selected call at 0249A76C before surface reset. The shared mip item retains mounted sampled views across deferred dispatch while leaving existing native records alone. This is shared volume atlas work despite the older hair thunk name.

Normal boot recorded CS2882 with BC6H and CS2884 with BC7. The earlier compute-item refusal was absent. Frame owner 1 epoch 1207 slot 1 generation 401 recorded reset, CS2906, CS2907, cull reset and CS2909 on the same command buffer for 516 patches, capacity 152000. The consumer accepted the images. First-per-stage logs do not establish which individual tile wrote each generation. Recording stops before the post-cull attachments at 0651271A. No submission or visible result is claimed.

The staged PE census walked 1969 roots with 2414 uncovered edges. The shell tail was rerun on the same stage after an in-place test filter edit interrupted parsing. Integrated tests passed 579 plus the wet GPU fixture. Six focused tests passed. The post-boot contract receipt verified. Canonical reopen verified 12 renames and 15 comments, seven pseudo-C bodies refreshed, eight pool copies refreshed and Zword synchronized.

### world72c Water scene attachments and raster selection

[Post-cull names](world72b-names.tsv) cover both factories and the consumer. At 0651278A prepare the BF69278 unsigned color target. Declare its BF69280 alias, publish the size from the selected BF63DA0 mip through stock 013603F0 and retain both following conditional read declarations. Prepare the separate BF63DB8 D32 depth target before selecting the next color pair. BF69CC0 remains a distinct D16 target. The two native clears retain each keyed lease and use attachment layouts and store operations.

World72b stopped on the color declaration 9Dh. The original 01989694 and 01989A08 calls supply 9Dh and 9Eh respectively. Both now order prior resource use through the existing access tracker. The native attachment operation supplies the layout and write dependency. World72c normal startup recorded the CS2909 chain and both 2560 by 1440 attachment clears at epoch 1177 slot 1 generation 391. This does not prove submission or completion.

At 065143DD slot 88h resolved to 062D9FD0. Both queued counts were zero before the callback and 516 patches were present. B3D3963 selected technique 4, mounted WMG_RasterizeHW passes 11 through 17. The next owner must preserve 062DA003, the alias accesses and 062DA23A before rechecking the counts. The zero sum path reads variation receiver+F0h, selects the pass at 062DA3D5 or 062DA3E6 and uses the indirect buffer at receiver+D0h. The nonzero path continues at 062DA5C8. Neither draw was executed. Inspect compressed MRT0 format 7 mask 3 across all four pixel programs, the zero-mask termination and vertex address bounds in variations zero and one.

Both staged runs had a pre-boot boundary census. The strict world72c audit used the world72a offline mounted and route reports with the new PE and logs for all three boots. It found 2414 uncovered edges for 1969 roots. Three keyed depth tests, 214 main-view tests (one ignored) and twelve resource access tests passed. Reopen verified 11 names and comments, 25 pseudo-C bodies, eight refreshed copies and Zword revision 54.

## world72f Water raster shader family

065143DD invokes 062D9FD0. On the observed empty queue path the native callback publishes the grid, both 85h declarations, C12 alias and 062CF030 camera constants with ECX zero. 062DA23A processes the queue before the C3 release. The other queue path requires its own draw owner. With patches present, 062DA2A0 publishes four rotating inputs. 062DA2F4 takes the sampled view from [receiver+B0h]+28h. 062DA39C declares the arguments through D8h. 062DA3A1 selects receiver+F0h and BF63DF8[variation]. 0197A7F0 and 011DE090 are the configured and default arms. Both converge at primitive code 5 and 062DA439 calls 0006B7D0 with the D0h argument root at offset zero. The native preparation checks the 96-byte argument generation and both colors plus depth. It still refuses before issuing the draw.

Mounted main effect 850, technique 4, passes 11 through 17 select VS6763 through VS6769 and PS6826 through PS6829. The host enables the packed unsigned export only with verified R16_UINT and R16G16_SFLOAT colors. A zero-component final export can still update pixel coverage. The generic archive audit lacks these attachment identities and may retain its refusal.

VS6763 and VS6764 require the bounded PC-relative table, NGG loop entry proof and removal of provably dead VCC updates. The scalar-loaded divisor extracted at 54D4h or 56F4h survives narrowing and exact EXEC restoration across a counted loop. Prove that invariant for the direct and reciprocal first-lane reads. GETPC at 338h or 4E4h has no SGPR input. Treating its encoding byte as an input falsely consumed descriptor words from the preceding load as numeric values.

The strict mounted fixture emitted seven VS and seven PS modules. All passed spirv-val for Vulkan 1.3. All 339 sv-shader library tests passed. This checks individual modules only. The [canonical evidence](world72d-names.tsv) has 16 verified renames and 17 comments, 19 regenerated pseudo-C bodies and eight refreshed query copies.

### world72f Selected water raster pass

Normal startup after the staged census reached movie frame 450, then 062D9FD0 selected variation 1, pass 12, VS6764 and PS6826. The 96-byte indirect arguments at offset zero and R16_UINT, R16G16_SFLOAT and D32_SFLOAT attachment identities resolved. Both modules relocated. The planner reported 56 bindings across 47 vertex and 16 pixel descriptors, no loose value dwords, a shared runtime sampled D2 bank plus counts, and seven buffer stride claims. Config was non-null and the three observed state bytes were 0,16,0. These bytes alone do not prove the configured state.

Joining the referenced descriptor paths to the logged slot table identified two null table inputs. USER2+F0h A146 is used at VS+532Ch and PS+58h. Check the first rotating 800h child via semantic 6E8725E4. USER4+50h A286 at PS+28h needs the selected 120h projection row via 314B8C17. Revalidate selection and generations for this callback before using the existing owners. Other populated slots still require native resource checks. The draw refused at preparation. No submission, completion or visible result is claimed.

The staged audit counted 2414 uncovered edges. The sealed post-boot audit is target/world72f/archive/verified.json. Relative to world72c, 12 additional main primary and 212 fragment pass probes lowered with zero previously successful generic pass probes lost. Model planning rose from 4055 to 4139 and proxy planning from 513 to 516 of 20749 each. 590 integrated tests, one device fixture and 115 census tests passed.

### world72i Water raster resource acquisition

World72g selected main effect 850 pass 12 after intro frame 450. The callback kept the actual CS2909 output through the 8-byte R32G32_UINT sampled pair and its writer generation. VS6763 and VS6764 require unsigned texel loads at USER4+0. Retain the mounted program hashes with that specialization. Null A146 resolved from the current rotating 800h child and A286 from the selected 120h projection row. Non-pending F4 and F6 use backing address +18h, through byte 57h and 28Fh respectively. The 18 remaining errors comprised 17 sampled records and D375.

World72h added the mounted dictionary auxiliary/token lookup and live placed views, including the R32_UINT atomic image. It retained one error at B412. The image was a sampled depth plane. World72i permits a single depth aspect on a compatible sampled depth format. The storage and attachment paths retain their color requirement. All 45 slot-backed bindings resolved in the normal boot, comprising 36 native resources, eight placements and the culled pair view. VS strides were 8, 84, 16, 32, 496 and PS strides were 84, 32. This is acquisition only. Do not equate this with descriptor writes or GPU completion.

The A1159 row index comes from work words at receiver+50h under the same frame and count. VS6764 +56C/+5A0 and PS6826 +304/+310 select low 20 bits at row+44h with FFFFFh absent. A1167 holds eight u32 neighbors (FFFFFFFFh absent). Include one hop when remapping the T32 indices, using the same snapshot uploaded to Vulkan. The observed 516 rows had no nonzero texture IDs. Preserve the existing no-texture sentinel at slot zero and its count contract. A populated bank still needs live proof.

All three staged boots ran the boundary census first. World72g ran 590 integrated tests and a Vulkan fixture. World72h and world72i reuse the unchanged world72g offline shader probes with independent staged scans and runtime logs. Nine focused host tests passed. The first refusal remains 062DA439 before graphics descriptor writes and recording. Complete the paired runtime bank/count bindings, fixed state, barriers and indirect recording. Verify actual submitted work and the cleanup continuations separately.

### world72k Water pipeline and depth writer

World72j and world72k staged the Rust host and ran the stock and staged boundary walks before normal Kyty startup. Both walks used 1,971 roots and left 2,414 direct edges uncovered. Each boot decoded 450 movie frames. The offline archive probes came from the fresh world72i-rescan. These tests do not establish presentation of the world.

At 0650E8BB the engine publishes the configuration selected by 025263C0 for variation 1. 062DA3D5 passes that record to 0197A7F0. The water owner uses its three registry IDs, triangle strip topology, two colors and D32 depth. World72j refused the broadcast alpha equation on the integer target. World72k preserves the original write masks, stores integer IDs directly and applies the equation to the floating-point surface. Both runtime banks had just their null sentinel. The count upload, layouts, immutable samplers, set pool, argument slice and resource leases are owned by the recording. The new draw path uses one non-indexed indirect command at offset zero. World72k reached input transitions after pipeline and set creation. It did not issue this draw. The secondary list gate, C3 release and frame invalidation were added after that boot and remain unobserved.

World72k line 11239 reports the missing tracked R32_SFLOAT image. The same stream at line 157 identifies the only matching creation at PE RVA 042486AA, ELF VA 042386AA, 2560x1440, format 29h, usage 88h. Line 11203 reports skipped job 82 thunk 0315CB70. The facade covers the wet update only. These are leads. A recycled handle cannot certify content. The [existing scene13 contract](../../../crates/skylinevice-arena-host/src/post/native_lighting/contracts/reveal-native-index.md) links primary C042D08 to writable BF1A430. The mounted effect 44, technique 1, variation 5, pass 14 CS280 has 22 reflected bindings. Binding 10 is the writable D2 float at USER[2]+130h. The engine selects the pass at 0315E5DC or 0315F11A and binds this companion at 0315E956 or 0315F497. Check phase+5E00h bit 40h from 0315CBD1 and 0315DF3E independently of job flags. Zword returned partial analysis for 0315CB80. Direct ELF instructions and existing producer evidence supply those sites.

Next implement the selected depth operation in job 82 with its original ordering and visibility. Follow native_lighting record::Kernel::DepthPrefix(5), PreparedLighting::scene13_write and the startup_scene_registry lease. Check all 22 inputs and outputs, generation and consumer range before claiming the write. A creation clear cannot replace classification.

The [seven new names](world72k-names.tsv) passed [canonical reopen verification](world72k-verify.tsv). All eight affected Hex-Rays bodies regenerated under `target/pseudoc` without fallbacks. The expanded `image_gaps.tsv` joins line 11239 to creation line 157 and the earlier job skip while leaving content unknown. The world72k coverage receipt passed after this addition.

### world72l Depth inputs and coverage windows

Normal Kyty startup with the staged PE and boundary walk in `target/world72l` reached the menu, intro and world loading path. The boot reported 450 Bink frames and 434 effects served. The last main-view failure was water's missing tracked R32_SFLOAT writer. The scanner can now relate that failure to a partial upstream acquisition without giving it GPU credit.

Job 82 selected the secondary context and requested 160 × 90 × 1 groups. The existing named selector and scene output sites in the world72k IDA batch identify the main member, effect 44, technique 1, variation 5, pass 14. The mounted stage `5-280` is `deferred_tiled:CS_DepthProcessingHBO_509d59dc_Wrapped`. Its 8,608 code bytes start at archive offset 149721565 and hash to `c3af73dcc413342702f5fa8cbd431067710941cd32d304a9794fb95ed0703850`. The ISA scan claimed 1,384 instructions in 107 blocks covering 7,800 bytes, with an 808-byte tail. Zword's view of RenderFrameLightingAndWeatheringTail is partial. Use the existing named pseudo-C and the mounted reflection together.

| Binding indices | Live evidence from the job 82 diagnostic |
| --- | --- |
| 0, 8, 10, 11, 13–16, 19 | Nine acquired resources. Binding 10 names the same image later refused by water. No write occurred. |
| 1–7, 9, 17 | Empty B10, B8, B176, B479, A146, A286, A144, C15 and F17 publications. Binding 9 also needs buffer_stride_9. |
| 12, 18 | D170 lacked a native view owner. B656 was an unowned record. |
| 20, 21 | Embedded samplers, outside the dynamic acquisition list. |

Follow the inherited table publications, weathering reset and C12 output ownership before enabling command recording. Preserve exact mip leases through retirement. The access helper has a subresource test and is not on the active dispatch path. This build prepares the pipeline and reports acquisition errors together. CS280 did not dispatch, submit or complete. No new ELF identity was inferred from a runtime handle.

The [coverage workflow](../../howto/shader-coverage.md) uses the world72i mounted probe tables with a fresh raw RPF comparison, current staged census and all available world70za through world72l logs. The omitted world70zb–world70zf and world70zh logs are now included. The scan covers 29,912 passes, 52,747 stage references and 272,306 reflected descriptor occurrences. The 28,195 refused references have unknown resource sets. Staged direct closure retains 17,203 unresolved sites. These counts describe the checked files and leave execution evidence open.

Strict receipt verification passed for 58 boots, 58 companion streams and 779,827 lines. The scan indexed 2,307 job events and 104 missing-writer mentions. Only two mentions named an unambiguous local CS number. Of 4,957 compute tokens, one carried the paired diagnostic lists. The remaining 4,956 stay searchable without slot credit. All 29,912 passes still lack a correlated submission and completion in this report. The census suite passed 156 tests. Five depth tests and four scene retirement tests passed, including RTX 5080 retirement.

### world72m Reset and frame resources

The normal staged boot reached 450 Bink frames and served 437 effects. The boundary census and strict archive receipt are under `target/world72m`. The current log shows the job 82 weathering reset recorded on the active primary. Three additional CS280 buffers resolved on the selected worker. A146 used the rotating 0x800 child, A286 uploaded the selected 0x120 projection row, and A144 uploaded the selected 0x7FC frame row. Twelve acquired, eight missing and one missing stride. The water input remained unwritten.

The [IDA batch](world72m-names.tsv) and [verification](world72m-verify.tsv) correct the interpretation of 0252FC30. Its historical name is retained. It looks up a texture in a dictionary and walks parents. The separate semantic lookup at 0252F672 assigns hash 3AD00504 to B656. Stock selects the existing opaque black default only when the dictionary lookup returns null. Six pseudo-C functions were regenerated and verified. The focused run passed 17 Rust tests including RTX retirement.

### world72n Worker projection and writable mip publication

The staged continuation at 04238853 reconstructs R14, then 0423885A stores RAX to BF1A448. The installer used to leave the publication array address in RAX, overwriting the mip-one view. The new handoff loads the third token into RAX and lets stock publish it. The staged regression test and live D169 and D170 now agree on distinct mip ranges of a single image.

Normal startup reached 450 intro frames and served 444 effects. The selected lane projection F17, mounted BC1 weathering texture B656, B8 and B176 depth views and mip-one output resolved. Seventeen of twenty dynamic CS280 resources acquired. Two frame color entries had null guest descriptors and the temporal grid was R8_UINT against a generic float declaration. The shader requires its captured stride of one byte. No CS280 dispatch. Water still refused the missing scene13 writer.

The strict receipt in `target/world72n` includes 60 local boots. The focused run passed 23 Rust tests and the staged mip test. The [IDA annotations](world72n-names.tsv) and [verification](world72n-verify.tsv) cover the camera, frame cells, grid bank and mip continuation. Regenerated 28 pseudo-C listings from the verified database.

### world72o Depth dispatch and water raster

The keyed frame views AA0028 and BB0028 resolve as sRGB and UNORM for the active slot and generation. Main effect 44, technique 1, variation 5, pass 14 selects CS280. Bindings 9, 15 and 16 need unsigned storage for C15, D162 and D159. The mounted test also checks the adjacent float view. The installer test verified mip publication on the staged PE.

The normal boot after the staged census recorded weathering reset, CS280 [160, 90, 1] and main effect 850 pass 12 VS6764 PS6826 at 2560 × 1440 in that order. See target/ps5-kyty-world72o.log.err lines 10488, 10489 and 10529. Owner 1, epoch 1210, slot 1 and generation 403 agree. Water returned through 06514466 with 516 patches. The log shows command recording only. Main-view T0 then refused row 19 at ActivateViewportForRender_195B800 with later passes registered. Recover the temporary camera activation, water callback and restoration together.

The generic PS6826 export still refuses at +0x1278. Keep the specialized recording evidence independent. The unallowlisted boundary at 011DE090 remains open.

### world72p Water viewport activation

Row 19 now binds rotating row 22 through 01208090, snaps the camera to the quarter-unit grid and derives its orthographic transform before publication. The staged 019678A0 CPU prefix differs only at the translated TLS load. A private camera exits at 01967AFB before console work. Native activation publishes the derived camera, then restores the previous TLS camera and axis on callback failure. The post-call whole-resource declaration is conditional on the three stock tests at 0369F4E7.

The 0195C05E and 0195C53D calls use A34E100 slot +90h to reach 062DC700. Mode 3 selects the camera-delta constants and both list branches. See [names](world72p-names.tsv) and [verification](world72p-verify.tsv). The world72p boot recorded pass 12 in epoch 1243, slot 1, generation 414. Lines 11276 and 11277 show three grid reads, a keyed color attachment, 516 optional items and zero queued items. The refusal precedes the optional draw. The callback has no submission or completion receipt.

At 062DC9F3 the optional variation is 3 times mode, hence 9. The main catalog candidate is water_micro_geom_renderer technique 5 variation 9, pass 27 VS6779 PS6836. Verify B3D3964 and the runtime pass link. The generic pixel probe refuses mixed interpolation at +70h. The four rotating resources use 062CED50 before 062CFC70 draws four vertices per item. The mode 10 queued branch is empty on this boot. Neither the empty queue nor successful camera activation provides a valid color result.

### world72q Orthographic water stage linkage

Main-view range 68 selected the 516-item optional list again. The native route linked effect 850 technique 5 variation 9 to pass 27. VS6779 reads consecutive 0x54-byte rows, PS6836 follows the low 20 bits of +44h to a 0x20-byte neighbor group unless the index is FFFFFh. The third table uses 0x1F0-byte rows. Only the pixel stage reads the dynamic texture bank. VS and PS need separate smooth and flat locations for semantic zero. The normal boot got through acquisition and stopped at the binder's scalar restriction. The frame graph separately logged missing native access ownership for the backing. Check the actual attachment transition even if a keyed view exists.

Of the 15 mounted orthographic variations, 11 linked pairs passed SPIR-V structure checks. Variation 0 still needs an aligned code-relative VMEM range. Variations 6 through 8 lack a Wave64 lane proof. The mounted regression retains these explicit failures and rejects new ones. The archive's generic single-stage score remains independent. See [names](world72q-names.tsv) and [verification](world72q-verify.tsv).

#### Manual pseudo-C for the main-view caller

The full 0369E590 function still has a Hex-Rays header-only fallback after a second export. This bounded reconstruction covers the ordinary branch at 0369F423..0369F558 and the list calls below it. Weak instrumentation branches and renderer context bookkeeping are omitted.

```c
SelectRange(ctx, 68);
FlushRenderPhaseFrameConstants(ctx);
origin = floor(4 * waterParameters->xy - 128) * 0.25f;
config = copy40(0x0BF692D8);
ActivateViewportForRender_195B800(1.0f / 64, &MainViewWaterGridColorView,
    3, SelectWaterViewportMaterialThunk, &config, origin, -10, 100);
if (mode == 1 && (flags & 1) && weight < 1 && registered(view->backing))
    RecordResourceAccessBookkeeping(ctx, 0, view->backing, WHOLE, 0x83);

// WaterGridTileSamplePass, called via WaterGridViewportDispatchSlot
if (mode != 0) PublishRiverGridInputsOrDeclareRanges(1);
PublishWaterGridCameraDeltaConstants(activeCamera, sourceCamera);
if (optionalEnabled && receiver->optionalCount) {
    PublishOptionalWaterRotatingInputs(&receiver->optionalList, shared);
    BindWaterPass(WaterOptionalRasterTechniqueSelector, 3 * mode, config.override);
    uint32_t firstRow = 0;
    WaterScalarRangeWriter(ctx, &firstRow, 1, 0);
    ApplyRetailRectanglePassAndDrawState(ctx, 4, receiver->optionalCount, 0);
}
if (queuedEnabled)
    RenderQueuedWaterSceneItemsForMode(3 * mode + 1, &receiver->queue, callback);
ReleaseGridConstants(ctx);
```

### world72r Water grid draw recorded

The optional caller clears R8D at 062DCA06. The callee saves it at 062CFCAF and publishes that one dword through 00920E20 at 062CFD83. The linked scalar window is USER6 length one. VS6779 adds s14 at +40h to the instance ID. Keep this push separate from the vertex stride at dword seven. The binder test uses a nonzero scalar to catch accidental defaulting, then checks that omitting it fails.

The staged PE census still lists 011DE090 and 0260EEA0 as pending. The live path uses the engine pass link. The normal boot logged 450 Bink frames and 401 served effects. The first four recording markers in the selected frame are at target/ps5-kyty-world72r.log.err lines 11910, 11911, 11949 and 11956. Main effect 850 passes 12 and 27 recorded on command 0xff24efc8d0 in epoch 1254, slot 0, generation 419. Pass 27 drew four vertices per instance for 516 instances into a 256 × 256 R16_UNORM attachment. The strict archive receipt includes all four markers. No submission, completion or visible 3D result has been demonstrated.

Line 11957 stops in MV-06 at 019850A0, legacy intensity 0.01. The positive-intensity prelude includes a dictionary texture lookup, then the +78h byte controls entry into the child body. Check the actual child count, latch and scalar gates before selecting draws. The generic refusal lists possible work, not the observed draw count. The detached legacy plan still needs the mandatory rectangle identified in world72s. PreparedLegacy requires real producer leases and refuses a selected tail fullscreen operation. The two water branches and temporal buffers need downstream verification as the frame advances. The guest fault after the native refusal remains separate from the initial stop.

### world72s Lighting ripple producers

The normal boot reached MV-06 row 20 after the orthographic water draw. The positive-intensity prelude binds dictionary texture hash 3472EF9E and publishes 48 bytes of settings. The body selected first and third, no tail, and zero items for all three streams. The three guest color view pointers at child +7FE8, +8028 and +8030 were null. This does not establish that the backing images are absent. No ripple submission or completion was observed.

Mounted main effect 42 selected passes 0 through 4. All ten extracted payloads matched the archive and local disassembly was inspected. PS295 samples an image. PS299 exports packed 38003800 and 00003C00. The second stream is followed by the rectangle at 019860A4 even when empty. The optional third stream precedes mip generation for +8028. The live path checks resources and prepares streams. Raster, mip recording and tail ownership remain open.

The staged boundary census and strict 65-boot audit reused world72n probe tables. Both mounted databases reconcile 29,912 passes, 52,747 references and 18,272 stages. The new reviewed map links five passes and exposes 29,907 unmapped in this report. One preflight produced seven expected operations. See [scan design](../../design/renderer-coverage.md), [names](world72s-names.tsv) and [verification](world72s-verify.tsv).

### world72t Native ripple bank and border geometry

The null guest fields are intentional. The installed 03868434 producer publishes the three images in the deferred lighting registry under the title and child addresses. The stock initializer at 03868280 has partial Zword output (graph 1c644787903bcffc45439c9045986a0e0c8cf5160f7a16e483c6938169515466, artifact 752b29e06a082f73875a2175fe8bfb9342d6b833ba20cc3d9e2f1deb11c97913). The later sampled reader at 0093FBD8 uses this same bank. Acquire the base attachment and sampled chain under one registry lock. Both views must hold the same generation by lease. Never mix a guest wrapper with a native bank.

The clear is one operation with four rect-list primitives. At 01985EB8 the count is twelve and the stride is 24. Four cursor increments of 72 bytes precede 019860A4. VS148 reads XY and remaps it to clip coordinates. Each strip spans 1/256 of the width or height. Expand each A,B,C to A,B,C,A,C,A+C-B for Vulkan. Preserve the edge overlaps. See [names](world72t-names.tsv) and [fresh reopen](world72t-verify.tsv).

The normal boot used staged PE SHA-256 a3625325712ad57c9c8c8894b0cda6ca36e50c099b1f10fe4d65ebfaa930fe33. The census still flags 011DE090 and 0260EEA0. The boot logged 450 Bink frames and 393 effects. Water pass 27 recorded 516 instances at epoch 1181. MV-06 acquired RGBA8 512², RG8 1024² and R8 1024² with 6, 6 and 1 levels. Two items selected VS146 and PS297 on the second stream, producing twelve item vertices. The border upload contained 24 vertices. Recording stopped before wind, items, border or mips. No ripple submission or visibility is claimed.

The next binding is separate from the settings dictionary. At 019855C7 wind takes the low qwords at child+80A0 and +8058, preserving child+10 through +1F. The 32-byte publication uses child+20. At 0198561E the texture semantic at child+7FF0 selects the record via child+8038 and +28. At 0198750B the item path replaces the low vector with [D79BF64], child+8058 times 0.25, settings+B0 times child+8060 and zero. Verify the actual link for PS295 and PS297 before requiring either resource in the draw.

### world72u Linked ripple passes and native draw recording

Normal startup loaded arena DLL 565def88a1a2d8b796c38f2d664030579113658dcab40cfeb745b06d1d43a5b5 with the world72t PE. The staged boundary census retained pending 011DE090 and 0260EEA0. The boot logged 450 Bink frames and 448 effects. Water pass 27 recorded 516 instances at epoch 1152. Row 20 reached first and third active, tail disabled and 18 items in the second stream. Wind, second and rectangle all reported absent guest state. No ripple draw was recorded. The strict 67-boot receipt passed with the existing world72n probe tables.

All five mounted graphics pairs lower together and pass structural SPIR-V checks. VS145 consumes three then four components, VS146 consumes two four-component attributes and VS147 adds the scalar at byte 32. VS148 reads XY in the immediate 24-byte layout. The direct Vulkan path acquires per-draw descriptors and keeps the selected base mip separate from the sampled chain. Child publications update the low and high vectors separately. The second transform is restored after mip generation. See [names](world72u-names.tsv) and [verification](world72u-verify.tsv).

The stock builder at 02529A60 writes five configuration pointers. Its partial Zword result uses graph d7e29b8f74b2af1961bce7bd5d23341f4cec272720c9356f97a4b0ae763ab66b and artifact 327bd62cf989e6f56ec30e881106c5f9c287dfced9d8efcdd7c0a0bcf1c54841. Original instructions confirm stores at 02529B7E, 02529BB9, 02529C06, 02529C5D and 02529CBA. The installed startup path captures stage 2 in startup_deferred_cpu_recipes.rs under each slot address. Query that owner before looking for a guest configuration.

### world72v Native deferred recipes

The normal boot used the same staged PE with arena DLL 84c7b0c8e51621e7ac7b5d46edca215549c85e74ca6549c5fe8156c2f2ee1c83. The boundary census retained the two pending sites. After 450 Bink frames and 451 effects, the grid draw recorded at epoch 1188. All item lists were empty. The mandatory border packet prepared successfully. PS295 resolved its constant but slot B1291 at USER2+0 held record 10A1603DA20, outside the generic descriptor resolver. The batch stopped before recording. This run did not exercise the foot item pipeline. See [names](world72v-names.tsv) and [verification](world72v-verify.tsv).

The original call at 0386843E passes A8744D78 to FindWaterSceneDictionaryTextureByHash and 03868443 stores the returned texture at child+8038. Zword returned partial graph 0a68900a9a9c655b61d2d8ce498b532638da8fb9a028215316b102972edd95b4 and artifact f4d4e9c1e3bb2ab8723cb6fc765c51147f930eb3640d6b6d0d0c2265a8addc14. The native mounted dictionary resolver checks the texture, record and view token together and retains the published image generation. Preserve its mip range and float sampling contract.

### world72x Ripple draws recorded before cascades

World72w timed out after 450 Bink frames and 436 effects before the grid marker. World72x repeated the boundary census and normal boot on the identical PE and arena DLL 466ca1c8d3bbd32a0446591a86e08aad28d39e412601b053fb41d3fc2f1ed1e1 with a 320 second limit. Both censuses retain pending 011DE090 and 0260EEA0. The repeat logged 450 Bink frames and 430 effects. The wind resolver verified the actual record in the selected texture, then acquired its published float 2D view and generation lease. See [names](world72w-names.tsv) and [fresh verification](world72w-verify.tsv).

The grid and ripple markers share frame owner 1, epoch 1154, slot 2, generation 384 and primary 0xff24f538d0. The first and third arms were selected and all three lists were empty. The wind triangle and four border strips recorded in two draws. Five linear blits built each of two six-level chains. The expected draw and blit counts match. An actual item draw, selected tail, submission, completion, final pixels and downstream sampling are still unverified.

The first subsequent refusal is MV-07 row 34, RenderCascadeShadowPrepass at 0644F760. The partial Zword result uses graph a02a4474c3dc23093a4e5554fe4c079de9b6131212ad80e5c9b1d669db3bf1c0 and artifact 8b1e3a6357346041268eb18f68adf0841f8f241135e238ef97716dccf2f37454. The live refusal occurs before reading the color cells. Stock tests both at 0644F7C5..0644F7E3 before selecting depth, so the enable byte alone cannot establish that the consumer needs targets. Inspect the two standalone color publications at 02F2DE3A and 02F2DE83, the depth owner and any pending clears together. Per-cascade work uses the pass list at 000AF2A0. Keep shadow phase geometry separate.

The grouped main-view plan enters MV-06 only once. The original arms each call 019850A0, 0633AA60 and 0633B210 in order. The latter two weathering operations have no independent execution evidence from the ripple marker. Preserve the alternate arm and the 0633AA86 disabled publication to 0B3F55C0 when integrating the existing weathering owners. The main-view report lists both arms separately.

### world72y cascade target acquisition

The stage gate and boundary census passed for arena SHA-256 `53452ab6487d56b5869d021248ad9ffaaa4197e9d0f560184e82b0d99d58457c`. Normal startup in `target/ps5-kyty-world72y.log.err` recorded the previously unobserved nonempty ripple path. At epoch 1252 slot 1 generation 417 command 0xff24ee00d0, seven items yielded 42 vertices in the second list. The total was three draws and ten blits. The tail did not run. Recording stopped before submission.

At row 34, view 0x102dd43600 selected the 0644F7A8 synchronization call. The dispatch enable at 0CDC79E0 was one. The later TLS and scheduling decisions are unresolved. Even the direct path at 082125B3 uses the current recording context. Preserve this dependency ahead of the view enable test. With the wait still open, the native path inspects independent inputs without issuing transitions or using a stale command buffer.

| Cell | Wrapper | Backing | Resolution |
| --- | --- | --- | --- |
| 0BE85BD0 | 1018603A30 | 10185C5400 | A1R5G5B5_UNORM_PACK16 color |
| 0BE85BD8 | 1018603E60 | 10185C5480 | R16_UNORM color |
| 0BE85BE0 | 1018604370 | 10185C5500 | No native attachment resolved |

The partial Zword graph and artifact for 0644F760 match world72x. The original factory call at 02F2DEE7 supplies engine format 37h, flags 48h to 0386A690. Check backing creation and publication separately from the depth view returned through 0386A89A. An unresolved attachment does not distinguish failure of creation, token publication or lookup. Neither pending clears nor shared bindings nor cascade lists were recorded. The weathering inspection was added after the staged DLL compiled. Its tests ran, but this boot contains no weathering snapshot.

### world72za cascade dependency enumeration

Normal world72z and world72za boots used arena SHA-256 `ac580a63d5174ba255f60031c265f7536175ad202499d8600b7e261d7977921f`. Both ran the boundary census first. The first boot hit the staged UD2 at 001FD28E. This is a CPU visitor over the reconstruction depth alias 0D6FABB8 and the deferred wrapper 0D6FABC8. Their producers already publish stock CPU records. Removed the obsolete installer trap, reattached the same DLL, checked the staged loader and compared 001FD130..001FD620 with stock using `test_ps5_scene_depth_records.py --stage target/world72za-stage/retail.exe`. The second boot traversed all three enumerators.

At 08212500, bit 2 in the thread-selected BF6DD20/24 bank, the device flag on the primary path and the dispatch enable choose between ordinary declarations and a ticket wait. Both branches enumerate the same three sets in order. The new visitor invokes the original CPU enumeration through 08212660 with native callbacks. The partial Zword result uses graph `38a7e7203c1ac3e9b516a368e1ba97051f7e1baa562d5cd5663a7873ca95e923` and artifact `d91c8c3633b6f4bf5544f857b7e252383225b2f7d1e39d622cf828fe2f450b36`. The direct branch uses 00123540 semantics. It has no live verification yet.

World72za selected the ticket arm with a **null** ticket at [[0CDC79D0]+8]. Counts by (kind, flag) were (1,0) 29, (1,1) 23, (5,0) 36, (6,0) 4 and (7,1) 2. Of 94 visits, 61 filtered out before native declaration. No paired callbacks fired. No queued declaration or wait is credited. Stock 011F3230 installs 00220730, reads ticket+50h and orders against the frame epoch. Reconcile the producer before implementing that wait. In particular inspect 08210420 from 0369F8CD and its alternate tail callers at 011F3BBE and 03163F12. The projection at 08212225..082122D8 uses the same three enumerators and ticket. Check 0BDB7AB2 and the auxiliary gate before deciding which caller produced the work. Never substitute the direct route for a missing ticket.

The keyed factory registry resolved the D16_UNORM depth attachment and retained the live view lease alongside the two texfamily colors. The wait still precedes attachment preparation. Both boots selected weathering CS3145 at mip zero with 256 by 256 source and 32 by 32 groups. CS3146 has candidate groups 80 by 45. No dispatch observed. World72za recorded 18 ripple items, 108 vertices, three draws and ten blits on epoch 1171 slot 1 generation 391. No submission of that work.

All 92 targeted tests passed. Seven [named entries](world72z-names.tsv) passed [canonical reopen verification](world72z-verify.tsv). Refreshed 16 pseudo-C bodies with one header-only fallback for 0369E590, eight query copies and Zword revision 63.

### world72zb MainView particle and RT selection

The previous boot entered the cascade pass without evaluating its callers. MainView now evaluates the original branch chain before the camera swap. At 0369F652 and 0369F6A0 the scene index is parity XOR the worker bit, while the later 0369F92F camera gate always uses parity XOR one. At 0369F886 R12B receives the auxiliary predicate, which is inverted at 0369F88F. The earlier async bit no longer occupies that register. Keep the 0369F90C visitor arm separate from the 0644F7A8 call inside the cascade prepass.

The normal run with arena SHA-256 `104738ad4f2ab76cd5b5a1dd7d45ce6680bb2218d6f795a687786f68a3cca82f` selected auxiliary, RT scene, worker, queued and separate flags. Scene flags were A7h and the opposite value was 1A7h. This selects **0369F89D → 064137D0** first. The local 0369F8CD particle call and 0369F90C early visitor are both off. The camera path is selected but has not executed in this boot. The scene count is two, guest cell 0BDB7B38 is zero and six particle items are present. All three inspected particle selectors read zero. Verify publication and the separate caller before attributing these values to an effect.

The previous null ticket at [0CDC79D0]+8 belongs to the particle dependency path. The earlier RT wait uses another identity. 064D4248 registers 41710FF6, kind 2, policy 1, in the second row 180 BVH marker slot. The native registry leaves the guest cell zero by design. Check its active recipe and producer separately. 032367AB reads this slot and 0323681E calls 064056A0 before 032368AB signals the current epoch. The consumer at 0641382D invokes 011F3230 with 06413A20, which forwards to 064056A0. Zword graph `cee2fe926a44799451c4024339d3a43bdcff67b5dc94ef87e6f304f3aa34b392`, artifact `ec64450f9849a9e2438820043f0633f5e427e39cfa2f727203da1df647d68503`. A CPU label registration does not establish a recorded scene or a completed producer. Check both scenes and the subsequent paired resource declarations.

The local particle branch now shares mounted CS1136 validation and the two 32-byte Vulkan fills with the stock wrapper path. Its next independent operation is CS1124, 24 groups and a 64-byte emitter mask. No live reset or begin dispatch is claimed. 08210420 partial Zword graph `5ef4018f9aa326f9a69d098fb66ba99f31b09f9ac7c1a6fb0b8041af25cdc6fd`, artifact `a9be94c209aaa62d62803c17e26f4c5a71ae21ef669ad63235f37810cc482167`.

The stage gate, scene depth and mip checks, boundary census, 97 targeted tests and strict 74-boot audit passed. Epoch 1183 slot 1 generation 394 recorded 16 ripple items, 96 vertices, three draws and ten blits before the RT refusal. No submission of that work. Weathering CS3145 was selected and remains unrecorded. Seven [instruction names](world72zb-names.tsv) passed [canonical verification](world72zb-verify.tsv). Refreshed 08210420 pseudo-C. MainView 0369E590 remains a header-only Hex-Rays fallback. Eight query copies refreshed and Zword synchronized.

### world72zh MainView weathering and RT scene handoff

The normal world72zc boot selected scene zero at 03232D1F with 789 entries.
Job 78 reaches 011E6B30 with the update flag set. Read the +AC queue before
+9C and stop on the shared terminator. For kinds 6, 26 and 27 the drawable
comes from object+8. The old +28 interpretation does not apply here.
In world72zf the filters retained 1,051 items. Direct selection returned 980
sets with 1,160 model entries. These precede material, visibility, geometry
and budget decisions. Job 78 still lacks an executing scene producer.

MV-07 acquired the row 180 marker and both rotating banks (4 and 1 pairs).
The consumer now requires a native scene lease for this frame before declaring
access. The scene registry can record and retain a SceneInput on the upload
queue. No live caller yet supplies that input. Do not equate the marker or
the selected sets with a published acceleration structure.

The world72zd canonical batch verified [16 sites](world72zd-names.tsv) on
reopen. The export and query copies were refreshed and Zword synchronized
at revision 63. MainView 0369E590 has only a header in the refreshed local
pseudo-C. Use the call sites and the individual weathering and RT callees.

After the ripple pass, 0369F586 selects the accumulation pass. world72zd
identified six missing inputs. Frame rows A146/A144 and four mounted samples
now resolve through the existing geometry owners. world72zf recorded CS3145
at 32 by 32 by 1 in epoch 1250, then stopped at the scene lease. The 450 intro
frames and 413 effect requests do not establish world submission.
world72zg stopped earlier on water prewarm. The optional device lookup used
try_lock and returned None on contention. Row 181 now takes the same blocking
lock as pipeline creation and releases it before lowering.

### world72zj Weathering generator publication

The staged PE passed the boundary check, mip publication and depth record
checks. Normal startup played 450 intro frames and served 438 effects.
[Weathering](../ps5-weathering-tiled-generators.md#native-mainview-update-december-13)
recorded the job 82 reset in epoch 1275, slot 0, generation 424. CS3145
recorded 32 by 32 groups, CS3146 recorded 80 by 45, then CS3147 published
the indirect arguments. Neither the 64 tiled draws nor a submission follows
from this receipt. The last confirmed event is CPU command recording.

MV-07 stopped at 064137D0 with the correct marker and five view pairs but
no native RT registry. The selected queue had 1,097 items, 1,021 direct
sets and 1,204 model entries. At 063F6350 the primary list uses the model
mask at +34h against scene +F0h shifted by eight. Keep the optional second
set and the transform index at +33h separate. 06411A80 passes the model,
LOD and material owner to 064060F0. Resolve the real geometry and material
generation there before recording any build. The queue totals are upstream
of those filters. The local log is `target/ps5-kyty-world72zj.log.err`.

### world72zl RT raster inputs

Job 78 now walks the primary model sets selected from the range 41 queues.
[Six named sites](world72zk-names.tsv) were [verified on reopen](world72zk-verify.tsv).
Zword decompilations of 06411A80 and 064060F0 were partial. The ELF and
fresh named pseudo-C establish the following inputs.

* At 063FDC6C the model mask intersects the shifted scene mask. Preserve
  model order and duplicates. The optional transform index at 063FDCEA
  is only used with the corresponding pose table.
* 06406F03 maps each geometry ordinal through the model's u16 slot list.
  The material owner holds the pointer array at +10h. Material class,
  visibility, extra geometry and budget branches still govern final admission.
* 06407704 loads the vertex declaration from the VB root at +40h. The root
  count measures four-byte words. The position count is the declaration
  dword at +138h shifted right ten. Format and stride come from +104h and
  +D0h. The observed 16/8 combination uses the converter's quantized page
  decoder. The 6/12 combination uses bounded float triples.
* 0640779A selects the meshlet bank. The host takes the initialized range
  and allocation lease together, then expands packed 7-bit corners through
  the u16 remap. A placement address is never used as a host data pointer.
  The capture reads the immutable host upload. Device deformation and
  mutable mapped roots require their own producer.

world72zk expanded 1,431,014 triangles in 1,623 meshlet banks. world72zl
checked the actual position counts in a new boot at epoch 1315. From 2,577
candidate draws it decoded 2,217 distinct geometry objects with 3,195,562
positions and 2,210,292 triangles. 1,984 banks used quantized positions and
233 used floats. All passed the range checks. These are local-space inputs
before world transforms. Capture is diagnostic and only runs on the first
observation of each arm. No BLAS, TLAS, submission or presentation follows
from this count. The reset and CS3145 through CS3147 recorded again, then
MV-07 stopped at 064137D0 with the missing scene registry.

### world72zo RT materials and transforms

At epoch 1201 world72zm matched all 1,063,143 triangles in 1,256 banks
against the serialized decoder, including corner order. All 1,599
candidates failed to read their effect row. The native registry keeps
PublishedEffectKeySet empty. As a result 064D2A90 never allocates the
48-byte table at BDCAA98 or writes effect+D14.

The native path uses the pass table owner's mounted FXDB lease and
reproduces the geometry bits from the C98 parameter table. Special
classes take precedence over key tests and modifiers. See the
[verified sites](world72zn-verify.tsv). 063FD04D reconstructs sector
translation after the proxy method. Kinds 6 and 27 select identity
at this step. Final instance placement depends on later branches.

Normal startup world72zo played 450 intro frames and served 395 effects.
Epoch 1235 yielded 1,519 candidate material and base transform pairs,
1,167 banks, 1,614,736 positions and 988,290 triangles. No range or
order errors remained. Of the 1,519 materials, 1,447 had geometry bits
zero, 71 had 0x10 and one had 0x800. This covers the direct drawable
kinds only. Queue kinds 1, 15 and 20 also appeared. The batch is still
sampled once per arm. CS3147 published arguments, then MV-07 stopped
with five view pairs and no native scene registry. Local evidence is
in `target/ps5-kyty-world72zo.log.err`.

### world72zq RT material masks and placements

At 06407155 material +3C must overlap both the upper bits and the
low byte of a single scene mask. Scene +310 gates lane two. The mode
zero caller requires masks F4 and F8. Mode one and two overrides and
the later visibility and budget filters still apply separately.
World72zp matched 2,246 mode zero rows among 2,420 inputs. Eight
requested a second geometry. Keep its different triangle flags.

The base transform alone cannot place kinds 6 and 27. The two sources
at 063FEAB2 feed a 64-byte stride. Read the bounded exclusion bitset
before expanding the records. The engine keeps original ordinals across
holes. 063FF6CF extracts translation from the W components and subtracts
BDB7AD0. 064005F9 passes four vectors to 00193290, which copies them to
a 96-byte instance. The optional transform indexed by geometry +3E
can still change the basis. [Verified names and bytes](world72zq-verify.tsv)
cover both the caller and the append operation. The two 24-bit ID fields
depend on the scene mode, placement ordinal and source object or queue
token. The 35-bit layer set can be overridden and trimmed by capacity.

World72zq epoch 1222 saw 11,301 placement candidates for kinds 6 and 27.
Their primary geometry rows yielded 13,778 placement and geometry pairs
before visibility tests. The 1,334 unique banks held 1,111,187 triangles.
All 1,684 material and base pairs resolved. The original boot checked
placement reads only. The subsequent conversion uses the existing
`rows_from_columns` helper to transpose the basis for Vulkan.
These inputs still need the local visibility mask, distance tests,
per-layer admission, remaining queue kinds and native build publication.

The world72zr boot exercised the Vulkan row conversion at epoch 1223.
Of 861 queue items, 843 entered the direct drawable path. The other
18 were kinds 1, 15 and 20. The direct path yielded 1,626 candidate
geometries in 1,274 banks and 1,510 primary rows. There were 12,710
pre-cull placements from kinds 6 and 27, including five with layer
bits 0 and 1 both set. The 15,187 placement and primary geometry
pairs still precede the engine's final instance filters. No active
scene was recorded. The first refusal in
`target/ps5-kyty-world72zr.log.err` was MV-07 at 064137D0 after the
weathering generator recorded. The staged depth and mip checks passed.

## world72zs to world72zw Vulkan model builds

Job 78 snapshots the selected scene on every update. The renderer owns the
snapshot until MV-07 takes it under the same frame key or the frame ends.
The model loop preserves repeated occurrences. It selects the model pose
through slots 100h and 108h, checks the bone against the table count and
composes its 48-byte transform. Kind 1 bypasses that composition. Its
per-level batches at 063F868E stay separate from the direct model list.
Tagged placement groups must pass the direct source test before admission.

For mode zero, each immutable model layout has one BLAS with ordered
geometry ranges. The layout includes the material and source geometry
identities and the generations and revisions of both input streams.
High-bit meshlet banks require a complete token-to-record mapping and
agreement with raster corners. Serialized triangle order survives conversion.
The second descriptor at 06407A08 has flag 4 and its own hit record. The
model stays unresolved until the flag's effect on primitive selection is
known.

MV-07 records BLAS into the frame command buffer. The upload queue sends
bounded batches to fresh destinations and waits on the oldest timeline
value under pressure. The frame retains the build inputs, scratch and
acceleration structures. Only a complete instance list can finish the
scene on that command buffer and publish a trace lease. Aborting the frame
discards the recorded builds. Submitted uploads alone establish no GPU hits.

| Normal boot | Observed work at MV-07 |
| --- | --- |
| world72zs | CPU conversion produced 676 builds and 939 model bindings. |
| world72zt | The first Vulkan recording reached the 14-build budget and deferred 657. |
| world72zu | Streaming recorded 597 builds with zero deferred. Pose and meshlet errors still rejected 70 model occurrences. |
| world72zv | At epoch 1254 all 1,341 banks decoded. Recorded 545 builds with 827 bindings and 1,076,504 triangles. One model needed the second descriptor. |

Counts vary with streaming. See the corresponding local
`target/ps5-kyty-world72*.log.err` files. In the separate RTX 5080
split-build fixture, a two-copy upload limit exercised backpressure.
The completed trace produced 198 hits and 14,202 misses with zero
synchronization validation errors. The lifecycle and reconstruction GPU
regressions also passed. Logs are under `target/world72zu/`.

Canonical [geometry findings](world72zt-names.tsv) and [pose findings](world72zv-names.tsv)
were checked by fresh reopen ([geometry](world72zt-verify.tsv),
[pose](world72zv-verify.tsv)). The named pseudo-C was regenerated locally.

### Layer budgets and per-level geometry

The [level dispatch and placement sites](world72zw-names.tsv) and the
[layer and child loop](world72zx-names.tsv) passed fresh-open checks
([world72zw](world72zw-verify.tsv), [world72zx](world72zx-verify.tsv)).
The instruction at 064091C2 carries a repeatable role comment.

At world72zx epoch 1140, 896 queue entries produced 1,347 decoded banks,
547 recorded BLAS, 828 bindings and 1,086,581 triangles. Two models
required the secondary descriptor. Four items went to the level batch.
The scene began with 32,768 / 32,768 / 256 / 64 free layer slots.
All 12,704 placement candidates had masks 20h, 40h or 60h depending on
the distance branch. Preserve these alternatives until visibility is known.
00193475 increments two counters per admitted bit. 0019366B clears
only a full layer. Applying these budgets to unculled placements would
change which instances survive, so only the initial capacities are live.

World72zy recorded 533 BLAS. The one level-three request reached five
children with slot 68h at 00D53660. Zword and ELF agree that this
implementation returns false for mode two or a null owner at +18h.
Unknown implementations remain explicit. Child selection still precedes
the type-specific geometry registration at 064126B0.

### Scaleform indexed fills during loading

World72zw reached 450 intro frames, then faulted at 08CF8019 reading
address 124C8h. The saved return was 08D05B56, which identifies the
indexed fill emitter. The same fault was seen in world70b. The material
return 08D05B03 belongs to this emitter frame. The native stream cut
keeps the virtual callbacks and both page tests. With no console context
it returns the cache base index through 08CF8068 for that caller.

At 08D063B2 the native owner reads both dirty constant ranges before the
CPU stores clear them. It uses the fill's own format, vertex byte offset,
index range and material with the shared Vulkan UI draw implementation.
08D063D1 keeps the original iteration and counters. The live-context path
calls 009210C0 with its original return address. The Windows executable
fixture verifies the two branch paths, register preservation, caller
selection and refusal. This does not establish a visible indexed fill.

[Indexed fill and child predicate names](world72zz-names.tsv) passed
[reopen verification](world72zz-verify.tsv). Five named bodies were
regenerated without a fallback. Zword revision 67 includes 00D53660.

World72zz recorded 715 model BLAS and 2,030,785 triangles. World72zaa
reached MV-07, then stopped in the render job dispatcher before the recording
summary. A normal repeat on the same staged image, world72zab, reached
epoch 1218 and decoded 1,959 banks with zero bank errors. It recorded
672 BLAS for 973 model bindings and 1,395,995 triangles with zero deferred.
There were 92 rejected model occurrences. The first requires secondary
geometry. Five level batches selected 27 children (19 type zero, four
type one and four type nine). No TLAS was published. The main-view job
refused the incomplete scene. Neither post-patch boot established a live indexed
fill at 08D063CC. Logs are local under target/ps5-kyty-world72*.log
and the matching .log.err files.

### Corrected world72zaa and world72zab stop attribution

The previous boot summary used target/stage/retail.exe regardless of
the selected plan. In the actual world72zaa-stage image, PC 090FF53CE2
is PE RVA 0FF63CE2. The detour at ELF 08BD23B0 calls
skylinevice_dispatch_render_job at RVA 0FF63681. A return above one
branches at RVA 0FF6368A to the register restore at 0FF63C2C and the
UD2 at the fault PC. The hair guard for 06453E52 has a separate UD2
at RVA 0FF65E0C. The apparent second blocker was a reporting error.
The helper now checks the staged PE digest against the exported plan
and verifies the dispatch call, rejection branch and restore bytes.

### world72zac placement visibility

The live job 78 placement owner now computes the scene radius test and
layer override for each surviving kind 6 and 27 record. It keeps the
original placement ordinal through exclusion. The ordered result indexes
the original Vulkan transform and carries the requested layer bits.
The primary radius comes from scene+394h. Object+125h bit seven selects
the greater of that radius and scene+2F0h. Scene+EAh enables extra
layers above 0.85 times the primary radius squared. Beyond the selected
radius, only mode one with eligible object flags takes the far override.

World72zac epoch 1357 had 11,624 placement records after exclusion.
The radial step retained 42 with layer bits 1, 4,561 with bits 2 and
six with bits 3. These are candidates before final budget admission.
All 1,455 banks decoded. MV-07 recorded 564 BLAS for 820 bindings and
1,137,854 triangles. Eleven model occurrences were rejected. The first
required secondary geometry. Four level batches still needed registration.
The plan-matched dispatcher confirmed the MV-07 refusal.

Zword returned a partial graph for 063FF632. The original instructions,
including the comparison direction and corner cases at equality, were
checked against the ELF and the named pseudo-C. See the [radius sites](world72zac-names.tsv)
and [fresh verification](world72zac-verify.tsv).

The follow-up angular test uses the active scene angle and signed
multiplier selector, or the object-selected override angle. Positive
angles and radii enable the comparison at 063FF68E. Use the larger
reciprocal of the two placement scales with the object radius. The
nested camera tangent stored at stack+228h differs from the original
threshold at +22Ch used by this test. CPU tangent rounding at exact
cutoffs has not been compared against the console math library.

World72zad epoch 1261 had 12,660 placements after exclusion. The
combined thresholds retained 15 with layer bits 1, ten with bits 2
and seven with bits 3. The model builder still processed the original
list. It recorded 652 BLAS for 947 bindings and 1,402,455 triangles,
with zero deferred and 97 rejected occurrences. The first rejection
was secondary meshlet geometry. MV-07 stopped before TLAS and submit.
See [angular sites](world72zad-names.tsv) and [fresh verification](world72zad-verify.tsv).

### world72zaf meshlet winding

World72zae connected placement visibility to actual model preparation.
An empty group skips only that occurrence. A missing group remains an
error. The proxy radius selects near, far or combined masks before the
queue override. Preserve the transition flag separately. [Proxy sites](world72zae-names.tsv)
and [verification](world72zae-verify.tsv) cover both range directions.
At epoch 1143, 656 model occurrences were culled, 300 BLAS recorded,
and 92 occurrences rejected. The first rejection was flag 4.

The second meshlet row at 06407A08 reuses the geometry, material and
opacity. At 013673CB and 013673DF the engine binds main 5-112 and 5-113
from the mounted bvh_build_callbacks effect. At 01364B45 it takes these
slots into locals -790h and -780h. The test at 013659AD selects the
second callback when descriptor bit 2 is set. The actual code extracted
from F:/GTAVIPS5/shaders.rpf and disassembled with sv-shader differs
only in two destination registers before the return at +150h. At +140h
and +148h the CCW callback exchanges v8 and v6, keeping v7. Two further
word differences follow the return and code-end instructions.
[Winding sites](world72zaf-names.tsv) link the engine to those shaders.

The builder now emits the second row immediately after its source,
using SwapFirstAndLast with its own geometry ordinal and unchanged local
primitive order. The descriptor cap applies after expansion. Winding
participates in layout reuse. Epoch 1266 of world72zaf culled 651 model
occurrences. Eight reversed rows reached the unique builds. Job 78
recorded 222 BLAS with 255 bindings, 1,088,638 triangles, zero deferred
builds and zero rejected model occurrences. Counts vary with streaming.
Two level batches remained separate. The loading image was still on
screen at MV-07. No world TLAS, submission or completed frame was observed.

### world72zag level geometry

The level 3 kind 1 path at 063F868E calls 06408B20 with r8d zero.
Queue bit 55 clear selects immediate registration. Otherwise 064090E2
checks live budgets. The alternate branch at 0640AF35 remains separate.
Types 4 through 9 exit this level at 064092AA or 06409554.

After the shared slot 68h predicate, type 0 mode 0 checks the preferred
wrapper at child+28h and fallback at +18h. Use the paired low 22 bits
at +38h and +30h respectively. The rotated stream index uses 503 slots,
with a separate sentinel bit. For a resident wrapper, +18h supplies
the drawable. The child+29Ch override replaces the entire matrix using
unpacked world coordinates. [Registration sites](world72zag-names.tsv)

Type 1 mode 1 uses direct drawable pointers and the E7925A0 index base.
The relocation at 0A38AAD8 points to 07D118D0. Its slot 58h reads the
record count unless the +90h source branch was taken. At 0640C15E
the parent transform and level 0 reach 064126B0. Preserve the child
and group ordinals even when the same model can share a BLAS.
[Type 1 sites](world72zah-names.tsv)

Epoch 1126 of world72zag staged 53 level rows. Its log ended during
MV-07 and did not verify recording. World72zah epoch 1268 selected
nine level batches with both child routes present. Of 3,076 geometry
rows, 92 came from levels. All rows had base matrices and the bank
reader reported zero errors. The model builder retained 22 level
bindings among 472 model bindings. It culled 657 occurrences and
recorded 427 BLAS containing 2,032,372 triangles including 94 reversed
geometry rows. Zero deferred builds and zero rejected model occurrences.
The live output remained loading art at the explicit MV-07 stop.
No world TLAS was published. The four-frame RTX 5080 test used its own
fixture geometry and checked query results separately from the title.
[Verified callback and registration sites](world72zag-verify.tsv)
include the five winding sites and six level-selection sites.

[Fresh type 1 verification](world72zah-verify.tsv) covers the four
sites including the named count getter.

### world72zai placement fade

The shared CPU helper at 0634D940 returns a four-lane vector. Invoke it
during the range 41 input snapshot on the title worker for groups that
need the fade path. The staged helper retains the original CPU code
with the executing base's TLS substitutions. The object stays in the
producer scope. No guest pointers enter the GPU build.

At 063FF174, without a positive proxy radius, object+334h bits 1 or 2
enable both fade curves. The original placement ordinal indexes the
optional half-distance bitset. Square-root refinement, scaled radius
and the two factors precede the layer mask. The comparison rejects a
product below one. Tests cover the lower and upper curves and a bounded
second word of the bitset. [Fade sites](world72zai-names.tsv) and [fresh verification](world72zai-verify.tsv) cover the helper and five instruction sites.

The staged PE passed the depth and mip checks after the boundary census.
Normal boot world72zai at epoch 1244 retained 37 of 12,668 placements
after the implemented tests. These totals do not isolate the effect of
fade or establish full visibility. Of 2,629 geometry rows, 65 came from
the level path. All had base transforms. 28 of 460 bindings came from
level batches. The builder culled 653 occurrences and recorded 417 BLAS
with 93 reversed rows and 1,649,892 triangles, zero deferred and zero
rejected model occurrences. The image still shows loading art. The
MV-07 stop at 064137D0 precedes TLAS publication and submission.
The tagged prepass, remaining visibility and selection branches, final
per-layer order and hit metadata still need to reach the TLAS owner.

### world72zaj tagged placements

The worker TLS rotation and controller gates precede the 256-bit visibility pass for signed objects with the +334 flag. At 063FD9F5 all eight words participate in the group rejection. At 063FDBBB untagged placements bypass the ordinal test. Expanded geometry uses a distinct request at 0640DC20 and still needs its own builder. [Labels](world72zaj-names.tsv) and [reopen](world72zaj-verify.tsv).

Normal boot epoch 1311 selected 928 items, four tagged groups and no expanded requests. MV-07 recorded 197 BLAS for 229 bindings with 1,295,123 triangles and no deferred or rejected builds. The captured window still showed loading art. No scene was submitted. The separate four-frame RTX fixture passed.

### world72zak primary scene instances

Job 78 joins each selected mode-zero occurrence to its immutable BLAS layout. It snapshots direct model matrices or the individual placement rows before handing the frame to MV-07. The scene counters and the layer counters have separate limits. At 001932E5..0019334A a full scene, empty queue layer request or invalid required object ID consumes no slot. At 00193475 a saturated layer loses its bit while the instance remains. A nonzero placement layer override supersedes the queue request. The direct mask starts at 80h for kind 1 and 60h otherwise, followed by queue and token selection. See [verified sites](world72zak-verify.tsv) and [labels](world72zak-names.tsv).

A dense Vulkan custom index addresses retained per-occurrence data. The queue source, placement, child, layout and admitted layers are distinct from the native geometry key. The recording holds both the bottom lease and the finished frame through the existing submit, abort and retirement path. The range 41 dependency consumer at 064137D0 receives a build lease with a count and resources only. Trace access requires the full scene. Per-layer trace views, alternate and expanded geometry, special mask overrides, hit flags and the shader-visible hit table remain separate work. The initial world72zak log ended during the stop message after 182 BLAS, so it does not establish a TLAS result.

### world72zam range 41 and the cascade wait

World72zal recorded a Vulkan TLAS with 119 instances and 101 BLAS. The following scratch declaration failed with raw access kind 1. At [064139F7](world72zam-names.tsv) the original call passes ESI=1 and R8D=83h, so the correct operation orders the compute lane. Both paired sides use lane zero. The [canonical reopen](world72zam-verify.tsv) verified the call site.

World72zam epoch 1256 selected 1,087 queue items. The primary TLAS recorded 475 instances across 459 bindings and 417 BLAS with 2,034,649 triangles. No builds were deferred or rejected. The consumer completed the range declarations, activated the row 32 camera and entered the row 34 cascade prepass. Both colors and the depth image resolved. The frame stopped before world submission. Loading art remained visible.

The worker selected queued and separate work, so row 30 did not build particles inline. At 08212500 the async path selected a zero ticket from the owner at CDC79D0 +8. The enumerators returned 94 inputs, 61 filtered, no pairs. The remaining 33 need the producer dependency. At 011F32E2 the wait consumes ticket+50h. Check the 03163F12 tail call from 0315CB80 and the 011F3BBE call from 011F3A70 alongside the inline 0369F8CD path. Identify the selected producer of 08210420 work, follow its resource visits and signal, then join the same frame at the wait. Keep the direct arm separate. After the wait the 0644F8D1 call selects 0164DB80 via the scheduled shared input key. Compare the existing row 22 shared resource publications before extending the cascade path.

### world72zan queued particle prerender

The normal world72zam boot had both type 82 and the later MainView wait. The staged scheduler dispatches type 82 as 0315CB70. Its native owner stopped after depth and wet work. ELF 03161FB0..03162035 selects the queued particle operation when the scene has RT work, the lane is enabled and separate work is selected. The tail at 03163F12 enters 08210420. The native producer now shares its reset and begin operations with the inline MainView arm. See [verified labels](world72zan-verify.tsv) and [input contracts](world72zan-names.tsv). Zword returned partial graphs 3ac5339831551eac9a700615a39fb990dd9fdd121564d6ad911969fb8dec488d and 5ef4018f9aa326f9a69d098fb66ba99f31b09f9ac7c1a6fb0b8041af25cdc6fd. The original ELF confirmed the branches and offsets.

The 08210BA8 loop selects one list by lane, checks both handle banks, generations, present and pending bits, worker visibility and active slots, then merges repeated slots into 16 dwords. World72zan epoch 1236 selected ten bits and four live output ranges of 16,384, 32, 6,144 and 12,288 bytes. It exposed an image mismatch. The startup bridge passes PE RVA zero. Both particle publishers now add the 0x10000 carrier offset once, matching the reset consumer and placing selectors and semantics in the intended ELF cells.

### world72zao particle compute

The local shaders.rpf member at 0x40000 yielded 18 ptx_prerender pass links and 17 distinct shader programs. The ignored manifest and original program bytes live under target/world72zan/ptx. CS1136 LightModeData_Reset has key 5e171fe9f10e6be4. CS1124 PreRenderBegin has key 3f72902735ae299b and code FNV 742a97c46dc5cd44. The mounted side table at archive offset 0xE2B4297 links seven resources in USER0 at offsets 0 through 60h in steps of 10h. The emitter mask at 20h and the 1,536-element output at 50h require unsigned texel views. The native pass owns the mask upload, retains all seven endpoints and orders writes around a 24 x 1 x 1 dispatch.

Normal boot world72zao epoch 1243 recorded the reset and begin commands. The next operation at 08210F05 binds rotating frame constants and selects the 512 x 16 particle bank published at 02F38ABC. Follow 08210FDF and 08211021 through the same rotation owner, the output at CDC6A78 and selector CDC6A91 for the eight-group water tint dispatch. The later cascade wait still needs the entire producer. The null guest child is expected under startup_mode_two_particles.rs, which owns the first pair at PE RVA CDD79D0. The second recipe has hash D91C3CB8. A native completion must be tied to the same recording and generation before the consumer can use it.

World72zap repeated both recordings at epoch 1265. The normal window still showed loading art. The new job 82 failure precedes MainView. Do not combine the previous TLAS count with this boot or interpret the pending operation as a GPU completion.

### world72zaq Particle tint and emitter selection

The rotating 512 × 16 bank at CDE5C88 supplies mounted CS1123. The 512 × 12 output is the full alias CDC6A78. The effect links eight mutable endpoints and one static sampler. The frame row at BE3CE20 supplies USER0[1908], and the active heightmap bank BF69608 supplies USER0[1928]. The active scene publishes two BC6H unsigned float views and two half-float RGBA views. World72zaq epoch 1313 identified the four formats when the terrain patch whitelist rejected them. World72zar epoch 1342 used the specific formats, recorded the eight-group dispatch and ordered the write before compute reads. It encountered 18 list entries. The loading artwork remained visible.

The two walks have different purposes. At 0821126D, 00B7DE20 consumes each pair and selects sprite or trail at 00B7E4D1. 00B7FF70 reads the CS1123 result. 00B8016D takes the CS1124 indirect buffer and a 32-byte slot offset, while 00B8035A takes the rounded direct group count. The second walk at 08211376 selects viewport variants independently. It checks system and emitter generations and pending bits. Only the earlier mask pass requires state one. Preserve pair order and duplicate entries. The viewport plan is read-only until the first walk and its publications are implemented.

CS1137 reads eight counters and writes two eight-element banks in one group. CS1138 reads the second bank and the index list, writing the structured list and indirect arguments in 24 groups. The shared recorder uses mounted links, integer texel views and range barriers. These passes are reachable on the signed nonpositive count branch. A positive count still requires the preceding emitter work. The native completion at 08212210 must precede consumption at 08212500.

World72zas reached epoch 1189 with 15 entries and an empty viewport dispatch list. The first walk still owns the original sprite/trail operation. An empty viewport list cannot stand in for its completion. Zword's partial output for 00B7DE20, 00B85860 and 00820AE0 was checked against original ELF instructions and mounted side records. The shader probe used the 17 extracted ptx_prerender programs from the PS5 FXDB at archive offset 40000h. CS1125 and CS1126 expose 21 and 18 descriptors. Each has one typed storage texel at USER0+17B0h, the R8_UINT grid shared with CS280. The local counter writes use storage-buffer addressing.

| Emitter binding | Engine source before command packing |
| --- | --- |
| 3C0335DF, C1BC91C0 | 00B85860 takes the definition at emitter +80h. The first row is at definition +390h. The second uses emitter +2D0h plus 80h times the selected lane. |
| C599B321, 22ED414C | E77BB80 and CDC6A70 through the root sampled view. The latter is the tint result. |
| 93FEC81D or 5F140B9B | 00B7E045 uses E774B20 for definition kind zero or two respectively. Preserve the other arm for different kinds. |
| F4BEF167, CD73A168 | 00B7FC75 and 00B7FF15 select CDC6910 or CDC6940 from the emitter +370h state, then use the root at +60h and output at +78h. |
| B64B096D, A3693EFF, 73C3B6A9 | Inherited CDC6A28, CDC69F8 and CDC6A38 aliases from the enclosing pass. |

In world72zat, job 65 prepared 959 depth mesh candidates covering 18,647 groups with zero reported failures or block mismatches. These are preparation counts. Job 82 at epoch 1282 resolved 17 primary pairs. All selected the sprite pipeline, and none selected a viewport variation. Vulkan built CS1125 through the renderer's device cache with no reported creation errors. The prewarm releases that pipeline after creation. No cache hit, sprite dispatch, submission, GPU completion or presented scene is established by that result. The timed screenshot captured the intro stars. Earlier captures from world72zar and world72zas show loading artwork.

The immediate handoff is the per-emitter constant data. Follow 00B7E4E8 through the 180h-byte copy at 00B7F852..00B7F87A. Source RSP+180h is still CPU data for C8D4D241. It is reused later for the separate 10h-byte 5DA02933 row at 00B7FDDF. Preserve the first row before its scratch storage changes. Neither command allocation nor a shader payload belongs in the shared input. Use the actual frame camera for 07487391. Keep indirect counts on the GPU. The existing prepared compute dispatch in startup_deferred_tiled_vk.rs retains the argument slice and inserts the indirect read barrier.

The [shared binder](world72zat-verify.tsv) records the first walk. The [tint](world72zaq-verify.tsv) and [emitter](world72zar-verify.tsv) batches record original instruction bytes and the canonical reopen checks.

### world72zau Particle sprite handoff

The first emitter walk selects CS1125 from the mounted ptx_prerender effect. The [binding sites](world72zau-verify.tsv) and [CPU calculation](world72zav-verify.tsv) identify the two places where command packing would otherwise erase the CPU input. The first boot resolved 14 or 15 of 20 mutable descriptors on 15 sprite pairs. The twenty-first descriptor is an immutable sampler.

* 00B7E4E8 through the instruction before 00B7F7D1 calculates 384 bytes. The local installer builds a separate callable entry over 1,557 reachable instructions from the supplied image. It checks the input digest, preserves CPU calls and the six-way orientation switch, relocates references and returns before the command wrapper. The original function is unchanged. The result belongs to the job. No game instruction bytes or generated shader payloads are exported to git.
* The row at USER2[D0] and the 16-byte row at USER2[F0] have separate storage. 00B7FD43 changes the view index and looks up the second dword via the definition pairs. The latter eight bytes come from the earlier row. The lane pointer at emitter +2D0h plus 80h times lane is direct. 00B85938 declares 2Eh blocks and CS1125 reads through +2CFh. The definition +390h pointer instead names a record whose +18h backing supplies the first 24 bytes.
* The active virtual method was 08D22400. Its second view comes from manager +29550h, selected at ring +40h by the worker serial. The C17 table uses the native owner even when the guest root is empty. The temporal grid uses the same typed R8_UINT view as CS280. The observed half-float sprite texture belongs to the definition, independent of the earlier tint textures.
* World72zav reached an absent camera publication at original 00B7F07F. The first near-plane load faulted at +6D0h. 03160285..C4 normally calls 011E6BB0 with phase +7C0h plus 730h times the lane. The native job passes this same camera explicitly to the calculation and uses it for the T and P camera blocks. The [camera and completion sites](world72zaw-verify.tsv) document the handoff.
* Only a successful producer can publish D91C3CB8. Verify the registration, pair address, frame generation and primary at the consumer, then establish memory visibility. This receipt proves recording order. Submission, completion and presentation require separate evidence.

World72zaw resolved all twenty mutable bindings on fourteen pairs. The barrier planner rejected the shared bank. 025D5650 constructs a stride-eight root with a full alias at +18h and 029A2F91..FA3 selects the bank. CS1125 samples USER2[20] and writes USER2[80] over the same window. Require the selected root, zero offset and identical ranges. Keep both descriptor leases and issue one read/write dependency. Other overlaps remain errors.

World72zax selected twelve primary pairs, recorded CS1137 and CS1138, and published the particle marker for epoch 1295, slot 2, generation 432. MV-07 accepted the receipt and prepared both color targets and depth. It stopped before 0164DB80. The pair count includes eligible zero-work branches. The loading image remained on screen.

### world72zay Cascade prepass and shared bindings

The native job calls the same 0164DB80 graphics publication used by the water pass and enters the job camera publisher for each primary slice. The [verified call sites](world72zay-verify.tsv) select three separate lists. The signed bank comes from E6B6FEC. Each view has a 24-byte entry at D4B61A8 + 548h times bank + 208h. The pointer at +8 addresses 40-byte lists. The primary loop visits indices 20, 43 and 66 with cameras at view + ED0h, +1630h and +1D90h. Each camera receives its own viewport from +750h.

The job calls 000AF2A0 with kind 1, view 2, queue index 3 on this boot, pass 1 and the current slice. The mode comes from TLS -12D0h. The 6 passed to 01208090 selects a rotating row. For job type 1 the list requires class bit 8. The predicate 06452660 writes the opposite scene marker. The selected proxy still determines what GPU operation is required. This supersedes the older description of kind 1 as a compute pass.

* World72zay published the shared tables, found 1, 2 and 2 entries and reached the original composite proxy. Its console publication triggered the native fallback guard at 003E967D. The original guard remains installed.
* World72zaz kept the list filter, CPU predicate and record lifetime. The native proxy resolved the five-vector uniform through the matching row 180 shell. It published semantic 0205h to C3 with an 80-byte recording lease. The shared generation allocator covers both compute uploads and leased graphics constants. [Verified proxy sites](world72zaz-verify.tsv) include the original slot and its nested LOD selector.
* The first slice selected 0A34D1F0 slot 30h and a composite with LOD 3, 22 components, flags 6 and mode 0661h. The later slices each selected the same two 0A34D958 instances. That vtable dispatches to 063487D0. Its billboard technique lookup at 06349DF5 requires kind 3. Check the kind 1 instance array path before attributing any billboard shader to these draws.
* The alternate arm first tests the signed minimum of view +49D8h, +49DCh, +49E0h and four. At 06451D36 the engine declares access. The subsequent 06451D3E call visits particle systems through the manager's lane array. Neither the access declaration nor a prepared primary list proves the alternate work ran.

### world72zba Cascade model selection

The [component and instance selectors](world72zba-verify.tsv) split the two proxy families at the native list callback. The first slice used the multi-component path. Its 22 records yielded items 14 and 21 at drawable LOD 0 with view mask 0202h. The selected material pointers came from the corresponding component pairs. The separate range input masks were 00038000h and zero. These masks precede the per-component filters. The four later entries yielded no instance array work under the kind 1 selection. The alternate particle batch has yet to run.

The next consumer must preserve the camera and material with each request. At 05C4DE69..E0A8 check the worker selection and TLS -D47h to distinguish 003235F0 from 00329180. The range arm has independent flags and masks at source +384h and +394h. Check 02607CAA and 02607CFD..D4A before interpreting any mask bit as a draw. The depth-only packet path cannot substitute for the two color targets plus depth of this pass.

Normal boot recorded nine primary sprite selections, CS1137, CS1138 and a primary TLAS with 459 instances and 389 BLAS builds. The native list currently reports unrecorded components and ranges together and refuses the incomplete frame. The final captured window shows fading loading art. No completed world frame was observed.

### world72zbb and world72zbc Cascade material inputs

[Verified sites](world72zbb-verify.tsv) and [call arguments](world72zbb-names.tsv) cover the ordinary component arm at 05C4E0A8. The 00328120 model selector uses the material group passed to 003235F0 or the drawable group if absent. Selector 4 sends the ordinary model prefix and tail to 0031CB40 with mode zero. The native path keeps geometry indices distinct from output indices and uses the active profile at thread state +125D2h for the mounted pass. The worker override and unresolved callbacks still need their own consumers. See the selector 3 route below for skinned models. The range loop independently intersects the filtered +384h masks with +394h before reading each selected +E0h row. The alternate range pass has a separate selector.

For job 1, bit 1 in the 003E8BBA mask leads to 003E86BE. The proxy supplies raw matrices at +160h and +1E0h through 003E9BDC, 0637A2BA..2EF and 05C4DE5A. Decode once in the 002EB080 math. The job 65 owner already decodes its +40h and +80h pair before this step. Both paths use the active camera origin and independent signed sector differences. The cascade path retains the published projection and uploads into the current frame ring. Only packets with resolved material passes can reach mesh preparation. The two color attachments still require a matching graphics pipeline and recording.

World72zbb recorded ten CS1125 selections and a primary TLAS with 489 instances, 422 BLAS builds and 2,027,196 triangles. The guest hit the render job stop after row 6. The stderr relay lost the last message. World72zbc writes the pending batch synchronously at that stop.

### world72zbd Skinned cascade geometry

World72zbc reached the native selector with two skinned models on slice zero. The active selector was 3, model +14h held 2 and 5, and both +35h bytes were 1. No independent ranges survived. Job 65 had recorded 959 depth draws across 22 pipeline handles. The primary TLAS recorded 498 instances. The cascade batch stopped before submission.

[Selector sites](world72zbd-names.tsv) connect the two skinned loops to 00312650. Selector 3 enters 003287F0. Prefix mode 1 comes from 0031E017 and tail mode 5 from 0031E343. Selector 4 passes mode 1 to both. Each nonempty span checks the explicit geometry index independently. The 00301320 consumer preserves the original ordinal, adds the optional subobject bit to its mode and normalizes the column. Retain the mounted technique per effect and column to prevent a prefix selection from replacing a tail selection for the same effect. The fixtures cover both branches, bias and an explicit override across two nonempty spans.

World72zbd selected profile 12, column 9, selector 43 and pass 57 of ped_standard_lod_muv_alpha for both models. The engine requires prebuilt[1] through scalar 1. The [four new sites](world72zbd-verify.tsv) and the [earlier four](world72zbb-verify.tsv) passed ELF and IDA reopen checks. The two batches regenerated the affected Hex-Rays text and refreshed the query pool and Zword.

### world72zbe Cascade mesh and pixel program

The extracted local main FXDB pair for shadtexture_wdcascade_drawskinnedmeshlets is 0-1482 and 1-1418. The archive payload SHA-256 values are c8efa76075616522235b423336371281fc1c1ae91edd27097619d507064a56a2 and 1639e9b25e6a8b4ef73538629fabc94856538c73a3965b4f4909d2958633ecd8. Keep the payloads local. At PS +29C the lane comes from VCC_LO and the key goes to VCC_HI. The descriptor loop has two arms selected by invariant s10. Preserve the active masks, check each arm's incoming registers against both arms' writes and require the final single-trip proof. The biased sample at +D0 still needs the ordinary derivative checks. At +113C v_lshl_add_u32 writes only its VGPR, preserving the uniform offset for +1158. MeshEXT and fragment outputs passed spirv-val for Vulkan 1.3 independently under target/world72zbd.

World72zbe resolved both geometry and material requests, uploaded both transforms and prepared and linked the exact pair twice on slice zero. Each packet retained a 16-byte scalar record. Job 65 recorded 526 draws using 13 pipeline handles. The primary TLAS recorded 313 instances and 250 BLAS builds. Staged census, build and depth checks passed. The captured window showed loading art. MV-07 refused before submission.

The next binding is A150, shared binding 10, block at USER[2]+3A0h, field 116. Both stages consume USER[11] as the byte offset. Mesh +10 saves s18:s19 as s44:s45 and +DAC reads record +4 through s45. Pixel +170C reads record +0 through s11. Both become texture indices. The 16-byte record cannot supply the separate USER[8] inline buffer, which mesh +24C reads through +78h. Resolve the active texture bank and sampler array, inline data, frame slots and fixed state before recording with the cascade attachments. Do not bind a zero offset without the matching slice or feed the 80-byte job 65 record to these stages.

### World72zbh cascade material bindings

The active slice camera owns the pass 57 inputs. Both skinned models use mesh 0-1482 and pixel 1-1418. Match both code hashes before interpreting their dynamic reads. The mounted field test distinguishes F249 (F6C3FF80) from A249 (0D0390FD). See [the lookup sites](world72zbh-names.tsv) and [reopen checks](world72zbh-verify.tsv). All five enclosing functions were regenerated and verified. Canonical PS5 SHA256 after reopen was `1229d9b28ad090f94b79f2f1f9a2a104f5a401d8398ca75b465d1a9841d91ede`.

World72zbf prepared eleven writes per model. The two A150 texture IDs resolved, but acquiring the entire sampler table failed at unrelated entry 10. Mesh +DAC reads only the second ID. Install that image at element zero of a one-element D2 bank and remap just that field in the leased 16-byte copy. Keep the original pixel ID at offset zero. USER11 is relative to that slice. Pixel +260 selects sampler 82 directly. Acquire its registry owner independently of the dynamic sampler bank. A143 follows the instance records owner. A144, A283 and A284 use active frame rows.

World72zbh recorded 713 depth draws, 14 pipelines and 13,871 groups. The TLAS recording referenced 233 instances and 177 BLAS. At epoch 1256 both models prepared writes 0,1,3,5,6,7,8,9,10,11,12,13,14,16,21,24 and three immutable samplers. Ten writes remained. These are preparation results. The window showed loading art after 450 intro frames. MV-07 did not submit the cascade pass.

### World72zbi component rows and workspace views

The [six instruction labels](world72zbi-names.tsv) passed [ELF and IDA reopen verification](world72zbi-verify.tsv). The verified PS5 database was `72378b8f6c64541d5f8117ad890b22506b6ab64183fc2a7cc6fab1af003337a2`. Zword gave a partial result for 00147360. The ELF shows the component stride of 80h from the pointer at object +5C0h. 05C4DE3F passes the component index and the boolean from bit 3 of the source flags. Capture the 48-byte F249 row before the console allocator. The first three fields combine the four source bytes, the component flag and the masked bits from INSERTQ. At +1Ch the shader receives the byte offset into workspace one. A49 and A35 resolve the same native root leases used for skin uploads.

Both draws at epoch 1310 prepared 19 writes each, adding F249, A49 and A35. World72zbj stopped earlier. Scene zero recorded 387 BLAS with 430 bindings. Scene one contained one kind-zero object whose selected model yielded zero LOD draws. The old one-scene check suppressed the first TLAS. Keep an empty component selection distinct from a failed, pending or additional emitting scene. All dependency pairs still belong to the consumer.

### World72zbk pixel banks

Keep the exact F00h payload of a recorded queue-one copy before the engine releases the source. Match the root, lease, generation and byte offset. Invalidate overlapping copies. The PS 1-1418 bank reads at +A8, +244 and +1134 use words at 0, 8 and Ch. The loop at +2B4 through +3C0 uses eight possible rows of 16 bytes at 790h, 810h and 890h. The latter two can issue four samples in a lane. The private pixel bank reserves image zero for A150, deduplicates selected IDs and relocates its image and sampler indices together with the F249 offset. Publish the changed rows only with complete arrays and counts.

At epoch 1230 job 65 recorded 959 depth draws and 18,647 groups. The primary TLAS recording had 480 instances, 416 BLAS and zero deferred. The live rows at 4B00h and 8700h were retained. Eight and thirteen distinct T32 IDs respectively were missing from the ordinary registry. A1347 resolved a buffer lacking registered texel capability, B66 had no ordinary record binding and F84 selected DefaultAddress. The screenshot showed loading art. The cascade pass remained unsubmitted.

### World72zbl and world72zbm complete the skinned pass descriptor writes

The [six new labels](world72zbl-names.tsv) passed [canonical reopen verification](world72zbl-verify.tsv) and the pool refreshed against `762b6b06fe372bb30de967a7e02986505154d6424646c5e1ae0d9040995f6ee0`. Seventeen named functions were regenerated and verified. Zword revision 75 carries the texture dictionary lookup. The live T32 join checks exact embedded descriptor addresses and their current backing and view. Missing, ambiguous and placeholder textures cannot satisfy the pixel bank.

B66 uses the dictionary texture published at 038E731E. For an empty F84 only, 0008EB28 selects the global address initialized by 0851C939..96A. The native owner copies that block or reproduces its exact 4000h cleared initialization when console allocation is absent. F249 uses its component row independently. World72zbl resolved all selected bank textures and samplers. The typed A1347 buffer was a misc alias, offset zero and length EF8h. Generic view creation lacked an allocation owner. The merged layout also kept the image count reference stage-local while relocating the global sampler count.

A1347 now takes the initialized typed allocation under the alias lock and checks handle, usage, range and format through the existing texel view owner. The PS array count points to local binding 3, remapped to 18. The sampler count points to relocated binding 25. At epoch 1209 the world72zbm normal boot prepared all 26 descriptor writes on both models with three immutable samplers, no pending descriptors and no input errors. The frame recorded 400 depth draws and 8,067 mesh groups. The TLAS recording had 202 instances and 146 BLAS. The captured window showed loading art.

### World72zbn cascade pipeline state

Zword returned a partial graph `a02a4474c3dc23093a4e5554fe4c079de9b6131212ad80e5c9b1d669db3bf1c0` for RenderCascadeShadowPrepass. ELF 0644FEB5..FEDB selects the color ID from BE85DCCh using byte BE85DDCh. 0644FF01 broadcasts the 1.0 at 09C7A2DC and 0644FF7C restores the full write mask. Inherit the active depth, raster and stencil reference, apply material row changes in order and respect context overrides. The live combination was raster 15, depth 0, color 54 and stencil reference 255. Building the paired mesh and pixel pipeline also requires three explicit mesh strides for bindings 4, 5 and 13 at push dwords 13 through 15. Use the typed view stride and the actual native element strides, then validate the remap using the shared proxy push code.

### World72zbo cascade command recording

The two component models in slice zero now use the same stride packing as the primary mesh route. The camera supplies the viewport and scissor. Validate every selected packet against the frame, command segment and attachment leases before entering dynamic rendering. Prepare the meshlet and vertex roots once per batch. Prepare descriptors, including image arrays and texel buffer barriers, through the mesh reader. The render scope loads and stores the selected pair of colors and the optional depth view. Keep the scope on the job segment for submission by the frame graph.

World72zbo reached both pipeline requests at epoch 1188 after recording 417 depth draws (8,083 groups) and a 191-instance primary TLAS with 150 BLAS. The inherited stencil test had no corresponding stencil aspect. For a depth-only format with a single unconditional stencil comparison, both faces pass and no stencil value can be stored. Specialize that combination before pipeline lookup. Retain all depth fields, conditional stencil tests and combined depth/stencil keys. The focused release suite passed 525 tests, with 10 ignored, including the mounted CS280 test and conditional and combined-format regression cases.

The [state selections](world72zbp-names.tsv) passed [canonical reopen verification](world72zbp-verify.tsv) against the original ELF. The PS5 database SHA-256 after verification was `368a33543ecced3835426c5b6b8b203455a41e84be61c7dd3dcd7c698bad15dc`.

### World72zbp cascade raster state

The first boot stayed in Scaleform after the scripted presses ended. The same staged plan with a longer input window reached the loading artwork and 450 Bink uploads. At epoch 1073 the job recorded 959 depth draws and 18,647 groups, plus 493 primary TLAS instances and 418 BLAS. Both cascade draws passed the stencil check and failed on raster ID 15. The binder accepted only culling and winding, so it could not represent the depth bias.

Zword graph `7021b5cd6d49d4b38848e868bedf46a8c9bb89f6ad1c676ec74a96c36291c36f` for InternRasterState was partial. ELF 02F35A54..A7F reads the slope at +8 before scaling for console registers. 02F35AFA..B1B inverts +C for clip control. 02F35B65..B6A copies +4 to the final offset field. Use the existing RasterState interpretation of that field as the clamp. The live key uses a slope of 0.90625, clamp bits 3AC49BA6, zero constant offset, back culling and depth clamp. Carry the entire raster state into the binder, negotiate depthBiasClamp from device support and check both enabled clamp features before creating the pipeline. Other callers retain their existing fill state.

### World72zbq primary cascade draws

The normal boot displayed loading artwork after 450 Bink uploads. At epoch 1254 the native frame recorded 845 depth draws in 15,205 groups and a 388-instance TLAS with 326 BLAS. MV-07 then recorded two skinned component draws in two mesh groups on slice zero. The primary lists returned. The alternate branch at 06450485 selected four cameras and stopped at the missing particle visit. The frame remained unsubmitted. The release suite passed 528 tests with 11 ignored. All three prepass sites survived canonical reopen, the parent pseudo-C was regenerated, all eight query copies verified and Zword sync verified 16,197 names at revision 75.

### World72zbr alternate camera selection

The [six new sites](world72zbr-names.tsv) passed [canonical reopen verification](world72zbr-verify.tsv) with SHA-256 `f3b41c143edaf1604aa5e7e0743748d69eb9b3c45b0a3140770eaae60e97526f`. At epoch 1155 both primary cascade meshes recorded again. Four alternate cameras led to 30 handles on lane one, all resolving through the generation and visibility checks. The SRV failed the stock capacity test, which skips the declaration. No particle draws were issued. The focused release suite passed 531 tests with 11 ignored.

The partial Zword graph for 0260C740 was `8d9dca80b980a9e6f5752ce516e22886bac3093b03e8bd1697388ee26fa5f076`. ELF 0260C79F..7C8 selects 0.0 or 1.0 at 0C032430 with 44h stride. Invoke the original CPU setter under the renderer state scope. The native frame context float owner handles 0260E610 at offset Ch. The read declaration at 06451D36 uses range FFFFFFFFFFFFh unless resource class 980h selects the low 48 bits at SRV +12h.

The observed predicate pointer was 9081D36A0. Zword graph `9faa28ee04d98a738bc3a1a8542a0856366a4e278dcec15d4541521050782b92` was partial. ELF 02F3954B..577 registers the adapter 081D37E0, which checks for 081D36A0 and otherwise tail calls its target. The original visitor copies the 32-byte callable and invokes its +18h field. Keep the title predicate, including phase 5 and mask 1Eh, then check lane +E37h and +E36h bit 3 on the camera packet branch. Any accepted system still needs the pre/post callbacks and emitter draw path. A fully rejected list has no camera packet consumer.

### World72zbs placement culling before the cascade pass

The [phase and filter sites](world72zbs-names.tsv) passed [canonical reopen verification](world72zbs-verify.tsv). Database SHA-256 after verification was `cb1f012edf8794f732fe2b76697cc72356e6920af3c0010e9ce85fd07e83265f`.

World72zbs reached epoch 1284 and recorded 959 depth draws. The first scene prepared 439 BLAS. The second queue contained one kind 27 group with four geometry candidates, no selected placements, no expanded work and no build failures. The model owner correctly culled the group. Instance selection then treated the empty list as an error because only the missing LOD case was represented. Preserve every dependency pair. Allow the empty result when the queue consists entirely of resolved placement groups and all their distance selections are empty. Require a completed cull, no nested or entity work, no initial instances and no outstanding builds, bindings or errors. A missing group, nonempty distance selection, expanded work or two buildable scenes still requires resolution.

### World72zbu deferred lighting entry

World72zbt recorded 959 depth draws and a primary TLAS with 499 instances and 430 BLAS. The job stopped before its final diagnostic cleared the stderr relay. Write terminal owner failures synchronously in the dispatch facade before returning status 2. A later successful single-scene visit does not exercise the earlier two-scene culling case. The placement regression test checks missing groups, partial culls and incomplete input.

World72zbu reached epoch 1242 via normal startup and 450 Bink uploads. The capture showed loading artwork. The frame recorded 959 depth draws (18,647 groups), a 486-instance primary TLAS with 418 BLAS and two skinned cascade mesh draws (two groups). The alternate batch selected four cameras, lane zero and 33 handles. The title predicate and lane flags selected zero systems and the declaration was absent. The path for accepted particle systems still requires callbacks and draw recording. MainView advanced to row 36, MV-08 DeferredTiled_FrameLighting, before submission. No completed world frame or playable input has been demonstrated.

Start at the inline gather in 062F6D30. Follow the [CPU contract](../../../crates/skylinevice-arena-host/src/post/native_lighting/contracts/cpu.md) for reverse traversal, two source masks, engine slot assignment, texture leases and unstable tie order. 062FBA30 only sorts. The existing native worklist code starts with sorted inputs and its history needs the successful frame result before commit.

The final focused release suite passed 546 tests with 11 ignored. Both canonical batches passed the eight-copy refresh. Pseudo-C refresh verified 21 and six functions respectively. Zword revision 77 verified 16,200 names.

### World72zbv deferred light producer

The live MV-08 entry now captures the camera, selected update bank, flag table, independent masks, override rows and numeric environment during the MainView job. The existing original CPU sort, residency predicate, engine cache slot and proxy helpers run on that generation. The CPU batch holds semantic identities. A selected scene slot awaiting a native build stays in a distinct CPU type, which cannot enter the GPU lighting payload. Do not bind a primary acceleration structure from a different scene. History is still uncommitted and must follow the actual successful publication.

Zword returned a partial graph `7dd2bdb0407e767979984bb70ea739579825e3ce4be19fccb2d7ea48e0f1b02b` and decompilation `074845162191225e45930537c1ef293928b2c48219c45dabb59ea120bafd0e2d`. Checked [seven sites](world72zbv-names.tsv) against the original ELF and [verified the canonical reopen](world72zbv-verify.tsv). Database SHA-256 `4334ac688b6af19261c8107f04d1b6f76f347e635b3e84ee9f296ce754139127`. Regenerated 40 pseudo-C functions and refreshed eight query copies. Zword revision 78 verified 16,202 names.

World72zbv reached bank zero with 61 source lights. BE779F8 published 90BDB4B80h and an active base slot. World72zbw got through CPU scene selection with 59 source lights and then stopped at object 103271F880h because its sampled view was absent from the ordinary record table. Streamed textures require the embedded record and retained image generation. The expanded lighting suite also exposed a fixture that truncated its override slots when adding an earlier profile slot. The corrected fixture preserves the earlier entries and now exercises the last-match rule.

### World72zbx live light worklists

Normal startup reached 450 Bink uploads and displayed loading artwork. Epoch 1284 recorded 845 depth draws, 15,205 groups, 395 primary TLAS instances with 337 BLAS and both cascade mesh draws. Lane zero selected no particle systems from 36 handles. MainView row 36 restored camera 102DD0DFB0h. Update bank zero supplied 54 indices. The native producer returned 54 sorted records, four proxy counts of 6, 2, 0 and 46, 4,098 bytes of depth bins and footer and a maximum depth of 248.61064.

The selected acceleration pair was scene 90BDB4B80h and auxiliary 102E75DF80h. The RT producer reported scene zero with 995 queue entries and four layers. Scene one had one layer, empty lists and zero nested or entity entries. The original 03232D1F..D46 skips the producer on this empty branch. Establish the initial publication and reuse rules before treating that branch as a build. The primary lease belongs to another scene. No scene handle was substituted, no light history committed, and no deferred dispatch or frame submission occurred. The current CPU preparation runs before the pass owner checks its remaining GPU steps. Keep the payload through GPU admission when connecting those consumers.

The focused release run passed 711 tests with 16 ignored, including the live adapter fixtures, override ordering, shader contracts and frame graph checks. Only the CPU preparation and prior command recording were exercised in the title.

## world72zby through world72zcc tiled lighting

The first world frame now reaches the light proxy raster producer at 062FA3B4. Normal startup still displays loading artwork. The stopped frame has no confirmed submission or completion.

* **world72zby** selected 67 lights and 54 bounds slots. The private S3 upload held 34,304 bytes of N1 records, the bins and footer, two masks and the nonempty 136-byte proxy streams. The selected readers came from the mounted deferred_tiled passes, with both stage digests checked. PS344 never reads the per-light acceleration word. The private slices stay out of shared table D6FF2F0. A trace consumer must still acquire the exact scene lease. The scene 1 auxiliary slot remains unresolved.
* **world72zbz** selected 59 lights and recorded three compute dispatches on the active primary. CS283 recorded two groups, CS277 recorded 23,400 and CS278 recorded one. 062F8B7C gates the laser on light count. 062F9B54 gates the bounds reset on the independent job+28 slot count published at 062F7AC7. Zero lights do not suppress the tile reset.
* **world72zca** rejected the attachmentless proxy recipe with depth comparison enabled. The observed comparison code 8 means ALWAYS. With writes, bounds and stencil disabled it has no depth effect. **world72zcb** created the three selected graphics pipelines before the conservative coverage flag was resolved. The retained row 181 index streams had 36 and 42 UINT16 indices, with maxima 7 and 8 decoded from the validated upload. None were drawn.
* **world72zcc** enabled conservative overestimation and depth clamp on the selected Vulkan pipelines. At epoch 1235 the primary recorded 504 depth draws in 11,983 groups and a 232-instance TLAS with 176 BLAS. The 52 lights produced 44 slots, 26,624 N1 bytes and buckets [6, 2, 0, 44]. Variations 1, 5 and 3 built with four vertex and 17 pixel descriptors each. The observed input preparation resolved all four vertex buffers and five pixel buffers per variation. No descriptor set or proxy draw was issued.

### Mounted shader and state evidence

The local shaders.rpf member at 0x40000 supplied the code. SHA-256 checks matched the archived evidence before disassembling CS283, CS285, VS154 and PS344. The 062F8BD1 call binds scene index zero through 0091CF40. The actual compute variation is 8 + 2 times the byte at 0E7C2180. CS283 tests the sorted AB28 bit at PC 34..48. When all 12 words are zero every wave jumps to E00 and writes 7F7FFFFF through USER[2]+20 at E04 with stride eight, including rounded lanes. The specialized program retains the mounted instructions for the index, constant, destination, wait and store. A set bit requires the ray path and refuses this specialization. CS285 has a similar branch to 468 but mounted readiness currently excludes target 15. The non-RT CS282 remains a separate engine selection.

0394C2BD supplies key byte 15 bit 1. 02F35B7E..91 copies it into bit zero of state+4C. 085186D0..870F selects default F6AE26BA, mapped by KytyPS5 agcRegisterDefaults.inc to context 0313 with reset value 6000h. The [GC 10.3 offsets](https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/amd/include/asic_reg/gc/gc_10_3_0_offset.h) and [bit definitions](https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/amd/include/asic_reg/gc/gc_10_3_0_sh_mask.h) identify OVER_RAST_ENABLE. The proxy uses [VK_EXT_conservative_rasterization](https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_conservative_rasterization.html) in overestimate mode. The other switch at 02F35BB1 remains separately gated.

Canonical [lighting names](world72zby-names.tsv) and [raster names](world72zcc-names.tsv) passed [lighting](world72zby-verify.tsv) and [raster](world72zcc-verify.tsv) byte, name and comment verification after reopen. Both batches refreshed the text exports and eight query copies. The 24 pseudo-C refreshes produced 23 bodies. 0369E590 remains header-only in Hex-Rays. Zword synced through revision 80.

## world72zcd onward, live tiled image producers

* **world72zcd** reached MV-08 with 59 lights. Four vertex and 12 of 17 pixel descriptors resolved per selected variation. The other five were the tile sample, two storage images and the two volume sources that 062FA0E2 leaves unpublished for an empty bank.
* **world72zce** resolved all four vertex and 15 active pixel inputs for variations 1, 5 and 3. Each of the 81 records had zero in word 11. PS344 loads this word at PC 188. Fields 18..22 and 23..27 give both volume counts. Only when both fields vanish across the entire selected bucket can the lowering omit PC 1B0 and the three empty loops. The transform pins the mounted code hash, retains EXEC restores and verifies each relocated branch. Nonempty buckets keep the full program.
* **world72zcf** exposed three missing stride pushes. The R16G16_UINT and R32_UINT views each span four bytes per texel. The row-189 025229AF root is 384 records of 16 bytes. The view owner now carries its actual element stride. The 136-byte proxy stream and 512-byte numeric records remain private to the selected readers.
* **world72zcg** reached the portal gate with 72 lights and 48 portal candidates. This count precedes the flags, camera, light overlap and side tests. It cannot establish the instance count. PS345 exports color at PC 120 and VS161 changes its vertex fetch descriptor before PC E4. The portal requires its own attachment and stream contract. The attachmentless bucket path must follow it in engine order.

The 062F9E73 viewport comes from 0D6FF300 and its selected mip. The same wrapper supplies the sample at PS344 USER[0]+C0. Aliases 0B9AAB18 and 0B9AAB78 use the row-252 generation for pass 70. PS344 PC 1458 requires prior unsigned contents for image_atomic_umax. PC 14D4 stores to the float image. [Nine canonical names](world72zcg-names.tsv) passed [reopen verification](world72zcg-verify.tsv), with six instruction anchors and three BSS cells. Eleven pseudo-C refreshes produced ten bodies. All eight query copies and Zword revision 81 were refreshed.

### The first three proxy draws

**world72zch** resolved all strides. Reading scene 19 as a guest wrapper failed at address 28h. Its primary token is published by the native scene owner. **world72zci** took a generation-checked R32G32_SFLOAT primary lease and recorded CS2712 with a 10 by 6 grid. The mounted effect is tiled_lighting, technique Clustering, selector 2, pass 10. Job 82 supplies the scene tile image. CS2712 writes the sampled proxy tile view through 0B9AAB80 and initializes both proxy storage planes. The public scene primary remains distinct from its writable companion.

At epoch 1250, 847 depth draws and a 220-instance TLAS preceded the first three indexed light draws. Of 36 enabled portal candidates none survived the camera and per-light tests. The proxy buckets contained 6, 2, 0 and 49 instances. The draw scope had no attachments and measured 80 by 45. **world72zcj** repeated the three draws with 55 instances and recorded CS281 with 23,400 groups. The shader preserves each thirteenth mask word and filters the other twelve against the AB20 flags. The three views are R32_UINT. The renderer retains the source and destination owners and the flag ring view through recording. Both runs stopped before submission.

[Clustering and portal sites](world72zci-names.tsv) passed [reopen verification](world72zci-verify.tsv) with seven instruction anchors and one BSS cell. All three affected pseudo-C bodies and eight query copies were regenerated. Zword revision 82 includes the changes. Zword reported partial decompilations for 041FD000 (graph 9c0f0412a06905c15d28ce11e725b825be739f6c35b3ddeff4683da5e9546a01, artifact c18de8558a07d8ea8551904cfbe339d3b3e5f42117bae124bac1bd62b6a57cc6) and 0252BD20 (graph 39b68950ce493f0d06b26726bde4170a701ebbd2c4224b9290656f386568c662, artifact af814fdc32f5e781c8572a0c3c714b8c893455c034de386b6ecc85c50d31c282). The original ELF and the live mounted links establish the selected records.

### Lighting history and frame ownership

**world72zck** recorded all seven selected compute dispatches and all three nonempty proxy draws. The 59 lights used 30,208 bytes of numeric records. CS273 wrote the infiniteRR result, CS281 produced the derived masks and CS279 read the screen bounds for 51 shadow slots. At epoch 1307 the earlier depth pass recorded 745 draws in 15,111 groups, and the primary TLAS used 418 instances and 357 BLAS. The attempt ended before submission. The focused release run passed 790 tests with 16 ignored.

The original 062F8340 stores the count at byte 12, before the three reciprocal dimensions. The branch at 062F82C9 separates the nonempty 062F87B1 dispatch from the transition clear at 062F88F7. CS279 uses three raw scalar words at s4..6 after the table pointers. Its inputs are the selected AD20 bounds and AD50 output. The current native bindings cover bank zero. The portal stream tests cover both caps and all eight side quads. A selected portal still needs its transform publication and graphics draw.

### world72zcl reaches cascade tile classification

Normal boot of 0d37f3241 passed the staged census, scene checks and plan hash verification. The title submitted menu and movie frames. At epoch 1311, the world recording had 945 depth draws in 18,465 groups and a 478-instance TLAS with 414 BLAS. The selected engine operation at 036A512C returned after recording ten commands for 52 lights. The three nonempty buckets were [6, 2, 0, 44], with 45 shadow slots and 36 enabled portal candidates, none selected. The ordered compute programs were CS2712, CS273, CS283 with an empty ray mask, CS277, CS278, then the three draws, CS281 and CS279.

The startup frame owns the pending records, resource identities, ring slices and history. Only a matching primary submission commits the history. Abandonment discards it. No world submission occurred, so the accepted history branch has no live witness yet. The sample and acceleration provenance remains private. A shader consuming those heap indices needs its own remap, lease and generation validation. The loading artwork remains visible in the captured window. The release suite passed 791 tests with 16 ignored and zero failures. Local evidence is in target/ps5-kyty-world72zcl.log.err, target/world72zcl-frame.png and target/world72zcl/input-tests.log.

The next required step is 036A518B to 0644AFF0, RunCascadeShadowTileClassification. The outer gate was active. Read [the classification branches](../native-firstframe-lightpost-contracts/shadows.md#classification--0644aff0) before scheduling any dispatches. The reported three classifier and two min/max sites are alternatives. Resolve the active scene row, classifier owner +108h and +122h, mode and mask before ordering them. Reuse cascade_record.rs and integration_cpu.rs for the actual selected resources. CS124 needs its own immutable numerical and texture remap. The live producer has not yet joined those consumers.

## world72zcm main cascade depth

At MainView sequence 87, 036A518B calls 0644AFF0. Normal startup world72zcm reached it after the ten recorded tiled-light commands. Mode 4, flags 0x1e7 and async 1 select processing and early classification. CS131 must precede 0643AC90. In world72zcn, selector 1 requested 32 by 128 groups against the 1024 by 4096 D16 atlas 00820036. The previous access was the creation clear in TRANSFER_DST_OPTIMAL. There was no caster receipt. Keep the dispatch pending until the writer and its barriers are complete.

The row 252 records at +6278, +6280 and +6288 (209, 205, 201 hex) select consecutive mips of one R16_UNORM 512 by 2048 allocation. +6220 (1fd) selects mip zero of an eight-level R16G16_UNORM chain. Keep a single-level view alive for each storage access. Local CS131 SHA256 88f28c7b595a57b431681fca0ba8c91a9a5b33160849141602a1256390a884fb uses image stores without an explicit mip.

011EEE70 selects the opposite scene +61B8 bank at 011EEF99 or 011F0533. 064527F9 publishes that bank from 0BE85BA8 or 0BE85BB0. 011E5B70 uses the auxiliary 00470036 target at 0BE85BB8. The earlier range 53 hypothesis did not account for job 23. With that job installed, world72zco reached slice zero after 406 job 65 draws. All slice bits were set and Vulkan recorded a full clear to depth 1. Partial updates still require the 011EEB60 path.

world72zcp resolved the active camera, selected 20 lists in engine order and rejected 18 empty proxy selections. Lists 0 and 12 through 16, 18 and 19 had entries. The live callbacks included 063487D0 arrays, 0634FD60 ordinary models, 003E85D0 components and 0637BE10 billboards. 0634FFD0 also appeared in the earlier run. The ordinary array path calls 001A8C70. The alternate path at 06349000 has its own loop. Profile selection uses 0BE85DD0 before list 16 and 0BE85DD8 thereafter. With fallback disabled a selector of ff branches to 001AE7E4 without a pass. Preserve actual lookup and packet failures.

Evidence includes the world72zcm, world72zco and world72zcp name and verification tables here, local target/ps5-kyty-world72*.log.err and the mounted shader disassembly in target/world72zcm. The Zword results for 001A8C70 and 001AD5D0 are partial. Original ELF instructions resolve the selector branches above.

### Prop shadow shaders

In world72zcq the first slice selected profile 10, column 8 on prop_batch_lod pass 30. The mounted mesh stage 1849 read s18 at 0x2f8. A path-insensitive join lost its conditional definition at 0x98. Both the branch at 0x84 and the branch at 0x2e0 test the high three bits of s16, which carries USER[8]. The scalar proof now groups only tests of the same proven entry word within the declared USER range. It checks both outcomes independently and preserves the emitted shader graph. The three extracted main FXDB stages are 1849 (f600fcc6330e3559), 1850 (a8bc50d4b13e9446) and 1852 (03a79aac1566a13f), with SHA-256 prefixes. See the mounted regression in mesh_shift_proof.rs.

At 001A9550 each source record can supply both instance streams through the same view at [record+68]+28. Otherwise +78 and +80 supply CPU records of stride 64 and count +8. A null second pointer aliases the first at 001AA4F1. Resolve the two semantic IDs from 0C08BBA0 and 0C08BBA2. The draw also needs its selected lane and index data. A compiled shader alone cannot supply those resources.

In world72zcr, VS1852 reached the pass linker. VS1849 and VS1850 reached the typed list load at 0x1e8. The outer branch at 0x138 uses USER[8] bit 28. Bit 27 selects between two integer lists, ending at 0x1e8 and 0x220. Both join at 0x228. CasterList uses the existing typed mesh list lowering and a separate cache identity. It leaves both arms intact. The mounted test lowers both of those stages with no forced-zero selector bits. Other draws retain their existing selection.

The first live array used the same view at A[733] and A[1331]. At 06348F54 the caller passes the slice from DrawParams+4, stored at 001A8C9F and copied to the draw record +10 at 001A9BA8. On the active bit 22 path 001AD9CB..001ADA52 publishes a stride-four index stream at semantic 0BF6EC40. Its address is source[+28 + 8*(lane-first)] plus four times the instance count times the slice. The adjacent 0BF6EC42 semantic is handled by 06540230. Keep the source generation and range with each binding until completion.

### world72zcs live prop linkage

Normal startup epoch 1241 recorded 902 depth draws and 16,748 groups before the first main shadow slice. The first examples from the six primary array lists now linked all ten selected packets including VS1849, VS1850 with PS1984, and VS1852. These examples are per-list samples. None built a complete graphics pipeline. The window still showed loading art. No main shadow draws, world submission or presentation were verified.

For prop_batch_lod pass 30 the actual plan uses USER[8], meshlet A[614], A[150], A[144], a UINT list bank and count at bindings 3 and 9, inline vertex dword 6, A[736], F[17], A[733] and A[1266]. Strides belong to bindings 5, 7 and 8. Reuse proxy_bank::claim_model for the queue layout and check the queue and count leases before binding. Compare the [primary proxy](../ps5-instance-culling-contract.md#scene-attachments-used-by-the-primary-proxy) on world65y. The older USER[10] packing cannot supply USER[8] by default. VS1852 also needs strides from A[1331] and A[143]. The two tree samples need image bank and material owners. Components, ordinary models, alternate arrays and billboards remain pending in caster_lists. Retain the pending state until cascade_draw records the complete work.

Three canonical PS5 batches verified 32 sites on reopen, refreshed the export, regenerated nine pseudo-C functions across the batches and synchronized Zword. Local boot artifacts are target/ps5-kyty-world72zcs.log.err and target/world72zcs-frame.png.

## world72zct through world72zcz shadow array draws

The earlier A1331 attribution was wrong. The shared instance view was logged in hexadecimal at A2DD and A535, decimal 733 and **1333**. The mounted prop_batch_dirt pass 36 and trunk_wind pass 37 independently resolve A1331 to semantic 9A931722 at side 1 qwords 8 and 12. At 06348E40, object+334 bit 10 selects object+308 and +310, each with object+228 dwords. The two 00933580 calls precede 001A8C70. See the [verified sites](world72zcx-verify.tsv) and [role notes](world72zcx-names.tsv). The conditional bit matters. The streams cannot be inherited by matching stride alone.

The [array draw sites](world72zct-verify.tsv) and [role notes](world72zct-names.tsv) cover the list slice, segment index and optional bitset. Keep the cumulative geometry offset across earlier masked items. Use each active lane's slice of the index array. Preserve private direct counts and shared GPU argument rows separately. The D16 caster path retains descriptor sets, source leases and pipeline state and prepares reads before rendering. For prop_batch pass 35, VS1850 and PS1984 both use USER[2]+3A0h. Split the pixel material record from the mesh selection descriptor, remap only the first scalar to its one-image array, retain sampler 67 and preserve the mesh selector at USER[8].

The first verification boot world72zct reached job 65 with 847 depth draws and 15,275 groups recorded. The next boot reached the zero-capacity shadow cull with 1,672 simple triples. World72zcv recorded all five dispatches and CS671. World72zcw showed bank 2 had no output allocation. World72zcx recorded 8,397 native phase 22 argument rows and 6,252 phase 35 rows. The typed bank still needed to register its allocation with the texel view owner. See the [zero-capacity contract](../ps5-instance-culling-contract.md). Command recording alone does not establish world submission or presentation.

World72zcy recorded two packets after the visibility stream fix. World72zcz used the registered, frame-owned empty bank with the correct Vulkan buffer usage. The pinned Windows boot passed the staged boundary and depth gates. At epoch 1199 the primary command buffer recorded 403 depth draws for 8,143 groups. Phase 35 recorded eight dispatches, two flushes and 6,114 argument rows. Phase 22 recorded five dispatches, zero charged flushes and 8,371 rows. Job 23 recorded **72 shadow mesh draws** on D16 slice 0 before reporting pending work at 011EEE70. The window capture still showed loading art. No world submission, retirement or visible 3D result has been established.

| Pending callback | List offsets in decimal | Invocations | First evidence |
|---|---|---:|---|
| 0634FD60 | 0, 16 | 12 | Ordinary model transform and material selection |
| 003E85D0 | 13, 16 | 2 | Component path |
| 063487D0 | 14 | 12 | trunk_wind pass 37 now binds A1331 at stride four. A101, A286, wind images and material resources remain. |
| 0637BE10 | 16 | 6 | Billboard pool |
| 063487D0 | 18 | 18 | trees_standard_wind pass 26 VS6471 and PS6423 share A150. Separate their actual uses before claiming the mesh list. |
| 063487D0 | 19 | 18 | Alternate loop at 06349000 |

Counts in the pending map use hexadecimal. The recorded count is decimal and counts mesh commands, so the two totals measure different things. Local evidence is in target/ps5-kyty-world72zcz.log.err, target/world72zcz-frame.png and target/world72zcy/input-tests.log. The five focused release suites passed 838, 30, 48, 20 and 16 tests, with 17 ignored. Both canonical batches were saved and reopened. The first refreshed four pseudo-C functions and the second refreshed six.

### Wind pass inputs still pending

In the mounted full FXDB, trunk_wind pass 37 selects side records 3, 24 and 7. trees_standard_wind pass 26 selects 2, 18 and 6. Both have the same A, B and F fields on sides 1 and 2. Compare the shared producers before implementing separate binders. On world72zcz the trunk mesh stage 6682 lacked these inputs in addition to its runtime image array, samplers and count. The following join uses the live table key and the uncooked semantic at that exact side and qword. A matching semantic alone does not establish that the current resource is ready.

| Side | Live keys and semantic hashes | Existing owners to check |
|---|---|---|
| 1 | A286 314B8C17, A611 1948E9AA, B612 569D8396 | depth_frame_rows includes the projection. startup_particle_effects registers the A611 semantic. Verify the associated buffer and image pair. |
| 2 | F84 9666C6BD | Match the current material and its record size. |
| 0 | A101 922C726E, A241 1039F333, A2 06AD2A7A, A227 D108AEFF, A146 6E8725E4 | Trace A101 at qword 96. Check the existing A2/A227 record rings and A146 material row. |
| 0 | B228 F7387DD4, B229 E062C39C, B230 DAD2FAE4, B231 C544DEA7, B232 C5774A20, B234 1A594EFF, B236 684D8D30, B237 9B033D40, B239 9F89B68B, B24 9970316D | mesh_shared_texture has a B228 resolver. Check view dimensions, current generation and read barriers for every image. |

## world72zdc component shadow draws

Job 23 reaches 003E85D0 at list offsets 13 and 16. The slot at vtable +1A8 resolves to 063798F0. The shadow route shares the component model walk and native D16 recorder with the earlier prepass. Preserve the active list profile and fixed state, including changes by previous passes. Each iteration at 0637A2EF owns one component. Record a component only when every selected pass has complete inputs and a pipeline. Any pending component still prevents the slice from being delivered to the consumer.

The [component selection sites](world72zda-verify.tsv) and [comments](world72zda-names.tsv) distinguish two switches. Job 23 reads TLS minus 1304h, the slice number. A nonzero value and mode bit 4 select the first raw matrix at +1A0h. Otherwise use +160h. The second matrix stays at +1E0h. Both mode bits 1 and 3 select state +8F8h instead of +220h. Read the minimum LOD at state+CC and the skinned texel view at state+20h. Slice zero verifies only the +160h matrix route.

On world72zda the first selected batch resolved 13 models but the old binder demanded a pixel shader. The full mounted archive shows five mesh-only variants of pass 67. Each has no scalar user value, a meshlet base at word 10 and three relocated stride fields starting at 11. The paired prepass retains its pixel and material bindings.

| Mesh ordinal | Code hash | Pass 67 effects |
|---|---|---|
| 1317 | 574709bbec37b858 | ped_standard_lod_muv |
| 1523 | a125bf6dfdb85755 | ped_standard_lod_skin |
| 1423 | 2bfe595eeb23acb7 | ped_standard_lod_head |
| 1631 | a89b52b3945abec8 | ped_standard_muv_anisotropy_sheen |
| 1228 | 9dcbf3a82c5350d6 | ped_standard_muv and ped_standard_muv_blendshape |

World72zdb showed the only unresolved descriptor for 11 packets was A87. The [pool sites](world72zdc-verify.tsv) and [role notes](world72zdc-names.tsv) show how 00925400 binds class-zero C77B9D70. The pool owner points at the aligned data at +10h. Its qword stride at +28h must match 0C02EFA0. Keep the exact live count from 0C02EF98, validate the entire span against the mode-two allocation and share the captured storage only for the same frame, device, arena generation and source. IDA represents 0C02EFA0 inside the item at 0C02EF98, so the stride role is annotated on that head.

World72zdc passed the stage and depth gates and reached epoch 1275. The host retained 1,344,000 bytes for 1,050 component records at stride 1,280. It recorded **11 component draws** in the **85 total shadow draws** on slice 0. Job 65 recorded 959 depth draws and 18,647 groups. Culling produced 6,260 phase 35 and 8,385 phase 22 indirect rows. Job 23 at 011EEE70 still refused the incomplete slice before world submission. The capture showed loading art. The focused release suites passed 958 tests with 17 ignored. Logs and capture are local under target/ps5-kyty-world72zdc.log.err, target/world72zdc/input-tests.log and target/world72zdc-frame.png.

Four component models remained pending. Item 2 needs F130, A833 and A832. Follow 05C4DE11 into 06037580, including the absent entry case. Items 9, 10 and 13 need their shared rotating A146, A2/A227 ripple rows, paired runtime image array and count, A241 and fixed images. Match these against the wind pass above. The other pending callbacks were 9 ordinary model calls, 7 billboard calls and 42 array calls. These counts vary by frame. Submission, GPU completion and visible world pixels remain unverified.

## world72zde component ripple rendering

The two normal Kyty boots used the staged retail PE with the boundary census, scene depth checks and verified plan. The captures still show loading art. Shadow slice zero stopped in job 23 at 011EEE70 before the atlas consumer.

- world72zdd recorded 91 shadow draws including 11 components. The same class-3 default address path at 0008EB28 served F130. The calling worker selected the A146 child, A241 and fixed images. B232 and B239 were sampled RGBA16F volumes of 64×64×64 and 64×64×32. B237 was a one-voxel RGBA8 volume. The old view check rejected all three.
- world72zde epoch 1059 recorded 88 shadow draws including 14 components. The detailed models now record with typed 3D views, 1360 bytes of ripple constants and two 144-byte records. The total varies with list population. Item 2 still lacks A833 and A832 at VS1423. The other pending calls include 9 ordinary models, 8 billboards and 48 arrays across offsets 14, 18 and 19. No partial slice was submitted.

### Mesh and surface ownership

Decoded the mounted pass 67 VS1631 and VS1228 programs locally. They agree through the ripple loop. PC12F0 and PC1868 load USER2+110h and +370h. PC19CC..1A38 multiplies by 90h, reads +8Ch, scales the T32 index by 32 and samples the selected image. Mesh bindings 12 and 21 use the existing material snapshot and a private copy of the active records. Binding 22 starts with the shared B228 plane, followed by the validated source textures. Binding 31 carries the resulting array length. The active loop count remains in the engine constants.

The water publisher and shadow reader share the 00938B10 selection logic. Shadow reads leave the context, serial and surface history unchanged. The fixed view check requires explicit TYPE_3D, nonzero depth and one array layer for volumes. A 2D request still requires depth one. [Canonical names](world72zde-names.tsv) and [reopen verification](world72zde-verify.tsv) cover seven sites. The named 00938B10 pseudo-C body was regenerated.

### Remaining wind work

The mounted VS6682 and VS6471 wind loops also read 90h rows at +8Ch. Check both sample sites at PC14A8/2CB8 and PC16F8/2EA4 respectively. These passes use a different mesh relocation and USER10 selector. VS6682 still needs A101, A611, B612, B24, the ripple array and sampler handling. Keep the paired tree material and queue word distinct from the mesh-only trunk. Resolve the 06037580 head branch separately.

## world72zdg wind caster resources

The 063487D0 array path selects a wind key before 06348F7A calls 001A8C70. At 06348A0D..6D the occupied proxy+100 record supplies the full key at +60. Missing records select key zero. Bit 23 at proxy+123 gates the two publications. This path uses the base key even when 028AC9A0 would select a resource extension.

| Consumer | Engine selection | Vulkan input |
|---|---|---|
| A611, hash 1948E9AA | 0650A360 probes D6FF2E0 with 110h buckets and 16-byte entries. D6FF2C8 is the miss owner. | Retain the selected buffer window and its element stride. |
| B612, hash 569D8396 | 06348AF6 probes CC65B40 with 190h buckets and 24-byte entries. CC65B20 is the miss owner. | VS6682 PC0AB4 and PC0AFC require the selected one-dimensional view. |
| A101, hash 922C726E | 0149ECD7 publishes 24 bytes to C2FCF50. 00927FE2 selects this record. | Read one element at stride 24. |
| B24, hash 9970316D | 00924BDB and 0648EDA6 pass C02F0E8 to 009316C0. | Retain the 2D sampled view at owner+28. |

Both maps compare all matching tags against the 64-bit key in ascending lane order before testing for the 80h empty marker. A matched null owner remains null. [Eight named sites](world72zdg-names.tsv) passed [ELF and IDA reopen verification](world72zdg-verify.tsv). All 16 affected pseudo-C bodies regenerated. The eight query copies and the Zword name store were refreshed.

The mounted trunk_wind pass 37 VS6682 and trees_standard_wind pass 26 VS6471 use USER10 for the selector and push word 11 for the meshlet base. PC0130 tests bit 27. PC01E4..0208 indexes A150 with the low 27 bits and extracts the group limit. The row stays on the GPU. The ripple constants, records, plane, image bank and count relocate to mesh bindings 18, 30, 29, 13 and 39. The four global sampler slots are 65, 64, 66 and 67.

Normal boot world72zdg recorded 87 shadow draws. The first trunk pipeline reached descriptor preparation. Binding 22 selected an R8_UNORM surface without a tracked writer. The first-read path interpreted device support for dynamic rendering as an open render scope. In caster_draw the descriptor barriers run before begin_selected_mesh_rendering. Graphics preparation now identifies that pre-pass point explicitly, preserves feedback checks and consumes the pending owner clear or the existing first-read initialization. Generic callers retain their conservative scope check.

For the paired tree pass, PS6423 PC0004..0038 reads its own A150 material word at USER11 and uses the resulting T32 index with sampler 67. The binder separates the fragment record from the mesh selection, rewrites the private texture index and supplies byte offset zero without modifying the shared engine row.

Normal boot world72zdh recorded the R8_UNORM 64×64 first-use clear before sampling, then 115 shadow draws. The offset 14 queue had no pending callbacks. One offset 18 batch built one of two pipelines. The second program was trees_camera_facing_wind pass 26. The mounted VS6401 and VS6471 binaries both hash to SHA-256 `91a0a1d6616aeb6200b16037fd15c8e3d1058ec33e8aa02004a150bd232a776c` and both use PS6423. Normal boot world72zdi recorded 131 draws and exposed a third alias, trees_standard_vehicle_clip_wind, in the one remaining offset 18 callback. The archive confirms VS6471 with PS6423 again. The binder now selects the contract by pass and stage pair and verifies both mounted hashes, the original linked effect and the scalar window before recording. The exact material and fixed state remain local to the selected effect.

The final normal boot world72zdj passed the staged boundary and alias checks and recorded 137 shadow draws at epoch 1293. The offset 14 and 18 queues had no pending callbacks. The first sampled R8_UNORM surface was initialized before rendering. Job 23 at 011EEE70 still refused the incomplete slice. The pending map contained 18 alternate array calls at offset 19, 11 ordinary calls at offsets 0 and 16, 3 billboard pool calls at offset 16 and the head component missing A833 and A832. List populations vary between boots. The capture showed loading art. World submission, GPU completion and presentation remain unverified.

### Alternate billboard path

For offset 19, follow 06349000 through 06349184 before selecting a draw. The retry gate at 06348E8F..8EAD excludes job 23, so the first matching owner and selector zero is decisive here. The table at BF2AF78 uses 90h buckets. After matching the low 22 bits, read the index at bucket +14h + 8 times the selected lane. The record starts at BF2AF68's pointer plus E0h times that index. Check the special path at 0634AD5E before interpreting an absent table. The two draw sites and shell ownership are described in [the row 180 owner](../../../crates/skylinevice-arena-host/src/sched/startup_row180_ph_g2.rs).

The local billboard_nobump archive entry is effect 6. Techniques 21 through 24 select wdcascade_draw, wdcascadeWind_draw, wdcascadeVsplit_draw and wdcascadeVsplitWind_draw respectively. The mesh ordinals are 14 through 17, paired with PS19 for the first two and PS20 for the latter two. Verify the live choice separately. The shared side contains 1948E9AA at field zero and 314B8C17 at field 12. Do not copy the trunk pass field offsets.

### world72zdk component and billboard shadow casters

Job 23 reaches the component through 0637A2EF and 05C4DC41. Keep the requested LOD alongside the model's resolved LOD. Source +378 selects the per-item override. Source +380 identifies a separate drawable row. Compare its selected pointer with the primary drawable and use slot three for a match. The auxiliary handle is the low 22 bits of source +C8 plus four times that slot. The first argument to 06037580 comes from the occupied entry for source +D8. The masked handle resolves the second argument independently.

The mounted VS 1423 has hash 2BFE595EEB23ACB7. USER4 offsets 80h, 20h and 60h correspond to F130, A833 and A832. The active branch at 06037816 takes 16 bytes at owner +48 and a view from the current bank. The fallback at 060376B3 follows the second argument through +10 and +28. Respect the untouched slot's inherited binding. A genuinely null storage view needs Vulkan nullDescriptor. The renderer must retain a real resource for a selected nonzero view.

The first run world72zdk hit the retail watchdog before this list. 08BD3B9D installs 08BD3A40, whose original bytes deliberately write 4D8BD421 to address zero. The delay remains unexplained. No watchdog code changed. In world72zdl, item 2 selected owner 1033D0F850 and fallback 108018AF400 at requested LOD 3 despite the inherited null slots. The run recorded 14 component draws with one pending model. In world72zdm the normal boot recorded 15 component draws with zero pending models. Slice zero recorded 139 draws before refusing the incomplete batch.

At 06349184, the alternate billboard path uses the proxy handle's low 22 bits and probes 16 tags per bucket. The record index selects a row of size E0h. The +CD and +8C tests precede the lookup at 06349687. The 38h-byte row in BF2AFA8 carries three **texture keys**. The first analysis named it a geometry row because the draw depends on the first result. 06509C70 actually resolves material texture references via the E556F70 tree, the E556F78 slots, bank array E5607F0 and reference table E76F230. The first null result exits at 06349693. The other results may be null independently.

The observed technique 24 is billboard_nobump wdcascadeVsplitWind_draw with VS 17 (B32855C32C93BAF8) and PS 20. Both stage binaries were decoded locally. At 0634A296, 0650A540 uses the final two commands per slice, selected by variant. Mode one addresses a 24-byte indexed row at source +58. Mode two uses the 16-byte rows at [source +80]+38 with the source +74 base. Retain the producer's GPU ownership and ordering. The instance count alone does not establish an indirect draw.

Canonical records for [world72zdk](world72zdk-verify.tsv) and [world72zdm](world72zdm-verify.tsv) cover eight sites each. Three fields inside larger data items are repeatable aliases on their containing items. The two batches regenerated 27 and four affected pseudo-C bodies respectively.

#### Billboard pipeline and resource evidence

The [world72zdn canonical batch](world72zdn-verify.tsv) added the texture-tree data names, first-result branch and second-key lookup. The existing function name at 06509C70 is preserved with the more precise texture role in its repeatable comment. The pseudo-C refresh covered 300 functions. Hex-Rays returned no body for 06DF5100. Its header records that limitation. All eight query copies were refreshed and Zword synchronized at revision 88.

The world72zdn normal boot selected three live texture objects in order, 1032787A00, 1032787A80 and 1032787B00. The same slice included two carried candidates at 0634FFD0. That family also runs the +80 and +88 virtual calls around 06344070. Do not send it through the ordinary transform-pair owner.

The world72zdo boot rejected VS17 as a fast-launch mesh stage. Its vertex IDs and interpolants use the regular graphics pair. The world72zdp boot lowered and linked VS17 and PS20 through the graphics binder, resolving the 68-byte BF2B146 record for the first pending callback. The first blocked layout had a vertex array at local 16 with count 28, fragment array 1 with count 5 and vertex buffer strides 0, 4, 18 and 22. The mounted regression also lowers and validates the three related pairs, VS14 and VS15 with PS19 and VS16 with PS20.

063497BD through 06349813 converts each selected texture view into a T32 index. The stores at 06349BA2 through 06349C59 combine the record fields with the texture dimensions. PS20 PC14, 6C and 80 read the first index at +38. Use the private copy when remapping the sampled atlas. VS17 PC8DC through 948 reads +8C of a 90h ripple row. Use the existing ripple snapshot and keep the descriptor counts local to each stage. The first version still needed the GPU command and the remaining descriptors.

In world72zdq the four buffer strides, ripple textures and atlas resolved. The vertex buffer was missing. The live shell selected at 0634A251 supplied the +8 vertex root in world72zdr. Vulkan created the VS17/PS20 pipeline with two push ranges and 12 descriptor writes. In world72zds all 28 writes resolved for the first selected billboard. A611 uses the selected record's wind key at +10h. B24 uses the common wind texture. The shared cascade resolver supplies frame, shadow and graphics table entries without constructing a synthetic component. This run recorded 140 other shadow draws.

0634914E and 06349151 read job and slice. At 0634A296 they enter 0650A540 as arguments four and five. The indexed path uses the last pair of rows in each group of [[source]+40h] entries. Jobs 22 through 28, 48 and 85 use the selected slice. Other jobs use group zero. The +58h base identifies the rows captured at 028C7274 and rebased into the native culling batch. Keep the 24-byte spacing and exclude the trailing sentinel. The GPU command begins at the selected row, with the original +10h index root of the unit shell. The mesh command branch with a 16-byte stride has a separate contract.

World72zdt recorded indexed indirect billboard commands and left no pending offset 19 callbacks. Its 153 shadow draws are recording evidence only. A review of the culling writer found that the fifth lane at source+48h is GPU output. The original host copy could read stale data. The corrected owner uses the same finalized culling storage as the indirect command, with the original frame, device, table and unique owner. It validates the per-record lane count captured during layout. A misaligned storage offset requires a GPU copy into an aligned range. Both buffers are retained through retirement. A null source still follows the engine's existing view selection. The atlas remains unverified until the entire slice submits and its consumer completes.

World72zdu passed the staged gates and normal title startup through the loading artwork. Job 23 recorded 158 draws on the first shadow slice, including 18 indexed indirect billboards and 15 components. No offset 19 callbacks remained pending. The incomplete work was five ordinary models on offset 0, four on offset 16 and seven pool callbacks on offset 16. See the local log `target/ps5-kyty-world72zdu.log.err` and capture `target/world72zdu-frame.png`. The two remaining callback families still prevent submission.

### world72zdv particle systems and ordinary model shadows

The 0637BE10 callback resolves a particle system. The former pool lookup stopped before the two calls to 02644860. The [verified particle names](world72zdv-verify.tsv) cover both calls, the registered predicate and the independent lane exclusion. For jobs 23 through 26 the phase is 6 or 7. A registered 081D36A0 predicate checks the slice mask against the union of the two lane phase bytes, the update bank against system flags, and TLS -1324h against the lane view byte. The lane disabled and alternate view bits also apply without a predicate. A selected system still requires the emitter walk. Keep it pending.

World72zdv reached job 23, recorded 156 draws and left zero particle entries pending on slice zero. It also exposed two intermittent carried model callbacks at 0634FFD0. Zword graph 1822627eb2391841114342f3b384fe1825e9f76f0027ec2ed3482a460792f395 and decompilation 7c91d07d86722030f993debda70a1620dddda8f3fcf70272ed0b585eea7933b4 are partial. Checked the predicate and phase branches against the original ELF. Reopened IDA to verify eight sites, refreshed six pseudo-C bodies and eight query copies, then synchronized Zword revision 89.

#### Model selection and recording

The [ordinary model batch](world72zdw-verify.tsv) adds the camera test and override sites. 0634FD60 decodes the pair at +40h and +80h. The nonzero TLS bounds callback during the first slice selects 06347B00. It classifies local bounds against the camera and optionally transforms the box into world space for additional groups at BE85980+1450h. Job 26 retains the ordinary callback when the opposite bank's byte at +61B0h has bit 7 set. Keep the transform and classification local to this proxy.

Offset zero uses input 32. 011E66E0 publishes the pass material in TLS -E8h. 011EF6C6 calls 011F1A40 with arguments 0, 0, 1, selecting profile zero, column eight before the list profile changes. 002E0F30 walks the models in reverse order. The original material mask selects each geometry and the override supplies the program. In world72zdw the first callback selected 14 cascadeshadows pass 0 packets with VS28. The direct selector occupies USER[8] bit 28. The meshlet base follows at word 9.

Offset 16 uses the ordinary model material after the override clears. The first world72zdv example selected standard pass 35 from profile 12. The mounted VS2679 and PS2971 code hashes are 718c64d0e8ecd9b3 and 98e325c3d0d050ae. PS2971 PC10 reads the A150 scalar record at USER[11]. PC38 uses the sampler at +430h. The private pixel bank uses local bindings 4 and 6. The first mesh selector is USER[10]. World72zdw left no pending offset 16 callbacks. The original ELF and refreshed pseudo-C resolve branches omitted in the partial Zword decompilations of 06345A20 and 011F1A40. Verified eight sites on reopen, refreshed seven pseudo-C bodies and all eight pooled databases, then synchronized Zword revision 90.

World72zdx recorded 190 commands on slice zero. The two ordinary model routes supplied 28 override draws and two material draws. Offset 16 also selected a particle system that survived the phase tests. This run stopped before submission. The ordered and distance-sorted walks at 02644860 both test the rule word at +0Ch, then the generation and live bits for the handle at system+8+12*i. The native walk reuses the pre-render emitter registries. A live virtual predicate, a draw slot or a system callback still needs its owner before this pass can close.

#### Particle emitter selection

World72zdy reached one unsorted live emitter with predicate 08D1A750 and rule dispatcher 08D28980. Both optional system callbacks were empty. The boot recorded 189 draws, including the same 28 override and two ordinary material draws. The window still showed loading art. The verified ELF uses two inline count implementations before reading rule bits 27 through 29 and the per-lane disabled byte. The dispatcher's two walks use a packed module array with popcount indexing. Keep any selected module pending until the native owner can preserve its material and draw.

Zword returned partial graphs 1651ac4b739c8986342a3923519696d43443f3b8f74bdf1d0657df62fba3d8d7 and 6b0680179a9e635ce9cd402b93557c1848ce8769753259a91cb2af86e935c4f6. The corresponding decompilations were e89e529a1cd9ac9d18b41d94c5c01fdf81d81f6c417b9faf65480cd6606d1785 and bfe0115296c363bff39e4c5e209291b5a560d1838733e7e3b36fdb28bb42c3a7. The vector comparisons at 08D1AC0E and 08D1AC13 are opaque there. The original ELF shows two sets of four planes. The count and disabled checks precede this callback.

The [verified emitter batch](world72zdy-verify.tsv) covers eight sites. IDA reopened with all names and comments intact, five named pseudo-C functions regenerated without fallback, eight pooled copies refreshed and Zword synchronized at revision 91. For the installed 081D3AF0 target with adapter 081D42B0, 08D1AA35 excludes phases six and seven when rule+411h differs from one. The other arm uses 09D5FCEC entries six and seven to test lane+2E0h bits 4 and 5 respectively. Both require the slice bit at +2E1h. These are necessary tests. Surviving predicates still require the earlier camera and module checks.

World72zea and world72zeb recorded 188 and 191 draws. One surviving emitter exposed a candidate bit 29 module at 08D37E60. It was identified through the live packed array, before dispatch. The original ELF at 08D28B47 and 08D28BB4 removes the disabled mask at +1B0h, retaining the original +180h flags for rank. The module checks emitter+370h, module+14h, the active thread phase marker and emitter+374h before requiring a positive bank count. The marker at 02644912 is active in both shadow phases.

Zword graph c3128c55fc4718701b9a3fc0fe7ca7e0bfdff3cff57d0aabfbd89e1806fa7533 and decompilation 0abab7d734eac27718a09b3b5c3034e50c72eb944b386d0662f950c8d4f800bc are partial. Verified the module branches directly. For a selected model, 08D38F3C uses 002E0F30 when the thread marker and the override in TLS -E8h are present. Otherwise 08D38F64 uses 00322D80. Both take the drawable at local +8 and transforms at +1E0h and +150h. These are the same material operations as the ordinary model route, with transforms produced by the particle module.

World72zec recorded 191 draws. One surviving module remained after the disabled-mask and count tests, with emitter dispatch slot +20h at 08D22370. World72zed then ran the original CPU predicate via its verified slot with the shadow phase and slice mask in TLS, restoring both afterward. It accepted the emitter. This establishes that this instance needs the remaining model producer. Do not treat it as an empty system. Job 23 recorded 190 commands including 31 override draws, two ordinary material draws and 18 indexed indirect billboards. No first-slice submission or GPU completion was observed. The captured window showed loading art. The staged ABI checks passed and the focused five-crate test run passed 1,046 tests with 17 ignored.

#### Second shadow slice

World72zee cleared slice zero with 186 recorded draws and no pending entries. Slice one recorded 97 before two prop_batch entries at offset 16 and one trees_standard entry at offset 18 stopped the job. A clean slice in this run does not establish a particle model draw. Emitter selection changes across boots. The new model producer retains the CPU ordering from 01A17840, the bit 26 override array, per-row +7Ch drawable index clamping and 256-row batches. Transform and material callbacks are still outstanding when a batch is selected.

Extracted prop_batch pass 39 from the local PS5 FXDB. VS1852 and PS1986 hash to a31895d478156bfb and ea4f44a7e67f76ca. The mesh queue and pixel scalar need separate bindings for the shared A150 slot. PS1986 uses USER[9] and the sampler at +430h. For trees_standard pass 22, VS6441 and PS6390 hash to 2fd68b6842dc074b and e9154eb7a8df258f. The mounted selector decoder returns USER[10] at branch PC140. The two typed list reads at PC1F4 and PC22C require the indexed unsigned queue path. PS6390 uses USER[11].

The [module database batch](world72zed-verify.tsv) promoted the 08D37E60 alias to RenderParticleModuleBit29 after the predicate was observed, named the drawable and both material sites, verified all four on reopen and regenerated seven pseudo-C bodies. All eight query copies were refreshed. Zword revision 92 resolves the new function by name.

World72zef recorded 188 commands on slice zero and 100 on slice one. Both mounted pairs lowered and linked. Both then exposed the same missing material split at USER[2]+3A0h. The fallback at +560h points to another layout. For VS6441 the indexed queue and wide selector coexist with a single mesh sampler at +400h. Binding 13 is a storage buffer and must remain available to that pass.

World72zeg and two replays of the same staged image selected a drawable with the instanced flag. The ordered batches contained four, four and three particle rows. The bit 29 module groups by drawable after sorting in 01A17840. The thread camera marker is scoped to the job. At 08D387CD the instanced route supplies a pointer block containing 256 pointer cells followed by the signed count, the module and two positions. Both positions use E7908B0 + 16 * thread in the active shadow phase. The CPU writer at 08D39390 advances the destination by 80h per row. The next consumer is the C0 semantic from E383E9E. Retain the records until the native draw can bind them with its material, camera and instance count. A nonempty CPU batch is insufficient to close the slice.

World72zeh recorded 189 draws on slice zero and 103 on slice one. The prop material binding error cleared. VS6441 required a compact version of the existing ripple bank. In the mounted code PC07D4 loads the plane, PC07F4 loads constants, PC0870 loads the record table, PC0A64 multiplies the index by 90h and PC0A84 reads +8Ch. The linked pass assigns constants and records to bindings 6 and 10, the plane to 8, the image array to 11 and its count to 19. The [verified particle producer sites](world72zeg-verify.tsv) include the sorter, grouping and instance writer. All seven sites verified on reopen. Seven named pseudo-C bodies regenerated without fallback, eight pooled copies refreshed and Zword synchronized to revision 93.

World72zei and the same-stage replay world72zei2 recorded 193 and 192 draws respectively before a selected particle model stopped slice zero. The active CPU writer produced three and four records respectively for semantic 1009h, with 180h and 200h bytes. The instanced path now needs its drawable filter, material callback and draw at 08D3887C calling 003292E0. The earlier override and ordinary material calls at 08D38F3C and 08D38F64 apply to the individual model path. The current instanced results are CPU records only. Neither run exercised the final compact ripple binding on slice one. Both windows showed loading art. The final focused tests passed 1,048 with 17 ignored.

#### Instanced model draw contract

Zword returned partial graph aeb86c599ace9e66962de46064ddc47bb43f192a27c855749c2ec50638785646 and decompilation f789b22fd1c5e1fd0fb530dd1be92bb01675055d375198f2896749f1b9eebda7 for 003292E0. The original ELF and the [verified sites](world72zej-verify.tsv) establish the inputs. 02644E06 and 02644A82 publish DrawParams.kind and DrawParams.view_kind at manager +295E8h and +295F8h indexed by four times the TLS -144h thread byte. The previous native predicate left those fields stale. World72zej scopes them to the live predicate and restores the previous fields and TLS even on failure. The later draw must carry the same view_kind explicitly.

08D3887C takes lane zero and a positive instance count. 003292E0 publishes the drawable to TLS -A60h, intersects the exact lane mask with view_kind and requires both low and high portions. It walks nonnull models in ascending order, with the per-model callback in TLS -AB0h when present. For selector three, 003293E4 supplies the instance count to 00313920 for the prefix. 00329589 supplies it on the stack to the mode-four tail. Preserve the material filter at 08D3856D, the instance binding and the camera update before 08D3887C. This is separate from the individual transform path at 08D38F3C.

World72zej recorded 189 draws on slice zero. The same four 128-byte rows survived the manager correction. The first missing operation remains their material selection and Vulkan draw. The early timed screenshot was black. Startup later logged 450 movie frames and reached the world scheduler. The previous world72zei2 screenshot showed loading art. No completed world submission was verified.

#### Instanced shadow recording

World72zek followed the 08D3856D drawable predicate through E790720 and 081D4A90 to 081D4AF0. The first nonzero lane tests bit 3 for phase 7 or bit 0 for phase 6. The empty target 01914620 returns true. The selector 3 prefix at 003292E0 uses 00313920 with no proxy transform. The model view at +34h, material index through +20h, masks at +3Ch and +39h and profile at state+125D2h select the prefix. See [verified names](world72zek-names.tsv) and [checks](world72zek-verify.tsv). Fresh IDA reopen verified seven sites and five pseudo-C bodies. Zword revision 95 has 16,242 names.

Mounted standard_inst_dynamictint pass 19 uses VS112 (9777d55c899a8548) and PS203 (f414238afad0fc79). VS PC60..70 takes the low 17 bits of M and PCD4..144 divides the flattened group ID into instance and meshlet. USER[8] bit 28 is clear. PC3C8 uses USER4+30h through A1026 dword 6 for contiguous 128-byte semantic 1009h records. PS PC10 reads the private alpha bank from USER9 T32, sampler +430h. The native owner leases the upload and checks M times N before issuing the mesh command. Individual draws, sorted multi-rule selection, hooks and mode 4 tails remain open. Verify the camera byte at +715h and E790740 callbacks at 08D38374 and 08D38830 separately.

World72zel hit billboard technique 22 first. Normal replay world72zel2 recorded four particle rows in one draw and reached job 25 with 189, 104 and 482 commands on successive slices. Slice two still had ordinary, trunk, tree, billboard and callback gaps. No completed world submission or visible 3D yet.

#### Third shadow slice

World72zem selected 0634FD60 ordinary models with input 1, kind 0 and no override pass. This uses the same 0634FEF0 transform pair and 06345A20 selection as kind 3. Input 32 with a nonzero override stays separate. Billboard technique 22 uses VS15 and PS19 with the existing ripple rows and scalar bank. The normal run cleared the ordinary and billboard refusals, recorded 189 + 105 + 497 commands and exposed both foliage layouts before submission.

The mounted trunk_wind pass 33 VS6680 (51692d657d1028aa) tests USER10 bit 28 at PC128 and reads the typed queue at PC1D4 and PC20C. Use the list owner, B612 at stage 1 dword 14 and sampler fields 65, 64, 66, 67 at bindings 32, 33, 34, 36. The linked constants, records, plane, image array and count are 16, 28, 27, 12, 38. Pass 37 uses the direct route. Trees_standard pass 26 VS6442 (e75e86e82edf2a76) and PS6391 (5cc0c16e4a9aa6dc) split A150 at +3A0h, use sampler 64 at binding 18 and ripple bindings 10, 11, 8, 12, 19. Binding 9 is F17. The storage and ripple owners share the layout selection.

The three other callbacks are separate owners in [the proxy contract](../native-world-list-contract/proxies.tsv). Keep the 0634FFD0 pre/post pair around the carried model, including 06344070 lane filtering. Preserve the 0638A010 prologue before 0638A060 and its B06h and 844h gates. For 063509E0 check byte +2F4h bit 1 and dword +228h before the transient scope. These candidates cannot use the ordinary model transform path by default.

World72zen passed the staged gates and ABI check. The normal boot recorded 192 + 107 + 495 commands including one five-instance particle draw. No array or ordinary refusal appeared. Counts vary between runs and successful array draws do not log individual stage IDs. Job 25 still stopped on four alternate, four carried and one transient proxy before world submission. Loading art remained on screen.

#### Transient shadow array handoff

The world72zeo normal boot reached three active callback families in job 25. 0638A010 enters 0023CC20 before looking at +B06h bit 3 and the group count at +844h. Current roots are declared through the renderer block. With +B08h bit 0 clear the cascade retains FFh. Input 1 with proxy LOD enabled and below five takes the 0638A20D exit. On this run kinds 0 and 3 had nine and twelve groups in the first logged examples. 0638B780 snapshots the pointer vector from +848h with optional sorting. Its 0638BB24 loop requires child+5Eh bit 4 and a positive D8h method result before the 40h draw. A count of eligible children alone cannot certify this callback.

The carried model at 0634FFD0 had lane 3, view intersection 201h, no override and LOD 16. The pre, predicate, setup and post targets were 028AC9A0, 01914620, 000012D0 and 0634FAB0. 0031E420 observed non-null +140h and +190h, count five and index A843Dh at +19Ch. Preserve the carried transforms and the conditional candidate table path.

063509E0 returned early only for disabled or zero-length work. The active proxy had +228h = 12Fh and a local +290h view with semantic B7Dh. 06351015 passes selector zero to 001A8C70. The inlined 06348480 callback uses a shared view or 16-byte CPU records, with the second stream falling back to the first. Its skin flag comes from +2B8h bit 6. 001A9E50 calls 001AD5D0 before advancing the geometry base by model+36h. 0653AA10 supplies a separate dword vector at +2D8h. The +2F4h bit 2 scope and optional TLS profile override still require explicit owners. See [site evidence](world72zeo-names.tsv) and [fresh IDA checks](world72zeo-verify.tsv).

World72zep selected grass_batch_wind pass 9 from this path. The mounted VS484 (4ab8a4fe7fee753e) and PS490 (8d48a7c03915b965) share A150 at +3A0h. The mesh selection and private pixel row require separate bindings. PS PC10 reads USER11, PC30 selects sampler 67 and PC38 indexes the local image array at binding 2. Ripple constants, records, plane, image array and count map to 14, 25, 24, 26, 39. The keyed transient image at 06350ECE uses 110h buckets with 16-byte records. Also observed standard_fur_ground pass 33 with VS4643 (fb3022de6329608a) and PS177 (d2b31409b9537fe8). This pair uses the direct USER8 selector and USER9 material offset.

World72zeq confirmed binding 9 stride 16 and the dword vector at binding 3. Five other bindings were unresolved. World72zer bound the typed +290h misc alias with stride 8 and an initialized lease, A106 from the same 248-byte E836D48C lane as CS629/639, and A71 from the 200 x 60-byte 07538BFC publication at 00925A75..25AD0. The remaining mesh inputs were A37 and B173. The former uses the lazily resolved EEF0103B key at 00927E27 and the 041574C0 structured object. The latter is 861C93F6 registered at 0654DEC9. VS484 PC1CC8 reads the 0092E80B image publication. The 0654F5B4 writer selects dictionary entry 17A0D013h or its engine fallback.

The first alternate group list on world72zer retained one 07D14890 and one 0032AF00 draw method after the 07D12110 and 07D151E0 predicates. The former still tests parent +374h bit 6 and the latter tests child +11Ch bit 0. The method inventory is read-only and the draw remains pending. In addition, the optional ordinary +123h bit 19 path calls 01F1E950 at 06345EB6. Preserve its culling and TLS mode changes before using the regular material path. A separate boot saw the billboard record +68h view absent. 0634A066 selects a null binding in that case, so a native owner still needs the actual null-read semantics.

Canonical world72zeo verified eight sites after fresh reopen, refreshed ten pseudo-C bodies with no header fallbacks and updated all eight query slots. Zword revision 96 verified 16,245 names.

World72zes passed the stage gates, ABI and PE checks. Normal startup played 450 intro frames. Slice two logged one recorded transient draw at 10346CD9A0 with no transient refusal. Across the three slices 188 + 102 + 497 commands were recorded. Four 0638A010 and four 0634FFD0 callbacks remained pending on job 25. Loading art was visible. Neither the world submission nor the resulting shadow content is verified.

#### Carried shadow models

Job 25 calls 0634FFD0 through the range 54 list. The outer proxy supplies
the visibility mask. 0031E420 uses the owner at +140h and its drawable at
+18h. The positive-radius path keeps ascending model order, prefix and tail
ranges and the selected material group. For the shared table at E639E08,
0031E8FB checks the material declarations for A18FB8B8. With no pass override
and no enabled entry, 0031EE2F takes the raw pair through 00322D80.
Otherwise model byte +33h selects a 48-byte pose from +190h, subject to the
+14h and +35h exclusions and the count. The current pose feeds culling.
The current and previous transforms feed A282, indexed by model within
the proxy. Member traversal and alternate origins remain unsupported.

The world72zet normal boot reached the shared table. On world72zeu both
passes on the first carried model received the same uploaded A282 slice.
The next failure was the indexed buffer load at PC 1E8 of main 0-1849,
used by prop_batch_dirt and prop_batch_standard_fabric_dirt pass 32.
The local extract from F:/GTAVIPS5/shaders.rpf has SHA-256
`f600fcc6330e35594159871377877256d28a26d11a56ad261d98f4b3e733e412`.
PC 130 tests USER[8] bit 28. The outer branch at 138 jumps to 228
over both typed loads at 1E8 and 220 on direct draws. Bit 27 chooses
between two queues. Keep both reads for list dispatches. Direct lowering
requires the outer bit clear and preserves the group and instance math.

Alternate children still need their own material path after the parent
+374h bit 6 and child +11Ch bit 0 tests. Ordinary bit 19 uses 01F1E950.
Without a matching spatial component the threshold is zero. TLS -10D3h
selects a skip when equal to one, otherwise selector 4 calls 0031CB40
with mode zero for both ranges. Tagged components require separate handling.

[Canonical labels](world72zet-names.tsv) and [fresh reopen](world72zet-verify.tsv)
cover nine instruction sites. The three containing functions were regenerated
locally with Hex-Rays. Zword lookup confirms ReadCarriedModelPoseIndex.

On world72zev the direct program built. The first missing inputs were
A[736], A[733] and A[1266] on both passes. 028ACBB0 invokes 0633FF90
with the proxy before the draw. Flags +123h bits 11 and 12 select the
single-instance path. The row 180 native aliases C08BAF8 and C08BB08
supply BF6EC40 and BF6EC42. The +D0h and +D8h pointers each name a
single 64-byte row. 066FF840 and 066FF9E0 publish those rows to C08BBA0
and C08BBA2. Match semantic IDs from the mounted engine at draw time.
The two row 180 aliases own their leases separately from the inline rows.

For the next alternate child, 07D14890 chooses the 70-byte block at
+60h or +A8h through 07D11FD0 on shadow jobs. Owner pointers are at
block +30h and +38h, packed selectors at +40h and +42h, signed LODs
at +44h and +45h. The +60h pointer alone cannot establish an empty
draw. 07D12840 takes the owner drawable at +18h or traverses members.
003324B0 checks LOD and list before splitting three 3-bit indices
through 00316860 (7 means absent), or using 00309B60 for a negative
packed selector. Job 25 bypasses the profile override at 003328F3.
0032AF00 instead tests member +8Ch low three bits for 2 at 0032B311
then dispatches through the child's +130h method. These are static
edges. Preserve the separate pre/post scopes until verified.

The world72zew run resolved all three missing buffers. The remaining
stride claims were checked before the push owner could validate and
consume them. The world72zex build moved that check after the typed
push operation. It recorded two direct draws per carried object on four
objects, each using the shared-table raw pair. Shadow slices recorded
187, 101 and 508 commands. The four remaining 0638A010 invocations
blocked submission. The non-default pose table is covered by tests,
without a live composed-pose draw in this run.

[Single-instance producers](world72zew-names.tsv) and the
[reopen check](world72zew-verify.tsv) cover ten further sites.
World72zew also selected spatial tag 41 with method 0572EA20,
flags Bh, TLS -1323h equal to one and -10D3h clear. 01F1E950
compares distance from the active camera to the transformed owner
box against the maximum enabled threshold. For near objects the
06347DB0 callback looks up the material type at component +18h,
applies the effect and XY tests, and can force mode zero or advance
a flagged output geometry. The direct path keeps source material and
output index distinct. The Rust distance uses a square root and may
round differently at the threshold from the retail reciprocal estimate.

World72zey recorded 186, 101 and 510 commands. The four carried
objects each recorded two draws. The five pending 0638A010 calls were
in offset Dh. The first 07D14890 child had lane 0 and packed 7FF8h
(model 0, then two absent indices). Its sibling 0032AF00 selected
037492A0 at slot +130h. Job 25, input 1, proxy LOD flag clear and
parent flags D2h lead to the normal snapshot walk at 0638BB24 when
TLS -10BCh is zero. For the primary child, 025FE830 reads the current
pose table at parent +1A8h, and uses the next 16-byte descriptor for
the previous table when valid. Child +29Ch bit 0 can replace the matrix
pair. Check C62C470 (12 bytes from child +280h) and C62C472 (84 bytes)
against each selected pass before reusing a model binder. The secondary
child checks availability for +18h, +20h and +28h separately. A pointer
alone does not establish a live resource.

The [world72zey name batch](world72zey-names.tsv) and
[reopen checks](world72zey-verify.tsv) cover ten entries. The canonical
export and the eight query copies were refreshed. Zword revision 98
verified 16,256 names.

#### Independent world draw submission

Range 54 previously required every proxy to record before leaving the
slice. A selected alternate proxy with no native draw now contributes a
CPU-only outcome and a skip count by slice, list and method. An empty
selection still has a separate count. The slice closes through normal
state restoration and upload flushing. Failed list walks, incomplete
slice updates and command recording errors still fail the operation.

Ordinary, particle, array and component casters advance fixed state in
pass order. Only ready packets enter recording. Array commands keep
their corresponding packet indices after compaction. MV-07 no longer
uses an earlier omission to suppress later batches. Job 65 logs missing
pipelines by material and stage. A ready pipeline losing its set still
fails preflight outside the existing 0-5136 exception. Partial depth
does not publish the complete receipt used to build the depth pyramid.

World72zez passed the staged checks. Slice 2 logged four alternate
skips but list 7 still aborted on an ordinary selection with 11 prepared
passes. Moving unsupported selections ahead of upload kept real memory
and recording failures separate. World72zfa recorded 191, 105, 510 and
239 draws across the four slices. Job 25 continued with four alternate
skips. Job 26 stopped at list 5 on a carried selection with flags 2 and
mode 1. This was a pre-draw selection refusal. Carried overrides, member
walks and unsupported pass selections now return a typed missing draw.
The actual member traversal remains to be implemented.

The [draw break harness](../../howto/boot-howto.md#pause-on-skipped-world-draws)
pauses inside a recoverable omission. The old status 2 gate at 08BD23B0
is too late. At that point the job owner has already returned an error
and its command recording scope has closed. No return status is patched.
The canonical batches regenerated and verified 3, 10 and 40 pseudo-C
functions respectively, with no header-only fallback.

World72zfb and world72zfc used the same staged PE (3346fa4ccae0),
each with a fresh boundary report. Build, attachment, ABI and publication
checks passed. The six-crate focused suite passed 1,103 tests with 18
ignored. The controller rejected stale and conflicting requests. In
world72zfb ticket 22892-1 stepped past 0638A010 and no second matching
site was reached. World72zfc continued ticket 24252-1 at 0634FD60.
The other skips then logged without pausing. The four slices recorded
187, 102, 507 and 240 draws with 2 ordinary, 5 alternate and 7 carried
proxy omissions. Job 65 recorded 959 draws in 18,647 groups with zero
omissions. Both captures show loading art.

Both runs reached MV-08 row 36. In cascade_live::minmax all four outputs
resolved (R16_UNORM mips 0, 1, 2 and R16G16_UNORM mip 0). The sampled
1024 x 4096 depth atlas had tracked depth attachment writes. Selector 1
requested [32, 128, 1]. The function currently ends in an unconditional
refusal. It still needs the actual CS131 dispatch with a generation-matched
writer, transition to sampled access, storage barriers and retained views.
The tracked access alone cannot prove all slices completed. The selected
early classifier at 0643AC90 also lacks its argument and quad outputs.
No world GPU submission, completion or visible gameplay was verified.

### Range 54 ordered shadow materials

In world72zfc the ordinary 0634FD60 proxy on slice 2, list 7, selected
11 ready mode 0 passes followed by three mode 4 setup hits. The all-material
check discarded the ready passes. The native material scan now preserves
those earlier packets when all surviving tail items require setup and none
were forwarded. Interleaved spans, scan errors and mixed decisions cannot
use this route. The list records the actual draw count and keeps the proxy
pending. Pending lists cannot credit their slice to the atlas tracker.

The original call at 003129AF (E8 5C 00 00 00) and the compare against 16
at 003129B7 follow the no-callback mode 4 selection at 003129A4. The staged
entry 00312A10 remains stock. Its interior hooks at 00312B1C and 003130C2
use the stock setup frame and TLS accounting. The original r54prefix run
had no corresponding Prepare operation in the ordinary proxy.

Normal boot r54prefix recorded 11 draws for object 103603C9E0 before
reporting the three missing setup operations. Slice totals 191, 105, 532
and 239 vary with the workload. Only the per-object log isolates the change.
Slices 2 and 3 had pending proxies. MV-08 row 36 still refused CS131 before
four storage writes. The early PNG was black. No world submission or
completion was observed.

### Range 54 split meshlet lists

The two visits to an ordinary proxy have different duties. In 000AF2A0
selectors 2, 3 and 6 start Prepare with an empty reservation and set the
capture byte (000AF328 and 000AF332). A column 16 hit can reserve through
bin 4095. Each block at 003130C2 uses the global cursor modulo 16 and
the local block number times 32. The native list passes the material,
geometry, wrapper and selector to the same recorder as the interior hook.
It initializes the table once, flushes full groups during recording and
uses the existing CS674 list-tail route at the Prepare barrier. Failed
capture cannot authorize the subsequent indirect reads.

Execute starts at 000B1904 with a fresh first bin and previous count.
00312E39 advances first by the previous count. 00312E5A requires the new
end to be strictly below 4096, otherwise it clears count and returns 16.
For mode 4 the consumer at 003129DB uses column 12 (0009B284). The
ordinary shadow path checks the selected passes and same-frame, same-command
CS674 range independently. It still withholds the indirect graphics draw.
The bank receipt proves recorded writes to a range, not which material
produced them. Keep 00312A10 uncovered for the other callers.

Zword reported partial output for 000AF2A0 (graph
`7e759984f9b3720bbfb8a10a78379b3707d71da4013b4a4ebc1709dc8231cbda`,
artifact `0b90739b0b9c62061649f229a19847605c0fba40740c64ffd92cc3684ad8e3f4`).
The 00312A10 IDs match world67a. All six [instruction sites](r54bins-names.tsv)
matched the ELF, baseline and staged PE and passed [fresh IDA verification](r54bins-verify.tsv).

Normal boots r54bins and r54binsb did not select list 7. In r54binsc,
slice 2 list 7 selected object 1034FB0550. Prepare recorded material
10843A57D60 (standard_uber_4lyr_dpm_dfm_dm_hbb, CS2319 pass 24,
first block seven groups) and flushed three bins. Execute observed
CS674 receipts for bins 0, 1 and 2 at geometry indices 54, 56 and 58.
Profile 10 column 12 selected effect 684, selector 19, pass 23 for all
three. The mounted scan in target/world73scan/archive/coverage.tsv maps
that pass to wdcascade_drawtessellatedmeshlets, VS 0-5146, no pixel
stage (FNV-1a e2e084eba232af10 in model.tsv). The scan lacks a proven
model list selector. Join the per-item capture identity to that graphics
consumer before recording the three indirect draws.

The mode 0 prefix recorded eleven draws once. The previous two pending
visits were Prepare and Execute, so those counts cannot be added as two
independent batches. Slice totals were 188, 104, 518 and 238. The PNG
shows loading artwork. MV-08 stopped at CS131 with four views resolved.
No world submission, completion or visible gameplay was verified.

### VS5146 shadow bins

The original ELF contains `C1 E0 15` at both 000AE95C and 00307386.
The immediate is 21 decimal. At absolute bin 16 and local index 1,
USER10 is 00200060h. The indirect XYZ byte offset is 528 relative to
the native bank. This distinction matters for materials with multiple
bins. Each of the three visits to the same material in r54binsc used a single bin,
so those observations alone cannot verify the high field. See the
[reopened canonical database checks](r54vs-verify.tsv).

Main effect 684 pass 23 has one mesh stage and no pixel stage. The
mounted side record maps USER[2]+100h to A hash 4DC1BCCC and +B20h
to C hash E75C234D. The shader loads their descriptors at PCs 38h
and 1B4h. Both need the unsigned views of the CS674 metadata and pool.
The paired pass 9 uses different field offsets. Preserve its own link.

Execute checks the retained geometry and material publication against
Prepare, then checks the CS674 range in the recording frame and command
buffer. The mounted pass test verifies the bank mapping after binding
relocation. The other four candidate inputs come from the scene pair,
first root and placed geometry. The plan reports missing inputs and
leaves the draw pending. In particular, the dynamic image array at
stage-local binding 9 and its count at 25 must agree. Bindings 20, 21
and 24 need global samplers. A valid indirect range alone cannot publish
a cascade depth writer receipt.

### Alternate cascade child selection

The 0638A010 snapshot can contain several children with identical
virtual methods. Keep each occurrence, including repeated member
pointers. This is snapshot order. The optional group sort and the
per-child render scopes still precede actual recording.

* 07D14890 passes parent+1A8h to both regular owner calls. For positive
  root radius, 07D12DBD combines child bit 10 at +29Ch with parent+1CCh.
  Exactly one selects owner+D8h, with FFFF mapped to index zero.
  The possible third call at 07D14E24 uses parent+1D0h and a different
  packed argument. Track it separately.
* For nonpositive or unordered radius, 07D12EC7 walks a signed count.
  Parent+298h excludes members unless +B06h bit 5 is set. Parent+218h
  chooses a word from each pair at member+22h. Here FFFF skips the
  member. Both routes use a 110h drawable stride. At 003324E7 a valid
  lane selects a model list pointer at drawable+50h+8*lane.
* 0032AF00 splits at 0032B052. Keep both special cases pending.
  In the ordinary list, 0032B311 selects low bits 2 at member+8Ch.
  The observed virtual target 037492A0 has an inline specialization.
  A missing primary can still continue through 0032E55D in state 3.

The [canonical reopen](r54alt-verify.tsv) verified seven names and
comments. The first boot hit the frame watchdog at 08BD3A40. The
same build on r54altb selected positive-radius list 10842DB7700 and
ordinary member zero 114EF38880 through virtual target 037492A0.
Indexed selection has fixture coverage only. The alternate draws
remain pending. Range 54 recorded 190, 106, 518 and 241 draws.

Slice 2 list 7 prepared and flushed three bins in frame epoch 996.
The VS5146 handoff resolved bindings 0, 2, 14, 11, 6 and 3 for each
of (word, byte offset) = (0, 16), (6, 48), (12, 80). The 11 mode 0
draws recorded once. Bindings 20, 21 and 24 asked for global sampler
slots 64, 67 and 66. The dynamic image array includes further fetches
at PCs 1858h and 1A74h through 1AC0h in addition to the one at 75Ch.
Do not substitute the single CS2319 capture image for the whole bank.
MV-08 row 36 stopped before CS131 and world submission.

### VS5146 material and geometry inputs

The mounted mesh-only shader at effect 684 pass 23 reads six flat
T32 IDs. PC 015Ch loads the class 0 7B09BD38 record at USER[2]+3A0h.
PCs 071Ch, 180Ch, 1924h and 1A40h read words 3, 2, 0–1 and 4–5
relative to USER11. The linked scalar range starts at USER10.
002EBC47 masks the binding ID, 002EBC58 separates compute and
002EBC65..6A adds graphics ID 1 to the scalar base. Use the existing
depth plan's prebuilt snapshot. Preserve the title's record and its
tail while rebasing the six private indices in destination order.
The remapped record, array and count correspond to original bindings
7, 9 and 25. Resolve every image before publishing any of the three.

0009BB22..34 loads the output geometry after the callback decision.
Use that geometry for both the inline USER8 vertex span and the
placed meshlet view. Keep the source identity for Prepare. A callback
or Path A still needs its own continuation. Mesh push words 10–14
carry the bin scalar, private material offset zero, direct meshlet base
zero and the metadata and pool strides from the two leased UINT views.
The mounted test verifies this layout and the four ISA loads.

The r54mat and r54matb boots did not select list 7. On r54input,
slice 2 list 7 selected indices 54, 56 and 58 in epoch 1290,
generation 429. Each bin resolved 13 writes, including the vertex at
4, samplers at 20/21/24 and the record, six-view array and count at
7/9/25. Each had one push payload, material offset zero and no pending
owner claims. Two immutable samplers require no writes. Eleven regular
slot bindings still need resources before the draw can record.

| Binding | Live slot | Mounted semantic | Next producer check |
|---|---|---|---|
| 1 | F17 | 07487391 | Linked inline data |
| 5 | A282 | 1D970B17 | Selected item |
| 8 | A1028 | 5CA7CB60 | Selected item |
| 10 | A286 | 314B8C17 | Cascade projection |
| 12 | A144 | 0048742C | Current lane frame row |
| 13 | F162 | 9DBD8609 | Compare the CS2319 item publication |
| 15 | B21 | BBD20F53 | Shared texture |
| 16 | A147 | 291C28EC | Second rotating root |
| 17 | B248 | 92B1B5AE | Shared texture |
| 18 | B250 | 7CC91648 | Shared texture |
| 19 | B249 | 0D0390FD | Shared texture |

These are lookup leads. Check the producer and lifetime for this
cascade before reusing a frame row or texture. The 11 mode 0 draws
recorded once. The three mode 4 draws and cascade depth receipt remain
pending. MV-08 stopped at row 36 before CS131 and world submission.

### VS5146 complete resource selection

The fifth normal boot, r54rowse, selected list 7 in epoch 1295,
generation 431. Each of three bins resolved all 24 writes, two
immutable samplers and one push block. No input errors, link misses or
owner claims remained. Bindings 1 and 5 use the cascade projection and
ordinary proxy transform. 0091EAA4..0091EB6A publishes A1028 from the
terrain item at +D08h. Binding 8 checks its current owner and copies
the 174h bytes. Bindings 10 and 12 use the selected worker rows,
13 uses the current pass's F162 material constant, and 16 retains the
second rotating root. The four images resolve through the same
graphics publications as ordinary cascades. This boot stopped before
recording the indirect tail.

### VS5146 indirect shadow recording

List 7 retains the ordinary prefix and carries its fixed state into the
selected mode 4 passes. The title loop at 0xAEA35..0xAEA6B selects a
32-byte bin. The word constructed near 0xAE95C carries the local index
shifted by 21 and six times the absolute bin. The native CS674 bank
stores the three mesh dispatch dimensions at byte 16 of each bin.
The recorder verifies each push and range before entering rendering.

Before recording, recheck the CS674 receipt on the same primary, frame,
interval and allocation. Its compute-write barrier covers indirect and
mesh reads. Match the retained geometry ranges to the live output roots,
reject atlas feedback and retain the descriptor resources and indirect
bank through command retirement. Each ready bin issues one indirect
mesh draw. Missing resources or pipelines keep the list partial.
Whole-atlas completion remains a separate requirement for CS131.

The r54draw stage passed 131 focused and two mounted tests. Normal
boots r54draw through r54drawh did not select list 7. The earlier
r54rowse input evidence predates this recorder. Live recording, GPU
submission and completion of these indirect draws remain unverified.
The alternate caster at 0x0638A010 remained pending and some runs also
reported the carried caster at 0x0634FFD0. All stopped at MV-08 row 36.

### Alternate member residency and cascade bias

The ordinary +130h specialization at 0032B346 uses the existing type-one
residency bitmap. It tests the primary before comparing resident aliases,
unlike the level-zero RT walk. Parent+B07h bit 6 can force the secondary.
When the cascade threshold passes, 0032B7E7 adds the signed global bias
and checks residency again. A missing primary can therefore still select
a drawable. The [canonical reopen](r54member-verify.tsv) verified five
sites. All eight query copies and the pseudo-C were refreshed.

Normal boot r54member selected state 3, biased lane zero, drawable
108FCA1E000 and predicate 07D1B230 at +120h. The predicate and actual
member draw remain pending. Slice totals were 189, 105, 521 and 241.
List 7 selected VS5146 in epoch 1153 and recorded 11/11 ordinary draws.
The three indirect bins all reached descriptor layout validation. Binding
9 incorrectly inherited the 17-view minimum for MS5142 and MS5160.
MV-08 row 36 stopped before CS131 and world submission.

### VS5146 six-view bank and live indirect recording

The mesh-only shadow pass uses exactly six flat D2 views and a count
buffer. Its mounted record, runtime array and count map from bindings
7, 9 and 25. The dedicated source survives the material write and sets
the layout count to six. Keep the 17-entry minimum on the seeded MS5142
and MS5160 banks. Completion checks every selected pass of every hit
against its own nonzero block range, including skipped siblings.

The world72zshadow6 stage passed 154 focused, two mounted shader and
six archive and family tests. Three staged censuses retained 2,400
uncovered sites. The first two boots skipped list 7. On the third,
world72zshadow6c, job 25 selected proxy 1035244B30 in epoch 1324.
CS674 prepared and flushed three bins. The recorder issued the 11
ordinary draws once and all three indirect draws for effect 684 pass 23.
The word and byte-offset pairs were (0, 16), (6, 48) and (12, 80).
No link misses or errors remained in those bins.

Slice totals were 188, 102, 523 and 237. Five alternate proxies at
0638A010 and seven carried proxies at 0634FFD0 remained pending.
MV-08 row 36 stopped before CS131 and world submission. Loading
artwork was visible. The recorded draws have no GPU completion evidence.

The strict archive and boundary audit through world72zshadow6c passed
the contract receipt check for 235 logs. Both mounted routes checked
20,749 fast-launch passes. The model route planned 4,150 and the proxy
route accepted 516, leaving 16,083 with neither route. All 29,912
archive passes still lack end-to-end proof under this audit. The
census suite passed 195 tests. It now distinguishes a Bink frame
diagnostic appended to a shallow prewarm row and verifies a total split
by a Scaleform diagnostic without editing any recorded log.

### Carried skinned shadow passes and rotating geometry

[Carried branch evidence](r54carry-verify.tsv) and [rotating view evidence](r54rotate-verify.tsv) cover the PS5 retail ELF. Both batches were reopened, exported and synchronized to Zword through revision 101.

For range 54, 0031E99D keeps the table route under the active override even when the shared pose semantic is absent. Input 40h reaches 002D7A50 with mode 1 at 0031FA89. Keep the source geometry index for the model+14h or +35h skinned parts and use the original proxy +40h/+80h transform pair. Ordinary table poses still apply to input 1. The optional 002C7580 setup remains pending. The separate list 13 member callback 07D1B230 can publish +140h and run 07D15DC0, so a predicate alone cannot replace it.

In world72zcarry64, seven list 5 proxies selected cascadeshadows pass 2, VS 0-30, selector 2. Binding 5 was missing. The mounted stage links its structured read to class 0 hash A1F59E16, resolved at 0299452B into 0E67604A (A609). 02604691 and 063F45EC select the primary +28h view on the current child of 0E63EFC8. Keep the companion semantic separate. 025CEE5D requests 0x28000 records of 16 bytes. Share frame selection with RT placements and retain the selected native allocation only after checking generation, layout and initialized range.

world72zrotate selected child 10144A6E00 and view 10144A6E40. All seven draws reached the structured lane check and failed there. The four input 1 proxies recorded two draws each. Slice counts were 188/103/524/237. Both normal boots showed loading art and stopped at MV-08 row 36 where CS131 requires the complete cascade depth writer receipt. No submission or completion is established for these draws.

#### Profile changes and the first missing upload

011EEE70 binds column 9 under profile zero, then sets +125D2 to the list profile (fallback 2). 002D7A50 uses that active profile when bit 39 of the geometry wrapper changes the requested column. Selector FF keeps the prior binding. Restore through the active profile at model exit. The native implementation carries state across models inside one proxy. Cross-proxy persistence, a live column 10 switch and optional model setup still need proof.

The world72zcolumns build passed 185 focused tests and three mounted checks. Four census-gated boots used the same staged PE. Only world72zcolumnsd selected list 5. The final boot recorded 191/105/509/240 draws. Four ordinary carried objects recorded eight draws. Five alternate proxies on list 0xD and one on 0x10 remained pending, along with seven carried proxies on list 5. The MV-08 row 36 receipt remained absent and the capture showed loading art.

For A609 child 10170F5C60 and view 10170F5CA0, the structured view matched stride 16, offset zero and root length 0x280000. No external mapping flags were set. The native owner reported initialized_bytes=0. That says nothing about the contents of the title CPU mapping. The first missing proof is the publication of the required intervals to this generation of the native buffer.

Original ELF 08B48B09..70 reads the dependency index from R+90h, stores begin in R, forms [0E63EFD0] + 16 * begin and passes end - begin to 0899F500 only for a non-null mapping. See the [source lifetime](../native-world-source-splits/README.md) and [packing recipe](../native-world-smh-source-recipe/README.md). Follow successful writes through lane selection and retirement, including moved intervals and last use. Do not copy the full CPU allocation or advertise initialized bytes on reservation alone.

#### Mode 7 writes reaching native memory

The world72zpack installer follows both successful maps at 06221529 and 06AAD1B8. 0133E679 stores the selected child at map+30h. Each successful map starts a fresh set of spans for that child generation. 0622140A and 08B7F92B clear the mapped pointer before reclaim. Do not retain the guest pointer for a later upload.

08B48B70 runs the original 0899F500 packer first. The observer sees R12 and the live request at RBP-110h before 08B48B75 tests request+10h. Invalidate overlapping spans even on failure. On success copy only complete primary and secondary row groups and the two authored byte streams described by the [packing recipe](../native-world-smh-source-recipe/README.md#5-actual-0899f500-mode-7-payload-contract). The host-visible buffer must be exclusively writable. A retained allocation stays untouched. This uses the caller after packing because reservation does not establish which writes succeeded, and the original packer can leave partial output on failure.

Normal boot observed a successful map of child 10171A3DC0. The first upload on child 10171A3D60 covered [0,F00h) and [F00h,FEAh) of a 1000h reservation. The later VS30 consumer selected child 10171A3E20, generation 27, with two spans totaling 1,353 bytes. Neither observation establishes a fully initialized 280000h lane. The four slices recorded 194/108/525/239 draws, with four alternate and seven carried proxies pending. CS131 still lacked the depth receipt and the capture showed loading art.

The mounted VS30 code hash F2F36754076AC8DC has an additional condition. At PC 4F8, SDWA selects byte 3 of v3. PC 528 compares that byte against B2h into s22. PC 518 extracts bits 20..23 and PCs 538/578/5A4 combine the lane test with s22. The raw input must have tag B2h and lane 1 through 4 to enter the read path. The typed arm at PC 320 uses format 60 (four unsigned bytes). The disassembler now prints the authored SDWA destination and selectors. Verify the actual uploaded vertex allocation before excluding any read.

#### VS30 carried draws recorded

world72ztagb recorded all seven list 5 input 64 casters with one draw apiece on drawable 10862DD2590. Slice totals were 189/103/508/247, with no pending proxies on slice 3. Five alternate proxies at 0638A010 remained on slice 2 list 0xD. The earlier world72ztag run did not select list 5 and separately observed a missing billboard A733 owner on list 0x13. Both reached MV-08 row 36 before CS131. Loading art was visible. No world submission or GPU completion follows from these recordings.

Only the mounted cascadeshadows pass 2 VS30 code hash above is eligible for the unused A609 descriptor path. PC 294 reads the inline vertex header at +20h. PC 2C8..320 selects a four-byte unsigned load for low nibble five, otherwise the fourth raw dword is always aligned. At publication, the raw-view pool checks the entire uploaded root for possible tagged words. The draw must lease that precise allocation and match generation, revision, base and full size. Refresh recomputes the result, and a recorded copy invalidates it. The selected real A609 view still supplies the descriptor and stride. No uninitialized range becomes readable through the proof. A possible indexed read still requires the regular initialized view. This boot does not prove a tagged payload read.

For the next alternate branch, world72ztagb selected owner 10855A00000 and positive-root list 10855AAFDD0, lane 0, packed 7FF8h. Input 1 in 003324B0 takes the ordinary packed route. Its three fields are 0, 7 and 7. Original ELF 003168B4 skips selector 7, 003168C0 reads the lane list, 003168C5 checks the unsigned count and 003168DA skips a null model. Only field 0 can supply a model in this case. Preserve the sibling 037492A0 member callback and enclosing state publications.

#### Alternate shadow model ranges

The world72zaltmodel normal boot reached five alternate proxies on slice 2, list D at 0638A010. For input 1, 003324B0 sends packed indices to 00316860 in shift order 0, 3, 6. Index 7, out-of-range indices and null models contribute nothing. Bit 15 selects the full walk through 00309B60. The range planner shares the prefix and tail split with ordinary depth models and retains the original view unless the forced byte applies.

All 18 ranges selected lane 0 and mode 0. Six used 7FF8 and twelve used FFFF. The five proxies at 114ecd7820, 114ecd5600, 114ecd6cc0, 114ed1de40 and 114ecd8380 yielded 9, 4, 4, 6 and 9 candidate geometries respectively. For example, 114ecd5600 selected model 10850249790 [0,3) through 114f14e2d0 and model 1085871d160 [0,1) through sibling 114f157090. The five member entries had flags 05 at +5D and the other thirteen had 09.

These are pre-callback candidates. Preserve the member state update through 07D1B230 and 07D15DC0 and recover the transform pair at 00330780 before issuing any of these draws. Range 54 recorded 188, 103, 504 and 246 draws across the four slices. Slice 2 remained incomplete, so MV-08 row 36 CS131 lacked a complete cascade depth receipt. No submission or completion is established for this batch.

#### Alternate transforms and renderer entry audit

The world72zmember normal boot selected six ordinary member pairs across five proxies. For instance, current and previous both yielded (-78.51929, -10.06189, -18.150743) relative to the cascade camera for the first pair. 00330780 reads member+58h as two 48-byte records on the ordinary path. A null pointer selects identities. The flag 8 and member+38h sentinel case keeps its incoming pair and remains outside this conversion. The sector conversion uses the retail reciprocal refinement, truncation, residual and signed saturation. Slice 2 list D recorded 507 draws and skipped five proxies. Loading art was visible. MV-08 row 36 CS131 still required a depth writer receipt before its four storage writes.

The subsequent static walk traced the parent pair from 0638B319 through both 0638B474 and 0638B517, then 0638B780 and slot +40h. For jobs 23 through 26, TLS-1304h and parent+1A0h select +40h or +150h. Parent+374h bit 7 selects the raw +80h matrix, otherwise the verified 0634FF60 method decodes it. 07D14890 forwards both pointers to 07D12840. Child+29Ch bit 0 replaces them at 07D129A9 with the +140h and +180h inline matrices. Both feed 003324B0. The regular child path has focused test coverage only. Neither candidate path demonstrates callback execution, material publication or completed GPU work.

The original 2,400 uncovered sites partitioned exactly into 509 MainView, 453 temporal and 1,438 other sites. The world72zwide rescan used the same staged PE. Seven whole entry replacements account for 80 additional sites. Decoration lists account for 36, camera update 19, phase begin and end nine each, camera cache four, camera reset two and C25 one. A further 26 already covered sites changed attribution to the caller. No edge identity changed. The 05309A50 entry retains its original prologue in this PE and receives no whole caller credit. The historical batch-1 observer probe requires the separate bc-armed.exe fixture.

Run `py -3.12 -B tools/census/inline_slot_scan.py target/world72zwide` after the boundary census to rebuild inline_slots.tsv. The ELF scan matched 283 pending writes, 268 clears and 15 nonzero stores. It found 259 compare, publish and dirty sequences and traced 191 slot words to RIP-relative addresses. These local patterns guide upstream ownership review. They grant no coverage. At 0369EE5F and 03838E9D the caller accesses the context before the release and writes it again afterwards. A leaf-only change would leave both operations exposed. Preserve the binding replacement, dirty lane, old reference retirement and pending state together.

#### December 14 closeout

Renderer work is paused at 54.65% static coverage. The [checkpoint and address tables](README.md#december-14-checkpoint) preserve the full review and the verified PS5 database hashes. The 1,052 shadow draws in world72zmember were recorded across four slices. Five alternate proxies remain unresolved. Resume with their callbacks, material inputs, resource lifetime and the incomplete slice 2 depth receipt. Validate the integrated batch in one normal boot.

The canonical PS5 database reopened with 23 of 23 exact annotation matches. All eight query replicas matched the reopened hash. Zword revision 102 verified 16,264 projected names. The local pre-update backup is `%TEMP%/SkylineVice-r54wide/retail.i64.bak-20261214-pre-r54wide`. Hex-Rays regenerated 19 bodies. MainView 0369E590 and temporal reconstruction 03837D00 have header-only fallbacks. For these callers use the original ELF, site review and inline slot table.
