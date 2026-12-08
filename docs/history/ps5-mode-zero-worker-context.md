# PS5 retail mode-zero renderer workers

The footage run applied the regular render callback on thread 0, with `EDI=1` and the live callback cells pointing at ELF `0x0113C130` and `0x0113C110`. Thread 24 then faulted at ELF `0x08513E7C` on a null AGC table lookup. Its return addresses identify `0x03B2A84C → 0x08513E50` inside the mode-zero setup, `0x03B2A6D8 → 0x03B2A820` in the sibling constructor, and the scheduler call `0x08BD1488 → 0x03B2A640`. The capture stopped in the constructing thread before the first worker context was published. The first integrated reserve reached the selected-companion guard, confirming that the actual boot needs the companion branch. The four-slot layout and the request and retirement paths below are verified statically. [Footage run, callback and fault](../../target/ps5-startup-footage.log) · [Integrated reserve stop](../../target/ps5-startup-regular-context.log) · [Bootstrap context](ps5-renderer-tls-owner.md)

## Construction and live identity

The scheduler sets its requested worker count to four at `0x08BD1457`. The bank starts at ELF `0x0E6B6530` with stride `0x40`. At the constructor call, R12 holds the ordinal, R14 holds `ordinal << 6`, and RBX points at the current record plus `0x18`. The original constructor takes no inputs. It requests `0x49100` bytes aligned to `0x100`, zeros them, invokes base constructor `0x03B2A6F0`, initializes the caches and embedded object, installs derived vtable `0x0A399028`, and sets `+0x490C8=0x7F`. It then invokes `0x03B2A820(context, 0)` and returns the object in RAX. The pointer is stored at worker record `+0x28`. The base context's allocator ID at `+0x12110` is claimed from a separate shared bitmap. The record ordinal identifies the worker and cannot substitute for that ID at retail readers.

The companion at record `+0x30` is produced by a separate call to `0x03B2A240(primary)` on the `u8[0x0E7BBB11] == 1` route. It allocates and zeros `0x48C00` bytes aligned to `0x400`. Its base constructor stores the primary back-reference at companion `+0x12108` and takes a base ID from `0x0E3CF388`. The derived constructor takes another slot from the separate companion bitmap at `0x0E3CF378`, mapping a set bit 0–7 to ID 8–15 stored at `+0x121E8`. The derived helper reads console backing published at `0x0E3BF120` and `0x0E3BF128`. These IDs and backing have console consumers. Native typed ownership keeps independent primary and companion generations and command lifetime under the same record and child thread.

The zero route clears the companion field. Both routes converge before the scheduler publishes `record+0x38=1` at `0x08BD14D2`, obtains or creates the request and idle event flags at `record+0x08/+0x10`, then calls the original thread producer `0x03886F30` with entry `0x08BBCF30` and the ordinal. The returned thread handle goes to `record+0x00`. The bootstrap context, regular callback cells, and four child records have independent identities.

### Guarded substitution

| ELF VA | Original bytes | Use |
|---|---|---|
| `0x08BD1457` | `c7 05 bf 50 ae 05 04 00 00 00` | Four-slot count publication |
| `0x08BD1479` | `49 8d 5c 06 18` | Original record-derived RBX |
| `0x08BD1488` | `e8 b3 91 f5 fa` | Scheduler producer cut |
| `0x03B2A647` | `bf 00 91 04 00 be 00 01 00 00 e8 aa 5a aa fc` | Original allocation geometry and allocator |
| `0x03B2A6C7` | `31 f6` | Selects mode zero |
| `0x03B2A6D8` | `e8 43 01 00 00 48 89 d8` | Setup and original RAX return |
| `0x08513E7C` | `48 8b 04 01` | Live fault on console table lookup |
| `0x08BD148D` | `48 89 43 10 48 85 c0 0f 84 ba 03 00 00` | Guest object store/test skipped by typed success |
| `0x08BD149A` | `8a 0d 71 a6 be 05 80 f9 01` | Companion mode check |
| `0x08BD163B` | `e8 00 8c f5 fa` | Selected companion constructor |
| `0x03B2A24A` | `bf 00 8c 04 00 be 00 04 00 00 e8 a7 5e aa fc` | Companion allocation geometry and allocator |
| `0x03B2A4B2` | `48 89 b3 08 21 01 00` | Companion stores primary back-reference |
| `0x03B2A2A2` | `f0 40 0f b0 35 cd 50 8a 0a` | Claims bit from separate companion bitmap |
| `0x08BD14AB` | `48 8d 15 7e 50 ae 05 49 01 d6 49 89 46 30` | Rejoin for the zero companion route |
| `0x08BD14C7` | `4c 89 7d a0 4c 8d 3d de c6 51 05` | Rejoin for typed primary and companion success |
| `0x08BD1854` | `4d 85 e4 75 42 cd 41` | Original caller's null-result branch |
| `0x08BD15D1` | `e8 5a 59 cb fa 49 89 06` | Child launch and handle publication |

Use the real relocated bank and capture `(R12D, RBX-0x18)` at the guarded producer. Require a clear `record+0x28/+0x30` and pass the live `u8[0x0E7BBB11]` to the typed reservation. Keep its Rust key in bridge state. The accepted modes are exactly zero and one.

- Mode zero reserves the primary. Restore SysV callee-saved registers and stack state, zero EAX and ECX, and rejoin at `0x08BD14AB`. The suffix clears the companion field and runs the normal event and launch code.
- Mode one reserves both contexts together. Rejoin at `0x08BD14C7` with R14 equal to the relocated record address, preserving the other stock live-ins. This is the success path after the original R14 bank-base addition. The branch at `0x08BD14BE` would reject a null guest companion on this path and must stay outside the typed success arm.

Contract violations stop before entering the suffix. The original constructor consumes the allocator result immediately. For any future genuinely recoverable prelaunch refusal, the caller's separate null-result path `0x08BD1854` asserts at ordinal zero or publishes the reduced count at `0x08BD189B` on later ordinals. This route needs the same native disposal coverage for previously started children. The current inline reservation has no per-slot allocation.

## Child, request and shutdown edges

| ELF VA | Original bytes | Behavior and bridge boundary |
|---|---|---|
| `0x08BBCF6C`, `0x08BBCF96`, `0x08BBCFAC` | `80 88 10 ff ff ff 04`, `88 98 bc fe ff ff`, `c6 80 08 fc ff ff 01` | Real child ORs role bit 4 at guest TLS `-0xF0` and publishes its ordinal and secondary role at `-0x144/-0x3F8`. |
| `0x08BBCFB3` | `41 8a 47 38 3c 01 0f 85 58 71 00 00` | Attach with EBX ordinal and R15 record, then retain active-byte test. |
| `0x08BD26C3`, `0x08BBCFEA` | `e8 08 51 39 00`, `e8 c1 a7 3a 00` | Scheduler signals request flag bit 1. Child waits on that event with mode `0x21`. |
| `0x08BBD0DE`, `0x08BBD10C` | `4d 85 f6`, `80 3d fe e9 bf 05 01` | Null request takes the idle/sentinel branch. The non-null route takes its own reference before the first context-dependent path. Guard this second site before unimplemented job execution. |
| `0x08BBD113`, `0x08BBD149`, `0x08BBD16C`, `0x08BBD187` | `49 8b 47 28`, `4c 89 b9 e8 fb ff ff`, `48 89 98 d8 ff ff ff`, `4c 89 b0 10 fc ff ff` | Original reads record `+0x28` and publishes request owner `-0x418`, original context `-0x28` and companion `-0x3F0` in that child's TLS. |
| `0x08BC1E7A`, `0x08BC1E90` | `48 c7 80 d8 ff ff ff 00 00 00 00`, `e8 3b 59 3a 00` | Original job epilogue clears current context and signals the actual request's `+0x18` flag. |
| `0x08BC4107`, `0x08BC4117` | `e8 c4 36 3a 00`, `48 8b 05 8a 5e 82 01` | Sentinel signals the record's idle event and rechecks the active flag. The child exit converges at the cookie check. Detach here. |
| `0x08BBC8A5`, `0x08BBC95B`, `0x08BBC965` | `43 c6 44 26 38 00`, `e8 70 ae 3a 00`, `e8 e6 ad 3a 00` | Shutdown clears active, queues a null sentinel, sets the request flag and joins the thread. |
| `0x08BBCA15`, `0x08BBCA23`, `0x08BD1864` | `49 8b 7e 30`, `49 8b 5e 28`, `49 8b 5e 28 48 8b b3 d8 90 04 00` | Normal post-join release calls the companion destructor if present then unconditionally dereferences the primary. Partial-construction cleanup also dereferences the primary. Lower these branches or stop at the guard. |

The active request at the job guard is saved in `[RBP-0xD8]`. Its first qword is the job owner, loaded at `0x08BBD0E7` and published by the original to `[guest TLS-0x418]`. The bank record is still R15 at the guard. Preserve the actual dequeued pointer, its owner, the original reference handling, and completion event. The sequence at `0x08BBD103` conditionally increments the reference under a lock prefix, with its overflow handling before the guard. That reference and the ordinary callback cells from the footage are distinct. A typed context does not authorize dispatch of an unknown job.

The first active job writes bit 40 in context `+0x20` at `0x08BBD207`, can set `+0x121A0/+0x121A8` from optional callbacks, increments `+0x12114` at `0x08BBD2F1`, sets active byte `+0x0C` at `0x08BBD2FC`, and resets `+0x49040..67` scratch and cached state. It then uses embedded command and binding data. These accesses need their own engine lowering before releasing the job guard. Reuse typed CPU state for verified camera and attachment operations when reached. Bootstrap viewport defaults must come from the corresponding producer if a child job ever requires them. The mode-zero constructor itself has no such producer.

The shutdown loop polls and recycles the two original worker event handles after join. The companion destructor `0x08536B80` returns the companion bitmap bit at `0x08536BAD`, unlinks its related context state, returns its base ID at `0x08536C0B`, and releases its semaphore and backing. The subsequent primary release reads `+0x490D8/+0x490E0`, invokes the deleting vtable slot, and clears both record pointers at `0x08BBCA7D`. For a native post-join rejoin at `0x08BBCA6C`, retain the stock live-ins `R12=record bank`, `R13=queue owner at 0x0E6B4CF0`, and `R14=record+0x28`. Keep the stock loop, event recycling and verified join outcome. The static path does not require the shutdown caller to be the creating scheduler. The GPU resource retirement point is the native recorder's real fence, independent of title events and thread join. [Original kernel import census](../../evidence/ps5-library-sites.tsv)

## Rust handoff

The implementation is `renderer_context::mode_zero`. The bridge keeps one synchronized `ModeZeroWorkerPool` for the live bank. Hold its lock only for state access. The title's job execution, waits, joins, and destruction of any returned recorder occur outside this lock. [Mode-zero Rust owner](../../crates/skylinevice-arena-host/src/frame/renderer_mode_zero.rs) · [Native Vulkan command lifetime](../../crates/skylinevice-arena-host/src/frame/startup_frame_commands.rs)

1. Construct `ModeZeroWorkerPool::new(relocated_bank)` on the actual scheduler and use `reserve_mode(ordinal, record, mode)`. Retain each native `ModeZeroWorkerKey`. This stage changes only CPU ownership. GPU producers create recorders when needed.
2. Call `attach(ordinal, record)` on the actual child after the original TLS role writes. It binds the primary and any selected companion to that child and rejects duplicate or stale ownership. Leave the guest `-0x28/-0x3F0` pointer slots unpublished in the typed path. TLS role, ordinal, event behavior and verified request-owner publication retain their title meaning.
3. Keep the first nonempty request guarded until its downstream processor is lowered. Then call `begin_callback(worker_key, request, request_owner)` after the title's dequeue and retain. The token scopes the real request and owner to one child and one activation. `cpu(token, lane)` exposes `WorkerLane::Primary` or `WorkerLane::Companion` typed renderer state. At a verified GPU producer, transfer a newly constructed `FrameCommands` backed by the live renderer device and actual queue with `install_commands(token, lane, commands)`. Subsequent `commands(token, lane)` uses that same per-lane recorder. Retain the actual render inputs and outputs, queue order and semaphore dependencies independently, including while its returned `SubmittedFrame` remains pending. Command begin can report a busy slot. The bootstrap/presentation recorder has a separate owner.
4. Finish or abort any active recording before `finish_callback(token)`. Signal the original event for the actual request after its required CPU epilogue and any real required submit. On exit call `detach(worker_key)` on the child. After successful join, `retire_after_join(worker_key)` transfers the companion and primary recorders, in that order. Destroy them outside the lock after satisfying queue dependencies. Their existing Drop drains fence-tracked submissions while the device is live. Keep referenced Vulkan resources through completion. `cancel_unlaunched(worker_key)` covers only a reservation whose thread was never launched.

The guards are original ELF VAs. The pinned footage maps code to PE RVAs at ELF VA plus `0x10000`. Validate the rebuilt PE and the exact hook span separately. Constructor and child attachment are the bounded integration slice. The real nonempty child request and corresponding primary or companion work remain for their engine producers. The private read-only IDA check confirmed the constructor's named reference from `0x08BD1488`, child reference from `0x08BD15A2` and shutdown tail jump from `0x062F6A60`. The canonical database writer can queue missing names and comments from these addresses and guards.

The targeted host test run passed all seven renderer-context tests, including wrong-thread rejection, stale identities on record reuse, callback activation and finish, and independent primary and companion CPU state. All 39 table guards matched the original ELF bytes. Vulkan retirement reuses the existing fence-owning recorder. This test run did not launch the title.
