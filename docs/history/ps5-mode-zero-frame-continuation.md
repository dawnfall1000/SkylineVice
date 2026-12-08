# Mode-zero startup between recording begin and primary prepare

The normal replay in `target/ps5-first-frame-predecessor-coordinator.log` stops at the app settings dispatch, ELF `0x06F64C3C`. It witnessed the outer owner's ordinary allocation and store. Before the app call, mode and secondary enable were zero, frame-ready/epoch/primary slot/count were zero, the three timing indices and all eight prior record pointers were zero, the legacy timer pointer was null, and the native timer had real stock ticks and no pair. The sampled weak slots `0x0A3E9CC0/CC8/CD0/CD8`, profiling gates and event-ring backing were cold. The packed word was `0x020000FF`. These values do not establish later scheduler, marker, queue, app or renderer state. In particular the packed word has byte 2 equal to zero and bit 25 set. Its low byte is not a count of pending native submissions. Stock begin takes its byte-2-zero normalization, which leaves this value unchanged when byte 1 is already zero. [Normal replay](../../target/ps5-first-frame-predecessor-coordinator.log) · [Begin contract](ps5-startup-first-frame-recording.md)

The first guard after a successful inner helper is **`0x0318C8A6`**, immediately after the retained AL branch at `0x0318C89E`. Null weak hooks still lead to an unconditional read of a renderer context field at `0x0318C917` or `0x0318CA07`. A downstream marker or compute breakpoint alone cannot protect a native-only context. Mode zero bypasses the auxiliary once pass only. It does not choose the scheduler, marker, deferred binding or compute paths in `0x0318C870`.

A newer replay reached the four-listener stop during the real app settings call, after native primary extent resolution and the initial ratio store. Scheduler status/request/state/selected and both epoch pairs were zero. It also read zero marker magic/value, compute selector/backing/count and final-copy selector/backing/flag. **Scheduler enable byte `0x0AF08870` was 1.** All values still precede listener dispatch and app return. Recheck them at frame entry. [Focused scheduler predecessor](../../target/ps5-first-frame-scheduler-predecessor-coordinator.log)

The subsequent normal replay **witnessed the original app return at `0x06F64C50` and reached the pre-begin guard at `0x0318C899`**. RDI and `[0x0E6B70A8]` both held process VA `0x10041DDA50`. The app left 3840×2160, title mode 0, secondary disabled and SDR policy 2. Guest TLS `[-0x28/-0x20/-0x3F0/-0x3F8/-0x144]`, weak cells including `0x0A3E9D68`, ready/epoch/slot/count, timing indices and all eight prior record pointers were cold. The packed word remained `0x020000FF`. The run had a native timer with actual ticks and no pair. The scheduler fields, both epoch pairs, marker magic, optional compute and final copy were still cold after the callback, while scheduler enable stayed 1. These values establish the inputs to begin on that run. Recheck the relevant predicates where consumed after the native begin and the enabled scheduler. In particular the replay did not read the individual once guard, cleanup root, list count or tail request/clock fields inside `0x0524F7B0`. [Post-callback frame input](../../target/ps5-native-first-frame-input-coordinator.log)

## Finish the inner helper in original order

- Keep the post-app entry guard at `0x0318C899`. The real begin must yield a live worker-owned native recording and ordered predecessors. Preserve the native equivalents of frame-ready, active recording, the current/previous timing identities and the first CPU tick from `0x019886CB/D0`. Absence of a guest timer pair means there is no guest pair to read. A pending prior marker needs its own real retirement record. Capture `0x01988713` for current mode and `0x0198885E` for secondary/once flags. If either pass qualifies, guard before `0x0198873E` or `0x01988874` respectively, before TLS or view fetches. Admission uses the actual typed attachments and once state.
- On the mode-zero, secondary-disabled route, both branches converge at `0x019888ED`. Retain that call to `sceKernelReadTsc` and the qword store to the real outer owner at `[RBX+0x10]` at `0x019888F2`, or reproduce exactly that later tick and store if replacing the inner helper at its caller. This is separate from the tick in the timer owner. The cookie check follows and AL=1 is returned at `0x01988904..12`. At `0x0318C89E` AL=0 branches directly to the outer helper's cookie epilogue at `0x0318D8E6`. Preserve the false result. In the native lowering, success requires actual begin and the completed selected inner work. [Timing and native handoff](ps5-startup-first-frame-recording.md)

## AL=1 path in the enclosing frame helper

### Marker scope and scheduler

1. `0x0318C8AE` saves incoming AL at `[RBP-0xB1]`. `0x0318C8A6` reads weak cell `0x0A3E9CC0`. Stop before `0x0318C8B6` if it is nonzero. Its original rel32 call targets ELF zero. This branch is an unresolved optional hook and also has the paired exit at `0x0318C9A5/9FD`. Cold hook control goes through guest TLS at `0x0318C8F7`, then gets the worker render context from `TLS[-0x28]` at `0x0318C90A`. With dword `0x0E3F5374 == 0x29A5EE15`, the code first reads/increments byte `context+0x12191` and stores `u8[0x0E3F5378]` at `context+0x1218D+new_depth`. Otherwise it still reads the depth at `0x0318CA07`. A nonzero byte at the indexed location admits a marker. Lower this stack in the actual recording owner, checking bounds and valid scope.
2. Before marker argument materialization at `0x0318C94B` or `0x0318CA18`, use the logical selected bank and recording ordinal from the active native recording. The console calls at `0x0318C99C/CA69` are `sceAgcCbReleaseMem` with marker `0x29A5EE15`, targeting `[0x0E3BEE18]+0x240*u32[0x0E3BEE0C]+0x20*u32[context+0x1E838]`. This is a GPU-written progress marker. A native debug label alone supplies no completion value to readers. Enabled marker mode needs the real dependency and progress consumer. A validated absent marker lets the null-hook branch rejoin its original scheduler at `0x0318CA72`, provided later context captures and updates are handled through the native owner.
3. The scheduler reads status `u8[0x0E0E8EB8]` and fallback `u8[0x0E0E8EB9]`, publishing `(first | second) & 1` to `0x0E4274F3` on change. If the result is 1, scheduler state `u32[0x0E7BB5B8]` is outside `{1,2,5}` and request `u32[0x0E7BB5B0]==4`, `0x0318D738/742` on the null-hook route writes state 1 and byte `0x0E7A2FE0=1`. The common scheduler reads `0x0E7BB610` and request. If `0x0E7BB610==3` or request is zero it calls the main pair directly. Otherwise request 3 becomes 4 at `0x0318D757`. Other nonzero requests go through `0x0318D99D → 0x08D55EB0` (hook arm `0x0318D766`), then write `0x0E7BB610 = 3` when `0x0E7BB5B4!=0`, retaining the prior field otherwise. This optional helper contains platform audio/thread work, including `sceAudioOutOpen` and `scePthreadSetprio`. Keep actual ordinary provider behavior for an admitted branch. Take the pre-call guard for unresolved nonzero requests.
4. The always-called pair on the null-hook arm is `0x0318CABB/CAC0 → 0x08D57C70/0x0524F7B0`. Verify its internal gates before running it. The first uses a 16-byte pair selected by epoch parity at `0x0E7BB7A0 + 0x10*(epoch&1)`. Nonzero second pointer reaches release at `0x08D57CC0` then clear; nonzero first reaches reference release at `0x08D57CCF` then clear. These may retire real resource owners. If both are cold, the remaining branch is `0x08D57CDD` when `0x0E7BB610!=3 && request==4`. Its backing and creation routes use `0x0E7BB5E8/5F0`, with conditional construction at `0x08D57CFF`. Guard there before admitting that active route. The next helper at `0x0524F7D2` returns through its cookie immediately when `u8[0x0AF08870]!=1`. With byte 1, stop at `0x0524F7DF` before the optional once-init, resource release and indirect device paths, including `0x0524F816..3A`. Keep the genuine calls and preserve their CPU writes on the admitted branches. The focused replay below shows why a cold request does not make the second helper inert.

### Enabled scheduler owner at 0x0524F7B0

The newer predecessor shows cold epoch pairs and a zero request but an enabled scheduler. The helper returns through its cookie immediately when `u8[0x0AF08870]!=1`. A live value of 1 reaches the first read at **`0x0524F7DF`**. The subsequent gates are independent of frame mode and the epoch pair above.

| Branch | First guard and verified effect |
|---|---|
| Once guard `0x0AFA9500` cold | Guard at `0x0524F7DF`. The elected branch through `0x0524FBDE/EB → 0x03E53970` constructs genuine process objects and reaches allocator and virtual edges. At `0x03E53990` it writes vtable `0x0A3BCC40` into `0x0AF08880` and seeds associated state. This is the exact receiver of the fourth app listener `0x02BADDE0`, observed by pointer at pre-dispatch. Resolve the real once state before admitting an initializer on that owner. |
| Once warm, object `[0x0AF8D9F8]` nonnull and `u32(object+0x5C)&1` | `0x0524F7F4` republishes the enable byte as 1. Guard nonnull object at `0x0524F804` before dereference. The selected cleanup calls `0x022969B0` at `0x0524F816/822` on roots at `0x0AF8D9B8/C0`, then calls `0x01A1E700` at `0x0524F82E/83A` on roots at `0x0AF8D9F0/F8`. The release helpers have reference and virtual device effects. The route also initializes/uses a lock and can drain owned records via count `0x0AF8DA04`. Guard before the first release until ownership and retirement are established. |
| No selected resource cleanup, or cleanup has finished | At `0x0524F909` read signed count `0x0AF09C50`. Nonzero count enters qword pointer array `0x0AF09C40` and dereferences the first record at `0x0524FA91/94` on the null-hook arm (hook arm `0x0524F93D/40`). The stock loop clears pending byte fields and can copy a retained word through a destination pointer. Require actual count bounds, real object owners and resolved weak callbacks. Zero skips the loop but reaches the tail call at `0x0524FB19`. |
| Common tail `0x0524FB19 → 0x027520B0` | RDI is the genuine static owner `0x0AF08880`. At `0x027520BD` atomically exchanges `owner+0x8A25A` with zero. Capture before this destructive read. A pending request can use state bytes `+0x8A258/259` and call transition helpers at `0x02752198/21C9/22B6`. Preserve the request and guard the matching transition before effect if unresolved. For old exchange value zero, a nonzero byte `+0x8A25F` goes straight to the epilogue. Zero takes the CPU timing arm below. |

The cold-request timing arm reads an index through qword `[0x0C38CC28]` at `0x027520E3/F1` and the signed index at `0x0DCDB950`. With validated indices, its ordinary TSC path uses `sceKernelGetTscFrequency` when calibration word `0x0E76F254` is absent, then samples `sceKernelReadTsc` and publishes stock converted time into the selected `0x58`-stride row rooted at `0x0C38CA70` at `0x02752165`. It can also seed dword `0x0C38CC68` under the once conditions at `0x02752261..6E`. If the other selected row's dword `+0x18` is nonzero, it sets owner `+0x8A25F=1` and tail-jumps at `0x0275228C` into `0x05249270`. Guard that branch at `0x02752279` before the store and call if its transition is unresolved. Preserve the genuine timing routine under a valid cold-request, valid-index path. This uses separate scheduler state from the two earlier frame timestamps.

For the newly expected enabled route, keep the first cut at the helper call `0x0318CAC0` or `0x0524F7DF`. Read `db retail+0xafb9500 L1`, `dq retail+0xaf9d9f8 L1`, `dd retail+0xaf19c50 L1` and `db retail+0xaf18880+8a258 L8` before entering it. Resolve root pointer storage and clock table indices only when their original predicates admit them. Even a proven warm once guard, null resource and zero list count require checking the tail owner. A retained original path can return to `0x0318CAC5` after the selected CPU timing or owner action actually finishes.

The final app-stage replay verified the once byte was 1, the cleanup root and list count were zero, and all eight bytes at owner `+0x8A258..+0x8A25F` were zero at the pre-begin guard. It also read a nonzero calibration dword `0x2F69F1B3`, destination row index 4 from `0x0DCDB950` and process pointer `0x0C7734B8` from `0x0C38CC28`. With the image loaded at `0x003F0000`, that pointer resolves to ELF `0x0C3734B8`, the identity loaded at `0x06F4C9A4` and published by the stock producer at `0x06F4D01E`. The table fits five `0x58`-byte rows before its adjacent pointer at table `+0x1B8`, which the stock table callback independently loads at `0x0393DA84`. This places destination row 4 at ELF `0x0C38CBD0`. The run did not dereference the source index pointer or read that index's row `+0x18` flag. Keep the permitted original branch conditional on a second capture after real begin. Check both row indices at `0x027520E3/F1` before use, then guard `0x02752279` if the flag would trigger the follow-up. Unchanged calibration selects the original TSC sample at `0x02752105`; it does not rerun frequency initialization. [Enabled scheduler replay](../../target/ps5-native-first-frame-scheduler-coordinator.log)

### Context defaults and bindings

After the final scheduler replay began a native command buffer and executed the original clock store, a read-only capture stopped at `0x0318CAC5`. The guest primary and alternate contexts and selector bytes were zero. All 15 legacy mask dwords were `0x1FFF`. The guest semantic fields and root pointers were zero at the native replacement boundary. The eight CPU input spans for source index zero held the following data. Their contents must come from the title's CPU producers at runtime. [Context input trace](../../target/ps5-native-frame-context-input-coordinator.log)

| Dirty bit | Captured bytes | Nonzero bytes |
|---|---:|---:|
| 0 | `0x80` | 14 |
| 1 | `0x44` | 0 |
| 2 | `0x154` | 3 |
| 3 | `0x7FC` | 10 |
| 5 | `0x290` | 0 |
| 8 | `0x0C` | 0 |
| 11 | `0x120` | 8 |
| 12 | `0x44` | 0 |

The nonzero words include `1.0f` values in sources 0, 2, 3 and 11. Source 0 also contains `0xFFFFFFFF` at `+0x74` and `+0x78`. Source 2 contains `8.0f` at `+0xC4`. These observations apply to the captured frame and source index.

The next boundary is `0x0318CAC5`. It reloads the primary context and saves it at `[RBP-0xD0]` for binding. Weak cells `0x0A3E9CC0/D68/CD0/CD8` select optional bracket calls. The earliest enabled entries in this block are `0x0318CC07/CC62/CCBD/CCD8` respectively, with `CCD8` also requiring the alternate TLS mode. Refuse nonzero unresolved hooks before invoking them. In the null-hook body:

- The thirteen-iteration loop starts at `0x0318CB0A`. Each iteration ORs bit 40 into `+0x20` of any existing primary renderer context `TLS[-0x28]` and alternate context `TLS[-0x3F0]` independently. It then ORs phase bits 0 through 12 into the dword masks rooted at `0x0C036A00`. If byte `TLS[-0x3F8]==1`, the three dwords are at indices `i`, `i+5` and `i+10`, where `i=u8(TLS[-0x144])+u8(TLS[-0x3F8])`. Otherwise the vectorized arm ORs into each of the 15 dwords. Preserve shared-table effects only for the corresponding real contexts and validated index. Guest TLS transport and native renderer state remain separate. [TLS ownership](ps5-renderer-tls-owner.md)
- At `0x0318CF02` the loop enters a series of tests at the selected index. The earlier ORs make these dirty-bit tests eligible even if the table was cold before the call. Stock bindings for the six rows below run when the selected dirty bit is set and both the semantic ID and context exist. The call to `0x0092E0D0` releases prior allocation ownership for the semantic slot and installs a null previous allocation. A live previous allocation performs a reference decrement and can enqueue retirement, wait or call rollover at `0x0092E208`. The inline CPU writes then publish a source at `context+0x40+8*(id>>2)`, its length at `context+0x6200+2*(id>>2)` and `1<<(id&3)` at `context+0x20`. The tested source bit is cleared even on the null-context or zero-ID branch. A cold guest pointer or intentionally unfilled guest semantic table cannot be used to consume this state on behalf of an active native context.

| Selected index bit | Semantic u16 | First original binding cut | Source base, per-index stride and size |
|---|---|---|---|
| 0 | `0x0C036A98` | `0x0318CFD5` | `0x0C0321B0`, `0x80`, `0x80` |
| 1 | `0x0C036A9A` | `0x0318D0D4` | `0x0C032430`, `0x44`, `0x44` |
| 2 | `0x0C036A9C` | `0x0318D1D0` | `0x0C032590`, `0x154`, `0x154` |
| 8 | `0x0C036B26` | `0x0318D2D1` | `0x0C036100`, `0x0C`, `0x0C` |
| 11 | `0x0C036A9E` | `0x0318D3CF` | `0x0C036140`, `0x120`, `0x120` |
| 12 | `0x0C036B2A` | `0x0318D4D6` | `0x0C0366E0`, `0x44`, `0x44` |

Two more helpers execute at `0x0318D54F/557` regardless of bit 12. `0x01207AB0(ctx,0,0)` consumes bit 3, semantic `0x0C036A96` and bytes at `0x0C032C40 + 0x7FC*i`, with the prior-allocation call at `0x01207C24`. `0x01209740(ctx)` consumes bit 4. With a real context its first raw root reads are `0x012097AB/BA` of `[0x0C036980]` and root `+0x18`. This branch selects the real rotating buffer and uses semantic `0x0C036A94`. Guard the call at `0x0318D557` before that dereference. The last inline branch consumes bit 5, semantic `0x0C036B24` and `0x290) bytes at `0x0C035430 + 0x290*i`. At `0x0318D5ED → 0x009308D0` it uses the alternate retirement table at context `+0xDAC0`. It publishes the source and length at `+0x5540/+0x7080` with corresponding slot strides and ORs `0x1000<<(id&3)` into `+0x20`. Remaining dirty bits stay pending for later consumers. Use native typed bindings and real buffer/root identities, with retirement accounted from native completion. Retain the logical mask consumption after each successful operation. [Root setup](ps5-post-defaults-worker-rejoin.md)

### Requested compute and final copy

- After these binding operations the first safe queue inspection is **`0x0318D661`** for the weak selector, then **`0x0318D66B`** on its cold arm, before reading an indexed queue. A nonzero weak selector first reaches the unresolved call at `0x0318D6BB`. With validated signed index `j=s32[0x0E6B6FEC]`, queue base is `0x0C376C20 + 0x1F48*j`, count at base `+0x24`, entries at `+0x28` with 8-byte stride. A zero count branches from `0x0318D68D` directly to `0x0318D894`. Nonzero count requires the actual producer and owner before entering `0x0318D693`. Each pair of dwords supplies a source record index and count/range data used with 48-byte stride. At `0x0318D795` the separate qword `[0x0C376C20]` supplies the backing; the first nonnull legacy backing dereference is `0x0318D7B8`. If its 1-based registry ID is in range, `0x0318D7DC/E4` sets `context+0x12124=1` and records tracking operation `0x99` through `0x0023F890`. Null or out-of-range backing skips that tracking call. It does not skip the following producer.
- `0x0318D812` dereferences the per-index table at `[0x0C376C20 + 0x3EB0 + 8*j]` to form the source range. `0x0318D824` sets `+0x12124=1` unconditionally per entry before `0x0318D882 → 0x0026A900`. The latter can process deferred records at `0x0026A9C5/9ED`, set a shader register range at `0x0026ACD5` and dispatch at `0x0026AD0B`. That particular dispatch supplies groups (1,1,1) and requires bit 0 of its program control word. Its binding, pending producer, exact shader and dependencies still need a live witness if count is nonzero. Keep the queue, bindings, command order and real ownership. Do not equate this backing with the primary or auxiliary attachments.
- At `0x0318D894..8A6` the worker clears the same CPU queue count even on the empty route. Retain consumption after genuine work or validated emptiness. Then it checks byte 0 of `0x0BF01080 + (1-u32[0x0BF02F8C])*0xF5C`. Validate the selector before address use. Byte 1 reaches `0x0318D908`, the last optional producer before return. It uses qword `[0x0BF02F58]` and calls `0x0133E600` at `0x0318D947` with the hook or `0x0318D97C` without it to obtain a destination span, then copies the selected record's payload `+8` of signed size `+0xF58`. The span helper reads the supplied owner's fields before the memcpy. Stop before `0x0318D908` if active until a real destination, bounds and consumer are resolved.

### Preserve the result and rejoin

At `0x0318D8C0` the helper rechecks marker magic. When equal it decrements byte `+0x12191` through the context saved at `[RBP-0xD8]`. Match the native scope update against the original entry/exit conditions and account for any setter called during the scheduler/body. It reloads the original success AL from `[RBP-0xB1]` at `0x0318D8D1`, and the cookie address into RBX at `0x0318D8CA`. For a fully translated body with appropriate marker scope, **`0x0318D8E6`** is a genuine CPU rejoin. Restore AL and the original cookie cell in RBX, leave the original RBP/RSP and saved-register area intact, and use the original cookie and return at `0x0318D900`. For a matching stock false result, the early AL branch already reaches this epilogue without creating the new scope. Preserve the later `0x06F64C55` test and false edge to `0x06F6525F`. On success, the next guarded cut before primary output is **`0x06F64C5D`**. The weak arm calls at `0x06F64C7A`, and the cold arm loads a raw indexed view at `0x06F64C74`. Both are earlier than the TLS read at `0x06F64C95`. Keep current frame identity and active recording across this handoff. [Primary bind and later submission](ps5-first-primary-output.md)

## Read-only CDB capture order

Use module-relative RVA = ELF VA + `0x10000`. Arm pre-instruction stops with no automatic continue for unknown or renderer-facing branches. The predecessor image already has a guard at `retail+0x6f74c3c` and a second guard at `retail+0x319c899`. No later witness exists in that replay. These are capture points for a staged continuation whose earlier producers have been implemented.

| Cut | Capture and admission |
|---|---|
| `retail+0x6f74c50`, then `retail+0x319c899` | Confirm callback return, same worker/renderer generation and output state. Repeat predecessor data reads for mode/secondary/once, packed word, ready, epoch, primary slot/count, timing indices, records and timer. Confirm actual native begin conditions. Read applicable weak cells including `retail+0x0a3f9d68` and raw TLS from the selected worker before proceeding. |
| `retail+0x1998713`, `+0x1998874`, `+0x19988ed` | At mode arbitration confirm actual branch selection. Stop before any selected auxiliary/secondary console fetch. Capture the final stock tick and owner store through the retained CPU finish. |
| `retail+0x319c89e`, `+0x319c8a6` | Capture AL and the 0xA3E9CC0 hook. Read marker magic and value (`dd retail+0xe405374 L1`, `db retail+0xe405378 L1`). Get depth, selected flag, bank and recording ordinal from the actual typed state. If only native ownership exists, keep the stock context-read branch blocked. |
| `retail+0x319ca72`, `+0x319cabb`, `+0x319cac0` | Snapshot `db retail+0xe0f8eb8 L2`, `dd retail+0xe7cb5b0 L3`, `dd retail+0xe7cb610 L1`, epoch-selected qword pair via `retail+0xe7cb7a0` and gate byte `retail+0xaf18870`. Recheck after scheduler writes. Arm live-entry cuts from the table above before entering either subhelper. |
| `retail+0x319cac5`, `+0x319cf02` | Resolve guest TLS on the current thread. With the verified recompiled TLS mapping, set a pseudo-register using `r @$t0 = poi(poi(@$teb+0x58)+8*dwo(retail+0xf621028))+0x1340`. Read `dq @$t0-28 L1`, `dq @$t0-3f0 L1`, `db @$t0-144 L1` and `db @$t0-3f8 L1`. Do not dereference absent raw contexts. Capture native binding/dirty state and selected dword from `retail+0xc046a00`. If using a live compatible stock context for diagnosis, arm all binding calls and root reads above before entering. |
| `retail+0x319d661`, `+0x319d66b`, `+0x319d894`, `+0x319d908` | Capture queue and late-copy indices and validate spans with the owning producer. For compute, `dd retail+0xe6c6fec L1` gives the queue selector and `dq retail+0xc386c20 L1` reads the backing pointer without dereferencing it. Read the queue count only after validating the index. Hold nonzero count at this boundary. For the late-copy path read `dd retail+0xbf12f8c L1` before following its indexed record. Hold any active copy at entry until destination ownership is known. |
| `retail+0x319d8e6`, then `retail+0x6f74c55` and `+0x6f74c5d` | Confirm the real frame result, matching cookie, and recorded or proven-absent marker and compute effects. Inspect the active native state before original return. Stop the outer success path before selecting a guest primary view. |

## Binary verification

Verified original SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`, pinned stock PE `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4` and the predecessor's `target/ps5-boot-native-post-default-roots-final/retail.exe` `c4e0c529ecbf4b19f5b0c80689ad769a784a7f12200c79de16dd1d89c24ecb54`. AnyPS5 pin `184c5100c16702818cf09639a47ff1b17024943a`. ELF file offsets use VA + `0x4000`, with PE byte locations obtained from the section table.

| ELF cut | Original bytes | Stock or staged difference |
|---|---|---|
| `0x06F64C3C` | `48 8b 05 cd a8 80 07` | Staged `0f 0b 90 90 90 90 90` |
| `0x0318C899` | `e8 e2 bd 7f fe` | Staged `0f 0b 90 90 90` |
| `0x01988874` | `64 48 8b 04 25 00 00 00 00` | Stock and staged `e9 55 8d df 0d 90 90 90 90` |
| `0x019888ED` | `e8 ce dc 5d 07 48 89 43 10` | |
| `0x0318C89E` | `84 c0 0f 84 40 10 00 00` | |
| `0x0318C8A6` | `48 83 3d 12 d4 25 07 00` | |
| `0x0318C8B6` | `e8 45 37 e7 fc` | |
| `0x0318C8F7` | `64 48 8b 0c 25 00 00 00 00` | Stock and staged `e9 66 32 6a 0c 90 90 90 90` |
| `0x0318C917` | `8a 83 91 21 01 00` | |
| `0x0318CA07` | `0f b6 83 91 21 01 00` | |
| `0x0318C99C` | `e8 9f c5 dd 05` | |
| `0x0318CA69` | `e8 d2 c4 dd 05` | |
| `0x0318CA72` | `8a 0d 40 c4 f5 0a` | |
| `0x0318CAC5` | `64 48 8b 04 25 00 00 00 00` | Stock and staged `e9 c9 30 6a 0c 90 90 90 90` |
| `0x0318CF02` | `48 83 3d ce cd 25 07 00` | |
| `0x0318CFD5` | `e8 f6 10 7a fd` | |
| `0x0318D54F` | `e8 5c a5 07 fe` | |
| `0x0318D557` | `e8 e4 c1 07 fe` | |
| `0x0318D5ED` | `e8 de 32 7a fd` | |
| `0x0318D661` | `48 83 3d 57 c6 25 07 00` | |
| `0x0318D66B` | `48 63 1d 7a 99 52 0b` | |
| `0x0318D685` | `45 8b 6c 24 04` | |
| `0x0318D7B8` | `0f b7 42 12` | |
| `0x0318D7E4` | `e8 a7 20 0b fd` | |
| `0x0318D882` | `e8 79 d0 0d fd` | |
| `0x0318D894` | `8b 05 f2 56 d7 08` | |
| `0x0318D908` | `49 01 c6` | |
| `0x0318D8E6` | `48 8b 0b 48 3b 4d d0 75 12` | |
| `0x0318D900` | `c3` | |
| `0x06F64C55` | `84 c0 0f 84 02 06 00 00` | |
| `0x06F64C5D` | `48 83 3d 5b 50 48 03 00` | |

The following anchors also match the newer scheduler predecessor PE at `target/ps5-boot-native-app-settings-mode/retail.exe`, SHA-256 `b15726b59ac5cb7f82471cca2acc1df387a3cdd646a501d9b0ba4e59da4be319`.

| ELF cut | Matching bytes |
|---|---|
| `0x0318CAC0` | `e8 eb 2c 0c 02` |
| `0x0524F7DF` | `8a 05 1b 9d d5 05` |
| `0x0524FBEB` | `e8 80 3d c0 fe` |
| `0x0524F804` | `8b 40 5c` |
| `0x0524F816` | `e8 95 71 04 fd` |
| `0x0524F909` | `48 63 05 40 a3 cb 05` |
| `0x0524FA91` | `48 8b 31 8b 7e 08` |
| `0x0524FB19` | `e9 92 25 50 fd` |
| `0x027520BD` | `86 87 5a a2 08 00` |
| `0x027520E3` | `48 8b 05 3e ab c3 09` |
| `0x02752105` | `e8 b6 44 81 06` |
| `0x02752165` | `89 04 16` |
| `0x0275228C` | `e9 df 6f af 02` |
| `0x02BADDE0` | `80 7f 08 01 74 01 c3` |

The post-callback replay image `target/ps5-boot-native-app-settings-listeners/retail.exe` has SHA-256 `fe2d60e020854b39f445af292ca7755d677610f49272afdb79d509504accef08`. Its frame-ingress call at PE RVA `0x0319C899` is still `0f 0b 90 90 90`. The original calls at `0x06F64C50` and `0x0318CAC0`, AL test at `0x0318C89E` and scheduler guard read at `0x0524F7DF` match their stock bytes.

The final app-stage replay used `target/ps5-boot-native-app-settings-final/retail.exe` with that same digest. The following windows match the original ELF, stock PE and final app-stage image.

| ELF cut | Matching bytes |
|---|---|
| `0x06F4C9A4` | `4c 8d 25 0d 6b 42 05` |
| `0x06F4D01E` | `4c 89 25 03 fc 43 05` |
| `0x027520F1` | `4c 63 20` |
| `0x02752168` | `83 7c 11 18 00` |
| `0x02752279` | `41 c6 86 5f a2 08 00 01` |
